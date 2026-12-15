# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Inventario del equipo para el diagnóstico y la hoja de vida.
# Devuelve un objeto JSON con los campos de preflight::Inventario.
function Intentar([scriptblock]$Bloque) { try { & $Bloque } catch { $null } }
# Tiempo de cada parte, para encontrar lo lento en el registro
$reloj = [Diagnostics.Stopwatch]::StartNew()
$tiempos = [ordered]@{}
# Las líneas ## se leen en vivo para mostrar el avance en la interfaz
function Inicia([string]$Nombre) { [Console]::Out.WriteLine("##INICIO $Nombre"); [Console]::Out.Flush() }
function Marca([string]$Nombre) {
    $tiempos[$Nombre] = $reloj.ElapsedMilliseconds
    [Console]::Out.WriteLine("##FIN $Nombre $($reloj.ElapsedMilliseconds)"); [Console]::Out.Flush()
    $reloj.Restart()
}

Inicia '01_secure_boot'
$identidad = [Security.Principal.WindowsIdentity]::GetCurrent()
$esAdmin = (New-Object Security.Principal.WindowsPrincipal($identidad)).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)

# $env:firmware_type existe desde Windows 8: "UEFI" o "Legacy"
$firmware = "$env:firmware_type"
$secureBoot = Intentar { Confirm-SecureBootUEFI }
$db = Intentar { [Convert]::ToBase64String((Get-SecureBootUEFI -Name db).Bytes) }
Marca '01_secure_boot'

Inicia '02_equipo'
$cs   = Get-CimInstance Win32_ComputerSystem
$csp  = Get-CimInstance Win32_ComputerSystemProduct
$bios = Get-CimInstance Win32_BIOS
$os   = Get-CimInstance Win32_OperatingSystem
$cpu  = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$ram  = (Get-CimInstance Win32_PhysicalMemory | Measure-Object -Property Capacity -Sum).Sum
$placa = "$(Intentar { (Get-CimInstance Win32_BaseBoard | Select-Object -First 1).SerialNumber })".Trim()
Marca '02_equipo'

Inicia '03_particiones'
$particionC = Intentar { Get-Partition -DriveLetter C }
$volumenC   = Intentar { Get-Volume -DriveLetter C }
$cdwipe = [bool](Intentar { Get-Volume -FileSystemLabel $Params.etiqueta -ErrorAction Stop })
$libreDisco = 0
if ($particionC) { $libreDisco = [uint64](Intentar { (Get-Disk -Number $particionC.DiskNumber).LargestFreeExtent }) }
Marca '03_particiones'
Inicia '04_reducir_c'
# Calcular cuánto se puede reducir C: obliga a Windows a analizar todo el volumen (lento).
# Solo se hace si la partición no existe y no hay espacio sin asignar suficiente.
$reducible = 0
$archivoBloqueo = $null
if (-not $cdwipe -and $libreDisco -lt ($Params.tamano_mb + 2) * 1MB) {
    $soportado = Intentar { Get-PartitionSupportedSize -DriveLetter C }
    if ($particionC -and $soportado) { $reducible = [uint64]($particionC.Size - $soportado.SizeMin) }
    # Si C: casi no se puede reducir, el evento 259 de defrag dice qué archivo lo impide
    if ($reducible -lt 700MB) {
        $evento = Intentar { Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Microsoft-Windows-Defrag'; Id = 259 } -MaxEvents 1 -ErrorAction Stop }
        if ($evento) {
            $m = [regex]::Match($evento.Message, '\\[^\r\n]*?::\$[A-Za-z_]+')
            if ($m.Success) { $archivoBloqueo = $m.Value }
        }
    }
}
Marca '04_reducir_c'

Inicia '05_bitlocker'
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
Marca '05_bitlocker'

Inicia '06_discos'
$discos = @(Get-PhysicalDisk | Sort-Object { [int]$_.DeviceId } | ForEach-Object {
    $d = $_
    # En las memorias USB interesa si tienen una partición FAT32 o exFAT, donde
    # el sistema de borrado deja la hoja de vida y los certificados
    $sistemas = @()
    if ("$($d.BusType)" -eq 'USB') {
        $numero = [uint32]$d.DeviceId
        $sistemas = @(Intentar { Get-Partition -DiskNumber $numero -ErrorAction Stop | Get-Volume -ErrorAction SilentlyContinue } |
            Where-Object { $_.FileSystem } | ForEach-Object { "$($_.FileSystem)" })
    }
    [ordered]@{
        numero       = [uint32]$d.DeviceId
        modelo       = "$($d.FriendlyName)".Trim()
        serial       = "$($d.SerialNumber)".Trim()
        tamano_bytes = [uint64]$d.Size
        tipo_medio   = "$($d.MediaType)"
        bus          = "$($d.BusType)"
        salud        = "$($d.HealthStatus)"
        sistemas_archivos = @($sistemas)
    }
})
Marca '06_discos'

Inicia '07_bateria'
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

Marca '07_bateria'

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
    placa_serial               = $placa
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
    tiempos_ms                 = $tiempos
} | ConvertTo-Json -Depth 5 -Compress
