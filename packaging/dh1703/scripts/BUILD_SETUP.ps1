param(
 [string]$AppDir = (Join-Path $env:LOCALAPPDATA 'Programs\DuyHaiAIMonitor'),
 [string]$OutputDir = (Join-Path $env:USERPROFILE 'Downloads\DH_17.03_Release'),
 [string]$InnoCompiler,
 [switch]$IncludePersonalTheme,
 [switch]$SkipInstalledDataCheck
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
function Run([string]$exe,[string[]]$argv) { & $exe @argv; if ($LASTEXITCODE -ne 0) { throw "Failed ($LASTEXITCODE): $exe $($argv -join ' ')" } }
function Sha([string]$p) { (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash }
function Need([string]$p) { if (!(Test-Path -LiteralPath $p -PathType Leaf)) { throw "Missing file: $p" } }
function CopySafeTree([string]$from,[string]$to) {
 if (!(Test-Path -LiteralPath $from -PathType Container)) { throw "Missing directory: $from" }
 if ((Get-Item -LiteralPath $from -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point not allowed: $from" }
 New-Item -ItemType Directory -Path $to -Force | Out-Null
 foreach ($entry in Get-ChildItem -LiteralPath $from -Force) {
  if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point not allowed: $($entry.FullName)" }
  if ($entry.Name -match '^(\.git|\.env.*|config\.toml|auth\.json|credentials\.json|logs|cache|portable\.txt)$') { continue }
  $dst=Join-Path $to $entry.Name
  if ($entry.PSIsContainer) { CopySafeTree $entry.FullName $dst }
  else { Copy-Item -LiteralPath $entry.FullName -Destination $dst; if ((Sha $entry.FullName) -ne (Sha $dst)) { throw "Copy mismatch: $dst" } }
 }
}
function Find-Inno {
 if ($InnoCompiler) { Need $InnoCompiler; return (Resolve-Path -LiteralPath $InnoCompiler).Path }
 $cmd=Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -First 1
 if ($cmd) { return $cmd.Source }
 foreach ($base in @(${env:ProgramFiles(x86)},$env:ProgramFiles,(Join-Path $env:LOCALAPPDATA 'Programs'))) {
  if (!$base) { continue }
  foreach ($ver in @('Inno Setup 7','Inno Setup 6')) {
   $p=Join-Path $base "$ver\ISCC.exe"
   if (Test-Path -LiteralPath $p -PathType Leaf) { return $p }
  }
 }
 throw 'Install Inno Setup 6 or 7 first (official: https://jrsoftware.org/inno-setup/downloads). No build or install was performed.'
}
$testVars=@('LIBRE_PANEL_HOME','LIBRE_PANEL_DATA','LP_LIBFREETYPE','LP_LIBJPEG','LP_LIBWEBP','LP_LIBWEBPDEMUX','LP_LIBWEBPMUX')
$saved=@{}; $work=$null
try {
 if (![Environment]::Is64BitOperatingSystem) { throw 'Windows x64 required' }
 $iscc=Find-Inno
 $AppDir=(Resolve-Path -LiteralPath $AppDir).Path
 $bins=@('DuyHaiAIMonitor.exe','libre-panel.exe','libre-panel-tray.exe','libre-panel-window.exe')
 $dlls=@('freetype.dll','jpeg62.dll','libwebp.dll','libwebpdemux.dll','libwebpmux.dll')
 foreach ($name in ($bins+$dlls+@('tools\ffmpeg.exe','sensors\libre-panel-sensors.exe','sensors\lhm\LibreHardwareMonitorLib.dll','DuyHaiAIMonitor.ico'))) { Need (Join-Path $AppDir $name) }
 $manifest=ConvertFrom-Json -InputObject (Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\manifests\runtime-data-manifest.json') -Raw)
 if (!$SkipInstalledDataCheck) { foreach ($e in $manifest) { $p=Join-Path (Join-Path $AppDir 'share\libre-panel') ([string]$e.path); Need $p; if ((Sha $p) -ne [string]$e.sha256) { throw "Installed data differs from archived Video Fix source: $($e.path). Use BUILD_FROM_SOURCE.ps1 to build the archived version, or review local modifications before packaging." } } }
 $work=Join-Path $env:LOCALAPPDATA ('DH1703Release\'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
 $stage=Join-Path $work 'app'; $prereqs=Join-Path $work 'prereqs'; $fixture=Join-Path $work 'fixture'; $media=Join-Path $fixture 'assets'; $check=Join-Path $work 'preview-settings'
 foreach ($d in @($stage,$prereqs,$media,$check,$OutputDir)) { New-Item -ItemType Directory -Path $d -Force | Out-Null }
 $OutputDir=(Resolve-Path -LiteralPath $OutputDir).Path
 foreach ($name in ($bins+$dlls+@('DuyHaiAIMonitor.ico'))) { $p=Join-Path $AppDir $name; Copy-Item -LiteralPath $p -Destination $stage; if ((Sha $p) -ne (Sha (Join-Path $stage $name))) { throw "Binary copy failed: $name" } }
 # Additional native DLLs (only those installed with this application).
 Get-ChildItem -LiteralPath $AppDir -Filter '*.dll' -File | Where-Object {$_.Name -notin $dlls} | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $stage }
 foreach ($name in @('share\libre-panel','sensors','tools')) { CopySafeTree (Join-Path $AppDir $name) (Join-Path $stage $name) }
 $installerDir=Join-Path $PSScriptRoot '..\installer'
 foreach ($name in @('LICENSE','NOTICE.md','default-config.toml','SOURCE_RELEASE.txt')) { Copy-Item -LiteralPath (Join-Path $installerDir $name) -Destination $stage }
 foreach ($name in @('INSTALL_PREREQS.ps1','ENABLE_SENSORS.ps1','CHECK_USB.ps1')) { Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $stage }
 $scriptsOut=Join-Path $stage 'scripts'; New-Item -ItemType Directory -Path $scriptsOut -Force | Out-Null
 foreach ($name in @('SETUP_AGY_SLOTS.ps1','REMOVE_AGY_SLOTS.ps1')) { $srcScript=Join-Path $PSScriptRoot $name; Need $srcScript; Copy-Item -LiteralPath $srcScript -Destination $scriptsOut -Force }
 foreach ($f in Get-ChildItem -LiteralPath $AppDir -File | Where-Object {$_.Name -match '^(RUST-LICENSES|LICENSES|THIRD-PARTY|THIRD_PARTY).*\.txt$'}) { Copy-Item -LiteralPath $f.FullName -Destination $stage -Force }
 # Personal theme only, not user configuration, logs, accounts, keys or CLI directories.
 if ($IncludePersonalTheme) {
  $root=Join-Path $env:APPDATA 'DuyHaiAIMonitor\themes'
  if (!(Test-Path -LiteralPath $root -PathType Container)) { throw 'No personal theme folder found. Remove -IncludePersonalTheme to build standard installer.' }
  $matches=@(Get-ChildItem -LiteralPath $root -Directory | Where-Object { $j=Join-Path $_.FullName 'theme.json'; (Test-Path -LiteralPath $j -PathType Leaf) -and ((ConvertFrom-Json -InputObject (Get-Content -LiteralPath $j -Raw)).name -eq 'HUY BAO') })
  if ($matches.Count -ne 1) { throw "Expected one HUY BAO personal theme, found $($matches.Count). No personal installer produced." }
  $t=$matches[0]; $dest=Join-Path $stage 'share\libre-panel\themes\dh1703-huy-bao-personal'
  if (Test-Path -LiteralPath $dest) { throw 'Personal theme destination already exists' }
  $ok=@('.json','.png','.jpg','.jpeg','.webp','.gif','.mp4','.webm','.mov','.m4v','.mkv','.svg','.bmp','.ttf','.otf')
  foreach ($f in Get-ChildItem -LiteralPath $t.FullName -File -Recurse -Force) { if ($f.Extension.ToLowerInvariant() -notin $ok) { throw "Unexpected file in theme, review before export: $($f.Name)" } }
  CopySafeTree $t.FullName $dest
  $cfg=Join-Path $stage 'default-config.toml'; $cfgText=[IO.File]::ReadAllText($cfg).Replace('theme = "duyhai-majesty-1920x462"','theme = "dh1703-huy-bao-personal"'); [IO.File]::WriteAllText($cfg,$cfgText,(New-Object Text.UTF8Encoding($false)))
  Write-Host 'PERSONAL_THEME_INCLUDED (review asset rights before sharing)'
 }
 foreach ($name in $testVars) { $saved[$name]=[Environment]::GetEnvironmentVariable($name,'Process'); [Environment]::SetEnvironmentVariable($name,$null,'Process') }
 $env:LIBRE_PANEL_HOME=$check
 Copy-Item -LiteralPath (Join-Path $stage 'default-config.toml') -Destination (Join-Path $check 'config.toml')
 $ff=Join-Path $stage 'tools\ffmpeg.exe'; $cli=Join-Path $stage 'libre-panel.exe'
 Run $ff @('-v','error','-nostdin','-y','-f','lavfi','-i','color=c=red:s=64x32:r=5:d=1','-f','lavfi','-i','color=c=blue:s=64x32:r=5:d=1','-filter_complex','[0:v][1:v]concat=n=2:v=1:a=0[v]','-map','[v]','-an','-c:v','libx264','-pix_fmt','yuv420p',(Join-Path $media 'test.mp4'))
 $j='{"format":"libre-panel-theme/1","name":"DH 17.03 package gate","display":{"width":1920,"height":462},"background":{"color":"#000000","image":"assets/test.mp4","motion":{"fit":"cover","speed":1,"fps":5}},"widgets":[{"id":"foreground","type":"rect","x":0,"y":0,"w":120,"h":120,"color":"#00ff00"}]}'
 [IO.File]::WriteAllText((Join-Path $fixture 'theme.json'),$j,(New-Object Text.UTF8Encoding($false)))
 $py=Get-Command py.exe -ErrorAction SilentlyContinue; if ($py) { $pyExe=$py.Source; $pyArgs=@('-3') } else { $py=Get-Command python.exe -ErrorAction Stop; $pyExe=$py.Source; $pyArgs=@() }
 $png=Join-Path $work 'video-cli.png'; Run $cli @('preview',$fixture,'-o',$png); Run $pyExe ($pyArgs+@((Join-Path $PSScriptRoot 'build_helpers.py'),'check-frame',$ff,$png))
 $png=Join-Path $work 'video-windowed.png'; $argsLine='preview "'+$fixture+'" -o "'+$png+'"'; $proc=Start-Process -FilePath (Join-Path $stage 'DuyHaiAIMonitor.exe') -ArgumentList $argsLine -WorkingDirectory $stage -Wait -PassThru
 if ($proc.ExitCode -ne 0) { throw 'Windowed EXE preview failed' }
 Run $pyExe ($pyArgs+@((Join-Path $PSScriptRoot 'build_helpers.py'),'check-frame',$ff,$png))
 Write-Host 'DH_PACKAGE_MP4_PASS (static frame; motion/hardware not tested)'
 if ($IncludePersonalTheme) { Run $cli @('preview','dh1703-huy-bao-personal','-o',(Join-Path $work 'personal-theme.png')) }
 # Preserve exact package file checksums. No absolute user path is included.
 $records=@(Get-ChildItem -LiteralPath $stage -File -Recurse | Sort-Object FullName | ForEach-Object { [PSCustomObject]@{path=$_.FullName.Substring($stage.Length+1).Replace('\','/');bytes=$_.Length;sha256=(Sha $_.FullName)} })
 $records | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $stage 'package-sha256.json') -Encoding UTF8
 Run 'powershell.exe' @('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'FETCH_PREREQS.ps1'),'-DestDir',$prereqs)
 foreach ($req in @('vc_redist.x64.exe','MicrosoftEdgeWebview2Setup.exe','ndp48-web.exe')) { Need (Join-Path $prereqs $req) }
 $out=Join-Path $OutputDir 'DH_17.03_Setup.exe'
 if (Test-Path -LiteralPath $out) { $old=Join-Path $OutputDir ('DH_17.03_Setup.previous.'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff')+'.exe'); Move-Item -LiteralPath $out -Destination $old }
 Run $iscc @('/Qp',('/DSourceDir='+$stage),('/DPrereqDir='+$prereqs),('/DOutputDir='+$OutputDir),(Join-Path $installerDir 'DH1703.iss'))
 Need $out
 $stream=[IO.File]::OpenRead($out); try { if ($stream.ReadByte() -ne 77 -or $stream.ReadByte() -ne 90) { throw 'Setup is not a Windows executable' } } finally { $stream.Dispose() }
 $digest=Sha $out; [IO.File]::WriteAllText(($out+'.sha256'),($digest+'  DH_17.03_Setup.exe'+[Environment]::NewLine))
 Write-Host "SETUP_EXE=$out"; Write-Host "SHA256=$digest"; Write-Host 'DH1703_SINGLE_INSTALLER_PASS (installer built; fresh installation still requires testing)' -ForegroundColor Green
} catch { Write-Host "DH1703_PACKAGE_FAILED: $($_.Exception.Message)" -ForegroundColor Red; Write-Host $_.InvocationInfo.PositionMessage; Write-Host $_.ScriptStackTrace; exit 1 }
finally { foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable([string]$name,$saved[$name],'Process') } }
