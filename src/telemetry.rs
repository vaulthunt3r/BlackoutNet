//! Bounded local diagnostics. Never serialize commands, credentials or settings.
use std::{fs::{self, File, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}, sync::{Mutex, OnceLock}};
use serde_json::{json, Value};
const LIMIT: u64 = 1024 * 1024;
static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();
struct Logger { path: PathBuf, file: File, bytes: u64, secrets: Vec<String>, role: String, session:String }

pub fn init(role: &str) -> Result<(), String> {
    let dir = crate::settings::directory().join("logs");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Keep at most eight previous files per role, including rotated segments.
    let mut old: Vec<_> = fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&format!("{role}-"))).collect();
    old.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    for e in old.iter().take(old.len().saturating_sub(7)) { let _ = fs::remove_file(e.path()); }
    let path = dir.join(format!("{role}-{}-{}.jsonl", chrono::Utc::now().format("%Y%m%dT%H%M%S%.3f"), std::process::id()));
    let file = OpenOptions::new().create_new(true).append(true).open(&path).map_err(|e|e.to_string())?;
    let session=path.file_stem().unwrap().to_string_lossy().into_owned();
    let _ = LOGGER.set(Mutex::new(Logger { path, file, bytes: 0, secrets: vec![], role: role.into(), session }));
    event("session_started", json!({"executable":std::env::current_exe().ok(),"data_directory":crate::settings::directory()}));
    std::panic::set_hook(Box::new(|info| {
        // Panic payloads may contain external data. Record only the source location.
        event("panic", json!({"location":info.location().map(|p|format!("{}:{}",p.file(),p.line()))}));
    }));
    Ok(())
}
pub fn protect(secret: &str) {
    if secret.is_empty() {return;}
    if let Some(mut log) = LOGGER.get().and_then(|l|l.lock().ok()) {
        if !log.secrets.iter().any(|s|s==secret) {log.secrets.push(secret.into());}
    }
}
fn redact(value: &mut Value, secrets: &[String]) {
    match value {
        Value::String(s) => { for secret in secrets { *s=s.replace(secret,"[password hidden]"); } }
        Value::Array(a) => a.iter_mut().for_each(|v|redact(v,secrets)),
        Value::Object(o) => o.values_mut().for_each(|v|redact(v,secrets)),
        _ => {}
    }
}
pub fn sanitized(mut value: Value) -> Value {
    if let Some(log)=LOGGER.get().and_then(|l|l.lock().ok()) {redact(&mut value,&log.secrets);}
    value
}
pub fn event(name: &str, mut data: Value) {
    let Some(mut log) = LOGGER.get().and_then(|l|l.lock().ok()) else {return};
    redact(&mut data,&log.secrets);
    let value=json!({"time":chrono::Utc::now().to_rfc3339(),"pid":std::process::id(),"session":log.session,"version":env!("CARGO_PKG_VERSION"),"role":log.role,"event":name,"data":data});
    crate::stability::record(&value);
    let Ok(mut bytes)=serde_json::to_vec(&value) else {return};
    // Reject runaway diagnostic payloads rather than filling the disk.
    if bytes.len()>32*1024 {return;}
    bytes.push(b'\n');
    if log.bytes+bytes.len() as u64>LIMIT {
        let previous=log.path.with_extension("previous.jsonl");
        // Copy then truncate the current open file; Windows cannot rename it open.
        if log.file.flush().is_err() || fs::copy(&log.path,previous).is_err() || log.file.set_len(0).is_err() {return;}
        log.bytes=0;
    }
    if log.file.write_all(&bytes).is_ok() {log.bytes+=bytes.len() as u64; let _=log.file.flush();}
}
pub fn finish(error: Option<&str>) {event("session_ended",json!({"error":error}));}

/// Include recent on-disk sessions, even if the previous process disappeared.
pub fn recent() -> Value { read_recent(&crate::settings::directory().join("logs")) }
fn read_recent(dir: &Path) -> Value {
    let mut files: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e|e.path().extension().is_some_and(|x|x=="jsonl")).collect();
    files.sort_by_key(|e|e.metadata().and_then(|m|m.modified()).ok());
    let mut budget=2*1024*1024usize;
    let mut result=vec![];
    for file in files.into_iter().rev().take(8) {
        if budget==0 {break;}
        let Ok(mut input)=File::open(file.path()) else {continue};
        let len=input.metadata().map(|m|m.len()).unwrap_or(0);
        let limit=budget.min(LIMIT as usize);
        let mut data=String::new();
        // Read the end so a crash/stop is included even for a full segment.
        if len>limit as u64 {use std::io::{Seek, SeekFrom};let _=input.seek(SeekFrom::End(-(limit as i64)));}
        let mut bytes=vec![];
        let _=input.take(limit as u64).read_to_end(&mut bytes);
        data.push_str(&String::from_utf8_lossy(&bytes));budget=budget.saturating_sub(bytes.len());
        let records:Vec<Value>=data.lines().filter_map(|line|serde_json::from_str(line).ok()).collect();
        result.push(json!({"file":file.file_name().to_string_lossy(),"records":records}));
    }
    json!(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn passwords_are_removed_from_nested_data_with_escaped_characters() {
        let password="secret\\\"123".to_string();
        let mut v=json!({"nested":[{"message":format!("error: {password}")}],"code":7});
        redact(&mut v,&[password]);
        assert_eq!(v["nested"][0]["message"],"error: [password hidden]");
        assert_eq!(v["code"],7);
    }
}
