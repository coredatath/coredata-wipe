// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{}", crate::tr!("plantilla inválida: {}", .0))]
    Plantilla(String),

    #[error("{}", crate::tr!("la firma de la plantilla no es válida; pudo haber sido modificada"))]
    FirmaPlantilla,

    #[error("{}", crate::tr!("trabajo inválido: {}", .0))]
    Trabajo(String),

    #[error("{}", crate::tr!("paquete de arranque inválido: {}", .0))]
    Paquete(String),

    #[error("{}", crate::tr!("logo inválido: {}", .0))]
    Logo(String),

    #[error("{}", crate::tr!("el diagnóstico bloquea el borrado: {}", .0))]
    Bloqueado(String),

    #[error("{}", crate::tr!("operación no disponible en este sistema: {}", .0))]
    NoSoportado(String),

    #[error("{}", crate::tr!("falló un comando del sistema ({}): {}", paso, detalle))]
    Comando { paso: String, detalle: String },

    #[error("{}", crate::tr!("error de E/S en {}: {}", ruta, fuente))]
    Io {
        ruta: String,
        #[source]
        fuente: std::io::Error,
    },

    #[error("{}", crate::tr!("operación cancelada"))]
    Cancelado,

    #[error("{}", crate::tr!("JSON inválido: {}", .0))]
    Json(#[from] serde_json::Error),
}

impl Error {
    pub fn io(ruta: impl AsRef<std::path::Path>, fuente: std::io::Error) -> Self {
        Error::Io {
            ruta: ruta.as_ref().display().to_string(),
            fuente,
        }
    }

    /// Código de salida para el modo silencioso (Datto RMM).
    pub fn codigo_salida(&self) -> i32 {
        match self {
            Error::Bloqueado(_) => 2,
            Error::Plantilla(_)
            | Error::FirmaPlantilla
            | Error::Trabajo(_)
            | Error::Paquete(_)
            | Error::Logo(_) => 3,
            Error::Cancelado => 5,
            _ => 4,
        }
    }
}
