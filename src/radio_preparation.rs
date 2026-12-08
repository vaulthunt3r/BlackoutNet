//! Explicit, disruptive adapter preparation; never called by inventory/polling.
//! Scripts are embedded in the executable, not loaded from writable sidecar files.
use crate::{network::{Adapter, Mode}, topology};
use serde::Serialize;
use std::{io::{BufRead, BufReader}, os::windows::process::CommandExt, process::{Command, Stdio}, time::{Duration, Instant}};

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Device { guid: String, id: String }
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Plan { selected: String, hosted: bool, devices: Vec<Device> }
fn guid(value: &str) -> bool {
    value.len() == 36 && value.bytes().enumerate().all(|(i,b)| if [8,13,18,23].contains(&i) {b==b'-'} else {b.is_ascii_hexdigit()})
}
fn plan(selected: &str, mode: Mode, adapters: &[Adapter], nodes: &[topology::Node]) -> Result<Plan,String> {
    if !guid(selected) || adapters.is_empty() || adapters.len()>16 || adapters.iter().filter(|a|a.id.eq_ignore_ascii_case(selected)).count()!=1 {
        return Err("Choose an available Wi-Fi adapter before preparation.".into());
    }
    let mut devices=Vec::new();
    for adapter in adapters {
        if !guid(&adapter.id) || devices.iter().any(|d: &Device|d.guid.eq_ignore_ascii_case(&adapter.id)) {return Err("Ambiguous Wi-Fi adapter identity.".into());}
        let matched:Vec<_>=nodes.iter().filter(|n|n.guid.eq_ignore_ascii_case(&adapter.id)).collect();
        if matched.len()!=1 || !["PCI\\","USB\\","SD\\"].iter().any(|p|matched[0].instance.to_ascii_uppercase().starts_with(p)) {
            return Err("Could not safely identify the physical Wi-Fi adapter.".into());
        }
        devices.push(Device{guid:adapter.id.clone(),id:matched[0].instance.clone()});
    }
    Ok(Plan{selected:selected.into(),hosted:mode==Mode::Hosted,devices})
}
pub fn needed(selected: &str, mode: Mode) -> Result<bool,String> {
    let nodes=topology::nodes()?;
    let physical:Vec<_>=nodes.iter().filter(|n|n.guid.eq_ignore_ascii_case(selected)).collect();
    if physical.len()!=1{return Ok(true)}
    let kind=if mode==Mode::Hosted {"\\vwifimp_sap\\"} else {"\\vwifimp_wfd\\"};
    let virtuals:Vec<_>=nodes.iter().filter(|n|n.instance.to_ascii_lowercase().contains(kind)).collect();
    Ok(virtuals.is_empty() || virtuals.iter().any(|n|!topology::is_child(n.devinst,physical[0].devinst)))
}
fn base64(bytes: &[u8]) -> String {
    const TABLE:&[u8]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out=String::new();
    for c in bytes.chunks(3) {
        let n=((c[0] as u32)<<16)|((c.get(1).copied().unwrap_or(0) as u32)<<8)|c.get(2).copied().unwrap_or(0) as u32;
        for i in 0..4 {out.push(if i>c.len(){'='}else{TABLE[((n>>(18-i*6))&63) as usize] as char});}
    }
    out
}
fn encoded(text: &str) -> String { base64(&text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()) }
pub fn prepare(selected: &str, mode: Mode, adapters: &[Adapter], events:std::sync::mpsc::Sender<crate::network::Event>) -> Result<(),String> {
    if !crate::privileges::is_elevated()? {return Err("Adapter switching requires administrator permission.".into())}
    let plan=plan(selected,mode,adapters,&topology::nodes()?)?;
    let script=format!("$plan64='{}';$watch64='{}';\n{}",base64(&serde_json::to_vec(&plan).map_err(|e|e.to_string())?),encoded(include_str!("restore_radio.ps1")),include_str!("prepare_radio.ps1"));
    let root=std::env::var_os("SystemRoot").unwrap_or_else(||r"C:\Windows".into());
    let mut child=Command::new(std::path::PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .args(["-NoProfile","-NonInteractive","-EncodedCommand",&encoded(&script)])
        .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
    let stdout=child.stdout.take().ok_or("Preparation output is unavailable.")?;
    let progress_events=events.clone();
    let reader=std::thread::spawn(move||{
        let mut output=String::new();
        let mut preparation_status=crate::progress::Status::Active;
        for line in BufReader::new(stdout).lines().take(128).map_while(Result::ok) {
            if let Some((index,status,message))=parse_progress(&line) {if index==1 {preparation_status=status;}crate::network::startup_step(&events,index,status,&message);}
            else if output.len()<8192 {output.push_str(&line.chars().take(2048).collect::<String>());output.push('\n');}
        }
        (output,preparation_status)
    });
    let deadline=Instant::now()+Duration::from_secs(115);
    let status=loop {
        if let Some(s)=child.try_wait().map_err(|e|e.to_string())? {break s}
        if Instant::now()>=deadline {let _=child.kill();let _=child.wait();return Err("Adapter preparation timed out. Recovery has been requested; check Wi-Fi in Windows before retrying.".into())}
        std::thread::sleep(Duration::from_millis(100));
    };
    let (message,preparation_status)=reader.join().unwrap_or_else(|_|(String::new(),crate::progress::Status::Active));
    if !status.success(){
        // Even a hard preparation-process crash must show recovery separately.
        // The independent watchdog restores devices; this observer only reads state.
        if preparation_status==crate::progress::Status::Active {crate::network::startup_step(&progress_events,1,crate::progress::Status::Failed,"Preparation was interrupted before completion.");}
        crate::network::startup_step(&progress_events,2,crate::progress::Status::Active,"Confirming Wi-Fi recovery after the interrupted preparation…");
        let recovery_deadline=Instant::now()+Duration::from_secs(30);
        let restored=loop {
            if crate::network::adapter_connections().is_ok_and(|now|connections_restored(adapters,&now)){break true}
            if Instant::now()>=recovery_deadline{break false}
            std::thread::sleep(Duration::from_millis(300));
        };
        crate::network::startup_step(&progress_events,2,if restored{crate::progress::Status::Done}else{crate::progress::Status::Failed},if restored{"Wi-Fi adapters and the previous connection are available again."}else{"Windows has not confirmed Wi-Fi recovery. Check the adapter status in Windows."});
        return Err(if message.trim().is_empty(){"Windows could not prepare the selected adapter.".into()}else{message.trim().chars().take(1500).collect()})
    }
    Ok(())
}
fn connections_restored(before:&[Adapter],now:&[Adapter])->bool {
    before.iter().all(|old|now.iter().any(|new|old.id.eq_ignore_ascii_case(&new.id)&&(!old.connected||new.connected)))
}
fn parse_progress(line:&str)->Option<(usize,crate::progress::Status,String)>{
    let mut fields=line.strip_prefix("BN_PROGRESS|")?.splitn(3,'|');
    let index:usize=fields.next()?.parse().ok()?;if !(1..=2).contains(&index){return None}
    let status=match fields.next()? {"active"=>crate::progress::Status::Active,"done"=>crate::progress::Status::Done,"failed"=>crate::progress::Status::Failed,_=>return None};
    Some((index,status,fields.next()?.chars().take(1500).collect()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn recovery_requires_every_adapter_and_previous_connection(){
        let a=Adapter{id:"intel".into(),connected:true,..Default::default()};let b=Adapter{id:"ralink".into(),..Default::default()};
        assert!(!connections_restored(&[a.clone(),b.clone()],std::slice::from_ref(&a)));
        assert!(!connections_restored(&[a.clone(),b.clone()],&[Adapter{connected:false,..a.clone()},b.clone()]));
        assert!(connections_restored(&[a.clone(),b.clone()],&[a,b]));
    }
    #[test] fn refuses_unknown_duplicate_and_nonphysical_devices(){
        let id="11111111-2222-4333-8444-555555555555";
        let a=Adapter{id:id.into(),..Default::default()};
        let mut n=topology::Node{guid:id.into(),instance:"USB\\VID_148F&PID_7601\\1.0".into(),devinst:1};
        assert!(plan(id,Mode::Hosted,&[a.clone()],std::slice::from_ref(&n)).is_ok());
        assert!(plan("bad';start-process cmd",Mode::Hosted,&[a.clone()],std::slice::from_ref(&n)).is_err());
        assert!(plan(id,Mode::Hosted,&[a.clone(),a.clone()],std::slice::from_ref(&n)).is_err());
        assert!(plan(id,Mode::Hosted,&[a.clone()],&[]).is_err());
        n.instance="ROOT\\NET\\VPN".into();assert!(plan(id,Mode::Hosted,&[a],&[n]).is_err());
    }
    #[test] fn encodes_plan_as_data(){
        assert_eq!(base64(b"f"),"Zg==");assert_eq!(base64(b"fo"),"Zm8=");assert_eq!(base64(b"foo"),"Zm9v");
        assert_eq!(encoded("A"),"QQA=");
    }
}
