# Builds the portable edition only. Never installs HoloDesk.
$ErrorActionPreference = 'Stop'
$previousPath = $env:Path
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    if (-not (Get-Command cargo.exe -ErrorAction SilentlyContinue)) {
        $env:Path = "$env:USERPROFILE\.cargo\bin;" + $env:Path
    }
    cargo.exe test --release --locked -j 2
    if ($LASTEXITCODE -ne 0) { throw "Unit tests failed." }
    # Link the MSVC runtime into the EXE so the portable build needs no VC redistributable.
    cargo.exe rustc --release --locked --bin holodesk --no-default-features -j 2 -- -C target-feature=+crt-static
    if ($LASTEXITCODE -ne 0) { throw "Portable build failed." }
    $binary = (Resolve-Path -LiteralPath 'target\release\holodesk.exe').Path
    $test = Start-Process -FilePath $binary -ArgumentList '--self-test' -WindowStyle Hidden -PassThru
    if (-not $test.WaitForExit(30000)) {
        $test.Kill()
        throw "Hidden self-test timed out."
    }
    if ($test.ExitCode -ne 0) { throw "DX12 self-test failed ($($test.ExitCode))." }
    $null = New-Item -ItemType Directory -Path 'dist' -Force
    $destination = 'dist\HoloDesk-Compact-Portable.exe'
    Copy-Item -LiteralPath $binary -Destination $destination -Force
    $digest = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash
    $filename = Split-Path -Path $destination -Leaf
    Set-Content -LiteralPath "$destination.sha256" -Value "$digest  $filename" -Encoding ascii
    Get-Item -LiteralPath $destination | Select-Object FullName,Length
    Write-Output "SHA256 $digest"
} finally {
    $env:Path = $previousPath
    Pop-Location
}
