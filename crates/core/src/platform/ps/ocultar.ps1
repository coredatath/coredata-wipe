# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Quita la letra de unidad de la partición CDWIPE para que el usuario no la vea.
# Parámetros: disco, particion, letra
$ruta = "$($Params.letra):\"
Remove-PartitionAccessPath -DiskNumber $Params.disco -PartitionNumber $Params.particion -AccessPath $ruta -ErrorAction Stop
[ordered]@{ ok = $true } | ConvertTo-Json -Compress
