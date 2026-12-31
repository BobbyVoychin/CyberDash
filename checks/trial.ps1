# Runs copies of CyberDash with settings of their own and looks for strange behaviour. Started by
# after-change.ps1 on a desktop that nobody sees; writes what it finds to a file, one line each.
param([Parameter(Mandatory)][string]$Program, [Parameter(Mandatory)][string]$Folder, [int]$Rounds = 3, [int]$Rest = 20)
$ErrorActionPreference = 'Stop'
$out = Join-Path $Folder 'found.txt'
function Say($kind, $text) { Add-Content $out "$kind $text" -Encoding utf8 }
trap { Say 'FAIL' "the trial stopped: $_ $($_.InvocationInfo.PositionMessage -replace '\s+', ' ')"; Stop-All; exit 1 }
function Stop-All {
    foreach ($name in @($copies.Keys)) {
        $p = $copies[$name]
        if ($p.HasExited) { if ($p.ExitCode) { Say 'see' "$name ended by itself with $($p.ExitCode)" } } else { $p.Kill(); $p.WaitForExit() }
    }
}
$copies = @{}
Add-Type -Path (Join-Path $PSScriptRoot 'trial.cs')
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$ui = [Windows.Automation.AutomationElement]

# What the menu and the panels can hold. Something new has to be added here, with the choice whether to press it.
$press = '^(Mode|Open|Section|Detail|Theme|ColourFor|Span|More|UseAdapter)\(.*\)$|^(Adapters|Help|AnyColour|Hat|OnTop)$'
$slide = @{ Size = 80, 200, 100; Transparency = 0, 90, 15; Shade = 0, 100; Hue = 0, 100 }
# goes online, opens another program, changes the PC, or only holds text
$leave = '^(Quit|About|InternetSpeed|StartWithComputer|GetHelp|Suggest|CopyAddress|TownInfo|NoTown|ColourCode)$|^(TownBox|FindTown|Town|Colour|SpeedOf)\(.*\)$'

$towns = "first-clock = GMT Standard Time, London, United Kingdom`nfirst-clock-place = 51.5, -0.1`nsecond-clock = FLE Standard Time, Sofia, Bulgaria`nsecond-clock-place = 42.7, 23.3`n"
$junk = [byte[]]::new(300000); [Random]::new(7).NextBytes($junk)
$settings = [ordered]@{
    menu    = "tinfoil-hat = no`nmode = Nightmare`ninternet-asked = yes`n$towns"
    hat     = "tinfoil-hat = yes`nmode = Nightmare`ninternet-asked = yes`n$towns"
    first   = $null
    junk    = $junk
    long    = "tinfoil-hat = yes`n" + ("hide.adapter-7 = " + 'x ' * 50000 + "`n") * 20
    extreme = "tinfoil-hat = yes`nmode = Nightmare`nsize = 99999`nplace = 2147483647, -2147483648`ngraphs = -1`ntransparency = 100`nadapter = ffffffffffffffffffffffffffffffff, " + [char]0x202E + 'x' * 5000 + "`nlast-main-network = ffffffffffffffffffffffffffffffffff`ninternet.1 = 4294967295, 4294967295, 4294967295, 0`n"
}

function Handle($name, $title = 'CyberDash') { [Trial]::Window($copies[$name].Id, $title) }
function Alive($name, $when) {
    $p = $copies[$name]
    if ($p.HasExited) { throw "$name ended by itself, $when, with $($p.ExitCode)" }
    if (-not [Trial]::Answers((Handle $name), 5000)) { throw "$name does not answer, $when" }
}
function Wait-For($name, $title, [switch]$Gone) {
    for ($i = 0; $i -lt 100; $i++) { if (((Handle $name $title) -eq [IntPtr]::Zero) -eq [bool]$Gone) { return }; Start-Sleep -Milliseconds 100 }
    throw "$name, window '$title': $(if ($Gone) { 'still there' } else { 'does not come' })"
}
function Uses($name) {
    $p = $copies[$name]; $p.Refresh()
    [pscustomobject]@{ MB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1); Handles = $p.HandleCount; Threads = $p.Threads.Count
        Gdi = [Trial]::GetGuiResources($p.Handle, 0); User = [Trial]::GetGuiResources($p.Handle, 1); Cpu = $p.TotalProcessorTime.TotalSeconds }
}
$ask = [Windows.Automation.CacheRequest]::new(); $ask.Add($ui::AutomationIdProperty); $ask.Add($ui::NameProperty)
function Items($name, $title) {
    $scope = $ask.Activate()
    try { $all = $ui::FromHandle((Handle $name $title)).FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition) } finally { $scope.Dispose() }
    $found = [ordered]@{}; foreach ($i in $all) { $found[$i.Cached.AutomationId] = $i }; $found
}
function Press($item) {
    foreach ($kind in 'ExpandCollapse', 'Invoke', 'Toggle', 'SelectionItem') {
        $pattern = $null
        if (-not $item.TryGetCurrentPattern(("Windows.Automation.${kind}Pattern" -as [type])::Pattern, [ref]$pattern)) { continue }
        $state = {
            switch ($kind) {
                'ExpandCollapse' { "$($pattern.Current.ExpandCollapseState)" }
                'Toggle' { "$($pattern.Current.ToggleState)" }
                'SelectionItem' { "$($pattern.Current.IsSelected)" }
            }
        }
        $before = & $state
        switch ($kind) {
            'ExpandCollapse' { if ($before -eq 'Expanded') { $pattern.Collapse() } else { $pattern.Expand() } }
            'Invoke' { $pattern.Invoke(); return }
            'Toggle' { $pattern.Toggle() }
            'SelectionItem' { $pattern.Select(); if ($before -eq 'True') { return } }
        }
        # a press waits in a queue, and what it does can be seen
        for ($i = 0; $i -lt 250; $i++) {
            try { if ((& $state) -ne $before) { return } } catch [Windows.Automation.ElementNotAvailableException] { return }
            Start-Sleep -Milliseconds 20
        }
        throw "pressing it does nothing: $($item.Cached.AutomationId)"
    }
    throw "cannot be pressed: $($item.Cached.AutomationId)"
}
function Open-Menu($name) { [Trial]::PostMessageW((Handle $name), 0x205, 0, 0x100010) | Out-Null; Wait-For $name 'CyberDash menu' }

