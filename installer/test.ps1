# Installs, starts, updates and removes CyberDash without a window, and checks each step.
# Made for a throwaway GitHub machine: it removes an installed CyberDash.
param([Parameter(Mandatory)][string]$Installer)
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
Check 'the licences are there' ((Test-Path "$app\LICENSE.md") -and (Test-Path "$app\THIRD-PARTY.md") -and (Test-Path "$app\Ubuntu-font-licence.txt"))
Check 'the version is right' ((Get-Item $exe).VersionInfo.ProductVersion -like "$env:VERSION*")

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

New-Item $run -Force | Out-Null
Set-ItemProperty $run CyberDash "`"$exe`""
New-Item $approved -Force | Out-Null
Set-ItemProperty $approved CyberDash ([byte[]](3,0,0,0,0,0,0,0,0,0,0,0))
$p = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
Start-Sleep 3
Check 'the uninstaller ends well' ($p.ExitCode -eq 0)
Check 'it no longer runs' ((Running).Count -eq 0)
Check 'the program is gone' (-not (Test-Path $exe))
Check 'the start-up entry is gone' ($null -eq (Get-ItemProperty $run).CyberDash -and $null -eq (Get-ItemProperty $approved).CyberDash)
