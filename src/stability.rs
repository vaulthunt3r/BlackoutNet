//! Explicit, restart-safe stability captures. Observes existing state; never controls Wi-Fi.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs::{self, OpenOptions}, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};

const LIMIT: u64 = 32 * 1024 * 1024;
static COMMAND: Mutex<()> = Mutex::new(());
static SAMPLE: Mutex<Option<(String, Value, Instant)>> = Mutex::new(None);

#[derive(Clone, Serialize, Deserialize)]
pub struct Status {
    pub id: String,
    pub started: String,
    pub finished: Option<String>,
    pub active: bool,
    pub directory: PathBuf,
    pub report: Option<PathBuf>,
    #[serde(default)] pub warning: Option<String>,
}
fn root() -> PathBuf { crate::settings::directory() }
fn folder(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.len()>80 || !id.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'-') {
        return Err("Invalid stability test identifier. Existing files were preserved.".into());
    }
    Ok(root.join("stability-tests").join(id))
}
pub(crate) fn atomic_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};
    let tmp=path.with_extension(format!("{}.tmp",std::process::id()));
    let mut file=OpenOptions::new().create(true).truncate(true).write(true).open(&tmp).map_err(|e|e.to_string())?;
    file.write_all(&serde_json::to_vec(value).map_err(|e|e.to_string())?).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;
    drop(file);
    use std::os::windows::ffi::OsStrExt;
    let wide=|p:&Path|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    if unsafe {MoveFileExW(wide(&tmp).as_ptr(),wide(path).as_ptr(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)}==0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}
fn load(root: &Path) -> Result<Option<Status>, String> {
    let data=match fs::read(root.join("stability-test.json")) {
        Ok(v)=>v, Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None), Err(e)=>return Err(e.to_string()),
    };
    let mut status:Status=serde_json::from_slice(&data).map_err(|e|format!("Could not read the saved stability test: {e}"))?;
    // Persisted paths are descriptive only; reconstruct every writable path.
    status.directory=folder(root,&status.id)?;
    status.report=status.directory.join("report.json").is_file().then(||status.directory.join("report.json"));
    status.warning=fs::read_to_string(status.directory.join("capture-warning.txt")).ok();
    Ok(Some(status))
}
pub fn status() -> Result<Option<Status>, String> { load(&root()) }
fn save(root: &Path, status: &Status) -> Result<(), String> {
    atomic_json(&status.directory.join("test.json"),status)?;
    atomic_json(&root.join("stability-test.json"),status)
}
fn start_at(root: &Path, seed: Value) -> Result<Status, String> {
    if load(root)?.is_some_and(|s|s.active) {return Err("A stability test is already recording.".into());}
    let id=format!("{}-{:08x}",chrono::Utc::now().format("%Y%m%dT%H%M%S"),rand::random::<u32>());
    let directory=folder(root,&id)?;
    fs::create_dir_all(&directory).map_err(|e|e.to_string())?;
    atomic_json(&directory.join("initial-state.json"),&seed)?;
    let status=Status{id,started:chrono::Utc::now().to_rfc3339(),finished:None,active:true,directory,report:None,warning:None};
    save(root,&status)?;
    Ok(status)
}
fn event_files(dir: &Path) -> Vec<PathBuf> {
    let mut files:Vec<_>=fs::read_dir(dir).into_iter().flatten().flatten().map(|e|e.path())
        .filter(|p|p.extension().is_some_and(|e|e=="jsonl")).collect();
    files.sort(); files
}
fn warning(dir: &Path, message: &str) {
    if let Ok(mut file)=OpenOptions::new().create_new(true).write(true).open(dir.join("capture-warning.txt")) {
        let _=file.write_all(message.as_bytes()); let _=file.sync_all();
    }
}
fn append_at(root: &Path, event: &Value, limit:u64) -> Result<(), String> {
    let Some(status)=load(root)? else {return Ok(())};
    if !status.active {return Ok(())}
    let role=event["role"].as_str().unwrap_or("");
    if !["ui","engine"].contains(&role) {return Ok(())}
    let pid=event["pid"].as_u64().ok_or("Missing process identifier")?;
    let mut bytes=serde_json::to_vec(event).map_err(|e|e.to_string())?;
    if bytes.len()>32*1024 {return Err("A diagnostic record exceeded 32 KiB.".into());}
    bytes.push(b'\n');
    let used:u64=event_files(&status.directory).iter().filter_map(|p|fs::metadata(p).ok()).map(|m|m.len()).sum();
    if used+bytes.len() as u64>limit {
        warning(&status.directory,"Recording reached its 32 MiB limit. Earlier events are preserved; finish this test and start a new one.");
        return Ok(());
    }
    // UI and engine have independent files. Never truncate previous-process evidence.
    let session=event["session"].as_str().filter(|s|s.len()<=100 && s.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'.'));
    let path=status.directory.join(format!("{}.jsonl",session.map(str::to_owned).unwrap_or_else(||format!("{role}-{pid}"))));
    let result=(||{
        let mut file=OpenOptions::new().create(true).append(true).open(path)?;
        file.write_all(&bytes)?; file.sync_data()
    })();
    if let Err(e)=result {warning(&status.directory,&format!("Some events could not be written: {e}"));return Err(e.to_string());}
    Ok(())
}
/// Called only after telemetry has scrubbed secrets. No telemetry calls from here.
pub(crate) fn record(event: &Value) { let _=append_at(&root(),event,LIMIT); }

