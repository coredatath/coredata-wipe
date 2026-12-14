// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Identidad del equipo que ShredOS verifica antes de borrar.
//!
//! Se usa el primer identificador útil que reportan Windows y `dmidecode`:
//! serial del sistema, UUID del sistema o serial de la placa base. Si ninguno
//! sirve, el técnico puede omitir la verificación de forma explícita.

use serde::{Deserialize, Serialize};

use crate::job::{normalizar_serial, serial_es_generico};
use crate::preflight::Inventario;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TipoIdentidad {
    #[default]
    Serial,
    Uuid,
    PlacaBase,
    Ninguna,
}

impl TipoIdentidad {
    /// Clave de la línea del kernel que entiende `S39coredata`.
    pub fn clave(self) -> &'static str {
        match self {
            TipoIdentidad::Serial => "serial",
            TipoIdentidad::Uuid => "uuid",
            TipoIdentidad::PlacaBase => "placa",
            TipoIdentidad::Ninguna => "ninguna",
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            TipoIdentidad::Serial => crate::tr!("serial del equipo"),
            TipoIdentidad::Uuid => crate::tr!("UUID del equipo"),
            TipoIdentidad::PlacaBase => crate::tr!("serial de la placa base"),
            TipoIdentidad::Ninguna => crate::tr!("sin verificación de identidad"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identidad {
    pub tipo: TipoIdentidad,
    /// Valor que se compara en el arranque (vacío si `Ninguna`).
    pub valor: String,
}

/// Caracteres que sobreviven sin problema en la línea del kernel.
fn valor_seguro(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
}

/// UUID vacío, todo ceros o unos, o el de relleno que usan algunas placas.
pub fn uuid_es_generico(u: &str) -> bool {
    let hex: String = u
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase();
    hex.len() != 32
        || hex.chars().all(|c| c == '0')
        || hex.chars().all(|c| c == 'F')
        || hex == "03000200040005000006000700080009"
}

impl Identidad {
    pub fn de_inventario(inv: &Inventario) -> Identidad {
        let serial = normalizar_serial(&inv.serial);
        if !serial_es_generico(&serial) && valor_seguro(&serial) {
            return Identidad {
                tipo: TipoIdentidad::Serial,
                valor: serial,
            };
        }
        let uuid = normalizar_serial(&inv.uuid).to_ascii_uppercase();
        if !uuid_es_generico(&uuid) && valor_seguro(&uuid) {
            return Identidad {
                tipo: TipoIdentidad::Uuid,
                valor: uuid,
            };
        }
        let placa = normalizar_serial(&inv.placa_serial);
        if !serial_es_generico(&placa) && valor_seguro(&placa) {
            return Identidad {
                tipo: TipoIdentidad::PlacaBase,
                valor: placa,
            };
        }
        Identidad {
            tipo: TipoIdentidad::Ninguna,
            valor: String::new(),
        }
    }

    /// Qué escribe el técnico para confirmar el borrado: el serial si el equipo
    /// se identifica por él; si no, el nombre del equipo en Windows (un UUID es
    /// impráctico de teclear).
    pub fn confirmacion(&self, inv: &Inventario) -> (&'static str, String) {
        match self.tipo {
            TipoIdentidad::Serial => (crate::tr!("serial del equipo"), self.valor.clone()),
            _ => (
                crate::tr!("nombre del equipo"),
                inv.nombre_equipo.trim().to_string(),
            ),
        }
    }

    /// Valor del parámetro `coredata_id=` del kernel.
    pub fn parametro_kernel(&self) -> String {
        match self.tipo {
            TipoIdentidad::Ninguna => "ninguna".into(),
            t => format!("{}:{}", t.clave(), self.valor),
        }
    }

    pub fn descripcion(&self) -> String {
        match self.tipo {
            TipoIdentidad::Ninguna => self.tipo.nombre().into(),
            t => format!("{} {}", t.nombre(), self.valor),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(serial: &str, uuid: &str, placa: &str) -> Inventario {
        Inventario {
            serial: serial.into(),
            uuid: uuid.into(),
            placa_serial: placa.into(),
            ..Default::default()
        }
    }

    #[test]
    fn elige_el_primer_identificador_util() {
        let i = Identidad::de_inventario(&inv("PF 1234", "", ""));
        assert_eq!(
            (i.tipo, i.valor.as_str()),
            (TipoIdentidad::Serial, "PF1234")
        );

        let i = Identidad::de_inventario(&inv("", "8c1f3a2b-0d4e-4f5a-9b6c-7d8e9f0a1b2c", ""));
        assert_eq!(i.tipo, TipoIdentidad::Uuid);
        assert_eq!(
            i.parametro_kernel(),
            "uuid:8C1F3A2B-0D4E-4F5A-9B6C-7D8E9F0A1B2C"
        );

        let i = Identidad::de_inventario(&inv(
            "To be filled by O.E.M.",
            "03000200-0400-0500-0006-000700080009",
            "BSN12345",
        ));
        assert_eq!(i.tipo, TipoIdentidad::PlacaBase);

        let i = Identidad::de_inventario(&inv("", "00000000-0000-0000-0000-000000000000", ""));
        assert_eq!(i.tipo, TipoIdentidad::Ninguna);
        assert_eq!(i.parametro_kernel(), "ninguna");
    }

    #[test]
    fn descarta_valores_inseguros() {
        let i = Identidad::de_inventario(&inv("AB\"C;D", "", "X 1"));
        assert_eq!(i.tipo, TipoIdentidad::PlacaBase);
        assert_eq!(i.valor, "X1");
    }
}
