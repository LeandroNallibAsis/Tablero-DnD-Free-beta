$ErrorActionPreference = 'SilentlyContinue'

$rootDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$serverDir = Join-Path $rootDir 'server'
$exePath = Join-Path $serverDir 'target\release\vtt-server.exe'
$url = 'http://localhost:3000'
$healthUrl = 'http://127.0.0.1:3000/health'

function Test-ServerUp {
    try {
        $resp = Invoke-WebRequest -Uri $healthUrl -UseBasicParsing -TimeoutSec 1
        return ($resp.StatusCode -eq 200)
    } catch {
        return $false
    }
}

if (-not (Test-ServerUp)) {
    if (-not (Test-Path $exePath)) {
        Write-Host 'Compilando Tablero DnD por primera vez...' -ForegroundColor Cyan
        $clientDir = Join-Path $rootDir 'client'
        Push-Location $clientDir
        npm run build
        Pop-Location
        Push-Location $serverDir
        cargo build --release
        Pop-Location
    }

    if (Test-Path $exePath) {
        Start-Process -FilePath $exePath -WorkingDirectory $serverDir -WindowStyle Minimized
    } else {
        Start-Process -FilePath 'cargo' -ArgumentList 'run --release' -WorkingDirectory $serverDir -WindowStyle Minimized
    }

    for ($i = 0; $i -lt 40; $i++) {
        if (Test-ServerUp) { break }
        Start-Sleep -Milliseconds 250
    }
}

Start-Process $url
