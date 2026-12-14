# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
# Consulta la última publicación en GitHub o descarga, verifica y ejecuta su instalador.
# Parámetros: accion ('consultar' | 'instalar'), repositorio, nombre, url, url_sumas
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$ProgressPreference = 'SilentlyContinue'
$encabezados = @{ 'User-Agent' = 'CoreDataWipe'; 'Accept' = 'application/vnd.github+json' }

if ($Params.accion -eq 'consultar') {
    $r = Invoke-RestMethod -Uri "https://api.github.com/repos/$($Params.repositorio)/releases/latest" `
        -Headers $encabezados -TimeoutSec 10 -UseBasicParsing
    [ordered]@{
        version = "$($r.tag_name)"
        url     = "$($r.html_url)"
        notas   = "$($r.body)"
        activos = @($r.assets | ForEach-Object {
            [ordered]@{ nombre = "$($_.name)"; url = "$($_.browser_download_url)"; tamano = [uint64]$_.size }
        })
    } | ConvertTo-Json -Depth 4 -Compress
    return
}

if ($Params.accion -eq 'instalar') {
    $dir = Join-Path $env:TEMP 'CoreDataWipe-actualizacion'
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $exe = Join-Path $dir $Params.nombre
    $sumas = Join-Path $dir 'SHA256SUMS'
    Invoke-WebRequest -Uri $Params.url_sumas -OutFile $sumas -Headers $encabezados -UseBasicParsing -TimeoutSec 60
    Invoke-WebRequest -Uri $Params.url -OutFile $exe -Headers $encabezados -UseBasicParsing -TimeoutSec 900
    $linea = Get-Content -Path $sumas | Where-Object { ($_ -split '\s+')[-1].TrimStart('*') -eq $Params.nombre } | Select-Object -First 1
    $esperado = if ($linea) { ($linea -split '\s+')[0] } else { '' }
    $real = (Get-FileHash -Path $exe -Algorithm SHA256).Hash
    if (-not $esperado -or $esperado -ne $real) {
        Remove-Item -Force -Path $exe -ErrorAction SilentlyContinue
        throw "La suma SHA-256 del instalador descargado no coincide con SHA256SUMS; no se instaló."
    }
    Start-Process -FilePath $exe
    [ordered]@{ ruta = $exe } | ConvertTo-Json -Compress
    return
}

throw "Acción desconocida: $($Params.accion)"
