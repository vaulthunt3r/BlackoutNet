//! Read-only driver reporting. These flags are not writable AP settings.
use serde::Serialize;
use std::{
    io::Read,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
#[derive(Default, Serialize)]
pub struct Radio {
    pub name: String,
    pub direct_go: Option<bool>,
    pub go_5ghz: Option<bool>,
    pub go_6ghz: Option<bool>,
    pub go_wpa3: Option<bool>,
    pub driver_mobile_ap_clients: Option<u32>,
}
fn parse(text: &str) -> Vec<Radio> {
    let mut result: Vec<Radio> = vec![];
    for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            if matches!(key.trim(), "Interface name" | "Имя интерфейса") {
                result.push(Radio { name: value.trim().into(), ..Default::default() });
                continue;
            }
            let Some(radio) = result.last_mut() else { continue };
            let boolean = match value.trim().to_lowercase().as_str() {
                "supported" | "поддерживается" => Some(true),
                "not supported" | "не поддерживается" => Some(false),
                _ => None,
            };
            match key.trim() {
                "Wi-Fi Direct GO" => radio.direct_go = boolean,
                "P2P GO on 5 GHz" | "P2P GO на 5 ГГц" => radio.go_5ghz = boolean,
                "P2P GO on 6 GHz" | "P2P GO на 6 ГГц" => radio.go_6ghz = boolean,
                "P2P Sae on GO" => radio.go_wpa3 = boolean,
                "P2P Max Mobile AP Clients" | "Максимальное число клиентов мобильных точек беспроводного доступа (AP) P2P" => {
                    radio.driver_mobile_ap_clients = value.trim().parse().ok()
                }
                _ => {}
            }
    }
    result
}
fn decode(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.into();
    }
    use windows_sys::Win32::Globalization::{GetOEMCP, MultiByteToWideChar};
    let mut wide = vec![0u16; bytes.len() + 1];
    let count = unsafe {
        MultiByteToWideChar(
            GetOEMCP(),
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            wide.as_mut_ptr(),
            wide.len() as i32,
        )
    };
    if count > 0 {
        String::from_utf16_lossy(&wide[..count as usize])
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}
pub fn read() -> Result<Vec<Radio>, String> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut child = Command::new(std::path::PathBuf::from(root).join("System32/netsh.exe"))
        .args(["wlan", "show", "wirelesscapabilities"])
        .creation_flags(0x08000000)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("No netsh response")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        stdout
            .take(1024 * 1024)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Windows did not return driver capabilities within 8 seconds.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let bytes = reader
        .join()
        .map_err(|_| "Capability reading was interrupted")?
        .map_err(|e| e.to_string())?;
    let result = parse(&decode(&bytes));
    if result.is_empty() {
        return Err(
            "Windows did not provide a recognizable access point capability report.".into(),
        );
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn russian_driver_report_preserves_ap_capabilities() {
        let parsed = parse("Имя интерфейса: Беспроводная сеть\nWi-Fi Direct GO : поддерживается\nP2P GO на 5 ГГц : Поддерживается\nP2P GO на 6 ГГц : Не поддерживается\nP2P Sae on GO : Не поддерживается\nМаксимальное число клиентов мобильных точек беспроводного доступа (AP) P2P : 8");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Беспроводная сеть");
        assert_eq!(parsed[0].direct_go, Some(true));
        assert_eq!(parsed[0].go_5ghz, Some(true));
        assert_eq!(parsed[0].go_6ghz, Some(false));
        assert_eq!(parsed[0].go_wpa3, Some(false));
        assert_eq!(parsed[0].driver_mobile_ap_clients, Some(8));
    }
    #[test]
    fn go_security_does_not_inherit_station_wpa3() {
        let parsed = parse(
            "Interface name: Intel\nWi-Fi Direct GO : Supported\nSAE Authentication : Supported\nP2P Sae on GO : Not Supported\nP2P GO on 5 GHz : Supported\nP2P GO on 6 GHz : Not Supported\nP2P Max Mobile AP Clients : 8\nInterface name: USB\nWi-Fi Direct GO : Unknown",
        );
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].go_wpa3, Some(false));
        assert_eq!(parsed[0].go_5ghz, Some(true));
        assert_eq!(parsed[0].driver_mobile_ap_clients, Some(8));
        assert_eq!(parsed[1].direct_go, None);
    }
}
