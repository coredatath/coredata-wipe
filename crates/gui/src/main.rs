// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! CoreData Wipe: interfaz gráfica.
//!
//! Toda la lógica vive en `coredata-wipe-core`; aquí solo se conecta la
//! interfaz Slint con el núcleo. Las operaciones lentas (inventario,
//! preparación, reversión) corren en hilos y vuelven a la interfaz con
//! `slint::invoke_from_event_loop`.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod logo;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use coredata_wipe_core::actualizacion;
use coredata_wipe_core::bootpkg::{self, PaqueteArranque};
use coredata_wipe_core::i18n::{self, Idioma};
use coredata_wipe_core::identidad::{Identidad, TipoIdentidad};
use coredata_wipe_core::informe_pdf;
use coredata_wipe_core::job::{normalizar_serial, Trabajo};
use coredata_wipe_core::platform::{self, EstadoTrabajo};
use coredata_wipe_core::preflight::{self, Diagnostico, Inventario, Nivel};
use coredata_wipe_core::template::{Contacto, Metodo, Plantilla, Verificacion};
use coredata_wipe_core::tr;
use coredata_wipe_core::{plan, preparar, Error};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

slint::include_modules!();

const VAR_CLAVE: &str = "CDWIPE_CLAVE_PLANTILLA";
const INVENTARIO_DEMO: &str = include_str!("../../../ejemplos/inventario_simulado.json");

#[derive(Default)]
struct Estado {
    demo: bool,
    plantillas: Vec<(PathBuf, Plantilla)>,
    /// Índice de la plantilla que se edita; `None` es una nueva.
    editando: Option<usize>,
    logo: Option<Vec<u8>>,
    inventario: Option<Inventario>,
    diagnostico: Option<Diagnostico>,
    paquete: Option<PaqueteArranque>,
    informe_pdf: Option<PathBuf>,
    /// Bloqueos omitidos por el técnico.
    omitir: Vec<String>,
    /// Versión nueva publicada en GitHub, si la hay.
    actualizacion: Option<actualizacion::Publicacion>,
}

thread_local! {
    static ESTADO: RefCell<Estado> = RefCell::new(Estado::default());
}

fn con_estado<R>(f: impl FnOnce(&mut Estado) -> R) -> R {
    ESTADO.with(|e| f(&mut e.borrow_mut()))
}

fn s(t: impl AsRef<str>) -> SharedString {
    SharedString::from(t.as_ref())
}

fn clave() -> Option<Vec<u8>> {
    std::env::var(VAR_CLAVE)
        .ok()
        .filter(|k| !k.is_empty())
        .map(String::into_bytes)
}

fn carpeta_plantillas() -> PathBuf {
    platform::carpeta_datos().join("plantillas")
}

fn carpeta_informes() -> PathBuf {
    platform::carpeta_datos().join("informes")
}

fn gb(bytes: u64) -> String {
    let g = bytes as f64 / 1024f64.powi(3);
    if g >= 1000.0 {
        format!("{:.2} TB", g / 1024.0)
    } else if g >= 10.0 {
        format!("{g:.0} GB")
    } else {
        format!("{g:.1} GB")
    }
}

fn mensaje(ui: &AppWindow, texto: impl AsRef<str>, error: bool) {
    ui.set_mensaje(s(texto));
    ui.set_mensaje_error(error);
}

fn abrir(ruta: &Path) {
    let r = if cfg!(windows) {
        std::process::Command::new("explorer.exe").arg(ruta).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(ruta).spawn()
    };
    if let Err(e) = r {
        eprintln!("no se pudo abrir {}: {e}", ruta.display());
    }
}

