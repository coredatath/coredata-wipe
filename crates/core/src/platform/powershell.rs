// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
//! Ejecuta los scripts de PowerShell embebidos en el ejecutable.
//!
//! Cada script recibe sus parámetros como `$Params` (objeto JSON) y debe
//! escribir un único objeto JSON en la última línea de su salida.

use base64::Engine;
use serde_json::Value;

use crate::{Error, Result};

pub const INVENTARIO: &str = include_str!("ps/inventario.ps1");
pub const PARTICION: &str = include_str!("ps/particion.ps1");
pub const OCULTAR: &str = include_str!("ps/ocultar.ps1");
pub const ESP: &str = include_str!("ps/esp.ps1");
pub const BCD: &str = include_str!("ps/bcd.ps1");
pub const BITLOCKER: &str = include_str!("ps/bitlocker.ps1");
pub const DESHACER: &str = include_str!("ps/deshacer.ps1");
pub const ACTUALIZACION: &str = include_str!("ps/actualizacion.ps1");

/// Arma el script completo con el preámbulo y los parámetros.
pub fn componer(script: &str, params: &Value) -> String {
    let json = serde_json::to_string(params).unwrap_or_else(|_| "{}".into());
    // Here-string literal de PowerShell: no interpreta nada salvo el cierre "'@" al inicio de línea.
    let json = json.replace("\n'@", "\n '@");
    format!(
        "$ErrorActionPreference = 'Stop'\n\
         $ProgressPreference = 'SilentlyContinue'\n\
         [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false\n\
         function Nativo([string]$Programa, [string[]]$Argumentos) {{\n\
             $anterior = $ErrorActionPreference; $ErrorActionPreference = 'Continue'\n\
             try {{ $salida = & $Programa @Argumentos 2>&1 | ForEach-Object {{ \"$_\" }}\n\
                   [pscustomobject]@{{ Codigo = $LASTEXITCODE; Salida = ($salida -join \"`n\") }} }}\n\
             finally {{ $ErrorActionPreference = $anterior }}\n\
         }}\n\
         $Params = ConvertFrom-Json @'\n{json}\n'@\n\
         {script}\n"
    )
}

/// Codifica el script para `-EncodedCommand` (UTF-16LE en base64).
pub fn codificar(script: &str) -> String {
    let utf16: Vec<u8> = script
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    base64::engine::general_purpose::STANDARD.encode(utf16)
}

/// Extrae el último objeto JSON de la salida del script.
pub fn ultimo_json(salida: &str) -> Option<Value> {
    salida
        .lines()
        .rev()
        .map(|l| l.trim().trim_start_matches('\u{feff}'))
        .filter(|l| l.starts_with('{'))
        .find_map(|l| serde_json::from_str(l).ok())
}

/// Proceso de PowerShell que se puede cancelar (uno a la vez).
static EN_CURSO: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);
static CANCELADO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Detiene el PowerShell que corre con [`ejecutar_con_eventos`]. Devuelve si había uno.
pub fn cancelar_en_curso() -> bool {
    let mut g = EN_CURSO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hijo) = g.as_mut() {
        CANCELADO.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = hijo.kill();
        true
    } else {
        false
    }
}

/// Como [`ejecutar`], pero entrega en vivo las líneas `##…` que escribe el script
/// (por ejemplo `##INICIO paso` y `##FIN paso ms`) y se puede cancelar.
pub fn ejecutar_con_eventos(
    paso: &str,
    script: &str,
    params: Value,
    on_evento: &mut dyn FnMut(&str),
) -> Result<Value> {
    use std::io::{BufRead, Read};
    use std::process::Stdio;
    if !cfg!(windows) {
        return Err(Error::NoSoportado(format!(
            "el paso \"{paso}\" solo funciona en Windows"
        )));
    }
    let completo = componer(script, &params);
    let mut hijo = super::comando("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &codificar(&completo),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| Error::Comando {
            paso: paso.into(),
            detalle: format!("no se pudo iniciar PowerShell: {e}"),
        })?;
    let salida = hijo.stdout.take().expect("stdout con tubería");
    let mut errores = hijo.stderr.take().expect("stderr con tubería");
    CANCELADO.store(false, std::sync::atomic::Ordering::SeqCst);
    *EN_CURSO.lock().unwrap_or_else(|e| e.into_inner()) = Some(hijo);
    let lector_errores = std::thread::spawn(move || {
        let mut t = String::new();
        let _ = errores.read_to_string(&mut t);
        t
    });
    let mut stdout = String::new();
    for linea in std::io::BufReader::new(salida).lines() {
        let Ok(linea) = linea else { break };
        let limpia = linea.trim().trim_start_matches('\u{feff}');
        if let Some(evento) = limpia.strip_prefix("##") {
            on_evento(evento.trim());
        } else {
            stdout.push_str(&linea);
            stdout.push('\n');
        }
    }
    let estado = EN_CURSO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .map(|mut h| h.wait());
    let stderr = lector_errores.join().unwrap_or_default();
    if CANCELADO.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err(Error::Cancelado);
    }
    let exito = matches!(estado, Some(Ok(s)) if s.success());
    if !exito {
        let detalle = if stderr.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            stderr.trim().to_string()
        };
        return Err(Error::Comando {
            paso: paso.into(),
            detalle,
        });
    }
    ultimo_json(&stdout).ok_or_else(|| Error::Comando {
        paso: paso.into(),
        detalle: format!("el script no devolvió JSON. Salida: {}", stdout.trim()),
    })
}

pub fn ejecutar(paso: &str, script: &str, params: Value) -> Result<Value> {
    if !cfg!(windows) {
        return Err(Error::NoSoportado(format!(
            "el paso \"{paso}\" solo funciona en Windows"
        )));
    }
    let completo = componer(script, &params);
    let salida = super::comando("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &codificar(&completo),
        ])
        .output()
        .map_err(|e| Error::Comando {
            paso: paso.into(),
            detalle: format!("no se pudo iniciar PowerShell: {e}"),
        })?;
    let stdout = String::from_utf8_lossy(&salida.stdout);
    let stderr = String::from_utf8_lossy(&salida.stderr);
    if !salida.status.success() {
        let detalle = if stderr.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            stderr.trim().to_string()
        };
        return Err(Error::Comando {
            paso: paso.into(),
            detalle,
        });
    }
    ultimo_json(&stdout).ok_or_else(|| Error::Comando {
        paso: paso.into(),
        detalle: format!("el script no devolvió JSON. Salida: {}", stdout.trim()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compone_y_codifica() {
        let s = componer("Write-Output 1", &serde_json::json!({"a": "x'@y"}));
        assert!(s.contains("$Params = ConvertFrom-Json @'\n{\"a\":\"x'@y\"}\n'@"));
        let b = codificar("A");
        assert_eq!(b, "QQA=");
    }

    #[test]
    fn extrae_ultimo_json() {
        let salida = "aviso cualquiera\n{\"a\":1}\nruido\n{\"b\":2}\n";
        assert_eq!(ultimo_json(salida).unwrap()["b"], 2);
        assert!(ultimo_json("sin json").is_none());
    }

    #[test]
    fn scripts_embebidos_no_vacios() {
        for s in [
            INVENTARIO, PARTICION, OCULTAR, ESP, BCD, BITLOCKER, DESHACER,
        ] {
            assert!(s.contains("ConvertTo-Json"));
        }
    }
}
