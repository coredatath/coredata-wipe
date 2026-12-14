// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Orquesta la preparación del equipo (y su reversión) a partir de un [`Plan`].

use std::path::{Path, PathBuf};

use crate::job::{normalizar_serial, Trabajo};
use crate::plan::{self, Destino, Plan};
use crate::platform::{self, EstadoTrabajo};
use crate::{Error, Result};

const MARCA_GRUB: &str = "CoreData Wipe";
const RESPALDO_GRUB: &str = "grub.cfg.cdwipe-respaldo";

fn raiz_unidad(letra: &str) -> PathBuf {
    PathBuf::from(format!("{}:\\", letra.trim_end_matches(':')))
}

/// Si ya existe un `\EFI\debian\grub.cfg` que no es nuestro (por ejemplo de
/// una instalación de Debian), lo renombra para poder restaurarlo.
fn respaldar_grub_ajeno(raiz_esp: &Path) -> Result<bool> {
    let cfg = plan::ruta_bajo(raiz_esp, r"EFI\debian\grub.cfg");
    match std::fs::read_to_string(&cfg) {
        Ok(texto) if !texto.contains(MARCA_GRUB) => {
            let respaldo = cfg.with_file_name(RESPALDO_GRUB);
            std::fs::rename(&cfg, &respaldo).map_err(|e| Error::io(&respaldo, e))?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Escribe el plan en carpetas locales (`<dir>/ESP` y `<dir>/CDWIPE`) sin tocar el sistema.
pub fn simular(plan: &Plan, dir: &Path) -> Result<(u64, u64)> {
    let esp = plan::aplicar(plan, Destino::Esp, &dir.join("ESP"))?;
    let part = plan::aplicar(
        plan,
        Destino::Particion,
        &dir.join(crate::ETIQUETA_PARTICION),
    )?;
    Ok((esp, part))
}

/// Prepara el equipo real. Guarda el estado después de cada paso para poder deshacer.
pub fn preparar(
    plan: &Plan,
    trabajo: &Trabajo,
    bitlocker_activo: bool,
    log: &mut dyn FnMut(&str),
) -> Result<EstadoTrabajo> {
    let mut estado = EstadoTrabajo::cargar()?.unwrap_or_default();
    estado.version_app = crate::VERSION.into();
    estado.fecha = chrono::Local::now().to_rfc3339();
    estado.orden_trabajo = trabajo.orden_trabajo.clone();
    estado.serial = normalizar_serial(&trabajo.serial_esperado);
    estado.reinicio_programado = false;
    estado.guardar()?;

    let inicio = std::time::Instant::now();
    let seg = |t: std::time::Instant| format!("{:.1} s", t.elapsed().as_secs_f32());
    log(crate::tr!(
        "Creando la partición CDWIPE (en espacio libre o reduciendo C:)..."
    ));
    let t = std::time::Instant::now();
    let particion = platform::preparar_particion()?;
    estado.particion = Some(particion.clone());
    estado.guardar()?;
    log(&crate::tr!(
        "Partición {} en el disco {} ({}:), {}{} ({})",
        particion.particion,
        particion.disco,
        particion.letra,
        if particion.creada {
            crate::tr!("creada")
        } else {
            crate::tr!("reutilizada")
        },
        if particion.reducida {
            crate::tr!(" reduciendo C:")
        } else {
            ""
        },
        seg(t)
    ));

    log(crate::tr!(
        "Copiando ShredOS y la configuración del trabajo..."
    ));
    let t = std::time::Instant::now();
    // Informes de una preparación anterior: no deben salir en la USB de este trabajo
    let _ = std::fs::remove_dir_all(raiz_unidad(&particion.letra).join("coredata"));
    let bytes = plan::aplicar(plan, Destino::Particion, &raiz_unidad(&particion.letra))?;
    log(&crate::tr!(
        "{} MB copiados a la partición CDWIPE ({})",
        bytes / (1024 * 1024),
        seg(t)
    ));
    platform::ocultar_particion(&particion)?;

    log(crate::tr!("Montando la partición EFI..."));
    let t = std::time::Instant::now();
    let letra_esp = platform::montar_esp()?;
    let resultado_esp = (|| -> Result<()> {
        let raiz = raiz_unidad(&letra_esp);
        if respaldar_grub_ajeno(&raiz)? {
            estado.grub_cfg_respaldado = true;
            estado.guardar()?;
            log(crate::tr!(
                "Se respaldó un grub.cfg existente en \\EFI\\debian"
            ));
        }
        plan::aplicar(plan, Destino::Esp, &raiz)?;
        Ok(())
    })();
    let desmontaje = platform::desmontar_esp(&letra_esp);
    resultado_esp?;
    desmontaje?;
    log(&crate::tr!(
        "Cargador firmado y grub.cfg copiados a la partición EFI ({})",
        seg(t)
    ));

    log(crate::tr!("Programando el arranque de un solo uso..."));
    let t = std::time::Instant::now();
    let guid = platform::programar_arranque(estado.guid_bcd.as_deref())?;
    estado.guid_bcd = Some(guid.clone());
    estado.guardar()?;
    log(&crate::tr!(
        "Entrada de arranque {} programada para el próximo inicio ({})",
        guid,
        seg(t)
    ));

    if bitlocker_activo {
        log(crate::tr!("Suspendiendo BitLocker por un reinicio..."));
        estado.bitlocker_suspendido = platform::bitlocker("suspender")?;
        estado.guardar()?;
    }

    let informe = platform::carpeta_datos().join("informes").join(format!(
        "{}_informe_previo.json",
        sanitizar_nombre(&trabajo.orden_trabajo)
    ));
    if let Some(p) = informe.parent() {
        std::fs::create_dir_all(p).map_err(|e| Error::io(p, e))?;
    }
    std::fs::write(&informe, &plan.informe_previo_json).map_err(|e| Error::io(&informe, e))?;
    let pdf = informe.with_file_name(&plan.nombre_informe_pdf);
    std::fs::write(&pdf, &plan.informe_previo_pdf).map_err(|e| Error::io(&pdf, e))?;
    estado.informe_pdf = Some(pdf.display().to_string());
    estado.guardar()?;
    log(&crate::tr!("Hoja de vida guardada en {}", pdf.display()));
    log(&crate::tr!("Preparación completa en {}", seg(inicio)));
    Ok(estado)
}

/// Revierte una preparación (no hace nada si no hay estado guardado).
pub fn deshacer(log: &mut dyn FnMut(&str)) -> Result<bool> {
    let Some(estado) = EstadoTrabajo::cargar()? else {
        log(crate::tr!("No hay una preparación pendiente."));
        return Ok(false);
    };
    log(crate::tr!("Limpiando la partición EFI..."));
    let letra = platform::montar_esp()?;
    let limpieza = (|| -> Result<()> {
        let raiz = raiz_unidad(&letra);
        let carpeta = plan::ruta_bajo(&raiz, crate::CARPETA_ESP);
        if carpeta.exists() {
            std::fs::remove_dir_all(&carpeta).map_err(|e| Error::io(&carpeta, e))?;
        }
        let cfg = plan::ruta_bajo(&raiz, r"EFI\debian\grub.cfg");
        if std::fs::read_to_string(&cfg).is_ok_and(|t| t.contains(MARCA_GRUB)) {
            std::fs::remove_file(&cfg).map_err(|e| Error::io(&cfg, e))?;
        }
        let respaldo = cfg.with_file_name(RESPALDO_GRUB);
        if respaldo.exists() {
            std::fs::rename(&respaldo, &cfg).map_err(|e| Error::io(&cfg, e))?;
        }
        if let Some(dir) = cfg.parent() {
            let _ = std::fs::remove_dir(dir); // solo si quedó vacía
        }
        Ok(())
    })();
    let desmontaje = platform::desmontar_esp(&letra);
    limpieza?;
    desmontaje?;

    log(crate::tr!(
        "Eliminando la entrada de arranque y la partición CDWIPE..."
    ));
    let extender = estado.particion.as_ref().is_none_or(|p| p.reducida);
    let r = platform::deshacer_sistema(estado.guid_bcd.as_deref(), extender)?;
    log(&crate::tr!("Resultado: {}", r));
    if estado.bitlocker_suspendido {
        let _ = platform::bitlocker("reanudar");
        log(crate::tr!("BitLocker reanudado"));
    }
    EstadoTrabajo::borrar()?;
    Ok(true)
}

fn sanitizar_nombre(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respalda_solo_grub_ajeno() {
        let d = std::env::temp_dir().join(format!("cdwipe-esp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let cfg = plan::ruta_bajo(&d, r"EFI\debian\grub.cfg");
        std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        std::fs::write(&cfg, "# Generado por CoreData Wipe").unwrap();
        assert!(!respaldar_grub_ajeno(&d).unwrap());
        std::fs::write(&cfg, "search.fs_uuid 1234 root").unwrap();
        assert!(respaldar_grub_ajeno(&d).unwrap());
        assert!(cfg.with_file_name(RESPALDO_GRUB).exists());
        assert_eq!(sanitizar_nombre("OT 2026/45"), "OT_2026_45");
    }
}
