use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
pub fn collect() -> Result<String, String> {
    // Read-only, fixed script: no passwords, no netsh profile export, no network changes.
    let script = r#"
$OutputEncoding=[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$ErrorActionPreference='Continue'
'=== Adapters ==='
Get-NetAdapter -IncludeHidden | Select-Object Name,InterfaceDescription,Status,InterfaceGuid,DriverVersion,DriverDate | Format-List
'=== Services ==='
Get-Service WlanSvc,SharedAccess,LanmanServer,FDResPub,fdPHost | Format-Table Name,Status,StartType
'=== Network addresses and profiles ==='
Get-NetIPAddress -AddressFamily IPv4 | Select-Object InterfaceAlias,InterfaceIndex,IPAddress,PrefixLength | Format-Table
Get-NetConnectionProfile | Select-Object InterfaceAlias,InterfaceIndex,NetworkCategory,IPv4Connectivity | Format-Table
'=== SMB listener and existing shares ==='
Get-NetTCPConnection -LocalPort 445 -State Listen -ErrorAction SilentlyContinue | Select-Object LocalAddress,LocalPort,State | Format-Table
Get-SmbShare -ErrorAction SilentlyContinue | Where-Object {-not $_.Special} | Select-Object Name | Format-Table
'=== SMB firewall rules (enabled, profile, action, scope) ==='
Get-NetFirewallRule -Name '*SMB*' -ErrorAction SilentlyContinue | ForEach-Object {
 $rule=$_; $address=$rule | Get-NetFirewallAddressFilter
 [pscustomobject]@{Name=$rule.Name;Enabled=$rule.Enabled;Profile=$rule.Profile;Direction=$rule.Direction;Action=$rule.Action;LocalAddress=$address.LocalAddress -join ',';RemoteAddress=$address.RemoteAddress -join ','}
} | Format-List
'=== Wi-Fi power saving on AC and battery ==='
powercfg /query SCHEME_CURRENT 19cbb8fa-5279-450e-9fac-8a3d5fedd0c1
'=== Recent suspend, resume and power source events ==='
Get-WinEvent -FilterHashtable @{LogName='System';ProviderName='Microsoft-Windows-Kernel-Power';Id=42,107,105,109;StartTime=(Get-Date).AddDays(-2)} -MaxEvents 12 -ErrorAction SilentlyContinue | Select-Object TimeCreated,Id,Message | Format-List
'=== Recent authentication / connection failures ==='
Get-WinEvent -FilterHashtable @{LogName='Microsoft-Windows-WLAN-AutoConfig/Operational';Id=20021,8002,8003,11006;StartTime=(Get-Date).AddDays(-2)} -MaxEvents 15 -ErrorAction SilentlyContinue | Select-Object TimeCreated,Id,Message | Format-List
"#;
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x08000000)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Drain pipes concurrently: diagnostic output must not deadlock a full pipe.
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = thread::spawn(move || {
        use std::io::Read;
        let mut s = Vec::new();
        let _ = stdout.read_to_end(&mut s);
        s
    });
    let err = thread::spawn(move || {
        use std::io::Read;
        let mut s = Vec::new();
        let _ = stderr.read_to_end(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Diagnostics timed out after 20 seconds.".into());
        }
        thread::sleep(Duration::from_millis(100));
    }
    let a = out.join().map_err(|_| "Could not read the report.")?;
    let b = err.join().map_err(|_| "Could not read the report.")?;
    Ok(format!(
        "{}\n{}",
        String::from_utf8_lossy(&a),
        String::from_utf8_lossy(&b)
    ))
}
