# WinSpot - instalador / actualizador para Windows
# Autor: kattae23 - https://github.com/kattae23/winspot
#
# Instala (o actualiza) WinSpot para el usuario actual, sin permisos de
# administrador:
#   - Descarga winspot-x64.exe de la ultima release de GitHub y verifica su SHA-256.
#   - Lo copia a %LOCALAPPDATA%\Programs\WinSpot.
#   - Crea un acceso directo en el menu Inicio.
#   - Lo agrega a "Aplicaciones instaladas" (se puede desinstalar desde ahi).
#
# El inicio con Windows NO se activa por defecto: se activa desde los Ajustes
# de WinSpot (boton del engranaje o escribe "ajustes"), o con -Startup.
#
# Volver a ejecutarlo actualiza a la version mas reciente.
#
# Uso:
#   irm https://raw.githubusercontent.com/kattae23/winspot/main/install.ps1 | iex
#   powershell -ExecutionPolicy Bypass -File install.ps1
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Startup
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Version 0.2.0
#   powershell -ExecutionPolicy Bypass -File install.ps1 -LocalExe .\target\release\winspot.exe
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Uninstall

param(
    [switch]$Uninstall,
    [switch]$Startup,
    [string]$LocalExe,
    [string]$Version = 'latest'
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest va mucho mas rapido sin barra
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo       = 'kattae23/winspot'
$AppName    = 'WinSpot'
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\WinSpot'
$ExePath    = Join-Path $InstallDir 'winspot.exe'
$Shortcut   = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\WinSpot.lnk'
$RunKey     = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$UninstKey  = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WinSpot'

# Con "irm | iex" no se pueden pasar parametros; se usan variables de entorno.
if ($env:WINSPOT_UNINSTALL -eq '1') { $Uninstall = $true }
if ($env:WINSPOT_STARTUP -eq '1')   { $Startup = $true }
if ($env:WINSPOT_VERSION)           { $Version = $env:WINSPOT_VERSION }

function Write-Step([string]$msg) { Write-Host "  > $msg" -ForegroundColor Cyan }

function Stop-WinSpot {
    $procs = Get-Process -Name 'winspot' -ErrorAction SilentlyContinue
    if ($procs) {
        Write-Step 'Cerrando WinSpot...'
        $procs | Stop-Process -Force
        $procs | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
    }
}

Write-Host ''
Write-Host '  WinSpot - lanzador estilo Spotlight para Windows' -ForegroundColor White
Write-Host '  por kattae23' -ForegroundColor DarkGray
Write-Host ''

# ---------------------------------------------------------------- desinstalar
if ($Uninstall) {
    Stop-WinSpot
    Remove-ItemProperty -Path $RunKey -Name $AppName -ErrorAction SilentlyContinue
    if (Test-Path $UninstKey) { Remove-Item $UninstKey -Recurse -Force }
    if (Test-Path $Shortcut)  { Remove-Item $Shortcut -Force }
    if (Test-Path $InstallDir) {
        # Si este script corre desde la carpeta de instalacion, la carpeta se borra al salir.
        Get-ChildItem $InstallDir -Exclude 'install.ps1' | Remove-Item -Recurse -Force
        Start-Process -WindowStyle Hidden cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$InstallDir`""
    }
    Write-Host ''
    Write-Host '  WinSpot se desinstalo.' -ForegroundColor Green
    Write-Host "  Tus ajustes e historial quedan en $env:APPDATA\WinSpot (puedes borrarlos)." -ForegroundColor DarkGray
    return
}

# ---------------------------------------------------------------- comprobar
$arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if ($arch -ne 'AMD64' -and -not $LocalExe) {
    # En ARM64, Windows 11 ejecuta binarios x64 por emulacion.
    Write-Host "  Aviso: arquitectura $arch; se instalara la version x64." -ForegroundColor Yellow
}

New-Item -ItemType Directory -Force $InstallDir | Out-Null
$staged = Join-Path $InstallDir 'winspot.exe.new'

# ---------------------------------------------------------------- descargar
if ($LocalExe) {
    Write-Step "Usando el ejecutable local $LocalExe"
    Copy-Item (Resolve-Path $LocalExe) $staged -Force
    $tag = 'v' + ((Get-Item (Resolve-Path $LocalExe)).VersionInfo.ProductVersion)
    if ($tag -eq 'v') { $tag = 'local' }
} else {
    $api = if ($Version -eq 'latest') {
        "https://api.github.com/repos/$Repo/releases/latest"
    } else {
        "https://api.github.com/repos/$Repo/releases/tags/v$($Version.TrimStart('v'))"
    }
    Write-Step 'Buscando la ultima version en GitHub...'
    $release = Invoke-RestMethod -Uri $api -Headers @{ 'User-Agent' = 'winspot-installer' }
    $tag = $release.tag_name
    $asset = $release.assets | Where-Object name -eq 'winspot-x64.exe'
    $sumAsset = $release.assets | Where-Object name -eq 'winspot-x64.exe.sha256'
    if (-not $asset) { throw "La release $tag no contiene winspot-x64.exe." }

    $installed = (Get-ItemProperty $UninstKey -ErrorAction SilentlyContinue).DisplayVersion
    if ($installed -and "v$installed" -eq $tag -and (Test-Path $ExePath)) {
        Write-Step "Ya tienes la ultima version ($tag); se reinstalara."
    }

    Write-Step "Descargando WinSpot $tag..."
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $staged -UseBasicParsing

    if ($sumAsset) {
        $sumFile = "$staged.sha256"
        Invoke-WebRequest -Uri $sumAsset.browser_download_url -OutFile $sumFile -UseBasicParsing
        $expected = ((Get-Content $sumFile -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
        Remove-Item $sumFile -Force
        $actual = (Get-FileHash -Algorithm SHA256 $staged).Hash.ToLowerInvariant()
        if ($expected -ne $actual) {
            Remove-Item $staged -Force
            throw "La descarga no paso la verificacion SHA-256 (esperado $expected, obtenido $actual)."
        }
        Write-Step 'Verificacion SHA-256 correcta.'
    }
}

# ---------------------------------------------------------------- instalar
Stop-WinSpot
# Windows PowerShell 5.1 no sobrescribe con Move-Item -Force: se borra antes.
# Se reintenta porque el exe puede seguir bloqueado un momento tras cerrarlo.
for ($i = 0; $i -lt 20 -and (Test-Path $ExePath); $i++) {
    try { Remove-Item $ExePath -Force -ErrorAction Stop } catch { Start-Sleep -Milliseconds 250 }
}
if (Test-Path $ExePath) { throw "No se pudo reemplazar $ExePath (sigue en uso)." }
Move-Item $staged $ExePath

# Copia del instalador, para "Desinstalar" desde Aplicaciones instaladas.
$selfCopy = Join-Path $InstallDir 'install.ps1'
if ($PSCommandPath) {
    if ((Resolve-Path $PSCommandPath).Path -ne $selfCopy) { Copy-Item $PSCommandPath $selfCopy -Force }
} else {
    Invoke-WebRequest -Uri "https://raw.githubusercontent.com/$Repo/main/install.ps1" -OutFile $selfCopy -UseBasicParsing
}

Write-Step 'Creando acceso directo en el menu Inicio...'
$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut($Shortcut)
$lnk.TargetPath = $ExePath
$lnk.WorkingDirectory = $InstallDir
$lnk.Description = 'WinSpot - lanzador estilo Spotlight (Win+Espacio)'
$lnk.Save()

# Inicio con Windows: solo si se pidio con -Startup. Si ya estaba activado
# (desde los Ajustes de WinSpot), se respeta.
$runEntry = (Get-ItemProperty -Path $RunKey -Name $AppName -ErrorAction SilentlyContinue).$AppName
if ($Startup -or $runEntry) {
    Write-Step 'Inicio con Windows activado.'
    Set-ItemProperty -Path $RunKey -Name $AppName -Value "`"$ExePath`""
}

$displayVersion = $tag.TrimStart('v')
New-Item -Path $UninstKey -Force | Out-Null
$props = [ordered]@{
    DisplayName     = 'WinSpot'
    DisplayVersion  = $displayVersion
    Publisher       = 'kattae23'
    DisplayIcon     = $ExePath
    InstallLocation = $InstallDir
    URLInfoAbout    = "https://github.com/$Repo"
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$selfCopy`" -Uninstall"
}
foreach ($k in $props.Keys) {
    New-ItemProperty -Path $UninstKey -Name $k -Value $props[$k] -PropertyType String -Force | Out-Null
}
foreach ($k in 'NoModify', 'NoRepair') {
    New-ItemProperty -Path $UninstKey -Name $k -Value 1 -PropertyType DWord -Force | Out-Null
}
$sizeKb = [int]((Get-Item $ExePath).Length / 1KB)
New-ItemProperty -Path $UninstKey -Name 'EstimatedSize' -Value $sizeKb -PropertyType DWord -Force | Out-Null

Write-Step 'Iniciando WinSpot...'
Start-Process $ExePath

Write-Host ''
Write-Host "  WinSpot $tag instalado." -ForegroundColor Green
Write-Host '  Pulsa Win+Espacio para abrirlo (respaldo: Alt+Espacio).'
Write-Host '  Engranaje o escribe "ajustes": inicio con Windows, atajo, archivos, divisas...'
Write-Host '  Para actualizar: escribe "actualizar" en WinSpot o vuelve a ejecutar este instalador.' -ForegroundColor DarkGray
Write-Host ''
