// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Convierte cualquier logo PNG o JPEG en el JPEG cuadrado que pide nwipe.

use image::{imageops::FilterType, DynamicImage, ImageFormat, Rgba, RgbaImage};

const LADO: u32 = 512;

/// Centra la imagen sobre un cuadrado blanco de 512 px y la codifica en JPEG.
pub fn normalizar(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("formato no reconocido ({e})"))?;
    let (w, h) = (img.width(), img.height());
    if w < 32 || h < 32 {
        return Err(format!("la imagen es muy pequeña ({w}x{h})"));
    }
    let margen = LADO * 6 / 100;
    let caja = LADO - 2 * margen;
    let escala = (caja as f32 / w as f32).min(caja as f32 / h as f32);
    let (nw, nh) = (
        ((w as f32 * escala).round() as u32).max(1),
        ((h as f32 * escala).round() as u32).max(1),
    );
    let reducida = img.resize_exact(nw, nh, FilterType::Lanczos3).to_rgba8();
    let mut lienzo = RgbaImage::from_pixel(LADO, LADO, Rgba([255, 255, 255, 255]));
    let (ox, oy) = ((LADO - nw) / 2, (LADO - nh) / 2);
    // Mezcla con fondo blanco (los PNG con transparencia quedan bien)
    for (x, y, p) in reducida.enumerate_pixels() {
        let a = p[3] as u32;
        let fondo = 255 * (255 - a);
        let px = Rgba([
            ((p[0] as u32 * a + fondo) / 255) as u8,
            ((p[1] as u32 * a + fondo) / 255) as u8,
            ((p[2] as u32 * a + fondo) / 255) as u8,
            255,
        ]);
        lienzo.put_pixel(ox + x, oy + y, px);
    }
    let rgb = DynamicImage::ImageRgba8(lienzo).to_rgb8();
    let mut salida = std::io::Cursor::new(Vec::new());
    let mut codificador = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut salida, 90);
    codificador
        .encode_image(&rgb)
        .map_err(|e| format!("no se pudo codificar el JPEG ({e})"))?;
    let jpg = salida.into_inner();
    coredata_wipe_core::jpeg::validar_logo(&jpg).map_err(|e| e.to_string())?;
    Ok(jpg)
}

/// Imagen para la vista previa en la interfaz.
pub fn a_imagen_slint(jpg: &[u8]) -> Result<slint::Image, String> {
    let img = image::load_from_memory_with_format(jpg, ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        img.as_raw(),
        img.width(),
        img.height(),
    );
    Ok(slint::Image::from_rgba8(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_png_rectangular_en_jpeg_cuadrado() {
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(300, 120, Rgba([10, 40, 80, 200])))
            .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        let jpg = normalizar(&png).unwrap();
        assert_eq!(
            coredata_wipe_core::jpeg::dimensiones(&jpg).unwrap(),
            (512, 512)
        );
        assert!(a_imagen_slint(&jpg).is_ok());
    }
}
