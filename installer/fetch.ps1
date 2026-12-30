# Fetches the signed driver and its reading parts from their maker, for the optional CPU temperature.
# The exact files are pinned here: anything else stops the build.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$to = "$PSScriptRoot\..\target\parts"
New-Item -ItemType Directory -Force $to | Out-Null
$files = @(
    @{ Name = 'PawnIO_setup.exe'; From = 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe'
       Hash = '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032' }
    @{ Name = 'modules.zip'; From = 'https://github.com/namazso/PawnIO.Modules/releases/download/0.2.12/release_0_2_12.zip'
       Hash = '09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d' }
)
foreach ($f in $files) {
    $path = "$to\$($f.Name)"
    if (-not (Test-Path $path)) { Invoke-WebRequest $f.From -OutFile $path -UseBasicParsing }
    if ((Get-FileHash $path).Hash -ne $f.Hash) { Remove-Item $path; throw "$($f.Name) is not the file we checked" }
}
Expand-Archive "$to\modules.zip" "$to\modules" -Force

# The licences of the driver (GPL) and its reading parts (LGPL) want their source to come along.
# A commit number is a checksum of all its files, so git takes nothing else.
$source = "$to\source"
if (Test-Path $source) { Remove-Item $source -Recurse -Force }
foreach ($s in @(
    @{ Repo = 'PawnIO'; Commit = '5cdf470831fdfff3f7f1d06363ca6b230f3bf35a'; To = "$source\PawnIO" }
    @{ Repo = 'PawnPP'; Commit = 'e64e4c37b2d8ba0d8ee57205faf8183aee12c438'; To = "$source\PawnIO\PawnPP" }
    @{ Repo = 'PawnIO.Modules'; Commit = '40a95f0c812b09f78e05b2d5aa4614cbcef67b0a'; To = "$source\PawnIO.Modules" }
)) {
    git init --quiet $s.To
    git -C $s.To fetch --quiet --depth 1 "https://github.com/namazso/$($s.Repo)" $s.Commit
    if ($LASTEXITCODE) { throw "No source of $($s.Repo)" }
    git -C $s.To -c advice.detachedHead=false checkout --quiet FETCH_HEAD
    if ($LASTEXITCODE) { throw "No source of $($s.Repo)" }
    Remove-Item "$($s.To)\.git" -Recurse -Force
}
# the compiler, a general tool with its own page: https://github.com/compuphase/pawn
Remove-Item "$source\PawnIO.Modules\_pawn" -Recurse -Force
Compress-Archive "$source\*" "$to\PawnIO-source.zip" -Force
"The driver, its reading parts and their source are in $to"
