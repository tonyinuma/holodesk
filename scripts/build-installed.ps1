# Build only. This script never launches HoloDesk or Setup.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
    $exe = if ($cargo) { $cargo.Source } else { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
    & $exe rustc --locked --release --features installed --bin holodesk -- -C target-feature=+crt-static
    if ($LASTEXITCODE) { throw 'Could not compile HoloDesk' }
    $null = New-Item -ItemType Directory -Path target\package -Force
    Copy-Item -LiteralPath 'target\release\holodesk.exe' -Destination 'target\package\HoloDesk.exe' -Force
    Get-FileHash -LiteralPath 'target\package\HoloDesk.exe' -Algorithm SHA256 | Format-List
} finally {
    Pop-Location
}
