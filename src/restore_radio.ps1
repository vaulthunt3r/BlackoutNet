# Embedded recovery worker. Its plan contains only initially enabled WLAN devices.
$ErrorActionPreference='Stop'
$plan=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($plan64)) | ConvertFrom-Json
$ready=[Threading.EventWaitHandle]::OpenExisting($plan.Token+'-ready')
$restore=[Threading.EventWaitHandle]::OpenExisting($plan.Token+'-restore')
$parentProcess=Get-Process -Id $plan.Parent
$null=$parentProcess.Handle
if($parentProcess.ProcessName -ne 'powershell'){throw 'Unexpected preparation process.'}
$physical=@(Get-NetAdapter -Physical)
foreach($device in $plan.Devices){
 $match=@($physical | Where-Object {[guid]$_.InterfaceGuid -eq [guid]$device.Guid -and $_.PnPDeviceID -eq $device.Id -and $_.Status -ne 'Disabled'})
 if($match.Count -ne 1 -or $device.Id -notmatch '^(PCI|USB|SD)\\'){throw 'Recovery identity did not match.'}
}
$null=$ready.Set()
$deadline=[DateTime]::UtcNow.AddSeconds(60)
while(!$parentProcess.HasExited -and !$restore.WaitOne(100)){
 if([DateTime]::UtcNow -ge $deadline){
  # Stop further mutations before recovery. Only our preparation child is stopped.
  $parentProcess.Kill(); $parentProcess.WaitForExit(); break
 }
}
$failed=$false
foreach($device in $plan.Devices){
 try{
  $pnp=Get-PnpDevice -InstanceId $device.Id -PresentOnly -ErrorAction Stop
  if($pnp.Status -ne 'OK'){
   $null=& "$env:SystemRoot\System32\pnputil.exe" /enable-device $device.Id 2>&1
   if((Get-PnpDevice -InstanceId $device.Id -PresentOnly).Status -ne 'OK'){throw 'Adapter recovery failed.'}
  }
 }catch{$failed=$true}
}
$ready.Dispose();$restore.Dispose()
if($failed){exit 1}
exit 0
