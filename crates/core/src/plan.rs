// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Plan de archivos: qué se escribe en la partición EFI y en la partición
//! CDWIPE. Es independiente del sistema, así que el mismo plan sirve para el
//! modo real (letras de unidad de Windows) y para el modo simulación (carpetas).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::bootpkg::PaqueteArranque;
use crate::job::Trabajo;
use crate::preflight::{Diagnostico, Inventario};
use crate::template::Plantilla;
use crate::{grub, nwipe_conf, Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Destino {
    /// Partición de sistema EFI de Windows.
    Esp,
    /// Partición CDWIPE con ShredOS y la configuración.
    Particion,
}

#[derive(Debug, Clone)]
pub enum Contenido {
    Archivo(PathBuf),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct Entrada {
    pub destino: Destino,
    /// Ruta relativa con `\` (estilo Windows).
    pub ruta: String,
    pub contenido: Contenido,
}

#[derive(Debug, Clone, Serialize)]
pub struct InformePrevio<'a> {
    pub generado: String,
    pub version_app: &'static str,
    pub version_shredos: &'a str,
    pub versiones_arranque: &'a str,
    pub trabajo: &'a Trabajo,
    pub plantilla: PlantillaResumen<'a>,
    pub inventario: &'a Inventario,
    pub diagnostico: &'a Diagnostico,
    pub opciones_nwipe: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlantillaResumen<'a> {
    pub nombre: &'a str,
    pub organizacion: &'a str,
    pub cliente: &'a str,
    pub tecnico: &'a str,
    pub metodo: &'static str,
    pub rondas: u32,
    pub verificacion: &'static str,
    pub blanqueo_final: bool,
    pub con_logo: bool,
    pub firmada: bool,
}

pub struct Plan {
    pub entradas: Vec<Entrada>,
    pub informe_previo_json: String,
    /// Hoja de vida en PDF; también viaja a la partición para salir en la USB.
    pub informe_previo_pdf: Vec<u8>,
    pub nombre_informe_pdf: String,
}

pub fn construir(
    plantilla: &Plantilla,
    trabajo: &Trabajo,
    paquete: &PaqueteArranque,
    inventario: &Inventario,
    diagnostico: &Diagnostico,
) -> Result<Plan> {
    // ShredOS compara el serial exacto (con mayúsculas) contra dmidecode: se usa
    // el que reporta el firmware cuando coincide sin distinguir mayúsculas.
    let mut corregido = trabajo.clone();
    let real = crate::job::normalizar_serial(&inventario.serial);
    if !real.is_empty() && real.eq_ignore_ascii_case(&trabajo.serial_esperado) {
        corregido.serial_esperado = real;
    }
    let trabajo = &corregido;
    let mut e = Vec::new();
    for (origen, ruta) in paquete.archivos_esp() {
        e.push(Entrada {
            destino: Destino::Esp,
            ruta,
            contenido: Contenido::Archivo(origen),
        });
    }
    e.push(Entrada {
        destino: Destino::Esp,
        ruta: r"EFI\debian\grub.cfg".into(),
        contenido: Contenido::Bytes(
            grub::generar_grub_cfg(&plantilla.borrado, trabajo).into_bytes(),
        ),
    });
    for (origen, ruta) in paquete.archivos_particion() {
        e.push(Entrada {
            destino: Destino::Particion,
            ruta,
            contenido: Contenido::Archivo(origen),
        });
    }
    e.push(Entrada {
        destino: Destino::Particion,
        ruta: r"etc\nwipe\nwipe.conf".into(),
        contenido: Contenido::Bytes(
            nwipe_conf::generar_nwipe_conf(plantilla, trabajo).into_bytes(),
        ),
    });
    e.push(Entrada {
        destino: Destino::Particion,
        ruta: r"etc\nwipe\nwipe_customers.csv".into(),
        contenido: Contenido::Bytes(
            nwipe_conf::generar_customers_csv(&plantilla.cliente).into_bytes(),
        ),
    });
    if let Some(logo) = plantilla.logo()? {
        e.push(Entrada {
            destino: Destino::Particion,
            ruta: r"etc\nwipe\logo.jpg".into(),
            contenido: Contenido::Bytes(logo),
        });
    }

    let informe = InformePrevio {
        generado: chrono::Local::now().to_rfc3339(),
        version_app: crate::VERSION,
        version_shredos: &paquete.version_shredos,
        versiones_arranque: &paquete.versiones,
        trabajo,
        plantilla: PlantillaResumen {
            nombre: &plantilla.nombre,
            organizacion: &plantilla.organizacion.nombre,
            cliente: &plantilla.cliente.nombre,
            tecnico: &plantilla.tecnico,
            metodo: plantilla.borrado.metodo.descripcion(),
            rondas: plantilla.borrado.rondas,
            verificacion: plantilla.borrado.verificacion.nwipe(),
            blanqueo_final: plantilla.borrado.blanqueo_final,
            con_logo: plantilla.logo_jpg_base64.is_some(),
            firmada: plantilla.firma.is_some(),
        },
        inventario,
        diagnostico,
        opciones_nwipe: grub::opciones_nwipe(&plantilla.borrado),
    };
    let informe_json = serde_json::to_string_pretty(&informe)?;
    e.push(Entrada {
        destino: Destino::Particion,
        ruta: r"coredata\informe_previo.json".into(),
        contenido: Contenido::Bytes(informe_json.clone().into_bytes()),
    });
    let pdf = crate::informe_pdf::generar(&crate::informe_pdf::DatosInforme {
        plantilla,
        trabajo,
        inventario,
        diagnostico,
        version_shredos: Some(&paquete.version_shredos),
        fecha: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
    });
    let nombre_pdf = crate::informe_pdf::nombre_archivo(&trabajo.orden_trabajo);
    e.push(Entrada {
        destino: Destino::Particion,
        ruta: format!(r"coredata\{nombre_pdf}"),
        contenido: Contenido::Bytes(pdf.clone()),
    });
    Ok(Plan {
        entradas: e,
        informe_previo_json: informe_json,
        informe_previo_pdf: pdf,
        nombre_informe_pdf: nombre_pdf,
    })
}

/// Convierte una ruta con `\` en una ruta bajo `raiz`.
pub fn ruta_bajo(raiz: &Path, relativa: &str) -> PathBuf {
    relativa
        .split(['\\', '/'])
        .filter(|s| !s.is_empty())
        .fold(raiz.to_path_buf(), |p, s| p.join(s))
}

/// Escribe las entradas de un destino bajo `raiz` (letra de unidad o carpeta).
/// Devuelve el número de bytes escritos.
pub fn aplicar(plan: &Plan, destino: Destino, raiz: &Path) -> Result<u64> {
    let mut total = 0u64;
    for en in plan.entradas.iter().filter(|e| e.destino == destino) {
        let dst = ruta_bajo(raiz, &en.ruta);
        if let Some(padre) = dst.parent() {
            std::fs::create_dir_all(padre).map_err(|err| Error::io(padre, err))?;
        }
        match &en.contenido {
            Contenido::Archivo(src) => {
                total += std::fs::copy(src, &dst).map_err(|err| Error::io(&dst, err))?;
            }
            Contenido::Bytes(b) => {
                std::fs::write(&dst, b).map_err(|err| Error::io(&dst, err))?;
                total += b.len() as u64;
            }
        }
    }
    Ok(total)
}
