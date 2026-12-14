// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Paquete de arranque generado por `boot/construir_arranque.sh`:
//! shim, GRUB y kernel firmados de Debian más el initrd con ShredOS.
//! Antes de copiar nada al equipo se verifican las sumas SHA-256.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// Archivos que deben estar en el paquete (rutas relativas, con `/`).
pub const ARCHIVOS_REQUERIDOS: [&str; 6] = [
    "EFI/CoreDataWipe/shimx64.efi",
    "EFI/CoreDataWipe/grubx64.efi",
    "boot/vmlinuz",
    "boot/initrd.img",
    "boot/version.txt",
    "boot/shredos.id",
];

#[derive(Debug, Clone)]
pub struct PaqueteArranque {
    pub raiz: PathBuf,
    /// Contenido de `VERSIONES.txt`.
    pub versiones: String,
    /// Versión de ShredOS (`boot/version.txt`).
    pub version_shredos: String,
}

impl PaqueteArranque {
    pub fn ruta(&self, relativa: &str) -> PathBuf {
        relativa
            .split('/')
            .fold(self.raiz.clone(), |p, s| p.join(s))
    }

    /// Archivos que van a la partición EFI: (origen, ruta relativa dentro de la ESP).
    pub fn archivos_esp(&self) -> Vec<(PathBuf, String)> {
        vec![
            (
                self.ruta("EFI/CoreDataWipe/shimx64.efi"),
                r"EFI\CoreDataWipe\shimx64.efi".into(),
            ),
            (
                self.ruta("EFI/CoreDataWipe/grubx64.efi"),
                r"EFI\CoreDataWipe\grubx64.efi".into(),
            ),
        ]
    }

    /// Archivos que van a la partición CDWIPE: (origen, ruta relativa dentro de CDWIPE).
    pub fn archivos_particion(&self) -> Vec<(PathBuf, String)> {
        ["vmlinuz", "initrd.img", "version.txt", "shredos.id"]
            .iter()
            .map(|n| (self.ruta(&format!("boot/{n}")), format!(r"boot\{n}")))
            .collect()
    }
}

/// Carpeta del paquete de arranque: `CDWIPE_PAQUETE` si está definida, si no
/// la carpeta `arranque` junto al ejecutable (donde la deja el instalador).
pub fn ruta_predeterminada() -> PathBuf {
    if let Some(p) = std::env::var_os("CDWIPE_PAQUETE") {
        return PathBuf::from(p);
    }
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("arranque")))
        .unwrap_or_else(|| PathBuf::from("arranque"))
}

pub fn sha256_archivo(ruta: &Path) -> Result<String> {
    let mut f = std::fs::File::open(ruta).map_err(|e| Error::io(ruta, e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| Error::io(ruta, e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Verifica que el paquete esté completo y que todas las sumas coincidan.
pub fn verificar(raiz: &Path) -> Result<PaqueteArranque> {
    let sumas_ruta = raiz.join("SHA256SUMS");
    let sumas = std::fs::read_to_string(&sumas_ruta).map_err(|e| Error::io(&sumas_ruta, e))?;
    let mut listados = Vec::new();
    for (n, linea) in sumas.lines().enumerate() {
        let linea = linea.trim();
        if linea.is_empty() {
            continue;
        }
        let (hash, rel) = linea.split_once(char::is_whitespace).ok_or_else(|| {
            Error::Paquete(format!("SHA256SUMS línea {}: formato inválido", n + 1))
        })?;
        let rel = rel.trim().trim_start_matches('*').trim_start_matches("./");
        if rel.contains("..") {
            return Err(Error::Paquete(format!(
                "ruta no permitida en SHA256SUMS: {rel}"
            )));
        }
        let ruta = rel.split('/').fold(raiz.to_path_buf(), |p, s| p.join(s));
        let real = sha256_archivo(&ruta)?;
        if !real.eq_ignore_ascii_case(hash) {
            return Err(Error::Paquete(format!(
                "la suma SHA-256 de {rel} no coincide; el paquete está dañado o fue modificado"
            )));
        }
        listados.push(rel.to_string());
    }
    for req in ARCHIVOS_REQUERIDOS {
        if !listados.iter().any(|l| l == req) {
            return Err(Error::Paquete(format!("falta {req} en SHA256SUMS")));
        }
    }
    let pk = PaqueteArranque {
        raiz: raiz.to_path_buf(),
        versiones: std::fs::read_to_string(raiz.join("VERSIONES.txt")).unwrap_or_default(),
        version_shredos: std::fs::read_to_string(raiz.join("boot").join("version.txt"))
            .map_err(|e| Error::io(raiz.join("boot/version.txt"), e))?
            .trim()
            .to_string(),
    };
    for (origen, _) in pk.archivos_esp() {
        let mut cabecera = [0u8; 2];
        std::fs::File::open(&origen)
            .and_then(|mut f| f.read_exact(&mut cabecera))
            .map_err(|e| Error::io(&origen, e))?;
        if &cabecera != b"MZ" {
            return Err(Error::Paquete(format!(
                "{} no es un ejecutable EFI",
                origen.display()
            )));
        }
    }
    Ok(pk)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paquete_falso(dir: &Path) {
        for rel in ARCHIVOS_REQUERIDOS {
            let p = rel.split('/').fold(dir.to_path_buf(), |p, s| p.join(s));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let contenido: &[u8] = if rel.ends_with(".efi") {
                b"MZ prueba"
            } else if rel.ends_with("version.txt") {
                b"2025.11_32_x86-64_v0.43.1\n"
            } else {
                b"contenido"
            };
            std::fs::write(&p, contenido).unwrap();
        }
        let mut sumas = String::new();
        for rel in ARCHIVOS_REQUERIDOS {
            let p = rel.split('/').fold(dir.to_path_buf(), |p, s| p.join(s));
            sumas += &format!("{}  ./{}\n", sha256_archivo(&p).unwrap(), rel);
        }
        std::fs::write(dir.join("SHA256SUMS"), sumas).unwrap();
    }

    fn dir_temporal(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cdwipe-test-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn paquete_valido() {
        let d = dir_temporal("ok");
        paquete_falso(&d);
        let pk = verificar(&d).unwrap();
        assert_eq!(pk.version_shredos, "2025.11_32_x86-64_v0.43.1");
        assert_eq!(pk.archivos_particion().len(), 4);
    }

    #[test]
    fn detecta_modificacion() {
        let d = dir_temporal("mod");
        paquete_falso(&d);
        std::fs::write(d.join("boot").join("initrd.img"), b"alterado").unwrap();
        assert!(matches!(verificar(&d), Err(Error::Paquete(_))));
    }
}
