//! Native WLAN operations live on one worker thread. The WLAN handle owns our
//! StartUsing reference. Dropping it releases only this application's reference.
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    net::Ipv4Addr,
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::HANDLE,
        NetworkManagement::{IpHelper::*, WiFi::*},
        Networking::WinSock::AF_INET,
        System::Services::*,
    },
    core::GUID,
};

pub type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Hosted,
    WifiDirect,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Adapter {
    pub id: String,
    pub name: String,
    pub description: String,
    pub connected: bool,
    pub capable: Option<bool>,
    pub radio: String,
    pub radio_on: bool,
}
impl PartialEq for Adapter {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Adapter {}
impl std::fmt::Display for Adapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Peer {
    #[serde(default)]
    pub hardware_address: Option<String>,
    pub mac: String,
    pub authenticated: bool,
    pub ip: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub active_adapter: Option<String>,
    pub adapters: Vec<Adapter>,
    pub state: i32,
    pub ssid: String,
    pub interface: Option<String>,
    pub interface_id: Option<String>,
    pub ip: Option<String>,
    pub dhcp_service: bool,
    pub peers: Vec<Peer>,
    pub counters: Option<(u64, u64)>,
    pub frequency: u32,
    pub owned: bool,
    pub error: Option<String>,
}
pub enum Command {
    StartDirect {
        prepare_adapter: bool,
        adapter: String,
        ssid: String,
        password: String,
    },
    StopDirect,
    Start {
        prepare_adapter: bool,
        adapter: String,
        ssid: String,
        password: String,
        repair: bool,
    },
    Stop,
    Ping(String),
    Diagnose,
    Quit,
}
pub enum Event {
    Snapshot(Snapshot),
    Log(String),
    Step(usize, crate::progress::Status, String),
    StartupFinished(Option<String>),
    Done,
    Exited,
}
pub struct Worker {
    pub tx: mpsc::Sender<Command>,
    pub rx: mpsc::Receiver<Event>,
}

pub fn validate_credentials(ssid: &str, password: &str) -> Result<()> {
    if ssid.is_empty() || ssid.len() > 32 || ssid.chars().any(char::is_control) {
        return Err("Network name: 1–32 UTF-8 bytes, without control characters.".into());
    }
    if !(8..=63).contains(&password.len()) || !password.bytes().all(|b| (32..=126).contains(&b)) {
        return Err("Password: 8–63 printable ASCII characters.".into());
    }
    Ok(())
}

/// Check candidate eligibility. Native Wi-Fi chooses the physical adapter itself;
/// capability checks cannot prove which adapter Windows will actually select.
pub fn start_guard(adapters: &[Adapter], selected: &str) -> Result<()> {
    if adapters.iter().any(|a| a.capable.is_none()) {
        return Err(
            "Could not verify Hosted Network support for every adapter. Startup blocked."
                .into(),
        );
    }
    let candidates: Vec<_> = adapters
        .iter()
        .filter(|a| a.capable == Some(true))
        .collect();
    if candidates.is_empty() {
        return Err("Connect a USB Wi-Fi adapter with Hosted Network support. No compatible adapter is currently connected.".into());
    }
    if candidates.len() != 1 {
        return Err("Exactly one Hosted Network adapter is required. Windows selects the adapter; the chosen device cannot currently be assigned safely.".into());
    }
    let nic = candidates[0];
    if nic.id != selected {
        return Err("The selected adapter does not provide Hosted Network.".into());
    }
    if nic.connected {
        return Err("This adapter is in use by a regular Wi-Fi connection. Startup blocked to avoid interrupting it.".into());
    }
    Ok(())
}

pub fn automatic_adapter(adapters: &[Adapter]) -> Option<String> {
    adapters
        .iter()
        .find_map(|a| start_guard(adapters, &a.id).is_ok().then(|| a.id.clone()))
}
pub fn mode_guard(mode: Mode, adapters: &[Adapter], selected: &str) -> Result<()> {
    if mode == Mode::Hosted {
        return start_guard(adapters, selected);
    }
    if adapters.is_empty() {
        return Err("Connect a Wi-Fi Direct compatible adapter.".into());
    }
    if !selected.is_empty() {
        let adapter = adapters.iter().find(|a| a.id == selected).ok_or("The selected Wi-Fi adapter is no longer available.")?;
        if !adapter.radio_on { return Err("Turn on the selected Wi-Fi adapter in Windows and try again.".into()); }
    }
    if !adapters.iter().any(|a| a.radio_on) {
        return Err("Turn on Wi-Fi in Windows and try again.".into());
    }
    Ok(())
}

pub fn mode_for_adapter(adapters: &[Adapter], selected: &str) -> Result<Mode> {
    let adapter = adapters.iter().find(|a| a.id == selected).ok_or("Choose an available Wi-Fi adapter.")?;
    Ok(if adapter.capable == Some(true) { Mode::Hosted } else { Mode::WifiDirect })
}
fn direct_selection_matches(selected: &str, actual: Option<&str>, adapters: &[Adapter]) -> Result<bool> {
    if selected.is_empty() { return Ok(true); }
    match actual {
        Some(id) if id.eq_ignore_ascii_case(selected) => Ok(true),
        Some(actual) => {
            let name = |id: &str| adapters.iter().find(|a| a.id.eq_ignore_ascii_case(id)).map(|a| a.description.as_str());
            let chosen = name(actual).unwrap_or("another adapter");
            let requested = name(selected).unwrap_or("the selected adapter");
            Err(format!("Windows assigned Wi-Fi Direct to {chosen}, instead of {requested}. The network was not started. Select {chosen} to use that device. The Wi-Fi Direct API cannot force Windows to use a different adapter."))
        },
        None => Ok(false),
    }
}

fn check(code: u32, context: &str) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        let hint = if code == 5 {
            " Run the app as administrator."
        } else {
            ""
        };
        Err(format!(
            "{context}: {} (0x{code:08X}).{hint}",
            std::io::Error::from_raw_os_error(code as i32)
        ))
    }
}
#[allow(non_upper_case_globals)] // Keep the Windows SDK constant names.
fn hosted_check(code: u32, reason: WLAN_HOSTED_NETWORK_REASON, context: &str) -> Result<()> {
    if code == 0 {
        return Ok(());
    }
    let detail = match reason {
        wlan_hosted_network_reason_gp_denied => "Startup is blocked by Windows policy.",
        wlan_hosted_network_reason_interface_unavailable => {
            "The virtual access point adapter is unavailable."
        }
        wlan_hosted_network_reason_ap_start_failed => "The driver could not start the access point.",
        wlan_hosted_network_reason_virtual_station_blocking_use => {
            "Another virtual Wi-Fi session is blocking startup."
        }
        wlan_hosted_network_reason_incompatible_connection_started => {
            "An incompatible Wi-Fi connection is active."
        }
        _ => "Windows did not prepare the access point.",
    };
    Err(format!(
        "{context}: {detail} Windows code {code}, WLAN reason {reason}."
    ))
}
fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|x| *x == 0).unwrap_or(s.len())])
}
pub fn guid(g: &GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}
fn mac(m: &[u8]) -> String {
    m.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

struct WlanMemory(*mut c_void);
impl Drop for WlanMemory {
    fn drop(&mut self) {
        unsafe { WlanFreeMemory(self.0) }
    }
}
struct MibMemory(*mut c_void);
impl Drop for MibMemory {
    fn drop(&mut self) {
        unsafe { FreeMibTable(self.0) }
    }
}
struct Wlan {
    handle: HANDLE,
    owned: bool,
    driver_start_failed: bool,
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, null());
        }
    }
}
impl Wlan {
    fn initialize_hosted(&self) -> Result<()> {
        let mut reason = 0;
        let code = unsafe { WlanHostedNetworkInitSettings(self.handle, &mut reason, null()) };
        hosted_check(code, reason, "Preparing the access point")
    }
    #[allow(non_upper_case_globals)]
    fn wait_ready(&self, selected: &str) -> Result<Snapshot> {
        for _ in 0..20 {
            let current = self.snapshot()?;
            start_guard(&current.adapters, selected)?;
            match current.state {
                wlan_hosted_network_idle => return Ok(current),
                wlan_hosted_network_active => return Err("Another app already started the access point. Stop it before changing settings.".into()),
                _ => thread::sleep(Duration::from_millis(300)),
            }
        }
        Err("Windows did not prepare the virtual access point adapter. USB Hosted Network support does not guarantee Windows selected that adapter. WLAN diagnostics are required; the network has not started.".into())
    }
    fn open() -> Result<Self> {
        let mut handle = null_mut();
        let mut version = 0;
        check(
            unsafe { WlanOpenHandle(2, null(), &mut version, &mut handle) },
            "Opening WLAN",
        )?;
        Ok(Self {
            handle,
            owned: false,
            driver_start_failed: false,
        })
    }
    fn query(&self, id: &GUID, opcode: WLAN_INTF_OPCODE) -> Result<Vec<u8>> {
        let mut p = null_mut();
        let mut size = 0;
        let mut ty = 0;
        check(
            unsafe {
                WlanQueryInterface(self.handle, id, opcode, null(), &mut size, &mut p, &mut ty)
            },
            "Reading the adapter",
        )?;
        let _mem = WlanMemory(p);
        if p.is_null() || size > 1024 * 1024 {
            return Err("Invalid WLAN API response.".into());
        }
        Ok(unsafe { std::slice::from_raw_parts(p.cast::<u8>(), size as usize) }.to_vec())
    }
    fn interfaces(&self) -> Result<Vec<(GUID, Adapter)>> {
        let mut p = null_mut();
        check(
            unsafe { WlanEnumInterfaces(self.handle, null(), &mut p) },
            "Wi-Fi adapter list",
        )?;
        let _mem = WlanMemory(p.cast());
        if p.is_null() {
            return Err("WLAN did not return an adapter list.".into());
        }
        let list = unsafe {
            std::slice::from_raw_parts(
                (*p).InterfaceInfo.as_ptr(),
                (*p).dwNumberOfItems.min(256) as usize,
            )
        };
        let mut adapters = Vec::new();
        for item in list {
            let cap = self
                .query(&item.InterfaceGuid, wlan_intf_opcode_hosted_network_capable)
                .ok()
                .filter(|v| v.len() >= 4)
                .map(|v| u32::from_ne_bytes(v[..4].try_into().unwrap()) != 0);
            let radios = self.radios(&item.InterfaceGuid);
            let radio_on = radios.as_ref().is_ok_and(|s| {
                !s.is_empty()
                    && s.iter()
                        .all(|r| r.dot11SoftwareRadioState == 1 && r.dot11HardwareRadioState == 1)
            });
            let radio = match radios {
                Ok(s) => s
                    .iter()
                    .map(|r| {
                        format!(
                            "PHY {} · hardware {} / software {}",
                            r.dwPhyIndex,
                            radio_name(r.dot11HardwareRadioState),
                            radio_name(r.dot11SoftwareRadioState)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
                Err(e) => e,
            };
            let name = if_row(&item.InterfaceGuid)
                .map(|row| wide(&row.Alias))
                .unwrap_or_else(|_| wide(&item.strInterfaceDescription));
            adapters.push((
                item.InterfaceGuid,
                Adapter {
                    id: guid(&item.InterfaceGuid),
                    name,
                    description: wide(&item.strInterfaceDescription),
                    connected: item.isState == wlan_interface_state_connected,
                    capable: cap,
                    radio,
                    radio_on,
                },
            ));
        }
        Ok(adapters)
    }
    fn radios(&self, id: &GUID) -> Result<Vec<WLAN_PHY_RADIO_STATE>> {
        let bytes = self.query(id, wlan_intf_opcode_radio_state)?;
        if bytes.len() < 4 {
            return Err("Radio information is unavailable.".into());
        }
        let count = u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize;
        if count > 64 || bytes.len() < 4 + count * size_of::<WLAN_PHY_RADIO_STATE>() {
            return Err("Invalid PHY list.".into());
        }
        Ok((0..count)
            .map(|i| unsafe {
                bytes
                    .as_ptr()
                    .add(4 + i * size_of::<WLAN_PHY_RADIO_STATE>())
                    .cast::<WLAN_PHY_RADIO_STATE>()
                    .read_unaligned()
            })
            .collect())
    }
    fn property<T: Copy>(&self, opcode: WLAN_HOSTED_NETWORK_OPCODE) -> Result<T> {
        let mut p = null_mut();
        let mut len = 0;
        let mut ty = 0;
        check(
            unsafe {
                WlanHostedNetworkQueryProperty(
                    self.handle,
                    opcode,
                    &mut len,
                    &mut p,
                    &mut ty,
                    null(),
                )
            },
            "Hosted Network settings",
        )?;
        let _mem = WlanMemory(p);
        if p.is_null() || len < size_of::<T>() as u32 {
            return Err("Incomplete Hosted Network response.".into());
        }
        Ok(unsafe { p.cast::<T>().read_unaligned() })
    }
    fn set<T>(&self, opcode: WLAN_HOSTED_NETWORK_OPCODE, value: &T) -> Result<()> {
        let mut reason = 0;
        check(
            unsafe {
                WlanHostedNetworkSetProperty(
                    self.handle,
                    opcode,
                    size_of::<T>() as u32,
                    (value as *const T).cast(),
                    &mut reason,
                    null(),
                )
            },
            &format!("Configuring Hosted Network, reason {reason}"),
        )
    }
    fn snapshot(&self) -> Result<Snapshot> {
        let adapters = self.interfaces()?.into_iter().map(|(_, a)| a).collect();
        let mut p = null_mut();
        check(
            unsafe { WlanHostedNetworkQueryStatus(self.handle, &mut p, null()) },
            "Hosted Network status",
        )?;
        let _mem = WlanMemory(p.cast());
        if p.is_null() {
            return Err("WLAN did not return network status.".into());
        }
        let status = unsafe { &*p };
        let settings = self
            .property::<WLAN_HOSTED_NETWORK_CONNECTION_SETTINGS>(
                wlan_hosted_network_opcode_connection_settings,
            )
            .ok();
        let ssid = settings
            .map(|s| {
                String::from_utf8_lossy(
                    &s.hostedNetworkSSID.ucSSID
                        [..(s.hostedNetworkSSID.uSSIDLength as usize).min(32)],
                )
                .to_string()
            })
            .unwrap_or_default();
        let mut snap = Snapshot {
            adapters,
            state: status.HostedNetworkState,
            ssid,
            frequency: if status.HostedNetworkState == wlan_hosted_network_active {
                status.ulChannelFrequency
            } else {
                0
            },
            owned: self.owned,
            dhcp_service: service_running("SharedAccess"),
            ..Default::default()
        };
        // IPDeviceID is valid while idle too; peer/frequency data require active.
        if status.HostedNetworkState != wlan_hosted_network_unavailable {
            snap.interface_id = Some(guid(&status.IPDeviceID));
        }
        if status.HostedNetworkState == wlan_hosted_network_active {
            let nic = if_row(&status.IPDeviceID)?;
            snap.interface = Some(wide(&nic.Alias));
            snap.interface_id = Some(guid(&status.IPDeviceID));
            snap.counters = Some((nic.InOctets, nic.OutOctets));
            snap.ip = interface_ipv4(nic.InterfaceIndex);
            let neighbours = neighbours(nic.InterfaceIndex);
            let peers = unsafe {
                std::slice::from_raw_parts(
                    status.PeerList.as_ptr(),
                    status.dwNumberOfPeers.min(1024) as usize,
                )
            };
            snap.peers = peers
                .iter()
                .map(|peer| {
                    let address = mac(&peer.PeerMacAddress);
                    Peer {
                        hardware_address: Some(address.clone()),
                        ip: neighbours
                            .iter()
                            .find(|(m, _)| m == &address)
                            .map(|(_, ip)| ip.clone()),
                        mac: address,
                        authenticated: peer.PeerAuthState
                            == wlan_hosted_network_peer_state_authenticated,
                    }
                })
                .collect();
        }
        Ok(snap)
    }
    fn enable_radio(&self, selected: &str) -> Result<String> {
        let (id, a) = self
            .interfaces()?
            .into_iter()
            .find(|(_, a)| a.id == selected)
            .ok_or("The adapter is no longer connected.")?;
        if a.connected {
            return Err("The primary Wi-Fi connection is active. Its radio will not be changed.".into());
        }
        let states = self.radios(&id)?;
        if states.is_empty() {
            return Err("Windows did not return radio status.".into());
        }
        if states.iter().any(|r| r.dot11HardwareRadioState != 1) {
            return Err("The radio is disabled in hardware or unavailable.".into());
        }
        for mut r in states {
            r.dot11SoftwareRadioState = 1;
            check(
                unsafe {
                    WlanSetInterface(
                        self.handle,
                        &id,
                        wlan_intf_opcode_radio_state,
                        size_of_val(&r) as u32,
                        (&r as *const WLAN_PHY_RADIO_STATE).cast(),
                        null(),
                    )
                },
                "Enabling the radio",
            )?;
        }
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(300));
            let r = self.radios(&id)?;
            if !r.is_empty()
                && r.iter()
                    .all(|r| r.dot11HardwareRadioState == 1 && r.dot11SoftwareRadioState == 1)
            {
                return Ok("Radio enabled, confirmed by Windows.".into());
            }
        }
        Err("Windows did not confirm that the radio was enabled.".into())
    }
    fn release(&mut self) -> Result<()> {
        if self.owned {
            let mut reason = 0;
            check(
                unsafe { WlanHostedNetworkStopUsing(self.handle, &mut reason, null()) },
                "Releasing Hosted Network",
            )?;
            self.owned = false;
        }
        Ok(())
    }
    fn stop(&mut self) -> Result<String> {
        // Explicit Stop in the UI also allows stopping an existing netsh session.
        let mut reason = 0;
        check(
            unsafe { WlanHostedNetworkForceStop(self.handle, &mut reason, null()) },
            "Stopping the access point",
        )?;
        self.owned = false;
        for _ in 0..12 {
            thread::sleep(Duration::from_millis(250));
            if self.snapshot()?.state != 2 {
                return Ok("Access point stopped. Physical adapters were not disabled.".into());
            }
        }
        Err("Windows did not confirm access point shutdown.".into())
    }
    fn start(
        &mut self,
        selected: &str,
        ssid: &str,
        password: &str,
        repair: bool,
    ) -> Result<String> {
        self.driver_start_failed=false;
        validate_credentials(ssid, password)?;
        let before = self.snapshot()?;
        if before.state == 2 {
            return Err(
                "The network is already active. Stop it before applying settings.".into(),
            );
        }
        start_guard(&before.adapters, selected)?;
        if full_ics_enabled()? {
            return Err("Internet sharing (ICS) is configured. Local startup blocked: check Windows sharing settings.".into());
        }
        self.initialize_hosted()?;
        if !before
            .adapters
            .iter()
            .any(|a| a.id == selected && a.radio_on)
        {
            self.enable_radio(selected)?;
        }
        let previous_enabled = self.property::<i32>(wlan_hosted_network_opcode_enable)?;
        let operation = (|| {
            if repair {
                self.set(wlan_hosted_network_opcode_enable, &0i32)?;
                thread::sleep(Duration::from_millis(700));
            }
            self.set(wlan_hosted_network_opcode_enable, &1i32)?;
            let ready = self.wait_ready(selected)?;
            let hosted_id = ready
                .interface_id
                .ok_or("Windows did not return the access point ID.")?;
            crate::topology::verify_hosted_parent(selected, &hosted_id)?;
            let mut settings = WLAN_HOSTED_NETWORK_CONNECTION_SETTINGS::default();
            settings.hostedNetworkSSID.uSSIDLength = ssid.len() as u32;
            settings.hostedNetworkSSID.ucSSID[..ssid.len()].copy_from_slice(ssid.as_bytes());
            settings.dwMaxNumberOfPeers = 100;
            self.set(wlan_hosted_network_opcode_connection_settings, &settings)?;
            let mut key = password.as_bytes().to_vec();
            key.push(0);
            let mut reason = 0;
            let code = unsafe {
                WlanHostedNetworkSetSecondaryKey(
                    self.handle,
                    key.len() as u32,
                    key.as_ptr(),
                    1,
                    1,
                    &mut reason,
                    null(),
                )
            };
            key.fill(0);
            check(code, "Saving the password")?;
            // Verify the exact applied key in memory. Never format it into an error/log.
            let mut p = null_mut();
            let (mut length, mut passphrase, mut persistent) = (0, 0, 0);
            check(
                unsafe {
                    WlanHostedNetworkQuerySecondaryKey(
                        self.handle,
                        &mut length,
                        &mut p,
                        &mut passphrase,
                        &mut persistent,
                        &mut reason,
                        null(),
                    )
                },
                "Verifying the password",
            )?;
            let _mem = WlanMemory(p.cast());
            if p.is_null() || length == 0 || length > 1024 {
                return Err("Windows did not return the saved password.".into());
            }
            let actual = unsafe { std::slice::from_raw_parts_mut(p, length as usize) };
            let valid = passphrase != 0
                && persistent != 0
                && actual.strip_suffix(&[0]).unwrap_or(actual) == password.as_bytes();
            actual.fill(0);
            if !valid {
                return Err("The saved password does not match the supplied value. Network not started.".into());
            }
            // Re-check candidate eligibility immediately before starting. This
            // detects removal, but does not control Windows' adapter selection.
            let fresh = self
                .interfaces()?
                .into_iter()
                .map(|(_, a)| a)
                .collect::<Vec<_>>();
            start_guard(&fresh, selected)?;
            if !fresh.iter().any(|a| a.id == selected && a.radio_on) {
                return Err("The Wi-Fi adapter did not turn on. Check its hardware switch and USB connection.".into());
            }
            if self.snapshot()?.interface_id.as_deref() != Some(&hosted_id) {
                return Err(
                    "The virtual adapter changed during preparation. Try starting again.".into(),
                );
            }
            crate::topology::verify_hosted_parent(selected, &hosted_id)?;
            let code = unsafe { WlanHostedNetworkStartUsing(self.handle, &mut reason, null()) };
            self.driver_start_failed=code!=0 && reason==wlan_hosted_network_reason_ap_start_failed;
            hosted_check(code, reason, "Starting the access point")?;
            self.owned = true;
            let protected: Vec<_> = before
                .adapters
                .iter()
                .filter(|a| a.connected)
                .map(|a| a.id.clone())
                .collect();
            for _ in 0..20 {
                thread::sleep(Duration::from_millis(300));
                if let Ok(current) = self.snapshot() {
                    if protected
                        .iter()
                        .any(|id| !current.adapters.iter().any(|a| &a.id == id && a.connected))
                    {
                        self.release()?;
                        return Err("The primary Wi-Fi connection changed during startup. Startup cancelled; physical adapters were not reset.".into());
                    }
                    if current.state == 2 {
                        if current.interface_id.as_deref() != Some(&hosted_id) {
                            return Err(
                                "Windows started a different virtual adapter. Startup cancelled."
                                    .into(),
                            );
                        }
                        crate::topology::verify_hosted_parent(selected, &hosted_id)?;
                        return Ok("Access point active; SSID and password verified. Client connection and IP assignment still need confirmation.".into());
                    }
                }
            }
            Err("Windows did not confirm startup within 6 seconds.".into())
        })();
        if operation.is_err() {
            let _ = self.release();
            // Restore only the Hosted Network enable flag, never a physical NIC.
            let _ = self.set(wlan_hosted_network_opcode_enable, &previous_enabled);
        }
        operation
    }
}
fn radio_name(s: i32) -> &'static str {
    match s {
        1 => "on",
        2 => "off",
        _ => "unknown",
    }
}
fn if_row(id: &GUID) -> Result<MIB_IF_ROW2> {
    let mut row = MIB_IF_ROW2::default();
    check(
        unsafe { ConvertInterfaceGuidToLuid(id, &mut row.InterfaceLuid) },
        "Finding the interface",
    )?;
    check(unsafe { GetIfEntry2(&mut row) }, "Interface counters")?;
    Ok(row)
}
#[cfg(feature = "wifi-direct")]
pub(crate) struct DirectInterface {
    pub id: String,
    pub index: u32,
    pub name: String,
    pub ip: String,
    pub counters: (u64, u64),
}
#[cfg(feature = "wifi-direct")]
pub(crate) fn direct_interfaces() -> Vec<DirectInterface> {
    let mut table = null_mut();
    if unsafe { GetIfTable2(&mut table) } != 0 || table.is_null() {
        return vec![];
    }
    let _memory = MibMemory(table.cast());
    unsafe {
        std::slice::from_raw_parts(
            (*table).Table.as_ptr(),
            (*table).NumEntries.min(4096) as usize,
        )
    }
    .iter()
    .filter(|r| r.OperStatus == 1 && wide(&r.Description).to_lowercase().contains("wi-fi direct"))
    .filter_map(|r| {
        interface_ipv4(r.InterfaceIndex).map(|ip| DirectInterface {
            id: guid(&r.InterfaceGuid),
            index: r.InterfaceIndex,
            name: wide(&r.Alias),
            ip,
            counters: (r.InOctets, r.OutOctets),
        })
    })
    .collect()
}
fn interface_ipv4(index: u32) -> Option<String> {
    let mut p = null_mut();
    if unsafe { GetUnicastIpAddressTable(AF_INET, &mut p) } != 0 || p.is_null() {
        return None;
    }
    let _mem = MibMemory(p.cast());
    unsafe {
        std::slice::from_raw_parts((*p).Table.as_ptr(), (*p).NumEntries.min(4096) as usize)
            .iter()
            .find(|r| {
                r.InterfaceIndex == index && r.DadState == 4 && {
                    let ip = Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes());
                    !ip.is_unspecified() && !ip.is_link_local() && !ip.is_loopback()
                }
            })
            .map(|r| {
                format!(
                    "{}/{}",
                    Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()),
                    r.OnLinkPrefixLength
                )
            })
    }
}
pub(crate) fn neighbours(index: u32) -> Vec<(String, String)> {
    let mut p = null_mut();
    if unsafe { GetIpNetTable2(AF_INET, &mut p) } != 0 || p.is_null() {
        return vec![];
    }
    let _mem = MibMemory(p.cast());
    unsafe {
        std::slice::from_raw_parts((*p).Table.as_ptr(), (*p).NumEntries.min(65536) as usize)
            .iter()
            .filter(|r| r.InterfaceIndex == index && r.PhysicalAddressLength == 6 && r.State >= 2)
            .map(|r| {
                (
                    mac(&r.PhysicalAddress[..6]),
                    Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()).to_string(),
                )
            })
            .collect()
    }
}
fn service_running(name: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let manager = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if manager.is_null() {
            return false;
        }
        let service = OpenServiceW(manager, name.as_ptr(), SERVICE_QUERY_STATUS);
        CloseServiceHandle(manager);
        if service.is_null() {
            return false;
        }
        let mut status: SERVICE_STATUS = zeroed();
        let ok = QueryServiceStatus(service, &mut status) != 0
            && status.dwCurrentState == SERVICE_RUNNING;
        CloseServiceHandle(service);
        ok
    }
}
pub fn full_ics_enabled() -> Result<bool> {
    use windows::{
        Win32::{
            NetworkManagement::WindowsFirewall::*,
            System::{Com::*, Ole::IEnumVARIANT, Variant::VARIANT},
        },
        core::{IUnknown, Interface},
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("Checking ICS: {e}"))?;
        let mut stage = "creating the manager";
        let result = (|| {
            let manager: INetSharingManager =
                CoCreateInstance(&NetSharingManager, None, CLSCTX_INPROC_SERVER)?;
            // EnumPublicConnections(ICSSC_ENABLED) returns ERROR_NOT_FOUND on
            // this Windows installation when nothing is shared. Enumerate every
            // connection instead and read its actual configuration. Do not turn
            // HRESULT failures into an assumed "sharing disabled".
            stage = "connection list";
            let connections = manager.EnumEveryConnection()?;
            let enumeration: IEnumVARIANT = connections._NewEnum()?.cast()?;
            loop {
                stage = "reading connections";
                let mut entry = [VARIANT::default()];
                let mut fetched = 0;
                enumeration.Next(&mut entry, &mut fetched).ok()?;
                if fetched == 0 {
                    break;
                }
                stage = "retrieving the connection";
                let connection: INetConnection = match IUnknown::try_from(&entry[0]) {
                    Ok(unknown) => unknown.cast()?,
                    Err(_) => IDispatch::try_from(&entry[0])?.cast()?,
                };
                stage = "connection sharing settings";
                let config = manager.get_INetSharingConfigurationForINetConnection(&connection)?;
                if config.SharingEnabled()?.as_bool()
                    && config.SharingConnectionType()? == ICSSHARINGTYPE_PUBLIC
                {
                    return Ok(true);
                }
            }
            Ok::<_, windows::core::Error>(false)
        })();
        CoUninitialize();
        result.map_err(|e| {
            if e.code().0 as u32 == 0x80070005 {
                "Windows denied the sharing check (0x80070005). Administrator permission is required. If already granted, check account restrictions or Windows policies; the network has not started.".into()
            } else {
                format!("Could not check sharing ({stage}): {e}")
            }
        })
    }
}
pub fn diagnose() -> Result<Snapshot> {
    Wlan::open()?.snapshot()
}

