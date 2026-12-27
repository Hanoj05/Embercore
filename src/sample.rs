//! Messung: liest /proc, /sys und NVML und ordnet jeden Prozess einer App zu. Ohne Oberfläche.

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::enums::device::UsedGpuMemory;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Name und Symbol einer App. `guarded`: gehört zum System und lässt sich nicht als Ganzes beenden.
#[derive(Debug, PartialEq)]
pub struct Ident {
    pub name: String,
    pub icon: Option<String>,
    pub guarded: bool,
}

/// Installierte Apps: Kennung in Kleinbuchstaben oder „steam:<Nummer>“
pub type Catalog = HashMap<String, Arc<Ident>>;

/// CPU und Grafik in Prozent des ganzen Rechners, Speicher in Byte, Platte in Byte pro Sekunde
#[derive(Clone, Copy, Debug, Default)]
pub struct Usage {
    pub cpu: f64,
    pub mem: f64,
    pub gpu: f64,
    pub vram: f64,
    pub disk: f64,
}

impl Usage {
    pub fn add(&mut self, o: Usage) {
        self.cpu += o.cpu;
        self.mem += o.mem;
        self.gpu += o.gpu;
        self.vram += o.vram;
        self.disk += o.disk;
    }
}

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: i32,
    /// Startzeit; zusammen mit der PID eindeutig
    pub start: u64,
    pub name: Arc<str>,
    pub own: bool,
    pub stopped: bool,
    pub usage: Usage,
}

#[derive(Clone, Debug)]
pub struct App {
    pub ident: Arc<Ident>,
    pub usage: Usage,
    pub procs: Vec<Proc>,
}

#[derive(Clone, Debug, Default)]
pub struct Gpu {
    pub load: f64,
    pub temp: f64,
    pub vram: f64,
    pub vram_total: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Snap {
    pub cpu: f64,
    pub cores: Vec<f64>,
    pub cpu_temp: Option<f64>,
    pub throttled: bool,
    pub mem: f64,
    pub mem_total: f64,
    pub swap: f64,
    pub gpu: Option<Gpu>,
    pub read: f64,
    pub write: f64,
    pub down: f64,
    pub up: f64,
    /// Anteil der letzten 10 s, in denen alles auf Speicher bzw. etwas auf die Platte warten musste
    pub mem_wait: f64,
    pub io_wait: f64,
    pub apps: Vec<App>,
}

struct Known {
    start: u64,
    ident: Arc<Ident>,
    name: Arc<str>,
    own: bool,
    ticks: u64,
    mem: f64,
    io: u64,
    io_at: Instant,
    /// Kurz nach dem Start wechseln Prozesse oft noch die cgroup
    young: u8,
}

struct Shared {
    system: Arc<Ident>,
    services: Arc<Ident>,
    shell: Arc<Ident>,
    container: Arc<Ident>,
    kernel: Arc<Ident>,
}

pub struct Sampler {
    catalog: Catalog,
    shared: Shared,
    known: HashMap<i32, Known>,
    kernel_threads: HashSet<i32>,
    tick: u64,
    at: Instant,
    cores: Vec<(u64, u64)>,
    disks: Vec<String>,
    nics: Vec<String>,
    disk: (u64, u64),
    net: (u64, u64),
    temp: Option<PathBuf>,
    throttle: u64,
    nvml: Option<Nvml>,
    gpu_since: u64,
    uid: u32,
    page: f64,
}

/// Die kleinen Dateien eines Prozesses kommen immer in einem Stück
fn read_small<'a>(buf: &'a mut [u8], pid: i32, file: &str) -> Option<Cow<'a, str>> {
    let n = File::open(format!("/proc/{pid}/{file}")).ok()?.read(buf).ok()?;
    Some(String::from_utf8_lossy(&buf[..n]))
}

fn read_owned(pid: i32, file: &str) -> String {
    read_small(&mut [0; 4096], pid, file).map(Cow::into_owned).unwrap_or_default()
}

struct Stat<'a> {
    comm: &'a str,
    state: char,
    parent: i32,
    kernel: bool,
    ticks: u64,
    start: u64,
}

