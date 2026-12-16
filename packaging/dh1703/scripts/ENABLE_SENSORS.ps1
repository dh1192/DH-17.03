param([switch]$EnablePawnIO)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
try {
    $cli=Join-Path $PSScriptRoot 'libre-panel.exe'
    if (!(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'sensors\libre-panel-sensors.exe') -PathType Leaf)) { throw 'Sensor host is not installed. Complete the application update first.' }
    if (@(Get-Process -Name 'LibreHardwareMonitor' -ErrorAction SilentlyContinue).Count -gt 0) { throw 'Exit standalone LibreHardwareMonitor first to avoid simultaneous hardware polling.' }
    # Do not overwrite a different product's service or modify its registration.
    $existing=Get-CimInstance Win32_Service -Filter "Name='LibrePanelSensors'"
    if ($existing) {
        $pf=[Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles)
        $expected=Join-Path $pf 'Libre Panel\sensors\libre-panel-sensors.exe'
        $actual=([string]$existing.PathName).Trim().Trim('"')
        if ($actual -ine $expected) { throw "Existing LibrePanelSensors uses a different executable: $actual. No service change made." }
    }
    if ($EnablePawnIO) {
        $driver=Join-Path $PSScriptRoot 'tools\PawnIO_setup.exe'
        if (!(Test-Path -LiteralPath $driver -PathType Leaf) -or (Get-FileHash -LiteralPath $driver -Algorithm SHA256).Hash -ne '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032') { throw 'Official pinned PawnIO installer is missing or changed.' }
        $sig=Get-AuthenticodeSignature -LiteralPath $driver
        if ($sig.Status -ne 'Valid') { throw "PawnIO installer signature could not be verified: $($sig.Status). No driver installed." }
    }
    $arg='system-setup --service'
    if ($EnablePawnIO) { $arg+=' --pawnio' }
    if (!$existing -or $EnablePawnIO -or $existing.State -ne 'Running') {
        Write-Host "Requesting UAC for: $arg. Application and AI CLI remain non-elevated."
        $p=Start-Process -FilePath $cli -ArgumentList $arg -Verb RunAs -Wait -PassThru
        if ($p.ExitCode -ne 0) { throw "Sensor setup exit code $($p.ExitCode)" }
    } else { Write-Host 'Reusing existing running LibrePanelSensors service.' }
    $service=Get-CimInstance Win32_Service -Filter "Name='LibrePanelSensors'"
    if (!$service -or $service.State -ne 'Running' -or $service.StartMode -ne 'Auto') { throw 'Sensor service is not running with automatic startup.' }
    & $cli sensors --check-service
    if ($LASTEXITCODE -ne 0) { throw 'Sensor service has not returned readings. Check setup or driver; no rebuild is required.' }
    Write-Host 'DH_SENSOR_SERVICE_PASS (service returned readings; individual sensor availability is not guaranteed)'
    Write-Host 'Settings > Sensors > Advanced > LibreHardwareMonitor: choose Sensor service, then restart DH 17.03.'
    exit 0
} catch { Write-Host "DH_SENSOR_SERVICE_PENDING: $($_.Exception.Message)" -ForegroundColor Yellow; exit 1 }
