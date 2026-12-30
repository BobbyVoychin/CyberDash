# Shows the CyberDash design full screen on your own wallpaper. Sample numbers. Alt+F4 closes it.
param([switch]$NoOpen)
$ErrorActionPreference = 'Stop'
$wall = (Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper
if (-not $wall -or -not (Test-Path $wall)) { $wall = "$env:APPDATA\Microsoft\Windows\Themes\TranscodedWallpaper" }
$bytes = [IO.File]::ReadAllBytes($wall)
$type = if ($bytes[0] -eq 0x89) { 'png' } elseif ($bytes[0] -eq 0x42) { 'bmp' } else { 'jpeg' }
$page = [IO.File]::ReadAllText("$PSScriptRoot\index.html")
$page = $page.Replace('<!--PREVIEW-->', "<script>const PREVIEW_DATA='data:image/$type;base64,$([Convert]::ToBase64String($bytes))';window.PREVIEW=PREVIEW_DATA</script>")
$out = "$PSScriptRoot\preview.local.html"
[IO.File]::WriteAllText($out, $page)
if ($NoOpen) { return $out }
$browser = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe", "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
# its own profile, so it opens full screen even when the browser is already running
Start-Process $browser "--app=`"file:///$($out.Replace('\','/'))`"", '--start-fullscreen', '--no-first-run', "--user-data-dir=`"$env:TEMP\cyberdash-preview`""
