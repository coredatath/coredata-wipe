// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Núcleo de CoreData Wipe.
//!
//! Todo lo que no depende de Windows vive en módulos puros y probados
//! (plantillas, generación de `nwipe.conf` y `grub.cfg`, análisis de los
//! certificados de Secure Boot, verificación del paquete de arranque,
//! evaluación del diagnóstico). Las operaciones sobre el sistema
//! (inventario, partición, partición EFI, BCD, BitLocker, reinicio) están en
//! [`platform`] y se ejecutan con PowerShell solo en Windows.

pub mod actualizacion;
pub mod bootpkg;
pub mod error;
pub mod grub;
pub mod i18n;
mod i18n_en;
pub mod identidad;
pub mod informe_pdf;
pub mod job;
pub mod jpeg;
pub mod nwipe_conf;
pub mod plan;
pub mod platform;
pub mod preflight;
pub mod preparar;
pub mod secureboot;
pub mod template;

pub use error::{Error, Result};

/// Versión de la aplicación, para registros e informes.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Etiqueta de volumen de la partición de ShredOS en el disco interno.
pub const ETIQUETA_PARTICION: &str = "CDWIPE";

/// Carpeta de la partición EFI donde van shim y GRUB.
pub const CARPETA_ESP: &str = r"\EFI\CoreDataWipe";

/// Carpeta fija donde el GRUB firmado de Debian busca su `grub.cfg`.
pub const CARPETA_GRUB_CFG: &str = r"\EFI\debian";

/// Tamaño de la partición de ShredOS en MB.
pub const TAMANO_PARTICION_MB: u64 = 512;

/// RAM mínima para descomprimir el sistema de ShredOS en memoria.
pub const RAM_MINIMA_GB: f64 = 2.0;
