# Installs, starts, updates and removes CyberDash without a window, and checks each step.
# Made for a throwaway GitHub machine: it removes an installed CyberDash.
param([Parameter(Mandatory)][string]$Installer, [Parameter(Mandatory)][string]$Temperature)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Only for GitHub: this would remove your own CyberDash.' }
$app = "$env:LOCALAPPDATA\Programs\CyberDash"
$exe = "$app\CyberDash.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'

function Check($what, $ok) { if (-not $ok) { throw "Failed: $what" }; "OK: $what" }
function Install { $p = Start-Process $Installer '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru; Check 'the installer ends well' ($p.ExitCode -eq 0) }
function Running { @(Get-Process CyberDash -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) }

Install
Check 'the program is there' (Test-Path $exe)
Check 'the licences are there' ((Test-Path "$app\LICENSE.txt") -and (Test-Path "$app\LICENSE-ADDITIONS.txt") -and (Test-Path "$app\THIRD-PARTY.md") -and (Test-Path "$app\Ubuntu-font-licence.txt"))
Check 'the version is right' ((Get-Item $exe).VersionInfo.ProductVersion -like "$env:VERSION*")

$shortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) 'CyberDash.lnk'
Check 'without a window it puts no shortcut on the desktop' (-not (Test-Path $shortcut))

Start-Process $exe
Start-Sleep 10
Check 'it runs' ((Running).Count -eq 1)
$first = (Running)[0].Id
$memory = [math]::Round((Running)[0].PrivateMemorySize64 / 1MB, 1)
"Private memory: $memory MB"
Check 'it stays small' ($memory -lt 40)

Install
Check 'the old one was closed for the update' (-not ((Running).Id -contains $first))
Start-Process $exe
Start-Sleep 5
Check 'it runs after the update' ((Running).Count -eq 1)

# before 1.6.10 the start-up entry was the only way
function Task { $s = New-Object -ComObject Schedule.Service; $s.Connect(); @($s.GetFolder('\').GetTasks(1) | Where-Object Name -like 'CyberDash start *') }
if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
Set-ItemProperty $run CyberDash "`"$exe`""
Start-Process $exe '--quit' -Wait
Start-Process $exe
Start-Sleep 10
Check 'the start-up entry became a task' (@(Task).Count -eq 1 -and $null -eq (Get-ItemProperty $run).CyberDash)
Check 'the task has ordinary rights and no end' (@(Task)[0].Definition.Principal.RunLevel -eq 0 -and @(Task)[0].Definition.Settings.ExecutionTimeLimit -eq 'PT0S')
Start-Process $exe '--quit' -Wait
$null = @(Task)[0].Run($null)
Start-Sleep 5
Check 'the task starts it' ((Running).Count -eq 1)
Set-ItemProperty $run CyberDash "`"$exe`""
New-Item $approved -Force | Out-Null
Set-ItemProperty $approved CyberDash ([byte[]](3,0,0,0,0,0,0,0,0,0,0,0))
$p = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
Start-Sleep 3
Check 'the uninstaller ends well' ($p.ExitCode -eq 0)
Check 'it no longer runs' ((Running).Count -eq 0)
Check 'the program is gone' (-not (Test-Path $exe))
Check 'the start-up task is gone' (@(Task).Count -eq 0)
Check 'the start-up entry is gone' ($null -eq (Get-ItemProperty $run).CyberDash -and $null -eq (Get-ItemProperty $approved).CyberDash)
Check 'no driver came with it' (-not (Get-Service CyberDashHelper, PawnIO -ErrorAction SilentlyContinue))

# now the CPU temperature, from its own installer
Install
$folder = "$env:ProgramFiles\CyberDash CPU temperature"
$p = Start-Process $Temperature '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
Check 'the installer of the CPU temperature ends well' ($p.ExitCode -eq 0)
Get-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO | Format-List Display*, *Uninstall*, Install*
Check 'the helper runs' ((Get-Service CyberDashHelper).Status -eq 'Running')
Check 'the driver is there' ($null -ne (Get-CimInstance Win32_SystemDriver -Filter "Name='PawnIO'"))
Check 'the licences and source of the driver are there' ((Test-Path "$folder\PAWNIO.txt") -and (Test-Path "$folder\PawnIO-source.zip") -and (Test-Path "$folder\PawnIO-modules-licence.txt"))
Check 'only administrators can change the helper' (-not ((Get-Acl "$folder\cyberdash-helper.exe").Access | Where-Object {
    $_.FileSystemRights -match 'Write|Modify|FullControl' -and $_.IdentityReference -notmatch 'SYSTEM|Administrators|TrustedInstaller' }))
Check 'the helper keeps two rights only' ((sc.exe qprivs CyberDashHelper | Select-String 'Se\w+Privilege').Count -eq 2)

# a virtual machine has no real temperature, so any answer will do
cargo test --locked --lib the_helper_answers -- --ignored --nocapture
Check 'the helper answers, and nobody else can write the number' ($LASTEXITCODE -eq 0)
$helper = Get-Process cyberdash-helper
"The helper uses $([math]::Round($helper.PrivateMemorySize64 / 1MB, 1)) MB"

Install
Check 'an update leaves the helper alone' ((Get-Process cyberdash-helper).Id -eq $helper.Id)
$p = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
Check 'the uninstaller ends well' ($p.ExitCode -eq 0)
Check 'the helper stays when only CyberDash goes' ((Get-Process cyberdash-helper).Id -eq $helper.Id)
$p = Start-Process "$folder\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
for ($i = 0; $i -lt 30 -and (Test-Path "$folder\cyberdash-helper.exe"); $i++) { Start-Sleep 1 }
Check 'the uninstaller of the CPU temperature ends well' ($p.ExitCode -eq 0)
Check 'the helper is gone' (-not (Get-Service CyberDashHelper -ErrorAction SilentlyContinue) -and -not (Test-Path "$folder\cyberdash-helper.exe"))
Check 'the driver is gone' (-not (Test-Path HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO))
Check 'nothing is left in the registry' (-not (Test-Path HKLM:\SOFTWARE\CyberDash))
