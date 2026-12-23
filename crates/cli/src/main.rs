// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! CoreData Wipe v0.1: línea de comandos (también es el modo silencioso para Datto RMM).
//!
//! Códigos de salida: 0 correcto, 2 diagnóstico bloqueado, 3 plantilla/trabajo/paquete
//! inválido, 4 error del sistema, 5 cancelado por el usuario.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use coredata_wipe_core::actualizacion;
use coredata_wipe_core::identidad::{Identidad, TipoIdentidad};
use coredata_wipe_core::job::{normalizar_serial, Trabajo};
use coredata_wipe_core::platform::{self, EstadoTrabajo};
use coredata_wipe_core::preflight::{self, Diagnostico, Inventario, Nivel};
use coredata_wipe_core::template::Plantilla;
use coredata_wipe_core::{bootpkg, plan, preparar, Error, Result};

/// Variable de entorno con la clave HMAC de las plantillas. Si existe, solo
/// se aceptan plantillas firmadas con ella.
const VAR_CLAVE: &str = "CDWIPE_CLAVE_PLANTILLA";

#[derive(Parser)]
#[command(
    name = "coredata-wipe",
    version,
    about = "CoreData Wipe: borrado seguro remoto con ShredOS/nwipe, preparado desde Windows",
    long_about = None
)]
struct Cli {
    /// Salida en JSON (para Datto RMM y scripts).
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Revisa el equipo: Secure Boot, BitLocker, RAM, espacio y discos.
    Diagnostico {
        /// Serial que el técnico confirma para este equipo.
        #[arg(long)]
        serial: Option<String>,
    },
    /// Crea, valida, firma o agrega logo a plantillas .cdwipe.
    #[command(subcommand)]
    Plantilla(ComandoPlantilla),
    /// Prepara el equipo y (opcionalmente) reinicia para el borrado.
    Preparar(ArgsPreparar),
    /// Consulta en GitHub si hay una versión más nueva (no descarga nada).
    BuscarActualizacion,
    /// Revierte una preparación: quita la entrada de arranque y la partición CDWIPE.
    Deshacer {
        /// No pedir confirmación.
        #[arg(long)]
        si: bool,
    },
}

#[derive(Subcommand)]
enum ComandoPlantilla {
    /// Escribe una plantilla de ejemplo.
    Ejemplo {
        #[arg(long, default_value = "plantilla.cdwipe")]
        salida: PathBuf,
    },
    /// Valida una plantilla (y su firma si hay clave configurada).
    Validar { archivo: PathBuf },
    /// Agrega o reemplaza el logo (JPEG cuadrado).
    Logo {
        archivo: PathBuf,
        logo: PathBuf,
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Firma la plantilla con la clave de CDWIPE_CLAVE_PLANTILLA.
    Firmar {
        archivo: PathBuf,
        #[arg(long)]
        salida: Option<PathBuf>,
    },
}

#[derive(Args)]
struct ArgsPreparar {
    /// Plantilla .cdwipe del cliente (sin ella se usa la configuración predeterminada).
    #[arg(long)]
    plantilla: Option<PathBuf>,
    /// Orden de trabajo (aparece como "Tag" en el certificado).
    #[arg(long)]
    orden: String,
    /// Serial del equipo. Si el firmware lo reporta, debe coincidir; si no, se
    /// usa solo en la hoja de vida y el certificado (puede omitirse).
    #[arg(long, default_value = "")]
    serial: String,
    /// Bloqueos que se omiten bajo responsabilidad del técnico, separados por
    /// comas: sin_identidad, ram_insuficiente, arranque_indeterminado, sin_usb, usb_sin_fat.
    #[arg(long, value_delimiter = ',')]
    omitir: Vec<String>,
    /// Carpeta del paquete de arranque (por defecto, `arranque` junto al ejecutable).
    #[arg(long)]
    paquete: Option<PathBuf>,
    /// Etiqueta de activo del cliente.
    #[arg(long)]
    etiqueta: Option<String>,
    /// Destino del equipo (devolución, reventa, donación...).
    #[arg(long)]
    destino: Option<String>,
    #[arg(long)]
    observaciones: Option<String>,
    /// No toca el sistema: escribe ESP/ y CDWIPE/ en esta carpeta.
    #[arg(long, value_name = "CARPETA")]
    simular: Option<PathBuf>,
    /// Inventario JSON a usar en lugar de leer el equipo (solo con --simular).
    #[arg(long, requires = "simular")]
    inventario: Option<PathBuf>,
    /// Reinicia al terminar, tras estos segundos.
    #[arg(long, value_name = "SEGUNDOS")]
    reiniciar: Option<u32>,
    /// Confirma sin preguntar (modo silencioso). Si el firmware reporta serial, `--serial` sigue siendo obligatorio.
    #[arg(long)]
    si: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    match ejecutar(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Fallo::Cancelado) => {
            mensaje(json, "cancelado", "Operación cancelada por el usuario.");
            ExitCode::from(5)
        }
        Err(Fallo::Error(e)) => {
            mensaje(json, "error", &e.to_string());
            ExitCode::from(e.codigo_salida() as u8)
        }
    }
}

