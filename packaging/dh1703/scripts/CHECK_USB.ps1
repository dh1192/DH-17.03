param([ValidateRange(15,600)][int]$Seconds=60)
$ErrorActionPreference = 'Stop'
# Read-only diagnostic. No driver, USB controller, firmware, power or sound changes.
$pattern='VID_33C3&PID_7792'
$start=Get-Date
$report=Join-Path $env:TEMP ('DuyHai_USB_'+$start.ToString('yyyyMMdd-HHmmss')+'.txt')
function Say([string]$line) { Write-Host $line; Add-Content -LiteralPath $report -Value $line -Encoding UTF8 }
Say "MAJESTY 33C3:7792 - read-only presence check - $Seconds seconds"
Say 'Keep the screen connected. Note whether the repeated beep occurs while this runs.'
$last=''; $changes=0; $count=0; $errors=0
while ((Get-Date) -lt $start.AddSeconds($Seconds)) {
    try {
        $devices=@(Get-PnpDevice -PresentOnly -ErrorAction Stop | Where-Object { $_.InstanceId -match $pattern })
        $names=@($devices | ForEach-Object { "$($_.Status) $($_.FriendlyName)" } | Sort-Object)
        $state=if($devices.Count){"PRESENT $($names -join '; ')"}else{'ABSENT'}
        if($state -ne $last){ if($last){$changes++}; Say "$(Get-Date -Format 'HH:mm:ss.fff') $state"; $last=$state }
        $count++
    } catch { $errors++; Say "PnP query failed: $($_.Exception.Message)" }
    Start-Sleep -Milliseconds 1500
}
Say "SAMPLES=$count STATE_TRANSITIONS=$changes QUERY_ERRORS=$errors"
foreach($log in @('System','Microsoft-Windows-Kernel-PnP/Configuration')){
    try {
        $events=@(Get-WinEvent -FilterHashtable @{LogName=$log;StartTime=$start.AddMinutes(-5)} -ErrorAction Stop | Where-Object { $_.ProviderName -match 'PnP|USB' -and $_.Message -match $pattern })
        foreach($e in $events){ Say "EVENT $($e.TimeCreated.ToString('HH:mm:ss')) $($e.ProviderName) ID=$($e.Id)" }
    } catch { Say "Event log unavailable or no matching events: $log" }
}
Say 'Transitions while plugged in suggest USB re-enumeration. No transitions do not exclude a brief reset or a hardware beep.'
Say "REPORT=$report"
