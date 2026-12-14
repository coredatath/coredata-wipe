// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Idioma de los textos para el usuario: español (el del código) o inglés.
//!
//! Los textos se escriben en español con [`tr!`]; en inglés se buscan en
//! la tabla de `i18n_en.rs`. Los argumentos van en orden, marcados con `{}`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static INGLES: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Espanol,
    Ingles,
}

impl Idioma {
    pub fn codigo(self) -> &'static str {
        match self {
            Idioma::Espanol => "es",
            Idioma::Ingles => "en",
        }
    }

    pub fn desde_codigo(c: &str) -> Option<Idioma> {
        let c = c.trim().to_ascii_lowercase();
        if c.starts_with("es") {
            Some(Idioma::Espanol)
        } else if c.starts_with("en") {
            Some(Idioma::Ingles)
        } else {
            None
        }
    }
}

pub fn establecer(i: Idioma) {
    INGLES.store(i == Idioma::Ingles, Ordering::Relaxed);
}

pub fn actual() -> Idioma {
    if INGLES.load(Ordering::Relaxed) {
        Idioma::Ingles
    } else {
        Idioma::Espanol
    }
}

/// Elige el idioma: variable `CDWIPE_IDIOMA`, luego la preferencia guardada
/// (`preferencia`), luego el idioma de Windows. Español si el sistema está en
/// español; inglés en cualquier otro caso.
pub fn detectar(preferencia: Option<&str>) -> Idioma {
    if let Some(i) = std::env::var("CDWIPE_IDIOMA")
        .ok()
        .and_then(|v| Idioma::desde_codigo(&v))
    {
        return i;
    }
    if let Some(i) = preferencia.and_then(Idioma::desde_codigo) {
        return i;
    }
    match sys_locale::get_locale() {
        Some(l) if l.to_ascii_lowercase().starts_with("es") => Idioma::Espanol,
        _ => Idioma::Ingles,
    }
}

fn tabla() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| crate::i18n_en::EN.iter().copied().collect())
}

/// Texto en el idioma actual (si falta la traducción, queda en español).
pub fn t(es: &'static str) -> &'static str {
    if INGLES.load(Ordering::Relaxed) {
        tabla().get(es).copied().unwrap_or(es)
    } else {
        es
    }
}

/// Reemplaza cada `{}` por el argumento que le corresponde.
pub fn formatear(plantilla: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut salida = String::with_capacity(plantilla.len() + 16);
    let mut resto = plantilla;
    let mut i = 0;
    while let Some(pos) = resto.find("{}") {
        salida.push_str(&resto[..pos]);
        match args.get(i) {
            Some(a) => salida.push_str(&a.to_string()),
            None => salida.push_str("{}"),
        }
        i += 1;
        resto = &resto[pos + 2..];
    }
    salida.push_str(resto);
    salida
}

/// `tr!("texto")` devuelve `&'static str`; `tr!("texto {} y {}", a, b)` devuelve `String`.
#[macro_export]
macro_rules! tr {
    ($es:literal) => {
        $crate::i18n::t($es)
    };
    ($es:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::formatear($crate::i18n::t($es), &[$(&$arg as &dyn ::std::fmt::Display),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatea_en_orden() {
        assert_eq!(formatear("a {} b {}", &[&1, &"x"]), "a 1 b x");
        assert_eq!(formatear("sin args", &[]), "sin args");
    }

    /// Cada `tr!("…")` del núcleo y de la interfaz debe tener su traducción al inglés.
    #[test]
    fn ningun_texto_sin_traducir() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut faltan = Vec::new();
        let mut pendientes = vec![
            raiz.join("core/src"),
            raiz.join("gui/src"),
            raiz.join("cli/src"),
        ];
        while let Some(dir) = pendientes.pop() {
            for entrada in std::fs::read_dir(&dir).unwrap().flatten() {
                let ruta = entrada.path();
                if ruta.is_dir() {
                    pendientes.push(ruta);
                    continue;
                }
                if ruta.extension().and_then(|e| e.to_str()) != Some("rs")
                    || ruta.ends_with("i18n.rs")
                {
                    continue;
                }
                let texto = std::fs::read_to_string(&ruta).unwrap();
                let mut resto = texto.as_str();
                while let Some(pos) = resto.find("tr!(") {
                    let anterior = resto[..pos].chars().last();
                    resto = &resto[pos + 4..];
                    if anterior.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue; // include_str!(…) y similares
                    }
                    let sin_espacios = resto.trim_start();
                    let Some(cuerpo) = sin_espacios.strip_prefix('"') else {
                        continue;
                    };
                    let mut literal = String::new();
                    let mut chars = cuerpo.chars();
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => match chars.next() {
                                Some('n') => literal.push('\n'),
                                Some(o) => literal.push(o),
                                None => break,
                            },
                            o => literal.push(o),
                        }
                    }
                    if !crate::i18n_en::EN.iter().any(|(es, _)| *es == literal) {
                        faltan.push(format!("{}: {literal}", ruta.display()));
                    }
                }
            }
        }
        assert!(
            faltan.is_empty(),
            "textos sin traducir:\n{}",
            faltan.join("\n")
        );
    }

    #[test]
    fn todas_las_traducciones_tienen_los_mismos_marcadores() {
        for (es, en) in crate::i18n_en::EN {
            assert_eq!(
                es.matches("{}").count(),
                en.matches("{}").count(),
                "marcadores distintos en: {es}"
            );
        }
    }
}
