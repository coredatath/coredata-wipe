// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Hoja de vida del equipo: informe previo al borrado en PDF.
//!
//! Generador PDF mínimo y sin dependencias: fuentes estándar Helvetica con
//! WinAnsiEncoding (cubre el español) y el logo JPEG incrustado tal cual
//! (DCTDecode). Así el ejecutable no carga fuentes ni bibliotecas de PDF.

mod metricas;

use std::fmt::Write as _;

use crate::job::Trabajo;
use crate::preflight::{Diagnostico, Inventario, Nivel};
use crate::template::Plantilla;
use crate::{grub, jpeg};

/// Datos de entrada del informe.
pub struct DatosInforme<'a> {
    pub plantilla: &'a Plantilla,
    pub trabajo: &'a Trabajo,
    pub inventario: &'a Inventario,
    pub diagnostico: &'a Diagnostico,
    /// Versión de ShredOS del paquete de arranque, si se conoce.
    pub version_shredos: Option<&'a str>,
    /// Fecha y hora legibles (por ejemplo "2026-12-14 10:50").
    pub fecha: String,
}

/// Nombre de archivo del informe para una orden de trabajo.
pub fn nombre_archivo(orden: &str) -> String {
    let limpio: String = orden
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    crate::tr!("informe_previo_{}.pdf", limpio)
}

// ---------------------------------------------------------------------------
// Diseño

const ANCHO: f32 = 612.0; // Carta
const ALTO: f32 = 792.0;
const MARGEN: f32 = 48.0;
const PIE: f32 = 44.0;
const UTIL: f32 = ANCHO - 2.0 * MARGEN;

type Color = (f32, f32, f32);
const AZUL: Color = (0.05, 0.16, 0.30);
const GRIS: Color = (0.40, 0.43, 0.47);
const TEXTO: Color = (0.10, 0.11, 0.13);
const LINEA: Color = (0.82, 0.84, 0.87);
const FONDO: Color = (0.95, 0.96, 0.97);
const ROJO: Color = (0.70, 0.10, 0.10);
const AMBAR: Color = (0.62, 0.40, 0.00);
const VERDE: Color = (0.10, 0.45, 0.20);

#[derive(Clone, Copy)]
enum Fuente {
    Normal,
    Negrita,
}

impl Fuente {
    fn nombre(self) -> &'static str {
        match self {
            Fuente::Normal => "/F1",
            Fuente::Negrita => "/F2",
        }
    }
    fn anchos(self) -> &'static [u16; 256] {
        match self {
            Fuente::Normal => &metricas::HELVETICA,
            Fuente::Negrita => &metricas::HELVETICA_BOLD,
        }
    }
}

/// Convierte a WinAnsiEncoding (Windows-1252). Lo que no existe queda como '?'.
fn winansi(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|c| match c {
            '\u{20}'..='\u{7e}' => c as u8,
            '\u{a0}'..='\u{ff}' => c as u32 as u8,
            '€' => 0x80,
            '‚' => 0x82,
            '„' => 0x84,
            '…' => 0x85,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '™' => 0x99,
            '\t' | '\n' | '\r' => b' ',
            _ => b'?',
        })
        .collect()
}

fn ancho_texto(texto: &str, fuente: Fuente, tam: f32) -> f32 {
    let a = fuente.anchos();
    winansi(texto)
        .iter()
        .map(|&b| a[b as usize] as f32)
        .sum::<f32>()
        * tam
        / 1000.0
}

/// Corta en líneas que caben en `ancho`.
fn partir(texto: &str, fuente: Fuente, tam: f32, ancho: f32) -> Vec<String> {
    let mut lineas = Vec::new();
    for parrafo in texto.split('\n') {
        let mut actual = String::new();
        for palabra in parrafo.split_whitespace() {
            let prueba = if actual.is_empty() {
                palabra.to_string()
            } else {
                format!("{actual} {palabra}")
            };
            if ancho_texto(&prueba, fuente, tam) <= ancho || actual.is_empty() {
                // Palabra sola más ancha que la columna: se corta por caracteres
                if actual.is_empty() && ancho_texto(&prueba, fuente, tam) > ancho {
                    let mut trozo = String::new();
                    for c in palabra.chars() {
                        trozo.push(c);
                        if ancho_texto(&trozo, fuente, tam) > ancho {
                            trozo.pop();
                            lineas.push(std::mem::take(&mut trozo));
                            trozo.push(c);
                        }
                    }
                    actual = trozo;
                } else {
                    actual = prueba;
                }
            } else {
                lineas.push(std::mem::replace(&mut actual, palabra.to_string()));
            }
        }
        lineas.push(actual);
    }
    if lineas.is_empty() {
        lineas.push(String::new());
    }
    lineas
}