/// Explicit preparation probe: initializes existing Hosted Network settings but
/// never starts a network, changes credentials, or resets a physical adapter.
pub fn prepare_hosted() -> Result<Snapshot> {
    let wlan = Wlan::open()?;
    let before = wlan.snapshot()?;
    if before.state == wlan_hosted_network_active {
        return Err("Network already active; preparation cancelled.".into());
    }
    let selected =
        automatic_adapter(&before.adapters).ok_or("No safe adapter is available for preparation.")?;
    if full_ics_enabled()? {
        return Err("Sharing is enabled; preparation cancelled.".into());
    }
    wlan.initialize_hosted()?;
    wlan.wait_ready(&selected)
}

/// Bounded hardware probe using existing settings. Does not force-stop other
/// applications, reset adapters or change credentials. Releases only its own
/// StartUsing reference if Windows actually accepts the request.
pub fn probe_hosted_start() -> Result<serde_json::Value> {
    let mut wlan = Wlan::open()?;
    let before = wlan.snapshot()?;
    if before.state == wlan_hosted_network_active {
        return Err("Network already active; test cancelled.".into());
    }
    let selected =
        automatic_adapter(&before.adapters).ok_or("No safe adapter is available for testing.")?;
    if !before
        .adapters
        .iter()
        .any(|a| a.id == selected && a.radio_on)
    {
        return Err("The selected adapter radio is not ready.".into());
    }
    if full_ics_enabled()? {
        return Err("Sharing is enabled; test cancelled.".into());
    }
    let hosted_id = before
        .interface_id
        .as_deref()
        .ok_or("The virtual adapter has not been created yet.")?;
    crate::topology::verify_hosted_parent(&selected, hosted_id)?;
    let protected: Vec<_> = before
        .adapters
        .iter()
        .filter(|a| a.connected)
        .map(|a| a.id.clone())
        .collect();
    let mut reason = 0;
    let code = unsafe { WlanHostedNetworkStartUsing(wlan.handle, &mut reason, null()) };
    let mut observations = Vec::new();
    let mut connection_preserved = true;
    if code == 0 {
        wlan.owned = true;
        for _ in 0..6 {
            thread::sleep(Duration::from_millis(500));
            match wlan.snapshot() {
                Ok(current) => {
                    connection_preserved &= protected
                        .iter()
                        .all(|id| current.adapters.iter().any(|a| &a.id == id && a.connected));
                    observations.push(serde_json::json!({"state":current.state,"ip":current.ip}));
                    if !connection_preserved {
                        break;
                    }
                }
                Err(e) => {
                    observations.push(serde_json::json!({"error":e}));
                    break;
                }
            }
        }
    }
    let release = wlan.release();
    let after = wlan.snapshot()?;
    connection_preserved &= protected
        .iter()
        .all(|id| after.adapters.iter().any(|a| &a.id == id && a.connected));
    Ok(serde_json::json!({
        "adapter":selected,
        "before_state":before.state,
        "start_code":code,
        "wlan_reason":reason,
        "detail":hosted_check(code,reason,"Trial startup").err(),
        "observations":observations,
        "release":release,
        "after_state":after.state,
        "primary_preserved":connection_preserved,
    }))
}

