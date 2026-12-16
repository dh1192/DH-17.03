param([string]$OutputDir = (Join-Path $env:USERPROFILE 'Downloads\DH_17.03_Release'),[string]$InnoCompiler,[switch]$IncludePersonalTheme)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
function Run([string]$exe,[string[]]$argv) { & $exe @argv; if ($LASTEXITCODE -ne 0) { throw "Failed ($LASTEXITCODE): $exe $($argv -join ' ')" } }
function Need([string]$p) { if (!(Test-Path -LiteralPath $p -PathType Leaf)) { throw "Missing file: $p" } }
function CopyContents([string]$src,[string]$dst) { New-Item -ItemType Directory -Path $dst -Force | Out-Null; Get-ChildItem -LiteralPath $src -Force | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $dst -Recurse -Force } }
$vars=@('LIBRE_PANEL_HOME','LIBRE_PANEL_DATA','LP_LIBFREETYPE','LP_LIBJPEG','LP_LIBWEBP','LP_LIBWEBPDEMUX','LP_LIBWEBPMUX','CARGO_TARGET_DIR'); $saved=@{}
try {
 $root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..')).Path
 foreach ($v in $vars) { $saved[$v]=[Environment]::GetEnvironmentVariable($v,'Process'); [Environment]::SetEnvironmentVariable($v,$null,'Process') }
 $manifest=ConvertFrom-Json -InputObject (Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\manifests\source-overlay-final.json') -Raw)
 foreach ($e in $manifest) { $f=Join-Path $root ([string]$e.path); Need $f; if ((Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash -ne [string]$e.sha256) { throw "Snapshot source changed: $($e.path). Review and update the release manifest intentionally before a new release." } }
 if (@(Get-Process -Name 'DuyHaiAIMonitor','libre-panel','LibrePanel','libre-panel-window','libre-panel-tray' -ErrorAction SilentlyContinue).Count) { throw 'Quit DH 17.03 from the tray before a clean source build.' }
 foreach ($exe in @('cargo.exe','rustc.exe','dotnet.exe','tar.exe')) { if (!(Get-Command $exe -ErrorAction SilentlyContinue)) { throw "Missing build tool: $exe" } }
 if ((& rustc.exe -vV | Select-String '^host:').Line -ne 'host: x86_64-pc-windows-msvc') { throw 'Rust Windows x64 MSVC host required' }
 $py=Get-Command py.exe -ErrorAction SilentlyContinue; if ($py) { $pyExe=$py.Source; $pyArgs=@('-3') } else { $py=Get-Command python.exe -ErrorAction Stop; $pyExe=$py.Source; $pyArgs=@() }
 Run $pyExe ($pyArgs+@('-c','import sys; assert sys.version_info >= (3,10)'))
 $work=Join-Path $env:LOCALAPPDATA ('DH1703SourceBuild\'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff')); $dist=Join-Path $work 'app'; $deps=Join-Path $work 'deps'; $cache=Join-Path $work 'cache'
 foreach ($d in @($work,$dist,$deps,$cache)) { New-Item -ItemType Directory -Path $d -Force | Out-Null }
 Write-Host "BUILD_WORK=$work"
 Push-Location (Join-Path $root 'rust')
 try { Run 'cargo.exe' @('test','--locked','-p','lp-services','-p','libre-panel','-p','lp-theme','-p','lp-render'); Run 'cargo.exe' @('build','--locked','--release','-p','libre-panel','-p','libre-panel-desktop','--bins') } finally { Pop-Location }
 Run 'powershell.exe' @('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'BUILD_NATIVE_DLLS.ps1'),'-Root',$root)
 $bin=Join-Path $root 'rust\target\release'
 foreach ($n in @('DuyHaiAIMonitor.exe','libre-panel.exe','libre-panel-window.exe','libre-panel-tray.exe','freetype.dll','jpeg62.dll','libwebp.dll','libwebpdemux.dll','libwebpmux.dll')) { Need (Join-Path $bin $n); Copy-Item -LiteralPath (Join-Path $bin $n) -Destination $dist -Force }
 Get-ChildItem -LiteralPath $bin -Filter '*.dll' -File | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $dist -Force }
 CopyContents (Join-Path $root 'data') (Join-Path $dist 'share\libre-panel')
 Copy-Item -LiteralPath (Join-Path $root 'packaging\icons\libre-panel.ico') -Destination (Join-Path $dist 'DuyHaiAIMonitor.ico')
 Run $pyExe ($pyArgs+@((Join-Path $PSScriptRoot 'build_helpers.py'),'fetch-sensors',$root,$deps))
 $lhm=Join-Path $deps 'lhm-libs'; $hostOut=Join-Path $dist 'sensors'
 Run 'dotnet.exe' @('build',(Join-Path $root 'sensorhost\LibrePanel.Sensors.csproj'),'-c','Release','-o',$hostOut,'-p:RestoreLockedMode=true',('-p:LhmLibs='+$lhm),'-p:InformationalVersion=DH17.03-sensors','-p:FileVersion=0.1.0.0')
 $tools=Join-Path $dist 'tools'; Run $pyExe ($pyArgs+@((Join-Path $PSScriptRoot 'build_helpers.py'),'fetch-video',$root,$tools,$cache))
 $pawn=Join-Path $deps 'pawnio'; Copy-Item -LiteralPath (Join-Path $pawn 'PawnIO_setup.exe') -Destination $tools; CopyContents (Join-Path $pawn 'licenses') (Join-Path $tools 'licenses'); Copy-Item -LiteralPath (Join-Path $pawn 'SOURCES.txt') -Destination (Join-Path $tools 'PawnIO-SOURCES.txt')
 # Copy the exact dependency license report generated from Cargo's resolved graph.
 Run $pyExe ($pyArgs+@((Join-Path $root 'packaging\rust_licenses.py'),'--target','x86_64-pc-windows-msvc','-o',(Join-Path $dist 'RUST-LICENSES.txt')))
 Write-Host 'DH1703_SOURCE_BUILD_PASS'
 $a=@('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'BUILD_SETUP.ps1'),'-AppDir',$dist,'-OutputDir',$OutputDir)
 if ($InnoCompiler) { $a+=@('-InnoCompiler',$InnoCompiler) }; if ($IncludePersonalTheme) { $a+='-IncludePersonalTheme' }
 Run 'powershell.exe' $a
} catch { Write-Host "DH1703_SOURCE_BUILD_FAILED: $($_.Exception.Message)" -ForegroundColor Red; Write-Host $_.InvocationInfo.PositionMessage; exit 1 }
finally { foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable([string]$name,$saved[$name],'Process') } }
