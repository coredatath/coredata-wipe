# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Crea (o reutiliza) la entrada de firmware de CoreData Wipe y la programa para
# un solo arranque (BootNext) con bcdedit.
# Parámetros: guid_existente, descripcion, ruta_efi
function Bcd([string[]]$Argumentos) {
    $r = Nativo 'bcdedit.exe' $Argumentos
    if ($r.Codigo -ne 0) { throw "bcdedit $($Argumentos -join ' ') falló: $($r.Salida)" }
    return $r.Salida
}

$guid = "$($Params.guid_existente)"
$existe = $false
if ($guid) {
    $existe = ((Nativo 'bcdedit.exe' @('/enum', $guid)).Codigo -eq 0)
}
if (-not $existe) {
    # Copiar {bootmgr} crea una entrada de aplicación de firmware en la misma partición EFI
    $salida = Bcd @('/copy', '{bootmgr}', '/d', $Params.descripcion)
    $m = [regex]::Match($salida, '\{[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\}')
    if (-not $m.Success) { throw "No se encontró el GUID en la salida de bcdedit: $salida" }
    $guid = $m.Value
}
$null = Bcd @('/set', $guid, 'path', $Params.ruta_efi)
$null = Bcd @('/set', $guid, 'description', $Params.descripcion)
# Debe quedar como entrada de firmware (Boot#### en la NVRAM). Si no aparece, se agrega
# al final del orden de arranque del firmware (no cambia el arranque por defecto).
$firmware = Bcd @('/enum', 'firmware', '/v')
if ($firmware -notmatch [regex]::Escape($guid)) {
    $null = Bcd @('/set', '{fwbootmgr}', 'displayorder', $guid, '/addlast')
    $firmware = Bcd @('/enum', 'firmware', '/v')
}
if ($firmware -notmatch [regex]::Escape($guid)) {
    throw "La entrada $guid no quedó registrada en el firmware (bcdedit /enum firmware)."
}
# Arranque de un solo uso: el firmware usa esta entrada en el próximo inicio y luego vuelve al orden normal
$null = Bcd @('/set', '{fwbootmgr}', 'bootsequence', $guid)

[ordered]@{ guid = $guid; creada = (-not $existe) } | ConvertTo-Json -Compress
