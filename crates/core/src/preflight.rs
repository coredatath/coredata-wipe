// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Diagnóstico previo: con el inventario del equipo decide si se puede
//! preparar el borrado y avisa de lo que el técnico debe saber.

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::identidad::{Identidad, TipoIdentidad};
use crate::job::normalizar_serial;
use crate::secureboot::{self, Compatibilidad};

/// Inventario que devuelve `platform::inventario()` (PowerShell → JSON).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Inventario {
    pub es_admin: bool,
    /// "UEFI" o "Legacy".
    pub firmware: String,
    pub secure_boot: Option<bool>,
    /// Bytes de `db` en base64.
    pub db_base64: Option<String>,
    pub fabricante: String,
    pub modelo: String,
    pub serial: String,
    pub uuid: String,
    /// Serial de la placa base (Win32_BaseBoard), identificador de respaldo.
    pub placa_serial: String,
    pub bios: String,
    pub cpu: String,
    pub ram_bytes: u64,
    pub windows: String,
    pub nombre_equipo: String,
    pub disco_sistema: Option<u32>,
    pub c_tamano_bytes: u64,
    pub c_libre_bytes: u64,
    /// Cuánto se puede reducir C: según `Get-PartitionSupportedSize`.
    pub c_reducible_bytes: u64,
    /// Mayor bloque sin asignar en el disco del sistema (se usa en lugar de reducir C:).
    pub disco_libre_bytes: u64,
    /// Archivo que impide reducir C:, según el evento 259 de defrag.
    pub c_archivo_bloqueo: Option<String>,
    /// Milisegundos de cada parte del inventario (para el registro).
    pub tiempos_ms: std::collections::BTreeMap<String, u64>,
    pub bitlocker: Option<BitLocker>,
    pub discos: Vec<Disco>,
    pub bateria: Option<Bateria>,
    pub particion_cdwipe_existente: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BitLocker {
    /// "On" u "Off".
    pub proteccion: String,
    /// "FullyEncrypted", "FullyDecrypted", "EncryptionInProgress", ...
    pub estado_volumen: String,
    pub metodo: String,
    pub tiene_clave_recuperacion: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Disco {
    pub numero: u32,
    pub modelo: String,
    pub serial: String,
    pub tamano_bytes: u64,
    /// "SSD", "HDD", "Unspecified".
    pub tipo_medio: String,
    /// "NVMe", "SATA", "USB", "RAID", ...
    pub bus: String,
    pub salud: String,
    /// Sistemas de archivos de sus volúmenes ("FAT32", "exFAT", "NTFS"...).
    /// Solo se leen en los discos USB. `None` si el inventario no lo trae
    /// (versiones anteriores a 0.6); `Some(vec![])` si no tiene ninguno (sin formato).
    pub sistemas_archivos: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Bateria {
    pub carga_pct: Option<u32>,
    pub conectado_ac: Option<bool>,
    pub capacidad_diseno_mwh: Option<u64>,
    pub capacidad_actual_mwh: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Nivel {
    /// Impide preparar el borrado.
    Bloqueo,
    /// Se informa y se continúa.
    Aviso,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problema {
    pub nivel: Nivel,
    pub codigo: String,
    pub mensaje: String,
    /// El técnico puede omitir este bloqueo bajo su responsabilidad.
    #[serde(default)]
    pub forzable: bool,
}

/// Bloqueos que el técnico puede omitir: si fallan, el equipo vuelve a Windows,
/// se borra sin la verificación de identidad o los certificados no se guardan,
/// pero nunca se borra otro equipo por error.
pub const OMITIBLES: [&str; 5] = [
    "sin_identidad",
    "ram_insuficiente",
    "arranque_indeterminado",
    "sin_usb",
    "usb_sin_fat",
];

/// Sistemas de archivos en los que el sistema de borrado guarda los certificados.
fn admite_certificados(sistema: &str) -> bool {
    let s = sistema.trim().to_ascii_lowercase();
    s == "fat32" || s == "exfat" || s == "fat"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostico {
    pub apto: bool,
    pub compatibilidad: Compatibilidad,
    pub problemas: Vec<Problema>,
}

const MB: u64 = 1024 * 1024;
const GB: f64 = 1024.0 * 1024.0 * 1024.0;

impl Diagnostico {
    /// Códigos de los bloqueos que se pueden omitir.
    pub fn bloqueos_omitibles(&self) -> Vec<String> {
        self.bloqueos()
            .iter()
            .filter(|p| p.forzable)
            .map(|p| p.codigo.clone())
            .collect()
    }

    /// Hay bloqueos y todos se pueden omitir.
    pub fn solo_bloqueos_omitibles(&self) -> bool {
        let b = self.bloqueos();
        !b.is_empty() && b.iter().all(|p| p.forzable)
    }

    pub fn bloqueos(&self) -> Vec<&Problema> {
        self.problemas
            .iter()
            .filter(|p| p.nivel == Nivel::Bloqueo)
            .collect()
    }
}

/// Explica qué hacer cuando C: no se puede reducir, según el archivo que lo impide.
pub fn consejo_espacio(archivo: Option<&str>) -> String {
    let alternativa = crate::tr!(
        "También sirve dejar al menos {} MB sin asignar en el disco del sistema (en una máquina virtual, ampliando el disco).",
        crate::TAMANO_PARTICION_MB + 2
    );
    let Some(a) = archivo else {
        return crate::tr!("Windows no indicó qué archivo lo impide. {}", alternativa);
    };
    let minus = a.to_lowercase();
    let causa = if minus.contains("pagefile.sys") {
        crate::tr!("Lo impide el archivo de paginación (pagefile.sys): desactívelo temporalmente en Propiedades del sistema → Opciones avanzadas → Rendimiento → Memoria virtual, reinicie y vuelva a revisar.")
    } else if minus.contains("hiberfil.sys") {
        crate::tr!("Lo impide el archivo de hibernación: ejecute «powercfg /h off» como administrador y vuelva a revisar.")
    } else if minus.contains("system volume information") {
        crate::tr!("Lo impiden los puntos de restauración: ejecute «vssadmin delete shadows /for=C: /all» como administrador y vuelva a revisar.")
    } else if minus.starts_with("\\$") {
        crate::tr!("Lo impiden metadatos de NTFS que Windows no puede mover.")
    } else {
        crate::tr!("Lo impide un archivo que Windows no puede mover.")
    };
    crate::tr!("{} (Archivo: {}). {}", causa, a, alternativa)
}

/// Evalúa el inventario. `serial_confirmado` es el serial que el técnico
/// escribió (o recibió en la orden) para confirmar que es el equipo correcto;
/// solo se compara cuando el equipo se identifica por su serial.
pub fn evaluar(inv: &Inventario, serial_confirmado: Option<&str>) -> Diagnostico {
    evaluar_omitiendo(inv, serial_confirmado, &[])
}

/// Como [`evaluar`], pero los bloqueos omitibles cuyos códigos estén en
/// `omitir` quedan como avisos.
pub fn evaluar_omitiendo(
    inv: &Inventario,
    serial_confirmado: Option<&str>,
    omitir: &[String],
) -> Diagnostico {
    let mut p = Vec::new();
    let mut bloqueo = |codigo: &str, mensaje: String| {
        p.push(Problema {
            nivel: Nivel::Bloqueo,
            codigo: codigo.into(),
            mensaje,
            forzable: OMITIBLES.contains(&codigo),
        })
    };

    if !inv.es_admin {
        bloqueo(
            "sin_admin",
            crate::tr!("La aplicación debe ejecutarse como administrador.").into(),
        );
    }
    let es_uefi = inv.firmware.eq_ignore_ascii_case("UEFI");
    let db = inv.db_base64.as_deref().and_then(|b| {
        base64::engine::general_purpose::STANDARD
            .decode(b.trim())
            .ok()
    });
    let compat = secureboot::evaluar(es_uefi, inv.secure_boot, db.as_deref());
    match &compat {
        Compatibilidad::RequiereCaTerceros => bloqueo(
            "secure_boot_sin_ca_terceros",
            crate::tr!("Secure Boot está activo y el firmware no confía en la CA de terceros de Microsoft (equipo tipo Secured-core). Hay que habilitar \"Allow Microsoft 3rd Party UEFI CA\" o agregar Microsoft UEFI CA 2023 antes de continuar.").into(),
        ),
        Compatibilidad::Indeterminado { motivo } => bloqueo(
            "arranque_indeterminado",
            crate::tr!("No se puede garantizar el arranque del borrado: {}.", motivo),
        ),
        _ => {}
    }
    let ram_gb = inv.ram_bytes as f64 / GB;
    if ram_gb < crate::RAM_MINIMA_GB - 0.3 {
        bloqueo(
            "ram_insuficiente",
            crate::tr!(
                "El equipo tiene {} GB de RAM; ShredOS necesita al menos {} GB.",
                format!("{ram_gb:.1}"),
                crate::RAM_MINIMA_GB
            ),
        );
    }
    let identidad = Identidad::de_inventario(inv);
    if identidad.tipo == TipoIdentidad::Ninguna {
        bloqueo(
            "sin_identidad",
            crate::tr!("El equipo no reporta un serial, UUID ni serial de placa base que sirvan, así que el sistema de borrado no puede comprobar que arranca en este mismo equipo. Puede omitir este bloqueo: el borrado empezará en el equipo que arranque desde este disco. En una máquina virtual, configure el serial en SMBIOS (Proxmox: Opciones → SMBIOS settings) y apáguela y enciéndala desde el hipervisor.").into(),
        );
    }
    if identidad.tipo == TipoIdentidad::Serial {
        if let Some(conf) = serial_confirmado {
            if normalizar_serial(conf).is_empty() {
                bloqueo(
                    "serial_sin_confirmar",
                    crate::tr!(
                        "Escriba el serial del equipo ({}) para confirmar.",
                        inv.serial
                    ),
                );
            } else if !normalizar_serial(conf).eq_ignore_ascii_case(&identidad.valor) {
                bloqueo(
                    "serial_no_coincide",
                    crate::tr!(
                        "El serial confirmado ({}) no coincide con el del equipo ({}).",
                        conf,
                        inv.serial
                    ),
                );
            }
        }
    }
    if inv.disco_sistema.is_none() {
        bloqueo(
            "sin_disco_sistema",
            crate::tr!("No se pudo identificar el disco donde está C:.").into(),
        );
    }
    let necesario = (crate::TAMANO_PARTICION_MB + 100) * MB;
    let cabe_sin_reducir = inv.disco_libre_bytes >= (crate::TAMANO_PARTICION_MB + 2) * MB;
    if !inv.particion_cdwipe_existente && !cabe_sin_reducir && inv.c_reducible_bytes < necesario {
        bloqueo(
            "sin_espacio",
            crate::tr!(
                "C: solo se puede reducir {} MB y se necesitan {} MB para la partición de borrado. {}",
                inv.c_reducible_bytes / MB,
                necesario / MB,
                consejo_espacio(inv.c_archivo_bloqueo.as_deref())
            ),
        );
    }
    if let Some(bl) = &inv.bitlocker {
        if bl.estado_volumen.contains("InProgress") {
            bloqueo(
                "bitlocker_en_progreso",
                crate::tr!(
                    "BitLocker está cifrando o descifrando C: ({}); espere a que termine.",
                    bl.estado_volumen
                ),
            );
        }
    }

    // Al terminar, ShredOS copia los certificados a la primera partición FAT32 o
    // exFAT de una memoria USB. Sin ella se pierden al apagar el equipo.
    let usb: Vec<&Disco> = inv
        .discos
        .iter()
        .filter(|d| d.bus.eq_ignore_ascii_case("USB"))
        .collect();
    // Solo se puede afirmar que ninguna sirve si se conocen los sistemas de
    // archivos de todas (una memoria sin formato cuenta como conocida y vacía).
    let sabe_sistemas = usb.iter().all(|d| d.sistemas_archivos.is_some());
    let alguna_fat = usb.iter().any(|d| {
        d.sistemas_archivos
            .iter()
            .flatten()
            .any(|s| admite_certificados(s))
    });
    if usb.is_empty() {
        bloqueo(
            "sin_usb",
            crate::tr!("No hay una memoria USB conectada. Al terminar, el sistema de borrado guarda en ella la hoja de vida y los certificados; sin memoria USB se pierden. Conecte una memoria USB en FAT32 o exFAT y vuelva a revisar, u omita este bloqueo bajo su responsabilidad.").into(),
        );
    } else if sabe_sistemas && !alguna_fat {
        bloqueo(
            "usb_sin_fat",
            crate::tr!("Hay memorias USB conectadas, pero ninguna tiene una partición FAT32 o exFAT, así que el sistema de borrado no podría guardar los certificados. Formatee una en FAT32 o exFAT y vuelva a revisar, u omita este bloqueo bajo su responsabilidad.").into(),
        );
    }

    let mut aviso = |codigo: &str, mensaje: String| {
        p.push(Problema {
            nivel: Nivel::Aviso,
            codigo: codigo.into(),
            mensaje,
            forzable: false,
        })
    };
    if matches!(
        identidad.tipo,
        TipoIdentidad::Uuid | TipoIdentidad::PlacaBase
    ) {
        aviso(
            "sin_serial",
            crate::tr!(
                "El firmware no reporta un serial útil{}. Antes de borrar se verificará el {}.",
                if inv.serial.trim().is_empty() {
                    String::new()
                } else {
                    format!(" (\"{}\")", inv.serial.trim())
                },
                identidad.descripcion()
            ),
        );
    }
    if let Some(bl) = &inv.bitlocker {
        if bl.proteccion.eq_ignore_ascii_case("On") {
            aviso(
                "bitlocker_activo",
                crate::tr!("BitLocker está activo en C:; se suspenderá por un reinicio para que no pida la clave de recuperación.").into(),
            );
        }
    }
    let internos: Vec<&Disco> = inv
        .discos
        .iter()
        .filter(|d| !d.bus.eq_ignore_ascii_case("USB"))
        .collect();
    if internos.len() > 1 {
        aviso(
            "varios_discos",
            crate::tr!(
                "El equipo tiene {} discos internos; se borrarán todos.",
                internos.len()
            ),
        );
    }
    if internos.iter().any(|d| d.bus.eq_ignore_ascii_case("RAID")) {
        aviso(
            "raid",
            crate::tr!("Hay un disco en modo RAID; verifique que ShredOS lo detecte como disco individual.").into(),
        );
    }
    if !usb.is_empty() && (!sabe_sistemas || alguna_fat) {
        aviso(
            "usb_conectado",
            crate::tr!("Hay memorias USB conectadas; no se borrarán y la primera con una partición FAT32 o exFAT recibirá la hoja de vida y los certificados. Déjela conectada hasta que termine el borrado.").into(),
        );
    }
    if let Some(b) = &inv.bateria {
        if b.conectado_ac == Some(false) {
            aviso(
                "sin_cargador",
                crate::tr!("El portátil está sin cargador; conéctelo antes de reiniciar, el borrado puede tardar horas.").into(),
            );
        }
    }
    if inv.particion_cdwipe_existente {
        aviso(
            "particion_existente",
            crate::tr!("Ya existe una partición CDWIPE de un trabajo anterior; se reutilizará.")
                .into(),
        );
    }

    for x in p.iter_mut() {
        if x.nivel == Nivel::Bloqueo && x.forzable && omitir.iter().any(|o| o == &x.codigo) {
            x.nivel = Nivel::Aviso;
            x.mensaje = crate::tr!("Omitido por el técnico: {}", x.mensaje);
        }
    }
    let apto = !p.iter().any(|x| x.nivel == Nivel::Bloqueo);
    Diagnostico {
        apto,
        compatibilidad: compat,
        problemas: p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inventario_bueno() -> Inventario {
        let db = std::fs::read(format!(
            "{}/tests/fixtures/db_comun.bin",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        Inventario {
            es_admin: true,
            firmware: "UEFI".into(),
            secure_boot: Some(true),
            db_base64: Some(base64::engine::general_purpose::STANDARD.encode(db)),
            fabricante: "LENOVO".into(),
            modelo: "ThinkPad T14".into(),
            serial: "PF-RENT0815".into(),
            ram_bytes: 16 * 1024 * MB,
            disco_sistema: Some(0),
            c_reducible_bytes: 50_000 * MB,
            discos: vec![
                Disco {
                    numero: 0,
                    modelo: "Samsung PM9A1".into(),
                    bus: "NVMe".into(),
                    ..Default::default()
                },
                Disco {
                    numero: 1,
                    modelo: "SanDisk Cruzer".into(),
                    bus: "USB".into(),
                    sistemas_archivos: Some(vec!["FAT32".into()]),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn sin_memoria_usb_bloquea_pero_se_puede_omitir() {
        let mut inv = inventario_bueno();
        inv.discos.retain(|d| d.bus != "USB");
        let d = evaluar(&inv, None);
        assert!(!d.apto);
        assert_eq!(d.bloqueos_omitibles(), vec!["sin_usb".to_string()]);
        let d = evaluar_omitiendo(&inv, None, &["sin_usb".to_string()]);
        assert!(d.apto, "{:?}", d.problemas);
    }

    #[test]
    fn memoria_usb_sin_fat_bloquea() {
        let mut inv = inventario_bueno();
        inv.discos[1].sistemas_archivos = Some(vec!["NTFS".into()]);
        let d = evaluar(&inv, None);
        assert_eq!(d.bloqueos_omitibles(), vec!["usb_sin_fat".to_string()]);
        // exFAT también sirve
        inv.discos[1].sistemas_archivos = Some(vec!["NTFS".into(), "exFAT".into()]);
        assert!(evaluar(&inv, None).apto);
    }

    #[test]
    fn sistema_de_archivos_desconocido_solo_avisa() {
        // Inventarios de versiones anteriores no traen los sistemas de archivos
        let mut inv = inventario_bueno();
        inv.discos[1].sistemas_archivos = None;
        let d = evaluar(&inv, None);
        assert!(d.apto, "{:?}", d.problemas);
        assert!(d.problemas.iter().any(|p| p.codigo == "usb_conectado"));
    }

    #[test]
    fn memoria_usb_sin_formato_bloquea() {
        let mut inv = inventario_bueno();
        inv.discos[1].sistemas_archivos = Some(Vec::new());
        let d = evaluar(&inv, None);
        assert_eq!(d.bloqueos_omitibles(), vec!["usb_sin_fat".to_string()]);
    }

    #[test]
    fn equipo_apto() {
        let d = evaluar(&inventario_bueno(), Some("pf-rent0815"));
        assert!(d.apto, "{:?}", d.problemas);
    }

    #[test]
    fn bloquea_por_serial_ram_y_secured_core() {
        let mut inv = inventario_bueno();
        inv.ram_bytes = 1024 * MB;
        let db = std::fs::read(format!(
            "{}/tests/fixtures/db_securedcore.bin",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        inv.db_base64 = Some(base64::engine::general_purpose::STANDARD.encode(db));
        let d = evaluar(&inv, Some("OTRO"));
        assert!(!d.apto);
        let codigos: Vec<_> = d.bloqueos().iter().map(|p| p.codigo.as_str()).collect();
        assert!(codigos.contains(&"ram_insuficiente"));
        assert!(codigos.contains(&"serial_no_coincide"));
        assert!(codigos.contains(&"secure_boot_sin_ca_terceros"));
    }

    #[test]
    fn avisos_no_bloquean() {
        let mut inv = inventario_bueno();
        inv.bitlocker = Some(BitLocker {
            proteccion: "On".into(),
            estado_volumen: "FullyEncrypted".into(),
            ..Default::default()
        });
        inv.discos.push(Disco {
            numero: 1,
            bus: "USB".into(),
            ..Default::default()
        });
        let d = evaluar(&inv, None);
        assert!(d.apto);
        assert!(d.problemas.iter().any(|p| p.codigo == "bitlocker_activo"));
        assert!(d.problemas.iter().any(|p| p.codigo == "usb_conectado"));
    }

    #[test]
    fn sin_espacio_y_legacy() {
        let mut inv = inventario_bueno();
        inv.c_reducible_bytes = 100 * MB;
        inv.firmware = "Legacy".into();
        let d = evaluar(&inv, None);
        let codigos: Vec<_> = d.bloqueos().iter().map(|p| p.codigo.as_str()).collect();
        assert!(codigos.contains(&"sin_espacio"));
        assert!(codigos.contains(&"arranque_indeterminado"));
    }

    #[test]
    fn espacio_sin_asignar_evita_reducir_c() {
        let mut inv = inventario_bueno();
        inv.c_reducible_bytes = 211 * MB;
        inv.c_archivo_bloqueo = Some(r"\pagefile.sys::$DATA".into());
        let d = evaluar(&inv, None);
        let p = d
            .problemas
            .iter()
            .find(|p| p.codigo == "sin_espacio")
            .expect("bloqueo");
        assert!(p.mensaje.contains("paginación"));
        inv.disco_libre_bytes = 1024 * MB;
        assert!(!evaluar(&inv, None)
            .problemas
            .iter()
            .any(|p| p.codigo == "sin_espacio"));
    }

    #[test]
    fn sin_serial_usa_uuid_o_permite_omitir() {
        let mut inv = inventario_bueno();
        inv.serial = String::new();
        inv.uuid = "8C1F3A2B-0D4E-4F5A-9B6C-7D8E9F0A1B2C".into();
        let d = evaluar(&inv, Some(""));
        assert!(d.apto, "{:?}", d.problemas);
        assert!(d.problemas.iter().any(|p| p.codigo == "sin_serial"));

        inv.uuid = String::new();
        let d = evaluar(&inv, Some(""));
        assert!(!d.apto);
        assert!(d.solo_bloqueos_omitibles());
        assert_eq!(d.bloqueos_omitibles(), vec!["sin_identidad".to_string()]);
        let d = evaluar_omitiendo(&inv, Some(""), &d.bloqueos_omitibles());
        assert!(d.apto);
        assert!(d
            .problemas
            .iter()
            .any(|p| p.mensaje.starts_with("Omitido por el técnico")));
    }

    #[test]
    fn serial_vacio_no_confirma_si_el_equipo_tiene_serial() {
        let d = evaluar(&inventario_bueno(), Some(""));
        assert!(d
            .problemas
            .iter()
            .any(|p| p.codigo == "serial_sin_confirmar"));
        assert!(!d.solo_bloqueos_omitibles());
    }
}
