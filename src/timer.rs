use std::time::{Duration, Instant};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    Focus,
    Short,
    Long,
}
#[derive(Default)]
pub struct Timer {
    pub mode: Mode,
    pub count: u32,
    pub elapsed: Duration,
    anchor: Option<Instant>,
}
impl Timer {
    // Windows uptime includes sleep. Correct only a substantial discrepancy with
    // Instant, keeping normal subsecond timing independent of uptime quantization.
    pub fn account_suspend(&mut self, monotonic: Duration, uptime: Duration) {
        let missing = uptime.saturating_sub(monotonic);
        if missing > Duration::from_secs(1)
            && let Some(t) = self.anchor
        {
            self.anchor = Some(t.checked_sub(missing).unwrap_or(t))
        }
    }
    pub fn interval(&self, now: Instant) -> Duration {
        self.anchor.map_or(Duration::ZERO, |t| now - t)
    }
    pub fn running(&self) -> bool {
        self.anchor.is_some()
    }
    pub fn toggle(&mut self, now: Instant) {
        self.anchor = if self.running() { None } else { Some(now) }
    }
    pub fn reset(&mut self) {
        self.elapsed = Duration::ZERO;
        self.anchor = None
    }
    pub fn advance(&mut self, completed: bool, every: u32) {
        self.reset();
        self.mode = match self.mode {
            Mode::Focus => {
                self.count += completed as u32;
                if self.count >= every {
                    Mode::Long
                } else {
                    Mode::Short
                }
            }
            Mode::Long => {
                self.count = 0;
                Mode::Focus
            }
            Mode::Short => Mode::Focus,
        };
    }
    // Call before handling any input. Never roll excess time into an unattended session.
    pub fn tick(&mut self, now: Instant, length: Duration, every: u32) -> (Duration, bool) {
        let Some(last) = self.anchor else {
            return (Duration::ZERO, false);
        };
        self.anchor = Some(now);
        let delta = (now - last).min(length.saturating_sub(self.elapsed));
        self.elapsed += delta;
        let focus = if self.mode == Mode::Focus {
            delta
        } else {
            Duration::ZERO
        };
        let done = self.elapsed >= length;
        if done {
            self.advance(true, every)
        }
        (focus, done)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const LEN: Duration = Duration::from_secs(60);
    #[test]
    fn pause_resume() {
        let mut t = Timer::default();
        let n = Instant::now();
        t.toggle(n);
        t.tick(n + LEN / 3, LEN, 4);
        t.toggle(n + LEN / 3);
        assert_eq!(t.tick(n + LEN, LEN, 4), (Duration::ZERO, false));
        t.toggle(n + LEN);
        assert!(t.tick(n + LEN + LEN * 2 / 3, LEN, 4).1)
    }
    #[test]
    fn sleep_caps_credit() {
        let mut t = Timer::default();
        let n = Instant::now();
        t.toggle(n);
        assert_eq!(t.tick(n + LEN * 100, LEN, 4), (LEN, true));
        assert!(!t.running());
        assert_eq!(t.mode, Mode::Short);
        assert_eq!(t.tick(n + LEN * 101, LEN, 4), (Duration::ZERO, false))
    }
    #[test]
    fn cycle() {
        for every in [1, 3, 4] {
            let mut t = Timer::default();
            for i in 1..=every {
                t.advance(true, every);
                assert_eq!(t.mode, if i == every { Mode::Long } else { Mode::Short });
                let n = Instant::now();
                t.toggle(n);
                assert_eq!(t.tick(n + LEN, LEN, every), (Duration::ZERO, true))
            }
            assert_eq!(t.count, 0);
            assert_eq!(t.mode, Mode::Focus)
        }
    }
    #[test]
    fn suspended_clock() {
        let mut t = Timer::default();
        let n = Instant::now();
        t.toggle(n);
        t.account_suspend(Duration::from_secs(2), Duration::from_secs(55));
        assert_eq!(
            t.tick(n + Duration::from_secs(2), LEN, 4),
            (Duration::from_secs(55), false)
        );
    }
    #[test]
    fn uneven_frames() {
        let mut t = Timer::default();
        let n = Instant::now();
        t.toggle(n);
        let mut sum = Duration::ZERO;
        for ms in [19, 90, 1520, 1521, 24555, 59999, 60500] {
            sum += t.tick(n + Duration::from_millis(ms), LEN, 4).0;
        }
        assert_eq!(sum, LEN);
        assert_eq!(t.count, 1);
    }
    #[test]
    fn skip_reset() {
        let mut t = Timer::default();
        t.toggle(Instant::now());
        t.reset();
        assert!(!t.running());
        t.advance(false, 1);
        assert_eq!(t.count, 0);
        assert_eq!(t.mode, Mode::Short)
    }
}
