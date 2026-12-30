; The CPU temperature, an optional part for the whole PC: the signed PawnIO driver and the CyberDash helper.
; An installer and a download of its own, for the CyberDash of the Microsoft Store and for the ordinary one.
; Never inside another installer: Microsoft's scanner took that for malware (docs/PLAN.md). Built with
; installer\fetch.ps1, then iscc installer\temperature.iss
;
; The helper has higher rights, so it lives in Program Files, where only administrators can change it.

#include "helper-version.iss"

[Setup]
AppId={#HelperId}
AppName=CyberDash CPU temperature
AppVersion={#HelperVersion}
AppVerName=CyberDash CPU temperature
AppPublisher=Bobby Voychin
AppPublisherURL=https://github.com/BobbyVoychin/CyberDash
VersionInfoVersion={#HelperVersion}
PrivilegesRequired=admin
DefaultDirName={commonpf64}\CyberDash CPU temperature
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=yes
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\installer
OutputBaseFilename=CyberDash-CPU-temperature-{#HelperVersion}
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\cyberdash-helper.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no

[Messages]
WelcomeLabel1=The CPU temperature for CyberDash
WelcomeLabel2=Windows gives the temperature of the processor only to a driver. So this installs two things for the whole PC:%n%nPawnIO, a signed driver by namazso. It is powerful: a program that already has admin rights could use it to change processor settings. Some game anti-cheat tools refuse it.%n%nThe CyberDash helper, a small service that reads one number and passes it on.%n%nIf you do not need the temperature, press Cancel: the rest of CyberDash works without it.
FinishedLabelNoIcons=The temperature shows under the CPU icon in CyberDash: in a moment if CyberDash is open, or else when you start it.%n%nIf you hid it before, tick Temperature under CPU in the menu.
FinishedLabel=The temperature shows under the CPU icon in CyberDash: in a moment if CyberDash is open, or else when you start it.%n%nIf you hid it before, tick Temperature under CPU in the menu.

[Files]
Source: "..\target\release\cyberdash-helper.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\parts\modules\AMDFamily17.bin"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\parts\modules\IntelMSR.bin"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\parts\modules\COPYING"; DestDir: "{app}"; DestName: "PawnIO-modules-licence.txt"; Flags: ignoreversion
Source: "PAWNIO.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\LICENSE-ADDITIONS.md"; DestDir: "{app}"; DestName: "LICENSE-ADDITIONS.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\parts\PawnIO-source.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\parts\PawnIO_setup.exe"; Flags: dontcopy

[Code]
const
  Service = 'CyberDashHelper';
  Driver = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO';
  { "Helper" is there only after everything went well }
  Ours = 'Software\CyberDash';
  DriverVersion = '2.2.0';

var
  Failed: Boolean;

procedure CurPageChanged(Page: Integer);
begin
  if (Page = wpFinished) and Failed then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'The CPU temperature could not be set up';
    WizardForm.FinishedLabel.Caption := 'The rest of CyberDash works without it. You can restart the PC and run this installer once more, or remove "CyberDash CPU temperature" in Windows Settings, Apps. If it does not help, write to cyberdash@voychin.pro.';
  end;
end;

function Sc(Words: String): Integer;
begin
  if not Exec(ExpandConstant('{sys}\sc.exe'), Words, '', SW_HIDE, ewWaitUntilTerminated, Result) then
    Result := -1;
end;

procedure RemoveService;
var
  I: Integer;
begin
  Sc('stop ' + Service);
  { 1062: it has stopped. 1060: there is none }
  for I := 1 to 50 do
  begin
    if (Sc('stop ' + Service) = 1062) or (Sc('query ' + Service) = 1060) then
      break;
    Sleep(200);
  end;
  Sc('delete ' + Service);
end;

function DriverValue(Name: String): String;
begin
  Result := '';
  if not RegQueryStringValue(HKLM64, Driver, Name, Result) then
    RegQueryStringValue(HKLM32, Driver, Name, Result);
end;

{ installs the driver, unless there is one as new already }
function PutDriver: Boolean;
var
  Code: Integer;
  Here, Needed: Int64;
  Old: Boolean;
begin
  Result := True;
  Old := DriverValue('UninstallString') <> '';
  StrToVersion(DriverVersion, Needed);
  if Old and StrToVersion(DriverValue('DisplayVersion'), Here) and (ComparePackedVersion(Here, Needed) >= 0) then
    exit;
  ExtractTemporaryFile('PawnIO_setup.exe');
  { 3010: well done, but needs a restart }
  Result := Exec(ExpandConstant('{tmp}\PawnIO_setup.exe'), '-install -silent', '', SW_HIDE, ewWaitUntilTerminated, Code) and ((Code = 0) or (Code = 3010));
  Log(Format('The driver installer said %d', [Code]));
  { so that removing CyberDash removes only what it brought }
  if Result and not Old then
    RegWriteDWordValue(HKLM64, Ours, 'BroughtDriver', 1);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  RegDeleteValue(HKLM64, Ours, 'Helper');
  RemoveService;
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    exit;
  Failed := True;
  if not PutDriver then
    exit;
  if Sc('create ' + Service + ' start= auto DisplayName= "CyberDash CPU temperature" binPath= "\"' + ExpandConstant('{app}\cyberdash-helper.exe') + '\""') <> 0 then
    exit;
  Sc('description ' + Service + ' "Reads the CPU temperature for CyberDash. Takes no commands and never uses the network."');
  { of all the rights of the system it keeps these two }
  if Sc('privs ' + Service + ' SeChangeNotifyPrivilege/SeCreateGlobalPrivilege') <> 0 then
    exit;
  Sc('failure ' + Service + ' reset= 86400 actions= restart/60000/restart/60000/""/0');
  Sc('failureflag ' + Service + ' 1');
  if Sc('start ' + Service) <> 0 then
    exit;
  { it answers only if it is still running }
  Sleep(1500);
  Failed := Sc('interrogate ' + Service) <> 0;
  if not Failed then
    RegWriteStringValue(HKLM64, Ours, 'Helper', '{#HelperVersion}');
end;

function GetCustomSetupExitCode: Integer;
begin
  Result := 0;
  if Failed then
    Result := 10;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Brought: Cardinal;
  Command: String;
  Code: Integer;
begin
  if CurUninstallStep <> usUninstall then
    exit;
  RemoveService;
  Command := DriverValue('QuietUninstallString');
  if RegQueryDWordValue(HKLM64, Ours, 'BroughtDriver', Brought) and (Command <> '') then
    if SuppressibleMsgBox('Remove the PawnIO driver too?'#13#10#13#10'CyberDash installed it. Keep it if another program, such as one for fans, uses it now.', mbConfirmation, MB_YESNO, IDYES) = IDYES then
    begin
      { ">" runs the whole line as it is written there }
      Exec('>', Command, '', SW_HIDE, ewWaitUntilTerminated, Code);
      Log(Format('Removing the driver: %s said %d', [Command, Code]));
    end;
  RegDeleteValue(HKLM64, Ours, 'BroughtDriver');
  RegDeleteValue(HKLM64, Ours, 'Helper');
  RegDeleteKeyIfEmpty(HKLM64, Ours);
end;
