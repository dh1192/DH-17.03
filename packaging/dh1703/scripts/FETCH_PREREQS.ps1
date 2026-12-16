param(
    [Parameter(Mandatory)][string]$DestDir,
    [string]$CacheDir = (Join-Path $env:LOCALAPPDATA 'DH1703PrereqCache')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

function Test-MicrosoftPeInstaller {
    param([string]$FilePath, [long]$MinBytes)
    if (!(Test-Path -LiteralPath $FilePath -PathType Leaf)) { return $false }
    $info = Get-Item -LiteralPath $FilePath
    if ($info.Length -lt $MinBytes) { return $false }
    $stream = [IO.File]::OpenRead($FilePath)
    try {
        if ($stream.ReadByte() -ne 0x4D -or $stream.ReadByte() -ne 0x5A) { return $false }
    } finally {
        $stream.Dispose()
    }
    $sig = Get-AuthenticodeSignature -LiteralPath $FilePath
    if ($sig.Status -ne 'Valid') { return $false }
    if (!$sig.SignerCertificate -or $sig.SignerCertificate.Subject -notmatch 'Microsoft') { return $false }
    return $true
}

function Get-VerifiedPrerequisite {
    param(
        [string]$Name,
        [string]$Url,
        [long]$MinBytes,
        [string]$CacheDir,
        [string]$DestDir
    )
    $cached = Join-Path $CacheDir $Name
    if (Test-MicrosoftPeInstaller -FilePath $cached -MinBytes $MinBytes) {
        Write-Host "PREREQ_CACHE_HIT $Name"
    } else {
        if (Test-Path -LiteralPath $cached) { Remove-Item -LiteralPath $cached -Force }
        $tmp = Join-Path $CacheDir ($Name + '.download.' + [Guid]::NewGuid().ToString('N'))
        try {
            Write-Host "FETCHING_PREREQ $Name from $Url"
            $curl = Get-Command curl.exe -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($curl) {
                & $curl.Source --fail --location --retry 3 --output $tmp $Url
                if ($LASTEXITCODE -ne 0) { throw "curl.exe failed ($LASTEXITCODE) for $Name" }
            } else {
                Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $tmp
            }
            if (!(Test-MicrosoftPeInstaller -FilePath $tmp -MinBytes $MinBytes)) {
                throw "Downloaded $Name failed PE/Microsoft Authenticode verification."
            }
            Move-Item -LiteralPath $tmp -Destination $cached -Force
        } finally {
            if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue }
        }
        Write-Host "PREREQ_DOWNLOADED_VERIFIED $Name"
    }

    $dest = Join-Path $DestDir $Name
    Copy-Item -LiteralPath $cached -Destination $dest -Force
    $srcHash = (Get-FileHash -LiteralPath $cached -Algorithm SHA256).Hash
    $dstHash = (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash
    if ($srcHash -ne $dstHash) {
        throw "Copy checksum mismatch for $Name"
    }
    if (!(Test-MicrosoftPeInstaller -FilePath $dest -MinBytes $MinBytes)) {
        throw "Staged $Name failed final verification."
    }
}

New-Item -ItemType Directory -Path $CacheDir -Force | Out-Null
New-Item -ItemType Directory -Path $DestDir -Force | Out-Null

$items = @(
    @{ Name = 'vc_redist.x64.exe'; Url = 'https://aka.ms/vs/17/release/vc_redist.x64.exe'; MinBytes = 10485760L },
    @{ Name = 'MicrosoftEdgeWebview2Setup.exe'; Url = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'; MinBytes = 512000L },
    @{ Name = 'ndp48-web.exe'; Url = 'https://go.microsoft.com/fwlink/?LinkId=2085155'; MinBytes = 512000L }
)

foreach ($item in $items) {
    Get-VerifiedPrerequisite -Name $item.Name -Url $item.Url -MinBytes $item.MinBytes -CacheDir $CacheDir -DestDir $DestDir
}

Write-Host 'FETCH_PREREQS_PASS'
