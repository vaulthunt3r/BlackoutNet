//! Pure transition rules. Windows actions are performed by the controller.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Off,
    Ask,
    Auto,
}
#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub id: u64,
    pub reason: String,
}
#[derive(Default)]
pub struct Rules {
    last_online: Option<bool>,
    last_battery: Option<bool>,
    offline_since: Option<u64>,
    offline_offered: bool,
    battery_pending: bool,
    muted_until: u64,
    next_id: u64,
    pending_offline: bool,
    pub pending: Option<Suggestion>,
}
impl Rules {
    pub fn pause_remaining(&self, now: u64) -> u64 {
        self.muted_until.saturating_sub(now)
    }
    pub fn clear_suggestion(&mut self) {
        self.pending = None;
        self.pending_offline = false;
        self.battery_pending = false;
    }
    pub fn dismiss(&mut self, now: u64, seconds: u64) {
        self.pending = None;
        self.muted_until = now.saturating_add(seconds);
        self.battery_pending = false;
    }
    pub fn manual_stop(&mut self) {
        self.pending = None;
        self.offline_offered = true;
        self.battery_pending = false;
    }
    #[cfg(test)]
    pub fn tick(
        &mut self,
        now: u64,
        online: Option<bool>,
        battery: Option<bool>,
        running: bool,
        offline_enabled: bool,
        battery_enabled: bool,
    ) {
        self.evaluate(
            now,
            online,
            battery,
            running,
            if offline_enabled {
                Mode::Ask
            } else {
                Mode::Off
            },
            if battery_enabled {
                Mode::Ask
            } else {
                Mode::Off
            },
        );
    }
    pub fn evaluate(
        &mut self,
        now: u64,
        online: Option<bool>,
        battery: Option<bool>,
        running: bool,
        offline: Mode,
        battery_mode: Mode,
    ) -> Option<String> {
        if online == Some(true) {
            self.offline_since = None;
            self.offline_offered = false;
            if self.pending_offline {
                self.pending = None;
            }
        }
        if online == Some(false) && self.last_online == Some(true) {
            self.offline_since = Some(now);
        }
        if battery == Some(true) && self.last_battery == Some(false) {
            self.battery_pending = true;
        }
        if battery == Some(false) {
            self.battery_pending = false;
            if !self.pending_offline {
                self.pending = None;
            }
        }
        if online.is_some() {
            self.last_online = online;
        }
        if battery.is_some() {
            self.last_battery = battery;
        }
        if running {
            self.pending = None;
            self.offline_offered = true;
            self.battery_pending = false;
            return None;
        }
        if now < self.muted_until {
            return None;
        }
        let lost = offline != Mode::Off
            && online == Some(false)
            && !self.offline_offered
            && self
                .offline_since
                .is_some_and(|s| now.saturating_sub(s) >= 30);
        let unplugged = battery_mode != Mode::Off && self.battery_pending;
        let automatic =
            (lost && offline == Mode::Auto) || (unplugged && battery_mode == Mode::Auto);
        if self.pending.is_some() && !automatic {
            return None;
        }
        if lost || unplugged {
            self.next_id += 1;
            self.pending_offline = lost;
            let reason: String = if lost && battery == Some(true) {
                "Internet access is unavailable and the computer is on battery power."
            } else if lost {
                "Internet access has been unavailable for more than 30 seconds."
            } else {
                "The computer switched to battery power."
            }
            .into();
            self.offline_offered = true;
            self.battery_pending = false;
            if automatic {
                self.pending = None;
                return Some(reason);
            }
            self.pending = Some(Suggestion {
                id: self.next_id,
                reason,
            });
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_battery_event_replaces_an_unanswered_outage_suggestion() {
        let mut r = Rules::default();
        r.evaluate(0, Some(true), Some(false), false, Mode::Ask, Mode::Auto);
        r.evaluate(1, Some(false), Some(false), false, Mode::Ask, Mode::Auto);
        r.evaluate(31, Some(false), Some(false), false, Mode::Ask, Mode::Auto);
        assert!(r.pending.is_some());
        assert!(
            r.evaluate(32, Some(false), Some(true), false, Mode::Ask, Mode::Auto)
                .is_some()
        );
        assert!(r.pending.is_none());
        assert!(
            r.evaluate(33, Some(false), Some(true), false, Mode::Ask, Mode::Auto)
                .is_none()
        );
    }
    #[test]
    fn changing_modes_does_not_replay_an_old_event() {
        let mut r = Rules::default();
        r.evaluate(0, Some(true), Some(false), false, Mode::Off, Mode::Off);
        r.evaluate(1, Some(false), Some(true), false, Mode::Off, Mode::Off);
        r.manual_stop(); // The controller consumes old events when saving new modes.
        assert!(
            r.evaluate(90, Some(false), Some(true), false, Mode::Auto, Mode::Auto)
                .is_none()
        );
        r.evaluate(91, Some(true), Some(false), false, Mode::Auto, Mode::Auto);
        assert!(
            r.evaluate(92, Some(true), Some(true), false, Mode::Auto, Mode::Auto)
                .is_some()
        );
    }
    #[test]
    fn reconnecting_power_withdraws_a_stale_battery_suggestion() {
        let mut r = Rules::default();
        r.evaluate(0, Some(true), Some(false), false, Mode::Ask, Mode::Ask);
        r.evaluate(1, Some(true), Some(true), false, Mode::Ask, Mode::Ask);
        assert!(r.pending.is_some());
        r.evaluate(2, Some(true), Some(false), false, Mode::Ask, Mode::Ask);
        assert!(r.pending.is_none());
    }
    #[test]
    fn automatic_start_only_fires_once_after_a_real_transition() {
        let mut r = Rules::default();
        assert!(
            r.evaluate(0, Some(false), Some(true), false, Mode::Auto, Mode::Auto)
                .is_none()
        );
        r.evaluate(1, Some(true), Some(false), false, Mode::Auto, Mode::Auto);
        assert!(
            r.evaluate(2, Some(true), Some(true), false, Mode::Auto, Mode::Auto)
                .is_some()
        );
        assert!(r.pending.is_none());
        assert!(
            r.evaluate(3, Some(true), Some(true), false, Mode::Auto, Mode::Auto)
                .is_none()
        );
        r.manual_stop();
        assert!(
            r.evaluate(4, Some(true), Some(true), false, Mode::Auto, Mode::Auto)
                .is_none()
        );
    }
    #[test]
    fn automatic_outage_debounces_and_manual_stop_prevents_restart_until_recovery() {
        let mut r = Rules::default();
        r.evaluate(0, Some(true), Some(false), false, Mode::Auto, Mode::Off);
        r.evaluate(1, Some(false), Some(false), false, Mode::Auto, Mode::Off);
        assert!(
            r.evaluate(30, Some(false), Some(false), false, Mode::Auto, Mode::Off)
                .is_none()
        );
        assert!(
            r.evaluate(31, Some(false), Some(false), false, Mode::Auto, Mode::Off)
                .is_some()
        );
        r.manual_stop();
        assert!(
            r.evaluate(100, Some(false), Some(false), false, Mode::Auto, Mode::Off)
                .is_none()
        );
        r.evaluate(101, Some(true), Some(false), false, Mode::Auto, Mode::Off);
        r.evaluate(102, Some(false), Some(false), false, Mode::Auto, Mode::Off);
        assert!(
            r.evaluate(132, Some(false), Some(false), false, Mode::Auto, Mode::Off)
                .is_some()
        );
    }
    #[test]
    fn disabled_rules_and_running_network_never_start_a_second_network() {
        let mut r = Rules::default();
        r.evaluate(0, Some(true), Some(false), false, Mode::Off, Mode::Off);
        r.evaluate(1, Some(false), Some(true), false, Mode::Off, Mode::Off);
        assert!(
            r.evaluate(90, Some(false), Some(true), false, Mode::Off, Mode::Off)
                .is_none()
        );
        assert!(r.pending.is_none());
        let mut r = Rules::default();
        r.evaluate(0, Some(true), Some(false), true, Mode::Auto, Mode::Auto);
        assert!(
            r.evaluate(1, Some(false), Some(true), true, Mode::Auto, Mode::Auto)
                .is_none()
        );
        assert!(
            r.evaluate(50, Some(false), Some(true), false, Mode::Auto, Mode::Auto)
                .is_none()
        );
    }
    #[test]
    fn debounce_and_manual_stop_survive_a_single_outage() {
        let mut r = Rules::default();
        r.tick(0, Some(true), Some(false), false, true, false);
        r.tick(1, Some(false), Some(false), false, true, false);
        r.tick(30, Some(false), Some(false), false, true, false);
        assert!(r.pending.is_none());
        r.tick(31, Some(false), Some(false), false, true, false);
        assert!(r.pending.is_some());
        r.manual_stop();
        r.tick(500, Some(false), Some(false), false, true, false);
        assert!(r.pending.is_none());
        r.tick(501, Some(true), Some(false), false, true, false);
        r.tick(502, Some(false), Some(false), false, true, false);
        r.tick(532, Some(false), Some(false), false, true, false);
        assert!(r.pending.is_some());
    }
    #[test]
    fn startup_unknown_and_battery_do_not_imply_an_outage() {
        let mut r = Rules::default();
        r.tick(0, Some(false), Some(true), false, true, true);
        r.tick(100, None, None, false, true, true);
        assert!(r.pending.is_none());
        r.tick(101, Some(false), Some(false), false, true, true);
        r.tick(102, Some(false), Some(true), false, true, true);
        assert!(r.pending.is_some());
        r.dismiss(102, 3600);
        r.tick(104, Some(false), Some(false), false, true, true);
        r.tick(105, Some(false), Some(true), false, true, true);
        assert!(r.pending.is_none());
    }
    #[test]
    fn battery_notice_is_retained_while_internet_is_available() {
        let mut r = Rules::default();
        r.tick(0, Some(true), Some(false), false, true, true);
        r.tick(1, Some(true), Some(true), false, true, true);
        let id = r.pending.as_ref().unwrap().id;
        r.tick(2, Some(true), Some(true), false, true, true);
        assert_eq!(r.pending.as_ref().unwrap().id, id);
    }
    #[test]
    fn changing_conditions_does_not_cancel_an_explicit_pause() {
        let mut r = Rules::default();
        r.tick(0, Some(true), Some(false), false, true, true);
        r.dismiss(10, 3600);
        r.clear_suggestion();
        r.tick(20, Some(false), Some(true), false, true, true);
        r.tick(60, Some(false), Some(true), false, true, true);
        assert!(r.pending.is_none());
        assert_eq!(r.pause_remaining(60), 3550);
        r.tick(3610, Some(false), Some(true), false, true, true);
        assert!(r.pending.is_some());
    }
}
