//! Beantwortet in einem Satz, was den Rechner gerade bremst.

use crate::metric::{bytes, percent};
use crate::sample::{App, Snap, Usage};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Level { #[default] Calm, Busy, Critical }

pub struct Verdict {
    pub level: Level,
    pub title: &'static str,
    pub detail: String,
}

fn top(snap: &Snap, of: impl Fn(&Usage) -> f64) -> Option<(&App, f64)> {
    snap.apps.iter().map(|a| (a, of(&a.usage))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, v)| *v > 0.0)
}

/// `recent`: die letzten Sekunden, neueste zuletzt. Gemittelt, damit eine einzelne Zacke nichts auslöst.
pub fn judge(recent: &[Rc<Snap>]) -> Verdict {
    let Some(now) = recent.last() else {
        return Verdict { level: Level::Calm, title: "One moment", detail: "Taking the first measurement.".into() };
    };
    let mean = |of: fn(&Snap) -> f64| recent.iter().map(|s| of(s)).sum::<f64>() / recent.len() as f64;
    let (cpu, load) = (mean(|s| s.cpu), mean(|s| s.gpu.as_ref().map_or(0.0, |g| g.load)));
    let say = |level, title, detail| Verdict { level, title, detail };
    let who = |of: fn(&Usage) -> f64, text: &dyn Fn(&str, f64) -> String| {
        top(now, of).map(|(app, v)| text(&app.ident.name, v)).unwrap_or_default()
    };
    let free = (now.mem_total - now.mem).max(0.0);

    if recent.iter().any(|s| s.throttled) {
        let temp = now.cpu_temp.map(|t| format!(" at {t:.0} °C")).unwrap_or_default();
        return say(Level::Critical, "The processor is too hot",
            format!("It slows itself down{temp}. {}", who(|u| u.cpu, &|n, _| format!("{n} uses it the most."))));
    }
    if now.mem_total > 0.0 && (free < now.mem_total * 0.07 || now.mem_wait > 10.0) {
        return say(Level::Critical, "Memory is running low", format!("{} left. {}", bytes(free),
            who(|u| u.mem, &|n, v| format!("{n} uses the most: {}.", bytes(v)))));
    }
    if let Some(g) = now.gpu.as_ref().filter(|g| g.vram > g.vram_total * 0.94) {
        return say(Level::Critical, "Graphics memory is almost full",
            format!("{} of {} used, games easily stutter now. {}", bytes(g.vram), bytes(g.vram_total),
                who(|u| u.vram, &|n, v| format!("{n} uses the most: {}.", bytes(v)))));
    }
    if cpu >= 85.0 {
        return say(Level::Busy, "The processor is maxed out",
            who(|u| u.cpu, &|n, v| format!("{n} uses the most: {}.", percent(v))));
    }
    if now.io_wait >= 25.0 {
        return say(Level::Busy, "The disk is slowing things down", format!("Programs wait for data {} of the time. {}", percent(now.io_wait),
            who(|u| u.disk, &|n, v| format!("{n} reads and writes the most: {}/s.", bytes(v)))));
    }
    if load >= 95.0 {
        return say(Level::Busy, "The graphics card is maxed out",
            format!("{}That is normal for games.", who(|u| u.gpu, &|n, v| format!("{n} uses {}. ", percent(v)))));
    }
    let detail = top(now, |u| u.cpu).filter(|(_, v)| *v >= 1.0)
        .map_or("No app needs much power right now.".into(),
            |(a, v)| format!("{} uses the most: {}.", a.ident.name, percent(v)));
    say(Level::Calm, if cpu < 40.0 { "All quiet" } else { "Busy, with room to spare" }, detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{Gpu, Ident};

    fn snap(change: impl Fn(&mut Snap)) -> Rc<Snap> {
        let app = |name: &str, cpu, mem| App {
            ident: Ident { name: name.into(), icon: None, guarded: false }.into(),
            usage: Usage { cpu, mem, ..Usage::default() }, procs: vec![],
        };
        let mut s = Snap { cpu: 5.0, mem: 8e9, mem_total: 32e9, apps: vec![app("A", 4.0, 1e9), app("B", 1.0, 6e9)], ..Snap::default() };
        change(&mut s);
        Rc::new(s)
    }

    #[test]
    fn verdicts() {
        let title = |s: Vec<Rc<Snap>>| judge(&s).title;
        assert_eq!(title(vec![]), "One moment");
        assert_eq!(title(vec![snap(|_| ())]), "All quiet");
        assert!(judge(&[snap(|_| ())]).detail.contains("A uses the most: 4.0%"));
        let memory = judge(&[snap(|s| s.mem = 31e9)]);
        assert!(memory.level == Level::Critical && memory.detail.contains("B uses the most"));
        assert_eq!(title(vec![snap(|s| s.cpu = 97.0)]), "The processor is maxed out");
        // Eine einzelne Zacke ist noch kein Problem
        assert_eq!(title(vec![snap(|_| ()), snap(|_| ()), snap(|s| s.cpu = 99.0)]), "All quiet");
        assert_eq!(title(vec![snap(|s| s.io_wait = 40.0)]), "The disk is slowing things down");
        assert_eq!(title(vec![snap(|s| (s.throttled, s.cpu) = (true, 99.0))]), "The processor is too hot");
        let gpu = |load, vram| Some(Gpu { load, vram, vram_total: 8e9, temp: 60.0 });
        assert_eq!(title(vec![snap(|s| s.gpu = gpu(99.0, 4e9))]), "The graphics card is maxed out");
        assert_eq!(title(vec![snap(|s| s.gpu = gpu(99.0, 7.9e9))]), "Graphics memory is almost full");
    }
}
