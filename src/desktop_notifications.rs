use std::{
    collections::VecDeque,
    sync::{Arc, mpsc},
    time::Duration,
};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{
        NotificationSetting, ToastNotification, ToastNotificationManager, ToastNotifier,
    },
    Win32::{
        Foundation::PROPERTYKEY,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile,
                StructuredStorage::PROPVARIANT,
            },
            Variant::VT_LPWSTR,
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink},
    },
    core::{GUID, HSTRING, Interface, PCWSTR},
};
pub const APP_ID: &str = "dev.blackoutnet.desktop";
const ACTIVATOR: &str = "{A8D013D8-062F-4EC9-B83C-831E78C12CE4}";
type Result<T> = std::result::Result<T, String>;
struct Job {
    title: String,
    body: String,
    sound: bool,
    reply: mpsc::Sender<Result<()>>,
}
#[derive(Clone)]
pub struct Sink {
    tx: mpsc::SyncSender<Job>,
}
impl Sink {
    pub fn new(on_click: impl Fn() + Send + Sync + 'static) -> Self {
        let (tx, rx) = mpsc::sync_channel::<Job>(32);
        let on_click = Arc::new(on_click);
        std::thread::spawn(move || {
            let initialized =
                unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string());
            // Update shell identity even when notifications are disabled or no
            // notification has been sent since installation.
            if initialized.is_ok() {
                if let Err(error)=register_shortcut(){blackoutnet::telemetry::event("shell_identity_error",serde_json::json!({"error":error}));}
            }
            let mut notifier: Option<ToastNotifier> = None;
            let mut retained = VecDeque::new();
            for job in rx {
                let result = (|| -> Result<()> {
                    initialized.clone()?;
                    if notifier.is_none() {
                        register_shortcut().map_err(|e| format!("Registration: {e}"))?;
                        notifier = Some(
                            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
                                APP_ID,
                            ))
                            .map_err(|e| format!("Creating the notification sender: {e}"))?,
                        );
                    }
                    let notifier = notifier.as_ref().unwrap();
                    match notifier.Setting() {
                        Ok(setting) if setting != NotificationSetting::Enabled => return Err("Windows notifications are disabled. Allow notifications for BlackoutNet in system settings.".into()),
                        // Windows may not create its notification preference entry
                        // until the first Show; absence is not a disabled setting.
                        Err(error) if error.code().0 != 0x80070490u32 as i32 => return Err(format!("Windows permissions: {error}")),
                        _ => {}
                    }
                    let doc = XmlDocument::new().map_err(|e| e.to_string())?;
                    doc.LoadXml(&HSTRING::from(blackoutnet::notifications::toast_xml(
                        &job.title, &job.body, job.sound,
                    )))
                    .map_err(|e| e.to_string())?;
                    let toast = ToastNotification::CreateToastNotification(&doc)
                        .map_err(|e| e.to_string())?;
                    let open = on_click.clone();
                    toast
                        .Activated(&TypedEventHandler::new(move |_, _| {
                            open();
                            Ok(())
                        }))
                        .map_err(|e| e.to_string())?;
                    notifier
                        .Show(&toast)
                        .map_err(|e| format!("Sending: {e}"))?;
                    retained.push_back(toast);
                    if retained.len() > 32 {
                        retained.pop_front();
                    }
                    Ok(())
                })();
                let _ = job.reply.send(result);
            }
            drop(retained);
            drop(notifier);
            if initialized.is_ok() {
                unsafe {
                    RoUninitialize();
                }
            }
        });
        Self { tx }
    }
    pub fn show(&self, title: String, body: String, sound: bool) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .try_send(Job {
                title,
                body,
                sound,
                reply: tx,
            })
            .map_err(|_| "The notification queue is unavailable.".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Windows did not confirm notification delivery.".to_string())?
    }
}
fn register_shortcut() -> Result<()> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    register_identity(&executable)?;
    let programs = std::path::PathBuf::from(
        std::env::var_os("APPDATA").ok_or("Windows profile directory not found.")?,
    )
    .join("Microsoft/Windows/Start Menu/Programs");
    let programs = if blackoutnet::installation::current().mode == "installed" {
        programs.join("BlackoutNet")
    } else {
        programs
    };
    std::fs::create_dir_all(&programs).map_err(|e| e.to_string())?;
    let wide = |s: &std::ffi::OsStr| {
        s.to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    let target = wide(executable.as_os_str());
    let shortcut = wide(programs.join("BlackoutNet.lnk").as_os_str());
    let app_id: Vec<u16> = APP_ID.encode_utf16().chain(Some(0)).collect();
    // PROPVARIANT owns its string and runs PropVariantClear on Drop. Allocate
    // with the COM allocator, never point it at a Rust Vec's buffer.
    unsafe {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(PCWSTR(target.as_ptr()))
            .map_err(|e| e.to_string())?;
        link.SetIconLocation(PCWSTR(target.as_ptr()), 0)
            .map_err(|e| e.to_string())?;
        let store: IPropertyStore = link.cast().map_err(|e| e.to_string())?;
        let mut value = PROPVARIANT::default();
        (*value.Anonymous.Anonymous).vt = VT_LPWSTR;
        (*value.Anonymous.Anonymous).Anonymous.pwszVal =
            windows::Win32::UI::Shell::SHStrDupW(PCWSTR(app_id.as_ptr()))
                .map_err(|e| e.to_string())?;
        let key = PROPERTYKEY {
            fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
            pid: 5,
        };
        store.SetValue(&key, &value).map_err(|e| e.to_string())?;
        let mut activator = PROPVARIANT::default();
        let guid =
            windows::Win32::System::Com::CoTaskMemAlloc(std::mem::size_of::<GUID>()).cast::<GUID>();
        if guid.is_null() {
            return Err("Not enough memory to register notifications.".into());
        }
        guid.write(GUID::from_u128(0xa8d013d8_062f_4ec9_b83c_831e78c12ce4));
        (*activator.Anonymous.Anonymous).vt = windows::Win32::System::Variant::VT_CLSID;
        (*activator.Anonymous.Anonymous).Anonymous.puuid = guid;
        let activator_key = PROPERTYKEY {
            fmtid: key.fmtid,
            pid: 26,
        };
        store
            .SetValue(&activator_key, &activator)
            .map_err(|e| e.to_string())?;
        store.Commit().map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        file.Save(PCWSTR(shortcut.as_ptr()), true)
            .map_err(|e| e.to_string())?;
    }
    if blackoutnet::installation::current().mode=="installed" {
        if let Err(error)=retire_legacy_shortcut(&programs.parent().unwrap().join("BlackoutNet.lnk")) {
            blackoutnet::telemetry::event("legacy_shortcut_error",serde_json::json!({"error":error}));
        }
    }
    unsafe {windows_sys::Win32::UI::Shell::SHChangeNotify(windows_sys::Win32::UI::Shell::SHCNE_UPDATEITEM as i32,windows_sys::Win32::UI::Shell::SHCNF_PATHW,shortcut.as_ptr().cast(),std::ptr::null());}
    Ok(())
}

