//! Read-only USB inventory for identifiable Wi-Fi devices outside the Net class.
//! These rows are informational and never enter the network engine's candidates.
use serde::Serialize;
use std::{mem::size_of, ptr::{null, null_mut}};
use windows_sys::{core::w, Win32::{
    Devices::DeviceAndDriverInstallation::*,
    Foundation::{GetLastError, ERROR_NO_MORE_ITEMS},
    System::Registry::REG_SZ,
}};

#[derive(Debug, Serialize)]
pub struct UnavailableAdapter {
    pub id: String,
    pub description: String,
    pub windows_name: String,
    pub driver: String,
    pub reason: String,
}
struct DeviceSet(HDEVINFO);
impl Drop for DeviceSet {
    fn drop(&mut self) { unsafe { SetupDiDestroyDeviceInfoList(self.0); } }
}
fn property(set: HDEVINFO, info: &SP_DEVINFO_DATA, key: u32) -> String {
    let mut value = [0u16; 2048];
    let (mut kind, mut bytes) = (0, 0);
    let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(set, info, key, &mut kind,
        value.as_mut_ptr().cast(), size_of_val(&value) as u32, &mut bytes) };
    if ok == 0 || kind != REG_SZ || bytes < 2 || bytes as usize > size_of_val(&value) || bytes % 2 != 0 {
        return String::new();
    }
    let value = &value[..bytes as usize / 2];
    String::from_utf16_lossy(&value[..value.iter().position(|&c| c == 0).unwrap_or(value.len())])
}
fn classify(id: &str, name: &str, class: &str, service: &str) -> Option<UnavailableAdapter> {
    if class.eq_ignore_ascii_case("Net") { return None; }
    let identity = id.to_ascii_uppercase();
    let hardware = identity.strip_prefix("USB\\")?.split('\\').next()?;
    let model = if hardware == "VID_148F&PID_7601" || hardware.starts_with("VID_148F&PID_7601&") {
        "Ralink / MediaTek MT7601U".to_owned()
    } else {
        let lower = name.to_ascii_lowercase();
        if !["wi-fi", "wifi", "wlan", "wireless lan"].iter().any(|word| lower.contains(word)) { return None; }
        name.to_owned()
    };
    let reason = if service.eq_ignore_ascii_case("WinUSB") {
        "WinUSB is installed. A Wi-Fi network driver is required."
    } else {
        "Windows detects this USB device, but has not registered it as a network adapter. Check its Wi-Fi driver in Device Manager."
    };
    Some(UnavailableAdapter { id: id.into(), description: model, windows_name: name.into(),
        driver: if service.is_empty() { "Not reported".into() } else { service.into() }, reason: reason.into() })
}
pub fn read() -> Result<Vec<UnavailableAdapter>, String> {
    let raw = unsafe { SetupDiGetClassDevsW(null(), w!("USB"), null_mut(), DIGCF_PRESENT | DIGCF_ALLCLASSES) };
    if raw == -1 { return Err("Could not check connected USB Wi-Fi devices.".into()); }
    let set = DeviceSet(raw);
    let mut result = Vec::new();
    for index in 0..4096 {
        let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        if unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) } == 0 {
            if unsafe { GetLastError() } == ERROR_NO_MORE_ITEMS { return Ok(result); }
            return Err("Could not finish checking connected USB Wi-Fi devices.".into());
        }
        let mut id = [0u16; 1024];
        if unsafe { SetupDiGetDeviceInstanceIdW(set.0, &info, id.as_mut_ptr(), id.len() as u32, null_mut()) } == 0 { continue; }
        let id = String::from_utf16_lossy(&id[..id.iter().position(|&c| c == 0).unwrap_or(id.len())]);
        let friendly = property(set.0, &info, SPDRP_FRIENDLYNAME);
        let name = if friendly.is_empty() { property(set.0, &info, SPDRP_DEVICEDESC) } else { friendly };
        if let Some(device) = classify(&id, &name, &property(set.0, &info, SPDRP_CLASS), &property(set.0, &info, SPDRP_SERVICE)) {
            result.push(device);
        }
    }
    Err("USB device enumeration exceeded its safety limit.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winusb_ralink_is_visible_but_not_a_network_candidate() {
        let device = classify(r"USB\VID_148F&PID_7601\1.0", "802.11 n WLAN", "USBDevice", "WinUSB").unwrap();
        assert_eq!(device.description, "Ralink / MediaTek MT7601U");
        assert!(device.reason.starts_with("WinUSB is installed."));
        assert!(classify(&device.id, &device.windows_name, "Net", "netr28ux").is_none());
    }
    #[test]
    fn unrelated_usb_devices_are_not_wifi_just_because_they_use_winusb() {
        assert!(classify(r"USB\VID_1234&PID_1111\1", "Printer", "USBDevice", "WinUSB").is_none());
        assert!(classify(r"USB\VID_148F&PID_76010\1", "Unknown USB", "USBDevice", "WinUSB").is_none());
        assert!(classify(r"USB\VID_8087&PID_0026\1", "Intel Wireless Bluetooth", "Bluetooth", "BTHUSB").is_none());
    }
    #[test]
    fn missing_or_other_driver_does_not_claim_winusb() {
        let device = classify(r"USB\VID_1234&PID_2222\1", "USB WLAN", "Unknown", "").unwrap();
        assert_eq!(device.driver, "Not reported");
        assert!(!device.reason.contains("WinUSB"));
    }
}
