// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Analiza la base de certificados de Secure Boot (`db`) para saber, antes de
//! reiniciar, si el firmware aceptará el shim de Debian.
//!
//! El shim que usa CoreData Wipe tiene doble firma: Microsoft Corporation UEFI
//! CA 2011 y Microsoft UEFI CA 2023. Basta con que `db` tenga uno de los dos.
//! Los PC Secured-core suelen traer solo los certificados de Windows y lo rechazan.
//!
//! En Windows, los bytes de `db` se obtienen con `(Get-SecureBootUEFI db).Bytes`.

use serde::{Deserialize, Serialize};

/// GUID EFI_CERT_X509_GUID en orden de bytes de UEFI.
const CERT_X509: [u8; 16] = [
    0xa1, 0x59, 0xc0, 0xa5, 0xe4, 0x94, 0xa7, 0x4a, 0x87, 0xb5, 0xab, 0x15, 0x5c, 0x2b, 0xf0, 0x72,
];
/// GUID EFI_CERT_SHA256_GUID en orden de bytes de UEFI.
const CERT_SHA256: [u8; 16] = [
    0x26, 0x16, 0xc4, 0xc1, 0x4c, 0x50, 0x92, 0x40, 0xac, 0xa9, 0x41, 0xf9, 0x36, 0x93, 0x43, 0x28,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CertificadoMicrosoft {
    /// Firma cargadores de terceros (shim) hasta 2026.
    UefiCa2011,
    /// Reemplazo de la CA de terceros; firma shims nuevos.
    UefiCa2023,
    /// Firma el cargador de Windows (bootmgr) antiguo.
    WindowsPca2011,
    /// Firma el cargador de Windows nuevo.
    WindowsUefiCa2023,
}

impl CertificadoMicrosoft {
    const TODOS: [CertificadoMicrosoft; 4] = [
        CertificadoMicrosoft::UefiCa2011,
        CertificadoMicrosoft::UefiCa2023,
        CertificadoMicrosoft::WindowsPca2011,
        CertificadoMicrosoft::WindowsUefiCa2023,
    ];

    /// Nombre común (CN) en el sujeto del certificado.
    pub fn nombre_comun(self) -> &'static str {
        match self {
            CertificadoMicrosoft::UefiCa2011 => "Microsoft Corporation UEFI CA 2011",
            CertificadoMicrosoft::UefiCa2023 => "Microsoft UEFI CA 2023",
            CertificadoMicrosoft::WindowsPca2011 => "Microsoft Windows Production PCA 2011",
            CertificadoMicrosoft::WindowsUefiCa2023 => "Windows UEFI CA 2023",
        }
    }

    /// ¿Este certificado permite arrancar el shim de terceros?
    pub fn admite_shim(self) -> bool {
        matches!(
            self,
            CertificadoMicrosoft::UefiCa2011 | CertificadoMicrosoft::UefiCa2023
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ContenidoDb {
    /// Certificados de Microsoft reconocidos.
    pub microsoft: Vec<CertificadoMicrosoft>,
    /// Total de certificados X.509 en `db`.
    pub certificados_x509: usize,
    /// Total de hashes SHA-256 en `db`.
    pub hashes_sha256: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum Compatibilidad {
    /// Secure Boot apagado: arranca sin restricciones de firma.
    SinSecureBoot,
    /// El firmware confía en la CA de terceros: el shim de Debian arrancará.
    Compatible { via: Vec<CertificadoMicrosoft> },
    /// Secure Boot activo sin CA de terceros (típico de Secured-core): no arrancará.
    RequiereCaTerceros,
    /// No se pudo determinar (equipo sin UEFI, `db` ilegible, etc.).
    Indeterminado { motivo: String },
}

impl Compatibilidad {
    /// Texto para el técnico y el informe.
    pub fn descripcion(&self) -> String {
        match self {
            Compatibilidad::SinSecureBoot => {
                crate::tr!("Secure Boot apagado: el equipo arrancará el sistema de borrado").into()
            }
            Compatibilidad::Compatible { via } => crate::tr!(
                "Secure Boot activo y compatible (confía en {})",
                via.iter()
                    .map(|c| c.nombre_comun())
                    .collect::<Vec<_>>()
                    .join(crate::tr!(" y "))
            ),
            Compatibilidad::RequiereCaTerceros => {
                crate::tr!("Secure Boot activo sin la CA de terceros de Microsoft (típico de equipos Secured-core): el sistema de borrado no arrancará").into()
            }
            Compatibilidad::Indeterminado { motivo } => {
                crate::tr!("No se pudo determinar si arrancará: {}", motivo)
            }
        }
    }

    pub fn arrancara(&self) -> bool {
        matches!(
            self,
            Compatibilidad::SinSecureBoot | Compatibilidad::Compatible { .. }
        )
    }
}

/// Lee una lista de firmas EFI (`EFI_SIGNATURE_LIST` concatenadas).
pub fn analizar_db(bytes: &[u8]) -> Result<ContenidoDb, String> {
    let mut contenido = ContenidoDb::default();
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 28 > bytes.len() {
            return Err(format!("lista de firmas truncada en el byte {i}"));
        }
        let tipo: [u8; 16] = bytes[i..i + 16].try_into().unwrap();
        let tam_lista = u32::from_le_bytes(bytes[i + 16..i + 20].try_into().unwrap()) as usize;
        let tam_cabecera = u32::from_le_bytes(bytes[i + 20..i + 24].try_into().unwrap()) as usize;
        let tam_firma = u32::from_le_bytes(bytes[i + 24..i + 28].try_into().unwrap()) as usize;
        if tam_lista < 28 + tam_cabecera || i + tam_lista > bytes.len() || tam_firma < 16 {
            return Err(format!("tamaños inválidos en la lista que empieza en {i}"));
        }
        let mut j = i + 28 + tam_cabecera;
        let fin = i + tam_lista;
        while j + tam_firma <= fin {
            let datos = &bytes[j + 16..j + tam_firma]; // salta el GUID del propietario
            if tipo == CERT_X509 {
                contenido.certificados_x509 += 1;
                if let Some(sujeto) = sujeto_x509(datos) {
                    for c in CertificadoMicrosoft::TODOS {
                        if contiene(sujeto, c.nombre_comun().as_bytes())
                            && !contenido.microsoft.contains(&c)
                        {
                            contenido.microsoft.push(c);
                        }
                    }
                }
            } else if tipo == CERT_SHA256 {
                contenido.hashes_sha256 += 1;
            }
            j += tam_firma;
        }
        i = fin;
    }
    Ok(contenido)
}

/// Decide si el shim de doble firma arrancará en este equipo.
pub fn evaluar(es_uefi: bool, secure_boot: Option<bool>, db: Option<&[u8]>) -> Compatibilidad {
    if !es_uefi {
        return Compatibilidad::Indeterminado {
            motivo: crate::tr!("el equipo arranca en modo BIOS heredado (sin UEFI)").into(),
        };
    }
    match secure_boot {
        None => Compatibilidad::Indeterminado {
            motivo: crate::tr!("no se pudo leer el estado de Secure Boot").into(),
        },
        Some(false) => Compatibilidad::SinSecureBoot,
        Some(true) => match db {
            None => Compatibilidad::Indeterminado {
                motivo: crate::tr!("no se pudo leer la base de certificados db").into(),
            },
            Some(bytes) => match analizar_db(bytes) {
                Err(e) => Compatibilidad::Indeterminado { motivo: e },
                Ok(c) => {
                    let via: Vec<_> = c
                        .microsoft
                        .into_iter()
                        .filter(|c| c.admite_shim())
                        .collect();
                    if via.is_empty() {
                        Compatibilidad::RequiereCaTerceros
                    } else {
                        Compatibilidad::Compatible { via }
                    }
                }
            },
        },
    }
}

fn contiene(pajar: &[u8], aguja: &[u8]) -> bool {
    pajar.windows(aguja.len()).any(|w| w == aguja)
}

/// Lee un TLV DER y devuelve (etiqueta, contenido, resto).
fn der_tlv(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let etiqueta = *b.first()?;
    let primer = *b.get(1)? as usize;
    let (largo, inicio) = if primer < 0x80 {
        (primer, 2)
    } else {
        let n = primer & 0x7f;
        if n == 0 || n > 4 || b.len() < 2 + n {
            return None;
        }
        let mut l = 0usize;
        for k in 0..n {
            l = (l << 8) | b[2 + k] as usize;
        }
        (l, 2 + n)
    };
    let fin = inicio.checked_add(largo)?;
    if fin > b.len() {
        return None;
    }
    Some((etiqueta, &b[inicio..fin], &b[fin..]))
}

/// Devuelve los bytes del campo `subject` de un certificado X.509 en DER.
fn sujeto_x509(der: &[u8]) -> Option<&[u8]> {
    let (_, cert, _) = der_tlv(der)?; // Certificate SEQUENCE
    let (_, tbs, _) = der_tlv(cert)?; // tbsCertificate SEQUENCE
    let mut resto = tbs;
    let (etiqueta, _, r) = der_tlv(resto)?;
    if etiqueta == 0xa0 {
        resto = r; // [0] versión explícita
    }
    let (_, _, r) = der_tlv(resto)?; // número de serie
    let (_, _, r) = der_tlv(r)?; // algoritmo de firma
    let (_, _, r) = der_tlv(r)?; // emisor
    let (_, _, r) = der_tlv(r)?; // validez
    let (_, sujeto, _) = der_tlv(r)?; // sujeto
    Some(sujeto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use CertificadoMicrosoft::*;

    fn db(nombre: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/tests/fixtures/db_{nombre}.bin",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn equipo_comun_tiene_los_cuatro() {
        let c = analizar_db(&db("comun")).unwrap();
        for cert in [UefiCa2011, UefiCa2023, WindowsPca2011, WindowsUefiCa2023] {
            assert!(c.microsoft.contains(&cert), "falta {cert:?}");
        }
        assert!(evaluar(true, Some(true), Some(&db("comun"))).arrancara());
    }

    #[test]
    fn equipo_nuevo_solo_2023_arranca() {
        let r = evaluar(true, Some(true), Some(&db("nuevo2023")));
        assert_eq!(
            r,
            Compatibilidad::Compatible {
                via: vec![UefiCa2023]
            }
        );
    }

    #[test]
    fn equipo_viejo_solo_2011_arranca() {
        let r = evaluar(true, Some(true), Some(&db("viejo2011")));
        assert_eq!(
            r,
            Compatibilidad::Compatible {
                via: vec![UefiCa2011]
            }
        );
    }

    #[test]
    fn secured_core_no_arranca() {
        let c = analizar_db(&db("securedcore")).unwrap();
        assert_eq!(c.microsoft, vec![WindowsUefiCa2023]);
        assert_eq!(
            evaluar(true, Some(true), Some(&db("securedcore"))),
            Compatibilidad::RequiereCaTerceros
        );
    }

    #[test]
    fn sin_secure_boot_y_sin_uefi() {
        assert_eq!(
            evaluar(true, Some(false), None),
            Compatibilidad::SinSecureBoot
        );
        assert!(!evaluar(false, None, None).arrancara());
        assert!(!evaluar(true, Some(true), None).arrancara());
    }

    #[test]
    fn db_corrupta() {
        assert!(analizar_db(&[0u8; 10]).is_err());
        let mut b = db("comun");
        b[16] = 0xff; // tamaño de la lista imposible
        b[17] = 0xff;
        b[18] = 0xff;
        assert!(analizar_db(&b).is_err());
    }
}