fn cadena_pdf(texto: &str) -> String {
    // Los bytes > 0x7f se escriben en octal para que el flujo quede en ASCII.
    let mut s = String::from("(");
    for b in winansi(texto) {
        match b {
            b'(' | b')' | b'\\' => {
                s.push('\\');
                s.push(b as char);
            }
            0x20..=0x7e => s.push(b as char),
            _ => {
                let _ = write!(s, "\\{b:03o}");
            }
        }
    }
    s.push(')');
    s
}

struct Logo {
    datos: Vec<u8>,
    ancho: u16,
    alto: u16,
    componentes: u8,
}

struct Lienzo {
    paginas: Vec<String>,
    y: f32,
    encabezado: String,
}

impl Lienzo {
    fn nuevo(encabezado: String) -> Self {
        Lienzo {
            paginas: vec![String::new()],
            y: ALTO - MARGEN,
            encabezado,
        }
    }

    fn pagina(&mut self) -> &mut String {
        self.paginas.last_mut().expect("siempre hay una página")
    }

    fn texto(&mut self, x: f32, y: f32, tam: f32, fuente: Fuente, color: Color, t: &str) {
        let s = cadena_pdf(t);
        let _ = writeln!(
            self.pagina(),
            "BT {} {:.2} Tf {:.3} {:.3} {:.3} rg {:.2} {:.2} Td {} Tj ET",
            fuente.nombre(),
            tam,
            color.0,
            color.1,
            color.2,
            x,
            y,
            s
        );
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let _ = writeln!(
            self.pagina(),
            "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f",
            color.0,
            color.1,
            color.2
        );
    }

    fn linea(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Color, grosor: f32) {
        let _ = writeln!(
            self.pagina(),
            "{:.3} {:.3} {:.3} RG {grosor:.2} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S",
            color.0,
            color.1,
            color.2
        );
    }

    /// Asegura `alto` puntos libres; si no, pasa de página.
    fn espacio(&mut self, alto: f32) {
        if self.y - alto < MARGEN + PIE {
            self.paginas.push(String::new());
            self.y = ALTO - MARGEN;
            let enc = self.encabezado.clone();
            self.texto(MARGEN, self.y - 8.0, 8.0, Fuente::Normal, GRIS, &enc);
            self.linea(
                MARGEN,
                self.y - 14.0,
                ANCHO - MARGEN,
                self.y - 14.0,
                LINEA,
                0.5,
            );
            self.y -= 28.0;
        }
    }

    fn seccion(&mut self, titulo: &str) {
        self.espacio(48.0);
        self.y -= 14.0;
        self.texto(MARGEN, self.y - 11.0, 11.0, Fuente::Negrita, AZUL, titulo);
        self.y -= 16.0;
        self.linea(MARGEN, self.y, ANCHO - MARGEN, self.y, AZUL, 0.8);
        self.y -= 6.0;
    }

    /// Fila "etiqueta: valor" con el valor partido en líneas.
    fn fila(&mut self, etiqueta: &str, valor: &str) {
        let col = 150.0;
        let lineas = partir(
            if valor.trim().is_empty() {
                "—"
            } else {
                valor
            },
            Fuente::Normal,
            9.5,
            UTIL - col,
        );
        let alto = 13.0 * lineas.len() as f32 + 3.0;
        self.espacio(alto);
        self.texto(MARGEN, self.y - 10.0, 9.0, Fuente::Negrita, GRIS, etiqueta);
        for (i, l) in lineas.iter().enumerate() {
            self.texto(
                MARGEN + col,
                self.y - 10.0 - 13.0 * i as f32,
                9.5,
                Fuente::Normal,
                TEXTO,
                l,
            );
        }
        self.y -= alto;
    }

