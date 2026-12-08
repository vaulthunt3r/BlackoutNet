use crate::{
    automation::{Mode, Rules, Suggestion},
    ipc, network, notifications, settings, system, traffic,
};
use serde::{Deserialize, Serialize};
#[path="controller_actions.rs"] mod actions;
pub use actions::{ActionPlan,RemoteAction};
#[derive(Clone,Copy,Debug,Serialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum NetworkStatus {Running,Stopped,Starting,Stopping,Unknown,Failed}
/// Serialize commands, but release the state lock before any engine request.
pub fn dispatch(shared:&std::sync::Mutex<Controller>,gate:&std::sync::Mutex<()>,input:Action)->Result<serde_json::Value,String>{
    dispatch_with(shared,gate,input,RemoteAction::execute)
}
fn dispatch_with(shared:&std::sync::Mutex<Controller>,gate:&std::sync::Mutex<()>,input:Action,execute:impl FnOnce(&RemoteAction)->Result<ipc::Reply,String>)->Result<serde_json::Value,String>{
    let _operation=gate.lock().map_err(|_|"Network command queue is unavailable")?;
    let plan=shared.lock().map_err(|_|"State is unavailable")?.begin_action(input)?;
    match plan {
        ActionPlan::Complete(value)=>Ok(value),
        ActionPlan::Remote(plan)=>{let result=execute(&plan);shared.lock().map_err(|_|"State is unavailable")?.finish_action(plan,result)},
    }
}
use std::{collections::BTreeMap, time::Instant};
#[derive(Clone, Serialize)]
pub struct LogEntry {
    pub time: String,
    pub message: String,
}

