//! Per-user, local-only pipe to a native elevated worker. The WebView stays unelevated.
use crate::{network, privileges};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
    System::{Pipes::*, Threading::*},
    UI::Shell::*,
};
const MAX_FRAME: usize = 256 * 1024;
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default)]
    pub prepare_adapter: bool,
    pub mode: Option<network::Mode>,
    pub action: String,
    pub adapter: Option<String>,
    pub ssid: Option<String>,
    pub password: Option<String>,
    pub ip: Option<String>,
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Reply {
    #[serde(default)]
    pub startup: Option<crate::progress::Startup>,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub elevated: bool,
    #[serde(default)]
    pub pid: u32,
    pub snapshot: network::Snapshot,
    pub busy: bool,
    pub logs: Vec<(u64, String)>,
    pub error: Option<String>,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn sid() -> Result<String, String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut length = 0;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut length);
        let mut buffer = vec![0usize; (length as usize).div_ceil(size_of::<usize>())];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            length,
            &mut length,
        );
        CloseHandle(token);
        if ok == 0 {
            return Err("Could not identify the Windows user.".into());
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut value = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut value) == 0 {
            return Err("Could not read the user SID.".into());
        }
        let mut n = 0;
        while *value.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(value, n));
        LocalFree(value.cast());
        Ok(s)
    }
}
fn path() -> Result<String, String> {
    Ok(format!(r"\\.\pipe\BlackoutNet-{}-v4", sid()?))
}
fn retryable(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(232 | 536))
}
fn read_frame(file: &mut File) -> Result<Vec<u8>, String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut out = Vec::new();
    let mut expected = None;
    let mut buf = [0u8; 8192];
    loop {
        match file.read(&mut buf) {
            Ok(0) => thread::sleep(Duration::from_millis(10)),
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                if expected.is_none() && out.len() >= 4 {
                    let n = u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
                    if n > MAX_FRAME {
                        return Err("Request is too large.".into());
                    }
                    expected = Some(n + 4);
                }
                if let Some(n) = expected {
                    if out.len() == n {
                        return Ok(out.split_off(4));
                    }
                    if out.len() > n {
                        return Err("Invalid message size.".into());
                    }
                }
            }
            Err(e) if retryable(&e) => thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(e.to_string()),
        }
        if Instant::now() >= deadline {
            return Err("The background engine did not respond within 5 seconds.".into());
        }
    }
}
fn write_frame(file: &mut File, data: &[u8]) -> Result<(), String> {
    if data.len() > MAX_FRAME {
        return Err("Message exceeds the size limit.".into());
    }
    let mut bytes = (data.len() as u32).to_le_bytes().to_vec();
    bytes.extend_from_slice(data);
    let mut written = 0;
    let deadline = Instant::now() + Duration::from_secs(5);
    while written < bytes.len() {
        match file.write(&bytes[written..]) {
            Ok(0) => thread::sleep(Duration::from_millis(10)),
            Ok(n) => written += n,
            Err(e) if retryable(&e) => thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(e.to_string()),
        }
        if Instant::now() > deadline {
            return Err("Sending the command timed out.".into());
        }
    }
    Ok(())
}
pub fn call(request: &Request) -> Result<Reply, String> {
    call_at(&path()?, request)
}
fn call_at(path: &str, request: &Request) -> Result<Reply, String> {
    let mut opened = OpenOptions::new().read(true).write(true).open(&path);
    for _ in 0..5 {
        if opened.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
        opened = OpenOptions::new().read(true).write(true).open(&path);
    }
    let mut file = opened.map_err(|_| "Background control has not started yet.".to_string())?;
    let mode = PIPE_READMODE_BYTE | PIPE_NOWAIT;
    if unsafe { SetNamedPipeHandleState(file.as_raw_handle().cast(), &mode, null(), null()) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    write_frame(
        &mut file,
        &serde_json::to_vec(request).map_err(|e| e.to_string())?,
    )?;
    let bytes = read_frame(&mut file)?;
    let _ = file.write_all(&[1]);
    let reply: Reply = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if let Some(e) = &reply.error {
        return Err(e.clone());
    }
    Ok(reply)
}
pub fn status() -> Result<Reply, String> {
    call(&Request {
        action: "status".into(),
        ..Default::default()
    })
}
pub fn launch() -> Result<(), String> {
    launch_for(network::Mode::Hosted)
}
pub fn launch_for(mode: network::Mode) -> Result<(), String> {
    launch_with_preparation(mode, false)
}
pub fn launch_with_preparation(mode: network::Mode, prepare_adapter: bool) -> Result<(), String> {
    let needs_admin=mode==network::Mode::Hosted || prepare_adapter;
    if let Ok(existing) = status() {
        if !needs_admin || existing.elevated {
            return Ok(());
        }
        if existing.busy || existing.snapshot.owned {
            return Err("Stop the network before changing modes.".into());
        }
        let handle = unsafe { OpenProcess(0x00100000, 0, existing.pid) };
        if handle.is_null() {
            return Err("Could not prepare the background engine replacement. Close and reopen the app.".into());
        }
        let result = call(&Request {
            action: "quit".into(),
            ..Default::default()
        });
        let waited = if result.is_ok() {
            unsafe { WaitForSingleObject(handle, 10000) }
        } else {
            u32::MAX
        };
        unsafe { CloseHandle(handle) };
        result?;
        if waited != 0 {
            return Err("The background engine is still shutting down.".into());
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = wide(&exe.to_string_lossy());
    let verb = wide(if needs_admin {
        "runas"
    } else {
        "open"
    });
    let args = wide("--engine");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        nShow: 0,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(if unsafe { GetLastError() } == ERROR_CANCELLED {
            "Startup was cancelled in Windows.".into()
        } else {
            std::io::Error::last_os_error().to_string()
        });
    }
    for _ in 0..60 {
        if status().is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err("The background engine did not start. Exit the old BlackoutNet version using its tray menu and try again.".into())
}
pub fn serve() -> Result<(), String> {
    let elevated = privileges::is_elevated()?;
    // The legacy version uses the same mutex. Never control an AP concurrently.
    let mutex = unsafe { CreateMutexW(null(), 0, wide("Local\\BlackoutNet020").as_ptr()) };
    if mutex.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(mutex) };
        return Err("Another BlackoutNet version is already running.".into());
    }
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    let _guard = Handle(mutex);
    let worker = network::spawn();
    let mut reply = Reply {
        elevated,
        pid: std::process::id(),
        ..Default::default()
    };
    let mut seq = 0u64;
    let mut heartbeat=Instant::now();
    'accept: loop {
        let mut file = create_pipe(&path()?)?;
        let handle = file.as_raw_handle().cast();
        loop {
            drain(&worker, &mut reply, &mut seq);
            if heartbeat.elapsed()>=Duration::from_secs(30) {
                crate::telemetry::event("engine_heartbeat",serde_json::json!({"elapsed_seconds":heartbeat.elapsed().as_secs(),"snapshot":reply.snapshot,"state":reply.snapshot.state,"owned":reply.snapshot.owned,"busy":reply.busy,"environment":crate::system::environment()}));
                heartbeat=Instant::now();
            }
            let ok = unsafe { ConnectNamedPipe(handle, null_mut()) };
            let error = unsafe { GetLastError() };
            if ok == 0 && error == ERROR_PIPE_CONNECTED {
                break;
            }
            if ok == 0 && matches!(error, ERROR_NO_DATA | ERROR_BROKEN_PIPE) {
                // A client may disappear before sending a request. Keep the WLAN
                // owner alive and accept the next client on a fresh instance.
                continue 'accept;
            }
            if ok == 0 && error != ERROR_PIPE_LISTENING {
                return Err(format!("Control channel: {error}"));
            }
            thread::sleep(Duration::from_millis(100));
        }
        let parsed = read_frame(&mut file)
            .and_then(|v| serde_json::from_slice::<Request>(&v).map_err(|e| e.to_string()));
        let mut quit = false;
        reply.error = None;
        match parsed {
            Ok(r) => {
                if let Some(password)=r.password.as_deref(){crate::telemetry::protect(password);}
                if r.action!="status" {crate::telemetry::event("engine_request",serde_json::json!({"action":r.action,"mode":r.mode,"adapter":r.adapter}));}
                let command = match r.action.as_str() {
                    "status" => Ok(None),
                    "quit" if !reply.busy => {
                        quit = true;
                        Ok(Some(network::Command::Quit))
                    }
                    _ if reply.busy => Err("Wait for the current operation to finish.".into()),
                    "start" | "repair" if r.prepare_adapter && !elevated => Err("Adapter switching requires administrator permission.".into()),
                    "start" | "repair" if r.mode == Some(network::Mode::WifiDirect) => {
                        network::validate_credentials(
                            r.ssid.as_deref().unwrap_or(""),
                            r.password.as_deref().unwrap_or(""),
                        )
                        .map(|_| {
                            Some(network::Command::StartDirect {
                                prepare_adapter: r.prepare_adapter,
                                adapter: r.adapter.unwrap_or_default(),
                                ssid: r.ssid.unwrap_or_default(),
                                password: r.password.unwrap_or_default(),
                            })
                        })
                    }
                    "stop" if r.mode == Some(network::Mode::WifiDirect) => {
                        Ok(Some(network::Command::StopDirect))
                    }
                    "start" | "repair" | "stop" if !elevated => {
                        Err("Hosted Network requires administrator permission.".into())
                    }
                    "start" | "repair" => network::validate_credentials(
                        r.ssid.as_deref().unwrap_or(""),
                        r.password.as_deref().unwrap_or(""),
                    )
                    .map(|_| {
                        Some(network::Command::Start {
                            prepare_adapter: r.prepare_adapter,
                            adapter: r.adapter.unwrap_or_default(),
                            ssid: r.ssid.unwrap_or_default(),
                            password: r.password.unwrap_or_default(),
                            repair: r.action == "repair",
                        })
                    }),
                    "stop" => Ok(Some(network::Command::Stop)),
                    "ping" => {
                        r.ip.filter(|ip| {
                            reply
                                .snapshot
                                .peers
                                .iter()
                                .any(|p| p.ip.as_ref() == Some(ip))
                        })
                        .map(|ip| Some(network::Command::Ping(ip)))
                        .ok_or("Select a connected device.".into())
                    }
                    "diagnose" => Ok(Some(network::Command::Diagnose)),
                    _ => Err("Unknown command.".into()),
                };
                match command {
                    Ok(Some(c)) => {
                        let starting=matches!(&c,network::Command::Start{..}|network::Command::StartDirect{..});
                        let stopping=matches!(&c,network::Command::Stop|network::Command::StopDirect);
                        if worker.tx.send(c).is_ok() {
                            reply.busy = true;
                            if starting {reply.startup=Some(Default::default());reply.phase=Some("Checking the selected Wi-Fi adapter…".into());}
                            if stopping {reply.startup=None;reply.phase=Some("Stopping network…".into());}
                        } else {
                            reply.error = Some("The network worker has exited.".into());
                        }
                    }
                    Ok(None) => {}
                    Err(e) => reply.error = Some(e),
                }
            }
            Err(e) => reply.error = Some(e),
        }
        let _ = write_frame(
            &mut file,
            &serde_json::to_vec(&reply).map_err(|e| e.to_string())?,
        );
        // A client must consume the response before the pipe instance is dropped.
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut ack = [0u8; 1];
        while Instant::now() < deadline {
            match file.read(&mut ack) {
                Ok(1) => break,
                Ok(_) => thread::sleep(Duration::from_millis(10)),
                Err(e) if retryable(&e) => thread::sleep(Duration::from_millis(10)),
                Err(_) => break,
            }
        }
        if quit {
            let deadline = Instant::now() + Duration::from_secs(8);
            while Instant::now() < deadline {
                if matches!(
                    worker.rx.recv_timeout(Duration::from_millis(100)),
                    Ok(network::Event::Exited)
                ) {
                    break;
                }
            }
            return Ok(());
        }
    }
}
fn create_pipe(name: &str) -> Result<File, String> {
    // Medium integrity permits this user's unelevated UI to reach the elevated
    // worker. The DACL still excludes other users and the pipe rejects remote clients.
    let security = wide(&format!(
        "D:P(A;;GA;;;SY)(A;;GRGW;;;{})S:(ML;;NW;;;ME)",
        sid()?
    ));
    let mut descriptor = null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            security.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    } == 0
    {
        return Err("Could not secure the control channel.".into());
    }
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let handle = unsafe {
        CreateNamedPipeW(
            wide(name).as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            MAX_FRAME as u32,
            MAX_FRAME as u32,
            0,
            &attrs,
        )
    };
    unsafe {
        LocalFree(descriptor);
    }
    if handle == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(unsafe { File::from_raw_handle(handle.cast()) })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_protocol_round_trips_on_a_protected_local_pipe() {
        let name = format!(r"\\.\pipe\BlackoutNet-test-{}", std::process::id());
        let mut server = create_pipe(&name).unwrap();
        assert!(
            create_pipe(&name).is_err(),
            "First-instance flag must reject a second server"
        );
        let task = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if unsafe { ConnectNamedPipe(server.as_raw_handle().cast(), null_mut()) } != 0
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED
                {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            let bytes = read_frame(&mut server).unwrap();
            let r: Request = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(r.action, "status");
            let reply = Reply {
                logs: vec![(1, "Unicode: локальная сеть".repeat(3000))],
                ..Default::default()
            };
            write_frame(&mut server, &serde_json::to_vec(&reply).unwrap()).unwrap();
            let mut ack = [0u8; 1];
            while Instant::now() < deadline {
                if matches!(server.read(&mut ack), Ok(1)) {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(ack, [1]);
        });
        let result = call_at(
            &name,
            &Request {
                action: "status".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(result.logs[0].1.contains("локальная сеть"));
        task.join().unwrap();
    }
    #[test]
    fn rejects_unknown_fields_instead_of_accepting_shell_commands() {
        assert!(
            serde_json::from_str::<Request>(r#"{"action":"status","command":"cmd.exe"}"#).is_err()
        );
    }
}
fn drain(worker: &network::Worker, reply: &mut Reply, seq: &mut u64) {
    for event in worker.rx.try_iter() {
        match event {
            network::Event::Snapshot(s) => {
                if (s.state,s.owned,&s.active_adapter,&s.ip,s.peers.len()) != (reply.snapshot.state,reply.snapshot.owned,&reply.snapshot.active_adapter,&reply.snapshot.ip,reply.snapshot.peers.len()) {
                    crate::telemetry::event("network_state",serde_json::json!({"state":s.state,"owned":s.owned,"mode":s.mode,"adapter":s.active_adapter,"ip":s.ip,"clients":s.peers.len()}));
                }
                reply.snapshot = s;
            },
            network::Event::Log(s) => {
                crate::telemetry::event("engine_event",serde_json::json!({"message":s}));
                *seq += 1;
                reply.logs.push((*seq, s.chars().take(2048).collect()));
                if reply.logs.len() > 100 {
                    reply.logs.remove(0);
                }
            }
            network::Event::Step(index,status,s) => {
                if status==crate::progress::Status::Active {reply.phase=Some(s.clone());}
                if let Some(progress)=reply.startup.as_mut(){progress.update(index,status,s);}
            },
            network::Event::StartupFinished(error) => {if let Some(progress)=reply.startup.as_mut(){progress.finish(error);}},
            network::Event::Done => {reply.busy = false;reply.phase=None;},
            network::Event::Exited => reply.error = Some("The network worker has stopped.".into()),
        }
    }
}
