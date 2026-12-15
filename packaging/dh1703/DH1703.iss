#ifndef SourceDir
  #error SourceDir required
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
Name: autostart; Description: "Start DH 17.03 in the background when I sign in to Windows"
Name: sensors; Description: "Enable hardware sensor service (administrator approval may be required)"
Name: pawnio; Description: "Install the signed PawnIO hardware driver if needed (optional)"; Flags: unchecked
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked
[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#SourceDir}\default-config.toml"; DestDir: "{userappdata}\DuyHaiAIMonitor"; DestName: "config.toml"; Flags: onlyifdoesntexist uninsneveruninstall
[Icons]
Name: "{userprograms}\DH 17.03"; Filename: "{app}\DuyHaiAIMonitor.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\DH 17.03"; Filename: "{app}\DuyHaiAIMonitor.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[Run]
Filename: "{app}\libre-panel.exe"; Parameters: "autostart enable"; Flags: runhidden waituntilterminated; Tasks: autostart
Filename: "{app}\libre-panel.exe"; Parameters: "autostart disable"; Flags: runhidden waituntilterminated; Tasks: not autostart
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\ENABLE_SENSORS.ps1"""; StatusMsg: "Checking the sensor service..."; Flags: waituntilterminated; Tasks: sensors and not pawnio
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\ENABLE_SENSORS.ps1"" -EnablePawnIO"; StatusMsg: "Setting up the sensor service and PawnIO..."; Flags: waituntilterminated; Tasks: sensors and pawnio
Filename: "{app}\DuyHaiAIMonitor.exe"; Description: "Open DH 17.03"; Flags: nowait postinstall skipifsilent
[UninstallRun]
Filename: "{app}\libre-panel.exe"; Parameters: "quit"; Flags: runhidden waituntilterminated; RunOnceId: "DHQuit"
Filename: "{app}\libre-panel.exe"; Parameters: "autostart disable"; Flags: runhidden waituntilterminated; RunOnceId: "DHAutostart"
[Code]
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
