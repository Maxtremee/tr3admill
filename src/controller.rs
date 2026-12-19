use crate::{fitshow::*, settings::Settings};
use std::collections::VecDeque;

#[derive(Default)]
pub struct Controller {
    pub settings: Settings,
    pub state: Option<u8>,
    pub speed: Option<f64>,
    pub stats: String,
    pub status: String,
    pub fast: Option<bool>,
    start_pending: bool,
    incline: u8,
    queue: VecDeque<(Vec<u8>, u8)>,
}
impl Controller {
    pub fn moving(&self) -> bool {
        self.start_pending || matches!(self.state, Some(2 | 3))
    }
    pub fn enabled(&self) -> bool {
        !matches!(self.state, None | Some(5 | 6))
    }
    pub fn target(&self) -> f64 {
        if self.fast == Some(true) {
            self.settings.fast
        } else {
            self.settings.slow
        }
    }
    pub fn action(&mut self) {
        if !self.enabled() {
            return;
        }
        if self.moving() {
            self.queue.clear();
            self.queue.push_back((STOP.into(), 0))
        } else if self.queue.is_empty() {
            self.start_pending = true;
            self.queue.push_back((START.into(), 0))
        }
    }
    pub fn disconnect(&mut self) {
        self.speed = None;
        self.state = None;
        self.queue.clear();
        self.incline = 0;
    }
    pub fn tick(&mut self) -> Vec<u8> {
        if self.queue.front().is_some_and(|(_, tries)| *tries >= 3) {
            self.queue.pop_front();
        }
        if let Some((cmd, n)) = self.queue.front_mut() {
            *n += 1;
            frame(cmd)
        } else {
            frame(STATUS)
        }
    }
    fn apply(&mut self) {
        if self.state == Some(3) && !self.queue.iter().any(|(cmd, _)| cmd == STOP) {
            self.queue.retain(|(cmd, _)| !cmd.starts_with(&[83, 2]));
            self.queue
                .push_back((speed(self.target(), self.incline), 0));
        }
    }
    pub fn set_target(&mut self, fast: bool) {
        if self.fast != Some(fast) {
            self.fast = Some(fast);
            self.apply()
        }
    }
    pub fn configure(&mut self, s: Settings) -> bool {
        if self.settings.device != s.device && self.moving() {
            return false;
        }
        self.settings = s;
        if self.fast.is_some() {
            self.apply()
        }
        true
    }
    pub fn receive(&mut self, data: &[u8]) {
        let Some(p) = decode(data) else { return };
        if self
            .queue
            .front()
            .is_some_and(|(cmd, n)| *n > 0 && cmd[..2] == p[..2])
        {
            self.queue.pop_front();
        }
        if p[0] != 81 {
            return;
        }
        let state = p[1];
        let previous = self.state.replace(state);
        if matches!(state, 2 | 3 | 5 | 6) || !self.queue.iter().any(|(cmd, _)| cmd == START) {
            self.start_pending = false;
        }
        self.status = match state {
            0 => "Ready",
            1 => "Ended",
            2 => "Starting",
            3 => "Running",
            4 => "Stopped",
            5 => "Error",
            6 => "Safety key removed",
            7 => "Learning",
            10 => "Paused",
            _ => "Unknown",
        }
        .into();
        if self.status == "Unknown" {
            self.status = format!("Status {state}");
        }
        if matches!(state, 2 | 3 | 5 | 6) {
            self.queue.retain(|(cmd, _)| cmd != START);
        }
        self.speed = match state {
            0 | 1 | 4 => Some(0.),
            3 if p.len() >= 4 => {
                self.incline = p[3];
                Some(p[2] as f64 / 10. / SCALE)
            }
            _ => None,
        };
        if matches!(state, 1 | 3 | 4 | 10) && p.len() >= 10 {
            let km = u16::from_le_bytes([p[6], p[7]]) as f64 / 1000. / SCALE;
            let kcal = u16::from_le_bytes([p[8], p[9]]) as f64 / 10.;
            self.stats = format!("{km:.2} km  ·  {kcal:.1} kcal");
        }
        if state != 3 {
            self.queue.retain(|(cmd, _)| !cmd.starts_with(&[83, 2]));
        }
        if state == 3 && previous != Some(3) {
            self.apply()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start_locks_device_even_after_echo() {
        let mut c = Controller::default();
        c.receive(&frame(&[81, 0]));
        c.action();
        assert_eq!(c.tick(), frame(START));
        c.receive(&frame(START));
        let other = Settings {
            device: "new".into(),
            ..Default::default()
        };
        assert!(!c.configure(other.clone()));
        c.action();
        assert_eq!(c.tick(), frame(STOP));
        c.receive(&frame(&[81, 4]));
        assert!(c.configure(other));
    }
    #[test]
    fn fault_and_countdown_cancel_start_retries() {
        for state in [2, 3, 5, 6] {
            let mut c = Controller::default();
            c.receive(&frame(&[81, 0]));
            c.action();
            assert_eq!(c.tick(), frame(START));
            c.receive(&frame(&[81, state, 30, 0]));
            c.action();
            if state < 5 {
                assert_eq!(c.tick(), frame(STOP));
            } else {
                assert!(!c.enabled());
                assert_eq!(c.tick(), frame(STATUS));
            }
        }
    }
    #[test]
    fn changing_speed_while_running_preserves_incline_and_totals() {
        let mut c = Controller::default();
        c.set_target(true);
        c.receive(&frame(&[81, 3, 42, 255, 0, 0, 0xe2, 4, 0x2c, 1]));
        c.configure(Settings {
            fast: 5.,
            ..Default::default()
        });
        assert_eq!(c.tick(), frame(&[83, 2, 50, 255]));
        c.receive(&frame(&[81, 4]));
        assert_eq!(c.stats, "1.25 km  ·  30.0 kcal");
        assert_eq!(c.tick(), frame(STATUS));
    }
    #[test]
    fn simulated_session() {
        let mut c = Controller::default();
        c.action();
        assert_eq!(c.tick(), frame(STATUS));
        c.receive(&frame(&[81, 0]));
        c.action();
        for _ in 0..3 {
            assert_eq!(c.tick(), frame(START))
        }
        assert_eq!(c.tick(), frame(STATUS));
        c.receive(&frame(&[81, 2]));
        c.set_target(true);
        assert_eq!(c.tick(), frame(STATUS));
        c.receive(&frame(&[81, 3, 30, 4, 0, 0, 232, 3, 123, 0]));
        assert_eq!(c.stats, "1.00 km  ·  12.3 kcal");
        assert_eq!(c.tick(), frame(&[83, 2, 42, 4]));
        c.receive(&frame(&[83, 2]));
        assert_eq!(c.tick(), frame(STATUS));
        assert!(!c.configure(Settings {
            device: "other".into(),
            ..Default::default()
        }));
        c.set_target(false);
        c.action();
        c.set_target(true);
        assert_eq!(c.tick(), frame(STOP));
        c.disconnect();
        assert_eq!(c.tick(), frame(STATUS));
        assert!(!c.enabled());
    }
}
