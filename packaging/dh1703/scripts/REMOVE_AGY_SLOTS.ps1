#Requires -RunAsAdministrator
<#
.SYNOPSIS
    Removes isolated standard Windows worker accounts (dh_agy_slot*) and shared agy-bin created by SETUP_AGY_SLOTS.ps1.
#>
[CmdletBinding()]
param(
    [string]$OutDir = ""
)

$ErrorActionPreference = "Continue"

$regUserList = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList"

$workerUsers = Get-LocalUser -Name 'dh_agy_slot*' -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^dh_agy_slot\d+$' }
foreach ($userObj in $workerUsers) {
    $uname = $userObj.Name
    if (Test-Path -LiteralPath $regUserList) {
        Remove-ItemProperty -Path $regUserList -Name $uname -ErrorAction SilentlyContinue
    }
    $sid = $userObj.SID.Value
    try {
        $profile = Get-CimInstance -ClassName Win32_UserProfile -Filter "SID='$sid'" -ErrorAction SilentlyContinue
        if ($null -ne $profile) {
            Remove-CimInstance -InputObject $profile -ErrorAction SilentlyContinue
        }
    } catch {}
    Remove-LocalUser -Name $uname -ErrorAction SilentlyContinue
}

if (Test-Path -LiteralPath $regUserList) {
    $regItem = Get-Item -LiteralPath $regUserList -ErrorAction SilentlyContinue
    if ($null -ne $regItem) {
        foreach ($prop in $regItem.Property) {
            if ($prop -match '^dh_agy_slot\d+$') {
                Remove-ItemProperty -Path $regUserList -Name $prop -ErrorAction SilentlyContinue
            }
        }
    }
}

$binDir = Join-Path $env:ProgramData "DH1703\agy-bin"
if (Test-Path -LiteralPath $binDir) {
    Remove-Item -LiteralPath $binDir -Recurse -Force -ErrorAction SilentlyContinue
}

if ($OutDir -and [System.IO.Path]::IsPathRooted($OutDir)) {
    foreach ($name in @("workers.dpapi", "workers.staging.json")) {
        $p = Join-Path $OutDir $name
        if (Test-Path -LiteralPath $p) {
            Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue
        }
    }
}

Write-Output "DH1703_AGY_SLOTS_REMOVE_PASS"
