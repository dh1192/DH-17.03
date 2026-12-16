param(
    [string]$Root = (Join-Path $env:USERPROFILE 'Downloads\AI_Monitor_LibrePanel_v0.1_Starter\AI_Monitor_LibrePanel_Starter\source\libre-panel')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Run-Checked {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Native command failed ($LASTEXITCODE): $Program" }
}
function Assert-X64PE {
    param([string]$File)
    $s = [IO.File]::OpenRead($File)
    $r = New-Object IO.BinaryReader($s)
    try {
        if ($r.ReadUInt16() -ne 0x5A4D) { throw "Invalid PE: $File" }
        $s.Position = 0x3C
        $offset = $r.ReadUInt32()
        $s.Position = $offset
        if ($r.ReadUInt32() -ne 0x4550 -or $r.ReadUInt16() -ne 0x8664) { throw "Expected x64 PE: $File" }
    } finally { $r.Dispose(); $s.Dispose() }
}

try {
    $Root = (Resolve-Path -LiteralPath $Root).Path
    $bin = Join-Path $Root 'rust\target\release'
    $exe = Join-Path $bin 'libre-panel.exe'
    $data = Join-Path $Root 'data'
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Built application not found. Complete the Stage 3A build first.' }
    foreach ($d in @('themes','fonts')) {
        if (!(Test-Path -LiteralPath (Join-Path $data $d) -PathType Container)) { throw "Data directory missing: $d" }
    }
    Assert-X64PE $exe
    $running = @(Get-Process -Name 'libre-panel','libre-panel-window','libre-panel-tray','LibrePanel' -ErrorAction SilentlyContinue)
    if ($running.Count -gt 0) { throw 'Quit all Libre Panel windows and tray instances, then run this script again.' }

    $cmake = Get-Command cmake.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    $cmakePath = if ($cmake) { $cmake.Source } else { $null }
    if (!$cmakePath) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
        if (Test-Path -LiteralPath $vswhere) {
            $found = @(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe')
            if ($found.Count -gt 0 -and (Test-Path -LiteralPath $found[0])) { $cmakePath = $found[0] }
        }
    }
    if (!$cmakePath) { throw 'CMake not found. In Visual Studio Installer, check Desktop development with C++ and C++ CMake tools for Windows.' }
    if (!(Get-Command tar.exe -ErrorAction SilentlyContinue)) { throw 'Windows tar.exe is unavailable.' }
    Run-Checked $cmakePath @('--version')

    $work = Join-Path $env:LOCALAPPDATA ('AI_Monitor_Runtime_Build\' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $src = Join-Path $work 'sources'
    $out = Join-Path $work 'dlls'
    $backup = Join-Path $work 'backup'
    $preview = Join-Path $work 'previews'
    foreach ($d in @($src,$out,$backup,$preview)) { New-Item -ItemType Directory -Path $d -Force | Out-Null }
    Write-Host "WORK=$work"
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $nasmDir = Join-Path $env:ProgramFiles 'NASM'
    if (Test-Path -LiteralPath (Join-Path $nasmDir 'nasm.exe')) { $env:PATH = "$nasmDir;$env:PATH" }
    $jpegOpts = @('-DENABLE_STATIC=OFF','-DWITH_TURBOJPEG=OFF')
    if (Get-Command nasm.exe -ErrorAction SilentlyContinue) { $jpegOpts += '-DREQUIRE_SIMD=ON' }
    else {
        $jpegOpts += @('-DWITH_SIMD=OFF','-DREQUIRE_SIMD=OFF')
        Write-Host 'NASM not found: JPEG will be built without SIMD. No system tools will be installed.' -ForegroundColor Yellow
    }
    # Sources, digests and CMake options from the pinned source's CI and build_libs.py.
    $libs = @(
        @{ Key='freetype'; Folder='freetype-2.14.3'; Url='https://download.savannah.gnu.org/releases/freetype/freetype-2.14.3.tar.gz'; Hash='e61b31ab26358b946e767ed7eb7f4bb2e507da1cfefeb7a8861ace7fd5c899a1'; Options=@('-DBUILD_SHARED_LIBS=ON','-DFT_DISABLE_ZLIB=ON','-DFT_DISABLE_BZIP2=ON','-DFT_DISABLE_PNG=ON','-DFT_DISABLE_HARFBUZZ=ON','-DFT_DISABLE_BROTLI=ON') },
        @{ Key='jpeg'; Folder='libjpeg-turbo-3.2.0'; Url='https://github.com/libjpeg-turbo/libjpeg-turbo/releases/download/3.2.0/libjpeg-turbo-3.2.0.tar.gz'; Hash='6f30092cef9fb839779646608f4ee14ae3cbac989c47fa05e841b0841f09878e'; Options=$jpegOpts },
        @{ Key='webp'; Folder='libwebp-1.6.0'; Url='https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.6.0.tar.gz'; Hash='e4ab7009bf0629fd11982d4c2aa83964cf244cffba7347ecd39019a9e38c4564'; Options=@('-DBUILD_SHARED_LIBS=ON','-DWEBP_BUILD_ANIM_UTILS=OFF','-DWEBP_BUILD_CWEBP=OFF','-DWEBP_BUILD_DWEBP=OFF','-DWEBP_BUILD_GIF2WEBP=OFF','-DWEBP_BUILD_IMG2WEBP=OFF','-DWEBP_BUILD_VWEBP=OFF','-DWEBP_BUILD_WEBPINFO=OFF','-DWEBP_BUILD_WEBPMUX=OFF','-DWEBP_BUILD_EXTRAS=OFF') }
    )
    foreach ($lib in $libs) {
        Write-Host "BUILDING $($lib.Folder)" -ForegroundColor Cyan
        $archive = Join-Path $work ($lib.Key + '.tar.gz')
        $curl = Get-Command curl.exe -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($curl) { Run-Checked $curl.Source @('--fail','--location','--retry','3','--output',$archive,$lib.Url) }
        else { Invoke-WebRequest -UseBasicParsing -Uri $lib.Url -OutFile $archive }
        if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $lib.Hash) { throw "Source SHA256 mismatch: $($lib.Folder). Nothing installed." }
        Run-Checked 'tar.exe' @('-xzf',$archive,'-C',$src)
        $sourceDir = Join-Path $src $lib.Folder
        $buildDir = Join-Path $work ('build-' + $lib.Key)
        if (!(Test-Path -LiteralPath (Join-Path $sourceDir 'CMakeLists.txt'))) { throw "Invalid source tree: $sourceDir" }
        $configureArgs = @('-S',$sourceDir,'-B',$buildDir,'-A','x64') + $lib.Options
        Run-Checked $cmakePath $configureArgs
        Run-Checked $cmakePath @('--build',$buildDir,'--config','Release','--parallel')
        $built = @(Get-ChildItem -LiteralPath (Join-Path $buildDir 'Release') -Filter '*.dll' -File)
        if (!$built.Count) { throw "No DLLs produced: $($lib.Key)" }
        foreach ($dll in $built) {
            Assert-X64PE $dll.FullName
            Copy-Item -LiteralPath $dll.FullName -Destination (Join-Path $out $dll.Name) -Force
        }
    }
    $required = @('freetype.dll','jpeg62.dll','libwebp.dll','libwebpdemux.dll','libwebpmux.dll')
    foreach ($name in $required) { if (!(Test-Path -LiteralPath (Join-Path $out $name))) { throw "Missing expected DLL: $name. Nothing installed." } }
    $newDlls = @(Get-ChildItem -LiteralPath $out -Filter '*.dll' -File)
    $manifest = @()
    foreach ($dll in $newDlls) {
        $target = Join-Path $bin $dll.Name
        $existed = Test-Path -LiteralPath $target -PathType Leaf
        if ($existed) { Copy-Item -LiteralPath $target -Destination (Join-Path $backup $dll.Name) -Force }
        $manifest += [PSCustomObject]@{ Name=$dll.Name; Existed=$existed; SHA256=(Get-FileHash -LiteralPath $dll.FullName -Algorithm SHA256).Hash }
    }
    $manifest | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $work 'dll-manifest.json') -Encoding UTF8
    $attempted = @()
    try {
        foreach ($dll in $newDlls) {
            $attempted += $dll.Name
            $target = Join-Path $bin $dll.Name
            Copy-Item -LiteralPath $dll.FullName -Destination $target -Force
            if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $dll.FullName -Algorithm SHA256).Hash) { throw "Copy verification failed: $target" }
        }
    } catch {
        foreach ($name in $attempted) {
            $target = Join-Path $bin $name
            $saved = Join-Path $backup $name
            if (Test-Path -LiteralPath $saved) { Copy-Item -LiteralPath $saved -Destination $target -Force }
            elseif (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Force }
        }
        throw
    }
    Write-Host 'NATIVE_DLL_INSTALL_PASS' -ForegroundColor Green
    $env:LIBRE_PANEL_HOME = Join-Path $env:LOCALAPPDATA 'DuyHaiAIMonitorBuildPreview'
    $env:LIBRE_PANEL_DATA = $data
    foreach ($var in @('LP_LIBFREETYPE','LP_LIBJPEG','LP_LIBWEBP','LP_LIBWEBPDEMUX','LP_LIBWEBPMUX')) { Remove-Item -LiteralPath "Env:\$var" -ErrorAction SilentlyContinue }
    foreach ($theme in @('libre-default','ai-monitor-chanh-huy-bao','duyhai-majesty-1920x462')) {
        $png = Join-Path $preview ($theme + '.png')
        Run-Checked $exe @('preview',$theme,'-o',$png)
        if (!(Test-Path -LiteralPath $png -PathType Leaf) -or (Get-Item -LiteralPath $png).Length -lt 24) { throw "PNG not created: $theme" }
        $bytes = [IO.File]::ReadAllBytes($png)
        if ([BitConverter]::ToString($bytes,0,8) -ne '89-50-4E-47-0D-0A-1A-0A') { throw "Invalid PNG: $png" }
        Write-Host "PREVIEW_PASS $theme $png" -ForegroundColor Green
    }
    Write-Host 'RUNTIME_RENDER_GATE_PASS. Demo previews only; hardware and live AI still pending.' -ForegroundColor Green
    Write-Host "BACKUP=$backup"
    exit 0
} catch {
    Write-Host "RUNTIME_REPAIR_FAILED: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