fn abrir_url(url: &str) {
    // Solo direcciones https de GitHub (vienen de la respuesta de la API)
    if !url.starts_with("https://github.com/") {
        return;
    }
    let r = if cfg!(windows) {
        std::process::Command::new("explorer.exe").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(e) = r {
        eprintln!("no se pudo abrir {url}: {e}");
    }
}

fn modelo<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

// ---------------------------------------------------------------------------
// Plantillas

fn nombre_archivo_plantilla(nombre: &str) -> String {
    let base: String = nombre
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    format!(
        "{}.cdwipe",
        if base.is_empty() { "plantilla" } else { &base }
    )
}

fn cargar_plantillas() -> (Vec<(PathBuf, Plantilla)>, Vec<String>) {
    let mut lista = Vec::new();
    let mut errores = Vec::new();
    let clave = clave();
    if let Ok(dir) = std::fs::read_dir(carpeta_plantillas()) {
        for entrada in dir.flatten() {
            let ruta = entrada.path();
            if ruta.extension().and_then(|e| e.to_str()) != Some("cdwipe") {
                continue;
            }
            match std::fs::read_to_string(&ruta)
                .map_err(|e| Error::io(&ruta, e))
                .and_then(|t| Plantilla::desde_json(&t, clave.as_deref()))
            {
                Ok(p) => lista.push((ruta, p)),
                Err(e) => errores.push(format!(
                    "{}: {e}",
                    ruta.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
    }
    lista.sort_by_key(|a| a.1.nombre.to_lowercase());
    // La configuración predeterminada siempre está primero y no tiene archivo
    lista.insert(0, (PathBuf::new(), Plantilla::predeterminada()));
    (lista, errores)
}

fn refrescar_plantillas(ui: &AppWindow, seleccionar: Option<&Path>) {
    let (lista, errores) = cargar_plantillas();
    let items = lista
        .iter()
        .enumerate()
        .map(|(i, (_, p))| PlantillaItem {
            nombre: s(&p.nombre),
            detalle: s(if i == 0 {
                tr!(
                    "Sin datos de cliente · {}, {} ronda, {} · no se puede eliminar",
                    p.borrado.metodo.descripcion(),
                    p.borrado.rondas,
                    p.borrado.verificacion.descripcion().to_lowercase()
                )
            } else {
                format!(
                    "{} · {}{}",
                    p.cliente.nombre,
                    p.borrado.metodo.descripcion(),
                    if p.logo_jpg_base64.is_some() {
                        tr!(" · con logo")
                    } else {
                        ""
                    }
                )
            }),
        })
        .collect();
    let sel = seleccionar
        .and_then(|r| lista.iter().position(|(ruta, _)| ruta == r))
        .map(|i| i as i32)
        .unwrap_or_else(|| {
            let actual = ui.get_plantilla_sel();
            if actual >= 0 && (actual as usize) < lista.len() {
                actual
            } else {
                0
            }
        });
    ui.set_plantillas(modelo(items));
    ui.set_plantilla_sel(sel);
    con_estado(|e| e.plantillas = lista);
    if !errores.is_empty() {
        mensaje(
            ui,
            tr!("Plantillas no válidas: {}", errores.join("; ")),
            true,
        );
    }
}

fn plantilla_seleccionada(ui: &AppWindow) -> Option<Plantilla> {
    let i = ui.get_plantilla_sel();
    if i < 0 {
        return None;
    }
    con_estado(|e| e.plantillas.get(i as usize).map(|(_, p)| p.clone()))
}

fn mostrar_logo(ui: &AppWindow, jpg: Option<&[u8]>) {
    match jpg.and_then(|b| logo::a_imagen_slint(b).ok()) {
        Some(img) => {
            ui.set_f_logo(img);
            ui.set_f_tiene_logo(true);
        }
        None => ui.set_f_tiene_logo(false),
    }
}

fn plantilla_a_formulario(ui: &AppWindow, p: &Plantilla) {
    ui.set_f_nombre(s(&p.nombre));
    ui.set_f_org_nombre(s(&p.organizacion.nombre));
    ui.set_f_org_direccion(s(&p.organizacion.direccion));
    ui.set_f_org_contacto(s(&p.organizacion.contacto));
    ui.set_f_org_telefono(s(&p.organizacion.telefono));
    ui.set_f_cli_nombre(s(&p.cliente.nombre));
    ui.set_f_cli_direccion(s(&p.cliente.direccion));
    ui.set_f_cli_contacto(s(&p.cliente.contacto));
    ui.set_f_cli_telefono(s(&p.cliente.telefono));
    ui.set_f_tecnico(s(&p.tecnico));
    ui.set_f_metodo(
        Metodo::TODOS
            .iter()
            .position(|m| *m == p.borrado.metodo)
            .unwrap_or(0) as i32,
    );
    ui.set_f_rondas(p.borrado.rondas as i32);
    ui.set_f_verificacion(
        Verificacion::TODAS
            .iter()
            .position(|v| *v == p.borrado.verificacion)
            .unwrap_or(1) as i32,
    );
    ui.set_f_blanqueo(p.borrado.blanqueo_final);
    ui.set_f_mostrar_serial(p.certificado.mostrar_serial_equipo);
    let logo = p.logo().ok().flatten();
    mostrar_logo(ui, logo.as_deref());
    con_estado(|e| e.logo = logo);
}

fn formulario_a_plantilla(ui: &AppWindow) -> coredata_wipe_core::Result<Plantilla> {
    let t = |x: SharedString| x.trim().to_string();
    let mut p = Plantilla::ejemplo();
    p.nombre = t(ui.get_f_nombre());
    p.organizacion = Contacto {
        nombre: t(ui.get_f_org_nombre()),
        direccion: t(ui.get_f_org_direccion()),
        contacto: t(ui.get_f_org_contacto()),
        telefono: t(ui.get_f_org_telefono()),
    };
    p.cliente = Contacto {
        nombre: t(ui.get_f_cli_nombre()),
        direccion: t(ui.get_f_cli_direccion()),
        contacto: t(ui.get_f_cli_contacto()),
        telefono: t(ui.get_f_cli_telefono()),
    };
    p.tecnico = t(ui.get_f_tecnico());
    p.borrado.metodo =
        Metodo::TODOS[(ui.get_f_metodo().max(0) as usize).min(Metodo::TODOS.len() - 1)];
    p.borrado.rondas = ui.get_f_rondas().clamp(1, 35) as u32;
    p.borrado.verificacion = Verificacion::TODAS
        [(ui.get_f_verificacion().max(0) as usize).min(Verificacion::TODAS.len() - 1)];
    p.borrado.blanqueo_final = ui.get_f_blanqueo();
    p.certificado.mostrar_serial_equipo = ui.get_f_mostrar_serial();
    p.logo_jpg_base64 = None;
    p.firma = None;
    if let Some(jpg) = con_estado(|e| e.logo.clone()) {
        p = p.con_logo(&jpg)?;
    }
    p.validar()?;
    if let Some(k) = clave() {
        p = p.firmar(&k)?;
    }
    Ok(p)
}

fn guardar_plantilla(ui: &AppWindow) -> coredata_wipe_core::Result<PathBuf> {
    let p = formulario_a_plantilla(ui)?;
    let dir = carpeta_plantillas();
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let ruta = dir.join(nombre_archivo_plantilla(&p.nombre));
    let anterior = con_estado(|e| {
        e.editando
            .and_then(|i| e.plantillas.get(i).map(|x| x.0.clone()))
    });
    let es_otra = anterior.as_ref() != Some(&ruta);
    if es_otra && ruta.exists() {
        return Err(Error::Plantilla(tr!(
            "ya existe una plantilla llamada «{}»; use otro nombre",
            p.nombre
        )));
    }
    std::fs::write(&ruta, p.a_json()?).map_err(|e| Error::io(&ruta, e))?;
    if let Some(a) = anterior.filter(|a| *a != ruta) {
        let _ = std::fs::remove_file(a);
    }
    Ok(ruta)
}

// ---------------------------------------------------------------------------
// Equipo

fn mostrar_diagnostico(ui: &AppWindow, inv: &Inventario, d: &Diagnostico) {
    let dato = |e: &str, v: String| Dato {
        etiqueta: s(e),
        valor: s(v),
    };
    ui.set_datos_equipo(modelo(vec![
        dato(
            tr!("Fabricante y modelo"),
            format!("{} {}", inv.fabricante, inv.modelo),
        ),
        dato(tr!("Serial"), inv.serial.clone()),
        dato(tr!("Procesador"), inv.cpu.clone()),
        dato(tr!("Memoria RAM"), gb(inv.ram_bytes)),
        dato(tr!("Windows"), inv.windows.clone()),
        dato(tr!("Nombre del equipo"), inv.nombre_equipo.clone()),
        dato(
            tr!("Batería"),
            inv.bateria
                .as_ref()
                .map(|b| {
                    format!(
                        "{}{}",
                        b.carga_pct.map(|c| format!("{c} %")).unwrap_or_default(),
                        match b.conectado_ac {
                            Some(true) => tr!(" · conectado"),
                            Some(false) => tr!(" · SIN cargador"),
                            None => "",
                        }
                    )
                })
                .unwrap_or_else(|| tr!("Sin batería").into()),
        ),
    ]));
    ui.set_datos_seguridad(modelo(vec![
        dato(tr!("Firmware"), inv.firmware.clone()),
        dato(
            tr!("Secure Boot"),
            match inv.secure_boot {
                Some(true) => tr!("Encendido").into(),
                Some(false) => tr!("Apagado").into(),
                None => tr!("Desconocido").into(),
            },
        ),
        dato(tr!("Arranque del borrado"), d.compatibilidad.descripcion()),
        dato(
            tr!("BitLocker en C:"),
            inv.bitlocker
                .as_ref()
                .map(|b| tr!("Protección {} · {}", b.proteccion, b.estado_volumen))
                .unwrap_or_else(|| tr!("No disponible").into()),
        ),
        dato(
            tr!("Espacio para la partición"),
            if inv.disco_libre_bytes >= 514 * 1024 * 1024 {
                tr!(
                    "{} sin asignar en el disco (no se reduce C:)",
                    gb(inv.disco_libre_bytes)
                )
            } else {
                tr!("C: se puede reducir {}", gb(inv.c_reducible_bytes))
            },
        ),
        dato(tr!("Memoria USB"), {
            let usb: Vec<String> = inv
                .discos
                .iter()
                .filter(|dk| dk.bus.eq_ignore_ascii_case("USB"))
                .map(|dk| match &dk.sistemas_archivos {
                    Some(s) if s.is_empty() => format!("{} · {}", dk.modelo, tr!("sin formato")),
                    Some(s) => format!("{} · {}", dk.modelo, s.join(", ")),
                    None => dk.modelo.clone(),
                })
                .collect();
            if usb.is_empty() {
                tr!("Ninguna conectada").to_string()
            } else {
                usb.join(" | ")
            }
        }),
    ]));
    ui.set_discos(modelo(
        inv.discos
            .iter()
            .filter(|dk| !dk.bus.eq_ignore_ascii_case("USB"))
            .map(|dk| {
                dato(
                    &tr!("Disco {}", dk.numero),
                    tr!(
                        "{} · {} · {} {} · serial {}",
                        dk.modelo,
                        gb(dk.tamano_bytes),
                        dk.bus,
                        dk.tipo_medio,
                        if dk.serial.is_empty() {
                            "—"
                        } else {
                            &dk.serial
                        }
                    ),
                )
            })
            .collect(),
    ));
    ui.set_problemas(modelo(
        d.problemas
            .iter()
            .map(|p| ProblemaItem {
                bloqueo: p.nivel == Nivel::Bloqueo,
                mensaje: s(&p.mensaje),
            })
            .collect(),
    ));
    ui.set_apto(d.apto);
    ui.set_veredicto(s(if d.apto {
        tr!(
            "{} {} · verificación antes de borrar: {}. {}.",
            inv.fabricante,
            inv.modelo,
            Identidad::de_inventario(inv).descripcion(),
            d.compatibilidad.descripcion()
        )
    } else {
        tr!(
            "{} bloqueo(s) impiden programar el borrado.",
            d.bloqueos().len()
        )
    }));
    ui.set_serial_detectado(s(&inv.serial));
    ui.set_diagnostico_listo(true);
}

fn obtener_inventario(
    demo: bool,
    al_evento: &mut dyn FnMut(&str),
) -> coredata_wipe_core::Result<Inventario> {
    if demo {
        let texto = match std::env::var_os("CDWIPE_INVENTARIO") {
            Some(r) => std::fs::read_to_string(&r).map_err(|e| Error::io(Path::new(&r), e))?,
            None => INVENTARIO_DEMO.to_string(),
        };
        // Simula el avance para ver la interfaz fuera de Windows
        let pausa: u64 = std::env::var("CDWIPE_DEMO_PAUSA_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(350);
        for (clave, _) in PASOS_REVISION.iter().skip(1) {
            al_evento(&format!("INICIO {clave}"));
            std::thread::sleep(std::time::Duration::from_millis(pausa));
            al_evento(&format!("FIN {clave} {pausa}"));
        }
        Ok(serde_json::from_str(&texto)?)
    } else {
        platform::inventario_con_progreso(al_evento)
    }
}

/// Evalúa el inventario guardado con los bloqueos omitidos y actualiza la vista.
fn aplicar_diagnostico(ui: &AppWindow) {
    let Some((inv, omitir)) = con_estado(|e| e.inventario.clone().map(|i| (i, e.omitir.clone())))
    else {
        return;
    };
    let base = preflight::evaluar(&inv, None);
    let d = preflight::evaluar_omitiendo(&inv, None, &omitir);
    let omitibles = if omitir.is_empty() {
        base.bloqueos_omitibles()
    } else {
        omitir.clone()
    };
    ui.set_puede_omitir(base.solo_bloqueos_omitibles() || !omitir.is_empty());
    ui.set_omitir_texto(s(tr!(
        "Se omitirá: {}. Quedará registrado en la hoja de vida.",
        omitibles
            .iter()
            .map(|c| match c.as_str() {
                "sin_identidad" => tr!("la verificación de identidad del equipo en el arranque"),
                "ram_insuficiente" =>
                    tr!("el mínimo de RAM (si ShredOS no arranca, el equipo vuelve a Windows)"),
                "arranque_indeterminado" => tr!(
                    "la comprobación de Secure Boot (si no arranca, el equipo vuelve a Windows)"
                ),
                "sin_usb" => tr!(
                    "la memoria USB para los certificados (sin ella, la hoja de vida y los certificados se pierden)"
                ),
                "usb_sin_fat" => tr!(
                    "la memoria USB en FAT32 o exFAT (sin ella, la hoja de vida y los certificados se pierden)"
                ),
                otro => otro,
            })
            .collect::<Vec<_>>()
            .join("; ")
    )));
    let id = Identidad::de_inventario(&inv);
    let (etiqueta, valor) = id.confirmacion(&inv);
    ui.set_serial_obligatorio(id.tipo == TipoIdentidad::Serial);
    ui.set_identidad_texto(s(id.descripcion()));
    ui.set_confirmacion_etiqueta(s(etiqueta));
    ui.set_confirmacion_valor(s(valor));
    mostrar_diagnostico(ui, &inv, &d);
    con_estado(|e| e.diagnostico = Some(d));
}

/// Partes de la revisión, en el orden en que corren.
const PASOS_REVISION: [(&str, &str); 8] = [
    ("00_powershell", "Iniciar PowerShell"),
    ("01_secure_boot", "Secure Boot y llaves del firmware"),
    (
        "02_equipo",
        "Datos del equipo: fabricante, serial, procesador y RAM",
    ),
    ("03_particiones", "Particiones y espacio sin asignar"),
    (
        "04_reducir_c",
        "Cuánto se puede reducir C: (suele ser lo más lento)",
    ),
    ("05_bitlocker", "BitLocker"),
    ("06_discos", "Discos"),
    ("07_bateria", "Batería"),
];

thread_local! {
    static TEMPORIZADOR: slint::Timer = slint::Timer::default();
    static INICIO_REVISION: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

fn ruta_historial() -> PathBuf {
    platform::carpeta_datos().join("tiempos_revision.json")
}

/// Duraciones de las últimas revisiones completas en este equipo (ms).
fn historial_revisiones() -> Vec<u64> {
    std::fs::read_to_string(ruta_historial())
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<u64>>(&t).ok())
        .unwrap_or_default()
}

fn guardar_revision(ms: u64) {
    let mut h = historial_revisiones();
    h.push(ms);
    let desde = h.len().saturating_sub(5);
    let _ = std::fs::create_dir_all(platform::carpeta_datos());
    let _ = std::fs::write(
        ruta_historial(),
        serde_json::to_string(&h[desde..]).unwrap_or_default(),
    );
}

fn segundos(ms: u64) -> String {
    if ms >= 60_000 {
        format!("{} min {} s", ms / 60_000, (ms % 60_000) / 1000)
    } else if ms >= 10_000 {
        format!("{} s", ms / 1000)
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

fn reiniciar_pasos(ui: &AppWindow) {
    ui.set_pasos_revision(ModelRc::new(VecModel::from(
        PASOS_REVISION
            .iter()
            .enumerate()
            .map(|(i, (_, nombre))| PasoRevision {
                nombre: s(i18n::t(nombre)),
                estado: if i == 0 { 1 } else { 0 },
                tiempo: s(""),
            })
            .collect::<Vec<_>>(),
    )));
}

/// Aplica un evento `INICIO paso` o `FIN paso ms` del script de inventario.
fn evento_revision(ui: &AppWindow, evento: &str) {
    let m = ui.get_pasos_revision();
    let mut partes = evento.split_whitespace();
    let (tipo, clave) = (partes.next().unwrap_or(""), partes.next().unwrap_or(""));
    let Some(i) = PASOS_REVISION.iter().position(|(c, _)| *c == clave) else {
        return;
    };
    // El primer evento confirma que PowerShell ya arrancó
    if let Some(mut p0) = m.row_data(0) {
        if p0.estado != 2 {
            let ms = INICIO_REVISION
                .with(|c| c.get())
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(0);
            p0.estado = 2;
            p0.tiempo = s(segundos(ms));
            m.set_row_data(0, p0);
        }
    }
    if let Some(mut p) = m.row_data(i) {
        match tipo {
            "INICIO" => p.estado = 1,
            "FIN" => {
                p.estado = 2;
                let ms: u64 = partes.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                p.tiempo = s(segundos(ms));
            }
            _ => {}
        }
        m.set_row_data(i, p);
    }
}

fn actualizar_reloj(ui: &AppWindow) {
    let Some(inicio) = INICIO_REVISION.with(|c| c.get()) else {
        return;
    };
    let ms = inicio.elapsed().as_millis() as u64;
    ui.set_revision_transcurrido(s(segundos(ms)));
    let h = historial_revisiones();
    ui.set_revision_estimado(s(if h.is_empty() {
        tr!("Primera revisión en este equipo: puede tardar hasta un minuto, sobre todo si hay que calcular cuánto se puede reducir C:. Puede seguir trabajando en otras pantallas mientras termina.").to_string()
    } else {
        let promedio = h.iter().sum::<u64>() / h.len() as u64;
        if ms < promedio {
            tr!("En este equipo suele tardar unos {}; faltan unos {}.",
                segundos(promedio),
                segundos(promedio - ms)
            )
        } else {
            tr!("En este equipo suele tardar unos {}; esta vez va más lenta, pero sigue avanzando.",
                segundos(promedio)
            )
        }
    }));
}

fn diagnosticar(ui: &AppWindow) {
    ui.set_diagnosticando(true);
    ui.set_diagnostico_listo(false);
    mensaje(ui, "", false);
    reiniciar_pasos(ui);
    INICIO_REVISION.with(|c| c.set(Some(std::time::Instant::now())));
    actualizar_reloj(ui);
    let d = ui.as_weak();
    TEMPORIZADOR.with(|t| {
        t.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(500),
            move || {
                if let Some(ui) = d.upgrade() {
                    actualizar_reloj(&ui);
                }
            },
        )
    });
    let demo = con_estado(|e| e.demo);
    let debil = ui.as_weak();
    std::thread::spawn(move || {
        let inicio = std::time::Instant::now();
        let d2 = debil.clone();
        let mut al_evento = move |ev: &str| {
            let ev = ev.to_string();
            let d3 = d2.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = d3.upgrade() {
                    evento_revision(&ui, &ev);
                }
            });
        };
        let r = obtener_inventario(demo, &mut al_evento);
        let total = inicio.elapsed().as_millis() as u64;
        if let Ok(inv) = &r {
            guardar_revision(total);
            let partes: Vec<String> = inv
                .tiempos_ms
                .iter()
                .map(|(k, v)| format!("{} {v} ms", k.get(3..).unwrap_or(k)))
                .collect();
            registrar_en_disco(
                &format!(
                    "Revisión del equipo en {:.1} s{}",
                    total as f64 / 1000.0,
                    if partes.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", partes.join(", "))
                    }
                ),
                0,
            );
        }
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = debil.upgrade() else { return };
            TEMPORIZADOR.with(|t| t.stop());
            INICIO_REVISION.with(|c| c.set(None));
            ui.set_diagnosticando(false);
            match r {
                Ok(inv) => {
                    con_estado(|e| {
                        e.inventario = Some(inv);
                        e.omitir.clear();
                    });
                    ui.set_omitir_bloqueos(false);
                    aplicar_diagnostico(&ui);
                }
                Err(Error::Cancelado) => {
                    ui.set_diagnostico_listo(false);
                    mensaje(
                        &ui,
                        tr!("Revisión cancelada. Pulse «Volver a revisar» para empezar de nuevo."),
                        false,
                    );
                }
                Err(e) => {
                    ui.set_diagnostico_listo(false);
                    mensaje(&ui, tr!("No se pudo revisar el equipo: {}", e), true);
                }
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Trabajo, informe y preparación

fn trabajo_de_formulario(ui: &AppWindow) -> coredata_wipe_core::Result<Trabajo> {
    let opcional = |x: SharedString| {
        let t = x.trim().to_string();
        (!t.is_empty()).then_some(t)
    };
    let serial = normalizar_serial(&ui.get_t_serial());
    let por_serial = con_estado(|e| {
        e.inventario
            .as_ref()
            .map(|i| Identidad::de_inventario(i).tipo == TipoIdentidad::Serial)
    })
    .unwrap_or(true);
    let t = Trabajo {
        orden_trabajo: ui.get_t_orden().trim().to_string(),
        etiqueta_activo: opcional(ui.get_t_etiqueta()),
        serial_manual: !por_serial && !serial.is_empty(),
        serial_esperado: serial,
        destino: opcional(ui.get_t_destino()),
        observaciones: opcional(ui.get_t_observaciones()),
    };
    t.validar()?;
    Ok(t)
}

fn generar_informe(ui: &AppWindow) -> coredata_wipe_core::Result<PathBuf> {
    let plantilla = plantilla_seleccionada(ui)
        .ok_or_else(|| Error::Plantilla(tr!("no hay plantilla seleccionada").into()))?;
    let trabajo = trabajo_de_formulario(ui)?;
    let (inv, version) = con_estado(|e| {
        (
            e.inventario.clone(),
            e.paquete.as_ref().map(|p| p.version_shredos.clone()),
        )
    });
    let inv = inv.ok_or_else(|| Error::Trabajo(tr!("primero revise el equipo").into()))?;
    let omitir = con_estado(|e| e.omitir.clone());
    let diag = preflight::evaluar_omitiendo(&inv, Some(&trabajo.serial_esperado), &omitir);
    let pdf = informe_pdf::generar(&informe_pdf::DatosInforme {
        plantilla: &plantilla,
        trabajo: &trabajo,
        inventario: &inv,
        diagnostico: &diag,
        version_shredos: version.as_deref(),
        fecha: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
    });
    let dir = carpeta_informes();
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let ruta = dir.join(informe_pdf::nombre_archivo(&trabajo.orden_trabajo));
    std::fs::write(&ruta, pdf).map_err(|e| Error::io(&ruta, e))?;
    con_estado(|e| e.informe_pdf = Some(ruta.clone()));
    Ok(ruta)
}

fn agregar_registro(ui: &AppWindow, texto: &str, tipo: i32) {
    registrar_en_disco(texto, tipo);
    let m = ui.get_registro();
    if let Some(v) = m.as_any().downcast_ref::<VecModel<LineaRegistro>>() {
        v.push(LineaRegistro {
            texto: s(texto),
            tipo,
        });
    }
}

/// Copia en disco para soporte remoto: %ProgramData%\CoreDataWipe\registro.log
fn registrar_en_disco(texto: &str, tipo: i32) {
    {
        use std::io::Write;
        let dir = platform::carpeta_datos();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("registro.log"))
        {
            let marca = ["", "OK ", "ERROR "][tipo.clamp(0, 2) as usize];
            let _ = writeln!(
                f,
                "{} {marca}{texto}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
            );
        }
    }
}

fn registrar_desde_hilo(debil: &slint::Weak<AppWindow>, texto: String, tipo: i32) {
    let d = debil.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = d.upgrade() {
            agregar_registro(&ui, &texto, tipo);
        }
    });
}

fn segundos_reinicio(indice: i32) -> Option<u32> {
    match indice {
        0 => Some(60),
        1 => Some(300),
        _ => None,
    }
}

fn preparar_equipo(ui: &AppWindow) {
    let datos = (|| -> coredata_wipe_core::Result<_> {
        let plantilla = plantilla_seleccionada(ui)
            .ok_or_else(|| Error::Plantilla(tr!("no hay plantilla seleccionada").into()))?;
        let trabajo = trabajo_de_formulario(ui)?;
        let (inv, paquete, demo) =
            con_estado(|e| (e.inventario.clone(), e.paquete.clone(), e.demo));
        let inv = inv.ok_or_else(|| Error::Trabajo(tr!("primero revise el equipo").into()))?;
        let paquete = paquete
            .ok_or_else(|| Error::Paquete(tr!("no se encontró el sistema de borrado").into()))?;
        Ok((plantilla, trabajo, inv, paquete, demo))
    })();
    let omitir = con_estado(|e| e.omitir.clone());
    let (plantilla, trabajo, inv_inicial, paquete, demo) = match datos {
        Ok(d) => d,
        Err(e) => {
            mensaje(ui, e.to_string(), true);
            return;
        }
    };
    let reinicio = segundos_reinicio(ui.get_c_reinicio());
    ui.set_registro(ModelRc::new(VecModel::<LineaRegistro>::default()));
    ui.set_ejecucion_estado(0);
    ui.set_reinicio_pendiente(false);
    ui.set_paso_maximo(5);
    ui.set_pagina(5);
    mensaje(ui, "", false);

    let debil = ui.as_weak();
    std::thread::spawn(move || {
        let log = |t: &str| registrar_desde_hilo(&debil, t.to_string(), 0);
        let resultado = (|| -> coredata_wipe_core::Result<(Option<String>, bool)> {
            log(tr!("Verificando la integridad del sistema de borrado..."));
            let paquete = bootpkg::verificar(&paquete.raiz)?;
            log(tr!("Revisando el equipo de nuevo antes de modificarlo..."));
            let inv = if demo {
                inv_inicial
            } else {
                platform::inventario()?
            };
            let diag = preflight::evaluar_omitiendo(&inv, Some(&trabajo.serial_esperado), &omitir);
            if !diag.apto {
                return Err(Error::Bloqueado(
                    diag.bloqueos()
                        .iter()
                        .map(|p| p.mensaje.as_str())
                        .collect::<Vec<_>>()
                        .join(" | "),
                ));
            }
            log(tr!(
                "Generando la configuración del borrado y la hoja de vida..."
            ));
            let plan = plan::construir(&plantilla, &trabajo, &paquete, &inv, &diag)?;
            let informe;
            if demo {
                let dir = platform::carpeta_datos().join("simulacion");
                let _ = std::fs::remove_dir_all(&dir);
                log(tr!("Modo demostración: se escriben los archivos en una carpeta en lugar del disco."));
                let (esp, part) = preparar::simular(&plan, &dir)?;
                log(&tr!(
                    "{} KB para la partición EFI y {} MB para la partición CDWIPE en {}",
                    esp / 1024,
                    part / (1024 * 1024),
                    dir.display()
                ));
                let pdf = carpeta_informes().join(&plan.nombre_informe_pdf);
                if let Some(p) = pdf.parent() {
                    std::fs::create_dir_all(p).map_err(|e| Error::io(p, e))?;
                }
                std::fs::write(&pdf, &plan.informe_previo_pdf).map_err(|e| Error::io(&pdf, e))?;
                informe = Some(pdf.display().to_string());
            } else {
                let bitlocker = inv
                    .bitlocker
                    .as_ref()
                    .is_some_and(|b| b.proteccion.eq_ignore_ascii_case("On"));
                let mut log_mut = |t: &str| log(t);
                let mut estado = preparar::preparar(&plan, &trabajo, bitlocker, &mut log_mut)?;
                informe = estado.informe_pdf.clone();
                if let Some(seg) = reinicio {
                    platform::reiniciar(seg)?;
                    estado.reinicio_programado = true;
                    estado.guardar()?;
                }
            }
            Ok((informe, reinicio.is_some() && !demo))
        })();

        let d = debil.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = d.upgrade() else { return };
            match resultado {
                Ok((informe, reinicia)) => {
                    if let Some(r) = &informe {
                        con_estado(|e| e.informe_pdf = Some(PathBuf::from(r)));
                    }
                    agregar_registro(&ui, tr!("Equipo preparado"), 1);
                    ui.set_ejecucion_estado(1);
                    ui.set_reinicio_pendiente(reinicia);
                    ui.set_ejecucion_titulo(s(tr!("Equipo preparado para el borrado")));
                    let texto = if demo {
                        tr!("Modo demostración: no se modificó el equipo. Revise la carpeta de simulación y la hoja de vida.").to_string()
                    } else {
                        match reinicio {
                            Some(seg) => tr!("Windows se reiniciará en {} y comenzará el borrado. Deje conectada la memoria USB para los certificados.",
                                if seg >= 120 { tr!("{} minutos", seg / 60) } else { tr!("{} segundos", seg) }
                            ),
                            None => tr!("El borrado comenzará en el próximo reinicio. Para cancelarlo use «Deshacer la preparación».").into(),
                        }
                    };
                    ui.set_ejecucion_texto(s(texto));
                    actualizar_pendiente(&ui);
                }
                Err(e) => {
                    agregar_registro(&ui, &e.to_string(), 2);
                    ui.set_ejecucion_estado(2);
                    ui.set_ejecucion_titulo(s(tr!("No se pudo preparar el equipo")));
                    ui.set_ejecucion_texto(s(tr!("{}\n\nSi alcanzó a modificar algo, use «Deshacer lo que se alcanzó a hacer» para dejar el equipo como estaba.", e
                    )));
                }
            }
        });
    });
}

fn deshacer(ui: &AppWindow) {
    let demo = con_estado(|e| e.demo);
    ui.set_registro(ModelRc::new(VecModel::<LineaRegistro>::default()));
    ui.set_ejecucion_estado(0);
    ui.set_reinicio_pendiente(false);
    ui.set_pagina(5);
    let debil = ui.as_weak();
    std::thread::spawn(move || {
        let log = |t: &str| registrar_desde_hilo(&debil, t.to_string(), 0);
        let r = if demo {
            log(tr!("Modo demostración: se borra la carpeta de simulación."));
            let _ = std::fs::remove_dir_all(platform::carpeta_datos().join("simulacion"));
            Ok(true)
        } else {
            if platform::cancelar_reinicio().is_ok() {
                log(tr!("Reinicio programado cancelado"));
            }
            let mut log_mut = |t: &str| log(t);
            preparar::deshacer(&mut log_mut)
        };
        let d = debil.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = d.upgrade() else { return };
            match r {
                Ok(hubo) => {
                    agregar_registro(&ui, tr!("Listo"), 1);
                    ui.set_ejecucion_estado(3);
                    ui.set_ejecucion_titulo(s(tr!("Preparación revertida")));
                    ui.set_ejecucion_texto(s(if hubo {
                        tr!("Se quitó la entrada de arranque y la partición CDWIPE. El equipo arrancará Windows normalmente.")
                    } else {
                        tr!("No había una preparación pendiente en este equipo.")
                    }));
                }
                Err(e) => {
                    agregar_registro(&ui, &e.to_string(), 2);
                    ui.set_ejecucion_estado(2);
                    ui.set_ejecucion_titulo(s(tr!("No se pudo revertir por completo")));
                    ui.set_ejecucion_texto(s(e.to_string()));
                }
            }
            actualizar_pendiente(&ui);
        });
    });
}

fn actualizar_pendiente(ui: &AppWindow) {
    if con_estado(|e| e.demo) {
        ui.set_hay_pendiente(false);
        return;
    }
    match EstadoTrabajo::cargar() {
        Ok(Some(e)) => {
            ui.set_hay_pendiente(true);
            ui.set_pendiente_texto(s(tr!("Orden {} (serial {}), preparada el {}. Si el borrado no empezó, puede reiniciar ahora o deshacer la preparación.",
                e.orden_trabajo,
                e.serial,
                e.fecha.get(..16).unwrap_or(&e.fecha).replace('T', " ")
            )));
            if let Some(p) = e.informe_pdf {
                con_estado(|st| st.informe_pdf = Some(PathBuf::from(p)));
            }
        }
        _ => ui.set_hay_pendiente(false),
    }
}

fn verificar_paquete(ui: &AppWindow) {
    ui.set_paquete_verificando(true);
    ui.set_paquete_estado(s(tr!("Comprobando la integridad de los archivos...")));
    let debil = ui.as_weak();
    std::thread::spawn(move || {
        let ruta = bootpkg::ruta_predeterminada();
        let cache = platform::carpeta_datos().join("paquete_verificado.txt");
        let r = bootpkg::verificar_con_cache(&ruta, &cache);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = debil.upgrade() else { return };
            ui.set_paquete_verificando(false);
            match r {
                Ok(p) => {
                    ui.set_paquete_ok(true);
                    ui.set_paquete_estado(s(tr!("ShredOS {} con arranque firmado (shim de Microsoft, GRUB y Linux de Debian). Integridad verificada.",
                        p.version_shredos
                    )));
                    con_estado(|e| e.paquete = Some(p));
                }
                Err(e) => {
                    ui.set_paquete_ok(false);
                    ui.set_paquete_estado(s(tr!(
                        "{}. Reinstale CoreData Wipe. Carpeta esperada: {}",
                        e,
                        ruta.display()
                    )));
                }
            }
        });
    });
}

