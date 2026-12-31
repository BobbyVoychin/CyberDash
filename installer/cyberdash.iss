; Builds the Windows installer with Inno Setup 6: iscc /DVersion=1.6.10 installer\cyberdash.iss
; For the current user only, so it does not ask for admin rights. It holds no driver: the CPU
; temperature is an installer of its own, temperature.iss.

#include "helper-version.iss"

; /DTrial makes one that is installed beside the real one, to try the installer itself out
#ifdef Trial
  #define Name "CyberDash trial"
  #define Id "CyberDashTrial"
#else
  #define Name "CyberDash"
  #define Id "{6E0C3B7E-52C5-4C37-9B51-6B1C0D4A6E16}"
#endif

#ifndef Version
  #error Give the version, such as /DVersion=1.6.10
#endif

[Setup]
AppId={#StringChange(Id, "{", "{{")}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=Bobby Voychin
AppPublisherURL=https://github.com/BobbyVoychin/CyberDash
AppSupportURL=https://github.com/BobbyVoychin/CyberDash/issues
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Name}
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableReadyPage=yes
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\installer
OutputBaseFilename={#StringChange(Name, " ", "-")}-{#Version}-windows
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
Name: "{autoprograms}\{#Name}"; Filename: "{app}\CyberDash.exe"

[Run]
#ifdef Trial
; ends at once, for the real one may be running
Filename: "{app}\CyberDash.exe"; Parameters: "--quit"; Description: "Start CyberDash"; Flags: nowait postinstall skipifsilent
#else
Filename: "{app}\CyberDash.exe"; Description: "Start CyberDash"; Flags: nowait postinstall skipifsilent
#endif

[UninstallRun]
Filename: "{app}\CyberDash.exe"; Parameters: "--quit"; RunOnceId: "Quit"
; the task that starts it when the user signs in, only when it starts this copy
Filename: "{app}\CyberDash.exe"; Parameters: "--forget-start"; RunOnceId: "Start"

[Code]
const
  Run = 'Software\Microsoft\Windows\CurrentVersion\Run';
  { where Task Manager keeps that the user switched it off }
  Approved = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  Uninstall = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\';
  { goes with the rest of the entry when CyberDash is removed }
  Shortcut = 'CyberDash: Desktop shortcut';

var
  WantsShortcut: TNewCheckBox;
  Made: String;

function ShortcutFile: String;
begin
  Result := ExpandConstant('{autodesktop}\{#Name}.lnk');
end;

{ Offered on the first install only, so one that was deleted does not come back with an update. One
  that is there already is somebody's own. }
procedure InitializeWizard;
begin
  RegQueryStringValue(HKCU, Uninstall + '{#Id}_is1', Shortcut, Made);
  if RegKeyExists(HKCU, Uninstall + '{#Id}_is1') or FileExists(ShortcutFile) then
    exit;
  WantsShortcut := TNewCheckBox.Create(WizardForm);
  WantsShortcut.Parent := WizardForm.FinishedPage;
  WantsShortcut.Caption := 'Put a shortcut on the desktop';
  WantsShortcut.Checked := True;
end;

{ under "Start CyberDash", in line with it }
procedure CurPageChanged(Page: Integer);
begin
  if (Page <> wpFinished) or (WantsShortcut = nil) then
    exit;
  WizardForm.RunList.Height := ScaleY(24);
  WantsShortcut.Left := WizardForm.RunList.Left + ScaleX(4);
  WantsShortcut.Top := WizardForm.RunList.Top + WizardForm.RunList.Height;
  WantsShortcut.Width := WizardForm.RunList.Width;
  WantsShortcut.Height := ScaleY(20);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssDone then
    exit;
  { without a window nobody was asked }
  if (WantsShortcut <> nil) and WantsShortcut.Checked and not WizardSilent then
  try
    CreateShellLink(ShortcutFile, 'CyberDash', ExpandConstant('{app}\CyberDash.exe'), '', ExpandConstant('{app}'), '', 0, SW_SHOWNORMAL);
    Made := ShortcutFile;
  except
    Log('No shortcut: ' + GetExceptionMessage);
  end;
  { an update writes the entry anew, so it is noted each time }
  if Made <> '' then
    RegWriteStringValue(HKCU, Uninstall + '{#Id}_is1', Shortcut, Made);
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

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command, Settings, Link: String;
begin
  { only the one this installer made }
  if (CurUninstallStep = usUninstall) and RegQueryStringValue(HKCU, Uninstall + '{#Id}_is1', Shortcut, Link) then
    DeleteFile(Link);
#ifndef Trial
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
  if RegKeyExists(HKLM64, Uninstall + '{#HelperId}_is1') then
    SuppressibleMsgBox('The part for the CPU temperature is still there. If you no longer need it, remove "CyberDash CPU temperature" in Windows Settings, Apps.', mbInformation, MB_OK, IDOK);
#endif
end;
