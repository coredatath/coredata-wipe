// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Operaciones sobre Windows. Cada función ejecuta un script de PowerShell
//! embebido; fuera de Windows devuelven `Error::NoSoportado`.

pub mod powershell;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::preflight::Inventario;
use crate::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParticionPreparada {
    pub disco: u32,
    pub particion: u32,
    pub letra: String,
    pub creada: bool,
    /// Se redujo C: para crearla (al deshacer se devuelve el espacio).
    #[serde(default = "verdadero")]
    pub reducida: bool,
}

fn verdadero() -> bool {
    true
}

/// Estado guardado tras preparar, para poder deshacer o retomar.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EstadoTrabajo {
    pub version_app: String,
    pub fecha: String,
    pub orden_trabajo: String,
    pub serial: String,
    pub guid_bcd: Option<String>,
    pub particion: Option<ParticionPreparada>,
    /// Se renombró un `\EFI\debian\grub.cfg` ajeno a `grub.cfg.cdwipe-respaldo`.
    pub grub_cfg_respaldado: bool,
    pub bitlocker_suspendido: bool,
    pub reinicio_programado: bool,
    /// Ruta de la hoja de vida en PDF guardada en el equipo.
    #[serde(default)]
    pub informe_pdf: Option<String>,
}

pub fn carpeta_datos() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("CoreDataWipe")
    } else {
        std::env::temp_dir().join("CoreDataWipe")
    }
}

pub fn ruta_estado() -> PathBuf {
    carpeta_datos().join("estado.json")
}

impl EstadoTrabajo {
    pub fn guardar(&self) -> Result<()> {
        let ruta = ruta_estado();
        if let Some(p) = ruta.parent() {
            std::fs::create_dir_all(p).map_err(|e| Error::io(p, e))?;
        }
        std::fs::write(&ruta, serde_json::to_vec_pretty(self)?).map_err(|e| Error::io(&ruta, e))
    }

    pub fn cargar() -> Result<Option<Self>> {
        let ruta = ruta_estado();
        match std::fs::read(&ruta) {
            Ok(b) => Ok(Some(serde_json::from_slice(&b)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::io(&ruta, e)),
        }
    }

    pub fn borrar() -> Result<()> {
        let ruta = ruta_estado();
        match std::fs::remove_file(&ruta) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Error::io(&ruta, e)),
        }
    }
}

fn campo<T: serde::de::DeserializeOwned>(v: serde_json::Value, paso: &str) -> Result<T> {
    serde_json::from_value(v).map_err(|e| Error::Comando {
        paso: paso.into(),
        detalle: format!("respuesta inesperada: {e}"),
    })
}

pub fn inventario() -> Result<Inventario> {
    inventario_con_progreso(&mut |_| {})
}

/// Inventario que informa cada parte mientras avanza (`INICIO paso` / `FIN paso ms`)
/// y que se puede detener con [`cancelar_inventario`].
pub fn inventario_con_progreso(on_evento: &mut dyn FnMut(&str)) -> Result<Inventario> {
    let v = powershell::ejecutar_con_eventos(
        "inventario",
        powershell::INVENTARIO,
        json!({ "etiqueta": crate::ETIQUETA_PARTICION, "tamano_mb": crate::TAMANO_PARTICION_MB }),
        on_evento,
    )?;
    campo(v, "inventario")
}

pub fn cancelar_inventario() -> bool {
    powershell::cancelar_en_curso()
}

pub fn preparar_particion() -> Result<ParticionPreparada> {
    let v = powershell::ejecutar(
        "partición",
        powershell::PARTICION,
        json!({ "etiqueta": crate::ETIQUETA_PARTICION, "tamano_mb": crate::TAMANO_PARTICION_MB }),
    )?;
    campo(v, "partición")
}

pub fn ocultar_particion(p: &ParticionPreparada) -> Result<()> {
    powershell::ejecutar(
        "ocultar partición",
        powershell::OCULTAR,
        json!({ "disco": p.disco, "particion": p.particion, "letra": p.letra }),
    )?;
    Ok(())
}

pub fn montar_esp() -> Result<String> {
    let v = powershell::ejecutar("montar EFI", powershell::ESP, json!({ "accion": "montar" }))?;
    v["letra"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| Error::Comando {
            paso: "montar EFI".into(),
            detalle: "no devolvió la letra".into(),
        })
}

pub fn desmontar_esp(letra: &str) -> Result<()> {
    powershell::ejecutar(
        "desmontar EFI",
        powershell::ESP,
        json!({ "accion": "desmontar", "letra": letra }),
    )?;
    Ok(())
}

/// Crea o reutiliza la entrada de firmware y la programa para el próximo arranque.
/// Devuelve el GUID de la entrada.
pub fn programar_arranque(guid_existente: Option<&str>) -> Result<String> {
    let v = powershell::ejecutar(
        "entrada de arranque",
        powershell::BCD,
        json!({
            "guid_existente": guid_existente.unwrap_or(""),
            "descripcion": "CoreData Wipe",
            "ruta_efi": format!(r"{}\shimx64.efi", crate::CARPETA_ESP),
        }),
    )?;
    v["guid"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| Error::Comando {
            paso: "entrada de arranque".into(),
            detalle: "no devolvió el GUID".into(),
        })
}

/// Suspende ("suspender") o reanuda ("reanudar") BitLocker en C:. Devuelve si hubo cambio.
pub fn bitlocker(accion: &str) -> Result<bool> {
    let v = powershell::ejecutar(
        "BitLocker",
        powershell::BITLOCKER,
        json!({ "accion": accion }),
    )?;
    Ok(v["cambiado"].as_bool().unwrap_or(false))
}

pub fn deshacer_sistema(guid: Option<&str>, extender_c: bool) -> Result<serde_json::Value> {
    powershell::ejecutar(
        "deshacer",
        powershell::DESHACER,
        json!({ "guid": guid.unwrap_or(""), "etiqueta": crate::ETIQUETA_PARTICION, "extender_c": extender_c }),
    )
}

/// Crea un proceso sin abrir ventana de consola (importante desde la interfaz gráfica).
pub fn comando(programa: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(programa);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Cancela un reinicio programado con `shutdown.exe /a`.
pub fn cancelar_reinicio() -> Result<()> {
    if !cfg!(windows) {
        return Err(Error::NoSoportado(
            "cancelar el reinicio solo funciona en Windows".into(),
        ));
    }
    let estado = comando("shutdown.exe")
        .arg("/a")
        .status()
        .map_err(|e| Error::Comando {
            paso: "cancelar reinicio".into(),
            detalle: e.to_string(),
        })?;
    if estado.success() {
        Ok(())
    } else {
        Err(Error::Comando {
            paso: "cancelar reinicio".into(),
            detalle: "no había un reinicio programado".into(),
        })
    }
}

/// Programa el reinicio con `shutdown.exe`.
pub fn reiniciar(segundos: u32) -> Result<()> {
    if !cfg!(windows) {
        return Err(Error::NoSoportado(
            "reiniciar solo funciona en Windows".into(),
        ));
    }
    let estado = comando("shutdown.exe")
        .args([
            "/r",
            "/t",
            &segundos.to_string(),
            "/c",
            "CoreData: el equipo se reiniciará para el borrado seguro programado.",
        ])
        .status()
        .map_err(|e| Error::Comando {
            paso: "reinicio".into(),
            detalle: e.to_string(),
        })?;
    if estado.success() {
        Ok(())
    } else {
        Err(Error::Comando {
            paso: "reinicio".into(),
            detalle: format!("shutdown.exe terminó con {estado}"),
        })
    }
}
