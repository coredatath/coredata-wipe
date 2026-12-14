# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Crea (o reutiliza) la partición FAT32 de ShredOS reduciendo C:, y le asigna letra.
# Parámetros: etiqueta, tamano_mb
$etiqueta = $Params.etiqueta
$tamano = [uint64]$Params.tamano_mb * 1MB

$existente = Get-Volume -FileSystemLabel $etiqueta -ErrorAction SilentlyContinue | Select-Object -First 1
$creada = $false
if ($existente) {
    $part = Get-Partition -Volume $existente
} else {
    $c = Get-Partition -DriveLetter C
    $disco = Get-Disk -Number $c.DiskNumber
    if ("$($disco.PartitionStyle)" -ne 'GPT') { throw "El disco del sistema no es GPT ($($disco.PartitionStyle))." }
    $soportado = Get-PartitionSupportedSize -DriveLetter C
    $nuevoTamanoC = [uint64]$c.Size - $tamano - 16MB
    if ($nuevoTamanoC -lt $soportado.SizeMin) { throw "C: no se puede reducir lo suficiente para la partición de ShredOS." }
    Resize-Partition -DriveLetter C -Size $nuevoTamanoC
    # Tipo "Microsoft basic data": ShredOS la reconoce como su disco de arranque
    $part = New-Partition -DiskNumber $c.DiskNumber -Size $tamano -GptType '{ebd0a0a2-b9e5-4433-87c0-68b6b72699c7}'
    $null = Format-Volume -Partition $part -FileSystem FAT32 -NewFileSystemLabel $etiqueta -Confirm:$false -Force
    $creada = $true
}

$part = Get-Partition -DiskNumber $part.DiskNumber -PartitionNumber $part.PartitionNumber
if (-not $part.DriveLetter -or [int][char]$part.DriveLetter -eq 0) {
    $part | Add-PartitionAccessPath -AssignDriveLetter
    $part = Get-Partition -DiskNumber $part.DiskNumber -PartitionNumber $part.PartitionNumber
}

[ordered]@{
    disco     = [uint32]$part.DiskNumber
    particion = [uint32]$part.PartitionNumber
    letra     = "$($part.DriveLetter)"
    creada    = $creada
} | ConvertTo-Json -Compress
