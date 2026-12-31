# Runs after every small change, before it is installed anywhere. Ends with 1 when anything is wrong.
#   checks\after-change.ps1          about a minute on top of building and testing
#   checks\after-change.ps1 -Full    before a release: also goes online, tries the installer and looks longer
# Parts:
#   style, common mistakes and all tests, with the hostile input in src\hostile.rs
#   doors.txt: every way in and out that was approved. Something new, or gone, stops the run. Only
#     after somebody looked at what it is for does a line go in there by hand, and the commit says why.
#   trial.ps1: copies with settings of their own, on a desktop nobody sees; the CyberDash in use is left alone.
param([switch]$Full)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$to = "$root\target\after-change"
if (Test-Path $to) { Remove-Item $to -Recurse -Force }
New-Item -ItemType Directory "$to\trial" | Out-Null
Add-Type -Path "$PSScriptRoot\trial.cs"
# whoever works on this PC goes first
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'
$began = Get-Date
$wrong = [Collections.Generic.List[string]]::new()

# Starts commands one after the other, beside whatever else runs.
function Start-Part($name, [string[]]$commands) {
    $line = ($commands | ForEach-Object { "$_ || exit /b 1" }) -join "`r`n"
    # a sign of percent has a meaning of its own there
    [IO.File]::WriteAllText("$to\$name.cmd", "@echo off`r`n$($line.Replace('%', '%%'))`r`n")
    $p = Start-Process cmd.exe "/d /s /c `"`"$to\$name.cmd`" > `"$to\$name.log`" 2>&1`"" -WorkingDirectory $root -WindowStyle Hidden -PassThru
    $null = $p.Handle
    [pscustomobject]@{ Name = $name; Process = $p }
}
function Complete-Part($part) {
    $part.Process.WaitForExit()
    $said = @(Get-Content "$to\$($part.Name).log" -Encoding utf8)
    if ($part.Process.ExitCode) {
        $wrong.Add($part.Name)
        "WRONG  $($part.Name):"; $said | Select-Object -Last 40 | ForEach-Object { "       $_" }
    } else { "ok     $($part.Name)" }
}
# What a copy could leave on this PC.
function Get-Traces {
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
    foreach ($k in "$run\Run", "$run\Explorer\StartupApproved\Run") { if (Test-Path $k) { (Get-Item $k).Property | ForEach-Object { "starts with the PC: $_" } } }
    $tasks = New-Object -ComObject Schedule.Service; $tasks.Connect()
    $tasks.GetFolder('\').GetTasks(1) | Where-Object Name -like 'CyberDash*' | ForEach-Object { "starts with the PC: task $($_.Name)" }
    foreach ($place in 'Desktop', 'Programs', 'Startup') { Get-ChildItem ([Environment]::GetFolderPath($place)) -Filter *.lnk -Recurse | ForEach-Object { "shortcut: $($_.FullName)" } }
    foreach ($place in "$env:APPDATA\CyberDash", "$env:LOCALAPPDATA\Programs") { Get-ChildItem $place -ErrorAction SilentlyContinue | Where-Object Name -ne 'settings.new' | ForEach-Object { "file: $($_.FullName)" } }
    Get-Process | Where-Object { $_.Path -like "$root\target\*" -and $_.Path -notlike '*\build\*' } | ForEach-Object { "still runs: $($_.Path)" }
}

$before = @(Get-Traces)
$parts = @(
    Start-Part 'tests' @('cargo fmt --check', 'cargo clippy --all-targets --locked --quiet -- -D warnings', 'cargo test --locked --quiet')
    if (Get-Command cargo-deny -ErrorAction SilentlyContinue) { Start-Part 'libraries' @('cargo deny check') }
)
$build = Start-Part 'build' @('cargo build --release --locked --quiet')
Complete-Part $build
if (-not $wrong) {
    $doors = Start-Part 'doors' @("cargo run --quiet --locked --example doors -- target/release/cyberdash.exe target/release/cyberdash-helper.exe > `"$to\doors.txt`"")
    Copy-Item target\release\cyberdash.exe "$to\trial\Trial.exe"
    $how = if ($Full) { '-Rounds 5 -Rest 240' } else { '-Rounds 2' }
    $code = [Trial]::RunUnseen("powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\trial.ps1`" -Program `"$to\trial\Trial.exe`" -Folder `"$to\trial`" $how", $root, $(if ($Full) { 500 } else { 150 }))
    $found = @(Get-Content "$to\trial\found.txt" -Encoding utf8 -ErrorAction SilentlyContinue)
    if ($code -or $found[-1] -notmatch '^DONE') { $wrong.Add('trial'); 'WRONG  trial:' } else { 'ok     trial' }
    $found | Where-Object { $_ -notmatch '^DONE' } | ForEach-Object { "       $_" }

    Complete-Part $doors
    $new = Compare-Object @(Get-Content checks\doors.txt -Encoding utf8 | Where-Object { $_ -and $_ -notmatch '^#' }) @(Get-Content "$to\doors.txt" -Encoding utf8) -CaseSensitive
    if ($new) {
        $wrong.Add('approved doors'); 'WRONG  not as approved in checks\doors.txt:'
        $new | ForEach-Object { "       $(if ($_.SideIndicator -eq '=>') { 'NEW ' } else { 'GONE' })  $($_.InputObject)" }
    } else { "ok     no door that is not in checks\doors.txt" }
}
$parts | ForEach-Object { Complete-Part $_ }
if (-not $wrong) { (Select-String "$to\tests.log" -Pattern '^test result: ok. ([1-9]\d*) passed').Matches | ForEach-Object { "       $($_.Groups[1].Value) tests passed" } }

if ($Full -and -not $wrong) {
    # the tests that ask the real services, each kind beside the others
    $online = @{ adapters = 'over_each_adapter'; towns = 'towns_have'; answers = 'answers_are'; cities = 'cities_are'; certificates = 'bad_cert' }
    $asked = $online.GetEnumerator() | ForEach-Object { Start-Part "online-$($_.Key)" @("cargo test --locked --quiet --lib -- --ignored --test-threads=1 $($_.Value)") }
    foreach ($part in $asked) {
        Complete-Part $part
        # a test with another name would be skipped in silence
        if (-not (Select-String "$to\$($part.Name).log" -Pattern '^test result: ok. [1-9]\d* passed')) { $wrong.Add("$($part.Name) ran no test"); "WRONG  $($part.Name) ran no test" }
    }
    if (Test-Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe") {
        Complete-Part (Start-Part 'store' @('powershell.exe -NoProfile -ExecutionPolicy Bypass -File installer\store.ps1'))
    } else { 'not checked: the package for the Store, the Windows SDK is not here' }
    $iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($iscc) {
        $version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
        Complete-Part (Start-Part 'installer' @("`"$iscc`" /Qp /DVersion=$version /DTrial installer\cyberdash.iss"))
        $code = [Trial]::RunUnseen("cmd.exe /d /s /c `"powershell.exe -NoProfile -ExecutionPolicy Bypass -File installer\test-shortcut.ps1 target\installer\CyberDash-trial-$version-windows.exe > `"$to\shortcut.log`" 2>&1`"", $root, 240)
        if ($code) { $wrong.Add('installer trial'); 'WRONG  installer trial:'; Get-Content "$to\shortcut.log" -Tail 20 | ForEach-Object { "       $_" } } else { 'ok     installer trial' }
    } else { 'not checked: the installer, Inno Setup is not here' }
}

$left = Compare-Object $before @(Get-Traces)
if ($left) { $wrong.Add('something was left behind'); 'WRONG  left behind or taken away:'; $left | ForEach-Object { "       $($_.SideIndicator) $($_.InputObject)" } } else { 'ok     nothing left behind' }
Remove-Item "$to\trial" -Recurse -Force -ErrorAction SilentlyContinue
"$(if ($wrong) { "WRONG: $($wrong -join ', ')" } else { 'ALL OK' }), $([int]((Get-Date) - $began).TotalSeconds) s"
exit [int][bool]$wrong