[Trial]::Watch()
$began = Get-Date
foreach ($name in $settings.Keys) {
    $file = Join-Path $Folder "$name.txt"; $s = $settings[$name]
    if ($s -is [byte[]]) { [IO.File]::WriteAllBytes($file, $s) } elseif ($null -ne $s) { [IO.File]::WriteAllText($file, $s) }
    $copies[$name] = Start-Process $Program "--settings `"$file`"" -PassThru
    $null = $copies[$name].Handle
    [Trial]::Add($copies[$name].Id)
}
foreach ($name in $settings.Keys) { Wait-For $name 'CyberDash'; Alive $name 'at the start' }
Say 'ok' "$($copies.Count) copies start, also with a broken, a very long and an extreme settings file"

# the first start asks before anything goes online
Wait-For 'first' 'CyberDash internet speed'
Start-Sleep 4
$early = [Trial]::Seen($copies.first.Id)
if ($early) { throw "went online before the first question was answered: $($early -join ', ')" }
Say 'ok' 'the first start asks, and nothing goes online before the answer'
foreach ($name in 'junk', 'long', 'extreme') {
    Alive $name 'with strange settings'; Open-Menu $name; Alive $name 'with its menu open'
    [Trial]::PostMessageW((Handle $name), 0x10, 0, 0) | Out-Null
    if (-not $copies[$name].WaitForExit(8000)) { throw "$name does not end when it is closed" }
}
Say 'ok' 'strange settings: the menu opens and they end when they are closed'
# the dashboard shows before everything is read, and the graphics card comes last; a PC without one never has it
for ($i = 0; $i -lt 40 -and (Items 'hat' 'CyberDash')['Section(Gpu)'].Cached.Name -notmatch '%'; $i++) { Start-Sleep -Milliseconds 500 }
$quiet = Uses 'hat'; $quietAt = Get-Date

# everything in the menu, a few times over
$pressed = @{}
for ($round = 1; $round -le $Rounds; $round++) {
    Open-Menu 'menu'
    $done = @{}
    for ($more = $true; $more) {
        $more = $false
        $items = Items 'menu' 'CyberDash menu'
        foreach ($id in $items.Keys) {
            if ($slide.ContainsKey($id) -and -not $done[$id]) {
                $range = $items[$id].GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern)
                foreach ($v in $slide[$id]) {
                    $range.SetValue($v)
                    for ($i = 0; $i -lt 250 -and [math]::Abs($range.Current.Value - $v) -gt 2; $i++) { Start-Sleep -Milliseconds 20 }
                    if ($i -eq 250) { throw "$id does not go to $v" }
                    Alive 'menu' "at $id $v"
                }
                $done[$id] = $more = $true; break
            }
            if ($id -match $leave -or $slide.ContainsKey($id)) { continue }
            if ($id -notmatch $press) { throw "the menu has something these checks do not know: $id" }
            if ($done[$id]) { continue }
            Press $items[$id]
            Alive 'menu' "after $id"
            # off again, or the rest of the menu would be grey
            if ($id -eq 'Hat') { Press (Items 'menu' 'CyberDash menu')[$id]; Alive 'menu' 'after taking off the hat' }
            $done[$id] = $more = $true; break
        }
    }
    $done.Keys | ForEach-Object { $pressed[$_] = $true }
    foreach ($panel in @{ About = 'About CyberDash'; InternetSpeed = 'CyberDash internet speed' }.GetEnumerator()) {
        if ((Handle 'menu' 'CyberDash menu') -eq [IntPtr]::Zero) { Open-Menu 'menu' }
        $item = (Items 'menu' 'CyberDash menu')[$panel.Key]
        if (-not $item) { continue }
        Press $item; Wait-For 'menu' $panel.Value
        if ((Items 'menu' $panel.Value).Count -lt 3) { throw "$($panel.Value) is empty" }
        [Trial]::PostMessageW((Handle 'menu' $panel.Value), 0x10, 0, 0) | Out-Null; Wait-For 'menu' $panel.Value -Gone
    }
    if ((Handle 'menu' 'CyberDash menu') -ne [IntPtr]::Zero) { [Trial]::PostMessageW((Handle 'menu' 'CyberDash menu'), 0x10, 0, 0) | Out-Null; Wait-For 'menu' 'CyberDash menu' -Gone }
    Start-Sleep 2
    $now = Uses 'menu'
    if ($round -eq 1) { $base = $now }
}
foreach ($must in 'Mode(Noob)', 'Mode(Player)', 'Mode(Tryhard)', 'Mode(Nightmare)', 'Hat', 'Size', 'Open(Cpu)') { if (-not $pressed[$must]) { throw "$must was never pressed" } }
Say 'ok' "$($pressed.Count) things in the menu pressed, $Rounds times over, in all modes and sizes"
Say 'see' "menu: $($now.MB) MB, $($now.Handles) handles, $($now.Threads) threads, $($now.Gdi) GDI, $($now.User) USER; before $($base.MB) MB, $($base.Handles), $($base.Threads), $($base.Gdi), $($base.User)"
if ($now.MB -gt $base.MB + 6 -or $now.MB -gt 60) { throw "memory grows: $($base.MB) to $($now.MB) MB" }
if ($now.Handles -gt $base.Handles + 25 -or $now.Threads -gt $base.Threads + 6) { throw "handles or threads grow: $($base.Handles) to $($now.Handles), $($base.Threads) to $($now.Threads)" }
if ($now.Gdi -gt $base.Gdi + 3 -or $now.User -gt $base.User + 3) { throw "drawing parts grow: $($base.Gdi) to $($now.Gdi), $($base.User) to $($now.User)" }

# one that only stands there, with everything shown
$left = $Rest - ((Get-Date) - $quietAt).TotalSeconds
if ($left -gt 0) { Start-Sleep $left }
Alive 'hat' 'after a rest'
$end = Uses 'hat'; $seconds = ((Get-Date) - $quietAt).TotalSeconds
$cpu = [math]::Round(100 * ($end.Cpu - $quiet.Cpu) / $seconds, 1)
Say 'see' "at rest for $([int]$seconds) s: $cpu% of one core, $($end.MB) MB, $($end.Handles) handles, $($end.Threads) threads, $($end.Gdi) GDI; before $($quiet.MB) MB, $($quiet.Handles), $($quiet.Threads), $($quiet.Gdi)"
if ($cpu -gt 12) { throw "uses $cpu% of one core at rest" }
if ($end.MB -gt $quiet.MB + 4 -or $end.Handles -gt $quiet.Handles + 15 -or $end.Threads -gt $quiet.Threads + 4 -or $end.Gdi -gt $quiet.Gdi + 3) { throw 'grows at rest' }

# what went over the network
# Only what a copy opens itself: the lookup of a name is made by Windows, and is not seen here.
foreach ($name in 'hat', 'junk', 'long', 'extreme') {
    $with = [Trial]::Seen($copies[$name].Id)
    if ($with) { throw "with the tinfoil hat on, ${name}: $($with -join ', ')" }
}
$without = [Trial]::Seen($copies.menu.Id)
if (-not $without) { throw 'without the hat no connection was seen, so the look at connections says nothing' }
$odd = $without | Where-Object { $_ -notmatch '^to \S+ 443$' }
if ($odd) { throw "something else than HTTPS: $($odd -join ', ')" }
if ([Trial]::Looks -lt 100) { throw "only $([Trial]::Looks) looks at the connections" }
Say 'ok' "tinfoil hat: no connection in $([Trial]::Looks) looks; without it only HTTPS, to $($without.Count) places, and no open port"

foreach ($name in 'menu', 'hat', 'first') {
    [Trial]::PostMessageW((Handle $name), 0x10, 0, 0) | Out-Null
    if (-not $copies[$name].WaitForExit(8000)) { throw "$name does not end when it is closed" }
}
Say 'ok' "all end when they are closed; $([int]((Get-Date) - $began).TotalSeconds) s"
Say 'DONE' ''
