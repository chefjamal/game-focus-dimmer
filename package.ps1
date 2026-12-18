param([switch]$Offline)

$ErrorActionPreference = 'Stop'
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    # Remap paths in dependencies as well as our own panic and debug strings.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $flags = @("--remap-path-prefix=$env:USERPROFILE=/user",
               "--remap-path-prefix=$cargoHome=/cargo",
               "--remap-path-prefix=$PSScriptRoot=/project")
    if ($previousFlags) { $flags = @($previousFlags) + $flags }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $options = @('--locked')
    if ($Offline) { $options += '--offline' }
    $metadata = cargo metadata --format-version 1 --no-deps @options | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not load Cargo metadata.' }
    $version = $metadata.packages[0].version
    $hostInfo = rustc -vV
    if (!($hostInfo -contains 'host: x86_64-pc-windows-msvc')) {
        throw 'This package script targets Windows x64 with the MSVC Rust toolchain.'
    }
    foreach ($edition in @('Full','Lite')) {
        $target = $metadata.target_directory
        $features = @()
        if ($edition -eq 'Lite') {
            $target = Join-Path $target 'lite'
            $features = @('--no-default-features')
        }
        cargo build --release --target-dir $target @features @options
        if ($LASTEXITCODE -ne 0) { throw "$edition build failed." }
        $binary = Join-Path $target 'release\GameFocusDimmer.exe'
        $bytes = [IO.File]::ReadAllBytes($binary)
        foreach ($encoding in @([Text.Encoding]::UTF8, [Text.Encoding]::Unicode)) {
            $text = $encoding.GetString($bytes).Replace('/', '\')
            foreach ($path in @($env:USERPROFILE, $PSScriptRoot, $cargoHome)) {
                if ($text.IndexOf($path.Replace('/', '\'), [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                    throw "$edition contains an unredacted build path."
                }
            }
        }
        $name = "GameFocusDimmer-$edition-$version-win-x64"
        $folder = Join-Path $PSScriptRoot "publish\$name"
        $zip = "$folder.zip"
        New-Item -ItemType Directory -Path $folder -Force | Out-Null
        $source = @(
            (Join-Path $target 'release\GameFocusDimmer.exe'),
            'install.cmd', 'install.ps1', 'README.md', 'LICENSE'
        )
        $paths = foreach ($path in $source) {
            (Copy-Item -LiteralPath $path -Destination $folder -Force -PassThru).FullName
        }
        Compress-Archive -LiteralPath $paths -DestinationPath $zip -Force -CompressionLevel Optimal
        Get-FileHash -LiteralPath $zip -Algorithm SHA256
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