/// Der Name darf Leerzeichen und Klammern enthalten, deshalb zählt die letzte Klammer
fn parse_stat(text: &str) -> Option<Stat<'_>> {
    let (open, close) = (text.find('(')?, text.rfind(')')?);
    let f: Vec<&str> = text.get(close + 2..)?.split_ascii_whitespace().collect();
    let num = |i: usize| f.get(i)?.parse::<u64>().ok();
    Some(Stat {
        comm: text.get(open + 1..close)?,
        state: f.first()?.chars().next()?,
        parent: f.get(1)?.parse().ok()?,
        kernel: num(6)? & 0x0020_0000 != 0, // PF_KTHREAD
        ticks: num(11)? + num(12)?,
        start: num(19)?,
    })
}

/// Startzeit eines laufenden Prozesses, um eine wiederverwendete PID zu erkennen
pub fn start_of(pid: i32) -> Option<u64> {
    parse_stat(&read_owned(pid, "stat")).map(|s| s.start)
}

/// systemd schreibt Sonderzeichen in Unit-Namen als \x2d
fn unescape(text: &str) -> String {
    let mut parts = text.split("\\x");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        match part.get(..2).and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => { out.push(byte as char); out.push_str(&part[2..]) }
            None => { out.push_str("\\x"); out.push_str(part) }
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Place {
    /// Mögliche App-Kennungen, die genaueste zuerst
    App(Vec<String>),
    Service(Vec<String>),
    Shell,
    Session,
    System,
    Container,
    Loose,
}

fn place(cgroup: &str) -> Place {
    let path = cgroup.trim().trim_start_matches("0::");
    let parts: Vec<&str> = path.split('/').collect();
    if ["/libpod-", "/docker-", "/machine.slice"].iter().any(|p| path.contains(p)) { return Place::Container }
    if let Some(i) = parts.iter().position(|p| *p == "app.slice") {
        let Some(unit) = parts.get(i + 1) else { return Place::Loose };
        let (body, kind) = unit.rsplit_once('.').unwrap_or((unit, ""));
        let body = body.split('@').next().unwrap_or(body);
        // „app-flatpak-com.brave.Browser-3089957561“: hinten eine Nummer, vorn beliebig viele Vorsätze
        let body = match body.rsplit_once('-') {
            Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
            _ => body,
        };
        let mut ids = vec![unescape(body).to_lowercase()];
        ids.extend(body.match_indices('-').map(|(at, _)| unescape(&body[at + 1..]).to_lowercase()));
        return if kind == "service" { Place::Service(ids) } else { Place::App(ids) };
    }
    if path.contains("/session.slice/org.gnome.Shell") { return Place::Shell }
    if path.contains("/user@") { return Place::Session }
    if path.starts_with("/user.slice") { return Place::Loose }
    Place::System
}

/// Der Kernel kürzt Namen auf 15 Zeichen, der volle steht in der Befehlszeile
fn full_name<'a>(comm: &'a str, cmdline: &'a str) -> &'a str {
    let program = cmdline.split('\0').next().unwrap_or_default().rsplit(['/', '\\']).next().unwrap_or_default();
    if comm.len() >= 15 && program.starts_with(comm) { program } else { comm }
}

fn short_name(comm: &str, cmdline: &str) -> String {
    let name = full_name(comm, cmdline);
    match cmdline.split(['\0', ' ']).find_map(|a| a.strip_prefix("--type=")) {
        Some(kind) => format!("{name} ({kind})"),
        None => name.to_string(),
    }
}

/// Steam startet jedes Spiel über „reaper SteamLaunch AppId=123 … steamapps/common/<Ordner>/…“.
/// Proton und die Laufzeitumgebung liegen auch dort, das Spiel steht als Letztes.
fn steam_game(cmdline: &str) -> Option<(String, String)> {
    let mut args = cmdline.split('\0');
    args.find(|a| *a == "SteamLaunch")?;
    let id = args.find_map(|a| a.strip_prefix("AppId="))?;
    let folder = cmdline.rsplit_once("steamapps/common/").and_then(|(_, rest)| rest.split(['/', '\0']).next());
    Some((id.to_string(), folder.map_or_else(|| format!("Steam game {id}"), str::to_string)))
}

/// Echte Geräte, also ohne zram, loop, VPN und Brücken
fn devices(folder: &str) -> Vec<String> {
    fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| e.path().join("device").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

fn cpu_temp_file() -> Option<PathBuf> {
    fs::read_dir("/sys/class/hwmon").ok()?.flatten().map(|e| e.path()).find_map(|dir| {
        let name = fs::read_to_string(dir.join("name")).ok()?;
        ["coretemp", "k10temp", "zenpower"].contains(&name.trim()).then(|| dir.join("temp1_input")).filter(|f| f.exists())
    })
}

fn read_num(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn pressure(kind: &str, line: &str) -> f64 {
    let text = fs::read_to_string(format!("/proc/pressure/{kind}")).unwrap_or_default();
    text.lines().find(|l| l.starts_with(line))
        .and_then(|l| l.split("avg10=").nth(1)?.split(' ').next()?.parse().ok()).unwrap_or(0.0)
}

const THROTTLE: &str = "/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count";

impl Sampler {
    /// Misst schon einmal, damit der nächste Aufruf von `sample` Unterschiede liefert.
    pub fn new(catalog: Catalog) -> Self {
        let ident = |name: &str, icon: &str| Arc::new(Ident { name: name.into(), icon: Some(icon.into()), guarded: true });
        let mut this = Self {
            catalog,
            shared: Shared {
                system: ident("System", "computer-symbolic"),
                services: ident("Background services", "emblem-system-symbolic"),
                shell: ident("GNOME Shell", "view-app-grid-symbolic"),
                container: ident("Container", "package-x-generic-symbolic"),
                kernel: ident("Kernel and short-lived", "utilities-terminal-symbolic"),
            },
            known: HashMap::new(),
            kernel_threads: HashSet::new(),
            tick: 0,
            at: Instant::now(),
            cores: vec![],
            disks: vec![],
            nics: vec![],
            disk: (0, 0),
            net: (0, 0),
            temp: cpu_temp_file(),
            throttle: read_num(Path::new(THROTTLE)).unwrap_or(0),
            nvml: Nvml::builder().lib_path("libnvidia-ml.so.1".as_ref()).init().ok(),
            gpu_since: 0,
            uid: unsafe { libc::getuid() },
            page: unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as f64,
        };
        this.sample();
        this
    }

    pub fn sample(&mut self) -> Snap {
        let now = Instant::now();
        let secs = (now - self.at).as_secs_f64().max(0.001);
        self.at = now;
        if self.tick.is_multiple_of(60) {
            self.disks = devices("/sys/block");
            self.nics = devices("/sys/class/net");
            self.kernel_threads.clear();
        }
        let mut snap = Snap { mem_wait: pressure("memory", "full"), io_wait: pressure("io", "some"), ..Snap::default() };
        let ticks = self.cpu(&mut snap);
        self.memory(&mut snap);
        self.traffic(&mut snap, secs);
        let gpu = self.gpu(&mut snap);
        self.processes(&mut snap, ticks, &gpu, now);
        self.tick += 1;
        snap
    }

    /// Gibt die vergangenen Takte über alle Kerne zurück
    fn cpu(&mut self, snap: &mut Snap) -> f64 {
        let text = fs::read_to_string("/proc/stat").unwrap_or_default();
        let now: Vec<(u64, u64)> = text.lines().take_while(|l| l.starts_with("cpu")).map(|line| {
            let f: Vec<u64> = line.split_ascii_whitespace().skip(1).take(8).map(|v| v.parse().unwrap_or(0)).collect();
            let all = f.iter().sum::<u64>();
            (all - f.get(3).unwrap_or(&0) - f.get(4).unwrap_or(&0), all) // ohne Leerlauf und Warten auf die Platte
        }).collect();
        let mut passed = 1.0;
        if !now.is_empty() && now.len() == self.cores.len() {
            let mut load = now.iter().zip(&self.cores)
                .map(|(n, o)| 100.0 * n.0.saturating_sub(o.0) as f64 / n.1.saturating_sub(o.1).max(1) as f64);
            snap.cpu = load.next().unwrap_or(0.0);
            snap.cores = load.collect();
            passed = now[0].1.saturating_sub(self.cores[0].1).max(1) as f64;
        }
        self.cores = now;
        snap.cpu_temp = self.temp.as_deref().and_then(read_num).map(|t| t as f64 / 1000.0);
        let throttle = read_num(Path::new(THROTTLE)).unwrap_or(0);
        snap.throttled = throttle > self.throttle;
        self.throttle = throttle;
        passed
    }

    fn memory(&self, snap: &mut Snap) {
        let text = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let get = |key: &str| 1024.0 * text.lines()
            .find_map(|l| l.strip_prefix(key)?.split_ascii_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0);
        snap.mem_total = get("MemTotal:");
        snap.mem = snap.mem_total - get("MemAvailable:");
        snap.swap = get("SwapTotal:") - get("SwapFree:");
    }

    fn traffic(&mut self, snap: &mut Snap, secs: f64) {
        let sum = |file: &str, names: &[String], columns: (usize, usize)| {
            let text = fs::read_to_string(file).unwrap_or_default();
            text.lines().map(|l| l.replace(':', " ")).fold((0, 0), |total, line| {
                let f: Vec<&str> = line.split_ascii_whitespace().collect();
                let num = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                if !f.iter().take(3).any(|v| names.iter().any(|n| n == v)) { return total }
                (total.0 + num(columns.0), total.1 + num(columns.1))
            })
        };
        let disk = sum("/proc/diskstats", &self.disks, (5, 9));
        let net = sum("/proc/net/dev", &self.nics, (1, 9));
        if self.tick > 0 {
            let rate = |new: u64, old: u64, unit: f64| new.saturating_sub(old) as f64 * unit / secs;
            (snap.read, snap.write) = (rate(disk.0, self.disk.0, 512.0), rate(disk.1, self.disk.1, 512.0));
            (snap.down, snap.up) = (rate(net.0, self.net.0, 1.0), rate(net.1, self.net.1, 1.0));
        }
        (self.disk, self.net) = (disk, net);
    }

    /// Auslastung und Grafikspeicher je PID.
    /// shortcut: nur die erste NVIDIA-Karte; für AMD und Intel müsste man /proc/<pid>/fdinfo lesen
    fn gpu(&mut self, snap: &mut Snap) -> HashMap<i32, (f64, f64)> {
        let mut per = HashMap::<i32, (f64, f64)>::new();
        let Some(device) = self.nvml.as_ref().and_then(|n| n.device_by_index(0).ok()) else { return per };
        let Ok(memory) = device.memory_info() else { return per };
        snap.gpu = Some(Gpu {
            load: device.utilization_rates().map_or(0.0, |u| u.gpu as f64),
            temp: device.temperature(TemperatureSensor::Gpu).unwrap_or(0) as f64,
            vram: memory.used as f64,
            vram_total: memory.total as f64,
        });
        for p in [device.running_graphics_processes(), device.running_compute_processes()].into_iter().flatten().flatten() {
            if let UsedGpuMemory::Used(bytes) = p.used_gpu_memory {
                per.entry(p.pid as i32).or_default().1 = bytes as f64; // steht in beiden Listen gleich
            }
        }
        // Ohne neue Messwerte meldet NVML einen Fehler, das heißt: niemand hat gerechnet
        for s in device.process_utilization_stats(self.gpu_since).unwrap_or_default() {
            self.gpu_since = self.gpu_since.max(s.timestamp);
            per.entry(s.pid as i32).or_default().0 = (s.sm_util as f64).min(100.0);
        }
        per
    }

    fn identify(&self, pid: i32, stat: &Stat, cmdline: &str) -> Arc<Ident> {
        if let Some((id, folder)) = steam_game(cmdline) {
            return self.catalog.get(&format!("steam:{id}")).cloned().unwrap_or_else(|| {
                Arc::new(Ident { name: folder, icon: Some(format!("steam_icon_{id}")), guarded: false })
            });
        }
        // Alles, was ein Spiel startet, gehört zum Spiel
        if let Some(parent) = self.known.get(&stat.parent)
            && parent.ident.icon.as_ref().is_some_and(|i| i.starts_with("steam_icon_")) { return parent.ident.clone() }
        let name = full_name(stat.comm, cmdline);
        let find = |ids: &[String]| ids.iter().find_map(|id| self.catalog.get(id)).cloned();
        let loose = || find(&[name.to_lowercase()])
            .unwrap_or_else(|| Arc::new(Ident { name: name.to_string(), icon: None, guarded: false }));
        match place(&read_owned(pid, "cgroup")) {
            Place::App(ids) => find(&ids).unwrap_or_else(loose),
            Place::Service(ids) => find(&ids).unwrap_or_else(|| self.shared.services.clone()),
            Place::Shell => self.shared.shell.clone(),
            Place::Session => self.shared.services.clone(),
            Place::Container => self.shared.container.clone(),
            Place::System => self.shared.system.clone(),
            Place::Loose => loose(),
        }
    }

    fn processes(&mut self, snap: &mut Snap, ticks: f64, gpu: &HashMap<i32, (f64, f64)>, now: Instant) {
        let first = self.tick == 0;
        let mut buf = [0u8; 4096];
        let mut seen = HashSet::with_capacity(self.known.len() + 16);
        let mut apps: Vec<App> = vec![];
        let mut index = HashMap::<String, usize>::new();
        for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            if self.kernel_threads.contains(&pid) { continue }
            let Some(text) = read_small(&mut buf, pid, "stat") else { continue };
            let Some(stat) = parse_stat(&text) else { continue };
            if stat.kernel { self.kernel_threads.insert(pid); continue }

            let old = self.known.get(&pid).filter(|k| k.start == stat.start);
            let fresh = old.is_none();
            // Was seit der letzten Messung gestartet ist, zählt ganz
            let used = old.map_or(if first { 0 } else { stat.ticks }, |k| stat.ticks.saturating_sub(k.ticks));
            if old.is_none_or(|k| k.young > 0) {
                let cmdline = read_owned(pid, "cmdline");
                let ident = self.identify(pid, &stat, &cmdline);
                let name = short_name(stat.comm, &cmdline).into();
                match self.known.get_mut(&pid).filter(|k| k.start == stat.start) {
                    Some(k) => { k.ident = ident; k.name = name; k.young -= 1 }
                    None => {
                        let own = fs::metadata(format!("/proc/{pid}")).is_ok_and(|m| m.uid() == self.uid);
                        let young = if first { 0 } else { 5 };
                        self.known.insert(pid, Known {
                            start: stat.start, ident, name, own, ticks: 0, mem: 0.0, io: 0, io_at: now, young,
                        });
                    }
                }
            }
            let Some(k) = self.known.get_mut(&pid) else { continue };
            k.ticks = stat.ticks;
            seen.insert(pid);

            // Wer nicht gerechnet hat, hat auch kaum etwas belegt oder geschrieben: nur alle 10 Runden nachsehen
            let mut disk = 0.0;
            if fresh || used > 0 || (self.tick + pid as u64).is_multiple_of(10) {
                let mut small = [0u8; 512];
                if let Some(statm) = read_small(&mut small, pid, "statm") {
                    let mut pages = statm.split(' ').skip(1).map(|v| v.parse::<f64>().unwrap_or(0.0));
                    // ohne geteilte Seiten, sonst zählt Gemeinsames bei jedem Prozess neu
                    k.mem = (pages.next().unwrap_or(0.0) - pages.next().unwrap_or(0.0)).max(0.0) * self.page;
                }
                if k.own && let Some(io) = read_small(&mut small, pid, "io") {
                    let total = io.lines().filter(|l| l.starts_with("read_bytes:") || l.starts_with("write_bytes:"))
                        .filter_map(|l| l.split(' ').nth(1)?.parse::<u64>().ok()).sum::<u64>();
                    if !fresh { disk = total.saturating_sub(k.io) as f64 / (now - k.io_at).as_secs_f64().max(0.001) }
                    (k.io, k.io_at) = (total, now);
                }
            }
            let (load, vram) = gpu.get(&pid).copied().unwrap_or_default();
            let usage = Usage { cpu: 100.0 * used as f64 / ticks, mem: k.mem, gpu: load, vram, disk };
            let at = index.get(k.ident.name.as_str()).copied().unwrap_or_else(|| {
                index.insert(k.ident.name.clone(), apps.len());
                apps.push(App { ident: k.ident.clone(), usage: Usage::default(), procs: vec![] });
                apps.len() - 1
            });
            apps[at].usage.add(usage);
            apps[at].procs.push(Proc {
                pid, start: k.start, name: k.name.clone(), own: k.own, stopped: stat.state == 'T', usage,
            });
        }
        self.known.retain(|pid, _| seen.contains(pid));
        // Kernel-Threads und Prozesse, die zwischen zwei Messungen kamen und gingen
        let rest = (snap.cpu - apps.iter().map(|a| a.usage.cpu).sum::<f64>()).max(0.0);
        apps.push(App { ident: self.shared.kernel.clone(), usage: Usage { cpu: rest, ..Usage::default() }, procs: vec![] });
        snap.apps = apps;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_with_brackets_in_name() {
        let line = "42 (a) b (c) T 7 1 1 0 -1 4194304 1 2 3 4 50 25 0 0 20 0 3 0 9876 1 2";
        let s = parse_stat(line).unwrap();
        assert_eq!((s.comm, s.state, s.parent, s.kernel, s.ticks, s.start), ("a) b (c", 'T', 7, false, 75, 9876));
        assert!(parse_stat("42 (kaputt").is_none());
        assert!(parse_stat("42 (kaputt)").is_none());
    }

    #[test]
    fn cgroups() {
        let user = "0::/user.slice/user-1000.slice/user@1000.service";
        let has = |path: &str, id: &str| match place(&format!("{user}/{path}\n")) {
            Place::App(ids) | Place::Service(ids) => ids.iter().any(|i| i == id),
            _ => false,
        };
        assert!(has("app.slice/app-flatpak-com.brave.Browser-3089957561.scope", "com.brave.browser"));
        assert!(has(r"app.slice/app-gnome-claude\x2dcom.anthropic.Claude-11724.scope", "claude-com.anthropic.claude"));
        assert!(has("app.slice/dbus-:1.2-org.gnome.Nautilus@5.service", "org.gnome.nautilus"));
        assert!(has("app.slice/app-t3code.slice/app-t3code-agents.slice/x.scope", "t3code"));
        assert_eq!(place(&format!("{user}/session.slice/org.gnome.Shell@user.service")), Place::Shell);
        assert_eq!(place(&format!("{user}/session.slice/pipewire.service")), Place::Session);
        assert_eq!(place(&format!("{user}/user.slice/libpod-a79c.scope/container")), Place::Container);
        assert_eq!(place("0::/user.slice/user-1000.slice/session-2.scope"), Place::Loose);
        assert_eq!(place("0::/system.slice/udisks2.service"), Place::System);
    }

    #[test]
    fn names() {
        assert_eq!(short_name("brave", "/app/brave\0--type=renderer\0"), "brave (renderer)");
        assert_eq!(short_name("Cyberpunk2077.e", "Z:\\spiele\\Cyberpunk2077.exe\0"), "Cyberpunk2077.exe");
        assert_eq!(short_name("bash", ""), "bash");
    }

    #[test]
    fn steam() {
        let line = "/x/reaper\0SteamLaunch\0AppId=1091500\0--\0/s/steamapps/common/Proton 11/proton\0waitforexitandrun\0\
                    /s/steamapps/common/Cyberpunk 2077/bin/x.exe\0";
        assert_eq!(steam_game(line), Some(("1091500".into(), "Cyberpunk 2077".into())));
        assert_eq!(steam_game("/usr/bin/steam\0-silent\0"), None);
    }

    /// Misst den laufenden Rechner: ein rechnender Prozess muss mit seiner Last auftauchen
    #[test]
    fn finds_busy_process() {
        let mut sampler = Sampler::new(Catalog::new());
        let mut child = std::process::Command::new("sh").args(["-c", "while :; do :; done"]).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        let snap = sampler.sample();
        let found = snap.apps.iter().flat_map(|a| &a.procs).find(|p| p.pid == child.id() as i32).cloned();
        child.kill().unwrap();
        child.wait().unwrap();
        let found = found.expect("process not found");
        let one_core = 100.0 / snap.cores.len() as f64;
        assert!(found.usage.cpu > one_core * 0.4 && found.usage.cpu < one_core * 1.3, "{found:?}");
        assert!(found.own && snap.mem > 0.0 && snap.mem < snap.mem_total);
    }
}
