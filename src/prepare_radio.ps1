# Embedded, bounded preparation. No credentials, driver options or ICS settings.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$plan=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($plan64)) | ConvertFrom-Json
$physical=@(Get-NetAdapter -Physical)
$devices=@()
foreach($device in $plan.Devices){
 $match=@($physical | Where-Object {[guid]$_.InterfaceGuid -eq [guid]$device.Guid -and $_.PnPDeviceID -eq $device.Id -and $_.Status -ne 'Disabled'})
 if($match.Count -ne 1 -or $device.Id -notmatch '^(PCI|USB|SD)\\'){throw 'The Wi-Fi adapter changed before preparation.'}
 $devices+=@($match[0])
}
$selected=@($devices | Where-Object {[guid]$_.InterfaceGuid -eq [guid]$plan.Selected})
if($selected.Count -ne 1){throw 'The selected Wi-Fi adapter is unavailable.'}
if(@(Get-NetAdapter -IncludeHidden | Where-Object {$_.PnPDeviceID -like '*\vwifimp*' -and $_.Status -eq 'Up'}).Count){throw 'Stop the other Wi-Fi hotspot or Direct session first.'}
$protected=@($devices | Where-Object Status -eq 'Up' | Select-Object -ExpandProperty InterfaceGuid)
$plan | Add-Member Parent $PID
$plan | Add-Member Token ('Local\BlackoutNet-Restore-'+[guid]::NewGuid().ToString('N'))
$ready=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::ManualReset,$plan.Token+'-ready')
$restore=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::ManualReset,$plan.Token+'-restore')
$watchPlan=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($plan | ConvertTo-Json -Compress -Depth 4)))
$watchCode='$plan64='''+$watchPlan+''';'+[Text.Encoding]::Unicode.GetString([Convert]::FromBase64String($watch64))
$watchEncoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($watchCode))
$watch=Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -WindowStyle Hidden -PassThru -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$watchEncoded)
$null=$watch.Handle
$problem=$null
try {
 if(!$ready.WaitOne(10000) -or $watch.HasExited){throw 'Adapter recovery could not be armed.'}
 [Console]::WriteLine('BN_PROGRESS|1|active|Temporarily disconnecting the other Wi-Fi adapters…')
 foreach($device in $devices){
  if([guid]$device.InterfaceGuid -eq [guid]$plan.Selected){continue}
  if($watch.HasExited){throw 'Recovery worker stopped.'}
  $null=& "$env:SystemRoot\System32\pnputil.exe" /disable-device $device.PnPDeviceID 2>&1
  if($LASTEXITCODE -ne 0){throw 'Windows could not temporarily disconnect the other Wi-Fi adapter.'}
 }
 if($watch.HasExited){throw 'Recovery worker stopped.'}
 [Console]::WriteLine('BN_PROGRESS|1|active|Restarting the selected Wi-Fi adapter…')
 $selected[0] | Restart-NetAdapter -Confirm:$false
 if($plan.Hosted){
  [Console]::WriteLine('BN_PROGRESS|1|active|Waiting for Windows to prepare the hotspot adapter…')
  Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class BlackoutHostedPreparation {
 [DllImport("wlanapi.dll")] static extern uint WlanOpenHandle(uint v,IntPtr r,out uint n,out IntPtr h);
 [DllImport("wlanapi.dll")] static extern uint WlanHostedNetworkInitSettings(IntPtr h,out int reason,IntPtr r);
 [DllImport("wlanapi.dll")] static extern uint WlanHostedNetworkQueryStatus(IntPtr h,out IntPtr s,IntPtr r);
 [DllImport("wlanapi.dll")] static extern uint WlanCloseHandle(IntPtr h,IntPtr r);
 [DllImport("wlanapi.dll")] static extern void WlanFreeMemory(IntPtr p);
 public static void Prepare(){
  uint v;IntPtr h;uint c=WlanOpenHandle(2,IntPtr.Zero,out v,out h);if(c!=0)throw new Exception("Opening WLAN: "+c);
  try {int reason;c=WlanHostedNetworkInitSettings(h,out reason,IntPtr.Zero);if(c!=0)throw new Exception("Preparing hotspot: "+c+", reason "+reason);
   for(int i=0;i<50;i++){IntPtr s;c=WlanHostedNetworkQueryStatus(h,out s,IntPtr.Zero);if(c==87 || c==5023){System.Threading.Thread.Sleep(200);continue;}if(c!=0)throw new Exception("Reading hotspot: "+c);int state;try{state=Marshal.ReadInt32(s);}finally{WlanFreeMemory(s);}if(state==1)return;if(state==2)throw new Exception("Another hotspot is running.");System.Threading.Thread.Sleep(200);}throw new Exception("Windows did not prepare the selected hotspot.");
  }finally{WlanCloseHandle(h,IntPtr.Zero);}
 }
}
'@
  [BlackoutHostedPreparation]::Prepare()
 }
 [Console]::WriteLine('BN_PROGRESS|1|done|The selected adapter is prepared.')
}catch{$problem=$_.Exception.GetBaseException().Message;[Console]::WriteLine('BN_PROGRESS|1|failed|'+$problem.Replace("`n",' ').Replace("`r",' '))}
finally {
 [Console]::WriteLine('BN_PROGRESS|2|active|Restoring the other Wi-Fi adapters…')
 $null=$restore.Set()
 if(!$watch.WaitForExit(30000) -or $watch.ExitCode -ne 0){$problem='Windows could not restore all Wi-Fi adapters. Check their state in Windows settings.'}
 $ready.Dispose();$restore.Dispose()
}
# Wait for connections that were up before preparation. VPN follows its Wi-Fi link.
[Console]::WriteLine('BN_PROGRESS|2|active|Waiting for the previous Wi-Fi connection to return…')
$restored=$false
for($i=0;$i -lt 60;$i++){
 $now=@(Get-NetAdapter -Physical)
 $enabled=@($plan.Devices | Where-Object {$id=$_.Guid;!@($now | Where-Object {[guid]$_.InterfaceGuid -eq [guid]$id -and $_.Status -ne 'Disabled'}).Count}).Count -eq 0
 $up=@($now | Where-Object Status -eq 'Up' | Select-Object -ExpandProperty InterfaceGuid)
 if($enabled -and @($protected | Where-Object {$_ -notin $up}).Count -eq 0){$restored=$true;break}
 Start-Sleep -Milliseconds 500
}
if(!$restored){$problem='Wi-Fi was re-enabled, but the previous connection has not returned. Reconnect in Windows, then try again.';[Console]::WriteLine('BN_PROGRESS|2|failed|'+$problem)}
else{[Console]::WriteLine('BN_PROGRESS|2|done|Wi-Fi adapters and the previous connection are restored.')}
if($problem){[Console]::WriteLine($problem);exit 1}
[Console]::WriteLine('Selected Wi-Fi adapter prepared; other adapters restored.')
