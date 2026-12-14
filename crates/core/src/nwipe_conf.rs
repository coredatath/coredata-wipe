// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Genera `/etc/nwipe/nwipe.conf` (formato libconfig) y `nwipe_customers.csv`.
//! Los nombres de grupos y campos salen de `conf.c` de nwipe 0.43.

use crate::job::Trabajo;
use crate::template::{Contacto, Plantilla};

/// Escapa un valor para una cadena libconfig entre comillas dobles.
/// Quita los caracteres de control (incluidos los saltos de línea).
pub fn escapar_libconfig(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Limpia un valor para el CSV de clientes de nwipe, que usa `"..."` separados
/// por `;` y no admite comillas ni punto y coma dentro de los valores.
pub fn limpiar_csv(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            '"' => '\'',
            ';' => ',',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect()
}

fn habilitado(b: bool) -> &'static str {
    if b {
        "ENABLED"
    } else {
        "DISABLED"
    }
}

pub fn generar_nwipe_conf(p: &Plantilla, t: &Trabajo) -> String {
    let e = escapar_libconfig;
    let org = &p.organizacion;
    let cli = &p.cliente;
    format!(
        r#"# Generado por CoreData Wipe {version}. No editar a mano.
Organisation_Details :
{{
  Business_Name = "{bn}";
  Business_Address = "{ba}";
  Contact_Name = "{bcn}";
  Contact_Phone = "{bcp}";
  Op_Tech_Name = "{tech}";
}};
PDF_Certificate :
{{
  PDF_Enable = "ENABLED";
  PDF_Preview = "DISABLED";
  PDF_Host_Visibility = "{host}";
  PDF_tag = "ENABLED";
  User_Defined_Tag = "{tag}";
}};
Selected_Customer :
{{
  Customer_Name = "{cn}";
  Customer_Address = "{ca}";
  Contact_Name = "{ccn}";
  Contact_Phone = "{ccp}";
}};
"#,
        version = crate::VERSION,
        bn = e(&org.nombre),
        ba = e(&org.direccion),
        bcn = e(&org.contacto),
        bcp = e(&org.telefono),
        tech = e(&p.tecnico),
        host = habilitado(p.certificado.mostrar_serial_equipo),
        tag = e(&t.etiqueta_certificado()),
        cn = e(&cli.nombre),
        ca = e(&cli.direccion),
        ccn = e(&cli.contacto),
        ccp = e(&cli.telefono),
    )
}

/// CSV de clientes con el orden de columnas que usa nwipe (`conf.c`):
/// nombre del cliente, contacto, dirección, teléfono.
pub fn generar_customers_csv(cliente: &Contacto) -> String {
    let c = limpiar_csv;
    format!(
        "\"Customer Name\";\"Contact Name\";\"Customer Address\";\"Contact Phone\"\n\"{}\";\"{}\";\"{}\";\"{}\"\n",
        c(&cliente.nombre),
        c(&cliente.contacto),
        c(&cliente.direccion),
        c(&cliente.telefono)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::Plantilla;

    fn trabajo() -> Trabajo {
        Trabajo {
            orden_trabajo: "OT-1".into(),
            etiqueta_activo: None,
            serial_esperado: "SN1".into(),
            serial_manual: false,
            destino: None,
            observaciones: None,
        }
    }

    #[test]
    fn escapa_comillas_barras_y_saltos() {
        assert_eq!(
            escapar_libconfig("Calle \"5\"\n\\ #3"),
            "Calle \\\"5\\\" \\\\ #3"
        );
        assert_eq!(escapar_libconfig(" Bogotá "), "Bogotá");
    }

    #[test]
    fn conf_contiene_todos_los_grupos() {
        let mut p = Plantilla::ejemplo();
        p.cliente.nombre = "Alquileres \"Ñandú\"; SAS".into();
        let conf = generar_nwipe_conf(&p, &trabajo());
        for clave in [
            "Organisation_Details :",
            "PDF_Certificate :",
            "Selected_Customer :",
            "Business_Name = \"Servicios TI Ejemplo S.A.S.\";",
            "PDF_Preview = \"DISABLED\";",
            "PDF_Host_Visibility = \"ENABLED\";",
            "User_Defined_Tag = \"OT-1\";",
            "Customer_Name = \"Alquileres \\\"Ñandú\\\"; SAS\";",
        ] {
            assert!(conf.contains(clave), "falta {clave} en:\n{conf}");
        }
        assert_eq!(conf.matches("};").count(), 3);
    }

    #[test]
    fn csv_sin_separadores_internos() {
        let mut p = Plantilla::ejemplo();
        p.cliente.nombre = "A;B \"C\"".into();
        let csv = generar_customers_csv(&p.cliente);
        let fila = csv.lines().nth(1).unwrap();
        assert_eq!(fila.matches(';').count(), 3);
        assert!(fila.starts_with("\"A,B 'C'\";"));
    }
}