fn buscar_actualizacion(ui: &AppWindow) {
    if std::env::var_os("CDWIPE_SIN_ACTUALIZACIONES").is_some()
        || (!cfg!(windows) && std::env::var_os("CDWIPE_SIMULAR_ACTUALIZACION").is_none())
    {
        return;
    }
    let debil = ui.as_weak();
    std::thread::spawn(move || {
        let r = actualizacion::buscar();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = debil.upgrade() else { return };
            match r {
                Ok(Some(p)) => {
                    registrar_en_disco(
                        &tr!("Hay una versión nueva publicada: {}", p.version_limpia()),
                        0,
                    );
                    let peso = p
                        .instalador()
                        .map(|a| tr!(" El instalador pesa {} MB.", a.tamano / (1024 * 1024)))
                        .unwrap_or_default();
                    ui.set_actualizacion_texto(s(tr!("Está disponible la versión {} (usted tiene la {}).{}{}",
                        p.version_limpia(),
                        coredata_wipe_core::VERSION,
                        peso,
                        if p.instalable() {
                            tr!(" Al actualizar se descarga desde GitHub, se comprueba su suma SHA-256 y se instala; las plantillas y los informes se conservan.")
                        } else {
                            tr!(" Descárguela desde la página de la publicación.")
                        }
                    )));
                    ui.set_actualizacion_instalable(p.instalable());
                    ui.set_actualizacion_disponible(true);
                    con_estado(|e| e.actualizacion = Some(p));
                }
                Ok(None) => {}
                Err(e) => registrar_en_disco(&tr!("No se pudo buscar actualizaciones: {}", e), 0),
            }
        });
    });
}

