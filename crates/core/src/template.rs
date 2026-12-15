// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Plantillas `.cdwipe`: la configuración reutilizable de un cliente
//! (organización, cliente, técnico, logo, perfil de borrado y opciones del
//! certificado). Lo que es propio de cada equipo (orden de trabajo, serial)
//! va en [`crate::job::Trabajo`].

use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::{Error, Result};

pub const VERSION_PLANTILLA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Plantilla {
    pub version: u32,
    /// Nombre interno de la plantilla (por ejemplo "Alquileres Ejemplo - estándar").
    pub nombre: String,
    pub organizacion: Contacto,
    pub cliente: Contacto,
    /// Técnico u operador que aparece en el certificado.
    pub tecnico: String,
    pub borrado: PerfilBorrado,
    #[serde(default)]
    pub certificado: OpcionesCertificado,
    /// Logo JPEG cuadrado codificado en base64 (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_jpg_base64: Option<String>,
    /// Firma HMAC-SHA256 en hexadecimal (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firma: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Contacto {
    pub nombre: String,
    pub direccion: String,
    pub contacto: String,
    pub telefono: String,
}

impl Contacto {
    /// Prestador ficticio de la configuración predeterminada y de las plantillas
    /// nuevas. Usa el dominio reservado example.com (RFC 2606) y un número 555-01xx.
    pub fn prestador_ejemplo() -> Self {
        Contacto {
            nombre: crate::tr!("Servicios TI Ejemplo S.A.S.").into(),
            direccion: "www.example.com".into(),
            contacto: crate::tr!("Mesa de servicio").into(),
            telefono: crate::tr!("soporte@example.com · +1 555 0100").into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Metodo {
    /// Una pasada de ceros.
    Zero,
    /// Una pasada de unos (0xFF).
    One,
    /// Datos aleatorios del generador (PRNG).
    Random,
    /// DoD 5220.22-M de 3 pasadas.
    DodShort,
    /// DoD 5220.22-M de 7 pasadas.
    Dod,
    /// Gutmann, 35 pasadas.
    Gutmann,
    /// RCMP TSSIT OPS-II.
    Ops2,
    /// HMG IS5 mejorado.
    Is5Enh,
    /// Bruce Schneier, 7 pasadas.
    Bruce7,
    /// BMB21-2019.
    Bmb,
}

impl Metodo {
    /// Todos los métodos, en el orden en que se ofrecen al técnico.
    pub const TODOS: [Metodo; 10] = [
        Metodo::Zero,
        Metodo::One,
        Metodo::Random,
        Metodo::DodShort,
        Metodo::Dod,
        Metodo::Gutmann,
        Metodo::Ops2,
        Metodo::Is5Enh,
        Metodo::Bruce7,
        Metodo::Bmb,
    ];

    /// Nombre que acepta `nwipe --method=`.
    pub fn nwipe(self) -> &'static str {
        match self {
            Metodo::Zero => "zero",
            Metodo::One => "one",
            Metodo::Random => "random",
            Metodo::DodShort => "dodshort",
            Metodo::Dod => "dod522022m",
            Metodo::Gutmann => "gutmann",
            Metodo::Ops2 => "ops2",
            Metodo::Is5Enh => "is5enh",
            Metodo::Bruce7 => "bruce7",
            Metodo::Bmb => "bmb",
        }
    }

    pub fn descripcion(self) -> &'static str {
        match self {
            Metodo::Zero => crate::tr!("Una pasada de ceros"),
            Metodo::One => crate::tr!("Una pasada de unos"),
            Metodo::Random => crate::tr!("Datos aleatorios (PRNG)"),
            Metodo::DodShort => crate::tr!("DoD 5220.22-M, 3 pasadas"),
            Metodo::Dod => crate::tr!("DoD 5220.22-M, 7 pasadas"),
            Metodo::Gutmann => crate::tr!("Gutmann, 35 pasadas"),
            Metodo::Ops2 => "RCMP TSSIT OPS-II",
            Metodo::Is5Enh => crate::tr!("HMG IS5 mejorado"),
            Metodo::Bruce7 => crate::tr!("Schneier, 7 pasadas"),
            Metodo::Bmb => "BMB21-2019",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Verificacion {
    /// Sin verificación.
    Off,
    /// Verifica la última pasada.
    Last,
    /// Verifica todas las pasadas.
    All,
}

impl Verificacion {
    pub const TODAS: [Verificacion; 3] = [Verificacion::Off, Verificacion::Last, Verificacion::All];

    pub fn descripcion(self) -> &'static str {
        match self {
            Verificacion::Off => crate::tr!("Sin verificación"),
            Verificacion::Last => crate::tr!("Verificar la última pasada"),
            Verificacion::All => crate::tr!("Verificar todas las pasadas"),
        }
    }

    pub fn nwipe(self) -> &'static str {
        match self {
            Verificacion::Off => "off",
            Verificacion::Last => "last",
            Verificacion::All => "all",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PerfilBorrado {
    pub metodo: Metodo,
    #[serde(default = "uno")]
    pub rondas: u32,
    #[serde(default = "verificacion_por_defecto")]
    pub verificacion: Verificacion,
    /// Pasada final de ceros (blanqueo). nwipe la hace por defecto.
    #[serde(default = "verdadero")]
    pub blanqueo_final: bool,
}

fn uno() -> u32 {
    1
}
fn verdadero() -> bool {
    true
}
fn verificacion_por_defecto() -> Verificacion {
    Verificacion::Last
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OpcionesCertificado {
    /// Imprime serial y UUID del equipo en cada certificado (`PDF_Host_Visibility`).
    #[serde(default = "verdadero")]
    pub mostrar_serial_equipo: bool,
}

impl Default for OpcionesCertificado {
    fn default() -> Self {
        Self {
            mostrar_serial_equipo: true,
        }
    }
}

type HmacSha256 = Hmac<Sha256>;

impl Plantilla {
    /// Lee y valida una plantilla. Si se da `clave`, la firma debe existir y ser válida.
    pub fn desde_json(texto: &str, clave: Option<&[u8]>) -> Result<Self> {
        let p: Plantilla =
            serde_json::from_str(texto).map_err(|e| Error::Plantilla(e.to_string()))?;
        p.validar()?;
        if let Some(clave) = clave {
            p.verificar_firma(clave)?;
        }
        Ok(p)
    }

    pub fn a_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn validar(&self) -> Result<()> {
        if self.version != VERSION_PLANTILLA {
            return Err(Error::Plantilla(format!(
                "versión {} no soportada (se esperaba {VERSION_PLANTILLA})",
                self.version
            )));
        }
        let obligatorios = [
            ("nombre", &self.nombre),
            ("organizacion.nombre", &self.organizacion.nombre),
            ("cliente.nombre", &self.cliente.nombre),
            ("tecnico", &self.tecnico),
        ];
        for (campo, valor) in obligatorios {
            if valor.trim().is_empty() {
                return Err(Error::Plantilla(crate::tr!(
                    "el campo {} está vacío",
                    campo
                )));
            }
        }
        for (campo, valor) in self.campos_texto() {
            if valor.chars().count() > 200 {
                return Err(Error::Plantilla(format!(
                    "el campo {campo} supera 200 caracteres"
                )));
            }
        }
        if !(1..=35).contains(&self.borrado.rondas) {
            return Err(Error::Plantilla(
                "borrado.rondas debe estar entre 1 y 35".into(),
            ));
        }
        if let Some(logo) = self.logo()? {
            crate::jpeg::validar_logo(&logo)?;
        }
        Ok(())
    }

    fn campos_texto(&self) -> Vec<(&'static str, &str)> {
        vec![
            ("nombre", &self.nombre),
            ("organizacion.nombre", &self.organizacion.nombre),
            ("organizacion.direccion", &self.organizacion.direccion),
            ("organizacion.contacto", &self.organizacion.contacto),
            ("organizacion.telefono", &self.organizacion.telefono),
            ("cliente.nombre", &self.cliente.nombre),
            ("cliente.direccion", &self.cliente.direccion),
            ("cliente.contacto", &self.cliente.contacto),
            ("cliente.telefono", &self.cliente.telefono),
            ("tecnico", &self.tecnico),
        ]
    }

    /// Bytes del logo, si la plantilla trae uno.
    pub fn logo(&self) -> Result<Option<Vec<u8>>> {
        match &self.logo_jpg_base64 {
            None => Ok(None),
            Some(b64) => base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map(Some)
                .map_err(|e| Error::Logo(format!("base64 inválido: {e}"))),
        }
    }

    pub fn con_logo(mut self, jpg: &[u8]) -> Result<Self> {
        crate::jpeg::validar_logo(jpg)?;
        self.logo_jpg_base64 = Some(base64::engine::general_purpose::STANDARD.encode(jpg));
        Ok(self)
    }

    fn bytes_para_firma(&self) -> Result<Vec<u8>> {
        let mut sin_firma = self.clone();
        sin_firma.firma = None;
        Ok(serde_json::to_vec(&sin_firma)?)
    }

    /// Firma la plantilla con HMAC-SHA256 para detectar ediciones manuales.
    pub fn firmar(mut self, clave: &[u8]) -> Result<Self> {
        let mut mac = HmacSha256::new_from_slice(clave)
            .map_err(|e| Error::Plantilla(format!("clave HMAC inválida: {e}")))?;
        mac.update(&self.bytes_para_firma()?);
        self.firma = Some(hex::encode(mac.finalize().into_bytes()));
        Ok(self)
    }

    pub fn verificar_firma(&self, clave: &[u8]) -> Result<()> {
        let firma = self.firma.as_deref().ok_or(Error::FirmaPlantilla)?;
        let firma = hex::decode(firma).map_err(|_| Error::FirmaPlantilla)?;
        let mut mac = HmacSha256::new_from_slice(clave)
            .map_err(|e| Error::Plantilla(format!("clave HMAC inválida: {e}")))?;
        mac.update(&self.bytes_para_firma()?);
        mac.verify_slice(&firma).map_err(|_| Error::FirmaPlantilla)
    }

    /// Configuración con la que se puede borrar sin crear una plantilla: un
    /// prestador ficticio (para cambiarlo, cree una plantilla), cliente sin especificar y el borrado más rápido que
    /// cumple NIST SP 800-88 «Clear»: una pasada de ceros y una lectura de verificación.
    pub fn predeterminada() -> Self {
        Plantilla {
            nombre: crate::tr!("Configuración predeterminada").into(),
            borrado: PerfilBorrado {
                metodo: Metodo::Zero,
                rondas: 1,
                verificacion: Verificacion::Last,
                blanqueo_final: false,
            },
            cliente: Contacto {
                nombre: crate::tr!("Sin especificar").into(),
                direccion: String::new(),
                contacto: String::new(),
                telefono: String::new(),
            },
            tecnico: crate::tr!("Técnico remoto").into(),
            ..Plantilla::ejemplo()
        }
    }

    pub fn ejemplo() -> Self {
        Plantilla {
            version: VERSION_PLANTILLA,
            nombre: "Ejemplo - borrado estándar".into(),
            organizacion: Contacto::prestador_ejemplo(),
            cliente: Contacto {
                nombre: "Cliente de ejemplo SAS".into(),
                direccion: "Calle 100 # 15-20, Bogotá".into(),
                contacto: "Nombre del contacto".into(),
                telefono: "+57 601 000 0000".into(),
            },
            tecnico: "Técnico remoto".into(),
            borrado: PerfilBorrado {
                metodo: Metodo::Random,
                rondas: 1,
                verificacion: Verificacion::Last,
                blanqueo_final: true,
            },
            certificado: OpcionesCertificado::default(),
            logo_jpg_base64: None,
            firma: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predeterminada_es_valida() {
        Plantilla::predeterminada().validar().unwrap();
    }

    #[test]
    fn ejemplo_ida_y_vuelta() {
        let p = Plantilla::ejemplo();
        let json = p.a_json().unwrap();
        let q = Plantilla::desde_json(&json, None).unwrap();
        assert_eq!(p, q);
    }

    #[test]
    fn firma_detecta_cambios() {
        let clave = b"clave-secreta-de-coredata";
        let p = Plantilla::ejemplo().firmar(clave).unwrap();
        let json = p.a_json().unwrap();
        assert!(Plantilla::desde_json(&json, Some(clave)).is_ok());
        let alterado = json.replace("Cliente de ejemplo SAS", "Otro cliente");
        assert!(matches!(
            Plantilla::desde_json(&alterado, Some(clave)),
            Err(Error::FirmaPlantilla)
        ));
        assert!(matches!(
            Plantilla::desde_json(&json, Some(b"otra-clave")),
            Err(Error::FirmaPlantilla)
        ));
    }

    #[test]
    fn rechaza_campos_desconocidos_y_vacios() {
        let mut v: serde_json::Value =
            serde_json::from_str(&Plantilla::ejemplo().a_json().unwrap()).unwrap();
        v["campo_raro"] = serde_json::json!(1);
        assert!(Plantilla::desde_json(&v.to_string(), None).is_err());

        let mut p = Plantilla::ejemplo();
        p.tecnico = "  ".into();
        assert!(p.validar().is_err());
    }

    #[test]
    fn rondas_fuera_de_rango() {
        let mut p = Plantilla::ejemplo();
        p.borrado.rondas = 0;
        assert!(p.validar().is_err());
    }
}
