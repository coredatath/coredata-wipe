# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Inventario del equipo para el diagnóstico y la hoja de vida.
# Devuelve un objeto JSON con los campos de preflight::Inventario.
function Intentar([scriptblock]$Bloque) { try { & $Bloque } catch { $null } }

$identidad = [Security.Principal.WindowsIdentity]::GetCurrent()
$esAdmin = (New-Object Security.Principal.WindowsPrincipal($identidad)).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)

# $env:firmware_type existe desde Windows 8: "UEFI" o "Legacy"
$firmware = "$env:firmware_type"
$secureBoot = Intentar { Confirm-SecureBootUEFI }
$db = Intentar { [Convert]::ToBase64String((Get-SecureBootUEFI -Name db).Bytes) }

$cs   = Get-CimInstance Win32_ComputerSystem
$csp  = Get-CimInstance Win32_ComputerSystemProduct
$bios = Get-CimInstance Win32_BIOS
$os   = Get-CimInstance Win32_OperatingSystem
$cpu  = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$ram  = (Get-CimInstance Win32_PhysicalMemory | Measure-Object -Property Capacity -Sum).Sum

$particionC = Intentar { Get-Partition -DriveLetter C }
$volumenC   = Intentar { Get-Volume -DriveLetter C }
$soportado  = Intentar { Get-PartitionSupportedSize -DriveLetter C }
$reducible = 0
if ($particionC -and $soportado) { $reducible = [uint64]($particionC.Size - $soportado.SizeMin) }
$libreDisco = 0
if ($particionC) { $libreDisco = [uint64](Intentar { (Get-Disk -Number $particionC.DiskNumber).LargestFreeExtent }) }
# Si C: casi no se puede reducir, el evento 259 de defrag dice qué archivo lo impide
$archivoBloqueo = $null
if ($reducible -lt 700MB) {
    $evento = Intentar { Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Microsoft-Windows-Defrag'; Id = 259 } -MaxEvents 1 -ErrorAction Stop }
    if ($evento) {
        $m = [regex]::Match($evento.Message, '\\[^\r\n]*?::\$[A-Za-z_]+')
        if ($m.Success) { $archivoBloqueo = $m.Value }
    }
}

$bitlocker = $null
$bl = Intentar { Get-BitLockerVolume -MountPoint 'C:' }
if ($bl) {
    $bitlocker = [ordered]@{
        proteccion               = "$($bl.ProtectionStatus)"
        estado_volumen           = "$($bl.VolumeStatus)"
        metodo                   = "$($bl.EncryptionMethod)"
        tiene_clave_recuperacion = [bool]($bl.KeyProtector | Where-Object { "$($_.KeyProtectorType)" -eq 'RecoveryPassword' })
    }
}

$discos = @(Get-PhysicalDisk | Sort-Object { [int]$_.DeviceId } | ForEach-Object {
    [ordered]@{
        numero       = [uint32]$_.DeviceId
        modelo       = "$($_.FriendlyName)".Trim()
        serial       = "$($_.SerialNumber)".Trim()
        tamano_bytes = [uint64]$_.Size
        tipo_medio   = "$($_.MediaType)"
        bus          = "$($_.BusType)"
        salud        = "$($_.HealthStatus)"
    }
})

$bateria = $null
$bat = Intentar { Get-CimInstance Win32_Battery | Select-Object -First 1 }
if ($bat) {
    $ac     = Intentar { [bool](Get-CimInstance -Namespace root\wmi -ClassName BatteryStatus | Select-Object -First 1).PowerOnline }
    $diseno = Intentar { [uint64](Get-CimInstance -Namespace root\wmi -ClassName BatteryStaticData | Select-Object -First 1).DesignedCapacity }
    $actual = Intentar { [uint64](Get-CimInstance -Namespace root\wmi -ClassName BatteryFullChargedCapacity | Select-Object -First 1).FullChargedCapacity }
    $bateria = [ordered]@{
        carga_pct            = [uint32]$bat.EstimatedChargeRemaining
        conectado_ac         = $ac
        capacidad_diseno_mwh = $diseno
        capacidad_actual_mwh = $actual
    }
}

$cdwipe = [bool](Intentar { Get-Volume -FileSystemLabel $Params.etiqueta -ErrorAction Stop })

$discoSistema = $null
if ($particionC) { $discoSistema = [uint32]$particionC.DiskNumber }

[ordered]@{
    es_admin                   = $esAdmin
    firmware                   = $firmware
    secure_boot                = $secureBoot
    db_base64                  = $db
    fabricante                 = "$($cs.Manufacturer)".Trim()
    modelo                     = "$($cs.Model)".Trim()
    serial                     = "$($csp.IdentifyingNumber)".Trim()
    uuid                       = "$($csp.UUID)".Trim()
    placa_serial               = "$(Intentar { (Get-CimInstance Win32_BaseBoard).SerialNumber })".Trim()
    bios                       = ("$($bios.Manufacturer) $($bios.SMBIOSBIOSVersion)").Trim()
    cpu                        = "$cpu".Trim()
    ram_bytes                  = [uint64]$ram
    windows                    = ("$($os.Caption) $($os.Version)").Trim()
    nombre_equipo              = "$env:COMPUTERNAME"
    disco_sistema              = $discoSistema
    c_tamano_bytes             = [uint64]$particionC.Size
    c_libre_bytes              = [uint64]$volumenC.SizeRemaining
    c_reducible_bytes          = $reducible
    disco_libre_bytes          = $libreDisco
    c_archivo_bloqueo          = $archivoBloqueo
    bitlocker                  = $bitlocker
    discos                     = $discos
    bateria                    = $bateria
    particion_cdwipe_existente = $cdwipe
} | ConvertTo-Json -Depth 5 -Compress
