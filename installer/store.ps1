# Packs CyberDash for the Microsoft Store: target\store\CyberDash-<version>-store.msix
# Needs Rust and the Windows SDK. Nothing in it needs admin rights, and it
# holds no driver and no helper. It is not signed: the Store does that, and Windows opens it only from there.
# -Icons takes a folder of pictures that are made already, instead of making them here.
# Name and publisher are the ones the Store gave the app. They must match it exactly.
param([string]$Icons, [string]$Name = 'BobbyVoychin.CyberDash', [string]$Publisher = 'CN=6F9261C7-8E95-40A5-B61A-4ABBA33135E6')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$to = "$root\target\store"
$files = "$to\files"
if (Test-Path $to) { Remove-Item $to -Recurse -Force }
New-Item -ItemType Directory $files | Out-Null

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw 'The Windows SDK is not here' }
function Run($tool) {
    $said = & "$($sdk.DirectoryName)\$tool.exe" @args
    if ($LASTEXITCODE) { $said; throw "$tool failed" }
}

if ($Icons) {
    # pictures and nothing else
    $all = Get-ChildItem $Icons
    if (-not $all -or ($all | Where-Object Extension -ne '.png')) { throw 'Not a folder of icons' }
    $all | Copy-Item -Destination $files
}
Push-Location $root
try {
    $version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
    cargo build --release --locked --quiet
    if ($LASTEXITCODE) { throw 'No program' }
    if (-not $Icons) {
        cargo run --release --locked --quiet --example picture -- $files store
        if ($LASTEXITCODE) { throw 'No icons' }
    }
} finally { Pop-Location }

Copy-Item "$root\target\release\cyberdash.exe" "$files\CyberDash.exe"
Copy-Item "$root\LICENSE" "$files\LICENSE.txt"
Copy-Item "$root\LICENSE-ADDITIONS.md" "$files\LICENSE-ADDITIONS.txt"
Copy-Item "$root\THIRD-PARTY.md" $files
Copy-Item "$root\assets\fonts\UFL.txt" "$files\Ubuntu-font-licence.txt"
$manifest = [IO.File]::ReadAllText("$PSScriptRoot\store.xml").Replace('{NAME}', $Name).Replace('{PUBLISHER}', $Publisher).Replace('{VERSION}', $version)
[IO.File]::WriteAllText("$files\AppxManifest.xml", $manifest)

# the list of icons in all sizes, so Windows takes the right one for each screen
Run makepri createconfig /cf "$to\icons.xml" /dq en-GB /pv 10.0.0 /o
# all sizes in one package, not one package for each
$list = [IO.File]::ReadAllText("$to\icons.xml") -replace '(?s)<packaging>.*?</packaging>', ''
[IO.File]::WriteAllText("$to\icons.xml", $list)
Run makepri new /pr $files /cf "$to\icons.xml" /mn "$files\AppxManifest.xml" /of "$files\resources.pri" /o
Run makeappx pack /d $files /p "$to\CyberDash-$version-store.msix" /o
Get-Item "$to\CyberDash-$version-store.msix" | ForEach-Object { "{0}: {1:n0} bytes, SHA-256 {2}" -f $_.Name, $_.Length, (Get-FileHash $_).Hash.ToLower() }
