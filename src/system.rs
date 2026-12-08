use serde::Serialize;
use windows::Win32::{
    Networking::NetworkListManager::{INetworkListManager, NetworkListManager},
    System::Com::*,
};
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::{Power::*, Registry::*},
};
#[derive(Clone, Default, Serialize)]
pub struct Environment {
    pub online: Option<bool>,
    pub battery: Option<bool>,
    pub percent: Option<u8>,
    pub battery_saver: Option<bool>,
}
pub fn environment() -> Environment {
    let mut p = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut p) } != 0;
    let online = unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let result =
            CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL)
                .and_then(|m| m.IsConnectedToInternet())
                .ok()
                .map(|v| v.as_bool());
        if init.is_ok() {
            CoUninitialize();
        }
        result
    };
    Environment {
        online,
        battery: if ok && p.ACLineStatus <= 1 {
            Some(p.ACLineStatus == 0)
        } else {
            None
        },
        percent: if ok && p.BatteryLifePercent <= 100 {
            Some(p.BatteryLifePercent)
        } else {
            None
        },
        battery_saver: ok.then_some(p.SystemStatusFlag == 1),
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
#[derive(Clone,Default,Serialize)]
pub struct AutostartStatus {
    pub enabled:bool,
    pub registered:bool,
    pub needs_repair:bool,
    pub error:Option<String>,
}
fn matches_autostart(value:&str,exe:&std::path::Path)->bool {
    // Compare the entire command, including the background argument. Do not
    // mistake another executable with a similar filename for this installation.
    value.trim().replace('/',"\\").eq_ignore_ascii_case(&format!("\"{}\" --background",exe.display()).replace('/',"\\"))
}
fn read_autostart()->Result<Option<String>,String>{
    unsafe {
        let mut key=std::ptr::null_mut();
        let code=RegOpenKeyExW(HKEY_CURRENT_USER,wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run").as_ptr(),0,KEY_QUERY_VALUE,&mut key);
        if code==2{return Ok(None)}
        if code!=ERROR_SUCCESS{return Err(format!("Windows startup: {code}"));}
        let mut bytes=0u32;let mut kind=0u32;let name=wide("BlackoutNet");
        let code=RegQueryValueExW(key,name.as_ptr(),std::ptr::null(),&mut kind,std::ptr::null_mut(),&mut bytes);
        if code==2{RegCloseKey(key);return Ok(None)}
        if code!=0 || kind!=REG_SZ || bytes>32768 || bytes%2!=0 {RegCloseKey(key);return Err("Could not read the Windows startup entry.".into());}
        let mut value=vec![0u16;bytes as usize/2];
        let code=RegQueryValueExW(key,name.as_ptr(),std::ptr::null(),&mut kind,value.as_mut_ptr().cast(),&mut bytes);
        RegCloseKey(key);
        if code!=0{return Err(format!("Windows startup: {code}"))}
        while value.last()==Some(&0){value.pop();}
        Ok(Some(String::from_utf16_lossy(&value)))
    }
}
pub fn autostart_status()->AutostartStatus {
    match read_autostart().and_then(|v|Ok((v,std::env::current_exe().map_err(|e|e.to_string())?))) {
        Ok((value,exe))=>{
            let enabled=value.as_ref().is_some_and(|s|matches_autostart(s,&exe));
            AutostartStatus{enabled,registered:value.is_some(),needs_repair:value.is_some()&&!enabled,error:None}
        },
        Err(error)=>AutostartStatus{error:Some(error),..Default::default()},
    }
}
pub fn autostart(enable: Option<bool>) -> Result<bool, String> {
    if enable.is_none(){let state=autostart_status();return state.error.map_or(Ok(state.enabled),Err);}
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    if enable==Some(false) && read_autostart()?.is_some_and(|s|!matches_autostart(&s,&exe)) {
        return Err("Windows startup points to another copy. Use this copy at sign-in before changing that entry.".into());
    }
    unsafe {
        let mut key = std::ptr::null_mut();
        let access = if enable.is_some() {
            KEY_QUERY_VALUE | KEY_SET_VALUE
        } else {
            KEY_QUERY_VALUE
        };
        let code = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run").as_ptr(),
            0,
            std::ptr::null(),
            0,
            access,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if code != ERROR_SUCCESS {
            return Err(format!("Windows startup: {code}"));
        }
        let name = wide("BlackoutNet");
        let result = if let Some(on) = enable {
            let code = if on {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                let value = wide(&format!("\"{}\" --background", exe.display()));
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            } else {
                RegDeleteValueW(key, name.as_ptr())
            };
            if code == 0 || (!on && code == 2) {
                Ok(on)
            } else {
                Err(format!("Windows startup: {code}"))
            }
        } else {
            let mut size = 0;
            Ok(RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            ) == 0)
        };
        RegCloseKey(key);
        result
    }
}
#[cfg(test)]
mod startup_tests {
    use super::*;
    #[test] fn startup_matches_this_copy_and_exact_background_argument(){
        let exe=std::path::Path::new(r"C:\Apps\BlackoutNet\BlackoutNet.exe");
        assert!(matches_autostart(r#""c:\apps\BLACKOUTNET\BlackoutNet.exe" --background"#,exe));
        assert!(!matches_autostart(r#""D:\Portable\BlackoutNet.exe" --background"#,exe));
        assert!(!matches_autostart(r#""C:\Apps\BlackoutNet\BlackoutNet.exe" --engine"#,exe));
        assert!(!matches_autostart(r#""C:\Apps\BlackoutNet\BlackoutNet.exe" --background extra"#,exe));
    }
}
