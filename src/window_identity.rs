//! Bind taskbar grouping/relaunch to this executable, not an older shortcut.
use windows::{core::{GUID,PCWSTR},Win32::{Foundation::PROPERTYKEY,System::{Com::StructuredStorage::PROPVARIANT,Variant::VT_LPWSTR},UI::Shell::{PropertiesSystem::{IPropertyStore,SHGetPropertyStoreForWindow},SHStrDupW}}};

fn key(pid:u32)->PROPERTYKEY {PROPERTYKEY{fmtid:GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),pid}}
pub fn text(store:&IPropertyStore,pid:u32)->windows::core::Result<String>{
    unsafe {
        let value=store.GetValue(&key(pid))?;
        if value.Anonymous.Anonymous.vt!=VT_LPWSTR{return Ok(String::new())}
        Ok(value.Anonymous.Anonymous.Anonymous.pwszVal.to_string()?)
    }
}
fn set(store:&IPropertyStore,pid:u32,text:&str)->windows::core::Result<()> {
    let wide:Vec<u16>=text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut value=PROPVARIANT::default();
        (*value.Anonymous.Anonymous).vt=VT_LPWSTR;
        (*value.Anonymous.Anonymous).Anonymous.pwszVal=SHStrDupW(PCWSTR(wide.as_ptr()))?;
        store.SetValue(&key(pid),&value)
    }
}
pub fn apply(window:&tauri::WebviewWindow)->Result<(),String>{
    // Tauri/Tao sets ICON_SMALL, but leaves ICON_BIG unset by default.
    // Taskbar/Alt-Tab need their own native icon, even with shell identity set.
    unsafe {
        use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW,UI::WindowsAndMessaging::*};
        let module=GetModuleHandleW(std::ptr::null());
        let icon=LoadImageW(module,32512usize as *const u16,IMAGE_ICON,0,0,LR_DEFAULTSIZE|LR_SHARED);
        if icon.is_null(){return Err(format!("Loading the taskbar icon: {}",std::io::Error::last_os_error()));}
        SendMessageW(window.hwnd().map_err(|e|e.to_string())?.0,WM_SETICON,ICON_BIG as usize,icon as isize);
        // LR_SHARED keeps this executable resource alive for the process lifetime.
    }
    let executable=std::env::current_exe().map_err(|e|e.to_string())?;
    let store:IPropertyStore=unsafe {SHGetPropertyStoreForWindow(window.hwnd().map_err(|e|e.to_string())?)}.map_err(|e|e.to_string())?;
    // Set relaunch properties before the explicit window AppUserModelID.
    for (id,value) in [(2,format!("\"{}\"",executable.display())),(3,format!("{},-32512",executable.display())),(4,"BlackoutNet".into()),(5,crate::desktop_notifications::APP_ID.into())] {
        set(&store,id,&value).map_err(|e|e.to_string())?;
    }
    unsafe {store.Commit()}.map_err(|e|e.to_string())?;
    Ok(())
}
pub fn verify(window:&tauri::WebviewWindow)->Result<serde_json::Value,String>{
    let store:IPropertyStore=unsafe {SHGetPropertyStoreForWindow(window.hwnd().map_err(|e|e.to_string())?)}.map_err(|e|e.to_string())?;
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let command=text(&store,2).map_err(|e|e.to_string())?;
    let icon=text(&store,3).map_err(|e|e.to_string())?;
    let name=text(&store,4).map_err(|e|e.to_string())?;
    let id=text(&store,5).map_err(|e|e.to_string())?;
    let large_icon=unsafe {windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(window.hwnd().map_err(|e|e.to_string())?.0,windows_sys::Win32::UI::WindowsAndMessaging::WM_GETICON,1,0)}!=0;
    let passed=large_icon&&command==format!("\"{}\"",exe.display())&&icon==format!("{},-32512",exe.display())&&name=="BlackoutNet"&&id==crate::desktop_notifications::APP_ID;
    if !passed {return Err("Window identity does not match the current executable.".into())}
    Ok(serde_json::json!({"passed":passed,"large_icon":large_icon,"command":command,"icon":icon,"app_id":id}))
}

pub fn clear(hwnd:windows_sys::Win32::Foundation::HWND){
    // Windows does not free values placed in this store on our behalf.
    unsafe {
        if let Ok(store)=SHGetPropertyStoreForWindow::<IPropertyStore>(windows::Win32::Foundation::HWND(hwnd)) {
            for id in [2,3,4,5] {let _=store.SetValue(&key(id),&PROPVARIANT::default());}
        }
    }
}
