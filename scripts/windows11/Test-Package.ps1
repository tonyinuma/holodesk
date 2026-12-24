# Run only on the disposable client VM. Do not install anything on a developer PC.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows' -or $env:GITHUB_REPOSITORY -ne 'tonyinuma/holodesk' -or
    $env:GITHUB_REF -ne 'refs/heads/main' -or $env:RUNNER_ARCH -ne 'ARM64' -or
    $env:GITHUB_WORKFLOW -ne 'HoloDesk on Windows 11') { throw 'Disposable Windows 11 runner required' }
$os = Get-CimInstance -ClassName Win32_OperatingSystem
$arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture
$platform = "$($os.Caption) | $($os.Version) | ProductType $($os.ProductType) | $arch"
Write-Output $platform
if ($os.ProductType -ne 1 -or [int]$os.BuildNumber -lt 22000 -or $os.Caption -notmatch 'Windows 11\b' -or
    $arch -ne 'Arm64') { throw 'Unexpected OS. Refusing to run the package.' }
$setup = Join-Path $env:RUNNER_TEMP 'package\HoloDesk-Setup.exe'
$expected = '76E8A9C6AAE93C7C03D82DEDF1EF510D6F0E8C63D93E1D3A845E44F109B1BA54'
$payload = '00AB7AB01908CB2AB4A43C0B2DA664549DC097562B77C81EAFC3D0264E75F6CC'
if ((Get-FileHash -LiteralPath $setup).Hash -ne $expected) { throw 'Unrecognized installer' }
$report = Join-Path $env:RUNNER_TEMP 'windows11-test.txt'
@("HoloDesk 0.6.0 | $platform", "Run $env:GITHUB_RUN_ID | $env:GITHUB_SHA", "Setup SHA256 $expected", "Payload SHA256 $payload") |
    Set-Content -LiteralPath $report -Encoding utf8
