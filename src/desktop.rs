#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod desktop_notifications;
mod notification_check;
mod package_check;
mod desktop_shortcuts;
mod window_behavior;
mod window_identity;
use blackoutnet::{
    controller::{Action, Controller, NetworkStatus},
    ipc, network,
};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
};
use tauri::{
    Emitter, Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
type Shared = Arc<Mutex<Controller>>;
type OperationGate = Arc<Mutex<()>>;
fn dispatch(shared:&Shared,gate:&OperationGate,input:Action)->Result<serde_json::Value,String>{
    blackoutnet::controller::dispatch(shared,gate,input)
}
fn poll_shared(shared:&Shared,gate:&OperationGate){
    let Ok(_operation)=gate.try_lock() else{return};
    let remote=ipc::status();let environment=blackoutnet::system::environment();
    let plan=match shared.lock(){Ok(mut c)=>c.poll_result(remote,environment),Err(_)=>return};
    if let Some(plan)=plan {let result=plan.execute();if let Ok(mut c)=shared.lock(){let _=c.finish_action(plan,result);}}
}
type TrayPreference = Arc<AtomicBool>;
#[derive(Default)]
struct ShortcutRecording(AtomicBool);
#[tauri::command]
fn shortcut_recording(enabled:bool,state:tauri::State<'_,ShortcutRecording>){state.0.store(enabled,Ordering::Release);}
#[tauri::command]
fn installation_info() -> blackoutnet::installation::Layout {
    blackoutnet::installation::current()
}
#[tauri::command]
fn shortcut_status(service:tauri::State<'_,desktop_shortcuts::Service>)->desktop_shortcuts::Status { service.status() }
#[tauri::command]
async fn set_shortcuts(input:blackoutnet::shortcuts::Preferences,state:tauri::State<'_,Shared>,service:tauri::State<'_,desktop_shortcuts::Service>,app:tauri::AppHandle,gate:tauri::State<'_,OperationGate>)->Result<(),String>{
    let shared=state.inner().clone();let service=service.inner().clone();
    let gate=gate.inner().clone();
    tauri::async_runtime::spawn_blocking(move||{
        let _operation=gate.lock().map_err(|_|"Command queue is unavailable")?;
        let input=input.with_defaults();input.validate()?;
        let mut c=shared.lock().map_err(|_|"State is unavailable")?;
        let previous=c.shortcut_preferences();
        service.set(input.global())?;
        if let Err(error)=c.save_shortcuts(input){
            if let Err(restore)=service.set(previous.global()){return Err(format!("{error} Restoring the previous global shortcut also failed: {restore}"));}
            return Err(error);
        }
        drop(c);let _=app.emit("refresh",());Ok(())
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn navigate_main(destination:String,app:tauri::AppHandle)->Result<(),String>{
    if !["overview","devices","events","settings","help","sidebar","adapter"].contains(&destination.as_str()){return Err("Unknown destination.".into());}
    show_main(app.clone());let _=app.emit_to("main","shortcut-navigation",destination);Ok(())
}
fn toggle_main(app:&tauri::AppHandle){
    if app.state::<ExitState>().0.load(Ordering::Acquire){return;}
    if let Some(w)=app.get_webview_window("main"){
        if w.is_visible().unwrap_or(false)&&w.is_focused().unwrap_or(false)&&!w.is_minimized().unwrap_or(false){
            let _=app.emit_to("main","window-visibility",false);let _=w.hide();
            if let Some(quick)=app.get_webview_window("quick"){let _=app.emit_to("quick","window-visibility",false);let _=quick.hide();}
        }else{show_main(app.clone());}
    }
}
#[tauri::command]
async fn unavailable_wifi_adapters() -> Result<Vec<blackoutnet::hardware::UnavailableAdapter>, String> {
    tauri::async_runtime::spawn_blocking(blackoutnet::hardware::read)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn access_point_capabilities() -> Result<Vec<blackoutnet::capabilities::Radio>, String> {
    tauri::async_runtime::spawn_blocking(blackoutnet::capabilities::read)
        .await
        .map_err(|e| e.to_string())?
}
#[derive(Default)]
struct ExitState(AtomicBool);
#[derive(Default)]
struct PollWake(Arc<OnceLock<std::thread::Thread>>);
#[tauri::command]
async fn settings_password(state: tauri::State<'_, Shared>) -> Result<String, String> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        shared
            .lock()
            .map_err(|_| "State is unavailable")?
            .settings_password()
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn test_notification(
    state: tauri::State<'_, Shared>,
    sink: tauri::State<'_, desktop_notifications::Sink>,
) -> Result<(), String> {
    let preferences = state
        .lock()
        .map_err(|_| "State is unavailable")?
        .notification_preferences();
    if !preferences.enabled {
        return Err("Enable notifications first.".into());
    }
    let sink = sink.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        sink.show(
            "Test notification".into(),
            "BlackoutNet notifications also work when the window is hidden.".into(),
            preferences.sound,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn get_state(state: tauri::State<'_, Shared>) -> Result<serde_json::Value, String> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        serde_json::to_value(shared.lock().map_err(|_| "State is unavailable")?.view())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn credentials(state: tauri::State<'_, Shared>) -> Result<serde_json::Value, String> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        shared
            .lock()
            .map_err(|_| "State is unavailable")?
            .credentials()
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn action(
    input: Action,
    state: tauri::State<'_, Shared>,
    policy: tauri::State<'_, TrayPreference>,
    wake: tauri::State<'_, PollWake>,
    gate: tauri::State<'_, OperationGate>,
    shortcuts: tauri::State<'_, desktop_shortcuts::Service>,
) -> Result<serde_json::Value, String> {
    let shared = state.inner().clone();
    let policy = policy.inner().clone();
    let wake = wake.0.clone();
    let gate=gate.inner().clone();
    let shortcuts=shortcuts.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if matches!(input.kind.as_str(),"diagnostics"|"export"|"stability_start"|"stability_mark"|"stability_finish"|"stability_export") {
            let seed=shared.lock().map_err(|_|"State is unavailable")?.diagnostic_snapshot();
            // The guard above is gone before starting PowerShell or writing a report.
            return blackoutnet::stability::diagnostic_action(&input.kind,seed);
        }
        if input.kind=="stability_folder" {
            let status=blackoutnet::stability::status()?.ok_or("No stability test has been recorded.")?;
            std::process::Command::new("explorer.exe").arg(&status.directory).spawn().map_err(|e|e.to_string())?;
            return Ok(serde_json::json!({"ok":true}));
        }
        let recovering=input.kind=="recover_settings";
        let result = dispatch(&shared,&gate,input);
        if recovering && result.is_ok() {
            let _operation=gate.lock().map_err(|_|"Command queue is unavailable")?;
            let binding=shared.lock().map_err(|_|"State is unavailable")?.shortcut_preferences().global();
            if let Err(error)=shortcuts.set(binding){
                shared.lock().map_err(|_|"State is unavailable")?.diagnostics_error(format!("Settings restored, but the global shortcut could not be registered: {error}"));
            }
        }
        policy.store(shared.lock().map_err(|_|"State is unavailable")?.minimize_to_tray(), Ordering::Relaxed);
        if let Some(thread) = wake.get() { thread.unpark(); }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn show_main(app: tauri::AppHandle) {
    show(&app, "main");
    if let Some(w) = app.get_webview_window("quick") {
        let _ = app.emit_to("quick", "window-visibility", false);
        let _ = w.hide();
    }
}
#[tauri::command]
fn show_help(app: tauri::AppHandle) {
    show_main(app.clone());
    let _ = app.emit_to("main", "open-help", ());
}
#[tauri::command]
fn hide_window(window: tauri::WebviewWindow) {
    let _ = window.emit_to(window.label(), "window-visibility", false);
    let _ = window.hide();
}
#[tauri::command]
fn show_quick(app: tauri::AppHandle) {
    quick(&app, true, false);
}
fn show(app: &tauri::AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let result = window_behavior::restore(&w);
        blackoutnet::telemetry::event("window_restore", serde_json::json!({"window":label,"error":result.err(),"visible":w.is_visible().ok(),"minimized":w.is_minimized().ok()}));
    }
}
fn quick(app: &tauri::AppHandle, focus: bool, connect: bool) {
    // WebView2 window creation must run outside synchronous Windows event/IPC
    // handlers, otherwise the main event loop can deadlock.
    let app = app.clone();
    std::thread::spawn(move || quick_inner(&app, focus, connect));
}
fn quick_inner(app: &tauri::AppHandle, focus: bool, connect: bool) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.show();
        let _ = app.emit_to("quick", "window-visibility", true);
        if focus {
            let _ = w.set_focus();
        }
        if connect {
            let _ = app.emit_to("quick", "open-connection", ());
        }
        return;
    }
    let mut builder = tauri::WebviewWindowBuilder::new(
        app,
        "quick",
        tauri::WebviewUrl::App(
            if connect {
                "index.html?panel=quick&connect=1"
            } else {
                "index.html?panel=quick"
            }
            .into(),
        ),
    )
    .title("BlackoutNet — quick controls")
    .data_directory(blackoutnet::installation::current().webview_directory)
    .inner_size(390.0, 510.0)
    .resizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(focus);
    if let Ok(Some(m)) = app.primary_monitor() {
        let s = m.scale_factor();
        let size = m.size();
        let pos = m.position();
        builder = builder.position(
            pos.x as f64 / s + size.width as f64 / s - 410.0,
            pos.y as f64 / s + size.height as f64 / s - 580.0,
        );
    }
    let _ = builder.build();
}
fn tray_action(app: &tauri::AppHandle, kind: &str) {
    if kind == "quit" {
        request_exit(app);
        return;
    }
    let app = app.clone();
    let kind = kind.to_owned();
    std::thread::spawn(move || {
        let shared = app.state::<Shared>();
        let result=dispatch(&shared, &app.state::<OperationGate>(),Action{kind:kind.clone(),..Default::default()});
        if result.is_err() {
            show(&app, "main");
        }
        let _ = app.emit("refresh", ());
        if let Some(thread) = app.state::<PollWake>().0.get() { thread.unpark(); }
    });
}
fn request_exit(app: &tauri::AppHandle) {
    // Never block a Windows close callback on controller/IPC work. Repeated
    // close requests must not start concurrent cleanup or race automation.
    if app.state::<ExitState>().0.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.set_title("BlackoutNet — shutting down…");
        }
        let shared = app.state::<Shared>();
        let result = (|| -> Result<(), String> {
            shared
                .lock()
                .map_err(|_| "State is unavailable")?
                .begin_shutdown();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            loop {
                poll_shared(&shared,&app.state::<OperationGate>());
                {
                    let c = shared.lock().map_err(|_| "State is unavailable")?;
                    if !c.busy {
                        drop(c);
                        dispatch(&shared,&app.state::<OperationGate>(),Action{kind:"quit".into(),..Default::default()})?;
                        return Ok(());
                    }
                }
                if std::time::Instant::now() >= deadline {
                    return Err("Windows is still handling a network operation. Try closing again after it finishes.".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        })();
        match result {
            Ok(()) => app.exit(0),
            Err(error) => {
                if let Ok(mut c) = shared.lock() {
                    c.cancel_shutdown(error);
                }
                app.state::<ExitState>().0.store(false, Ordering::Release);
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.set_title("BlackoutNet");
                }
                show(&app, "main");
                let _ = app.emit("refresh", ());
            }
        }
    });
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.get(1).is_some_and(|s| s == "--check-window-behavior") {
        if let Some(path) = args.get(2) { window_behavior::check(path); } else { std::process::exit(2); }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-packaged-webview") {
        if let Some(path) = args.get(2) { package_check::run(path); } else { std::process::exit(2); }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-package-layout") {
        let result = args.get(2).ok_or_else(|| "Missing report path".to_string()).and_then(|path| {
            std::fs::write(path, serde_json::to_vec_pretty(&blackoutnet::installation::current()).unwrap()).map_err(|e| e.to_string())
        });
        std::process::exit(i32::from(result.is_err()));
    }
    if args.get(1).is_some_and(|s| s == "--engine") {
        let _ = blackoutnet::telemetry::init("engine");
        let result = ipc::serve();
        blackoutnet::telemetry::finish(result.as_ref().err().map(String::as_str));
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-engine") {
        if let Some(path) = args.get(2) {
            let result = (|| -> Result<serde_json::Value, String> {
                let existing = ipc::status().is_ok();
                if !existing { ipc::launch()?; }
                let reply = ipc::status()?;
                let cleanup = !existing && !reply.busy && !reply.snapshot.owned;
                if cleanup {
                    ipc::call(&ipc::Request {action:"quit".into(), ..Default::default()})?;
                }
                Ok(serde_json::json!({"engine":true,"existing":existing,"cleanup_requested":cleanup,"busy":reply.busy,"owned":reply.snapshot.owned,"network_changed":false}))
            })().unwrap_or_else(|error|serde_json::json!({"error":error,"network_changed":false}));
            let _ = std::fs::write(path, serde_json::to_vec_pretty(&result).unwrap());
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--diagnose") {
        if let Some(path) = args.get(2) {
            let result = network::diagnose()
                .map(|v| serde_json::to_value(v).unwrap())
                .unwrap_or_else(|e| serde_json::json!({"error":e}));
            let _ = std::fs::write(path, serde_json::to_vec_pretty(&result).unwrap());
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-ui-state") {
        if let Some(path) = args.get(2) {
            let mut c = Controller::new();
            std::thread::sleep(std::time::Duration::from_millis(1200));
            c.tick();
            let _ = std::fs::write(path, serde_json::to_vec_pretty(&c.view()).unwrap());
        }
        return;
    }
    if args.get(1).is_some_and(|s| s == "--check-notification-cycle") {
        if let Some(path) = args.get(2) {
            let report = notification_check::run();
            let failed = report["error"].is_string();
            let _ = std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap());
            std::process::exit(i32::from(failed));
        }
        return;
    }
    use windows_sys::Win32::{
        Foundation::*, System::Threading::CreateMutexW, UI::WindowsAndMessaging::*,
    };
    let name = "Local\\BlackoutNetUI030\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if !mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title = "BlackoutNet\0".encode_utf16().collect::<Vec<_>>();
        unsafe {
            let w = FindWindowW(std::ptr::null(), title.as_ptr());
            if !w.is_null() {
                ShowWindow(w, SW_RESTORE);
                SetForegroundWindow(w);
            }
            CloseHandle(mutex);
        }
        return;
    }
    let background = args.iter().any(|s| s == "--background");
    let app_id: Vec<u16> = desktop_notifications::APP_ID
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(
            windows::core::PCWSTR(app_id.as_ptr()),
        );
    }
    let logging = blackoutnet::telemetry::init("ui");
    let controller: Shared = Arc::new(Mutex::new(Controller::new()));
    if let Err(error) = logging {if let Ok(mut c)=controller.lock(){c.diagnostics_error(error);}}
    let tray_preference: TrayPreference = Arc::new(AtomicBool::new(
        controller.lock().unwrap().minimize_to_tray(),
    ));
    let result = tauri::Builder::default()
        .manage(controller.clone())
        .manage(Arc::new(Mutex::new(())) as OperationGate)
        .manage(tray_preference)
        .manage(ExitState::default())
        .manage(PollWake::default())
        .manage(ShortcutRecording::default())
        .invoke_handler(tauri::generate_handler![
            installation_info,
            shortcut_status,
            shortcut_recording,
            set_shortcuts,
            navigate_main,
            get_state,
            access_point_capabilities,
            unavailable_wifi_adapters,
            credentials,
            settings_password,
            action,
            show_main,
            show_help,
            show_quick,
            hide_window,
            test_notification
        ])
        .setup(move |app| {
            let shortcut_app=app.handle().clone();
            let shortcuts=desktop_shortcuts::Service::new(move|binding|{
                let handle=shortcut_app.clone();let _=shortcut_app.run_on_main_thread(move||{
                    if handle.state::<desktop_shortcuts::Service>().status().active.as_ref()!=Some(&binding){return;}
                    if handle.state::<ShortcutRecording>().0.load(Ordering::Acquire)
                        && handle.get_webview_window("main").is_some_and(|w|w.is_focused().unwrap_or(false)) {
                        let _=handle.emit_to("main","record-global-shortcut",binding);
                    }else{toggle_main(&handle);}
                });
            })?;
            let _=shortcuts.set(controller.lock().unwrap().shortcut_preferences().global());
            app.manage(shortcuts);
            let main_window=tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .data_directory(blackoutnet::installation::current().webview_directory)
                .build()?;
            window_behavior::install(&main_window,app.state::<TrayPreference>().inner().clone()).map_err(std::io::Error::other)?;
            window_identity::apply(&main_window).map_err(std::io::Error::other)?;
            let focus_handle = app.handle().clone();
            let notifications =
                desktop_notifications::Sink::new(move || show(&focus_handle, "main"));
            app.manage(notifications.clone());
            let open = MenuItem::with_id(app, "open", "Open BlackoutNet", true, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Start network", true, None::<&str>)?;
            let connection = MenuItem::with_id(
                app,
                "connection",
                "Connect a device / QR",
                false,
                None::<&str>,
            )?;
            let quit = MenuItem::with_id(
                app,
                "quit",
                "Stop network and exit",
                true,
                None::<&str>,
            )?;
            let separator = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &connection, &separator, &quit])?;
            let tray = TrayIconBuilder::with_id("blackoutnet")
                .icon(tauri::image::Image::from_bytes(include_bytes!(
                    "../icons/tray.png"
                ))?)
                .tooltip("BlackoutNet · checking Windows")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        quick(tray.app_handle(), true, false);
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show(app, "main"),
                    "connection" => {
                        quick(app, true, true);
                    }
                    "toggle" => tray_action(app,"toggle_network"),
                    "quit" => tray_action(app, "quit"),
                    _ => {}
                })
                .build(app)?;
            let handle = app.handle().clone();
            let shared = controller.clone();
            std::thread::spawn(move || {
                let _ = handle.state::<PollWake>().0.set(std::thread::current());
                {
                    let gate=handle.state::<OperationGate>();
                    if let Ok(_operation)=gate.lock(){
                        let plan=shared.lock().ok().and_then(|mut c|c.saved_automatic_plan());
                        if let Some(plan)=plan{let result=plan.execute();if let Ok(mut c)=shared.lock(){c.finish_saved_automatic(plan,result);}}
                    };
                }
                let mut last_notice = 0;
                let mut last_notification_error = String::new();
                loop {
                    poll_shared(&shared,&handle.state::<OperationGate>());
                    let (running, busy, count, suggestion, owned, notices,status) = {
                        let mut c = match shared.lock() {
                            Ok(c) => c,
                            Err(_) => break,
                        };
                        let s = c.view();
                        (
                            s.snapshot.state == 2,
                            s.busy,
                            s.snapshot.peers.len(),
                            s.suggestion,
                            s.engine && s.snapshot.owned && s.network_status==NetworkStatus::Running,
                            c.take_notifications(),
                            s.network_status,
                        )
                    };
                    for (title, body, sound) in notices {
                        match notifications.show(title, body, sound) {
                            Ok(()) => last_notification_error.clear(),
                            Err(error) if error != last_notification_error => {
                                if let Ok(mut c) = shared.lock() {
                                    c.notification_error(error.clone());
                                }
                                last_notification_error = error;
                            }
                            Err(_) => {}
                        }
                    }
                    let _ = toggle.set_text(if running {
                        "Stop network"
                    } else {
                        "Start network"
                    });
                    let _ = toggle.set_enabled(!busy && (status!=NetworkStatus::Unknown || running));
                    let _ = connection.set_enabled(running && owned && !busy);
                    let _ = tray.set_tooltip(Some(format!(
                        "BlackoutNet · {} · devices: {count}",
                        match status{NetworkStatus::Running=>"network running",NetworkStatus::Stopped=>"network stopped",NetworkStatus::Starting=>"starting network",NetworkStatus::Stopping=>"stopping network",NetworkStatus::Unknown=>"network state unknown",NetworkStatus::Failed=>"network failed"}
                    )));
                    if let Some(s) = suggestion {
                        if s.id != last_notice {
                            last_notice = s.id;
                            quick(&handle, false, false);
                        }
                    }
                    let _ = handle.emit("refresh", ());
                    // Wake immediately after an action. Poll faster only while
                    // Windows is handling it; keep the idle cadence unchanged.
                    std::thread::park_timeout(std::time::Duration::from_millis(if busy { 200 } else { 2000 }));
                }
            });
            if !background {
                show(app.handle(), "main");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if window.label() == "main" {
                    request_exit(window.app_handle());
                } else {
                    let window = window.clone();
                    std::thread::spawn(move || {
                        let _ = window.emit_to(window.label(), "window-visibility", false);
                        let _ = window.hide();
                    });
                }
            }
            window_behavior::visibility_event(window,event,window.app_handle().state::<TrayPreference>().load(Ordering::Relaxed));
        })
        .run(tauri::generate_context!());
    if !mutex.is_null() {
        unsafe {
            CloseHandle(mutex);
        }
    }
    blackoutnet::telemetry::finish(result.as_ref().err().map(|e|e.to_string()).as_deref());
    if let Err(e) = result {
        eprintln!("BlackoutNet: {e}");
    }
}
