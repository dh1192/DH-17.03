param(
    [Parameter(Mandatory)][string]$AppDir,
    [string]$PrereqDir,
    [switch]$IncludeSensors,
    [switch]$Elevated,
    [string]$UserSid,
    [string]$LogFile = (Join-Path $env:TEMP 'DH1703_prereq_install.log')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Write-Log {
    param([string]$Message)
    $line = "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $Message"
    try {
        Add-Content -LiteralPath $LogFile -Value $line -Encoding UTF8 -ErrorAction SilentlyContinue
    } catch {}
    Write-Host $line
}

function Get-RegValue {
    param([string]$RegPath, [string]$Name)
    if (!(Test-Path -LiteralPath $RegPath)) { return $null }
    try {
        $item = Get-ItemProperty -LiteralPath $RegPath -Name $Name -ErrorAction Stop
        $prop = $item.PSObject.Properties[$Name]
        if ($null -ne $prop) { return $prop.Value }
    } catch {}
    return $null
}

function Test-MicrosoftSignedInstaller {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path) -or !(Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    $sig = Get-AuthenticodeSignature -LiteralPath $Path
    return ($sig.Status -eq 'Valid' -and $sig.SignerCertificate -and $sig.SignerCertificate.Subject -match 'Microsoft')
}

function Test-VcRedistX64 {
    $reg = 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64'
    $installed = Get-RegValue -RegPath $reg -Name 'Installed'
    $major = Get-RegValue -RegPath $reg -Name 'Major'
    $minor = Get-RegValue -RegPath $reg -Name 'Minor'
    if ($installed -ne 1 -or $major -ne 14 -or $minor -lt 30) { return $false }
    $sys32 = Join-Path $env:SystemRoot 'System32'
    if (!(Test-Path -LiteralPath (Join-Path $sys32 'vcruntime140.dll') -PathType Leaf)) { return $false }
    if (!(Test-Path -LiteralPath (Join-Path $sys32 'vcruntime140_1.dll') -PathType Leaf)) { return $false }
    return $true
}

function Test-WebView2 {
    $clientId = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    $paths = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$clientId",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$clientId",
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$clientId"
    )
    foreach ($p in $paths) {
        $pv = [string](Get-RegValue -RegPath $p -Name 'pv')
        if (![string]::IsNullOrWhiteSpace($pv) -and $pv -ne '0.0.0.0') {
            return $true
        }
    }
    return $false
}

function Test-DotNet472 {
    $rel = Get-RegValue -RegPath 'HKLM:\SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full' -Name 'Release'
    return ($null -ne $rel -and [int]$rel -ge 461808)
}

function Test-PawnIoInstalled {
    $paths = @(
        'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO'
    )
    foreach ($p in $paths) {
        $ver = [string](Get-RegValue -RegPath $p -Name 'DisplayVersion')
        if (![string]::IsNullOrWhiteSpace($ver) -and $ver -match '^(\d+)') {
            if ([int]$Matches[1] -ge 2) { return $true }
        }
    }
    return $false
}

function Test-SensorsReady {
    if (!(Test-PawnIoInstalled)) { return $false }
    $service = Get-CimInstance Win32_Service -Filter "Name='LibrePanelSensors'" -ErrorAction SilentlyContinue
    if (!$service) { return $false }
    if ($service.State -ne 'Running' -or $service.StartMode -ne 'Auto') { return $false }
    $pf = [Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles)
    $expected = Join-Path $pf 'Libre Panel\sensors\libre-panel-sensors.exe'
    $actual = ([string]$service.PathName).Trim().Trim('"')
    if ($actual -ine $expected -or !(Test-Path -LiteralPath $expected -PathType Leaf)) { return $false }
    $bundled = Join-Path $AppDir 'sensors\libre-panel-sensors.exe'
    if (!(Test-Path -LiteralPath $bundled -PathType Leaf)) { return $false }
    $hExpected = (Get-FileHash -LiteralPath $expected -Algorithm SHA256).Hash
    $hBundled = (Get-FileHash -LiteralPath $bundled -Algorithm SHA256).Hash
    return ($hExpected -eq $hBundled)
}