    fn parrafo(&mut self, texto: &str, tam: f32, color: Color) {
        for l in partir(texto, Fuente::Normal, tam, UTIL) {
            self.espacio(tam + 4.0);
            self.texto(MARGEN, self.y - tam, tam, Fuente::Normal, color, &l);
            self.y -= tam + 4.0;
        }
    }

    fn tabla(&mut self, columnas: &[(&str, f32)], filas: &[Vec<String>]) {
        let tam = 8.5;
        let cabecera = |l: &mut Lienzo| {
            l.espacio(18.0);
            l.rect(MARGEN, l.y - 16.0, UTIL, 16.0, FONDO);
            let mut x = MARGEN + 4.0;
            for (nombre, ancho) in columnas {
                l.texto(x, l.y - 11.5, 8.0, Fuente::Negrita, GRIS, nombre);
                x += ancho;
            }
            l.y -= 16.0;
        };
        cabecera(self);
        for fila in filas {
            let partes: Vec<Vec<String>> = fila
                .iter()
                .zip(columnas)
                .map(|(v, (_, ancho))| partir(v, Fuente::Normal, tam, ancho - 8.0))
                .collect();
            let n = partes.iter().map(Vec::len).max().unwrap_or(1);
            let alto = 12.0 * n as f32 + 6.0;
            let pagina_antes = self.paginas.len();
            self.espacio(alto);
            if self.paginas.len() != pagina_antes {
                cabecera(self);
            }
            let mut x = MARGEN + 4.0;
            for (lineas, (_, ancho)) in partes.iter().zip(columnas) {
                for (i, l) in lineas.iter().enumerate() {
                    self.texto(
                        x,
                        self.y - 11.0 - 12.0 * i as f32,
                        tam,
                        Fuente::Normal,
                        TEXTO,
                        l,
                    );
                }
                x += ancho;
            }
            self.y -= alto;
            self.linea(MARGEN, self.y, ANCHO - MARGEN, self.y, LINEA, 0.4);
        }
    }

    fn punto(&mut self, color: Color, etiqueta: &str, texto: &str) {
        let lineas = partir(texto, Fuente::Normal, 9.5, UTIL - 70.0);
        let alto = 13.0 * lineas.len() as f32 + 4.0;
        self.espacio(alto);
        self.rect(MARGEN, self.y - 10.5, 3.0, 9.0, color);
        self.texto(
            MARGEN + 8.0,
            self.y - 10.0,
            8.5,
            Fuente::Negrita,
            color,
            etiqueta,
        );
        for (i, l) in lineas.iter().enumerate() {
            self.texto(
                MARGEN + 70.0,
                self.y - 10.0 - 13.0 * i as f32,
                9.5,
                Fuente::Normal,
                TEXTO,
                l,
            );
        }
        self.y -= alto;
    }
}

fn gb(bytes: u64) -> String {
    let g = bytes as f64 / 1024f64.powi(3);
    if g >= 1000.0 {
        format!("{:.2} TB", g / 1024.0)
    } else {
        format!("{g:.0} GB")
    }
}

fn si_no(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => crate::tr!("Sí"),
        Some(false) => "No",
        None => crate::tr!("Desconocido"),
    }
}

