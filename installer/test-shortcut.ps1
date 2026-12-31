# Tries the last page of the installer with its window, on a trial that stands beside the real CyberDash:
#   iscc /DVersion=1.6.10 /DTrial installer\cyberdash.iss
#   installer\test-shortcut.ps1 target\installer\CyberDash-trial-1.6.10-windows.exe
# It clicks through the installer by itself. With -Pictures it keeps a picture of each last page there.
param([Parameter(Mandatory)][string]$Installer, [string]$Pictures)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$app = "$env:LOCALAPPDATA\Programs\CyberDash trial"
$link = Join-Path ([Environment]::GetFolderPath('Desktop')) 'CyberDash trial.lnk'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CyberDashTrial_is1'
$box = 'Put a shortcut on the desktop'
$ui = [System.Windows.Automation.AutomationElement]
$below = [System.Windows.Automation.TreeScope]::Descendants

function Check($what, $ok) { if (-not $ok) { throw "Failed: $what" }; "OK: $what" }
function Named($window, $name) { $window.FindFirst($below, [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, $name)) }
# The message of a click, as some controls of the installer do not tell Windows that they can be pressed.
Add-Type -Namespace Win -Name Api -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);'
function Press($thing) { [Win.Api]::PostMessage([IntPtr]$thing.Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }

# Goes through the installer and returns whether it offered the shortcut, and where.
function Click-Through([switch]$Untick, $picture) {
    $before = Get-Date
    $first = Start-Process $Installer '/NORESTART' -PassThru
    $offered = $false
    while ((Get-Date) -lt $before.AddSeconds(60) -and -not $first.HasExited) {
        Start-Sleep -Milliseconds 300
        $window = $ui::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.PropertyCondition]::new($ui::ClassNameProperty, 'TWizardForm'))
        if (-not $window) { continue }
        $finish = Named $window 'Finish'
        if ($finish) {
            Start-Sleep -Milliseconds 500
            $found = Named $window $box
            $offered = [bool]$found
            if ($Pictures) {
                $r = $window.Current.BoundingRectangle
                $b = [System.Drawing.Bitmap]::new([int]$r.Width, [int]$r.Height)
                [System.Drawing.Graphics]::FromImage($b).CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $b.Size)
                $b.Save("$Pictures\$picture.png")
            }
            if ($Untick) { Press $found; Start-Sleep -Milliseconds 300 }
            Press $finish
            $first.WaitForExit(15000) | Out-Null
            break
        }
        $next = @('Install', 'Next') | ForEach-Object { Named $window $_ } | Where-Object { $_ } | Select-Object -First 1
        if ($next) { try { Press $next } catch { } }
    }
    if (-not $first.HasExited) { throw 'The installer did not end' }
    Start-Sleep 1
    $offered
}
function Silent { $p = Start-Process $Installer '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru; Check 'the silent installer ends well' ($p.ExitCode -eq 0) }
function Remove-Trial {
    Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
    for ($i = 0; $i -lt 20 -and (Test-Path $entry); $i++) { Start-Sleep -Milliseconds 500 }
    Check 'the trial is gone' (-not (Test-Path $entry) -and -not (Test-Path "$app\CyberDash.exe"))
}

if ((Test-Path $entry) -or (Test-Path $link)) { throw 'A trial is still there. Remove it first.' }

Check 'a first install offers the shortcut' (Click-Through -picture 'first')
Check 'the shortcut is there' (Test-Path $link)
Check 'it opens this program' ((New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -eq "$app\CyberDash.exe")
Check 'an update does not offer it' (-not (Click-Through -picture 'update'))
Check 'an update leaves it there' (Test-Path $link)
Remove-Trial
Check 'the uninstaller took the shortcut away, also after an update' (-not (Test-Path $link))

Check 'the next first install offers it again' (Click-Through -picture 'again')
Remove-Item $link
Silent
Check 'a silent update does not bring a deleted one back' (-not (Test-Path $link))
Check 'nor does one with a window offer it' (-not (Click-Through -picture 'deleted'))
Check 'and it stays away' (-not (Test-Path $link))
Remove-Trial

Check 'offered, and unticked' (Click-Through -Untick -picture 'unticked')
Check 'then there is none' (-not (Test-Path $link))
Remove-Trial
Silent
Check 'a silent first install makes none' (-not (Test-Path $link))
Remove-Trial
'All good'
