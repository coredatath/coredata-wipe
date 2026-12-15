// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Datos propios de cada equipo y el manifiesto que acompaña al trabajo.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Trabajo {
    /// Número de orden de trabajo; enlaza el informe previo con el certificado final.
    pub orden_trabajo: String,
    /// Etiqueta de activo del cliente (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etiqueta_activo: Option<String>,
    /// Serial que escribe el técnico. Si el equipo se identifica por su serial,
    /// debe coincidir con el del firmware. Si el firmware no lo reporta, puede ir
    /// vacío o escribirse desde la etiqueta del equipo (ver `serial_manual`).
    pub serial_esperado: String,
    /// El serial lo escribió el técnico porque el firmware no lo reporta; se
    /// agrega a la etiqueta del certificado.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub serial_manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destino: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observaciones: Option<String>,
}

/// Quita espacios y caracteres que no sobreviven en la línea del kernel.
/// El script `S39coredata` compara contra `dmidecode` sin espacios.
pub fn normalizar_serial(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Seriales genéricos que algunos fabricantes dejan sin configurar.
pub fn serial_es_generico(s: &str) -> bool {
    let s = normalizar_serial(s).to_ascii_lowercase();
    s.is_empty()
        || s.chars().all(|c| c == '0')
        || [
            "tobefilledbyo.e.m.",
            "defaultstring",
            "systemserialnumber",
            "none",
            "n/a",
            "notapplicable",
            "notspecified",
            "123456789",
        ]
        .contains(&s.as_str())
}

impl Trabajo {
    pub fn validar(&self) -> Result<()> {
        let ot = self.orden_trabajo.trim();
        if ot.is_empty() || ot.len() > 64 {
            return Err(Error::Trabajo(
                crate::tr!("la orden de trabajo debe tener entre 1 y 64 caracteres").into(),
            ));
        }
        let permitido = |c: char| c.is_ascii_alphanumeric() || "-_./ #".contains(c);
        if !ot.chars().all(permitido) {
            return Err(Error::Trabajo(
                crate::tr!("la orden de trabajo solo admite letras, números y - _ . / # espacio")
                    .into(),
            ));
        }
        if let Some(a) = &self.etiqueta_activo {
            if a.len() > 64 || !a.trim().chars().all(permitido) {
                return Err(Error::Trabajo(
                    crate::tr!("la etiqueta de activo solo admite letras, números y - _ . / # espacio (máx. 64)").into(),
                ));
            }
        }
        let serial = normalizar_serial(&self.serial_esperado);
        if !serial.is_empty() && serial_es_generico(&serial) {
            return Err(Error::Trabajo(crate::tr!(
                "el serial \"{}\" es genérico; no sirve para identificar el equipo",
                self.serial_esperado
            )));
        }
        if !serial
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
        {
            return Err(Error::Trabajo(crate::tr!(
                "el serial \"{}\" contiene caracteres no admitidos",
                self.serial_esperado
            )));
        }
        Ok(())
    }

    /// Texto de la línea "Tag:" del certificado de nwipe.
    pub fn etiqueta_certificado(&self) -> String {
        let mut e = self.orden_trabajo.trim().to_string();
        if let Some(a) = self
            .etiqueta_activo
            .as_deref()
            .filter(|a| !a.trim().is_empty())
        {
            e.push_str(&crate::tr!(" / ACTIVO {}", a.trim()));
        }
        let serial = normalizar_serial(&self.serial_esperado);
        if self.serial_manual && !serial.is_empty() {
            e.push_str(&format!(" / S/N {serial}"));
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(serial: &str) -> Trabajo {
        Trabajo {
            orden_trabajo: "OT-2026-0457".into(),
            etiqueta_activo: Some("RENT-0815".into()),
            serial_esperado: serial.into(),
            serial_manual: false,
            destino: None,
            observaciones: None,
        }
    }

    #[test]
    fn valida_y_arma_etiqueta() {
        let j = t("PF-RENT0815");
        j.validar().unwrap();
        assert_eq!(j.etiqueta_certificado(), "OT-2026-0457 / ACTIVO RENT-0815");
    }

    #[test]
    fn rechaza_seriales_genericos() {
        assert!(t("To be filled by O.E.M.").validar().is_err());
        assert!(t("0000000").validar().is_err());
        assert!(t("").validar().is_ok());
        let mut m = t("SN 77");
        m.serial_manual = true;
        assert_eq!(
            m.etiqueta_certificado(),
            "OT-2026-0457 / ACTIVO RENT-0815 / S/N SN77"
        );
        assert!(t("Default string").validar().is_err());
    }

    #[test]
    fn normaliza_espacios() {
        assert_eq!(normalizar_serial(" PF 1234 "), "PF1234");
    }
}
