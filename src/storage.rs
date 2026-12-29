use crate::{
    timer::Mode,
    ui::{Data, Panel},
};
use chrono::{Local, Timelike};
use std::{fs, path::PathBuf, time::Duration};
fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()))
        .join("Lumen")
        .join("state.json")
}
pub fn load() -> Panel {
    let mut p = Panel::default();
    if let Ok(bytes) = fs::read(path())
        && let Ok(mut d) = serde_json::from_slice::<Data>(&bytes)
    {
        d.every = d.every.clamp(1, 12);
        for m in &mut d.minutes {
            *m = (*m).clamp(1, 99)
        }
        p.timer.mode = d.mode;
        p.timer.count = d.count.min(if d.mode == Mode::Long {
            d.every
        } else {
            d.every - 1
        });
        p.data = d;
        p.timer.elapsed = p.data.elapsed.min(p.length() - Duration::from_millis(1));
    }
    rollover(&mut p, Duration::ZERO, Duration::ZERO);
    p
}
pub fn rollover(p: &mut Panel, credit: Duration, late: Duration) -> Duration {
    let now = Local::now();
    let day = now.date_naive().to_string();
    let since = Duration::new(now.num_seconds_from_midnight() as u64, now.nanosecond());
    if p.data.day != day {
        p.data.day = day;
        p.data.today = credit.min(since.saturating_sub(late));
    }
    Duration::from_secs(86400)
        .saturating_sub(since)
        .min(Duration::from_secs(3600))
}
pub fn save(p: &mut Panel) -> std::io::Result<()> {
    p.data.count = p.timer.count;
    p.data.mode = p.timer.mode;
    p.data.elapsed = p.timer.elapsed;
    let dest = path();
    fs::create_dir_all(dest.parent().unwrap())?;
    let temp = dest.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec_pretty(&p.data)?)?;
    fs::rename(temp, dest)
}
