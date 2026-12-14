# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Suspende o reanuda BitLocker en C:.
# Parámetros: accion ("suspender" | "reanudar")
$bl = Get-BitLockerVolume -MountPoint 'C:' -ErrorAction SilentlyContinue
if (-not $bl -or "$($bl.ProtectionStatus)" -ne 'On') {
    if ($Params.accion -eq 'reanudar' -and $bl -and "$($bl.VolumeStatus)" -eq 'FullyEncrypted') {
        $null = Resume-BitLocker -MountPoint 'C:'
        [ordered]@{ cambiado = $true } | ConvertTo-Json -Compress
        return
    }
    [ordered]@{ cambiado = $false } | ConvertTo-Json -Compress
    return
}
if ($Params.accion -eq 'suspender') {
    # Un reinicio: si el borrado se cancela y vuelve a Windows, no pide la clave de recuperación
    $null = Suspend-BitLocker -MountPoint 'C:' -RebootCount 1
    [ordered]@{ cambiado = $true } | ConvertTo-Json -Compress
} else {
    [ordered]@{ cambiado = $false } | ConvertTo-Json -Compress
}