fn retire_legacy_shortcut(path:&std::path::Path)->Result<()> {
    if !path.is_file(){return Ok(())}
    let wide:Vec<u16>=path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    unsafe {
        let link:IShellLinkW=CoCreateInstance(&ShellLink,None,CLSCTX_INPROC_SERVER).map_err(|e|e.to_string())?;
        let file:IPersistFile=link.cast().map_err(|e|e.to_string())?;
        file.Load(PCWSTR(wide.as_ptr()),windows::Win32::System::Com::STGM_READ).map_err(|e|e.to_string())?;
        let store:IPropertyStore=link.cast().map_err(|e|e.to_string())?;
        if crate::window_identity::text(&store,5).map_err(|e|e.to_string())?!=APP_ID{return Ok(())}
    }
    let backup=blackoutnet::settings::directory().join(format!("legacy-shortcut-{}.lnk.bak",chrono::Utc::now().format("%Y%m%dT%H%M%S%.3f")));
    // Move only the exact legacy shortcut carrying our AppUserModelID. Keep a
    // backup outside Start Menu indexing; never touch arbitrary user shortcuts.
    std::fs::rename(path,&backup).map_err(|e|e.to_string())?;
    unsafe {windows_sys::Win32::UI::Shell::SHChangeNotify(windows_sys::Win32::UI::Shell::SHCNE_DELETE as i32,windows_sys::Win32::UI::Shell::SHCNF_PATHW,wide.as_ptr().cast(),std::ptr::null());}
    blackoutnet::telemetry::event("legacy_shortcut_retired",serde_json::json!({"backup":backup}));
    Ok(())
}

fn register_identity(executable: &std::path::Path) -> Result<()> {
    // Unpackaged desktop notifications use a stub CLSID and a protocol launch.
    // Only the fixed --notification argument is accepted from the protocol;
    // arbitrary URLs never become command-line operations.
    let app_key = format!("Software\\Classes\\AppUserModelId\\{APP_ID}");
    registry_string(&app_key, "DisplayName", "BlackoutNet")?;
    registry_string(&app_key, "CustomActivator", ACTIVATOR)?;
    let icon = blackoutnet::settings::directory().join("notification-icon.png");
    std::fs::create_dir_all(blackoutnet::settings::directory()).map_err(|e| e.to_string())?;
    std::fs::write(&icon, include_bytes!("../icons/icon.png")).map_err(|e| e.to_string())?;
    registry_string(&app_key, "IconUri", &icon.to_string_lossy())?;
    registry_string("Software\\Classes\\blackoutnet", "", "URL:BlackoutNet")?;
    registry_string("Software\\Classes\\blackoutnet", "URL Protocol", "")?;
    registry_string(
        "Software\\Classes\\blackoutnet\\shell\\open\\command",
        "",
        &format!("\"{}\" --notification", executable.display()),
    )?;
    Ok(())
}
fn registry_string(path: &str, name: &str, value: &str) -> Result<()> {
    use windows_sys::Win32::System::Registry::*;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let (path, name, value) = (wide(path), wide(name), wide(value));
    let mut key = std::ptr::null_mut();
    unsafe {
        let code = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if code != 0 {
            return Err(format!("Notification registration: Windows {code}"));
        }
        let code = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        );
        RegCloseKey(key);
        if code != 0 {
            return Err(format!("Notification setting: Windows {code}"));
        }
    }
    Ok(())
}