$root = Join-Path $env:LOCALAPPDATA 'Programs\HoloDesk'
$binary = Join-Path $root 'HoloDesk.exe'
$uninstall = Join-Path $root 'unins000.exe'
$data = Join-Path $env:APPDATA 'HoloDesk'
$config = Join-Path $data 'config.toml'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'HoloDesk.lnk'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$sub = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TonyInuma.HoloDesk_is1'
$key = "HKCU:\$sub"
$systemKeys = @("HKLM:\$sub", "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\TonyInuma.HoloDesk_is1")
function Confirm-Check([bool]$Condition, [string]$Description) {
    if (!$Condition) { throw "FAIL $Description" }
    "PASS $Description" | Tee-Object -FilePath $report -Append
}
function Get-StartupValue {
    if (Test-Path -LiteralPath $run) { (Get-Item -LiteralPath $run).GetValue('HoloDesk') }
}
function Get-UnrelatedSettings {
    # Compare in memory. Never put Windows settings, user paths or other app names in reports.
    $entries = foreach ($name in @($run, 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run',
        'HKCU:\Environment', 'HKCU:\Control Panel\Desktop', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced')) {
        if (Test-Path -LiteralPath $name) {
            $item = Get-Item -LiteralPath $name
            foreach ($field in ($item.GetValueNames() | Sort-Object)) {
                if ($name -eq $run -and $field -eq 'HoloDesk') { continue }
                @($name, $field, $item.GetValueKind($field), $item.GetValue($field, $null, 'DoNotExpandEnvironmentNames')) | ConvertTo-Json -Compress
            }
        }
    }
    $entries -join [Environment]::NewLine
}
function Invoke-Lifecycle([string]$File, [string]$Options = '', [switch]$Reject) {
    if ($File -eq $setup) {
        if ((Get-FileHash -LiteralPath $File).Hash -ne $expected) { throw 'Installer changed' }
    } elseif ($File -ne $uninstall -or (Get-ItemPropertyValue -LiteralPath $key -Name UninstallString).Trim('"') -ne $File) {
        throw 'Unexpected uninstall command'
    }
    $p = Start-Process -FilePath $File -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $Options" -WindowStyle Hidden -PassThru
    if (!$p.WaitForExit(45000)) { throw 'Installation test timed out' }
    if (($p.ExitCode -eq 0) -eq [bool]$Reject) { throw "Unexpected package exit code $($p.ExitCode)" }
}
function Confirm-Installed {
    Confirm-Check ((Get-FileHash -LiteralPath $binary).Hash -eq $payload) 'Installed x64 executable matches the original SHA256'
    $info = Get-ItemProperty -LiteralPath $key
    Confirm-Check ($info.DisplayName -eq 'HoloDesk' -and $info.DisplayVersion -eq '0.6.0' -and
        $info.InstallLocation.TrimEnd('\') -eq $root -and $info.UninstallString.Trim('"') -eq $uninstall -and
        (Test-Path -LiteralPath $uninstall)) 'Per-user program, version, uninstall command and location verified'
    $count = @(Get-ChildItem -LiteralPath (Split-Path -Parent $key) | Where-Object { $_.GetValue('DisplayName') -eq 'HoloDesk' }).Count
    Confirm-Check ($count -eq 1 -and !(Test-Path -LiteralPath $systemKeys[0]) -and !(Test-Path -LiteralPath $systemKeys[1])) 'Single registration in HKCU only'
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    Confirm-Check ($shortcut.TargetPath -eq $binary -and !$shortcut.Arguments) 'Start menu shortcut points to the installed program'
    Confirm-Check (!(Get-Process -Name HoloDesk -ErrorAction SilentlyContinue)) 'Setup did not launch the application'
}
function Confirm-Removed {
    for ($i = 0; $i -lt 80 -and (Test-Path -LiteralPath $uninstall); $i++) { Start-Sleep -Milliseconds 100 }
    foreach ($entry in (@($key, $binary, $uninstall, "$root\unins000.dat", $link) + $systemKeys)) {
        if (Test-Path -LiteralPath $entry) { throw "Unexpected leftover: $(Split-Path -Leaf $entry)" }
    }
    Confirm-Check (!(Get-Process -Name HoloDesk -ErrorAction SilentlyContinue)) 'Files, uninstall registration and shortcut removed, no resident process'
    Confirm-Check ((Get-UnrelatedSettings) -ceq $baseline) 'Other startup values, user environment, desktop and Explorer settings unchanged'
}
foreach ($path in (@($root, $data, $link, $key) + $systemKeys)) {
    if (Test-Path -LiteralPath $path) { throw 'Test VM is not clean' }
}
if ($null -ne (Get-StartupValue) -or (Get-Process -Name HoloDesk -ErrorAction SilentlyContinue)) { throw 'Existing HoloDesk installation' }
$baseline = Get-UnrelatedSettings
Confirm-Check ($true) 'Windows 11 client, clean profile and original installer verified before launch'
Invoke-Lifecycle $setup
Confirm-Installed
Confirm-Check ($null -eq (Get-StartupValue) -and !(Test-Path -LiteralPath $data)) 'No startup or preferences by default'
Invoke-Lifecycle $uninstall
Confirm-Removed
Confirm-Check (!(Test-Path -LiteralPath $root) -and !(Test-Path -LiteralPath $data) -and $null -eq (Get-StartupValue)) 'Clean default uninstall'

Invoke-Lifecycle $setup '/TASKS="startup"'
Confirm-Installed
Confirm-Check ((Get-StartupValue) -ceq ('"' + $binary + '"')) 'Explicit startup uses the installed executable'
$null = New-Item -ItemType Directory -Path $data
@'
# HoloDesk preferences v1
shortcut = "F10"
[appearance]
opacity = 60
sharpness = 45
glass = true
'@ | Set-Content -LiteralPath $config -Encoding utf8NoBOM
$preferences = (Get-FileHash -LiteralPath $config).Hash
Invoke-Lifecycle $setup '/TASKS="!startup"'
Confirm-Installed
Confirm-Check ($null -eq (Get-StartupValue)) 'Opt-out on reinstall removed the startup value'
$busy = [Threading.Mutex]::new($false, 'Local\HoloDesk.Installed.Tray')
try {
    Invoke-Lifecycle $uninstall -Reject
    Confirm-Check ((Get-FileHash -LiteralPath $binary).Hash -eq $payload -and (Test-Path -LiteralPath $key)) 'Busy-instance lock blocked removal'
} finally { $busy.Dispose() }
Invoke-Lifecycle $uninstall
Confirm-Removed
Confirm-Check ((Get-FileHash -LiteralPath $config).Hash -eq $preferences) 'Preferences kept by default'

Invoke-Lifecycle $setup '/TASKS="startup"'
Confirm-Installed
$sentinel = Join-Path $root 'unrelated.txt'
'private fixture' | Set-Content -LiteralPath $sentinel
Invoke-Lifecycle $uninstall '/PURGEPREFERENCES=1'
Confirm-Removed
Confirm-Check (!(Test-Path -LiteralPath $data) -and $null -eq (Get-StartupValue)) 'Explicit preference removal and startup cleanup'
Confirm-Check ((Get-Content -LiteralPath $sentinel) -eq 'private fixture' -and @(Get-ChildItem -LiteralPath $root -Force).Count -eq 1) 'Only the unrelated file was retained'
Remove-Item -LiteralPath $sentinel
[IO.Directory]::Delete($root)

# Test the native wizard in its own process on the disposable VM.
function Invoke-DialogTest([string]$Mode) {
    & "$PSScriptRoot\Test-Wizard.ps1" -Mode $Mode
}
Invoke-DialogTest Cancel
Confirm-Removed
Confirm-Check (!(Test-Path -LiteralPath $root) -and $null -eq (Get-StartupValue)) 'Wizard cancellation left no installation'
Invoke-DialogTest Install
Confirm-Installed
Confirm-Check ($null -eq (Get-StartupValue)) 'Wizard defaults left startup disabled'
Invoke-DialogTest Uninstall
Confirm-Removed
Confirm-Check (!(Get-Process -Name 'HoloDesk-Setup','HoloDesk-Setup.tmp','unins000','_unins.tmp' -ErrorAction SilentlyContinue)) 'All wizard and uninstall helper processes exited without forced cleanup'
Confirm-Check (!(Test-Path -LiteralPath $root) -and !(Test-Path -LiteralPath $data) -and $null -eq (Get-StartupValue)) 'Interactive uninstall left no program, preferences or startup entry'
