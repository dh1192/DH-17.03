#ifndef SourceDir
  #error SourceDir required
#endif
#ifndef PrereqDir
  #error PrereqDir required
#endif
#ifndef OutputDir
  #error OutputDir required
#endif
[Setup]
AppId={{E76E20CE-C293-44D4-9EB5-FDB0CAD6FF21}
AppName=DH 17.03
AppVersion=0.1.0
AppVerName=DH 17.03
AppPublisher=DH 17.03
DefaultDirName={localappdata}\Programs\DuyHaiAIMonitor
DisableDirPage=yes
UsePreviousAppDir=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=DH_17.03_Setup
SetupIconFile={#SourceDir}\DuyHaiAIMonitor.ico
UninstallDisplayIcon={app}\DuyHaiAIMonitor.exe
UninstallDisplayName=DH 17.03
Compression=lzma2
SolidCompression=yes
DiskSpanning=no
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
LicenseFile={#SourceDir}\LICENSE
[Tasks]
Name: sensors; Description: "Install hardware sensor service & signed PawnIO driver (recommended, requires admin approval)"
Name: desktopicon; Description: "Create a desktop shortcut"
[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#SourceDir}\default-config.toml"; DestDir: "{userappdata}\DuyHaiAIMonitor"; DestName: "config.toml"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "{#PrereqDir}\*"; DestDir: "{tmp}\prereqs"; Flags: ignoreversion deleteafterinstall
[Icons]
Name: "{userprograms}\DH 17.03"; Filename: "{app}\DuyHaiAIMonitor.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\DH 17.03"; Filename: "{app}\DuyHaiAIMonitor.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\INSTALL_PREREQS.ps1"" -AppDir ""{app}"" -PrereqDir ""{tmp}\prereqs"" -IncludeSensors"; StatusMsg: "Checking and installing required runtimes & sensor drivers..."; Flags: runhidden waituntilterminated; Tasks: sensors
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\INSTALL_PREREQS.ps1"" -AppDir ""{app}"" -PrereqDir ""{tmp}\prereqs"""; StatusMsg: "Checking and installing required runtimes..."; Flags: runhidden waituntilterminated; Tasks: not sensors
Filename: "{app}\libre-panel.exe"; Parameters: "autostart enable"; StatusMsg: "Configuring automatic startup with Windows..."; Flags: runhidden waituntilterminated; AfterInstall: EnsureAutostartEnabled
Filename: "{app}\DuyHaiAIMonitor.exe"; Description: "Open DH 17.03"; Flags: nowait postinstall skipifsilent
[UninstallRun]
Filename: "{app}\libre-panel.exe"; Parameters: "quit"; Flags: runhidden waituntilterminated; RunOnceId: "DHQuit"
Filename: "{app}\libre-panel.exe"; Parameters: "autostart disable"; Flags: runhidden waituntilterminated; RunOnceId: "DHAutostart"
[Code]
procedure EnsureAutostartEnabled;
var
  RunVal: String;
  ApprovedVal: AnsiString;
  Code: Integer;
  HasTask: Boolean;
begin
  HasTask := Exec('schtasks.exe', '/Query /TN "Duy Hai AI Monitor"', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if (not HasTask) and ((not RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Duy Hai AI Monitor', RunVal)) or (RunVal = '')) then
    RegWriteStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Duy Hai AI Monitor', ExpandConstant('"{app}\DuyHaiAIMonitor.exe" tray --background'));
  if RegQueryBinaryValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'Duy Hai AI Monitor', ApprovedVal) then begin
    if (Length(ApprovedVal) = 0) or (Ord(ApprovedVal[1]) <> $02) then
      RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'Duy Hai AI Monitor');
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Duy Hai AI Monitor');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  OldRun: String;
begin
  Result := '';
  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Libre Panel', OldRun) and (OldRun <> '') then begin
    Result := 'Disable the old Libre Panel startup entry before installing DH 17.03.';
    exit;
  end;
  if FileExists(ExpandConstant('{app}\libre-panel.exe')) then
    Exec(ExpandConstant('{app}\libre-panel.exe'), 'quit', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code);
end;
