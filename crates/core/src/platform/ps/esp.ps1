# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Monta o desmonta la partición de sistema EFI con mountvol.
# Parámetros: accion ("montar" | "desmontar"), letra (solo para desmontar)
if ($Params.accion -eq 'montar') {
    $usadas = @((Get-PSDrive -PSProvider FileSystem).Name)
    $letra = [char[]](90..68) | Where-Object { $usadas -notcontains "$_" } | Select-Object -First 1
    if (-not $letra) { throw "No hay letras de unidad libres para montar la partición EFI." }
    $r = Nativo 'mountvol.exe' @("$($letra):", '/S')
    if ($r.Codigo -ne 0) { throw "mountvol /S falló: $($r.Salida)" }
    [ordered]@{ letra = "$letra" } | ConvertTo-Json -Compress
} elseif ($Params.accion -eq 'desmontar') {
    $r = Nativo 'mountvol.exe' @("$($Params.letra):", '/D')
    if ($r.Codigo -ne 0) { throw "mountvol /D falló: $($r.Salida)" }
    [ordered]@{ ok = $true } | ConvertTo-Json -Compress
} else {
    throw "Acción desconocida: $($Params.accion)"
}