#[cfg(test)]
mod notification_tests {
    use super::*;
    fn controller() -> Controller {
        let (tx, _) = std::sync::mpsc::channel();
        let (_, rx) = std::sync::mpsc::channel();
        Controller {
            state_error:None,last_confirmed:Some(Instant::now()),awaiting_engine:false,operation:None,network_failure:None,settings_recovery:None,
            startup: None, phase: None, shutting_down: false, automatic_origin: None,
            notification_tracker: Default::default(), network_notifications: Default::default(),
            network_notification_adapter: String::new(),
            pending_notifications: vec![], worker: network::Worker { tx, rx },
            config: Default::default(), password: "test-password".into(), snapshot: Default::default(),
            traffic: Default::default(), logs: vec![], rules: Default::default(), environment: Default::default(),
            busy: false, engine: false, error: None, ready: true, start: Instant::now(),
            active_since: None, sequence: 0, autostart: false, load_failed: false,
        }
    }
    #[test]
    fn failed_poll_retains_confirmed_network_devices_and_counters_until_recovery() {
        let mut c=controller();
        let live=network::Snapshot{state:2,owned:true,ssid:"AP".into(),peers:vec![network::Peer{mac:"aa".into(),hardware_address:None,authenticated:true,ip:None}],..Default::default()};
        c.apply(ipc::Reply{snapshot:live.clone(),..Default::default()});
        c.traffic.total=(123,456);
        c.apply(ipc::Reply{snapshot:network::Snapshot{error:Some("Query failed".into()),..Default::default()},..Default::default()});
        assert_eq!(c.network_status(),NetworkStatus::Unknown);
        assert_eq!(c.snapshot.ssid,"AP");assert_eq!(c.snapshot.state,2);assert_eq!(c.snapshot.peers.len(),1);assert_eq!(c.traffic.total,(123,456));
        assert!(c.credentials().is_err());
        assert!(c.begin_action(Action{kind:"save_network".into(),..Default::default()}).is_err());
        assert!(c.take_notifications().is_empty());
        c.apply(ipc::Reply{snapshot:live,..Default::default()});
        assert_eq!(c.network_status(),NetworkStatus::Running);assert!(c.credentials().is_ok());
        c.last_confirmed=Some(Instant::now()-std::time::Duration::from_secs(8));
        assert_eq!(c.network_status(),NetworkStatus::Unknown);
    }
    #[test]
    fn engine_loss_is_unknown_and_failed_command_needs_fresh_confirmation() {
        let mut c=controller();
        c.apply(ipc::Reply{snapshot:network::Snapshot{state:2,owned:true,..Default::default()},..Default::default()});
        c.poll_result(Err("Pipe disconnected".into()),Default::default());
        assert_eq!(c.network_status(),NetworkStatus::Unknown);assert_eq!(c.snapshot.state,2);
        c.apply(ipc::Reply{snapshot:network::Snapshot{state:1,..Default::default()},..Default::default()});
        let ActionPlan::Remote(plan)=c.begin_action(Action{kind:"stop".into(),..Default::default()}).unwrap() else{panic!()};
        assert_eq!(c.network_status(),NetworkStatus::Stopping);
        assert!(c.finish_action(plan,Err("Reply timed out".into())).is_err());
        assert_eq!(c.network_status(),NetworkStatus::Unknown);
        c.apply(ipc::Reply{snapshot:network::Snapshot{state:1,..Default::default()},..Default::default()});
        assert_eq!(c.network_status(),NetworkStatus::Failed);
    }
    #[test]
    fn remote_wait_leaves_state_readable_and_queued_commands_are_not_dropped() {
        use std::sync::{Arc,Mutex,mpsc};
        let shared=Arc::new(Mutex::new(controller()));let gate=Arc::new(Mutex::new(()));
        let (entered_tx,entered_rx)=mpsc::channel();let (release_tx,release_rx)=mpsc::channel();
        let (c,g)=(shared.clone(),gate.clone());
        let first=std::thread::spawn(move||dispatch_with(&c,&g,Action{kind:"stop".into(),..Default::default()},|_|{
            entered_tx.send(()).unwrap();release_rx.recv().unwrap();Ok(ipc::Reply::default())
        }));
        entered_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        assert_eq!(shared.try_lock().unwrap().network_status(),NetworkStatus::Stopping);
        let (c,g)=(shared.clone(),gate.clone());
        let (second_tx,second_rx)=mpsc::channel();
        let second=std::thread::spawn(move||{let result=dispatch(&c,&g,Action{kind:"dismiss_error".into(),..Default::default()});second_tx.send(result).unwrap();});
        assert!(second_rx.recv_timeout(std::time::Duration::from_millis(30)).is_err());
        release_tx.send(()).unwrap();assert!(first.join().unwrap().is_ok());
        assert!(second_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap().is_ok());second.join().unwrap();
    }
    #[test]
    fn unexpected_network_stop_notifies_once_with_retained_adapter_and_selected_sound() {
        for mode in [network::Mode::Hosted,network::Mode::WifiDirect] {
            let mut c=controller();c.config.network_mode=mode;c.config.adapter="actual".into();
            c.config.adapter_selected=true;c.config.notifications.sound=true;
            let running=network::Snapshot{mode,state:2,owned:true,ssid:"Test AP".into(),active_adapter:Some("actual".into()),
                adapters:vec![network::Adapter{id:"actual".into(),description:"Intel AX201".into(),..Default::default()}],..Default::default()};
            c.apply(ipc::Reply{snapshot:running,..Default::default()});assert!(c.take_notifications().is_empty());
            c.apply(ipc::Reply{snapshot:network::Snapshot{error:Some("Windows stopped the publisher".into()),..Default::default()},..Default::default()});
            assert!(c.take_notifications().is_empty());
            for _ in 0..4 {c.apply(ipc::Reply{snapshot:network::Snapshot{mode,state:1,owned:mode==network::Mode::Hosted,..Default::default()},..Default::default()});}
            let notices=c.take_notifications();
            let failures:Vec<_>=notices.iter().filter(|n|n.0=="Network stopped unexpectedly").collect();
            assert_eq!(failures.len(),1);assert!(failures[0].1.contains("Test AP")&&failures[0].1.contains("Intel AX201"));
            assert!(failures[0].2);
        }
    }
    #[test]
    fn network_notices_name_the_running_adapter_even_after_it_disappears() {
        for mode in [network::Mode::Hosted, network::Mode::WifiDirect] {
            for custom in [false, true] {
                let mut c = controller();
                c.config.network_mode = mode;
                c.config.adapter_selected = true;
                c.config.adapter = if mode == network::Mode::Hosted { "actual" } else { "other" }.into();
                c.config.adapter_names.insert("other".into(), "Wrong adapter".into());
                if custom { c.config.adapter_names.insert("actual".into(), "My USB <Wi-Fi>".into()); }
                let expected = if custom { "My USB <Wi-Fi>" } else { "Hardware model" };
                c.network_notifications.requested("start", "Test AP", false);
                let running = network::Snapshot {
                    mode, state: 2, owned: true, ssid: "Test AP".into(),
                    active_adapter: (mode == network::Mode::WifiDirect).then(|| "actual".into()),
                    adapters: vec![network::Adapter { id: "actual".into(), description: "Hardware model".into(), ..Default::default() }],
                    ..Default::default()
                };
                c.apply(ipc::Reply { snapshot: running, ..Default::default() });
                let started = c.take_notifications();
                assert_eq!(started.len(), 1);
                assert!(started[0].1.contains(&format!("Adapter: {expected}")));
                assert!(!started[0].1.contains("Wrong adapter"));
                c.network_notifications.requested("stop", "Test AP", true);
                // During stopping, even a valid intermediate poll can have no
                // active ID or adapters. The final notification must retain it.
                let stopped = network::Snapshot { mode, state: 1, ..Default::default() };
                c.apply(ipc::Reply { snapshot: stopped.clone(), busy: true, ..Default::default() });
                c.apply(ipc::Reply { snapshot: stopped, ..Default::default() });
                let notices = c.take_notifications();
                assert_eq!(notices.len(), 1);
                assert!(notices[0].1.contains(&format!("Adapter: {expected}")));
                if custom {
                    let xml = notifications::toast_xml(&notices[0].0, &notices[0].1, notices[0].2);
                    assert!(xml.contains("My USB &lt;Wi-Fi&gt;"));
                }
            }
        }
    }
    #[test]
    fn automatic_success_is_one_confirmed_notification_and_uses_saved_sound() {
        let mut c = controller();
        c.config.notifications.sound = true;
        c.network_notifications.requested("start", "Test AP", false);
        c.automatic_origin = Some(("Switched to battery.".into(), Instant::now()));
        c.config.adapter_names.insert("actual".into(), "My Intel".into());
        let running = network::Snapshot { state: 2, owned: true, ssid: "Test AP".into(), active_adapter: Some("actual".into()), ..Default::default() };
        c.apply(ipc::Reply { snapshot: running.clone(), busy: true, ..Default::default() });
        assert!(c.take_notifications().is_empty());
        assert!(c.automatic_origin.is_some());
        c.apply(ipc::Reply { snapshot: running.clone(), ..Default::default() });
        let notices = c.take_notifications();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].0, "Network started automatically");
        assert!(notices[0].1.contains("Test AP") && notices[0].1.contains("battery"));
        assert!(notices[0].1.contains("Adapter: My Intel"));
        assert!(notices[0].2);
        assert!(c.automatic_origin.is_none());
        c.apply(ipc::Reply { snapshot: running, ..Default::default() });
        assert!(c.take_notifications().is_empty());
    }
    #[test]
    fn manual_completion_respects_master_event_and_sound_preferences() {
        for mode in [network::Mode::Hosted, network::Mode::WifiDirect] {
            for enabled in [false, true] {
                for event_enabled in [false, true] {
                    let mut c = controller();
                    c.config.notifications.enabled = enabled;
                    c.config.notifications.network_started = event_enabled;
                    c.config.notifications.network_stopped = event_enabled;
                    let running = network::Snapshot { mode, state: 2, owned: true, ssid: "Test AP".into(), ..Default::default() };
                    c.network_notifications.requested("start", "Test AP", false);
                    c.apply(ipc::Reply { snapshot: running.clone(), ..Default::default() });
                    let notices = c.take_notifications();
                    assert_eq!(notices.len(), usize::from(enabled && event_enabled));
                    if let Some(notice) = notices.first() { assert_eq!(notice.0, "Network started"); assert!(!notice.2); }
                    c.network_notifications.requested("stop", "Test AP", true);
                    c.apply(ipc::Reply { snapshot: running, busy: true, ..Default::default() });
                    assert!(c.take_notifications().is_empty());
                    c.apply(ipc::Reply { snapshot: network::Snapshot { mode, state: 1, ..Default::default() }, ..Default::default() });
                    let notices = c.take_notifications();
                    assert_eq!(notices.len(), usize::from(enabled && event_enabled));
                    if let Some(notice) = notices.first() { assert_eq!(notice.0, "Network stopped"); assert!(notice.1.contains("Test AP")); }
                }
            }
        }
    }
}
#[derive(Clone, Serialize)]
pub struct ConfigView {
    pub shortcuts: crate::shortcuts::Preferences,
    pub prepare_adapter: bool,
    pub network_mode: network::Mode,
    pub offline_action: Mode,
    pub battery_action: Mode,
    pub notifications: notifications::Preferences,
    pub minimize_to_tray: bool,
    pub sidebar_collapsed: bool,
    pub ssid: String,
    pub adapter: String,
    pub adapter_selected: bool,
    pub nicknames: BTreeMap<String, String>,
    pub adapter_names: BTreeMap<String, String>,
    pub suggest_offline: bool,
    pub suggest_battery: bool,
    pub reduced_motion: bool,
    pub theme: String,
    pub pixel_palette: String,
}
#[derive(Serialize)]
pub struct View {
    pub network_status:NetworkStatus,
    pub status_detail:Option<String>,
    pub last_confirmed_age_seconds:Option<u64>,
    pub settings_recovery:Option<settings::Recovery>,
    pub autostart_status:system::AutostartStatus,
    pub stability: Option<crate::stability::Status>,
    pub stability_error: Option<String>,
    pub startup: Option<crate::progress::Startup>,
    pub phase: Option<String>,
    pub snapshot: network::Snapshot,
    pub config: ConfigView,
    pub environment: system::Environment,
    pub busy: bool,
    pub engine: bool,
    pub error: Option<String>,
    pub ready: bool,
    pub rate: Option<(f64, f64)>,
    pub total: (u64, u64),
    pub points: Vec<traffic::Sample>,
    pub logs: Vec<LogEntry>,
    pub suggestion: Option<Suggestion>,
    pub suggestions_paused_for: u64,
    pub autostart: bool,
    pub uptime: u64,
    pub guard: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub prepare_adapter: Option<bool>,
    pub network_mode: Option<network::Mode>,
    pub offline_action: Option<Mode>,
    pub battery_action: Option<Mode>,
    pub notifications: Option<notifications::Preferences>,
    pub kind: String,
    pub ssid: Option<String>,
    pub password: Option<String>,
    pub adapter: Option<String>,
    pub mac: Option<String>,
    pub name: Option<String>,
    pub ip: Option<String>,
    pub enabled: Option<bool>,
    pub minimize_to_tray: Option<bool>,
    pub sidebar_collapsed: Option<bool>,
    pub suggest_offline: Option<bool>,
    pub suggest_battery: Option<bool>,
    pub reduced_motion: Option<bool>,
    pub theme: Option<String>,
    pub pixel_palette: Option<String>,
    pub seconds: Option<u64>,
}
pub struct Controller {
    state_error:Option<String>,
    last_confirmed:Option<Instant>,
    awaiting_engine:bool,
    operation:Option<String>,
    network_failure:Option<String>,
    settings_recovery:Option<settings::Recovery>,
    startup: Option<crate::progress::Startup>,
    phase: Option<String>,
    shutting_down: bool,
    automatic_origin: Option<(String, Instant)>,
    notification_tracker: notifications::Tracker,
    network_notifications: notifications::NetworkLifecycle,
    network_notification_adapter: String,
    pending_notifications: Vec<(String, String, bool)>,
    worker: network::Worker,
    config: settings::Settings,
    password: String,
    snapshot: network::Snapshot,
    traffic: traffic::Traffic,
    logs: Vec<LogEntry>,
    rules: Rules,
    environment: system::Environment,
    pub busy: bool,
    pub engine: bool,
    error: Option<String>,
    ready: bool,
    start: Instant,
    active_since: Option<Instant>,
    sequence: u64,
    pub autostart: bool,
    load_failed: bool,
}
impl Controller {
    pub fn begin_shutdown(&mut self) {
        crate::telemetry::event("user_requested_exit",serde_json::json!({"network_owned":self.snapshot.owned,"busy":self.busy}));
        self.network_notifications.reset();
        self.shutting_down = true;
        self.rules.manual_stop();
    }
    pub fn cancel_shutdown(&mut self, error: String) {
        self.shutting_down = false;
        self.error = Some(error.clone());
        self.log(error);
    }
    pub fn settings_password(&self) -> Result<String, String> {
        if self.load_failed {
            return Err("Could not read the saved password.".into());
        }
        Ok(self.password.clone())
    }
    fn automatic_notice(&mut self, title: &str, body: String) {
        self.log(format!("{title}: {body}"));
        if self.config.notifications.enabled {
            self.pending_notifications
                .push((title.into(), body, self.config.notifications.sound));
        }
    }
    pub fn notification_preferences(&self) -> notifications::Preferences {
        self.config.notifications.clone()
    }
    pub fn shortcut_preferences(&self) -> crate::shortcuts::Preferences { self.config.shortcuts.clone() }
    pub fn save_shortcuts(&mut self, shortcuts: crate::shortcuts::Preferences) -> Result<(), String> {
        let shortcuts = shortcuts.with_defaults();
        shortcuts.validate()?;
        let previous = std::mem::replace(&mut self.config.shortcuts, shortcuts);
        if let Err(error) = self.save() { self.config.shortcuts = previous; return Err(error); }
        Ok(())
    }
    pub fn take_notifications(&mut self) -> Vec<(String, String, bool)> {
        std::mem::take(&mut self.pending_notifications)
    }
    pub fn notification_error(&mut self, error: String) {
        self.log(format!("Windows notifications: {error}"));
    }
    pub fn diagnostics_error(&mut self, error: String) {
        self.log(format!("Persistent diagnostics unavailable: {error}"));
    }
    pub fn minimize_to_tray(&self) -> bool {
        self.config.minimize_to_tray
    }
    pub fn new() -> Self {
        let loaded = settings::load();
        let load_failed = loaded.is_err();
        let (config, mut password, error) = match loaded {
            Ok((c, p)) => (c, p, None),
            Err(e) => (settings::Settings::default(), String::new(), Some(e)),
        };
        if password.is_empty() {
            use rand::distr::{Alphanumeric, SampleString};
            password = Alphanumeric.sample_string(&mut rand::rng(), 18);
        }
        let settings_recovery=error.clone().map(settings::recovery_info);
        let mut s = Self {
            state_error:None,last_confirmed:None,awaiting_engine:false,operation:None,network_failure:None,settings_recovery,
            shutting_down: false,
            automatic_origin: None,
            notification_tracker: Default::default(),
            network_notifications: Default::default(),
            network_notification_adapter: String::new(),
            pending_notifications: vec![],
            worker: network::spawn(),
            config,
            password,
            snapshot: Default::default(),
            traffic: Default::default(),
            logs: vec![],
            rules: Default::default(),
            environment: Default::default(),
            startup:None,
            phase:None,
            busy: false,
            engine: false,
            error,
            ready: false,
            start: Instant::now(),
            active_since: None,
            sequence: 0,
            autostart: system::autostart(None).unwrap_or(false),
            load_failed,
        };
        s.log(
            "BlackoutNet · local network. Closing the window exits the app and stops its network."
                .into(),
        );
        if let Some(error)=s.error.clone() {s.log(format!("Settings were not loaded; the original file was preserved. {error}"));}
        s
    }
    fn log(&mut self, message: String) {
        crate::telemetry::protect(&self.password);
        let message = message.replace(&self.password, "[password hidden]");
        crate::telemetry::event("ui_event",serde_json::json!({"message":message}));
        self.logs.insert(
            0,
            LogEntry {
                time: chrono::Local::now().format("%H:%M:%S").to_string(),
                message,
            },
        );
        self.logs.truncate(300);
    }
    fn apply(&mut self, reply: ipc::Reply) {
        self.awaiting_engine=false;
        self.state_error=None;
        if !reply.busy {self.operation=None;}
        self.engine = true;
        self.busy = reply.busy;
        self.phase=reply.phase;
        self.startup=reply.startup;
        if self.busy && self.operation.is_none() {
            if self.startup.as_ref().is_some_and(|p|!p.finished){self.operation=Some("start".into());}
            else if self.phase.as_ref().is_some_and(|p|p.to_ascii_lowercase().contains("stopping")){self.operation=Some("stop".into());}
        }
        if !self.busy {if let Some(error)=self.startup.as_ref().and_then(|p|p.error.clone()){self.network_failure=Some(error);}}
        for (seq, msg) in reply.logs {
            if seq > self.sequence {
                self.sequence = seq;
                if msg.starts_with("Error") {
                    self.error = Some(msg.clone());
                }
                self.log(msg);
            }
        }
        self.accept(reply.snapshot);
        let lifecycle_event = self.network_notifications.observe(
            &self.snapshot,
            self.busy,
            self.startup.as_ref().is_some_and(|s| s.error.is_some()),
        );
        if !self.shutting_down {if let Some(event)=lifecycle_event {self.notify_network(event);}}
    }
    fn notify_network(&mut self,event:notifications::Event) {
            if matches!(event,notifications::Event::NetworkInterrupted(_)){self.network_failure=Some("The access point stopped unexpectedly. See Events for details.".into());}
            let (mut title, mut body) = event.message(&self.config.nicknames, &self.network_notification_adapter);
            if matches!(event, notifications::Event::NetworkStarted(_)) {
                if let Some((reason, _)) = self.automatic_origin.take() {
                    title = "Network started automatically".into();
                    body.push_str(&format!("\n{reason}"));
                }
            }
            self.log(format!("{title}: {body}"));
            if event.enabled(&self.config.notifications) {
                self.pending_notifications.push((title, body, self.config.notifications.sound));
            }
    }
    fn accept(&mut self, s: network::Snapshot) {
        self.ready = true;
        if let Some(error)=s.error.clone(){
            self.state_error=Some(error.clone());self.snapshot.error=Some(error);
            self.notification_tracker.observe(&s,&self.config.adapter,self.engine);
            return;
        }
        self.last_confirmed=Some(Instant::now());self.state_error=None;
        if s.state==2{self.network_failure=None;}
        if let Some(id) = (self.config.network_mode == network::Mode::Hosted && !self.config.adapter_selected)
            .then(|| network::automatic_adapter(&s.adapters))
            .flatten()
        {
            self.config.adapter = id;
        }
        if s.state == 2 && s.owned && s.error.is_none() {
            // Retain the running adapter's label: a stopped Direct snapshot no
            // longer contains active_adapter, and unplugged hardware may vanish.
            let id = s.active_adapter.as_deref()
                .or_else(|| (s.mode == network::Mode::Hosted).then_some(self.config.adapter.as_str()))
                .unwrap_or("");
            self.network_notification_adapter = self.config.adapter_names.get(id)
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .or_else(|| s.adapters.iter().chain(self.snapshot.adapters.iter())
                    .find(|a| a.id == id).map(|a| a.description.clone()))
                .unwrap_or_else(|| "Unknown Wi-Fi adapter".into());
        }
        if s.state == 2 && self.snapshot.state != 2 {
            self.active_since = Some(Instant::now());
            self.traffic.reset();
            self.log("Network active. Waiting for devices.".into());
        }
        if s.state != 2 {
            self.active_since = None;
        }
        let selected = if self.config.network_mode == network::Mode::WifiDirect {
            s.active_adapter
                .clone()
                .or_else(||self.config.adapter_selected.then(||self.config.adapter.clone()))
                .or_else(||self.snapshot.active_adapter.clone())
                .or_else(|| (s.adapters.len() == 1).then(|| s.adapters[0].id.clone()))
                .unwrap_or_default()
        } else {
            self.config.adapter.clone()
        };
        let changes = self
            .notification_tracker
            .observe(&s, &selected, self.engine);
        for event in changes {
            let adapter = self
                .config
                .adapter_names
                .get(&selected)
                .map(String::as_str)
                .or_else(|| {
                    s.adapters
                        .iter()
                        .chain(self.snapshot.adapters.iter())
                        .find(|a| a.id == selected)
                        .map(|a| a.description.as_str())
                })
                .unwrap_or("Wi-Fi adapter");
            let (title, body) = event.message(&self.config.nicknames, adapter);
            self.log(format!("{title}: {body}"));
            if event.enabled(&self.config.notifications) {
                self.pending_notifications
                    .push((title, body, self.config.notifications.sound));
            }
        }
        self.traffic.update(
            self.start.elapsed().as_secs_f64(),
            s.interface_id.as_deref(),
            s.counters,
            false,
        );
        self.snapshot = s;
    }
    pub fn tick(&mut self) {
        let remote=ipc::status();let environment=system::environment();
        if let Some(plan)=self.poll_result(remote,environment){let result=plan.execute();let _=self.finish_action(plan,result);}
    }
    pub fn poll_result(&mut self,remote:Result<ipc::Reply,String>,environment:system::Environment)->Option<RemoteAction> {
        let mut local = None;
        for event in self.worker.rx.try_iter() {
            if let network::Event::Snapshot(s) = event {
                local = Some(s);
            }
        }
        match remote {
            Ok(r) => self.apply(r),
            Err(_) => {
                if let Some(event)=self.network_notifications.engine_unavailable(self.shutting_down) {
                    self.notify_network(event);
                }
                if self.engine {
                    self.awaiting_engine=self.snapshot.owned||self.busy||self.snapshot.state==2;
                    self.log("Connection to the background engine was lost. Checking the network through Windows.".into());
                    self.engine = false;
                    self.phase=None;
                    if let Some(progress)=self.startup.as_mut(){if !progress.finished {progress.finish(Some("The background engine disconnected. Adapter recovery continues independently.".into()));}}
                    self.busy = false;self.operation=None;
                    self.sequence = 0;
                }
                if self.awaiting_engine {
                    self.state_error=Some("Contact with the background engine was lost. The network state is not confirmed.".into());
                }else if let Some(s)=local {self.accept(s);}
            }
        }
        if (environment.online,environment.battery,environment.battery_saver)!=(self.environment.online,self.environment.battery,self.environment.battery_saver) {
            crate::telemetry::event("power_connectivity",serde_json::to_value(&environment).unwrap_or_default());
        }
        self.environment = environment;
        crate::stability::observe(&self.snapshot,&self.environment,self.config.startup_adapter(),self.engine,self.busy);
        if self.automatic_origin.as_ref().is_some_and(|(_, since)| {
            (!self.busy && self.snapshot.state != 2) || since.elapsed().as_secs() > 140
        }) {
            self.automatic_origin = None;
            self.automatic_notice(
                "Automatic startup failed",
                self.error.clone().unwrap_or_else(|| {
                    "Windows did not confirm network startup. See Events for details.".into()
                }),
            );
        }
        let automatic = self.rules.evaluate(
            self.start.elapsed().as_secs(),
            self.environment.online,
            self.environment.battery,
            self.snapshot.state == 2 || self.busy || self.shutting_down || self.network_status()==NetworkStatus::Unknown || self.load_failed,
            self.config.offline_mode(),
            self.config.battery_mode(),
        );
        automatic.and_then(|reason|self.automatic_plan(reason))
    }
    pub fn network_status(&self)->NetworkStatus {
        if self.busy {
            match self.operation.as_deref(){Some("start"|"repair")=>return NetworkStatus::Starting,Some("stop"|"quit")=>return NetworkStatus::Stopping,_=>{}}
        }
        if !self.ready || self.state_error.is_some() || self.awaiting_engine || self.last_confirmed.is_none_or(|t|t.elapsed().as_secs()>6){return NetworkStatus::Unknown;}
        if self.snapshot.state==2{return NetworkStatus::Running;}
        if self.network_failure.is_some(){return NetworkStatus::Failed;}
        NetworkStatus::Stopped
    }
    pub fn view(&self) -> View {
        let stability=crate::stability::status();
        View {
            network_status:self.network_status(),
            status_detail:self.state_error.clone().or_else(||self.network_failure.clone()),
            last_confirmed_age_seconds:self.last_confirmed.map(|t|t.elapsed().as_secs()),
            settings_recovery:self.settings_recovery.clone(),
            autostart_status:system::autostart_status(),
            stability:stability.as_ref().ok().and_then(Clone::clone),
            stability_error:stability.err(),
            startup:self.startup.clone(),
            phase:self.phase.clone(),
            snapshot: self.snapshot.clone(),
            config: ConfigView {
                shortcuts: self.config.shortcuts.clone(),
                prepare_adapter:self.config.prepare_adapter,
                network_mode: self.config.network_mode,
                offline_action: self.config.offline_mode(),
                battery_action: self.config.battery_mode(),
                notifications: self.config.notifications.clone(),
                minimize_to_tray: self.config.minimize_to_tray,
                sidebar_collapsed: self.config.sidebar_collapsed,
                ssid: self.config.ssid.clone(),
                adapter: self.config.adapter.clone(),
                adapter_selected: self.config.adapter_selected,
                nicknames: self.config.nicknames.clone(),
                adapter_names: self.config.adapter_names.clone(),
                suggest_offline: self.config.suggest_offline,
                suggest_battery: self.config.suggest_battery,
                reduced_motion: self.config.reduced_motion,
                theme: self.config.theme.clone(),
                pixel_palette: self.config.pixel_palette.clone(),
            },
            environment: self.environment.clone(),
            busy: self.busy || self.shutting_down,
            engine: self.engine,
            error: self.error.clone(),
            ready: self.ready,
            rate: if self.network_status()==NetworkStatus::Running {self.traffic.rate}else{None},
            total: self.traffic.total,
            points: self.traffic.points.iter().copied().collect(),
            logs: self.logs.clone(),
            suggestion: self.rules.pending.clone(),
            suggestions_paused_for: self.rules.pause_remaining(self.start.elapsed().as_secs()),
            autostart: self.autostart,
            uptime: self
                .active_since
                .map(|s| s.elapsed().as_secs())
                .unwrap_or(0),
            guard: network::mode_guard(
                self.config.network_mode,
                &self.snapshot.adapters,
                self.config.startup_adapter(),
            )
            .err(),
        }
    }
    pub fn credentials(&self) -> Result<serde_json::Value, String> {
        if self.network_status()!=NetworkStatus::Running || !self.engine || !self.snapshot.owned {
            return Err(
                "Connection details are available after this version of BlackoutNet starts the network.".into(),
            );
        }
        Ok(
            serde_json::json!({"ssid":self.config.ssid,"password":self.password,"qr":settings::qr_payload(&self.config.ssid,&self.password)}),
        )
    }
    fn save(&mut self) -> Result<(), String> {
        if self.load_failed {
            return Err("Resolve the settings read error first. The original file has been preserved.".into());
        }
        settings::save(&self.config, &self.password)
    }
    fn act_local(&mut self, a: Action) -> Result<serde_json::Value, String> {
        self.error = None;
        let result = self.act_inner(a);
        if let Err(e) = &result {
            self.error = Some(e.clone());
            self.log(e.clone());
        }
        result
    }
    fn act_inner(&mut self, a: Action) -> Result<serde_json::Value, String> {
        if self.shutting_down && a.kind != "quit" && a.kind != "dismiss_error" {
            return Err("BlackoutNet is shutting down. Wait for the window to close.".into());
        }
        match a.kind.as_str() {
            "autostart" => self.autostart = system::autostart(Some(a.enabled.unwrap_or(false)))?,
            "recover_settings"=>{
                if self.busy || self.snapshot.state==2 || self.network_status()==NetworkStatus::Unknown {return Err("Confirm the network is stopped before restoring settings.".into());}
                if !self.load_failed {return Err("Settings are already readable; recovery is not needed.".into());}
                let (config,password,archive)=settings::recover(a.name.as_deref().unwrap_or(""))?;
                self.config=config;self.password=password;self.load_failed=false;self.settings_recovery=None;
                self.error=None;self.rules.manual_stop();self.log(format!("Settings recovered. Original file preserved: {}",archive.display()));
                return Ok(serde_json::json!({"ok":true,"archived_path":archive}));
            },
            "dismiss_suggestion" => self.rules.clear_suggestion(),
            "nickname" => {
                let mac = a.mac.ok_or("No device selected.")?;
                if !self.snapshot.peers.iter().any(|p| p.mac == mac)
                    && !self.config.nicknames.contains_key(&mac)
                {
                    return Err("Device not found.".into());
                }
                let name = a
                    .name
                    .unwrap_or_default()
                    .trim()
                    .chars()
                    .take(64)
                    .collect::<String>();
                let old = self.config.clone();
                if name.is_empty() {
                    self.config.nicknames.remove(&mac);
                } else {
                    self.config.nicknames.insert(mac, name);
                }
                if let Err(e) = self.save() {
                    self.config = old;
                    return Err(e);
                }
            }
            "adapter_name" => {
                let id = a.adapter.ok_or("No adapter selected.")?;
                if !self
                    .snapshot
                    .adapters
                    .iter()
                    .any(|adapter| adapter.id == id)
                {
                    return Err("Adapter not found.".into());
                }
                let name = a.name.unwrap_or_default().trim().to_string();
                if name.chars().count() > 48 || name.chars().any(char::is_control) {
                    return Err("Adapter names must be at most 48 characters, without line breaks.".into());
                }
                let old = self.config.clone();
                if name.is_empty() {
                    self.config.adapter_names.remove(&id);
                } else {
                    self.config.adapter_names.insert(id, name);
                }
                if let Err(e) = self.save() {
                    self.config = old;
                    return Err(e);
                }
            }
            "snooze" => self.rules.dismiss(
                self.start.elapsed().as_secs(),
                a.seconds.unwrap_or(3600).min(86400),
            ),
            "dismiss_error" => {}
            _ => return Err("Unknown action.".into()),
        }
        Ok(serde_json::json!({"ok":true}))
    }
}
impl Controller {
    /// Small in-memory snapshot. Slow Windows collection must run after releasing the controller lock.
    pub fn diagnostic_snapshot(&self) -> serde_json::Value {
        serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"snapshot":self.snapshot,
            "environment":self.environment,"logs":self.logs,"selected_adapter":self.config.startup_adapter(),
            "engine":self.engine,"busy":self.busy,"phase":self.phase,"data_directory":settings::directory()})
    }
}
