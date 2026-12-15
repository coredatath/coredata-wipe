# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Prueba de la preparación real en un Windows desechable (runner de GitHub
# Actions): prepara el borrado SIN reiniciar, comprueba la partición CDWIPE, la
# partición EFI y la entrada de arranque de un solo uso, deshace y comprueba
# que el equipo quedó como estaba. NUNCA ejecutar en un equipo con datos.
#
# Uso: probar_preparacion.ps1 -Exe <coredata-wipe.exe> -Paquete <carpeta>
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Paquete
)
$ErrorActionPreference = 'Stop'
$fallos = [System.Collections.Generic.List[string]]::new()
function Comprobar($Condicion, [string] $Descripcion) {
    if ($Condicion -is [array]) { $Condicion = $Condicion.Count -gt 0 }
    if ([bool]$Condicion) { Write-Host "  OK    $Descripcion" }
    else { Write-Host "  FALLA $Descripcion"; $fallos.Add($Descripcion) }
}
function Ejecutar([string[]] $Argumentos) {
    Write-Host "> coredata-wipe $($Argumentos -join ' ')"
    $salida = @(& $Exe @Argumentos)
    $codigo = $LASTEXITCODE
    $salida | ForEach-Object { Write-Host "  $_" }
    # Una línea JSON por evento; la última es el resultado
    $json = @($salida | Where-Object { $_ -match '^\s*\{' } | ForEach-Object { $_ | ConvertFrom-Json })
    return @{ Codigo = $codigo; Json = $json[-1]; Todos = $json }
}
function VolumenCdwipe { Get-Volume | Where-Object { $_.FileSystemLabel -eq 'CDWIPE' } }
function EntradaFirmware { (bcdedit /enum firmware) -join "`n" }
function ConEsp([scriptblock] $Bloque) {
    mountvol S: /S | Out-Null
    try { & $Bloque } finally { mountvol S: /D | Out-Null }
}

Write-Host "== Estado inicial"
$c0 = (Get-Partition -DriveLetter C).Size
$firmware0 = EntradaFirmware
Comprobar (-not (VolumenCdwipe)) 'no hay una partición CDWIPE antes de empezar'
Comprobar ($firmware0 -notmatch 'CoreData Wipe') 'no hay una entrada "CoreData Wipe" en el firmware'

Write-Host "== Diagnóstico"
$diag = Ejecutar @('--json', 'diagnostico')
# diagnostico termina con error si hay bloqueos; el informe es la línea "diagnostico"
$informe = $diag.Todos | Where-Object { $_.estado -eq 'diagnostico' } | Select-Object -First 1
if (-not $informe) { throw 'diagnostico no devolvió su informe JSON' }
$identidad = $informe.identidad
Write-Host "  Identidad: $($identidad.tipo) = $($identidad.valor)"
$bloqueos = @($informe.diagnostico.problemas | Where-Object { $_.nivel -eq 'bloqueo' })
$noOmitibles = @($bloqueos | Where-Object { -not $_.forzable })
if ($noOmitibles.Count -gt 0) {
    $noOmitibles | ForEach-Object { Write-Host "  Bloqueo: $($_.codigo): $($_.mensaje)" }
    throw 'El runner tiene bloqueos que no se pueden omitir; no se puede probar la preparación.'
}
# En el runner no hay memoria USB; se omite ese bloqueo (y los demás omitibles que aparezcan)
$omitir = @($bloqueos | ForEach-Object { $_.codigo }) + 'sin_usb' | Sort-Object -Unique

Write-Host "== Preparación sin reinicio"
$argumentos = @('--json', 'preparar', '--si', '--orden', "CI-$env:GITHUB_RUN_ID",
    '--paquete', $Paquete, '--omitir', ($omitir -join ','))
if ($identidad.tipo -eq 'serial') { $argumentos += @('--serial', $identidad.valor) }
$prep = Ejecutar $argumentos
Comprobar ($prep.Codigo -eq 0) 'preparar termina con código 0'

