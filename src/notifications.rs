//! State changes only: opening the UI or recovering a failed query is not an event.
use crate::network::Snapshot;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub fn toast_xml(title: &str, body: &str, sound: bool) -> String {
    fn escape(s: &str) -> String {
        s.chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    let audio = if sound {
        "src=\"ms-winsoundevent:Notification.Default\""
    } else {
        "silent=\"true\""
    };
    format!(
        "<toast duration=\"short\" activationType=\"protocol\" launch=\"blackoutnet://open\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio {audio}/></toast>",
        escape(title),
        escape(body)
    )
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub network_started: bool,
    pub network_stopped: bool,
    pub connected: bool,
    pub disconnected: bool,
    pub adapter: bool,
    pub sound: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            network_started: true,
            network_stopped: true,
            connected: true,
            disconnected: true,
            adapter: true,
            sound: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    NetworkStarted(String),
    NetworkStopped(String),
    NetworkInterrupted(String),
    NetworkUnavailable(String),
    Connected(String),
    Disconnected(String),
    AdapterReady,
    AdapterOff,
    AdapterMissing,
}
impl Event {
    pub fn enabled(&self, p: &Preferences) -> bool {
        p.enabled
            && match self {
                Self::NetworkStarted(_) => p.network_started,
                Self::NetworkStopped(_) | Self::NetworkInterrupted(_) | Self::NetworkUnavailable(_) => p.network_stopped,
                Self::Connected(_) => p.connected,
                Self::Disconnected(_) => p.disconnected,
                _ => p.adapter,
            }
    }
    pub fn message(&self, names: &BTreeMap<String, String>, adapter: &str) -> (String, String) {
        match self {
            Self::NetworkStarted(ssid) => (
                "Network started".into(),
                format!("Network: {ssid}\nAdapter: {adapter}"),
            ),
            Self::NetworkStopped(ssid) => (
                "Network stopped".into(),
                format!("Network: {ssid}\nAdapter: {adapter}"),
            ),
            Self::NetworkInterrupted(ssid) => (
                "Network stopped unexpectedly".into(),
                format!("Network: {ssid}\nAdapter: {adapter}\nThe access point stopped without a Stop command. See Events for details."),
            ),
            Self::NetworkUnavailable(ssid) => (
                "Network status unavailable".into(),
                format!("Network: {ssid}\nAdapter: {adapter}\nBlackoutNet lost contact with its background engine. The network state is not confirmed. See Events for details."),
            ),
            Self::Connected(mac) => (
                "Device connected".into(),
                names.get(mac).cloned().unwrap_or_else(|| {
                    if mac.starts_with("direct:") {
                        "Wi-Fi Direct device".into()
                    } else {
                        mac.clone()
                    }
                }),
            ),
            Self::Disconnected(mac) => (
                "Device disconnected".into(),
                names.get(mac).cloned().unwrap_or_else(|| {
                    if mac.starts_with("direct:") {
                        "Wi-Fi Direct device".into()
                    } else {
                        mac.clone()
                    }
                }),
            ),
            Self::AdapterReady => ("Wi-Fi adapter available".into(), adapter.into()),
            Self::AdapterOff => ("Wi-Fi adapter radio off".into(), adapter.into()),
            Self::AdapterMissing => (
                "Wi-Fi adapter unavailable".into(),
                format!("{adapter}. The adapter is disabled or unplugged."),
            ),
        }
    }
}
/// A command acknowledgement is not a successful start/stop. Only report the
/// completed operation after the engine publishes a valid resulting snapshot.
#[derive(Default)]
pub struct NetworkLifecycle {
    pending: Option<Event>,
    running_ssid: Option<String>,
    stopped_samples: u8,
    failed_queries: u8,
    unavailable_reported: bool,
}
impl NetworkLifecycle {
    pub fn requested(&mut self, action: &str, ssid: &str, was_running: bool) {
        if matches!(action,"start"|"repair") && !was_running {
            // A new attempt must not reuse the previous run's failure baseline.
            self.running_ssid=None;
            self.stopped_samples=0;
            self.failed_queries=0;
            self.unavailable_reported=false;
        }
        self.pending = match action {
            "start" | "repair" if !was_running => Some(Event::NetworkStarted(ssid.into())),
            "stop" if was_running => Some(Event::NetworkStopped(ssid.into())),
            _ => None,
        };
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn engine_unavailable(&mut self, shutting_down:bool) -> Option<Event> {
        // A stop that completed during an IPC outage is still a manual stop.
        if !matches!(self.pending,Some(Event::NetworkStopped(_))) {self.pending=None;}
        self.stopped_samples=0;
        if shutting_down {self.reset();return None;}
        let ssid=self.running_ssid.as_ref()?;
        self.failed_queries=self.failed_queries.saturating_add(1);
        if self.failed_queries>=2 && !self.unavailable_reported {
            self.unavailable_reported=true;
            return Some(Event::NetworkUnavailable(ssid.clone()));
        }
        None
    }
    pub fn observe(&mut self, s: &Snapshot, busy: bool, startup_failed: bool) -> Option<Event> {
        self.failed_queries=0;
        self.unavailable_reported=false;
        if busy || s.error.is_some() {
            self.stopped_samples=0;
            return None;
        }
        let completed=self.pending.take().filter(|event| match event {
            Event::NetworkStarted(ssid) => {
                !startup_failed && s.state == 2 && s.owned && s.ssid == *ssid
            }
            Event::NetworkStopped(_) => s.state != 2 && !s.owned,
            _ => false,
        });
        if matches!(completed,Some(Event::NetworkStopped(_))) {
            self.running_ssid=None;
            self.stopped_samples=0;
        } else if s.state==2 && s.owned {
            self.running_ssid=Some(s.ssid.clone());
            self.stopped_samples=0;
        } else if s.state!=2 && self.running_ssid.is_some() {
            // A bad/partial query is not a disconnect. Confirm through two clean samples.
            self.stopped_samples=self.stopped_samples.saturating_add(1);
            if self.stopped_samples>=2 {
                self.stopped_samples=0;
                return self.running_ssid.take().map(Event::NetworkInterrupted);
            }
        } else {
            self.stopped_samples=0;
        }
        completed
    }
}
#[derive(Default)]
pub struct Tracker {
    identity: Option<(String, bool)>,
    peers: BTreeSet<String>,
    missing_peers: BTreeSet<String>,
    radio: Option<u8>,
    pending_radio: Option<u8>,
}
impl Tracker {
    pub fn observe(&mut self, s: &Snapshot, selected: &str, engine: bool) -> Vec<Event> {
        if s.error.is_some() {
            // Re-establish the notification baseline silently after a gap.
            // The controller retains the last confirmed UI snapshot separately.
            *self=Self::default();
            return vec![];
        }
        if selected.is_empty() {
            *self = Self::default();
            return vec![];
        }
        let identity = (selected.to_owned(), engine);
        let peers: BTreeSet<_> = s
            .peers
            .iter()
            .filter(|p| s.state == 2 && p.authenticated)
            .map(|p| p.mac.clone())
            .collect();
        let radio = match s.adapters.iter().find(|a| a.id == selected) {
            None => Some(0),
            Some(a) if a.radio_on => Some(2),
            // Older engines also supply the descriptive radio query. An API error
            // must never be presented as a physical power-off event.
            Some(a) if a.radio.starts_with("PHY ") && a.radio.contains("off") => Some(1),
            Some(_) => None,
        };
        if self.identity.as_ref() != Some(&identity) {
            self.identity = Some(identity);
            self.peers = peers;
            self.missing_peers.clear();
            self.radio = radio;
            self.pending_radio = None;
            return vec![];
        }
        let mut events = vec![];
        if let Some(radio) = radio {
            if self.radio.is_some() && self.radio != Some(radio) {
                // Require two successful samples, so a transient USB refresh does
                // not produce an unplug/replug pair.
                if self.pending_radio == Some(radio) {
                    events.push(match radio {
                        2 => Event::AdapterReady,
                        1 => Event::AdapterOff,
                        _ => Event::AdapterMissing,
                    });
                    self.radio = Some(radio);
                    self.pending_radio = None;
                } else {
                    self.pending_radio = Some(radio);
                }
            } else {
                self.radio = Some(radio);
                self.pending_radio = None;
            }
        } else {
            self.radio = None;
            self.pending_radio = None;
        }
        if s.state != 2 {
            // Stopping the whole access point is not a burst of client departures.
            self.peers.clear();
            self.missing_peers.clear();
            return events;
        }
        events.extend(peers.difference(&self.peers).cloned().map(Event::Connected));
        let missing: BTreeSet<_> = self.peers.difference(&peers).cloned().collect();
        let departed: Vec<_> = missing.intersection(&self.missing_peers).cloned().collect();
        for mac in departed {
            self.peers.remove(&mac);
            events.push(Event::Disconnected(mac));
        }
        self.missing_peers = missing;
        self.peers.extend(peers);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{Adapter, Peer};
    #[test]
    fn hosted_stop_keeps_ownership_but_still_notifies_once() {
        let mut tracker=NetworkLifecycle::default();
        let running=Snapshot{state:2,owned:true,ssid:"Hosted AP".into(),..Default::default()};
        let stopped=Snapshot{state:1,owned:true,ssid:"Hosted AP".into(),..Default::default()};
        tracker.observe(&running,false,false);
        assert_eq!(tracker.observe(&stopped,false,false),None);
        assert_eq!(tracker.observe(&stopped,false,false),Some(Event::NetworkInterrupted("Hosted AP".into())));
        for _ in 0..4 {assert_eq!(tracker.observe(&stopped,false,false),None);}
    }
    #[test]
    fn unexpected_stop_in_either_backend_is_confirmed_once_and_keeps_the_network_name() {
        for mode in [crate::network::Mode::Hosted,crate::network::Mode::WifiDirect] {
            let mut tracker=NetworkLifecycle::default();
            let running=Snapshot{mode,state:2,owned:true,ssid:"My network".into(),..Default::default()};
            let stopped=Snapshot{mode,state:1,..Default::default()};
            assert_eq!(tracker.observe(&running,false,false),None);
            assert_eq!(tracker.observe(&stopped,false,false),None);
            assert_eq!(tracker.observe(&stopped,false,false),Some(Event::NetworkInterrupted("My network".into())));
            assert_eq!(tracker.observe(&stopped,false,false),None);
            tracker.observe(&running,false,false);
            tracker.observe(&stopped,false,false);
            assert_eq!(tracker.observe(&stopped,false,false),Some(Event::NetworkInterrupted("My network".into())));
        }
    }
    #[test]
    fn query_failures_and_one_missing_sample_do_not_claim_the_network_stopped() {
        let mut tracker=NetworkLifecycle::default();
        let running=Snapshot{state:2,owned:true,ssid:"Test".into(),..Default::default()};
        let stopped=Snapshot{state:1,..Default::default()};
        tracker.observe(&running,false,false);
        assert_eq!(tracker.observe(&stopped,false,false),None);
        assert_eq!(tracker.observe(&Snapshot{error:Some("Query failed".into()),..Default::default()},false,false),None);
        assert_eq!(tracker.observe(&stopped,false,false),None);
        assert_eq!(tracker.observe(&running,false,false),None);
        assert_eq!(tracker.observe(&stopped,true,false),None);
        assert_eq!(tracker.observe(&running,false,false),None);
    }
    #[test]
    fn explicit_stop_does_not_later_emit_an_unexpected_stop() {
        let mut tracker=NetworkLifecycle::default();
        tracker.observe(&Snapshot{state:2,owned:true,ssid:"Test".into(),..Default::default()},false,false);
        tracker.requested("stop","Test",true);
        assert_eq!(tracker.engine_unavailable(false),None);
        let stopped=Snapshot{state:1,..Default::default()};
        assert_eq!(tracker.observe(&stopped,false,false),Some(Event::NetworkStopped("Test".into())));
        for _ in 0..4 {assert_eq!(tracker.observe(&stopped,false,false),None);}
    }
    #[test]
    fn engine_loss_has_an_unknown_state_notice_and_never_fires_during_exit() {
        let mut tracker=NetworkLifecycle::default();
        assert_eq!(tracker.engine_unavailable(false),None);
        let running=Snapshot{state:2,owned:true,ssid:"Test".into(),..Default::default()};
        tracker.observe(&running,false,false);
        assert_eq!(tracker.engine_unavailable(false),None);
        assert_eq!(tracker.engine_unavailable(false),Some(Event::NetworkUnavailable("Test".into())));
        for _ in 0..4 {assert_eq!(tracker.engine_unavailable(false),None);}
        tracker.observe(&running,false,false);
        assert_eq!(tracker.engine_unavailable(false),None);
        assert_eq!(tracker.engine_unavailable(true),None);
        for _ in 0..4 {assert_eq!(tracker.engine_unavailable(false),None);}
    }
    #[test]
    fn failure_notices_follow_existing_stop_preferences_and_name_the_adapter() {
        let mut prefs=Preferences::default();
        for event in [Event::NetworkInterrupted("My AP".into()),Event::NetworkUnavailable("My AP".into())] {
            prefs.enabled=true;prefs.network_stopped=true;
            assert!(event.enabled(&prefs));
            let (title,body)=event.message(&BTreeMap::new(),"Intel AX201");
            assert!(body.contains("Intel AX201")&&body.contains("My AP"));
            let xml=toast_xml(&title,&body,true);assert!(xml.contains("Notification.Default"));
            prefs.network_stopped=false;assert!(!event.enabled(&prefs));
            prefs.network_stopped=true;prefs.enabled=false;assert!(!event.enabled(&prefs));
        }
    }
    #[test]
    fn network_notifications_wait_for_completion_in_both_modes_and_do_not_repeat() {
        for mode in [crate::network::Mode::Hosted, crate::network::Mode::WifiDirect] {
            let mut tracker = NetworkLifecycle::default();
            let mut s = Snapshot { mode, state: 1, ssid: "Test AP".into(), ..Default::default() };
            assert_eq!(tracker.observe(&s, false, false), None);
            tracker.requested("start", "Test AP", false);
            assert_eq!(tracker.observe(&s, true, false), None);
            s.state = 2;
            s.owned = true;
            assert_eq!(tracker.observe(&s, true, false), None);
            assert_eq!(tracker.observe(&s, false, false), Some(Event::NetworkStarted("Test AP".into())));
            assert_eq!(tracker.observe(&s, false, false), None);
            tracker.requested("stop", "Test AP", true);
            assert_eq!(tracker.observe(&s, true, false), None);
            s.state = 1;
            s.owned = false;
            s.ssid.clear();
            s.active_adapter = None;
            assert_eq!(tracker.observe(&s, false, false), Some(Event::NetworkStopped("Test AP".into())));
            assert_eq!(tracker.observe(&s, false, false), None);
        }
    }
    #[test]
    fn failed_commands_and_existing_networks_do_not_emit_success() {
        let mut tracker = NetworkLifecycle::default();
        let mut s = Snapshot { state: 2, owned: true, ssid: "Test AP".into(), ..Default::default() };
        assert_eq!(tracker.observe(&s, false, false), None);
        tracker.requested("start", "Test AP", true);
        assert_eq!(tracker.observe(&s, false, false), None);
        tracker.requested("stop", "Test AP", true);
        assert_eq!(tracker.observe(&s, false, false), None);
        tracker.requested("start", "Test AP", false);
        assert_eq!(tracker.observe(&s, false, true), None);
        s.owned = false;
        tracker.requested("start", "Test AP", false);
        assert_eq!(tracker.observe(&s, false, false), None);
        s.state = 1;
        tracker.requested("start", "Test AP", false);
        assert_eq!(tracker.observe(&s, false, false), None);
        tracker.requested("stop", "Test AP", false);
        assert_eq!(tracker.observe(&s, false, false), None);
    }
    #[test]
    fn query_errors_wait_for_confirmation_and_engine_loss_cancels_pending_notice() {
        let mut tracker = NetworkLifecycle::default();
        let mut s = Snapshot { state: 2, owned: true, ssid: "Test AP".into(), error: Some("Query failed".into()), ..Default::default() };
        tracker.requested("start", "Test AP", false);
        assert_eq!(tracker.observe(&s, false, false), None);
        s.error = None;
        assert_eq!(tracker.observe(&s, false, false), Some(Event::NetworkStarted("Test AP".into())));
        tracker.requested("start", "Test AP", false);
        tracker.reset();
        assert_eq!(tracker.observe(&s, false, false), None);
    }
    #[test]
    fn old_preferences_enable_network_events_without_resetting_existing_choices() {
        let mut p: Preferences = serde_json::from_str(r#"{"enabled":true,"connected":false,"disconnected":false,"adapter":false,"sound":true}"#).unwrap();
        let started = Event::NetworkStarted("Test AP".into());
        let stopped = Event::NetworkStopped("Test AP".into());
        assert!(started.enabled(&p) && stopped.enabled(&p));
        assert!(p.sound && !p.connected && !p.disconnected && !p.adapter);
        p.network_started = false;
        assert!(!started.enabled(&p) && stopped.enabled(&p));
        p.network_stopped = false;
        assert!(!stopped.enabled(&p));
        p.network_started = true;
        p.network_stopped = true;
        p.enabled = false;
        assert!(!started.enabled(&p) && !stopped.enabled(&p));
    }
    #[test]
    fn notification_text_is_escaped_and_sound_is_explicit() {
        let xml = toast_xml("Test", "Phone <&>\0", false);
        assert!(xml.contains("Phone &lt;&amp;&gt;"));
        assert!(!xml.contains('\0'));
        assert!(xml.contains("silent=\"true\""));
        assert!(!xml.contains("winsoundevent"));
        assert!(toast_xml("Test", "Phone", true).contains("ms-winsoundevent:Notification.Default"));
    }
    fn snapshot(peers: &[&str]) -> Snapshot {
        Snapshot {
            state: 2,
            adapters: vec![Adapter {
                id: "usb".into(),
                radio_on: true,
                ..Default::default()
            }],
            peers: peers
                .iter()
                .map(|mac| Peer {
                    hardware_address: None,
                    mac: (*mac).into(),
                    authenticated: true,
                    ip: None,
                })
                .collect(),
            ..Default::default()
        }
    }
    #[test]
    fn initial_clients_and_recovery_are_silent_but_real_changes_are_reported_once() {
        let mut t = Tracker::default();
        assert!(t.observe(&snapshot(&["a"]), "usb", true).is_empty());
        assert_eq!(
            t.observe(&snapshot(&["a", "b"]), "usb", true),
            [Event::Connected("b".into())]
        );
        assert!(t.observe(&snapshot(&["a", "b"]), "usb", true).is_empty());
        assert!(t.observe(&snapshot(&["a"]), "usb", true).is_empty());
        assert_eq!(
            t.observe(&snapshot(&["a"]), "usb", true),
            [Event::Disconnected("b".into())]
        );
        assert!(t.observe(&snapshot(&["a"]), "usb", true).is_empty());
        assert!(
            t.observe(
                &Snapshot {
                    error: Some("Query failed".into()),
                    ..Default::default()
                },
                "usb",
                true
            )
            .is_empty()
        );
        assert!(t.observe(&snapshot(&["c"]), "usb", true).is_empty());
        assert!(t.observe(&snapshot(&[]), "usb", false).is_empty());
        assert!(t.observe(&snapshot(&["d"]), "other", false).is_empty());
    }
    #[test]
    fn transient_client_loss_and_ap_shutdown_do_not_create_false_departures() {
        let mut t = Tracker::default();
        t.observe(&snapshot(&["a"]), "usb", true);
        assert!(t.observe(&snapshot(&[]), "usb", true).is_empty());
        assert!(t.observe(&snapshot(&["a"]), "usb", true).is_empty());
        let mut off = snapshot(&[]);
        off.state = 1;
        assert!(t.observe(&off, "usb", true).is_empty());
        assert!(t.observe(&off, "usb", true).is_empty());
    }
    #[test]
    fn adapter_notifications_debounce_and_ignore_query_errors_and_connection_to_router() {
        let mut t = Tracker::default();
        let mut s = snapshot(&[]);
        t.observe(&s, "usb", true);
        s.adapters[0].connected = true;
        assert!(t.observe(&s, "usb", true).is_empty());
        s.adapters[0].radio_on = false;
        s.adapters[0].radio = "Access denied".into();
        assert!(t.observe(&s, "usb", true).is_empty());
        s.adapters[0].radio_on = true;
        t.observe(&s, "usb", true);
        s.adapters.clear();
        assert!(t.observe(&s, "usb", true).is_empty());
        assert_eq!(t.observe(&s, "usb", true), [Event::AdapterMissing]);
        assert!(t.observe(&snapshot(&[]), "usb", true).is_empty());
        assert_eq!(
            t.observe(&snapshot(&[]), "usb", true),
            [Event::AdapterReady]
        );
        let mut off = snapshot(&[]);
        off.adapters[0].radio_on = false;
        off.adapters[0].radio = "PHY 0 · hardware on / software off".into();
        assert!(t.observe(&off, "usb", true).is_empty());
        assert_eq!(t.observe(&off, "usb", true), [Event::AdapterOff]);
    }
    #[test]
    fn preferences_keep_each_event_choice_when_master_is_disabled() {
        let mut p = Preferences::default();
        p.disconnected = false;
        assert!(!Event::Disconnected("a".into()).enabled(&p));
        assert!(Event::Connected("a".into()).enabled(&p));
        p.enabled = false;
        assert!(!Event::AdapterReady.enabled(&p));
        let restored: Preferences =
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(restored, p);
        assert!(!restored.sound);
    }
}