pub fn spawn() -> Worker {
    let (tx, commands) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut wlan = match Wlan::open() {
            Ok(w) => w,
            Err(e) => {
                let _ = events.send(Event::Snapshot(Snapshot {
                    error: Some(e.clone()),
                    ..Default::default()
                }));
                let _ = events.send(Event::Log(format!(
                    "Error: {e}. Restart the app."
                )));
                return;
            }
        };
        #[cfg(feature = "wifi-direct")]
        let mut direct: Option<crate::direct::Session> = None;
        let mut mode = Mode::Hosted;
        let mut last_error = String::new();
        let mut deadline = Instant::now();
        loop {
            let mut completed = false;
            match commands.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Command::Quit) => {
                    #[cfg(feature = "wifi-direct")]
                    drop(direct.take());
                    let _ = wlan.release();
                    let _ = events.send(Event::Exited);
                    break;
                }
                Ok(command) => {
                    let starting=matches!(&command,Command::Start{..}|Command::StartDirect{..});
                    let result=match command {
                        Command::StartDirect{adapter,ssid,password,prepare_adapter}=>{
                            #[cfg(feature="wifi-direct")]
                            { (|| -> Result<String> {
                                if direct.is_some() || wlan.snapshot()?.state==2 {return Err("Stop the running access point first.".into());}
                                mode_guard(Mode::WifiDirect,&wlan.snapshot()?.adapters,&adapter)?;
                                if prepare_adapter && !adapter.is_empty() { prepare_radio(&mut wlan,&adapter,Mode::WifiDirect,&events,false)?; }
                                startup_step(&events,3,crate::progress::Status::Active,"Starting Wi-Fi Direct and verifying the selected adapter…");
                                let mut session=crate::direct::Session::start(&ssid,&password)?;
                                let verify_until=Instant::now()+Duration::from_secs(8);
                                loop {
                                    let snapshot=session.snapshot(wlan.snapshot()?)?;
                                    if direct_selection_matches(&adapter,snapshot.active_adapter.as_deref(),&snapshot.adapters)? {break;}
                                    if Instant::now()>=verify_until {return Err("Windows did not confirm the selected Wi-Fi adapter. Startup cancelled.".into());}
                                    thread::sleep(Duration::from_millis(100));
                                }
                                direct=Some(session);
                                mode=Mode::WifiDirect;
                                Ok("Wi-Fi Direct started. The network runs until stopped or the app exits.".into())
                            })() }
                            #[cfg(not(feature="wifi-direct"))]
                            { let _=(adapter,ssid,password,prepare_adapter);Err("This build does not include Wi-Fi Direct.".into()) }
                        },
                        Command::StopDirect=>{
                            #[cfg(feature="wifi-direct")]
                            {
                                if let Some(session) = direct.as_mut() {
                                    if let Err(error) = session.stop() {
                                        let _ = events.send(Event::Log(format!("Error: {error}")));
                                        let _ = events.send(Event::Done);
                                        continue;
                                    }
                                }
                                drop(direct.take());
                            }
                            mode=Mode::WifiDirect;
                            Ok("Wi-Fi Direct stopped.".into())
                        },
                        Command::Start{adapter,ssid,password,repair,prepare_adapter}=>{
                            #[cfg(feature="wifi-direct")]
                            if direct.is_some(){let _=events.send(Event::Log("Error: stop Wi-Fi Direct first.".into()));let _=events.send(Event::Done);continue;}
                            mode=Mode::Hosted;
                            (|| -> Result<String> {
                                let prepared=if prepare_adapter {prepare_radio(&mut wlan,&adapter,Mode::Hosted,&events,false)?} else {false};
                                startup_step(&events,3,crate::progress::Status::Active,"Starting the access point and verifying its adapter and credentials…");
                                let first=wlan.start(&adapter,&ssid,&password,repair);
                                if retry_hosted(prepare_adapter,prepared,wlan.driver_start_failed) && first.is_err() && !wlan.owned {
                                    let _=events.send(Event::Log(format!("First startup attempt failed: {}",first.as_ref().unwrap_err())));
                                    startup_step(&events,1,crate::progress::Status::Active,"The driver could not start. Preparing the selected adapter and retrying once…");
                                    prepare_radio(&mut wlan,&adapter,Mode::Hosted,&events,true)?;
                                    startup_step(&events,3,crate::progress::Status::Active,"Retrying the access point after adapter recovery…");
                                    wlan.start(&adapter,&ssid,&password,repair)
                                } else {first}
                            })()
                        },
                        Command::Stop=>wlan.stop(),
                        Command::Ping(ip)=>ping(&ip),
                        Command::Diagnose=>full_ics_enabled().map(|v|if v{"Internet sharing (ICS) is configured.".into()}else{"ICS internet sharing is not configured. Windows uses a separate DHCP mode for the local network.".into()}),
                        Command::Quit=>unreachable!(),
                    };
                    if starting {let _=events.send(Event::StartupFinished(result.as_ref().err().cloned()));}
                    let _ = events.send(Event::Log(
                        result.unwrap_or_else(|e| format!("Error: {e}")),
                    ));
                    completed = true;
                    deadline = Instant::now();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if Instant::now() >= deadline {
                match wlan.snapshot() {
                    Ok(mut s) => {
                        #[cfg(feature = "wifi-direct")]
                        if let Some(session) = direct.as_mut() {
                            match session.snapshot(s.clone()) {
                                Ok(snapshot) => s = snapshot,
                                Err(error) => {
                                    drop(direct.take());
                                    let _ = events.send(Event::Log(format!("Error: {error}")));
                                    s.error = Some(error);
                                }
                            }
                        }
                        if mode == Mode::WifiDirect && !s.owned {
                            s.mode = mode;
                            s.state = if s.adapters.is_empty() { 0 } else { 1 };
                            s.ip = None;
                            s.interface = None;
                            s.interface_id = None;
                            s.counters = None;
                            s.peers.clear();
                        }
                        last_error.clear();
                        // Startup already verifies that the primary connection was
                        // preserved. Later router loss must not stop an offline LAN.
                        let _ = events.send(Event::Snapshot(s));
                    }
                    Err(e) => {
                        if e != last_error {
                            let _ = events.send(Event::Log(e.clone()));
                            last_error = e.clone();
                        }
                        let _ = events.send(Event::Snapshot(Snapshot {
                            error: Some(e),
                            ..Default::default()
                        }));
                    }
                }
                deadline = Instant::now() + Duration::from_secs(1);
            }
            // Publish the resulting snapshot before unlocking the controls.
            if completed { let _ = events.send(Event::Done); }
        }
    });
    Worker { tx, rx }
}
fn retry_hosted(allowed: bool, already_prepared: bool, driver_failed: bool) -> bool {
    allowed && !already_prepared && driver_failed
}
fn prepare_radio(wlan: &mut Wlan, selected: &str, mode: Mode, events: &mpsc::Sender<Event>, force:bool) -> Result<bool> {
    let snapshot=wlan.snapshot()?;
    if snapshot.state==2 || wlan.owned {return Err("Stop the running access point first.".into());}
    mode_guard(mode,&snapshot.adapters,selected)?;
    if !force && !crate::radio_preparation::needed(selected,mode)? {
        startup_step(events,1,crate::progress::Status::Skipped,"Already prepared; no adapter restart needed.");
        startup_step(events,2,crate::progress::Status::Skipped,"Existing Wi-Fi connection can stay active.");
        return Ok(false)
    }
    let message="Preparing adapter; Wi-Fi may reconnect…";
    startup_step(events,1,crate::progress::Status::Active,message);
    let result=crate::radio_preparation::prepare(selected,mode,&snapshot.adapters,events.clone());
    // Re-enumeration invalidates per-handle WLAN state; acquire a fresh handle.
    *wlan=Wlan::open()?;
    result?;
    let _=events.send(Event::Log("Adapter prepared; previous Wi-Fi connection restored.".into()));
    Ok(true)
}
pub(crate) fn adapter_connections() -> Result<Vec<Adapter>> {
    Ok(Wlan::open()?.interfaces()?.into_iter().map(|(_,adapter)|adapter).collect())
}
pub(crate) fn startup_step(events:&mpsc::Sender<Event>,index:usize,status:crate::progress::Status,message:&str) {
    let _=events.send(Event::Step(index,status,message.into()));
    let _=events.send(Event::Log(message.into()));
}
pub fn ping(address: &str) -> Result<String> {
    let ip: Ipv4Addr = address.parse().map_err(|_| "Invalid IPv4 address.")?;
    unsafe {
        let handle = IcmpCreateFile();
        if handle == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let data = b"BlackoutNet";
        // u64 storage provides alignment for the ICMP_ECHO_REPLY header.
        let mut reply = [0u64; 128];
        let count = IcmpSendEcho(
            handle,
            u32::from_ne_bytes(ip.octets()),
            data.as_ptr().cast(),
            data.len() as u16,
            null(),
            reply.as_mut_ptr().cast(),
            size_of_val(&reply) as u32,
            1200,
        );
        let error = std::io::Error::last_os_error();
        IcmpCloseHandle(handle);
        if count == 0 {
            return Err(format!(
                "{ip}: no ICMP response ({error}). The client may block ping."
            ));
        }
        let response = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
        if response.Status != 0 {
            return Err(format!("{ip}: ICMP status {}.", response.Status));
        }
        Ok(format!("{ip}: reply in {} ms.", response.RoundTripTime))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hosted_recovery_is_opt_in_and_only_for_an_unprepared_driver_start_failure() {
        assert!(super::retry_hosted(true,false,true));
        assert!(!super::retry_hosted(false,false,true));
        assert!(!super::retry_hosted(true,true,true));
        assert!(!super::retry_hosted(true,false,false));
    }
    #[test]
    fn direct_accepts_primary_intel_without_hosted_capability() {
        use super::*;
        let adapters = vec![Adapter {
            id: "intel".into(),
            connected: true,
            capable: Some(false),
            radio_on: true,
            ..Default::default()
        }];
        assert!(mode_guard(Mode::WifiDirect, &adapters, "").is_ok());
        assert!(mode_guard(Mode::Hosted, &adapters, "intel").is_err());
        let mut off = adapters;
        off[0].radio_on = false;
        assert!(mode_guard(Mode::WifiDirect, &off, "").is_err());
        assert!(mode_guard(Mode::WifiDirect, &[], "").is_err());
    }
    use super::*;
    #[test]
    fn adapter_choice_infers_mode_and_rejects_missing_hardware() {
        let adapters = vec![adapter("intel",Some(false),true),adapter("usb",Some(true),false)];
        assert_eq!(mode_for_adapter(&adapters,"intel").unwrap(),Mode::WifiDirect);
        assert_eq!(mode_for_adapter(&adapters,"usb").unwrap(),Mode::Hosted);
        assert!(mode_for_adapter(&adapters,"unplugged").is_err());
        assert!(mode_guard(Mode::WifiDirect,&adapters,"unplugged").is_err());
        let mut off=adapters;off[0].radio_on=false;
        assert!(mode_guard(Mode::WifiDirect,&off,"intel").is_err());
    }
    #[test]
    fn selected_direct_adapter_requires_confirmed_matching_hardware() {
        assert_eq!(direct_selection_matches("intel",None,&[]).unwrap(),false);
        assert_eq!(direct_selection_matches("intel",Some("INTEL"),&[]).unwrap(),true);
        let adapters = vec![Adapter{id:"intel".into(),description:"Intel AX201".into(),..Default::default()},Adapter{id:"other".into(),description:"Ralink USB".into(),..Default::default()}];
        let error=direct_selection_matches("intel",Some("other"),&adapters).unwrap_err();
        assert!(error.contains("Ralink USB, instead of Intel AX201"));
        assert!(error.contains("network was not started"));
        assert!(direct_selection_matches("",None,&[]).unwrap());
    }
    fn adapter(id: &str, capable: Option<bool>, connected: bool) -> Adapter {
        Adapter {
            id: id.into(),
            capable,
            connected,
            radio_on: true,
            ..Default::default()
        }
    }
    #[test]
    fn credentials_count_utf8_bytes() {
        assert!(validate_credentials(&"я".repeat(16), "valid123").is_ok());
        assert!(validate_credentials(&"я".repeat(17), "valid123").is_err());
        assert!(validate_credentials("test", "пароль123").is_err());
        assert!(validate_credentials("test", "short").is_err());
    }
    #[test]
    fn distinguishes_policy_denial_from_unavailable_interface() {
        let unavailable = hosted_check(
            5023,
            wlan_hosted_network_reason_interface_unavailable,
            "Startup",
        )
        .unwrap_err();
        let policy =
            hosted_check(5023, wlan_hosted_network_reason_gp_denied, "Startup").unwrap_err();
        assert!(unavailable.contains("unavailable"));
        assert!(!unavailable.contains("policy"));
        assert!(policy.contains("policy"));
        assert!(hosted_check(0, wlan_hosted_network_reason_success, "Startup").is_ok());
    }
    #[test]
    fn protects_primary_and_rejects_unplugged_or_ambiguous_host() {
        let main = adapter("intel", Some(false), true);
        let usb = adapter("usb", Some(true), false);
        assert!(start_guard(&[main.clone(), usb.clone()], "usb").is_ok());
        assert!(start_guard(std::slice::from_ref(&main), "usb").is_err());
        assert!(start_guard(&[main.clone(), usb.clone()], "intel").is_err());
        assert!(
            start_guard(
                &[main, usb.clone(), adapter("second", Some(true), false)],
                "usb"
            )
            .is_err()
        );
        assert!(start_guard(&[adapter("usb", Some(true), true)], "usb").is_err());
        assert!(start_guard(&[usb, adapter("unknown", None, false)], "usb").is_err());
    }
    #[test]
    fn auto_selects_only_safe_host_even_when_radio_is_off() {
        let main = adapter("intel", Some(false), true);
        let mut usb = adapter("usb", Some(true), false);
        usb.radio_on = false;
        assert_eq!(
            automatic_adapter(&[main.clone(), usb.clone()]),
            Some("usb".into())
        );
        assert_eq!(automatic_adapter(&[main.clone()]), None);
        usb.connected = true;
        assert_eq!(automatic_adapter(&[main.clone(), usb.clone()]), None);
        usb.connected = false;
        assert_eq!(
            automatic_adapter(&[main, usb, adapter("other", Some(true), false)]),
            None
        );
        assert_eq!(automatic_adapter(&[adapter("unknown", None, false)]), None);
    }
}
