# Package the installed build. Never execute either application here.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Compiler,
    [switch]$Rebuild,
    [switch]$TestUpgrade
)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if ($Rebuild) { & ./scripts/build-installed.ps1 }
    $source = (Resolve-Path -LiteralPath 'target\package\HoloDesk.exe').Path
    $compilerPath = (Resolve-Path -LiteralPath $Compiler).Path
    $version = (Select-String -LiteralPath 'Cargo.toml' -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
    if (!$version) { throw 'Invalid package version' }
    if ($TestUpgrade) {
        # Same payload, older package metadata. This is only a migration fixture.
        & $compilerPath /Qp '/DAppVersion=0.5.99' "/O$(Split-Path -Parent $source)" '/FHoloDesk-UpgradeFixture' 'installer\HoloDesk.iss'
        if ($LASTEXITCODE) { throw 'Upgrade fixture failed' }
    }
    & $compilerPath /Qp "/DAppVersion=$version" 'installer\HoloDesk.iss'
    if ($LASTEXITCODE) { throw 'Setup compilation failed' }
    $path = (Resolve-Path -LiteralPath 'dist\HoloDesk-Setup.exe').Path
    $digest = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    "$digest  HoloDesk-Setup.exe" | Set-Content -LiteralPath "$path.sha256" -Encoding ascii
    Write-Output "HoloDesk $version SHA256 $digest"
    Write-Output "Payload SHA256 $((Get-FileHash -LiteralPath $source).Hash)"
} finally {
    Pop-Location
}