$vol = VolumenCdwipe
Comprobar ($null -ne $vol) 'existe la partición CDWIPE'
if ($vol) {
    $particion = Get-Partition | Where-Object { $_.AccessPaths -contains $vol.Path }
    Comprobar ($vol.FileSystem -eq 'FAT32') "CDWIPE es FAT32 ($($vol.FileSystem))"
    Comprobar ($particion.Size -ge 500MB -and $particion.Size -le 530MB) "CDWIPE mide unos 512 MB ($([math]::Round($particion.Size / 1MB)) MB)"
    Comprobar (-not $particion.DriveLetter) 'CDWIPE quedó sin letra de unidad (oculta para el usuario)'
    foreach ($archivo in 'boot\vmlinuz', 'boot\initrd.img', 'etc\nwipe\nwipe.conf') {
        Comprobar (Test-Path -LiteralPath (Join-Path $vol.Path $archivo)) "CDWIPE contiene $archivo"
    }
    Comprobar (@(Get-ChildItem -LiteralPath (Join-Path $vol.Path 'coredata') -Filter *.pdf).Count -ge 1) 'CDWIPE contiene la hoja de vida en PDF'
}
ConEsp {
    Comprobar (Test-Path 'S:\EFI\CoreDataWipe\shimx64.efi') 'la partición EFI tiene \EFI\CoreDataWipe\shimx64.efi'
    Comprobar (Test-Path 'S:\EFI\CoreDataWipe\grubx64.efi') 'la partición EFI tiene \EFI\CoreDataWipe\grubx64.efi'
    $cfg = [string](Get-Content 'S:\EFI\debian\grub.cfg' -Raw -ErrorAction SilentlyContinue)
    Comprobar ($cfg -match 'coredata_id=') 'grub.cfg tiene la identidad del equipo'
    Comprobar ($cfg -match 'nwipe_options=') 'grub.cfg tiene las opciones de nwipe'
}
$estado = Get-Content "$env:ProgramData\CoreDataWipe\estado.json" -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json
$guid = if ($estado) { "$($estado.guid_bcd)" } else { '' }
Comprobar ([bool]$guid) "estado.json guarda la entrada de arranque ($guid)"
$firmware1 = EntradaFirmware
Comprobar ($firmware1 -match 'CoreData Wipe') 'el firmware tiene la entrada "CoreData Wipe"'
$secuencia = (bcdedit /enum '{fwbootmgr}') -join "`n"
Comprobar ($guid -and $secuencia -match 'bootsequence' -and $secuencia.Contains($guid)) 'la entrada está programada para el próximo arranque (bootsequence)'

Write-Host "== Deshacer"
$desh = Ejecutar @('--json', 'deshacer', '--si')
Comprobar ($desh.Codigo -eq 0) 'deshacer termina con código 0'
Comprobar (-not (VolumenCdwipe)) 'la partición CDWIPE ya no existe'
Comprobar ((EntradaFirmware) -notmatch 'CoreData Wipe') 'el firmware ya no tiene la entrada "CoreData Wipe"'
Comprobar (-not ((bcdedit /enum '{fwbootmgr}') -join "`n").Contains("$guid")) 'ya no hay arranque programado'
ConEsp { Comprobar (-not (Test-Path 'S:\EFI\CoreDataWipe')) 'la partición EFI ya no tiene \EFI\CoreDataWipe' }
$c1 = (Get-Partition -DriveLetter C).Size
Comprobar ([math]::Abs($c1 - $c0) -le 16MB) "C: recuperó su tamaño ($([math]::Round($c0 / 1MB)) MB antes, $([math]::Round($c1 / 1MB)) MB después)"
Comprobar (-not (Test-Path "$env:ProgramData\CoreDataWipe\estado.json")) 'ya no hay una preparación pendiente (estado.json)'

if ($fallos.Count -gt 0) {
    Write-Host "`n$($fallos.Count) comprobación(es) fallaron:"
    $fallos | ForEach-Object { Write-Host "  - $_" }
    exit 1
}
Write-Host "`nPreparación y deshacer: todo correcto."