enum Fallo {
    Error(Error),
    Cancelado,
}

impl From<Error> for Fallo {
    fn from(e: Error) -> Self {
        Fallo::Error(e)
    }
}

fn mensaje(json: bool, estado: &str, texto: &str) {
    if json {
        println!(
            "{}",
            serde_json::json!({ "estado": estado, "mensaje": texto })
        );
    } else {
        eprintln!("{texto}");
    }
}

fn clave() -> Option<Vec<u8>> {
    std::env::var(VAR_CLAVE)
        .ok()
        .filter(|s| !s.is_empty())
        .map(String::into_bytes)
}

fn leer(ruta: &Path) -> Result<String> {
    std::fs::read_to_string(ruta).map_err(|e| Error::io(ruta, e))
}

fn escribir(ruta: &Path, texto: &str) -> Result<()> {
    std::fs::write(ruta, texto).map_err(|e| Error::io(ruta, e))
}

fn cargar_plantilla(ruta: &Path) -> Result<Plantilla> {
    Plantilla::desde_json(&leer(ruta)?, clave().as_deref())
}

fn ejecutar(cli: Cli) -> std::result::Result<(), Fallo> {
    let json = cli.json;
    match cli.comando {
        Comando::Diagnostico { serial } => {
            let inv = platform::inventario()?;
            let diag = preflight::evaluar(&inv, serial.as_deref());
            mostrar_diagnostico(json, &inv, &diag);
            if !diag.apto {
                return Err(Error::Bloqueado(resumen_bloqueos(&diag)).into());
            }
        }
        Comando::Plantilla(c) => plantilla(json, c)?,
        Comando::BuscarActualizacion => match actualizacion::buscar()? {
            Some(p) => {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({ "estado": "actualizacion", "version": p.version_limpia(), "url": p.url })
                    );
                } else {
                    eprintln!(
                        "Hay una versión nueva: {} (usted tiene la {}). {}",
                        p.version_limpia(),
                        coredata_wipe_core::VERSION,
                        p.url
                    );
                }
            }
            None => mensaje(
                json,
                "ok",
                &format!(
                    "CoreData Wipe {} es la versión más reciente.",
                    coredata_wipe_core::VERSION
                ),
            ),
        },
        Comando::Preparar(a) => preparar_cmd(json, a)?,
        Comando::Deshacer { si } => {
            let Some(estado) = EstadoTrabajo::cargar()? else {
                mensaje(json, "ok", "No hay una preparación pendiente.");
                return Ok(());
            };
            if !si
                && !confirmar(&format!(
                    "Se quitará la preparación de la orden {}. ¿Continuar? (s/n): ",
                    estado.orden_trabajo
                ))
            {
                return Err(Fallo::Cancelado);
            }
            let mut log = registro(json);
            preparar::deshacer(&mut log)?;
            mensaje(
                json,
                "ok",
                "Preparación revertida; el equipo arrancará Windows normalmente.",
            );
        }
    }
    Ok(())
}

