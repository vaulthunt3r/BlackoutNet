use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tauri::Emitter;
use windows_sys::Win32::{
    Foundation::*,
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const SUBCLASS: usize = 0x424e4d49;
struct Context {
    policy: Arc<AtomicBool>,
    window: tauri::WebviewWindow,
}

/// Handle the native minimize command before it becomes a taskbar window.
/// Tauri's resize notification can arrive before IsIconic reflects the change.
pub fn install(window: &tauri::WebviewWindow, policy: Arc<AtomicBool>) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
    let context = Box::into_raw(Box::new(Context {
        policy,
        window: window.clone(),
    }));
    if unsafe { SetWindowSubclass(hwnd, Some(subclass), SUBCLASS, context as usize) } == 0 {
        unsafe {
            drop(Box::from_raw(context));
        }
        return Err("Could not initialize minimize-to-tray handling.".into());
    }
    Ok(())
}
unsafe extern "system" fn subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        if message == WM_DESTROY {crate::window_identity::clear(hwnd);}
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(subclass), id);
            drop(Box::from_raw(data as *mut Context));
            return DefSubclassProc(hwnd, message, wparam, lparam);
        }
        let context = &*(data as *const Context);
        if message == WM_POWERBROADCAST {
            blackoutnet::telemetry::event("windows_power_event",serde_json::json!({"event":wparam}));
        }
        let to_tray = context.policy.load(Ordering::Relaxed);
        if to_tray && message == WM_SYSCOMMAND && (wparam as u32 & 0xfff0) == SC_MINIMIZE {
            ShowWindow(hwnd, SW_HIDE);
            let _ = context.window.emit_to("main", "window-visibility", false);
            return 0;
        }
        // Also cover programmatic minimize / shell requests, not just the title bar.
        let notify = if to_tray && message == WM_SIZE && wparam == SIZE_MINIMIZED as usize {
            Some(context.window.clone())
        } else {
            None
        };
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if let Some(window) = notify
            && IsWindow(hwnd) != 0
        {
            ShowWindow(hwnd, SW_HIDE);
            let _ = window.emit_to("main", "window-visibility", false);
        }
        result
    }
}

pub fn visibility_event(window: &tauri::Window, event: &tauri::WindowEvent, tray: bool) {
    if !matches!(
        event,
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(true)
    ) {
        return;
    }
    let minimized = window.is_minimized().unwrap_or(false);
    // Native subclass handles minimization. A delayed resize/focus callback must
    // never hide a window that the user is already restoring from the tray.
    let _ = tray;
    let visible = window.is_visible().unwrap_or(false) && !minimized;
    let _ = window.emit_to(window.label(), "window-visibility", visible);
}

pub fn restore(window: &tauri::WebviewWindow) -> Result<(), String> {
    // SW_HIDE in the native minimize hook does not update Tao's VISIBLE cache.
    // Synchronize it before showing; otherwise show() can become a no-op.
    if !window.is_visible().map_err(|e| e.to_string())? {
        window.hide().map_err(|e| e.to_string())?;
    }
    if window.is_minimized().map_err(|e| e.to_string())? {
        window.unminimize().map_err(|e| e.to_string())?;
    }
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    let _ = window.emit_to(window.label(), "window-visibility", true);
    Ok(())
}

/// Isolated Windows check: its own off-screen native window, no engine or user settings.
pub fn check(path: &str) {
    let path = std::path::PathBuf::from(path);
    let policy = Arc::new(AtomicBool::new(false));
    let event_policy = policy.clone();
    let result = tauri::Builder::default()
        .on_window_event(move |window,event| visibility_event(window,event,event_policy.load(Ordering::Relaxed)))
        .setup(move |app| {
            let w = tauri::WebviewWindowBuilder::new(app,"main",tauri::WebviewUrl::External("about:blank".parse().unwrap()))
                .title("BlackoutNet window check").inner_size(300.0,200.0)
                .data_directory(path.parent().unwrap_or(std::path::Path::new(".")).join("window-check-webview"))
                .position(-32000.0,-32000.0).visible(false).focused(false).skip_taskbar(true).build()?;
            install(&w,policy.clone()).map_err(std::io::Error::other)?;
            crate::window_identity::apply(&w).map_err(std::io::Error::other)?;
            let app = app.handle().clone();
            std::thread::spawn(move || {
                let mut checks=Vec::new();
                let identity=crate::window_identity::verify(&w);
                let result=(|| -> Result<(),String> {
                    identity.as_ref().map_err(Clone::clone)?;
                    for (tray,maximized,programmatic) in [(false,false,false),(true,false,false),(true,true,false),(false,false,true),(true,false,true),(true,true,true)].into_iter().cycle().take(18) {
                        policy.store(tray,Ordering::Relaxed);
                        w.unminimize().map_err(|e|e.to_string())?;
                        if maximized {w.maximize()} else {w.unmaximize()}.map_err(|e|e.to_string())?;
                        // Use the production show path: starting with Win32 ShowWindow
                        // alone leaves Tao's cache false and masks the tray restore bug.
                        w.show().map_err(|e|e.to_string())?;
                        let window=w.clone();
                        let (tx,rx)=std::sync::mpsc::channel();
                        app.run_on_main_thread(move || unsafe {
                            use windows_sys::Win32::UI::WindowsAndMessaging::*;
                            let hwnd=window.hwnd().unwrap().0;
                            // Low command bits are set by the Windows title-bar button.
                            if programmatic {ShowWindow(hwnd,SW_MINIMIZE);} else {SendMessageW(hwnd,WM_SYSCOMMAND,(SC_MINIMIZE|2) as usize,0);}
                            let _=tx.send(());
                        }).map_err(|e|e.to_string())?;
                        rx.recv_timeout(std::time::Duration::from_secs(3)).map_err(|e|e.to_string())?;
                        let mut ok=false;
                        for _ in 0..50 {
                            let minimized=w.is_minimized().map_err(|e|e.to_string())?;
                            let visible=w.is_visible().map_err(|e|e.to_string())?;
                            ok=if tray {!visible} else {minimized&&visible};
                            if ok {break;}
                            std::thread::sleep(std::time::Duration::from_millis(20));
                        }
                        checks.push(serde_json::json!({"tray":tray,"was_maximized":maximized,"programmatic":programmatic,"minimized":w.is_minimized().ok(),"visible":w.is_visible().ok(),"passed":ok}));
                        if !ok {return Err("Minimize behavior did not match the selected mode".into());}
                        restore(&w)?;
                        if !w.is_visible().unwrap_or(false)||w.is_minimized().unwrap_or(true){return Err("Window did not restore".into());}
                        if w.is_maximized().unwrap_or(false)!=maximized {return Err("Restoring changed the maximized state".into());}
                        w.hide().map_err(|e|e.to_string())?;
                    }
                    Ok(())
                })();
                let failed=result.is_err();
                let _=std::fs::write(path,serde_json::to_vec_pretty(&serde_json::json!({"checks":checks,"window_identity":identity.ok(),"error":result.err(),"network_operations":false})).unwrap());
                app.exit(i32::from(failed));
            });
            Ok(())
        }).run(tauri::generate_context!());
    if result.is_err() {
        std::process::exit(2);
    }
}
