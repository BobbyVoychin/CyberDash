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
"The driver and its reading parts are in $to"