function Invoke-ElevatedInstall {
    Write-Log "Running elevated prerequisite installation (AppDir=$AppDir, PrereqDir=$PrereqDir, IncludeSensors=$IncludeSensors, UserSid=$UserSid)"

    if (!(Test-VcRedistX64)) {
        $vcExe = if ($PrereqDir) { Join-Path $PrereqDir 'vc_redist.x64.exe' } else { '' }
        if (Test-MicrosoftSignedInstaller $vcExe) {
            Write-Log 'Installing Microsoft Visual C++ 2015-2022 Redistributable (x64)...'
            $p = Start-Process -FilePath $vcExe -ArgumentList '/install', '/quiet', '/norestart' -Wait -PassThru
            if ($p.ExitCode -in 0, 1638, 3010) {
                Write-Log "VC++ Redistributable x64 exit code=$($p.ExitCode)"
            } else {
                Write-Log "WARNING: VC++ Redistributable x64 returned unexpected exit code=$($p.ExitCode)"
            }
        } else {
            Write-Log "WARNING: vc_redist.x64.exe missing or failed Microsoft Authenticode signature check: $vcExe"
        }
    } else {
        Write-Log 'VC++ 2015-2022 Redistributable (x64) already satisfied.'
    }

    if (!(Test-WebView2)) {
        $wvExe = if ($PrereqDir) { Join-Path $PrereqDir 'MicrosoftEdgeWebview2Setup.exe' } else { '' }
        if (Test-MicrosoftSignedInstaller $wvExe) {
            Write-Log 'Installing Microsoft Edge WebView2 Runtime...'
            $p = Start-Process -FilePath $wvExe -ArgumentList '/silent', '/install' -Wait -PassThru
            Write-Log "WebView2 installer exit code=$($p.ExitCode)"
        } else {
            Write-Log "WARNING: MicrosoftEdgeWebview2Setup.exe missing or failed Microsoft Authenticode signature check: $wvExe"
        }
    } else {
        Write-Log 'Microsoft Edge WebView2 Runtime already satisfied.'
    }

    if (!(Test-DotNet472)) {
        $ndpExe = if ($PrereqDir) { Join-Path $PrereqDir 'ndp48-web.exe' } else { '' }
        if (Test-MicrosoftSignedInstaller $ndpExe) {
            Write-Log 'Installing .NET Framework 4.8...'
            $p = Start-Process -FilePath $ndpExe -ArgumentList '/q', '/norestart' -Wait -PassThru
            Write-Log ".NET Framework 4.8 installer exit code=$($p.ExitCode)"
        } else {
            Write-Log "WARNING: .NET Framework < 4.7.2 and ndp48-web.exe missing or failed signature check: $ndpExe"
        }
    } else {
        Write-Log '.NET Framework 4.7.2+ already satisfied.'
    }

    if ($IncludeSensors) {
        if (Test-SensorsReady) {
            Write-Log 'PawnIO and LibrePanelSensors service already satisfied.'
        } else {
            $skipSensors = $false
            if (@(Get-Process -Name 'LibreHardwareMonitor' -ErrorAction SilentlyContinue).Count -gt 0) {
                Write-Log 'WARNING: Standalone LibreHardwareMonitor is running; skipping sensor service setup.'
                $skipSensors = $true
            }
            $existing = Get-CimInstance Win32_Service -Filter "Name='LibrePanelSensors'" -ErrorAction SilentlyContinue
            if (!$skipSensors -and $existing) {
                $pf = [Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles)
                $expected = Join-Path $pf 'Libre Panel\sensors\libre-panel-sensors.exe'
                $actual = ([string]$existing.PathName).Trim().Trim('"')
                if ($actual -ine $expected) {
                    Write-Log "WARNING: Existing LibrePanelSensors uses a different executable ($actual); leaving service unchanged."
                    $skipSensors = $true
                }
            }
            if (!$skipSensors) {
                $cli = Join-Path $AppDir 'libre-panel.exe'
                $pawnio = Join-Path $AppDir 'tools\PawnIO_setup.exe'
                $args = @('system-setup', '--service')
                $expectedPawnHash = '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032'
                if ((Test-Path -LiteralPath $pawnio -PathType Leaf) -and ((Get-FileHash -LiteralPath $pawnio -Algorithm SHA256).Hash -eq $expectedPawnHash)) {
                    $sig = Get-AuthenticodeSignature -LiteralPath $pawnio
                    if ($sig.Status -eq 'Valid') {
                        $args += '--pawnio'
                    } else {
                        Write-Log "WARNING: PawnIO_setup.exe Authenticode signature invalid ($($sig.Status)); installing sensor service without PawnIO."
                    }
                } else {
                    Write-Log 'WARNING: Pinned PawnIO_setup.exe missing or hash mismatch; installing sensor service without PawnIO.'
                }

                if (Test-Path -LiteralPath $cli -PathType Leaf) {
                    Write-Log "Running libre-panel.exe $($args -join ' ')"
                    $out = & $cli @args 2>&1
                    $rc = $LASTEXITCODE
                    foreach ($line in $out) { Write-Log "  [system-setup] $line" }
                    Write-Log "system-setup exit code=$rc"
                } else {
                    Write-Log "WARNING: libre-panel.exe not found at $cli"
                }
            }
        }
    }
}

try {
    $AppDir = (Resolve-Path -LiteralPath $AppDir).Path
    if ($Elevated) {
        Invoke-ElevatedInstall
        exit 0
    }

    $needVc = !(Test-VcRedistX64)
    $needWv2 = !(Test-WebView2)
    $needNet = !(Test-DotNet472)
    $needSensors = $IncludeSensors -and !(Test-SensorsReady)

    if (!$needVc -and !$needWv2 -and !$needNet -and !$needSensors) {
        Write-Log 'ALL_PREREQS_SATISFIED (no elevation needed)'
        exit 0
    }

    Write-Log "Missing prerequisites: VC=$needVc WebView2=$needWv2 DotNet=$needNet Sensors=$needSensors"
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    $sid = if ($UserSid) { $UserSid } else { [Security.Principal.WindowsIdentity]::GetCurrent().User.Value }

    if ($isAdmin) {
        $UserSid = $sid
        Invoke-ElevatedInstall
        exit 0
    }

    $ps = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $argList = @(
        '-NoProfile',
        '-ExecutionPolicy', 'Bypass',
        '-File', ('"' + $PSCommandPath + '"'),
        '-AppDir', ('"' + $AppDir + '"'),
        '-Elevated',
        '-UserSid', ('"' + $sid + '"'),
        '-LogFile', ('"' + $LogFile + '"')
    )
    if ($PrereqDir) {
        $argList += @('-PrereqDir', ('"' + $PrereqDir + '"'))
    }
    if ($IncludeSensors) {
        $argList += '-IncludeSensors'
    }

    try {
        $proc = Start-Process -FilePath $ps -ArgumentList $argList -Verb RunAs -WindowStyle Hidden -Wait -PassThru
        Write-Log "Elevated prerequisite process exited with code=$($proc.ExitCode)"
    } catch {
        Write-Log "WARNING: UAC prompt cancelled or elevation failed: $($_.Exception.Message)"
    }
    exit 0
} catch {
    Write-Log "WARNING: Prerequisite check encountered an error: $($_.Exception.Message)"
    exit 0
}
