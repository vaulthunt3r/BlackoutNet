//! Two-phase commands: prepare/apply under the controller lock; Windows IPC outside it.
use super::*;
use serde_json::{Value, json};

pub enum ActionPlan {
    Complete(Value),
    Remote(RemoteAction),
}
pub struct RemoteAction {
    launch: Option<(network::Mode, bool)>,
    request: Option<ipc::Request>,
    completion: Completion,
}
enum Completion {
    Network {
        kind: String,
        ssid: String,
        was_running: bool,
        automatic: Option<String>,
    },
    Settings {
        config: settings::Settings,
        password: String,
        network: bool,
        rules_changed: bool,
    },
    Prepare,
    Quit,
}
impl RemoteAction {
    pub fn execute(&self) -> Result<ipc::Reply, String> {
        if let Some((mode, prepare)) = self.launch {
            ipc::launch_with_preparation(mode, prepare)?;
        }
        if let Some(request) = &self.request {
            ipc::call(request)
        } else {
            ipc::status()
        }
    }
}
impl Controller {
    pub fn act(&mut self, a: Action) -> Result<Value, String> {
        match self.begin_action(a)? {
            ActionPlan::Complete(value) => Ok(value),
            ActionPlan::Remote(plan) => {
                let result = plan.execute();
                self.finish_action(plan, result)
            }
        }
    }
    pub fn begin_action(&mut self, mut a: Action) -> Result<ActionPlan, String> {
        self.error = None;
        if a.kind == "toggle_network" {
            a.kind = if self.snapshot.state == 2
                || (self.network_status() == NetworkStatus::Unknown && self.snapshot.owned)
            {
                "stop"
            } else {
                "start"
            }
            .into();
        }
        let result = self.plan_action(a);
        if let Err(error) = &result {
            self.error = Some(error.clone());
            self.log(error.clone());
        }
        result
    }
    fn reserve(&mut self, kind: &str, plan: RemoteAction) -> ActionPlan {
        self.busy = true;
        self.operation = Some(kind.into());
        self.phase = Some(
            if matches!(kind, "start" | "repair" | "prepare") {
                "Waiting for Windows and permission if required…"
            } else {
                "Waiting for the background engine…"
            }
            .into(),
        );
        ActionPlan::Remote(plan)
    }
    fn plan_action(&mut self, a: Action) -> Result<ActionPlan, String> {
        if self.shutting_down && !["quit", "dismiss_error"].contains(&a.kind.as_str()) {
            return Err("BlackoutNet is shutting down. Wait for the window to close.".into());
        }
        match a.kind.as_str() {
            "start" | "repair" | "stop" | "ping" => self.plan_network(a, None, true),
            "save_network" => {
                if self.busy
                    || self.snapshot.state == 2
                    || self.network_status() == NetworkStatus::Unknown
                {
                    return Err("Confirm the network is stopped before changing its name, password or adapter.".into());
                }
                let mut config = self.config.clone();
                let password = a
                    .password
                    .filter(|p| !p.is_empty())
                    .unwrap_or(self.password.clone());
                config.ssid = a.ssid.unwrap_or(config.ssid);
                network::validate_credentials(&config.ssid, &password)?;
                let inferred = if a.network_mode.is_none() {
                    a.adapter
                        .as_deref()
                        .map(|id| network::mode_for_adapter(&self.snapshot.adapters, id))
                        .transpose()?
                } else {
                    None
                };
                if let Some(mode) = inferred.or(a.network_mode) {
                    config.network_mode = mode;
                    config.adapter_selected = inferred.is_some();
                }
                if let Some(adapter) = a.adapter {
                    config.adapter = adapter;
                }
                let prepare = config.automatic() && self.config.network_mode != config.network_mode;
                self.plan_settings(config, password, true, false, prepare)
            }
            "preferences" => {
                if self.busy {
                    return Err("Wait for the current operation to finish.".into());
                }
                if a.prepare_adapter.is_some()
                    && (self.snapshot.state == 2 || self.network_status() == NetworkStatus::Unknown)
                {
                    return Err(
                        "Confirm the network is stopped before changing adapter preparation."
                            .into(),
                    );
                }
                if a.theme
                    .as_ref()
                    .is_some_and(|v| !settings::Settings::valid_theme(v))
                {
                    return Err("Unknown theme.".into());
                }
                if a.pixel_palette
                    .as_ref()
                    .is_some_and(|v| !settings::Settings::valid_pixel_palette(v))
                {
                    return Err("Unknown legacy color preference.".into());
                }
                let mut config = self.config.clone();
                if let Some(v) = a.prepare_adapter {
                    config.prepare_adapter = v;
                }
                if let Some(v) = a.minimize_to_tray {
                    config.minimize_to_tray = v;
                }
                if let Some(v) = a.sidebar_collapsed {
                    config.sidebar_collapsed = v;
                }
                if let Some(v) = a.notifications {
                    config.notifications = v;
                }
                if let Some(v) = a.offline_action {
                    config.offline_action = Some(v);
                }
                if let Some(v) = a.battery_action {
                    config.battery_action = Some(v);
                }
                if let Some(v) = a.suggest_offline {
                    config.suggest_offline = v;
                }
                if let Some(v) = a.suggest_battery {
                    config.suggest_battery = v;
                }
                if let Some(v) = a.reduced_motion {
                    config.reduced_motion = v;
                }
                if let Some(v) = a.theme {
                    config.theme = v;
                }
                if let Some(v) = a.pixel_palette {
                    config.pixel_palette = v;
                }
                config.normalize_appearance();
                let rules_changed = a.offline_action.is_some()
                    || a.battery_action.is_some()
                    || a.suggest_offline.is_some()
                    || a.suggest_battery.is_some();
                let prepare = (rules_changed || a.prepare_adapter.is_some())
                    && config.automatic()
                    && (!self.config.automatic()
                        || !self.engine
                        || (config.prepare_adapter && !self.config.prepare_adapter));
                self.plan_settings(config, self.password.clone(), false, rules_changed, prepare)
            }
            "prepare_automatic" => {
                if self.busy {
                    return Err("Wait for the current operation to finish.".into());
                }
                Ok(self.reserve(
                    "prepare",
                    RemoteAction {
                        launch: Some((self.config.network_mode, self.config.prepare_adapter)),
                        request: None,
                        completion: Completion::Prepare,
                    },
                ))
            }
            "quit" => {
                if self.busy {
                    return Err("Wait for the current operation before exiting.".into());
                }
                if !self.engine {
                    if self.awaiting_engine {
                        return Err("Network state is unknown. Reconnect to the background engine before exiting.".into());
                    }
                    return Ok(ActionPlan::Complete(json!({"ok":true})));
                }
                Ok(self.reserve(
                    "quit",
                    RemoteAction {
                        launch: None,
                        request: Some(ipc::Request {
                            action: "quit".into(),
                            ..Default::default()
                        }),
                        completion: Completion::Quit,
                    },
                ))
            }
            _ => self.act_local(a).map(ActionPlan::Complete),
        }
    }
    fn plan_network(
        &mut self,
        a: Action,
        automatic: Option<String>,
        launch: bool,
    ) -> Result<ActionPlan, String> {
        if self.busy {
            return Err("Wait for the current operation to finish.".into());
        }
        if matches!(a.kind.as_str(), "start" | "repair") {
            if !self.ready || self.network_status() == NetworkStatus::Unknown {
                return Err(
                    "Wait until Windows confirms the network state before starting.".into(),
                );
            }
            if self.snapshot.state == 2 {
                return Err("Stop the running network before starting another one.".into());
            }
            network::validate_credentials(&self.config.ssid, &self.password)?;
            network::mode_guard(
                self.config.network_mode,
                &self.snapshot.adapters,
                self.config.startup_adapter(),
            )?;
            self.save()?;
            self.network_failure = None;
        }
        if a.kind == "stop" {
            self.rules.manual_stop();
        }
        if automatic.is_some() && !self.engine {
            return Err("Background control is not ready. Allow it in Automation settings.".into());
        }
        let mode = if a.kind == "stop" && (self.snapshot.state == 2 || self.snapshot.owned) {
            self.snapshot.mode
        } else {
            self.config.network_mode
        };
        let plan = RemoteAction {
            launch: launch.then_some((mode, self.config.prepare_adapter)),
            request: Some(ipc::Request {
                prepare_adapter: self.config.prepare_adapter,
                mode: Some(mode),
                action: a.kind.clone(),
                adapter: Some(self.config.startup_adapter().into()),
                ssid: Some(self.config.ssid.clone()),
                password: Some(self.password.clone()),
                ip: a.ip,
            }),
            completion: Completion::Network {
                kind: a.kind.clone(),
                ssid: self.config.ssid.clone(),
                was_running: self.snapshot.state == 2 && self.snapshot.owned,
                automatic,
            },
        };
        Ok(self.reserve(&a.kind, plan))
    }
    fn plan_settings(
        &mut self,
        config: settings::Settings,
        password: String,
        network: bool,
        rules_changed: bool,
        prepare: bool,
    ) -> Result<ActionPlan, String> {
        if self.load_failed {
            return Err(
                "Restore the saved settings first. The original file has been preserved.".into(),
            );
        }
        if prepare {
            let launch = Some((config.network_mode, config.prepare_adapter));
            Ok(self.reserve(
                "prepare",
                RemoteAction {
                    launch,
                    request: None,
                    completion: Completion::Settings {
                        config,
                        password,
                        network,
                        rules_changed,
                    },
                },
            ))
        } else {
            self.commit_settings(config, password, network, rules_changed)?;
            Ok(ActionPlan::Complete(json!({"ok":true})))
        }
    }
    fn commit_settings(
        &mut self,
        config: settings::Settings,
        password: String,
        network: bool,
        rules_changed: bool,
    ) -> Result<(), String> {
        settings::save(&config, &password)?;
        self.config = config;
        self.password = password;
        if rules_changed {
            self.rules.manual_stop();
        }
        if network {
            self.log("Network settings saved.".into());
        }
        Ok(())
    }
    pub fn finish_action(
        &mut self,
        plan: RemoteAction,
        result: Result<ipc::Reply, String>,
    ) -> Result<Value, String> {
        self.busy = false;
        self.phase = None;
        self.operation = None;
        let result = (|| {
            let reply = match result {
                Ok(reply) => reply,
                Err(error) => {
                    if let Completion::Network {
                        kind, automatic, ..
                    } = &plan.completion
                    {
                        if ["start", "repair", "stop"].contains(&kind.as_str()) {
                            self.network_failure = Some(error.clone());
                            self.state_error = Some(error.clone());
                        }
                        if automatic.is_some() {
                            self.automatic_notice("Automatic startup failed", error.clone());
                        }
                    }
                    return Err(error);
                }
            };
            match plan.completion {
                Completion::Network {
                    kind,
                    ssid,
                    was_running,
                    automatic,
                } => {
                    if kind == "stop" {
                        self.network_failure = None;
                    }
                    self.operation = reply.busy.then_some(kind.clone());
                    self.network_notifications
                        .requested(&kind, &ssid, was_running);
                    self.automatic_origin = automatic.map(|reason| (reason, Instant::now()));
                    self.apply(reply);
                }
                Completion::Settings {
                    config,
                    password,
                    network,
                    rules_changed,
                } => {
                    self.commit_settings(config, password, network, rules_changed)?;
                    self.apply(reply);
                }
                Completion::Prepare => self.apply(reply),
                Completion::Quit => {
                    self.engine = false;
                    self.awaiting_engine = false;
                }
            }
            Ok(json!({"ok":true}))
        })();
        if let Err(error) = &result {
            self.error = Some(error.clone());
            self.log(error.clone());
        }
        result
    }
    pub fn saved_automatic_plan(&mut self) -> Option<RemoteAction> {
        if self.config.automatic() && !self.shutting_down && !self.load_failed {
            if let Ok(ActionPlan::Remote(plan)) = self.begin_action(Action {
                kind: "prepare_automatic".into(),
                ..Default::default()
            }) {
                return Some(plan);
            }
        }
        None
    }
    pub fn prepare_saved_automatic(&mut self) {
        if let Some(plan) = self.saved_automatic_plan() {
            let result = plan.execute();
            self.finish_saved_automatic(plan, result);
        }
    }
    pub fn finish_saved_automatic(
        &mut self,
        plan: RemoteAction,
        result: Result<ipc::Reply, String>,
    ) {
        if let Err(error) = self.finish_action(plan, result) {
            self.automatic_notice("Automation needs permission", error);
        }
    }
    pub(super) fn automatic_plan(&mut self, reason: String) -> Option<RemoteAction> {
        match self.plan_network(
            Action {
                kind: "start".into(),
                ..Default::default()
            },
            Some(reason),
            false,
        ) {
            Ok(ActionPlan::Remote(plan)) => Some(plan),
            Err(error) => {
                self.automatic_notice("Automatic startup failed", error);
                None
            }
            _ => None,
        }
    }
}
