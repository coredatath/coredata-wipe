// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Validación mínima del logo: JPEG, aproximadamente cuadrado, tamaño razonable.
//! nwipe lo dibuja en un área cuadrada del certificado; ShredOS recomienda
//! entre 256 y 1024 píxeles por lado.

use crate::{Error, Result};

pub const BYTES_MAXIMOS: usize = 2 * 1024 * 1024;

/// Devuelve (ancho, alto) leyendo el marcador SOF del JPEG.
pub fn dimensiones(jpg: &[u8]) -> Result<(u16, u16)> {
    let (ancho, alto, _) = sof(jpg)?;
    Ok((ancho, alto))
}

/// Devuelve (ancho, alto, componentes de color) del marcador SOF.
pub fn sof(jpg: &[u8]) -> Result<(u16, u16, u8)> {
    if jpg.len() < 4 || jpg[0] != 0xFF || jpg[1] != 0xD8 {
        return Err(Error::Logo(crate::tr!("no es un archivo JPEG").into()));
    }
    let mut i = 2;
    while i + 4 <= jpg.len() {
        if jpg[i] != 0xFF {
            return Err(Error::Logo(crate::tr!("estructura JPEG inválida").into()));
        }
        let marcador = jpg[i + 1];
        // Marcadores sin longitud
        if marcador == 0xD8 || (0xD0..=0xD7).contains(&marcador) || marcador == 0x01 {
            i += 2;
            continue;
        }
        if marcador == 0xFF {
            i += 1;
            continue;
        }
        let largo = u16::from_be_bytes([jpg[i + 2], jpg[i + 3]]) as usize;
        let es_sof = matches!(marcador, 0xC0..=0xCF) && !matches!(marcador, 0xC4 | 0xC8 | 0xCC);
        if es_sof {
            if i + 10 > jpg.len() {
                break;
            }
            let alto = u16::from_be_bytes([jpg[i + 5], jpg[i + 6]]);
            let ancho = u16::from_be_bytes([jpg[i + 7], jpg[i + 8]]);
            return Ok((ancho, alto, jpg[i + 9]));
        }
        if marcador == 0xDA {
            break; // inicio de datos de imagen sin haber visto SOF
        }
        i += 2 + largo;
    }
    Err(Error::Logo(
        "no se encontraron las dimensiones del JPEG".into(),
    ))
}

pub fn validar_logo(jpg: &[u8]) -> Result<()> {
    if jpg.len() > BYTES_MAXIMOS {
        return Err(Error::Logo(format!(
            "pesa {} KB; el máximo es {} KB",
            jpg.len() / 1024,
            BYTES_MAXIMOS / 1024
        )));
    }
    let (ancho, alto) = dimensiones(jpg)?;
    if !(64..=2048).contains(&ancho) || !(64..=2048).contains(&alto) {
        return Err(Error::Logo(format!(
            "mide {ancho}x{alto}; debe estar entre 64 y 2048 píxeles por lado"
        )));
    }
    let proporcion = ancho as f64 / alto as f64;
    if !(0.95..=1.05).contains(&proporcion) {
        return Err(Error::Logo(format!(
            "mide {ancho}x{alto}; debe ser cuadrado (proporción 1:1)"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_de_ejemplo_es_valido() {
        let jpg = include_bytes!("../tests/fixtures/logo.jpg");
        assert_eq!(dimensiones(jpg).unwrap(), (512, 512));
        validar_logo(jpg).unwrap();
    }

    #[test]
    fn rechaza_no_jpeg() {
        assert!(validar_logo(b"\x89PNG\r\n\x1a\n").is_err());
    }
}
