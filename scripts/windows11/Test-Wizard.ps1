# CI-only UI test for the same package. Scope button invocations to the process
# we start and its direct Inno Setup children. No desktop-wide input or keystrokes.
param([Parameter(Mandatory)][ValidateSet('Install','Uninstall','Cancel')][string]$Mode)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'tonyinuma/holodesk' -or $env:GITHUB_REF -ne 'refs/heads/main' -or
    $env:GITHUB_WORKFLOW -ne 'HoloDesk on Windows 11' -or $env:RUNNER_ARCH -ne 'ARM64') {
    throw 'Disposable Windows 11 runner required'
}
$os = Get-CimInstance -ClassName Win32_OperatingSystem
if ($os.ProductType -ne 1 -or $os.Caption -notmatch 'Windows 11\b') { throw 'Not Windows 11' }
$setup = Join-Path $env:RUNNER_TEMP 'package\HoloDesk-Setup.exe'
$install = Join-Path $env:LOCALAPPDATA 'Programs\HoloDesk'
if ((Get-FileHash -LiteralPath $setup).Hash -ne '76E8A9C6AAE93C7C03D82DEDF1EF510D6F0E8C63D93E1D3A845E44F109B1BA54') {
    throw 'Unexpected original installer'
}
$program = $setup
if ($Mode -eq 'Uninstall') {
    $program = Join-Path $install 'unins000.exe'
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TonyInuma.HoloDesk_is1'
    if ((Get-ItemPropertyValue -LiteralPath $key -Name UninstallString).Trim('"') -ne $program -or
        (Get-FileHash -LiteralPath "$install\HoloDesk.exe").Hash -ne '00AB7AB01908CB2AB4A43C0B2DA664549DC097562B77C81EAFC3D0264E75F6CC') {
        throw 'Unexpected installed product'
    }
} elseif (Test-Path -LiteralPath $install) { throw 'Expected a clean VM' }

Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$desktop = [System.Windows.Automation.AutomationElement]::RootElement
$pidField = [System.Windows.Automation.AutomationElement]::ProcessIdProperty
$invoke = [System.Windows.Automation.InvokePattern]::Pattern
$steps = @()
$lastState = ''
$clock = [Diagnostics.Stopwatch]::StartNew()
# The setup loader creates a separate wizard. Only the isolated VM displays it.
$loader = Start-Process -FilePath $program -ArgumentList '/NORESTART' -PassThru -WindowStyle Hidden
while (!$loader.HasExited -and $clock.Elapsed.TotalSeconds -lt 45) {
    Start-Sleep -Milliseconds 400
    $owners = @($loader.Id)
    $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $($loader.Id)"
    foreach ($child in $children) {
        if ($child.Name -match '^(HoloDesk-Setup|unins\d+)\.(tmp|exe)$') {
            $owners += [int]$child.ProcessId
        }
    }
    $done = $false
    foreach ($id in $owners) {
        $matchOwner = [System.Windows.Automation.PropertyCondition]::new($pidField, [int]$id)
        foreach ($win in $desktop.FindAll('Children', $matchOwner)) {
            try {
                $name = $win.Current.Name
                if ($name -notmatch 'HoloDesk' -or !$win.Current.IsEnabled) { continue }
                $controls = $win.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)
                $names = @($controls | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
                $state = "$name | " + ($names -join ' / ')
                if ($state -ne $lastState) {
                    Write-Host ("Wizard $Mode | " + $state.Substring(0, [Math]::Min($state.Length, 420)))
                    $lastState = $state
                }
                foreach ($control in $controls) {
                    if (!$control.Current.IsEnabled -or $control.Current.IsOffscreen) { continue }
                    $label = ($control.Current.Name -replace '[&<>]', '').Trim()
                    $next = switch -Regex ($label) {
                        '^Siguiente$' { 'Next' }
                        '^Instalar$' { 'Install' }
                        '^Finalizar$' { 'Finish' }
                        '^Cancelar$' { 'Cancel' }
                        '^(Si|S\u00ed|Yes)$' { 'Yes' }
                        '^(Aceptar|OK)$' { 'OK' }
                    }
                    if (!$next) { continue }
                    $allowed = switch ($Mode) {
                        'Install' { $next -in @('Next','Install','Finish') }
                        'Cancel' { if (!$steps.Count) { $next -eq 'Cancel' } else { $next -eq 'Yes' } }
                        'Uninstall' { if (!$steps.Count) { $next -eq 'Yes' } else { $next -eq 'OK' } }
                    }
                    if (!$allowed -or $steps.Count -ge 6) { continue }
                    $pattern = $null
                    if (!$control.TryGetCurrentPattern($invoke, [ref]$pattern)) { continue }
                    $pattern.Invoke()
                    $steps += $next
                    Write-Host "Wizard $Mode invoked $next"
                    $done = $true
                    break
                }
            } catch [System.Windows.Automation.ElementNotAvailableException] {
                continue
            }
            if ($done) { break }
        }
        if ($done) { break }
    }
}
if (!$loader.HasExited) { throw "Wizard timeout in $Mode. Steps: $steps" }
if ($Mode -eq 'Cancel') {
    if ($loader.ExitCode -eq 0 -or $steps -notcontains 'Cancel') { throw 'Wizard did not cancel' }
} elseif ($loader.ExitCode -ne 0) { throw "Unexpected $Mode exit: $($loader.ExitCode)" }
if ($Mode -eq 'Install' -and ($steps -notcontains 'Install' -or $steps -notcontains 'Finish')) { throw 'Missing install confirmation' }
if ($Mode -eq 'Uninstall' -and $steps -notcontains 'Yes') { throw 'Missing uninstall confirmation' }
"Wizard $Mode | $($steps -join ' > ') | exit $($loader.ExitCode)" | Add-Content -LiteralPath (Join-Path $env:RUNNER_TEMP 'windows11-test.txt') -Encoding UTF8
