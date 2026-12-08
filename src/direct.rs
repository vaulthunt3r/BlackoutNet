//! A persistent autonomous Wi-Fi Direct GO. All objects stay on the network
//! worker's MTA; neither upstream connectivity nor a timer controls its lifetime.
use crate::network::{self, Mode, Peer, Result, Snapshot};
use std::{
    collections::BTreeSet,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Devices::WiFiDirect::*,
    Foundation::TypedEventHandler,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};
use windows_future::IAsyncOperation;
fn error(e: impl std::fmt::Display) -> String {
    format!("Wi-Fi Direct: {e}")
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
struct Pending {
    request: WiFiDirectConnectionRequest,
    operation: IAsyncOperation<WiFiDirectDevice>,
    since: Instant,
}
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = self.operation.Cancel();
        let _ = self.request.Close();
    }
}
pub(crate) struct Session {
    publisher: WiFiDirectAdvertisementPublisher,
    listener: Option<WiFiDirectConnectionListener>,
    statuses: mpsc::Receiver<(i32, i32)>,
    requests: mpsc::Receiver<WiFiDirectConnectionRequest>,
    status_token: i64,
    connection_token: i64,
    devices: Vec<WiFiDirectDevice>,
    pending: Vec<Pending>,
    ssid: String,
    before: BTreeSet<String>,
    interface: Option<String>,
    parent: Option<String>,
    // Declared last so all WinRT objects are dropped before uninitializing COM.
    _apartment: Apartment,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.publisher.Stop();
        if let Some(listener) = &self.listener {
            let _ = listener.RemoveConnectionRequested(self.connection_token);
        }
        let _ = self.publisher.RemoveStatusChanged(self.status_token);
        self.pending.clear();
        for request in self.requests.try_iter() {
            let _ = request.Close();
        }
        for device in &self.devices {
            let _ = device.Close();
        }
    }
}
impl Session {
    pub fn stop(&mut self) -> Result<()> {
        self.publisher.Stop().map_err(error)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if matches!(self.publisher.Status().map_err(error)?.0, 2 | 3) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("Windows has not confirmed Wi-Fi Direct shutdown. Try stopping again.".into());
            }
            if let Ok((2 | 3, _)) = self.statuses.recv_timeout(Duration::from_millis(50)) {
                return Ok(());
            }
        }
    }
    pub fn start(ssid: &str, password: &str) -> Result<Self> {
        network::validate_credentials(ssid, password)?;
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(error)?;
        let apartment = Apartment;
        let before = network::direct_interfaces()
            .into_iter()
            .map(|n| n.id)
            .collect();
        let publisher = WiFiDirectAdvertisementPublisher::new().map_err(error)?;
        let (status_tx, statuses) = mpsc::channel();
        let status_token = publisher
            .StatusChanged(&TypedEventHandler::<
                WiFiDirectAdvertisementPublisher,
                WiFiDirectAdvertisementPublisherStatusChangedEventArgs,
            >::new(move |_, args| {
                if let Some(a) = args.as_ref() {
                    let _ = status_tx.send((a.Status()?.0, a.Error()?.0));
                }
                Ok(())
            }))
            .map_err(error)?;
        let (request_tx, requests) = mpsc::channel();
        let mut session = Self {
            publisher,
            listener: None,
            statuses,
            requests,
            status_token,
            connection_token: 0,
            devices: vec![],
            pending: vec![],
            ssid: ssid.into(),
            before,
            interface: None,
            parent: None,
            _apartment: apartment,
        };
        let advert = session.publisher.Advertisement().map_err(error)?;
        advert
            .SetIsAutonomousGroupOwnerEnabled(true)
            .map_err(error)?;
        let legacy = advert.LegacySettings().map_err(error)?;
        legacy.SetIsEnabled(true).map_err(error)?;
        legacy.SetSsid(&HSTRING::from(ssid)).map_err(error)?;
        legacy
            .Passphrase()
            .map_err(error)?
            .SetPassword(&HSTRING::from(password))
            .map_err(error)?;
        session.publisher.Start().map_err(error)?;
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match session.statuses.recv_timeout(Duration::from_millis(100)) {
                Ok((1, _)) => break,
                Ok((2 | 3, code)) => {
                    return Err(format!(
                        "Windows rejected Wi-Fi Direct startup (code {code}). Turn off Mobile hotspot if it is enabled. Check that Wi-Fi is available and try again."
                    ));
                }
                _ => {}
            }
            if Instant::now() >= deadline {
                return Err("Windows did not confirm Wi-Fi Direct startup within 20 seconds.".into());
            }
        }
        let listener = WiFiDirectConnectionListener::new().map_err(error)?;
        session.connection_token = listener
            .ConnectionRequested(&TypedEventHandler::<
                WiFiDirectConnectionListener,
                WiFiDirectConnectionRequestedEventArgs,
            >::new(move |_, args| {
                if let Some(a) = args.as_ref() {
                    let request = a.GetConnectionRequest()?;
                    if let Err(e) = request_tx.send(request) {
                        let _ = e.0.Close();
                    }
                }
                Ok(())
            }))
            .map_err(error)?;
        session.listener = Some(listener);
        Ok(session)
    }
    pub fn snapshot(&mut self, mut base: Snapshot) -> Result<Snapshot> {
        for (status, code) in self.statuses.try_iter() {
            crate::telemetry::event("direct_status",serde_json::json!({"status":status,"code":code}));
            if status == 2 || status == 3 {
                return Err(format!(
                    "Windows stopped Wi-Fi Direct (code {code}). Start it again when ready."
                ));
            }
        }
        // Also detect a stopped publisher when its callback was delayed/lost.
        if let Ok(status)=self.publisher.Status() {
            if status.0==2 || status.0==3 {
                crate::telemetry::event("direct_stopped_without_callback",serde_json::json!({"status":status.0}));
                return Err("Windows stopped Wi-Fi Direct. See Events and export diagnostics before restarting.".into());
            }
        }
        // A client handshake must never block Stop or application shutdown.
        for request in self.requests.try_iter() {
            if self.pending.len() + self.devices.len() >= 64 {
                let _ = request.Close();
                continue;
            }
            let operation = request
                .DeviceInformation()
                .and_then(|d| d.Id())
                .and_then(|id| WiFiDirectDevice::FromIdAsync(&id));
            match operation {
                Ok(operation) => self.pending.push(Pending {
                    request,
                    operation,
                    since: Instant::now(),
                }),
                Err(_) => {
                    let _ = request.Close();
                }
            }
        }
        let mut waiting = vec![];
        for pending in self.pending.drain(..) {
            match pending.operation.Status().map(|s| s.0) {
                Ok(0) if pending.since.elapsed() < Duration::from_secs(15) => waiting.push(pending),
                Ok(1) => {
                    if let Ok(device) = pending.operation.GetResults() {
                        let id = device.DeviceId().ok();
                        if !self.devices.iter().any(|d| d.DeviceId().ok() == id) {
                            self.devices.push(device)
                        } else {
                            let _ = device.Close();
                        }
                    }
                }
                _ => {}
            }
        }
        self.pending = waiting;
        self.devices.retain(|d| {
            let status = d.ConnectionStatus();
            let disconnected = client_disconnected(status.as_ref().map(|s|s.0).ok());
            if let Err(error)=status {crate::telemetry::event("direct_client_query_failed",serde_json::json!({"error":error.to_string()}));}
            if disconnected {
                let _ = d.Close();
            }
            !disconnected
        });
        let mut local_ip = None;
        let mut peers = vec![];
        for device in &self.devices {
            let Ok(id) = device.DeviceId() else { continue };
            let mut ip = None;
            if let Ok(pairs) = device.GetConnectionEndpointPairs() {
                for pair in pairs {
                    if let Ok(local) = pair.LocalHostName().and_then(|h| h.DisplayName()) {
                        if local.to_string().parse::<std::net::Ipv4Addr>().is_ok() {
                            local_ip = Some(local.to_string());
                        }
                    }
                    if let Ok(remote) = pair.RemoteHostName().and_then(|h| h.DisplayName()) {
                        if remote.to_string().parse::<std::net::Ipv4Addr>().is_ok() {
                            ip = Some(remote.to_string());
                        }
                    }
                }
            }
            peers.push(Peer {
                mac: format!("direct:{id}"),
                hardware_address: None,
                authenticated: true,
                ip,
            });
        }
        let interfaces = network::direct_interfaces();
        let nic = interfaces
            .iter()
            .find(|n| {
                local_ip
                    .as_ref()
                    .is_some_and(|ip| n.ip.split('/').next() == Some(ip.as_str()))
            })
            .or_else(|| {
                interfaces
                    .iter()
                    .find(|n| Some(&n.id) == self.interface.as_ref())
            })
            .or_else(|| {
                let mut candidates = interfaces.iter().filter(|n| !self.before.contains(&n.id));
                let first = candidates.next();
                if candidates.next().is_none() {
                    first
                } else {
                    None
                }
            });
        base.mode = Mode::WifiDirect;
        base.state = 2;
        base.owned = true;
        base.ssid = self.ssid.clone();
        base.error = None;
        base.interface = None;
        base.interface_id = None;
        base.ip = local_ip;
        base.counters = None;
        base.frequency = 0;
        // Direct's DHCP is managed by Windows; Hosted Network's SharedAccess flag
        // does not describe this backend and is not used as a readiness condition.
        base.dhcp_service = false;
        if let Some(nic) = nic {
            if self.interface.as_ref() != Some(&nic.id) || self.parent.is_none() {
                self.parent = base
                    .adapters
                    .iter()
                    .find(|a| crate::topology::verify_hosted_parent(&a.id, &nic.id).is_ok())
                    .map(|a| a.id.clone());
                self.interface = Some(nic.id.clone());
            }
            base.interface = Some(nic.name.clone());
            base.interface_id = Some(nic.id.clone());
            base.ip = Some(nic.ip.clone());
            base.counters = Some(nic.counters);
            let neighbors = network::neighbours(nic.index);
            for peer in &mut peers {
                peer.hardware_address = neighbors
                    .iter()
                    .find(|(_, ip)| Some(ip) == peer.ip.as_ref())
                    .map(|(mac, _)| mac.clone());
            }
        }
        base.active_adapter = self.parent.clone();
        base.peers = peers;
        Ok(base)
    }
}

fn client_disconnected(status: Option<i32>) -> bool {
    status == Some(WiFiDirectConnectionStatus::Disconnected.0)
}

#[cfg(test)]
mod lifetime_tests {
    #[test] fn a_failed_status_query_does_not_disconnect_the_phone() {
        assert!(!super::client_disconnected(None));
        assert!(!super::client_disconnected(Some(super::WiFiDirectConnectionStatus::Connected.0)));
        assert!(super::client_disconnected(Some(super::WiFiDirectConnectionStatus::Disconnected.0)));
    }
}
