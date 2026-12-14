// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Genera las opciones de nwipe y el `grub.cfg` que lee el GRUB firmado de
//! Debian desde `\EFI\debian\grub.cfg` en la partición EFI.

use crate::identidad::Identidad;
use crate::job::Trabajo;
use crate::template::PerfilBorrado;

/// Opciones fijas del modo automático.
/// - `--autonuke --nogui`: borra sin intervención.
/// - `--nousb`: nunca borra discos USB (protege la memoria de informes).
/// - `--nowait`: genera los PDF y sale sin esperar una tecla.
///
/// Nunca se usa `--autopoweroff`: en modo USB, ShredOS apagaría aunque los PDF
/// no se hayan guardado (verificado en `nwipe_launcher`).
pub const OPCIONES_FIJAS: &str = "--autonuke --nogui --nousb --nowait";

pub fn opciones_nwipe(b: &PerfilBorrado) -> String {
    let mut o = format!(
        "{OPCIONES_FIJAS} --method={} --rounds={} --verify={}",
        b.metodo.nwipe(),
        b.rondas,
        b.verificacion.nwipe()
    );
    // Con el método de ceros, la pasada final de ceros repetiría la misma escritura
    if !b.blanqueo_final || b.metodo == crate::template::Metodo::Zero {
        o.push_str(" --noblank");
    }
    o
}

/// `panic=10`: si el sistema de borrado no puede arrancar (por ejemplo, por falta
/// de RAM), el equipo se reinicia y, como la entrada es de un solo uso, vuelve a Windows.
pub fn generar_grub_cfg(b: &PerfilBorrado, t: &Trabajo, id: &Identidad) -> String {
    format!(
        r#"# Generado por CoreData Wipe {version} para la orden {ot}
set timeout=0
set default=0
search --no-floppy --file --set=root /boot/shredos.id
menuentry "CoreData Wipe" {{
    linux ($root)/boot/vmlinuz console=tty3 loglevel=3 panic=10 coredata_id={id} nwipe_options="{opciones}"
    initrd ($root)/boot/initrd.img
}}
"#,
        version = crate::VERSION,
        ot = t.orden_trabajo.trim().replace(['\n', '\r'], " "),
        id = id.parametro_kernel(),
        opciones = opciones_nwipe(b),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceros_no_repite_la_pasada_final() {
        let mut b = crate::template::Plantilla::ejemplo().borrado;
        b.metodo = crate::template::Metodo::Zero;
        b.blanqueo_final = true;
        assert!(opciones_nwipe(&b).ends_with("--noblank"));
        b.metodo = crate::template::Metodo::Random;
        assert!(!opciones_nwipe(&b).contains("--noblank"));
    }
    use crate::template::{Metodo, Verificacion};

    #[test]
    fn opciones_y_cfg() {
        let b = PerfilBorrado {
            metodo: Metodo::Dod,
            rondas: 2,
            verificacion: Verificacion::All,
            blanqueo_final: false,
        };
        let o = opciones_nwipe(&b);
        assert_eq!(
            o,
            "--autonuke --nogui --nousb --nowait --method=dod522022m --rounds=2 --verify=all --noblank"
        );
        assert!(!o.contains("autopoweroff"));
        let t = Trabajo {
            orden_trabajo: "OT-9".into(),
            etiqueta_activo: None,
            serial_esperado: "PF 0815".into(),
            serial_manual: false,
            destino: None,
            observaciones: None,
        };
        let id = Identidad {
            tipo: crate::identidad::TipoIdentidad::Serial,
            valor: "PF0815".into(),
        };
        let cfg = generar_grub_cfg(&b, &t, &id);
        assert!(cfg.contains("coredata_id=serial:PF0815 nwipe_options=\"--autonuke"));
        assert!(cfg.contains("search --no-floppy --file --set=root /boot/shredos.id"));
        assert!(cfg.contains("initrd ($root)/boot/initrd.img"));
    }
}