pub fn observe(snapshot: &crate::network::Snapshot, environment: &crate::system::Environment, selected: &str, engine:bool, busy:bool) {
    let Ok(Some(status))=status() else {return};
    if !status.active {return}
    let mut network=snapshot.clone(); network.counters=None;
    let value=json!({"snapshot":network,"environment":environment,"selected_adapter":selected,"engine":engine,"busy":busy});
    let Ok(mut last)=SAMPLE.lock() else {return};
    if last.as_ref().is_none_or(|(id,v,t)|id!=&status.id || v!=&value || t.elapsed()>=Duration::from_secs(30)) {
        crate::telemetry::event("stability_sample",value.clone());
        *last=Some((status.id,value,Instant::now()));
    }
}

fn records(dir: &Path) -> (Vec<Value>, usize) {
    let mut result=vec![]; let mut unreadable=0;
    for path in event_files(dir) {
        let Ok(file)=fs::File::open(path) else {unreadable+=1;continue};
        for line in BufReader::new(file).lines() {
            match line.ok().and_then(|s|serde_json::from_str::<Value>(&s).ok()) {
                Some(v)=>result.push(v),None=>unreadable+=1,
            }
        }
    }
    result.sort_by(|a,b|a["time"].as_str().cmp(&b["time"].as_str()));
    (result,unreadable)
}
fn report_at(root: &Path, current: Value, windows: &str) -> Result<PathBuf,String> {
    let status=load(root)?.ok_or("Start a stability test first.")?;
    let (events,unreadable)=records(&status.directory);
    let read=|name:&str|fs::read(status.directory.join(name)).ok().and_then(|v|serde_json::from_slice::<Value>(&v).ok());
    let mut processes=std::collections::BTreeMap::new();
    for event in &events {
        let key=event["session"].as_str().map(str::to_owned).unwrap_or_else(||format!("{}:{}",event["role"].as_str().unwrap_or("?"),event["pid"]));
        let p=processes.entry(key).or_insert_with(||json!({"first_record":event["time"],"last_record":event["time"],"clean_exit_recorded":false}));
        p["last_record"]=event["time"].clone();
        if event["event"]=="session_ended" {p["clean_exit_recorded"]=json!(true);}
    }
    let report=json!({"kind":"blackoutnet-stability-test","version":env!("CARGO_PKG_VERSION"),"test":status,
        "exported":chrono::Utc::now().to_rfc3339(),"initial_state":read("initial-state.json"),"baseline_windows":read("baseline-windows.json"),
        "current_state":current,"windows":windows,"events":events,"processes":processes,"unreadable_records":unreadable,
        "interpretation":"An absent clean-exit record can mean a still-running process, a crash, power loss or incomplete capture. A user marker is an observation, not a proven cause. Gaps can include sleep. This report does not certify battery stability."});
    let path=status.directory.join("report.json");
    atomic_json(&path,&crate::telemetry::sanitized(report))?;
    Ok(path)
}
pub fn diagnostic_action(kind:&str, seed:Value) -> Result<Value,String> {
    let _guard=COMMAND.lock().map_err(|_|"Diagnostic recording is unavailable")?;
    let root=root();
    match kind {
        "stability_start"=>{
            let status=start_at(&root,crate::telemetry::sanitized(seed))?;
            crate::telemetry::event("stability_started",json!({"test_id":status.id}));
            let baseline=crate::diagnostics::collect().unwrap_or_else(|e|format!("Baseline diagnostics unavailable: {e}"));
            atomic_json(&status.directory.join("baseline-windows.json"),&crate::telemetry::sanitized(json!(baseline)))?;
            Ok(json!({"directory":status.directory}))
        }
        "stability_mark"=>{
            if !load(&root)?.is_some_and(|s|s.active){return Err("Start a stability test before marking a disconnect.".into())}
            crate::telemetry::event("user_observed_phone_disconnect",crate::telemetry::sanitized(seed));
            Ok(json!({"ok":true}))
        }
        "stability_finish" | "stability_export"=>{
            let mut status=load(&root)?.ok_or("Start a stability test first.")?;
            if kind=="stability_finish" && status.active {
                crate::telemetry::event("stability_finished",crate::telemetry::sanitized(seed.clone()));
                status.active=false;status.finished=Some(chrono::Utc::now().to_rfc3339());save(&root,&status)?;
            }
            let windows=crate::diagnostics::collect().unwrap_or_else(|e|format!("Windows diagnostics unavailable: {e}"));
            let path=report_at(&root,seed,&windows)?;
            Ok(json!({"path":path}))
        }
        "diagnostics"=>Ok(json!({"report":crate::telemetry::sanitized(json!(crate::diagnostics::collect()?))})),
        "export"=>{
            let windows=crate::diagnostics::collect().unwrap_or_else(|e|format!("Windows diagnostics unavailable: {e}"));
            let mut report=seed; report["sessions"]=crate::telemetry::recent();report["windows"]=json!(windows);
            let path=root.join(format!("diagnostics-{}.json",chrono::Utc::now().format("%Y%m%dT%H%M%S%.3f")));
            fs::create_dir_all(&root).map_err(|e|e.to_string())?;
            atomic_json(&path,&crate::telemetry::sanitized(report))?;
            Ok(json!({"path":path}))
        }
        _=>Err("Unknown diagnostic action.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {fn new()->Self {Self(std::env::temp_dir().join(format!("blackout-stability-{:016x}",rand::random::<u64>())))} }
    impl Drop for Temp {fn drop(&mut self){
        if let (Ok(actual),Ok(parent))=(self.0.canonicalize(),std::env::temp_dir().canonicalize()) {
            if actual.parent()==Some(parent.as_path()) && actual.file_name().is_some_and(|n|n.to_string_lossy().starts_with("blackout-stability-")) {
                let _=fs::remove_dir_all(actual);
            }
        }
    } }
    fn event(pid:u32,name:&str)->Value {json!({"role":if pid==1{"ui"}else{"engine"},"pid":pid,"time":chrono::Utc::now().to_rfc3339(),"event":name,"data":{}})}
    #[test] fn restart_and_multiple_processes_preserve_test_evidence() {
        let root=Temp::new();let s=start_at(&root.0,json!({"snapshot":{"state":2}})).unwrap();
        append_at(&root.0,&event(1,"stability_sample"),LIMIT).unwrap();
        append_at(&root.0,&event(2,"direct_status"),LIMIT).unwrap();
        assert_eq!(load(&root.0).unwrap().unwrap().id,s.id);
        append_at(&root.0,&event(3,"session_started"),LIMIT).unwrap();
        let path=report_at(&root.0,json!({}),"test diagnostics").unwrap();
        let report:Value=serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(report["events"].as_array().unwrap().len(),3);
        assert_eq!(report["processes"].as_object().unwrap().len(),3);
        assert!(report["test"]["active"].as_bool().unwrap());
        assert!(start_at(&root.0,json!({})).is_err());
    }
    #[test] fn stopped_capture_retains_previous_test_when_starting_another() {
        let root=Temp::new();let mut s=start_at(&root.0,json!({})).unwrap();
        append_at(&root.0,&event(1,"session_ended"),LIMIT).unwrap();
        s.active=false;s.finished=Some("finished".into());save(&root.0,&s).unwrap();
        append_at(&root.0,&event(2,"direct_status"),LIMIT).unwrap();
        assert_eq!(records(&s.directory).0.len(),1);
        let next=start_at(&root.0,json!({})).unwrap();assert_ne!(next.id,s.id);
        assert_eq!(records(&s.directory).0.len(),1);
    }
    #[test] fn limit_and_truncated_crash_record_are_visible_in_report() {
        let root=Temp::new();let s=start_at(&root.0,json!({})).unwrap();
        append_at(&root.0,&event(1,"test"),LIMIT).unwrap();
        append_at(&root.0,&event(2,"test"),1).unwrap();
        assert!(load(&root.0).unwrap().unwrap().warning.is_some());
        OpenOptions::new().append(true).open(s.directory.join("ui-1.jsonl")).unwrap().write_all(b"{partial").unwrap();
        let path=report_at(&root.0,json!({}),"").unwrap();
        let report:Value=serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(report["unreadable_records"],1);assert_eq!(report["events"].as_array().unwrap().len(),1);
    }
    #[test] fn persisted_paths_cannot_escape_the_test_directory() {
        let root=Temp::new();let mut s=start_at(&root.0,json!({})).unwrap();
        s.id="../outside".into();atomic_json(&root.0.join("stability-test.json"),&s).unwrap();
        assert!(load(&root.0).is_err());assert!(append_at(&root.0,&event(1,"test"),LIMIT).is_err());
    }
    #[test] fn capture_child_process() {
        let Ok(role)=std::env::var("BLACKOUTNET_STABILITY_TEST_ROLE") else {return};
        let root=crate::settings::directory();
        crate::telemetry::init(if role=="engine"{"engine"}else{"ui"}).unwrap();
        crate::telemetry::protect("test-only-password-do-not-export");
        if role=="begin" {start_at(&root,json!({"synthetic_test":true})).unwrap();}
        crate::telemetry::event("capture_process_test",json!({"role":role,"message":"test-only-password-do-not-export","battery":role=="engine"}));
        if role=="begin" {
            // Model a process disappearing without its normal finish hook.
            std::process::exit(0);
        }
        crate::telemetry::finish(None);
        if role=="reopen" {
            let mut status=load(&root).unwrap().unwrap();status.active=false;status.finished=Some(chrono::Utc::now().to_rfc3339());save(&root,&status).unwrap();
            report_at(&root,json!({"synthetic_test":true}),"No hardware operations performed").unwrap();
        }
    }
    #[test] fn real_process_restarts_preserve_capture_and_redact_passwords() {
        let dir=Temp::new();fs::create_dir_all(&dir.0).unwrap();
        let exe=dir.0.join("capture-test.exe");fs::copy(std::env::current_exe().unwrap(),&exe).unwrap();
        for role in ["begin","engine","reopen"] {
            let result=std::process::Command::new(&exe).args(["--exact","stability::tests::capture_child_process","--nocapture"])
                .env("BLACKOUTNET_STABILITY_TEST_ROLE",role).output().unwrap();
            assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stderr));
        }
        let status=load(&dir.0.join("data")).unwrap().unwrap();assert!(!status.active);
        let text=fs::read_to_string(status.report.unwrap()).unwrap();
        assert!(!text.contains("test-only-password-do-not-export"));assert!(text.contains("[password hidden]"));
        let report:Value=serde_json::from_str(&text).unwrap();
        assert_eq!(report["processes"].as_object().unwrap().len(),3);
        assert_eq!(report["events"].as_array().unwrap().iter().filter(|e|e["event"]=="capture_process_test").count(),3);
        assert_eq!(report["processes"].as_object().unwrap().values().filter(|p|p["clean_exit_recorded"]==true).count(),2);
    }
}
