use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Sample {
    pub time: f64,
    pub rx: f64,
    pub tx: f64,
    pub event: bool,
}
#[derive(Default)]
pub struct Traffic {
    pub points: VecDeque<Sample>,
    pub rate: Option<(f64, f64)>,
    pub total: (u64, u64),
    pub peak: (f64, f64),
    baseline: Option<(String, f64, u64, u64)>,
}
impl Traffic {
    pub fn update(
        &mut self,
        time: f64,
        id: Option<&str>,
        counter: Option<(u64, u64)>,
        event: bool,
    ) {
        self.rate = None;
        let (Some(id), Some((rx, tx))) = (id, counter) else {
            self.baseline = None;
            return;
        };
        if let Some((previous_id, previous_time, old_rx, old_tx)) = &self.baseline {
            let dt = time - previous_time;
            if previous_id == id && dt > 0.0 && dt <= 5.0 && rx >= *old_rx && tx >= *old_tx {
                let (received, sent) = (rx - old_rx, tx - old_tx);
                let (r, t) = (received as f64 / dt, sent as f64 / dt);
                self.rate = Some((r, t));
                self.total.0 = self.total.0.saturating_add(received);
                self.total.1 = self.total.1.saturating_add(sent);
                self.peak.0 = self.peak.0.max(r);
                self.peak.1 = self.peak.1.max(t);
                self.points.push_back(Sample {
                    time,
                    rx: r,
                    tx: t,
                    event,
                });
            } else if previous_id != id {
                self.total = (0, 0);
                self.peak = (0.0, 0.0);
                self.points.clear();
            }
        }
        self.baseline = Some((id.to_string(), time, rx, tx));
        while self.points.front().is_some_and(|p| time - p.time > 3600.0) {
            self.points.pop_front();
        }
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
pub fn bytes(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.2} ГБ", value as f64 / 1e9)
    } else if value >= 1_000_000 {
        format!("{:.1} МБ", value as f64 / 1e6)
    } else if value >= 1000 {
        format!("{:.1} КБ", value as f64 / 1000.0)
    } else {
        format!("{value} Б")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_elapsed_time_and_discards_resets_and_gaps() {
        let mut t = Traffic::default();
        t.update(0.0, Some("ap"), Some((1000, 2000)), false);
        assert!(t.rate.is_none());
        t.update(2.0, Some("ap"), Some((3000, 3000)), true);
        assert_eq!(t.rate, Some((1000.0, 500.0)));
        assert_eq!(t.total, (2000, 1000));
        t.update(3.0, Some("ap"), Some((10, 20)), false);
        assert!(t.rate.is_none());
        t.update(30.0, Some("ap"), Some((50000, 50000)), false);
        assert!(t.rate.is_none());
        t.update(31.0, None, None, false);
        t.update(32.0, Some("ap"), Some((60000, 60000)), false);
        assert!(t.rate.is_none());
        assert_eq!(t.total, (2000, 1000));
    }
}
