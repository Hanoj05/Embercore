//! Die fünf Messgrößen und wie sie in Worten und Zahlen aussehen.

use crate::sample::{Snap, Usage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metric { Cpu, Mem, Gpu, Disk, Net }

use Metric::*;

impl Metric {
    pub const ALL: [Metric; 5] = [Cpu, Mem, Gpu, Disk, Net];

    pub fn name(self) -> &'static str {
        match self { Cpu => "Processor", Mem => "Memory", Gpu => "Graphics", Disk => "Disks", Net => "Network" }
    }

    /// Netz gibt es ohne root nicht pro App, dort wird nach CPU sortiert
    pub fn of(self, u: &Usage) -> f64 {
        match self { Cpu | Net => u.cpu, Mem => u.mem, Gpu => u.gpu, Disk => u.disk }
    }

    pub fn total(self, s: &Snap) -> f64 {
        match self {
            Cpu => s.cpu,
            Mem => s.mem,
            Gpu => s.gpu.as_ref().map_or(0.0, |g| g.load),
            Disk => s.read + s.write,
            Net => s.down + s.up,
        }
    }

    pub fn text(self, v: f64) -> String {
        match self { Cpu | Gpu => percent(v), Mem => bytes(v), Disk | Net => format!("{}/s", bytes(v)) }
    }

    /// Obergrenze der Skala: beim Speicher immer der ganze, sonst die nächste runde Zahl über der Spitze
    pub fn scale(self, peak: f64, snap: &Snap) -> f64 {
        const MB: f64 = 1048576.0;
        match self {
            Mem => snap.mem_total.max(1.0),
            Cpu | Gpu => [10.0, 20.0, 40.0, 60.0, 80.0].into_iter().find(|s| peak * 1.1 <= *s).unwrap_or(100.0),
            Disk | Net => [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1024.0, 2048.0, 5120.0, 10240.0]
                .into_iter().map(|s| s * MB).find(|s| peak * 1.1 <= *s).unwrap_or(peak * 1.1),
        }
    }
}

/// Eine Nachkommastelle nur bei kleinen Zahlen
fn number(v: f64) -> String {
    if (0.05..9.95).contains(&v) { format!("{v:.1}") } else { format!("{v:.0}") }
}

pub fn percent(v: f64) -> String {
    format!("{}%", number(v))
}

pub fn bytes(v: f64) -> String {
    let (mut v, mut unit) = (v / 1024.0, 0);
    while v >= 1000.0 && unit < 3 { v /= 1024.0; unit += 1 }
    let unit = ["KB", "MB", "GB", "TB"][unit];
    if unit == "KB" { format!("{v:.0} KB") } else { format!("{} {unit}", number(v)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.04), "0%");
        assert_eq!(percent(4.26), "4.3%");
        assert_eq!(percent(9.97), "10%");
        assert_eq!(bytes(0.0), "0 KB");
        assert_eq!(bytes(1000.0 * 1024.0), "1.0 MB");
        assert_eq!(bytes(31.2 * 1073741824.0), "31 GB");
        assert_eq!(bytes(5e15), "4547 TB");
    }

    #[test]
    fn scales() {
        let s = Snap::default();
        assert_eq!(Cpu.scale(3.0, &s), 10.0);
        assert_eq!(Cpu.scale(24.0, &s), 40.0);
        assert_eq!(Cpu.scale(99.0, &s), 100.0);
        assert_eq!(Net.scale(0.0, &s), 1048576.0);
        assert!(Disk.scale(1e12, &s) > 1e12);
    }
}