fn plantilla(json: bool, c: ComandoPlantilla) -> Result<()> {
    match c {
        ComandoPlantilla::Ejemplo { salida } => {
            escribir(&salida, &Plantilla::ejemplo().a_json()?)?;
            mensaje(
                json,
                "ok",
                &format!("Plantilla de ejemplo escrita en {}", salida.display()),
            );
        }
        ComandoPlantilla::Validar { archivo } => {
            let p = cargar_plantilla(&archivo)?;
            let firma = match (&p.firma, clave()) {
                (Some(_), Some(_)) => "firma válida",
                (Some(_), None) => "firmada (sin clave para verificar)",
                (None, _) => "sin firma",
            };
            mensaje(
                json,
                "ok",
                &format!(
                    "Plantilla válida: {} | cliente {} | {} ({} ronda(s), verificación {}) | {}",
                    p.nombre,
                    p.cliente.nombre,
                    p.borrado.metodo.descripcion(),
                    p.borrado.rondas,
                    p.borrado.verificacion.nwipe(),
                    firma
                ),
            );
        }
        ComandoPlantilla::Logo {
            archivo,
            logo,
            salida,
        } => {
            let p = Plantilla::desde_json(&leer(&archivo)?, None)?;
            let jpg = std::fs::read(&logo).map_err(|e| Error::io(&logo, e))?;
            let mut p = p.con_logo(&jpg)?;
            p.firma = None; // el contenido cambió
            let destino = salida.unwrap_or(archivo);
            escribir(&destino, &p.a_json()?)?;
            mensaje(
                json,
                "ok",
                &format!(
                    "Logo agregado en {} (vuelva a firmar si usa firma)",
                    destino.display()
                ),
            );
        }
        ComandoPlantilla::Firmar { archivo, salida } => {
            let k = clave().ok_or_else(|| {
                Error::Plantilla(format!(
                    "defina la variable {VAR_CLAVE} con la clave de firma"
                ))
            })?;
            let p = Plantilla::desde_json(&leer(&archivo)?, None)?.firmar(&k)?;
            let destino = salida.unwrap_or(archivo);
            escribir(&destino, &p.a_json()?)?;
            mensaje(
                json,
                "ok",
                &format!("Plantilla firmada en {}", destino.display()),
            );
        }
    }
    Ok(())
}

fn preparar_cmd(json: bool, a: ArgsPreparar) -> std::result::Result<(), Fallo> {
    let mut log = registro(json);
    let plantilla = match &a.plantilla {
        Some(ruta) => cargar_plantilla(ruta)?,
        None => Plantilla::predeterminada(),
    };
    log("Verificando el paquete de arranque (sumas SHA-256)...");
    let paquete = bootpkg::verificar(
        &a.paquete
            .clone()
            .unwrap_or_else(bootpkg::ruta_predeterminada),
    )?;
    log(&format!(
        "Paquete válido: ShredOS {}",
        paquete.version_shredos
    ));

    let inventario: Inventario = match (&a.simular, &a.inventario) {
        (Some(_), Some(ruta)) => serde_json::from_str(&leer(ruta)?).map_err(Error::from)?,
        _ => platform::inventario()?,
    };
    let identidad = Identidad::de_inventario(&inventario);
    let serial = normalizar_serial(&a.serial);
    let trabajo = Trabajo {
        orden_trabajo: a.orden.trim().to_string(),
        etiqueta_activo: a.etiqueta.clone(),
        serial_manual: identidad.tipo != TipoIdentidad::Serial && !serial.is_empty(),
        serial_esperado: serial,
        destino: a.destino.clone(),
        observaciones: a.observaciones.clone(),
    };
    trabajo.validar()?;
    let diag = preflight::evaluar_omitiendo(&inventario, Some(&trabajo.serial_esperado), &a.omitir);
    mostrar_diagnostico(json, &inventario, &diag);
    if !diag.apto {
        if a.simular.is_some() {
            log("Simulación: se continúa a pesar de los bloqueos para revisar los archivos.");
        } else {
            let mut texto = resumen_bloqueos(&diag);
            if diag.solo_bloqueos_omitibles() {
                texto.push_str(&format!(
                    " | Se pueden omitir con --omitir {}",
                    diag.bloqueos_omitibles().join(",")
                ));
            }
            return Err(Error::Bloqueado(texto).into());
        }
    }

    let plan = plan::construir(&plantilla, &trabajo, &paquete, &inventario, &diag)?;

    if let Some(dir) = &a.simular {
        let (esp, part) = preparar::simular(&plan, dir)?;
        mensaje(
            json,
            "ok",
            &format!(
                "Simulación lista en {}: {} KB en ESP, {} MB en CDWIPE. No se modificó el sistema.",
                dir.display(),
                esp / 1024,
                part / (1024 * 1024)
            ),
        );
        return Ok(());
    }

    if !a.si {
        let (que, valor) = identidad.confirmacion(&inventario);
        let advertencia = format!(
            "\nATENCIÓN: al reiniciar se BORRARÁN DE FORMA IRREVERSIBLE todos los discos internos de\n\
             {} {} ({}). Los discos USB no se tocan.\n\
             Escriba el {que} ({valor}) para confirmar: ",
            inventario.fabricante,
            inventario.modelo,
            identidad.descripcion()
        );
        let escrito = preguntar(&advertencia);
        if valor.is_empty()
            || !normalizar_serial(&escrito).eq_ignore_ascii_case(&normalizar_serial(&valor))
        {
            return Err(Fallo::Cancelado);
        }
    }

    let bitlocker_activo = inventario
        .bitlocker
        .as_ref()
        .is_some_and(|b| b.proteccion.eq_ignore_ascii_case("On"));
    let mut estado = preparar::preparar(&plan, &trabajo, bitlocker_activo, &mut log)?;

    if let Some(seg) = a.reiniciar {
        platform::reiniciar(seg)?;
        estado.reinicio_programado = true;
        estado.guardar()?;
        mensaje(
            json,
            "ok",
            &format!("Equipo preparado. Se reiniciará en {seg} s y comenzará el borrado."),
        );
    } else {
        mensaje(
            json,
            "ok",
            "Equipo preparado. El borrado empezará en el próximo reinicio. Para cancelar: coredata-wipe deshacer",
        );
    }
    Ok(())
}