/// Genera el PDF de la hoja de vida.
pub fn generar(d: &DatosInforme) -> Vec<u8> {
    let p = d.plantilla;
    let t = d.trabajo;
    let inv = d.inventario;

    let logo = p.logo().ok().flatten().and_then(|datos| {
        let (ancho, alto, componentes) = jpeg::sof(&datos).ok()?;
        matches!(componentes, 1 | 3 | 4).then_some(Logo {
            datos,
            ancho,
            alto,
            componentes,
        })
    });

    let mut l = Lienzo::nuevo(crate::tr!(
        "Hoja de vida del equipo · Orden {} · {} {} · S/N {}",
        t.orden_trabajo,
        inv.fabricante,
        inv.modelo,
        inv.serial
    ));

    // Encabezado de la primera página
    let mut x_titulo = MARGEN;
    if logo.is_some() {
        let _ = writeln!(
            l.pagina(),
            "q 56 0 0 56 {MARGEN:.2} {:.2} cm /Im1 Do Q",
            ALTO - MARGEN - 56.0
        );
        x_titulo += 68.0;
    }
    l.texto(
        x_titulo,
        ALTO - MARGEN - 16.0,
        17.0,
        Fuente::Negrita,
        AZUL,
        crate::tr!("Hoja de vida del equipo"),
    );
    l.texto(
        x_titulo,
        ALTO - MARGEN - 32.0,
        10.0,
        Fuente::Normal,
        GRIS,
        crate::tr!("Informe previo al borrado seguro de datos"),
    );
    l.texto(
        x_titulo,
        ALTO - MARGEN - 48.0,
        9.0,
        Fuente::Normal,
        GRIS,
        &format!("{} · {}", p.organizacion.nombre, d.fecha),
    );
    l.y = ALTO - MARGEN - 66.0;

    // Recuadro con lo esencial
    let esencial = [
        (crate::tr!("Orden de trabajo"), t.orden_trabajo.clone()),
        (
            crate::tr!("Activo"),
            t.etiqueta_activo.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            crate::tr!("Serial"),
            if t.serial_manual {
                t.serial_esperado.clone()
            } else {
                inv.serial.clone()
            },
        ),
        (crate::tr!("Cliente"), p.cliente.nombre.clone()),
    ];
    l.rect(MARGEN, l.y - 42.0, UTIL, 42.0, FONDO);
    let ancho_col = UTIL / 4.0;
    for (i, (k, v)) in esencial.iter().enumerate() {
        let x = MARGEN + 10.0 + ancho_col * i as f32;
        l.texto(x, l.y - 15.0, 7.5, Fuente::Negrita, GRIS, &k.to_uppercase());
        let v = partir(v, Fuente::Negrita, 10.0, ancho_col - 16.0)
            .into_iter()
            .next()
            .unwrap_or_default();
        l.texto(x, l.y - 30.0, 10.0, Fuente::Negrita, TEXTO, &v);
    }
    l.y -= 48.0;

    l.seccion(crate::tr!("Cliente y servicio"));
    l.fila(crate::tr!("Cliente"), &p.cliente.nombre);
    l.fila(crate::tr!("Dirección"), &p.cliente.direccion);
    l.fila(
        crate::tr!("Contacto"),
        &format!("{} · {}", p.cliente.contacto, p.cliente.telefono),
    );
    l.fila(crate::tr!("Prestador del servicio"), &p.organizacion.nombre);
    l.fila(
        crate::tr!("Contacto del prestador"),
        &format!(
            "{} · {} · {}",
            p.organizacion.contacto, p.organizacion.telefono, p.organizacion.direccion
        ),
    );
    l.fila(crate::tr!("Técnico"), &p.tecnico);
    if let Some(dest) = &t.destino {
        l.fila(crate::tr!("Destino del equipo"), dest);
    }

    l.seccion(crate::tr!("Equipo"));
    l.fila(
        crate::tr!("Fabricante y modelo"),
        &format!("{} {}", inv.fabricante, inv.modelo),
    );
    l.fila(
        crate::tr!("Número de serie"),
        &if t.serial_manual && !t.serial_esperado.trim().is_empty() {
            crate::tr!(
                "{} (escrito por el técnico; el firmware no lo reporta)",
                t.serial_esperado.trim()
            )
        } else {
            inv.serial.clone()
        },
    );
    l.fila("UUID", &inv.uuid);
    l.fila(crate::tr!("Nombre en Windows"), &inv.nombre_equipo);
    l.fila(crate::tr!("Procesador"), &inv.cpu);
    l.fila(crate::tr!("Memoria RAM"), &gb(inv.ram_bytes));
    l.fila("BIOS / UEFI", &inv.bios);
    l.fila(crate::tr!("Sistema operativo"), &inv.windows);

    l.seccion(crate::tr!("Almacenamiento"));
    let filas: Vec<Vec<String>> = inv
        .discos
        .iter()
        .map(|dk| {
            vec![
                dk.numero.to_string(),
                dk.modelo.clone(),
                dk.serial.clone(),
                gb(dk.tamano_bytes),
                format!("{} {}", dk.bus, dk.tipo_medio),
                dk.salud.clone(),
            ]
        })
        .collect();
    if filas.is_empty() {
        l.parrafo(crate::tr!("No se detectaron discos."), 9.5, TEXTO);
    } else {
        l.tabla(
            &[
                ("#", 24.0),
                (crate::tr!("Modelo"), 150.0),
                (crate::tr!("Serial"), 140.0),
                (crate::tr!("Capacidad"), 66.0),
                (crate::tr!("Tipo"), 70.0),
                (crate::tr!("Estado"), UTIL - 450.0),
            ],
            &filas,
        );
    }
    l.y -= 4.0;
    l.fila(
        crate::tr!("Unidad C:"),
        &crate::tr!(
            "{} en total, {} libres",
            gb(inv.c_tamano_bytes),
            gb(inv.c_libre_bytes)
        ),
    );

    if let Some(b) = &inv.bateria {
        l.seccion(crate::tr!("Batería"));
        l.fila(
            crate::tr!("Carga actual"),
            &b.carga_pct.map(|c| format!("{c} %")).unwrap_or_default(),
        );
        l.fila(
            crate::tr!("Conectado a la corriente"),
            si_no(b.conectado_ac),
        );
        let salud = match (b.capacidad_actual_mwh, b.capacidad_diseno_mwh) {
            (Some(a), Some(dz)) if dz > 0 => crate::tr!(
                "{} % de la capacidad de diseño ({} de {} mWh)",
                format!("{:.0}", a as f64 * 100.0 / dz as f64),
                a,
                dz
            ),
            _ => crate::tr!("No disponible").into(),
        };
        l.fila(crate::tr!("Salud"), &salud);
    }

    l.seccion(crate::tr!("Seguridad del arranque"));
    l.fila("Firmware", &inv.firmware);
    l.fila("Secure Boot", si_no(inv.secure_boot));
    l.fila(
        crate::tr!("Compatibilidad"),
        &d.diagnostico.compatibilidad.descripcion(),
    );
    let bl = match &inv.bitlocker {
        Some(b) => crate::tr!(
            "Protección {}, volumen {}{}",
            b.proteccion,
            b.estado_volumen,
            if b.metodo.is_empty() || b.metodo == "None" {
                String::new()
            } else {
                format!(", {}", b.metodo)
            }
        ),
        None => crate::tr!("No disponible en esta edición de Windows").into(),
    };
    l.fila(crate::tr!("BitLocker en C:"), &bl);

    l.seccion(crate::tr!("Borrado programado"));
    l.fila(crate::tr!("Método"), p.borrado.metodo.descripcion());
    l.fila(crate::tr!("Rondas"), &p.borrado.rondas.to_string());
    l.fila(
        crate::tr!("Verificación"),
        match p.borrado.verificacion.nwipe() {
            "off" => crate::tr!("Sin verificación"),
            "last" => crate::tr!("Verificación de la última pasada"),
            _ => crate::tr!("Verificación de todas las pasadas"),
        },
    );
    l.fila(
        crate::tr!("Pasada final en ceros"),
        if p.borrado.blanqueo_final {
            crate::tr!("Sí")
        } else {
            "No"
        },
    );
    l.fila(
        crate::tr!("Alcance"),
        crate::tr!("Todos los discos internos del equipo. Las memorias USB no se borran."),
    );
    l.fila(
        crate::tr!("Opciones de nwipe"),
        &grub::opciones_nwipe(&p.borrado),
    );
    if let Some(v) = d.version_shredos {
        l.fila(
            crate::tr!("Sistema de borrado"),
            &format!("ShredOS {v} (nwipe)"),
        );
    }

    l.seccion(crate::tr!("Diagnóstico previo"));
    let estado = if d.diagnostico.apto {
        (
            VERDE,
            crate::tr!("APTO"),
            crate::tr!("El equipo cumple las condiciones para el borrado."),
        )
    } else {
        (
            ROJO,
            crate::tr!("NO APTO"),
            crate::tr!("El equipo tiene bloqueos que impiden programar el borrado."),
        )
    };
    l.punto(estado.0, estado.1, estado.2);
    for pr in &d.diagnostico.problemas {
        match pr.nivel {
            Nivel::Bloqueo => l.punto(ROJO, crate::tr!("BLOQUEO"), &pr.mensaje),
            Nivel::Aviso => l.punto(AMBAR, crate::tr!("AVISO"), &pr.mensaje),
        }
    }

    if let Some(obs) = t.observaciones.as_deref().filter(|o| !o.trim().is_empty()) {
        l.seccion(crate::tr!("Observaciones"));
        l.parrafo(obs, 9.5, TEXTO);
    }

    l.seccion(crate::tr!("Constancia"));
    l.parrafo(
        crate::tr!("Este documento registra el estado del equipo antes del borrado. Al terminar, el sistema de borrado emite un certificado por cada disco y un certificado del equipo con el mismo número de orden; esos certificados son la prueba del borrado."),
        9.0,
        GRIS,
    );
    l.espacio(60.0);
    l.y -= 44.0;
    for (i, rotulo) in [
        crate::tr!("Técnico responsable"),
        crate::tr!("Recibido por"),
    ]
    .iter()
    .enumerate()
    {
        let x = MARGEN + i as f32 * (UTIL / 2.0 + 10.0);
        let w = UTIL / 2.0 - 10.0;
        l.linea(x, l.y, x + w, l.y, TEXTO, 0.6);
        l.texto(x, l.y - 12.0, 8.5, Fuente::Normal, GRIS, rotulo);
    }
    l.y -= 20.0;

    // Pie con número de página
    let total = l.paginas.len();
    let pie_izq = format!(
        "CoreData Wipe {} · {}",
        crate::VERSION,
        p.organizacion.nombre
    );
    for (i, pagina) in l.paginas.iter_mut().enumerate() {
        let der = crate::tr!("Página {} de {}", i + 1, total);
        let x_der = ANCHO - MARGEN - ancho_texto(&der, Fuente::Normal, 7.5);
        let _ = writeln!(
            pagina,
            "{:.3} {:.3} {:.3} RG 0.4 w {MARGEN:.2} {:.2} m {:.2} {:.2} l S",
            LINEA.0,
            LINEA.1,
            LINEA.2,
            MARGEN + 12.0,
            ANCHO - MARGEN,
            MARGEN + 12.0
        );
        for (x, t) in [(MARGEN, cadena_pdf(&pie_izq)), (x_der, cadena_pdf(&der))] {
            let _ = writeln!(
                pagina,
                "BT /F1 7.5 Tf {:.3} {:.3} {:.3} rg {x:.2} {:.2} Td {t} Tj ET",
                GRIS.0, GRIS.1, GRIS.2, MARGEN
            );
        }
    }

    ensamblar(&l.paginas, logo.as_ref(), &t.orden_trabajo)
}