fn resumen_confirmacion(ui: &AppWindow) {
    let p = plantilla_seleccionada(ui);
    let inv = con_estado(|e| e.inventario.clone());
    let dato = |e: &str, v: String| Dato {
        etiqueta: s(e),
        valor: s(v),
    };
    let mut filas = Vec::new();
    if let Some(p) = &p {
        filas.push(dato(tr!("Cliente"), p.cliente.nombre.clone()));
        filas.push(dato(
            tr!("Método"),
            tr!(
                "{} · {} ronda(s) · {}",
                p.borrado.metodo.descripcion(),
                p.borrado.rondas,
                p.borrado.verificacion.descripcion()
            ),
        ));
    }
    filas.push(dato(tr!("Orden de trabajo"), ui.get_t_orden().to_string()));
    if let Some(inv) = &inv {
        filas.push(dato(
            tr!("Equipo"),
            format!("{} {}", inv.fabricante, inv.modelo),
        ));
        filas.push(dato(
            tr!("Verificación antes de borrar"),
            Identidad::de_inventario(inv).descripcion(),
        ));
        let internos: Vec<_> = inv
            .discos
            .iter()
            .filter(|d| !d.bus.eq_ignore_ascii_case("USB"))
            .collect();
        filas.push(dato(
            tr!("Discos que se borrarán"),
            format!(
                "{} ({})",
                internos.len(),
                internos
                    .iter()
                    .map(|d| format!("{} {}", d.modelo, gb(d.tamano_bytes)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    ui.set_resumen(modelo(filas));
}

fn ir(ui: &AppWindow, destino: i32) {
    mensaje(ui, "", false);
    match destino {
        2 => {
            if plantilla_seleccionada(ui).is_none() {
                mensaje(ui, tr!("Seleccione una plantilla."), true);
                return;
            }
            ui.set_editando(false);
            let ya = con_estado(|e| e.inventario.is_some());
            if !ya && !ui.get_diagnosticando() {
                diagnosticar(ui);
            }
        }
        3 => {
            if !ui.get_apto() {
                return;
            }
            if ui.get_t_serial().is_empty() && ui.get_serial_obligatorio() {
                ui.set_t_serial(ui.get_serial_detectado());
            }
        }
        4 => {
            if let Err(e) = trabajo_de_formulario(ui) {
                mensaje(ui, e.to_string(), true);
                return;
            }
            resumen_confirmacion(ui);
            ui.set_c_serial(s(""));
            ui.set_c_acepto(false);
            ui.set_c_serial_coincide(false);
        }
        _ => {}
    }
    if destino == 0 {
        actualizar_pendiente(ui);
    }
    ui.set_paso_maximo(ui.get_paso_maximo().max(destino));
    ui.set_pagina(destino);
}

// ---------------------------------------------------------------------------

fn ruta_preferencia_idioma() -> PathBuf {
    platform::carpeta_datos().join("idioma.txt")
}

fn leer_preferencia_idioma() -> Option<String> {
    std::fs::read_to_string(ruta_preferencia_idioma()).ok()
}

/// Cambia los textos de la ventana (los `@tr` de Slint) y el selector del diálogo «Acerca de».
fn aplicar_idioma_interfaz(ui: &AppWindow, idioma: Idioma) {
    let codigo = match idioma {
        Idioma::Espanol => "",
        Idioma::Ingles => "en",
    };
    if let Err(e) = slint::select_bundled_translation(codigo) {
        eprintln!("no se pudo seleccionar el idioma {codigo}: {e}");
    }
    ui.set_idioma(match idioma {
        Idioma::Espanol => 0,
        Idioma::Ingles => 1,
    });
}

/// Textos que arma el código en Rust y no se recalculan solos al cambiar de idioma.
fn refrescar_textos(ui: &AppWindow) {
    ui.set_metodos(modelo(
        Metodo::TODOS.iter().map(|m| s(m.descripcion())).collect(),
    ));
    ui.set_verificaciones(modelo(
        Verificacion::TODAS
            .iter()
            .map(|v| s(v.descripcion()))
            .collect(),
    ));
    refrescar_plantillas(ui, None);
    verificar_paquete(ui);
}

fn main() -> Result<(), slint::PlatformError> {
    std::panic::set_hook(Box::new(|info| {
        let ruta = platform::carpeta_datos().join("error.log");
        let _ = std::fs::create_dir_all(platform::carpeta_datos());
        let _ = std::fs::write(&ruta, format!("{}\n{info}\n", chrono::Local::now()));
        eprintln!("{info}");
    }));

    let idioma = i18n::detectar(leer_preferencia_idioma().as_deref());
    i18n::establecer(idioma);
    let ui = AppWindow::new()?;
    aplicar_idioma_interfaz(&ui, idioma);
    let demo = !cfg!(windows) || std::env::var_os("CDWIPE_DEMO").is_some();
    con_estado(|e| e.demo = demo);
    ui.set_version(s(coredata_wipe_core::VERSION));
    ui.set_modo_demo(demo);
    ui.set_registro(ModelRc::new(VecModel::<LineaRegistro>::default()));
    refrescar_textos(&ui);
    actualizar_pendiente(&ui);
    buscar_actualizacion(&ui);
    // La revisión del equipo empieza de una vez, en segundo plano: cuando el técnico
    // llega a ese paso, normalmente ya terminó.
    diagnosticar(&ui);

    let d = ui.as_weak();
    ui.on_ver_novedades(move || {
        let Some(ui) = d.upgrade() else { return };
        let url =
            con_estado(|e| e.actualizacion.as_ref().map(|p| p.url.clone())).unwrap_or_else(|| {
                format!("https://github.com/{}/releases", actualizacion::REPOSITORIO)
            });
        abrir_url(&url);
        mensaje(&ui, "", false);
    });

    let d = ui.as_weak();
    ui.on_actualizar(move || {
        let Some(ui) = d.upgrade() else { return };
        let Some(p) = con_estado(|e| e.actualizacion.clone()) else { return };
        if ui.get_pagina() == 5 && ui.get_ejecucion_estado() == 0 {
            mensaje(&ui, tr!("Espere a que termine la preparación antes de actualizar."), true);
            return;
        }
        let confirmado = rfd::MessageDialog::new()
            .set_title(tr!("Actualizar CoreData Wipe"))
            .set_description(tr!("Se descargará la versión {} desde GitHub, se comprobará su suma SHA-256 y se abrirá el instalador. CoreData Wipe se cerrará para que la instalación pueda continuar. ¿Actualizar ahora?",
                p.version_limpia()
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if confirmado != rfd::MessageDialogResult::Yes {
            return;
        }
        if con_estado(|e| e.demo) {
            mensaje(&ui, tr!("Modo demostración: aquí se descargaría e instalaría la versión nueva."), false);
            return;
        }
        ui.set_actualizando(true);
        mensaje(&ui, tr!("Descargando la actualización..."), false);
        let debil = ui.as_weak();
        std::thread::spawn(move || {
            let r = actualizacion::descargar_e_instalar(&p);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = debil.upgrade() else { return };
                ui.set_actualizando(false);
                match r {
                    Ok(ruta) => {
                        registrar_en_disco(&tr!("Actualización verificada; se abre el instalador {}", ruta), 1);
                        let _ = slint::quit_event_loop();
                    }
                    Err(e) => {
                        registrar_en_disco(&tr!("No se pudo actualizar: {}", e), 2);
                        mensaje(&ui, tr!("No se pudo actualizar: {}", e), true);
                    }
                }
            });
        });
    });

    let d = ui.as_weak();
    ui.on_ir(move |i| {
        if let Some(ui) = d.upgrade() {
            ir(&ui, i);
        }
    });

    let d = ui.as_weak();
    ui.on_idioma_cambiado(move |i| {
        let Some(ui) = d.upgrade() else { return };
        let idioma = if i == 1 {
            Idioma::Ingles
        } else {
            Idioma::Espanol
        };
        i18n::establecer(idioma);
        aplicar_idioma_interfaz(&ui, idioma);
        let _ = std::fs::create_dir_all(platform::carpeta_datos());
        let _ = std::fs::write(ruta_preferencia_idioma(), idioma.codigo());
        refrescar_textos(&ui);
        // Se vuelve a pintar la revisión ya hecha en el idioma nuevo, conservando
        // los bloqueos que el técnico decidió omitir; no se revisa de nuevo.
        if !ui.get_diagnosticando() {
            aplicar_diagnostico(&ui);
        }
    });

    let d = ui.as_weak();
    ui.on_nueva_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        let mut p = Plantilla::ejemplo();
        p.nombre = String::new();
        p.organizacion = Contacto::prestador_ejemplo();
        p.cliente = Contacto {
            nombre: String::new(),
            direccion: String::new(),
            contacto: String::new(),
            telefono: String::new(),
        };
        p.tecnico = String::new();
        plantilla_a_formulario(&ui, &p);
        con_estado(|e| e.editando = None);
        ui.set_editando_nueva(true);
        ui.set_editando(true);
    });

    let d = ui.as_weak();
    ui.on_editar_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        let i = ui.get_plantilla_sel();
        if let Some(mut p) = plantilla_seleccionada(&ui) {
            if i == 0 {
                // La predeterminada no se modifica: se parte de ella para crear una nueva
                p.nombre = String::new();
                plantilla_a_formulario(&ui, &p);
                con_estado(|e| e.editando = None);
                ui.set_editando_nueva(true);
            } else {
                plantilla_a_formulario(&ui, &p);
                con_estado(|e| e.editando = Some(i as usize));
                ui.set_editando_nueva(false);
            }
            ui.set_editando(true);
        }
    });

    let d = ui.as_weak();
    ui.on_duplicar_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        if let Some(mut p) = plantilla_seleccionada(&ui) {
            p.nombre = tr!("{} (copia)", p.nombre);
            plantilla_a_formulario(&ui, &p);
            con_estado(|e| e.editando = None);
            ui.set_editando_nueva(true);
            ui.set_editando(true);
        }
    });

    let d = ui.as_weak();
    ui.on_guardar_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        match guardar_plantilla(&ui) {
            Ok(ruta) => {
                ui.set_editando(false);
                refrescar_plantillas(&ui, Some(&ruta));
                mensaje(&ui, tr!("Plantilla guardada."), false);
                // El inventario no cambia, pero la hoja de vida sí: se vuelve a generar al pedirla.
                con_estado(|e| e.informe_pdf = None);
                ui.set_informe_ruta(s(""));
            }
            Err(e) => mensaje(&ui, tr!("No se guardó: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_cancelar_edicion(move || {
        if let Some(ui) = d.upgrade() {
            ui.set_editando(false);
            mensaje(&ui, "", false);
        }
    });

    let d = ui.as_weak();
    ui.on_importar_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        let Some(origen) = rfd::FileDialog::new()
            .set_title(tr!("Importar plantilla"))
            .add_filter(tr!("Plantilla CoreData Wipe"), &["cdwipe"])
            .pick_file()
        else {
            return;
        };
        let r = (|| -> coredata_wipe_core::Result<PathBuf> {
            let texto = std::fs::read_to_string(&origen).map_err(|e| Error::io(&origen, e))?;
            let p = Plantilla::desde_json(&texto, clave().as_deref())?;
            let dir = carpeta_plantillas();
            std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
            let destino = dir.join(nombre_archivo_plantilla(&p.nombre));
            std::fs::write(&destino, texto).map_err(|e| Error::io(&destino, e))?;
            Ok(destino)
        })();
        match r {
            Ok(ruta) => {
                refrescar_plantillas(&ui, Some(&ruta));
                mensaje(&ui, tr!("Plantilla importada."), false);
            }
            Err(e) => mensaje(&ui, tr!("No se importó: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_exportar_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        let i = ui.get_plantilla_sel();
        let Some((_, p)) = con_estado(|e| e.plantillas.get(i.max(0) as usize).cloned()) else {
            return;
        };
        let Some(destino) = rfd::FileDialog::new()
            .set_title(tr!("Exportar plantilla"))
            .add_filter(tr!("Plantilla CoreData Wipe"), &["cdwipe"])
            .set_file_name(nombre_archivo_plantilla(&p.nombre))
            .save_file()
        else {
            return;
        };
        let r = p
            .a_json()
            .map_err(|e| e.to_string())
            .and_then(|t| std::fs::write(&destino, t).map_err(|e| e.to_string()));
        match r {
            Ok(()) => mensaje(
                &ui,
                tr!("Plantilla exportada a {}", destino.display()),
                false,
            ),
            Err(e) => mensaje(&ui, tr!("No se exportó: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_eliminar_plantilla(move || {
        let Some(ui) = d.upgrade() else { return };
        let i = ui.get_plantilla_sel();
        if i <= 0 {
            return;
        }
        let Some((ruta, p)) = con_estado(|e| e.plantillas.get(i as usize).cloned()) else {
            return;
        };
        let confirmado = rfd::MessageDialog::new()
            .set_title(tr!("Eliminar plantilla"))
            .set_description(tr!("¿Eliminar la plantilla «{}» de este equipo?", p.nombre))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if confirmado == rfd::MessageDialogResult::Yes {
            let _ = std::fs::remove_file(&ruta);
            ui.set_plantilla_sel(0);
            refrescar_plantillas(&ui, None);
            mensaje(&ui, tr!("Plantilla eliminada."), false);
        }
    });

    let d = ui.as_weak();
    ui.on_cargar_logo(move || {
        let Some(ui) = d.upgrade() else { return };
        let Some(ruta) = rfd::FileDialog::new()
            .set_title(tr!("Logo de la empresa"))
            .add_filter(tr!("Imagen"), &["png", "jpg", "jpeg"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&ruta)
            .map_err(|e| e.to_string())
            .and_then(|b| logo::normalizar(&b))
        {
            Ok(jpg) => {
                mostrar_logo(&ui, Some(&jpg));
                con_estado(|e| e.logo = Some(jpg));
                mensaje(&ui, "", false);
            }
            Err(e) => mensaje(&ui, tr!("No se pudo usar la imagen: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_quitar_logo(move || {
        if let Some(ui) = d.upgrade() {
            con_estado(|e| e.logo = None);
            mostrar_logo(&ui, None);
        }
    });

    ui.on_cancelar_revision(move || {
        platform::cancelar_inventario();
    });

    let d = ui.as_weak();
    ui.on_diagnosticar(move || {
        if let Some(ui) = d.upgrade() {
            con_estado(|e| e.inventario = None);
            diagnosticar(&ui);
        }
    });

    let d = ui.as_weak();
    ui.on_generar_informe(move || {
        let Some(ui) = d.upgrade() else { return };
        match generar_informe(&ui) {
            Ok(ruta) => {
                ui.set_informe_ruta(s(ruta.display().to_string()));
                mensaje(&ui, tr!("Hoja de vida generada."), false);
                abrir(&ruta);
            }
            Err(e) => mensaje(&ui, tr!("No se generó la hoja de vida: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_abrir_informe(move || {
        let Some(ui) = d.upgrade() else { return };
        match con_estado(|e| e.informe_pdf.clone()) {
            Some(r) if r.exists() => abrir(&r),
            _ => mensaje(&ui, tr!("Todavía no hay una hoja de vida generada."), true),
        }
    });

    ui.on_abrir_carpeta_informes(move || {
        let dir = carpeta_informes();
        let _ = std::fs::create_dir_all(&dir);
        abrir(&dir);
    });

    let d = ui.as_weak();
    ui.on_serial_confirmacion_editado(move |texto| {
        let Some(ui) = d.upgrade() else { return };
        let a = normalizar_serial(&texto);
        let esperado = normalizar_serial(&ui.get_confirmacion_valor());
        let mut coincide = !a.is_empty() && a.eq_ignore_ascii_case(&esperado);
        if ui.get_serial_obligatorio() {
            coincide = coincide && a.eq_ignore_ascii_case(&normalizar_serial(&ui.get_t_serial()));
        }
        ui.set_c_serial_coincide(coincide);
    });

    let d = ui.as_weak();
    ui.on_omitir_cambiado(move |activo| {
        let Some(ui) = d.upgrade() else { return };
        let omitibles = con_estado(|e| {
            e.inventario
                .as_ref()
                .map(|i| preflight::evaluar(i, None).bloqueos_omitibles())
                .unwrap_or_default()
        });
        con_estado(|e| e.omitir = if activo { omitibles } else { Vec::new() });
        aplicar_diagnostico(&ui);
    });

    let d = ui.as_weak();
    ui.on_preparar(move || {
        if let Some(ui) = d.upgrade() {
            preparar_equipo(&ui);
        }
    });

    let d = ui.as_weak();
    ui.on_reiniciar_ahora(move || {
        let Some(ui) = d.upgrade() else { return };
        if con_estado(|e| e.demo) {
            mensaje(
                &ui,
                tr!("Modo demostración: aquí Windows se reiniciaría y comenzaría el borrado."),
                false,
            );
            return;
        }
        let _ = platform::cancelar_reinicio();
        match platform::reiniciar(5) {
            Ok(()) => mensaje(&ui, tr!("Reiniciando en 5 segundos..."), false),
            Err(e) => mensaje(&ui, tr!("No se pudo reiniciar: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_cancelar_reinicio(move || {
        let Some(ui) = d.upgrade() else { return };
        match platform::cancelar_reinicio() {
            Ok(()) => {
                ui.set_reinicio_pendiente(false);
                if let Ok(Some(mut e)) = EstadoTrabajo::cargar() {
                    e.reinicio_programado = false;
                    let _ = e.guardar();
                }
                mensaje(
                    &ui,
                    tr!("Reinicio cancelado. El borrado empezará en el próximo reinicio, salvo que deshaga la preparación."),
                    false,
                );
            }
            Err(e) => mensaje(&ui, tr!("No se pudo cancelar: {}", e), true),
        }
    });

    let d = ui.as_weak();
    ui.on_deshacer(move || {
        let Some(ui) = d.upgrade() else { return };
        let confirmado = rfd::MessageDialog::new()
            .set_title(tr!("Deshacer la preparación"))
            .set_description(
                tr!("Se cancelará el borrado: se quita la entrada de arranque y la partición CDWIPE, y C: recupera su espacio. ¿Continuar?"),
            )
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if confirmado == rfd::MessageDialogResult::Yes {
            deshacer(&ui);
        }
    });

    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_de_archivo() {
        assert_eq!(
            nombre_archivo_plantilla("ACME / estándar"),
            "ACME _ estándar.cdwipe"
        );
        assert_eq!(nombre_archivo_plantilla("  "), "plantilla.cdwipe");
    }

    #[test]
    fn inventario_demo_es_valido() {
        let inv: Inventario = serde_json::from_str(INVENTARIO_DEMO).unwrap();
        assert!(!inv.serial.is_empty());
    }
}
