param([switch]$Uninstall)

$ErrorActionPreference = 'Stop'
$appName = 'GameFocusDimmer'
$targetDir = Join-Path $env:LOCALAPPDATA $appName
$startMenu = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs'
$shortcut = Join-Path $startMenu 'Game Focus Dimmer.lnk'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

if ($Uninstall) {
    Write-Host "Uninstalling Game Focus Dimmer..."
    Remove-Item -Path $shortcut -Force -ErrorAction SilentlyContinue
    Remove-ItemProperty -Path $runKey -Name $appName -ErrorAction SilentlyContinue
    Get-Process -Name $appName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Remove-Item -Path $targetDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host 'Uninstalled.'
    exit 0
}

if (-not (Test-Path (Join-Path $PSScriptRoot 'GameFocusDimmer.exe'))) {
    throw 'GameFocusDimmer.exe not found next to install.ps1.'
}

Write-Host "Installing Game Focus Dimmer to $targetDir"
New-Item -ItemType Directory -Path $targetDir -Force | Out-Null
Get-Process -Name $appName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
Copy-Item -Path (Join-Path $PSScriptRoot '*') -Destination $targetDir -Recurse -Force

$exe = Join-Path $targetDir 'GameFocusDimmer.exe'
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut($shortcut)
$sc.TargetPath = $exe
$sc.WorkingDirectory = $targetDir
$sc.IconLocation = $exe
$sc.Description = 'Dims secondary monitors when a fullscreen game is detected.'
$sc.Save()

Set-ItemProperty -Path $runKey -Name $appName -Value ('"' + $exe + '"') -Force
Write-Host 'Installed. Launching...'
Start-Process -FilePath $exe
Write-Host 'Done. Use the system tray icon to change settings or exit.'