fn registro(json: bool) -> impl FnMut(&str) {
    move |texto: &str| {
        if json {
            eprintln!("{}", serde_json::json!({ "paso": texto }));
        } else {
            eprintln!("• {texto}");
        }
    }
}

fn resumen_bloqueos(d: &Diagnostico) -> String {
    d.bloqueos()
        .iter()
        .map(|p| p.mensaje.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

fn mostrar_diagnostico(json: bool, inv: &Inventario, d: &Diagnostico) {
    if json {
        println!(
            "{}",
            serde_json::json!({
                "estado": "diagnostico",
                "inventario": inv,
                "identidad": Identidad::de_inventario(inv),
                "diagnostico": d
            })
        );
        return;
    }
    let gb = |b: u64| b as f64 / 1024f64.powi(3);
    eprintln!(
        "Equipo: {} {} | serial {}",
        inv.fabricante, inv.modelo, inv.serial
    );
    eprintln!(
        "Firmware: {} | Secure Boot: {} | RAM: {:.1} GB | C: reducible {:.1} GB",
        inv.firmware,
        match inv.secure_boot {
            Some(true) => "activo",
            Some(false) => "apagado",
            None => "desconocido",
        },
        gb(inv.ram_bytes),
        gb(inv.c_reducible_bytes)
    );
    for disco in &inv.discos {
        eprintln!(
            "Disco {}: {} | {} | {:.0} GB | {} {}",
            disco.numero,
            disco.modelo,
            disco.serial,
            gb(disco.tamano_bytes),
            disco.bus,
            disco.tipo_medio
        );
    }
    eprintln!("Arranque: {:?}", d.compatibilidad);
    for p in &d.problemas {
        let marca = match p.nivel {
            Nivel::Bloqueo => "BLOQUEO",
            Nivel::Aviso => "Aviso",
        };
        eprintln!("[{marca}] {}", p.mensaje);
    }
    eprintln!(
        "{}",
        if d.apto {
            "Resultado: apto para el borrado."
        } else {
            "Resultado: NO apto; corrija los bloqueos."
        }
    );
}

fn preguntar(texto: &str) -> String {
    eprint!("{texto}");
    let _ = std::io::stderr().flush();
    let mut linea = String::new();
    let _ = std::io::stdin().lock().read_line(&mut linea);
    linea.trim().to_string()
}

fn confirmar(texto: &str) -> bool {
    matches!(preguntar(texto).to_lowercase().as_str(), "s" | "si" | "sí")
}
