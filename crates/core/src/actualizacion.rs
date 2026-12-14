// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Búsqueda de versiones nuevas en las publicaciones de GitHub.
//!
//! Se consulta `releases/latest` (que nunca devuelve borradores ni versiones
//! preliminares). Para actualizar se descarga el instalador y `SHA256SUMS` de la
//! misma publicación, se comprueba la suma y solo entonces se ejecuta.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::platform::powershell;
use crate::{Error, Result};

/// Repositorio `dueño/nombre`. Se puede cambiar al compilar con la variable
/// de entorno `CDWIPE_REPOSITORIO`.
pub const REPOSITORIO: &str = match option_env!("CDWIPE_REPOSITORIO") {
    Some(r) => r,
    None => "coredatath/coredata-wipe",
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activo {
    pub nombre: String,
    pub url: String,
    #[serde(default)]
    pub tamano: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publicacion {
    /// Etiqueta tal como está en GitHub, por ejemplo `v0.4.0`.
    pub version: String,
    /// Página de la publicación.
    pub url: String,
    #[serde(default)]
    pub notas: String,
    #[serde(default)]
    pub activos: Vec<Activo>,
}

impl Publicacion {
    /// Versión sin la `v` inicial.
    pub fn version_limpia(&self) -> &str {
        self.version.trim().trim_start_matches(['v', 'V'])
    }

    /// El instalador de Windows publicado (`…-setup.exe`).
    pub fn instalador(&self) -> Option<&Activo> {
        self.activos
            .iter()
            .find(|a| a.nombre.to_ascii_lowercase().ends_with("-setup.exe"))
    }

    pub fn sumas(&self) -> Option<&Activo> {
        self.activos.iter().find(|a| a.nombre == "SHA256SUMS")
    }

    /// Se puede actualizar desde la aplicación: hay instalador y sumas para verificarlo.
    pub fn instalable(&self) -> bool {
        self.instalador().is_some() && self.sumas().is_some()
    }
}

/// Convierte "v1.2.3", "1.2" o "1.2.3-beta" en (1, 2, 3). Lo que no se entiende vale 0.
pub fn partes_version(v: &str) -> (u32, u32, u32) {
    let limpia = v.trim().trim_start_matches(['v', 'V']);
    let base = limpia.split(['-', '+']).next().unwrap_or("");
    let mut n = base.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        n.next().unwrap_or(0),
        n.next().unwrap_or(0),
        n.next().unwrap_or(0),
    )
}

pub fn es_mas_nueva(remota: &str, local: &str) -> bool {
    partes_version(remota) > partes_version(local)
}

/// Consulta la última publicación. Devuelve `Some` solo si es más nueva que esta versión.
pub fn buscar() -> Result<Option<Publicacion>> {
    if let Ok(v) = std::env::var("CDWIPE_SIMULAR_ACTUALIZACION") {
        // Para probar la interfaz sin publicar nada
        let p = Publicacion {
            version: format!("v{v}"),
            url: format!("https://github.com/{REPOSITORIO}/releases"),
            notas: String::new(),
            activos: Vec::new(),
        };
        return Ok(es_mas_nueva(&p.version, crate::VERSION).then_some(p));
    }
    let v = powershell::ejecutar(
        "buscar actualización",
        powershell::ACTUALIZACION,
        json!({ "accion": "consultar", "repositorio": REPOSITORIO }),
    )?;
    let p: Publicacion = serde_json::from_value(v)?;
    Ok(es_mas_nueva(&p.version, crate::VERSION).then_some(p))
}

/// Descarga el instalador, comprueba su suma con `SHA256SUMS` y lo ejecuta.
/// Quien llama debe cerrar la aplicación enseguida para que el instalador pueda
/// reemplazar los archivos.
pub fn descargar_e_instalar(p: &Publicacion) -> Result<String> {
    let (Some(inst), Some(sumas)) = (p.instalador(), p.sumas()) else {
        return Err(Error::Paquete(
            "la publicación no incluye el instalador y SHA256SUMS; descárguelo desde la página"
                .into(),
        ));
    };
    if inst.nombre.contains(['/', '\\']) || inst.nombre.contains("..") {
        return Err(Error::Paquete(
            crate::tr!("nombre de instalador no válido").into(),
        ));
    }
    let v = powershell::ejecutar(
        "actualizar",
        powershell::ACTUALIZACION,
        json!({
            "accion": "instalar",
            "nombre": inst.nombre,
            "url": inst.url,
            "url_sumas": sumas.url,
        }),
    )?;
    Ok(v.get("ruta")
        .and_then(|r| r.as_str())
        .unwrap_or_default()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("v0.4.0", "0.3.0"));
        assert!(es_mas_nueva("0.3.1", "0.3.0"));
        assert!(es_mas_nueva("v1.0", "0.9.9"));
        assert!(!es_mas_nueva("v0.3.0", "0.3.0"));
        assert!(!es_mas_nueva("v0.2.9", "0.3.0"));
        assert!(!es_mas_nueva("basura", "0.3.0"));
        assert_eq!(partes_version("v1.2.3-beta.1"), (1, 2, 3));
    }

    #[test]
    fn reconoce_activos() {
        let p = Publicacion {
            version: "v0.4.0".into(),
            url: String::new(),
            notas: String::new(),
            activos: vec![
                Activo {
                    nombre: "CoreDataWipe-0.4.0-setup.exe".into(),
                    url: "u1".into(),
                    tamano: 1,
                },
                Activo {
                    nombre: "SHA256SUMS".into(),
                    url: "u2".into(),
                    tamano: 1,
                },
            ],
        };
        assert!(p.instalable());
        assert_eq!(p.version_limpia(), "0.4.0");
    }
}
