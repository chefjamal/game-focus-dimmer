param([switch]$Uninstall)

$ErrorActionPreference = 'Stop'
$appName = 'GameFocusDimmer'
$targetDir = Join-Path $env:LOCALAPPDATA $appName
$exe = Join-Path $targetDir 'GameFocusDimmer.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Game Focus Dimmer.lnk'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$files = @('GameFocusDimmer.exe', 'install.ps1', 'install.cmd', 'LICENSE', 'README.md')

if (Get-Process -Name $appName -ErrorAction SilentlyContinue) {
    throw 'Quit Game Focus Dimmer from the notification area first, then run this command again.'
}

if ($Uninstall) {
    $run = Get-ItemPropertyValue -LiteralPath $runKey -Name $appName -ErrorAction SilentlyContinue
    if ($run -in @($exe, ('"' + $exe + '"'), ('"' + $exe + '" --tray'))) {
        Remove-ItemProperty -LiteralPath $runKey -Name $appName
    }
    if (Test-Path -LiteralPath $shortcut) {
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
        if ($link.TargetPath -eq $exe) { Remove-Item -LiteralPath $shortcut }
    }
    foreach ($file in $files) {
        $path = Join-Path $targetDir $file
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }
    }
    if ((Test-Path -LiteralPath $targetDir) -and !(Get-ChildItem -LiteralPath $targetDir -Force)) {
        Remove-Item -LiteralPath $targetDir
    }
    Write-Host 'Uninstalled. Your settings are still in %APPDATA%\GameFocusDimmer.'
    exit 0
}

if (!(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'GameFocusDimmer.exe') -PathType Leaf)) {
    throw 'Extract the release ZIP before running install.cmd.'
}
New-Item -ItemType Directory -Path $targetDir -Force | Out-Null
if ($PSScriptRoot -ne $targetDir) {
    foreach ($file in $files) {
        $source = Join-Path $PSScriptRoot $file
        if (Test-Path -LiteralPath $source -PathType Leaf) {
            Copy-Item -LiteralPath $source -Destination $targetDir -Force
        }
    }
}
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
$link.WorkingDirectory = $targetDir
$link.IconLocation = $exe
$link.Description = 'Dim the other displays when a fullscreen app has focus.'
$link.Save()
if (!(Test-Path -LiteralPath $runKey)) { New-Item -Path $runKey -Force | Out-Null }
Set-ItemProperty -LiteralPath $runKey -Name $appName -Value ('"' + $exe + '" --tray') -Force
Write-Host "Installed in $targetDir. Use Preferences to turn off Start with Windows."
Start-Process -FilePath $exe
