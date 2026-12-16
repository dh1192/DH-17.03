#Requires -RunAsAdministrator
<#
.SYNOPSIS
    Provisions isolated standard Windows worker accounts (Slots 2+) and shared read-only agy.exe for DH 17.03.
.DESCRIPTION
    Creates hidden standard local users (dh_agy_slotN), places a read-only copy of agy.exe in
    %ProgramData%\DH1703\agy-bin\agy.exe, and writes DPAPI/staged worker credentials for the invoking user.
    Does not access or store Google OAuth tokens.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$TargetSid,

    [Parameter(Mandatory = $true)]
    [string]$OutDir,

    [Parameter(Mandatory = $true)]
    [string]$AgySourcePath,

    [string]$Slots = "2,3,4,5"
)

$ErrorActionPreference = "Stop"

$errPath = if ($OutDir -and [System.IO.Path]::IsPathRooted($OutDir) -and $OutDir -notmatch '[\x00-\x1f"]') {
    Join-Path $OutDir "setup.error.txt"
} else {
    ""
}
if ($errPath -and (Test-Path -LiteralPath $errPath)) {
    Remove-Item -LiteralPath $errPath -Force -ErrorAction SilentlyContinue
}

try {

if ($TargetSid -notmatch '^S-1-\d+(?:-\d+)+$') {
    throw "Invalid TargetSid format."
}
if (-not [System.IO.Path]::IsPathRooted($OutDir) -or $OutDir -match '[\x00-\x1f"]') {
    throw "Invalid OutDir path."
}
if (-not [System.IO.Path]::IsPathRooted($AgySourcePath) -or -not (Test-Path -LiteralPath $AgySourcePath -PathType Leaf)) {
    throw "AgySourcePath does not exist."
}
if ([System.IO.Path]::GetExtension($AgySourcePath) -ine '.exe') {
    throw "AgySourcePath must be an .exe binary."
}
if ($Slots -notmatch '^(?:|\d+(?:,\d+)*)$') {
    throw "Invalid Slots format."
}
$slotList = @()
if ($Slots -ne "") {
    $seenSlots = @{}
    foreach ($part in ($Slots -split ',')) {
        $num = [int]$part
        if ($num -lt 2 -or $num -gt 255) {
            throw "Slot number must be between 2 and 255: $num"
        }
        if (-not $seenSlots.ContainsKey($num)) {
            $seenSlots[$num] = $true
            $slotList += $num
        }
    }
}

function New-WorkerPassword {
    $upper = "ABCDEFGHJKLMNPQRSTUVWXYZ"
    $lower = "abcdefghijkmnopqrstuvwxyz"
    $digits = "23456789"
    $sym = "!@#%^-_+="
    $all = $upper + $lower + $digits + $sym
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try {
        $bytes = New-Object byte[] 40
        $rng.GetBytes($bytes)
        $chars = New-Object char[] 32
        $chars[0] = $upper[$bytes[0] % $upper.Length]
        $chars[1] = $lower[$bytes[1] % $lower.Length]
        $chars[2] = $digits[$bytes[2] % $digits.Length]
        $chars[3] = $sym[$bytes[3] % $sym.Length]
        for ($i = 4; $i -lt 32; $i++) {
            $chars[$i] = $all[$bytes[$i] % $all.Length]
        }
        # Fisher-Yates shuffle
        for ($i = 31; $i -gt 0; $i--) {
            $j = $bytes[$i + 8] % ($i + 1)
            $tmp = $chars[$i]
            $chars[$i] = $chars[$j]
            $chars[$j] = $tmp
        }
        return -join $chars
    }
    finally {
        $rng.Dispose()
    }
}

function Write-AtomicUtf8([string]$Path, [string]$Text) {
    $parent = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    $tmp = Join-Path $parent ("." + [System.IO.Path]::GetFileName($Path) + "." + [Guid]::NewGuid().ToString("N") + ".tmp")
    [System.IO.File]::WriteAllText($tmp, $Text, (New-Object System.Text.UTF8Encoding($false)))
    Move-Item -LiteralPath $tmp -Destination $Path -Force
}

$binDir = Join-Path $env:ProgramData "DH1703\agy-bin"
New-Item -ItemType Directory -Path $binDir -Force | Out-Null
$destExe = Join-Path $binDir "agy.exe"
$needCopy = $true
if (Test-Path -LiteralPath $destExe -PathType Leaf) {
    $srcInfo = Get-Item -LiteralPath $AgySourcePath
    $dstInfo = Get-Item -LiteralPath $destExe
    if ($srcInfo.Length -eq $dstInfo.Length -and $srcInfo.LastWriteTimeUtc -eq $dstInfo.LastWriteTimeUtc) {
        $needCopy = $false
    }
}
if ($needCopy) {
    Copy-Item -LiteralPath $AgySourcePath -Destination $destExe -Force
}

$icacls = Join-Path $env:SystemRoot "System32\icacls.exe"
& $icacls $binDir /inheritance:r /grant "*S-1-5-18:(OI)(CI)F" /grant "*S-1-5-32-544:(OI)(CI)F" /grant "*S-1-5-32-545:(OI)(CI)RX" | Out-Null
if ($LASTEXITCODE -ne 0) {
    throw "Failed setting read-only ACL on $binDir"
}

$regUserList = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList"
if (-not (Test-Path -LiteralPath $regUserList)) {
    New-Item -Path $regUserList -Force | Out-Null
}

$usersGroup = (Get-LocalGroup -SID "S-1-5-32-545").Name
$adminsGroup = (Get-LocalGroup -SID "S-1-5-32-544").Name
$workers = [ordered]@{}

foreach ($slot in $slotList) {
    $uname = "dh_agy_slot$slot"
    $plain = New-WorkerPassword
    $sec = ConvertTo-SecureString -String $plain -AsPlainText -Force
    $existing = Get-LocalUser -Name $uname -ErrorAction SilentlyContinue
    if ($null -eq $existing) {
        New-LocalUser -Name $uname -Password $sec -FullName "DH 17.03 AGY Worker $slot" -Description "DH 17.03 Antigravity slot $slot" -PasswordNeverExpires -UserMayNotChangePassword | Out-Null
    } else {
        Set-LocalUser -Name $uname -Password $sec -PasswordNeverExpires $true
        Enable-LocalUser -Name $uname -ErrorAction SilentlyContinue
    }
    try {
        Add-LocalGroupMember -Group $usersGroup -Member $uname -ErrorAction SilentlyContinue
    } catch {}
    try {
        Remove-LocalGroupMember -Group $adminsGroup -Member $uname -ErrorAction SilentlyContinue
    } catch {}

    New-ItemProperty -Path $regUserList -Name $uname -Value 0 -PropertyType DWord -Force | Out-Null
    $workers["$slot"] = @{
        username = $uname
        password = $plain
    }
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
if ($workers.Count -gt 0) {
    $payloadJson = @{ workers = $workers } | ConvertTo-Json -Depth 4 -Compress
    $stagingPath = Join-Path $OutDir "workers.staging.json"
    Write-AtomicUtf8 -Path $stagingPath -Text $payloadJson
    & $icacls $stagingPath /inheritance:r /grant "*${TargetSid}:(F)" /grant "*S-1-5-18:(F)" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Remove-Item -LiteralPath $stagingPath -Force -ErrorAction SilentlyContinue
        throw "Failed securing staging credentials for $TargetSid"
    }
}

if ($errPath -and (Test-Path -LiteralPath $errPath)) {
    Remove-Item -LiteralPath $errPath -Force -ErrorAction SilentlyContinue
}
Write-Output "DH1703_AGY_SLOTS_SETUP_PASS"

} catch {
    $msg = ($_.Exception.Message -replace '[\r\n\t\x00-\x1f]+', ' ').Trim()
    if ($msg.Length -gt 400) {
        $msg = $msg.Substring(0, 400)
    }
    if ($errPath) {
        try {
            $parent = Split-Path -Parent $errPath
            if (-not (Test-Path -LiteralPath $parent)) {
                New-Item -ItemType Directory -Path $parent -Force | Out-Null
            }
            [System.IO.File]::WriteAllText($errPath, $msg, (New-Object System.Text.UTF8Encoding($false)))
        } catch {}
    }
    Write-Error $msg
    exit 1
}
