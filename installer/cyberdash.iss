; Builds the Windows installer with Inno Setup 6: iscc /DVersion=1.6.1 installer\cyberdash.iss
; For the current user only, so it does not ask for admin rights. Only the box for the CPU temperature does:
; it starts a second installer, made first from temperature.iss.

#include "helper-version.iss"

#ifndef Version
  #error Give the version, such as /DVersion=1.6.1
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
; a box ticked once is no yes for ever: the helper may have been removed for a game
UsePreviousTasks=no

[Tasks]
Name: "temperature"; Description: "Show the CPU temperature"; GroupDescription: "Windows gives it only to a driver, so this installs the signed PawnIO driver and a small helper, and asks for admin rights once. Some game anti-cheat tools block that driver."; Flags: unchecked; Check: NoHelper

[Files]
Source: "..\target\parts\cyberdash-temperature.exe"; Flags: dontcopy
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
  Driver = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO';
  Helper = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#HelperId}_is1';

function NoHelper: Boolean;
begin
  { written only when all of it went well; and the driver can be removed on its own }
  Result := not RegValueExists(HKLM64, 'Software\CyberDash', 'Helper') or
    not (RegKeyExists(HKLM64, Driver) or RegKeyExists(HKLM32, Driver));
end;

{ the box is ticked, or an update brings a newer helper to somebody who has it already }
function PutHelper: Boolean;
var
  Version: String;
begin
  if NoHelper then
    Result := WizardIsTaskSelected('temperature')
  else
    Result := RegQueryStringValue(HKLM64, 'Software\CyberDash', 'Helper', Version) and (Version <> '{#HelperVersion}');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  { an older version may be running }
  if FileExists(ExpandConstant('{app}\CyberDash.exe')) then
    Exec(ExpandConstant('{app}\CyberDash.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if (CurStep <> ssPostInstall) or not PutHelper then
    exit;
  ExtractTemporaryFile('cyberdash-temperature.exe');
  if not ShellExec('runas', ExpandConstant('{tmp}\cyberdash-temperature.exe'), '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    SuppressibleMsgBox('CyberDash is installed, but without the newest part for the CPU temperature. To try again, run this installer once more.', mbInformation, MB_OK, IDOK);
end;

{ the helper asks for admin rights to go, as it did to come }
procedure RemoveHelper;
var
  Command, How: String;
  Code: Integer;
begin
  if not RegQueryStringValue(HKLM64, Helper, 'UninstallString', Command) then
    exit;
  How := '/SILENT /NORESTART';
  if UninstallSilent then
    How := '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART';
  if not ShellExec('runas', RemoveQuotes(Command), How, '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
    SuppressibleMsgBox('The part for the CPU temperature is still there. You can remove it in Windows Settings, Apps: "CyberDash CPU temperature".', mbInformation, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command, Settings: String;
begin
  if CurUninstallStep = usUninstall then
    RemoveHelper;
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
end;
