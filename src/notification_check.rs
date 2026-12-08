//! Explicit native smoke check: real controller actions and the desktop toast sink,
//! without a WebView or mouse automation. Never attaches to an existing engine.
use blackoutnet::{automation, controller::{Action, Controller}, ipc, network};
use std::time::{Duration, Instant};

fn wait(c: &mut Controller, seconds: u64) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        c.tick();
        if !c.engine { return Err("The check engine disconnected.".into()); }
        if !c.busy { return Ok(()); }
        if Instant::now() >= deadline { return Err("The network operation timed out.".into()); }
        std::thread::sleep(Duration::from_millis(250));
    }
}

pub fn run() -> serde_json::Value {
    let mut events = vec![];
    let mut engine_started = false;
    let mut cleanup_error = None;
    let result = (|| -> Result<(), String> {
        if ipc::status().is_ok() { return Err("Close BlackoutNet before this check.".into()); }
        if network::diagnose()?.state == 2 { return Err("Stop the existing access point before this check.".into()); }
        let mut c = Controller::new();
        let view = c.view();
        if view.config.offline_action == automation::Mode::Auto || view.config.battery_action == automation::Mode::Auto {
            return Err("Disable automatic startup before this explicit check.".into());
        }
        let p = c.notification_preferences();
        if !p.enabled || !p.network_started || !p.network_stopped {
            return Err("Enable start and stop notifications before this check.".into());
        }
        ipc::launch_with_preparation(view.config.network_mode, view.config.prepare_adapter)?;
        engine_started = true;
        wait(&mut c, 10)?;
        let sink = crate::desktop_notifications::Sink::new(|| {});
        for (action, expected) in [("start", "Network started"), ("stop", "Network stopped")] {
            c.act(Action { kind: action.into(), ..Default::default() })?;
            wait(&mut c, 170)?;
            let view = c.view();
            let valid = if action == "start" { view.snapshot.state == 2 && view.snapshot.owned }
                else { view.snapshot.state != 2 && !view.snapshot.owned };
            if !valid { return Err(view.error.unwrap_or_else(|| format!("Windows did not confirm {action}."))); }
            let notices = c.take_notifications();
            if notices.iter().filter(|n| n.0 == expected).count() != 1 {
                return Err(format!("Expected exactly one '{expected}' notification."));
            }
            for (title, body, sound) in notices {
                sink.show(title.clone(), body.clone(), sound)?;
                events.push(serde_json::json!({"title":title,"body":body,"sound":sound,"windows_accepted":true,
                    "mode":view.snapshot.mode,"state":view.snapshot.state,"owned":view.snapshot.owned}));
            }
            // Periodic status refreshes must not deliver the same result again.
            for _ in 0..3 {
                std::thread::sleep(Duration::from_secs(1));
                c.tick();
                if c.take_notifications().iter().any(|n| n.0 == expected) {
                    return Err(format!("Duplicate '{expected}' notification."));
                }
            }
        }
        Ok(())
    })();
    if engine_started {
        // A failed check must still release only the engine it launched.
        let deadline = Instant::now() + Duration::from_secs(40);
        loop {
            match ipc::status() {
                Ok(reply) if !reply.busy => {
                    cleanup_error = ipc::call(&ipc::Request { action: "quit".into(), ..Default::default() }).err();
                    break;
                }
                Err(_) => break,
                _ if Instant::now() >= deadline => { cleanup_error = Some("Engine still busy; cleanup not confirmed.".into()); break; }
                _ => std::thread::sleep(Duration::from_millis(250)),
            }
        }
    }
    serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"events":events,
        "error":result.err().or(cleanup_error),"visual_popup_verified":false})
}
