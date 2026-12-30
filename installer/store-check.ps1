# Runs Microsoft's own check, the Windows App Certification Kit, on the package for the Store.
# Made for a throwaway GitHub machine: it needs admin rights and makes that machine trust a test signature.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Only for GitHub: this would make your own PC trust a test signature.' }
$kits = "${env:ProgramFiles(x86)}\Windows Kits\10"
$check = "$kits\App Certification Kit\appcert.exe"
if (-not (Test-Path $check)) { throw 'The Windows App Certification Kit is not here' }
$sign = Get-ChildItem "$kits\bin\10.*\x64\signtool.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1

$to = "$PSScriptRoot\..\target\store-check"
New-Item -ItemType Directory -Force $to | Out-Null
$to = (Resolve-Path $to).Path
$package = "$to\signed.msix"
Copy-Item (Get-Item "$PSScriptRoot\..\target\store\*.msix") $package

# the signature must name the same publisher as the package
[xml]$manifest = Get-Content "$PSScriptRoot\..\target\store\files\AppxManifest.xml"
# signed by nobody real, only so that Windows installs it for the check
$who = New-SelfSignedCertificate -Type Custom -Subject $manifest.Package.Identity.Publisher -KeyUsage DigitalSignature -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
Export-Certificate -Cert $who -FilePath "$to\test.cer" | Out-Null
Import-Certificate -FilePath "$to\test.cer" -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
& $sign.FullName sign /fd SHA256 /sha1 $who.Thumbprint $package
if ($LASTEXITCODE) { throw 'It could not be signed' }

& $check reset | Out-Null
& $check test -appxpackagepath $package -reportoutputpath "$to\report.xml"
if (-not (Test-Path "$to\report.xml")) { throw 'The check wrote no report' }
[xml]$report = Get-Content "$to\report.xml"
foreach ($t in $report.SelectNodes('//TEST')) {
    $result = $t.SelectSingleNode('RESULT').InnerText.Trim()
    "{0,-10} {1}{2}" -f $result, $t.NAME, $(if ($t.OPTIONAL -eq 'TRUE') { ' (optional)' })
    if ($result -ne 'PASS') { $t.SelectNodes('MESSAGES/MESSAGE') | ForEach-Object { "           $($_.TEXT)" } }
}
"Overall: $($report.REPORT.OVERALL_RESULT)"
if ($report.REPORT.OVERALL_RESULT -eq 'FAIL') { exit 1 }
