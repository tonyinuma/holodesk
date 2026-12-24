# Destructive lifecycle tests are restricted to a clean hosted Windows VM.
# Never run a setup program or write to the registry on a developer's PC.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows' -or $env:GITHUB_REPOSITORY -ne 'tonyinuma/holodesk' -or
    $env:GITHUB_REF -ne 'refs/heads/main' -or $env:USERNAME -ne 'runneradmin') {
    throw 'This test requires the disposable GitHub-hosted Windows runner for tonyinuma/holodesk.'
}
$root = Join-Path $env:LOCALAPPDATA 'Programs\HoloDesk'
$binary = Join-Path $root 'HoloDesk.exe'
$uninstall = Join-Path $root 'unins000.exe'
$data = Join-Path $env:APPDATA 'HoloDesk'
$config = Join-Path $data 'config.toml'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'HoloDesk.lnk'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$sub = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TonyInuma.HoloDesk_is1'
$key = "HKCU:\$sub"
$setup = (Resolve-Path 'dist\HoloDesk-Setup.exe').Path
$fixture = (Resolve-Path 'target\package\HoloDesk-UpgradeFixture.exe').Path
$payload = (Get-FileHash -LiteralPath 'target\package\HoloDesk.exe').Hash
$version = (Select-String -LiteralPath 'Cargo.toml' -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
$report = 'dist\installation-test.txt'
function Confirm-Condition([bool]$Condition, [string]$Description) {
    if (!$Condition) { throw "FAIL $Description" }
    "PASS $Description" | Tee-Object -FilePath $report -Append
}
function Get-Startup {
    if (Test-Path -LiteralPath $run) {
        (Get-Item -LiteralPath $run).GetValue('HoloDesk', $null, 'DoNotExpandEnvironmentNames')
    }
}
function Get-SystemState {
    foreach ($item in @('HKLM:\Software\Microsoft\Windows\CurrentVersion\Run',
                         'HKCU:\Environment', 'HKCU:\Control Panel\Desktop', $run)) {
        if (Test-Path -LiteralPath $item) {
            $reg = Get-Item -LiteralPath $item
            foreach ($n in ($reg.GetValueNames() | Sort-Object)) {
                if ($item -eq $run -and $n -eq 'HoloDesk') { continue }
                "$item\$n=$($reg.GetValue($n, $null, 'DoNotExpandEnvironmentNames'))"
            }
        }
    }
}
function Invoke-Package([string]$File, [string]$Options = '', [switch]$Reject) {
    if ($File -notin @($setup, $fixture, $uninstall)) { throw 'Unexpected package' }
    $log = Join-Path $env:RUNNER_TEMP ("setup-{0}.log" -f [Guid]::NewGuid())
    $arguments = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG=""$log"" $Options"
    $process = Start-Process -FilePath $File -ArgumentList $arguments -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(45000)) { throw 'Package did not finish within 45 seconds' }
    if (($process.ExitCode -eq 0) -eq [bool]$Reject) {
        if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 22 }
        throw "Unexpected exit code $($process.ExitCode) for $(Split-Path -Leaf $File) $Options"
    }
    if ($File -eq $uninstall -and !$Reject) {
        for ($i = 0; $i -lt 50 -and (Test-Path -LiteralPath $uninstall); $i++) { Start-Sleep -Milliseconds 100 }
    }
    if (!$Reject -and $File -ne $uninstall) {
        $record = Get-Item -LiteralPath $key
        Write-Output "Setup $Options | selected=$($record.GetValue('Inno Setup: Selected Tasks')) | startup=$($record.GetValue('HDStartup'))"
        Confirm-Condition ($record.GetValue('HDBinary') -eq $payload -and $record.GetValue('HDStartup') -in @('0','1')) 'Ownership recorded'
    }
}
function Confirm-Installed([string]$Expected) {
    Confirm-Condition ((Get-FileHash -LiteralPath $binary).Hash -eq $payload) 'Installed executable matches the release payload'
    Confirm-Condition ((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -eq $Expected) "Per-user registration $Expected"
    $entries = @(Get-ChildItem -LiteralPath (Split-Path -Parent $key) | Where-Object { $_.GetValue('DisplayName') -eq 'HoloDesk' })
    Confirm-Condition ($entries.Count -eq 1) 'One installed application entry'
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    Confirm-Condition ($shortcut.TargetPath -eq $binary -and !$shortcut.Arguments) 'Start link points only to this install'
    Confirm-Condition ((Test-Path -LiteralPath $uninstall) -and !(Get-Process -Name HoloDesk -ErrorAction SilentlyContinue)) 'Uninstaller exists, application did not launch'
}
function Confirm-Removed {
    foreach ($path in @($key, $binary, $link, $uninstall, "$root\unins000.dat", "HKLM:\$sub", "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\TonyInuma.HoloDesk_is1")) {
        if (Test-Path -LiteralPath $path) { throw "Leftover item $path" }
    }
    Confirm-Condition (!(Get-Process -Name HoloDesk -ErrorAction SilentlyContinue)) 'Application, uninstall metadata and Start link removed, no resident process'
}
foreach ($item in @($root, $data, $key, $link, "HKLM:\$sub")) {
    if (Test-Path -LiteralPath $item) { throw "Unclean test environment: $item" }
}
if ($null -ne (Get-Startup) -or (Get-Process -Name HoloDesk -ErrorAction SilentlyContinue)) { throw 'Existing application detected' }
$baseline = (Get-SystemState) -join "`n"
$hash = (Get-FileHash -LiteralPath $setup).Hash
"HoloDesk $version | $env:ImageOS $env:ImageVersion | Inno Setup 6.7.4 | $env:GITHUB_SHA" | Set-Content $report
"SHA256 $hash`nPayload $payload" | Add-Content $report
$portable = Join-Path $env:RUNNER_TEMP 'HoloDesk-Portable.exe'
Copy-Item -LiteralPath 'target\package\HoloDesk.exe' -Destination $portable
Invoke-Package $setup
Confirm-Installed $version
Confirm-Condition (($null -eq (Get-Startup)) -and !(Test-Path -LiteralPath $data)) 'Default installation leaves startup and preferences untouched'
Invoke-Package $uninstall
Confirm-Removed
Confirm-Condition (!(Test-Path -LiteralPath $root)) 'Empty installation folder removed'

# An unrelated existing folder and an alternate target must remain untouched.
$null = New-Item -ItemType Directory -Path $root
$foreign = Join-Path $root 'user.txt'
Set-Content -LiteralPath $foreign -Value 'keep'
Invoke-Package $setup -Reject
Confirm-Condition ((Get-Content -LiteralPath $foreign) -eq 'keep' -and !(Test-Path $key)) 'Foreign directory rejected before writing'
Remove-Item -LiteralPath $foreign
Remove-Item -LiteralPath $root
$alternate = Join-Path $env:RUNNER_TEMP 'UnexpectedDirectory'
Invoke-Package $setup "/DIR=""$alternate""" -Reject
Confirm-Condition (!(Test-Path $alternate) -and !(Test-Path $key)) 'Alternate directory rejected'

$junctionTarget = Join-Path $env:RUNNER_TEMP 'HoloDesk-empty-target'
$null = New-Item -ItemType Directory -Path $junctionTarget
$null = New-Item -ItemType Junction -Path $root -Target $junctionTarget
Invoke-Package $setup -Reject
Confirm-Condition (@(Get-ChildItem -LiteralPath $junctionTarget -Force).Count -eq 0 -and !(Test-Path $key)) 'Installation refuses junctions'
if ((Get-Item -LiteralPath $root).LinkType -ne 'Junction') { throw 'Expected a junction' }
[IO.Directory]::Delete($root)
Set-Content -LiteralPath $link -Value 'foreign-link'
Invoke-Package $setup -Reject
Confirm-Condition ((Get-Content -LiteralPath $link) -eq 'foreign-link' -and !(Test-Path $key)) 'Pre-existing unrelated Start link is not overwritten'
Remove-Item -LiteralPath $link

Invoke-Package $fixture '/TASKS="startup"'
Confirm-Installed '0.5.99'
Confirm-Condition ((Get-Startup) -ceq ('"' + $binary + '"')) 'Optional per-user startup points to the quoted installed path'
Set-Content -LiteralPath $foreign -Value 'keep'
$null = New-Item -ItemType Directory -Path $data
@'
# HoloDesk preferences v1
shortcut = "F10"
[appearance]
opacity = 65
sharpness = 50
glass = true
'@ | Set-Content -LiteralPath $config -Encoding utf8NoBOM
$prefHash = (Get-FileHash -LiteralPath $config).Hash
Invoke-Package $setup '/TASKS="startup"'
Confirm-Installed $version
Confirm-Condition ((Get-Startup) -ceq ('"' + $binary + '"')) 'Startup retained on upgrade'
Invoke-Package $setup '/TASKS="!startup"'
Confirm-Installed $version
Confirm-Condition ($null -eq (Get-Startup)) 'Explicit opt-out removes owned startup on reinstall'

# No keyboard injection, GPU, or interactive desktop required for the busy check.
$busy = [Threading.Mutex]::new($false, 'Local\HoloDesk.Installed.Tray')
try {
    Invoke-Package $setup -Reject
    Invoke-Package $uninstall -Reject
    Confirm-Installed $version
    Confirm-Condition ((Get-FileHash -LiteralPath $config).Hash -eq $prefHash) 'Running-instance mutex cancels both operations safely'
} finally { $busy.Dispose() }
Invoke-Package $uninstall
Confirm-Removed
Confirm-Condition ((Get-FileHash -LiteralPath $config).Hash -eq $prefHash) 'Preferences kept by default through upgrade and removal'
Confirm-Condition ((Get-Content -LiteralPath $foreign) -eq 'keep') 'Unrelated file in application folder preserved'
Remove-Item -LiteralPath $foreign
Remove-Item -LiteralPath $root

Invoke-Package $setup '/TASKS="startup"'
Invoke-Package $uninstall '/PURGEPREFERENCES=1'
Confirm-Removed
Confirm-Condition (!(Test-Path $data) -and $null -eq (Get-Startup)) 'Explicit purge removes owned preferences and owned startup'

Invoke-Package $setup '/TASKS="startup"'
$null = New-Item -ItemType Directory -Path $data
Set-Content -LiteralPath $config -Value 'foreign'
Set-ItemProperty -LiteralPath $run -Name HoloDesk -Value 'unrelated-placeholder'
Invoke-Package $setup '/TASKS="startup"' -Reject
Invoke-Package $uninstall '/PURGEPREFERENCES=1'
Confirm-Removed
Confirm-Condition ((Get-Startup) -eq 'unrelated-placeholder' -and (Get-Content -LiteralPath $config) -eq 'foreign') 'Foreign startup and unrecognized config preserved'
Remove-ItemProperty -LiteralPath $run -Name HoloDesk
Confirm-Condition ((Get-FileHash -LiteralPath $portable).Hash -eq $payload) 'Independent copy outside the installation unchanged'
Confirm-Condition (![Threading.Mutex]::TryOpenExisting('Local\HoloDesk.Installed.Tray', [ref]$busy)) 'No installed instance lock remains'
Confirm-Condition ($baseline -ceq ((Get-SystemState) -join "`n")) 'Other startup values, user environment and desktop settings unchanged'
Confirm-Condition ((Get-FileHash -LiteralPath $setup).Hash -eq $hash) 'Artifact SHA256 matches the tested installer'
