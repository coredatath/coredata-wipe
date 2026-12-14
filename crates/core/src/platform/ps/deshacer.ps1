# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Deshace la preparación: borra la entrada de arranque, elimina la partición
# CDWIPE y devuelve el espacio a C:.
# Parámetros: guid, etiqueta, extender_c (solo si la preparación redujo C:)
$resultado = [ordered]@{ entrada_eliminada = $false; particion_eliminada = $false; c_extendida = $false }

if ("$($Params.guid)") {
    if ((Nativo 'bcdedit.exe' @('/enum', $Params.guid)).Codigo -eq 0) {
        $null = Nativo 'bcdedit.exe' @('/set', '{fwbootmgr}', 'displayorder', $Params.guid, '/remove')
        $r = Nativo 'bcdedit.exe' @('/delete', $Params.guid)
        if ($r.Codigo -ne 0) { throw "bcdedit /delete falló: $($r.Salida)" }
        $resultado.entrada_eliminada = $true
    }
}

$volumen = Get-Volume -FileSystemLabel $Params.etiqueta -ErrorAction SilentlyContinue | Select-Object -First 1
if ($volumen) {
    $part = Get-Partition -Volume $volumen
    Remove-Partition -DiskNumber $part.DiskNumber -PartitionNumber $part.PartitionNumber -Confirm:$false
    $resultado.particion_eliminada = $true
    Update-HostStorageCache
}
if ($volumen -and $Params.extender_c) {
    $maximo = (Get-PartitionSupportedSize -DriveLetter C).SizeMax
    $actual = (Get-Partition -DriveLetter C).Size
    if ($maximo -gt $actual) {
        Resize-Partition -DriveLetter C -Size $maximo
        $resultado.c_extendida = $true
    }
}
$resultado | ConvertTo-Json -Compress
