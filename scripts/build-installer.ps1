param([string]$Version='0.4.25',[switch]$QA,[string]$DistributionRoot,[string]$ResultsDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$deps=Get-Content -LiteralPath (Join-Path $root 'installer/dependencies.json') -Raw | ConvertFrom-Json
$toolDir=Join-Path $root '.tools/packaging'
New-Item -ItemType Directory -Force -Path $toolDir | Out-Null
function Get-VerifiedFile($Uri,$Path,$Hash) {
 if (!(Test-Path -LiteralPath $Path)) {
  & curl.exe -fL --retry 2 --connect-timeout 20 --max-time 300 $Uri -o $Path
  if ($LASTEXITCODE -ne 0) {throw "Download failed: $Uri"}
 }
 if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $Hash) {throw "Checksum mismatch: $Path. Do not use this file."}
}
$nsisArchive=Join-Path $toolDir ('nsis-'+$deps.nsis.version+'.zip')
Get-VerifiedFile $deps.nsis.url $nsisArchive $deps.nsis.sha256
$compiler=Join-Path $toolDir ('nsis-'+$deps.nsis.version+'/makensis.exe')
if (!(Test-Path -LiteralPath $compiler)) {Expand-Archive -LiteralPath $nsisArchive -DestinationPath $toolDir -Force}
$runtime=Join-Path $toolDir 'MicrosoftEdgeWebView2RuntimeInstallerX64.exe'
Get-VerifiedFile $deps.webview2.url $runtime $deps.webview2.sha256
$signature=Get-AuthenticodeSignature -LiteralPath $runtime
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$)') {throw 'WebView2 must have a valid Microsoft signature.'}
if(!$DistributionRoot){$DistributionRoot=Join-Path $root 'dist'}
if(!$ResultsDirectory){$ResultsDirectory=Join-Path $root ('checks/release-'+$Version.Replace('.',''))}
$DistributionRoot=[IO.Path]::GetFullPath($DistributionRoot,$root)
$ResultsDirectory=[IO.Path]::GetFullPath($ResultsDirectory,$root)
$payload=Join-Path $DistributionRoot ('BlackoutNet-'+$Version)
$release=Join-Path $DistributionRoot ('release-'+$Version)
New-Item -ItemType Directory -Force -Path $release | Out-Null
$output=if($QA){Join-Path $ResultsDirectory ('BlackoutNet-'+$Version+'-Setup-QA.exe')}else{Join-Path $release ('BlackoutNet-'+$Version+'-Setup-x64.exe')}
New-Item -ItemType Directory -Force -Path (Split-Path $output) | Out-Null
$arguments=@('/V2',('/DVERSION='+$Version),('/DROOT='+$root),('/DPAYLOAD='+$payload),('/DRUNTIME='+$runtime),('/DOUTPUT='+$output))
if ($QA) {$arguments+='/DQA'}
& $compiler @arguments (Join-Path $root 'installer/BlackoutNet.nsi')
if ($LASTEXITCODE -ne 0) {throw 'NSIS compilation failed.'}
Get-FileHash -LiteralPath $output -Algorithm SHA256 | Select-Object Path,Hash