/// Escribe la estructura del PDF (objetos, xref y trailer).
fn ensamblar(paginas: &[String], logo: Option<&Logo>, orden: &str) -> Vec<u8> {
    let mut objetos: Vec<Vec<u8>> = Vec::new();
    // 1 catálogo, 2 páginas, 3 F1, 4 F2, 5 info, 6 imagen (opcional), luego páginas y contenidos
    let n_img = 6;
    let primero = if logo.is_some() { 7 } else { 6 };
    let kids: Vec<String> = (0..paginas.len())
        .map(|i| format!("{} 0 R", primero + 2 * i))
        .collect();
    objetos.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objetos.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            paginas.len()
        )
        .into_bytes(),
    );
    for base in ["Helvetica", "Helvetica-Bold"] {
        objetos.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>"
            )
            .into_bytes(),
        );
    }
    objetos.push(
        format!(
            "<< /Title {} /Producer {} >>",
            cadena_pdf(&crate::tr!("Hoja de vida del equipo - {}", orden)),
            cadena_pdf(&format!("CoreData Wipe {}", crate::VERSION))
        )
        .into_bytes(),
    );
    if let Some(img) = logo {
        let espacio = match img.componentes {
            1 => "/DeviceGray",
            4 => "/DeviceCMYK /Decode [1 0 1 0 1 0 1 0]",
            _ => "/DeviceRGB",
        };
        let mut o = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {espacio} \
             /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            img.ancho,
            img.alto,
            img.datos.len()
        )
        .into_bytes();
        o.extend_from_slice(&img.datos);
        o.extend_from_slice(b"\nendstream");
        objetos.push(o);
    }
    let recursos = if logo.is_some() {
        format!("<< /Font << /F1 3 0 R /F2 4 0 R >> /XObject << /Im1 {n_img} 0 R >> >>")
    } else {
        "<< /Font << /F1 3 0 R /F2 4 0 R >> >>".to_string()
    };
    for (i, contenido) in paginas.iter().enumerate() {
        let n_contenido = primero + 2 * i + 1;
        objetos.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {ANCHO} {ALTO}] \
                 /Resources {recursos} /Contents {n_contenido} 0 R >>"
            )
            .into_bytes(),
        );
        let mut o = format!("<< /Length {} >>\nstream\n", contenido.len()).into_bytes();
        o.extend_from_slice(contenido.as_bytes());
        o.extend_from_slice(b"endstream");
        objetos.push(o);
    }

    let mut pdf = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut desplazamientos = Vec::with_capacity(objetos.len());
    for (i, o) in objetos.iter().enumerate() {
        desplazamientos.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(o);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    let mut tabla = format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1);
    for d in desplazamientos {
        let _ = writeln!(tabla, "{d:010} 00000 n ");
    }
    let _ = write!(
        tabla,
        "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objetos.len() + 1
    );
    pdf.extend_from_slice(tabla.as_bytes());
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preflight;
    use crate::template::Plantilla;

    #[test]
    fn codifica_acentos_en_winansi() {
        assert_eq!(
            winansi("Ñandú €"),
            vec![0xD1, b'a', b'n', b'd', 0xFA, b' ', 0x80]
        );
        assert_eq!(cadena_pdf("a(b)ñ"), "(a\\(b\\)\\361)");
    }

    #[test]
    fn parte_lineas_largas() {
        let l = partir(
            "uno dos tres cuatro cinco seis siete",
            Fuente::Normal,
            10.0,
            60.0,
        );
        assert!(l.len() > 1);
        assert!(l
            .iter()
            .all(|x| ancho_texto(x, Fuente::Normal, 10.0) <= 60.0));
    }

    #[test]
    fn genera_pdf_valido() {
        let plantilla = Plantilla::ejemplo()
            .con_logo(include_bytes!("../../tests/fixtures/logo.jpg"))
            .unwrap();
        let trabajo = Trabajo {
            orden_trabajo: "OT-1".into(),
            etiqueta_activo: Some("A-9".into()),
            serial_esperado: "ABC123".into(),
            serial_manual: false,
            destino: Some("Devolución".into()),
            observaciones: Some("Pantalla con rayón".into()),
        };
        let inv = preflight::Inventario {
            serial: "ABC123".into(),
            fabricante: "LENOVO".into(),
            modelo: "T14".into(),
            discos: (0..40)
                .map(|n| preflight::Disco {
                    numero: n,
                    modelo: "Disco de prueba con un nombre bastante largo".into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let diag = preflight::evaluar(&inv, Some("ABC123"));
        let pdf = generar(&DatosInforme {
            plantilla: &plantilla,
            trabajo: &trabajo,
            inventario: &inv,
            diagnostico: &diag,
            version_shredos: Some("0.43.1"),
            fecha: "2026-12-14 10:50".into(),
        });
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let texto = String::from_utf8_lossy(&pdf);
        assert!(texto.contains("/DCTDecode"));
        assert!(!texto.contains("/Count 1 "));
        if let Some(dir) = std::env::var_os("CDWIPE_GUARDAR_PDF") {
            std::fs::write(std::path::Path::new(&dir).join("prueba.pdf"), &pdf).unwrap();
        }
        assert_eq!(nombre_archivo("OT 5/1"), "informe_previo_OT_5_1.pdf");
    }
}
