use std::{
    mem::size_of,
    ptr::{null, null_mut},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Show,
    Stop,
    Quit,
}
enum Control {
    Notify(String),
    Quit,
}
static EVENTS: OnceLock<mpsc::Sender<Action>> = OnceLock::new();
pub struct Tray {
    pub rx: mpsc::Receiver<Action>,
    pub ready: Arc<AtomicBool>,
    tx: mpsc::Sender<Control>,
}
impl Tray {
    pub fn notify(&self, text: String) {
        let _ = self.tx.send(Control::Notify(text));
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        let _ = self.tx.send(Control::Quit);
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn fill(dst: &mut [u16], text: &str) {
    let v: Vec<_> = text.encode_utf16().collect();
    let n = v.len().min(dst.len() - 1);
    dst.fill(0);
    dst[..n].copy_from_slice(&v[..n]);
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_APP + 1 {
        let event = l as u32;
        if event == WM_LBUTTONDBLCLK {
            if let Some(tx) = EVENTS.get() {
                let _ = tx.send(Action::Show);
            }
        } else if event == WM_RBUTTONUP {
            unsafe {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, 1, wide("Открыть BlackoutNet").as_ptr());
                AppendMenuW(
                    menu,
                    MF_STRING,
                    2,
                    wide("Остановить точку доступа").as_ptr(),
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, 3, wide("Завершить BlackoutNet").as_ptr());
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                SetForegroundWindow(hwnd);
                let result = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY,
                    pt.x,
                    pt.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                if let Some(tx) = EVENTS.get() {
                    let action = match result {
                        1 => Some(Action::Show),
                        2 => Some(Action::Stop),
                        3 => Some(Action::Quit),
                        _ => None,
                    };
                    if let Some(a) = action {
                        let _ = tx.send(a);
                    }
                }
            }
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
pub fn spawn() -> Tray {
    let (events, rx) = mpsc::channel();
    let (tx, controls) = mpsc::channel();
    let ready = Arc::new(AtomicBool::new(false));
    let running = ready.clone();
    let _ = EVENTS.set(events);
    thread::spawn(move || unsafe {
        let class = wide("BlackoutNetTray020");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_APP + 1,
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            ..Default::default()
        };
        fill(&mut data.szTip, "BlackoutNet · локальная Wi-Fi-сеть");
        if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
            DestroyWindow(hwnd);
            return;
        }
        running.store(true, Ordering::Release);
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        'messages: loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == taskbar {
                    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
                    Shell_NotifyIconW(NIM_ADD, &data);
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            while let Ok(command) = controls.try_recv() {
                match command {
                    Control::Quit => break 'messages,
                    Control::Notify(text) => {
                        data.uFlags = NIF_INFO;
                        data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
                        fill(&mut data.szInfoTitle, "BlackoutNet");
                        fill(&mut data.szInfo, &text);
                        Shell_NotifyIconW(NIM_MODIFY, &data);
                    }
                }
            }
            thread::sleep(Duration::from_millis(60));
        }
        running.store(false, Ordering::Release);
        Shell_NotifyIconW(NIM_DELETE, &data);
        DestroyWindow(hwnd);
        UnregisterClassW(class.as_ptr(), instance);
    });
    Tray { rx, ready, tx }
}
