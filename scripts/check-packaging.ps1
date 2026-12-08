param([string]$Version='0.4.25',[string]$PreviousVersion='0.4.24',[string]$DistributionRoot,[string]$PreviousDistributionRoot,[string]$ResultsDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
if(!$DistributionRoot){$DistributionRoot=Join-Path $root 'dist'}
if(!$PreviousDistributionRoot){$PreviousDistributionRoot=Join-Path $root 'dist'}
$DistributionRoot=[IO.Path]::GetFullPath($DistributionRoot,$root)
$PreviousDistributionRoot=[IO.Path]::GetFullPath($PreviousDistributionRoot,$root)
$results=if($ResultsDirectory){$ResultsDirectory}else{Join-Path $root ('checks/release-'+$Version.Replace('.',''))}
$results=[IO.Path]::GetFullPath($results,$root)
$run=Join-Path $results ('install-check-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force -Path $run | Out-Null
$installed=Join-Path $run 'Installed app'
$portable=Join-Path $run 'Portable app'
$qa=Join-Path $results ('BlackoutNet-'+$Version+'-Setup-QA.exe')
$setup=Join-Path $DistributionRoot ('release-'+$Version+'/BlackoutNet-'+$Version+'-Setup-x64.exe')
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BlackoutNetPackagingQA'
if(Test-Path -LiteralPath $key){throw 'A previous QA installation exists. Inspect it before rerunning.'}
$machine=[Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine,[Microsoft.Win32.RegistryView]::Registry32)
$runtimeKey=$machine.OpenSubKey('SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}')
$runtimeVersion=if($runtimeKey){$runtimeKey.GetValue('pv')}
if($runtimeKey){$runtimeKey.Dispose()};$machine.Dispose()
if(!$runtimeVersion -or $runtimeVersion -eq '0.0.0.0'){throw 'This test requires an already installed runtime; it must not install or remove shared WebView2.'}
$checks=[Collections.Generic.List[string]]::new()
Add-Type -TypeDefinition @'
using System.IO;
using System.Threading.Tasks;
public static class PackagingFileLock {
 public static Task Hold(string path, int milliseconds) {
  var file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read);
  return Task.Run(async () => { try { await Task.Delay(milliseconds); } finally { file.Dispose(); } });
 }
}
'@
function Assert($condition,$message){if(!$condition){throw $message};$checks.Add($message)}
function Run($exe,$arguments,[int]$expected=0){
 # -Wait waits for the process tree, including Windows installer child processes.
 # Waiting only on the initial PID can inspect the files before installation completes.
 $p=Start-Process -FilePath $exe -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
 if($p.ExitCode -ne $expected){throw "Exit $($p.ExitCode), expected ${expected}: $exe"}
}
function Probe($folder,$expectedMode){
 $report=Join-Path $folder 'layout-check.json'
 Run (Join-Path $folder 'BlackoutNet.exe') ('--check-package-layout "'+$report+'"')
 $layout=Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
 Assert ($layout.mode -eq $expectedMode) "$expectedMode mode detected by native executable"
 $expectedData=if($expectedMode -eq 'installed'){Join-Path $env:LOCALAPPDATA 'BlackoutNet/data'}else{Join-Path $folder 'data'}
 Assert ([IO.Path]::GetFullPath($layout.data_directory) -eq [IO.Path]::GetFullPath($expectedData)) "$expectedMode uses the expected data folder"
 Assert ($layout.webview_directory -eq (Join-Path $layout.data_directory 'webview')) "$expectedMode keeps WebView cache in its data folder"
}
$profileSettings=Join-Path $env:LOCALAPPDATA 'BlackoutNet/data/settings.json'
$profileBefore=if(Test-Path -LiteralPath $profileSettings){(Get-FileHash -LiteralPath $profileSettings).Hash}else{'absent'}
$errorMessage=$null
try {
 Run $qa ('/S /MODE=install /DESKTOP=1 /D='+$installed)
 Assert (Test-Path -LiteralPath (Join-Path $installed 'installed.mode')) 'Installed marker written'
 Assert (!(Test-Path -LiteralPath (Join-Path $installed 'portable.mode'))) 'Installed copy has no portable marker'
 Assert ((Get-FileHash -LiteralPath (Join-Path $installed 'LICENSE')).Hash -eq (Get-FileHash -LiteralPath (Join-Path $root 'LICENSE')).Hash) 'Installed copy includes the project license'
 Assert ((Get-ItemProperty -LiteralPath $key).DisplayVersion -eq $Version) 'Windows uninstall registration contains the release version'
 $startLink=Join-Path $env:APPDATA 'Microsoft/Windows/Start Menu/Programs/BlackoutNet Packaging QA/BlackoutNet.lnk'
 $desktopLink=Join-Path ([Environment]::GetFolderPath('Desktop')) 'BlackoutNet Packaging QA.lnk'
 Assert (Test-Path -LiteralPath $startLink) 'Start menu shortcut created'
 Assert (Test-Path -LiteralPath $desktopLink) 'Optional desktop shortcut created'
 Probe $installed 'installed'
 # Upgrade a previous-version executable and preserve user-added files byte for byte.
 Copy-Item -LiteralPath (Join-Path $PreviousDistributionRoot ('BlackoutNet-'+$PreviousVersion+'/BlackoutNet.exe')) -Destination (Join-Path $installed 'BlackoutNet.exe') -Force
 Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value $PreviousVersion
 Set-Content -LiteralPath (Join-Path $installed 'keep-user-file.txt') -Value 'Do not remove this file.'
 New-Item -ItemType Directory -Force -Path (Join-Path $installed 'data') | Out-Null
 Set-Content -LiteralPath (Join-Path $installed 'data/settings.json') -Value '{"packaging_fixture":true}'
 $fixtureHash=(Get-FileHash -LiteralPath (Join-Path $installed 'data/settings.json')).Hash
 $fileLock=[PackagingFileLock]::Hold((Join-Path $installed 'BlackoutNet.exe'),3000)
 Run $qa ('/S /MODE=install /D='+$installed)
 Assert $fileLock.IsCompleted 'Upgrade tolerates a temporary Windows file lock'
 Assert ((Get-ItemProperty -LiteralPath $key).DisplayVersion -eq $Version) 'Upgrade updates uninstall version'
 Assert ((Get-FileHash -LiteralPath (Join-Path $installed 'BlackoutNet.exe')).Hash -eq (Get-FileHash -LiteralPath (Join-Path $DistributionRoot ('BlackoutNet-'+$Version+'/BlackoutNet.exe'))).Hash) 'Upgrade replaces the old executable'
 Assert ((Get-FileHash -LiteralPath (Join-Path $installed 'data/settings.json')).Hash -eq $fixtureHash) 'Upgrade preserves existing data'
 Run $qa ('/S /MODE=portable /D='+$installed) 2
 Assert (Test-Path -LiteralPath (Join-Path $installed 'installed.mode')) 'Changing installation mode in place is rejected'
 # Use the production portable branch: no registry writes and no runtime execution.
 Run $setup ('/S /MODE=portable /D='+$portable)
 Assert (Test-Path -LiteralPath (Join-Path $portable 'portable.mode')) 'Production setup extracts a portable copy'
 Assert (!(Test-Path -LiteralPath (Join-Path $portable 'Uninstall.exe'))) 'Portable copy has no uninstaller'
 Assert (Test-Path -LiteralPath (Join-Path $portable 'LICENSE')) 'Portable setup includes the project license'
 Assert ((Get-FileHash -LiteralPath (Join-Path $portable 'prerequisites/MicrosoftEdgeWebView2RuntimeInstallerX64.exe')).Hash -eq '1C401B327FBC7BB9731B4E350A2194F083CBC3EDE46508D52E1CAE6610A39BEA') 'Extracted offline runtime matches the verified Microsoft package'
 Probe $portable 'portable'
 $webviewReport=Join-Path $portable 'webview-check.json'
 Run (Join-Path $portable 'BlackoutNet.exe') ('--check-packaged-webview "'+$webviewReport+'"')
 $webview=Get-Content -LiteralPath $webviewReport -Raw | ConvertFrom-Json
 Assert ($webview.page.title -eq 'BlackoutNet' -and $webview.page.rendered -and $webview.page.stylesheets -gt 0) 'Bundled UI renders in a hidden native WebView2 window'
 Assert ($webview.page.url -notmatch ':1420') 'Native release uses bundled assets, not a development server'
 Assert (Test-Path -LiteralPath $webview.layout.webview_directory) 'Portable native WebView2 creates its cache beside the app'
 New-Item -ItemType Directory -Force -Path (Join-Path $portable 'data') | Out-Null
 Set-Content -LiteralPath (Join-Path $portable 'data/settings.json') -Value '{"portable_fixture":true}'
 $portableHash=(Get-FileHash -LiteralPath (Join-Path $portable 'data/settings.json')).Hash
 Run $qa ('/S /MODE=portable /D='+$portable)
 Assert ((Get-FileHash -LiteralPath (Join-Path $portable 'data/settings.json')).Hash -eq $portableHash) 'Portable update preserves data (isolated QA mutex)'
 $runner=Join-Path $run 'Uninstall-QA.exe'
 Copy-Item -LiteralPath (Join-Path $installed 'Uninstall.exe') -Destination $runner
 Run $runner ('/S _?='+$installed)
 Assert (!(Test-Path -LiteralPath (Join-Path $installed 'BlackoutNet.exe'))) 'Uninstall removes the program'
 Assert (!(Test-Path -LiteralPath (Join-Path $installed 'LICENSE'))) 'Uninstall removes the installed license file'
 Assert (!(Test-Path -LiteralPath $key)) 'Uninstall removes its Windows entry'
 Assert (!(Test-Path -LiteralPath $startLink) -and !(Test-Path -LiteralPath $desktopLink)) 'Uninstall removes its installation shortcuts'
 Assert ((Get-FileHash -LiteralPath (Join-Path $installed 'data/settings.json')).Hash -eq $fixtureHash) 'Uninstall preserves user data'
 Assert (Test-Path -LiteralPath (Join-Path $installed 'keep-user-file.txt')) 'Uninstall preserves unknown user files'
 $profileAfter=if(Test-Path -LiteralPath $profileSettings){(Get-FileHash -LiteralPath $profileSettings).Hash}else{'absent'}
 Assert ($profileBefore -eq $profileAfter) 'Real installed profile settings remain unchanged'
} catch {$errorMessage=$_.Exception.Message; throw}
finally {
 [pscustomobject]@{version=$Version;run=$run;runtime=$runtimeVersion;checks=@($checks.ToArray());error=$errorMessage;cleanMachineRuntimeInstallTested=$false;networkOperationsPerformed=$false} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $results 'packaging-validation.json')
}
Write-Output ('Passed '+$checks.Count+' packaging checks. Report: '+(Join-Path $results 'packaging-validation.json'))
