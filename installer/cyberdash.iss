; Builds the Windows installer with Inno Setup 6: iscc /DVersion=1.6.3 installer\cyberdash.iss
; For the current user only, so it does not ask for admin rights. It holds no driver: the CPU
; temperature is an installer of its own, temperature.iss.

#include "helper-version.iss"

#ifndef Version
  #error Give the version, such as /DVersion=1.6.3
#endif

[Setup]
AppId={{6E0C3B7E-52C5-4C37-9B51-6B1C0D4A6E16}
AppName=CyberDash
AppVersion={#Version}
AppVerName=CyberDash {#Version}
AppPublisher=Bobby Voychin
AppPublisherURL=https://github.com/BobbyVoychin/CyberDash
AppSupportURL=https://github.com/BobbyVoychin/CyberDash/issues
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={autopf}\CyberDash
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableReadyPage=yes
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\installer
OutputBaseFilename=CyberDash-{#Version}-windows
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\CyberDash.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no

[Files]
Source: "..\target\release\cyberdash.exe"; DestDir: "{app}"; DestName: "CyberDash.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\LICENSE-ADDITIONS.md"; DestDir: "{app}"; DestName: "LICENSE-ADDITIONS.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\fonts\UFL.txt"; DestDir: "{app}"; DestName: "Ubuntu-font-licence.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\CyberDash"; Filename: "{app}\CyberDash.exe"

[Run]
Filename: "{app}\CyberDash.exe"; Description: "Start CyberDash"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\CyberDash.exe"; Parameters: "--quit"; RunOnceId: "Quit"

[Code]
const
  Run = 'Software\Microsoft\Windows\CurrentVersion\Run';
  { where Task Manager keeps that the user switched it off }
  Approved = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  Helper = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#HelperId}_is1';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  { an older version may be running }
  if FileExists(ExpandConstant('{app}\CyberDash.exe')) then
    Exec(ExpandConstant('{app}\CyberDash.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command, Settings: String;
begin
  if CurUninstallStep <> usPostUninstall then
    exit;
  { only our own start-up entry, not that of a copy somewhere else }
  if RegQueryStringValue(HKCU, Run, 'CyberDash', Command) and (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Command)) > 0) then
  begin
    RegDeleteValue(HKCU, Run, 'CyberDash');
    RegDeleteValue(HKCU, Approved, 'CyberDash');
  end;
  Settings := ExpandConstant('{userappdata}\CyberDash');
  if DirExists(Settings) and (SuppressibleMsgBox('Remove your CyberDash settings too?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then
    DelTree(Settings, True, True, True);
  { it may still serve the CyberDash of the Microsoft Store, so it stays until the user removes it }
  if RegKeyExists(HKLM64, Helper) then
    SuppressibleMsgBox('The part for the CPU temperature is still there. If you no longer need it, remove "CyberDash CPU temperature" in Windows Settings, Apps.', mbInformation, MB_OK, IDOK);
end;
