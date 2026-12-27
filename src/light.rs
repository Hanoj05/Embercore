//! Licht: stellt alles, was OpenRGB kennt, auf eine feste Farbe. OpenRGB wird als Programm aufgerufen, ohne Shell.
//! Jedes Gerät bekommt „static“, wer das nicht kann, „direct“. In den Geräten gespeichert wird nichts, die letzten
//! Farben stehen in ~/.config/embercore/lights und werden nach dem Anmelden mit `embercore --light` neu gesetzt.

use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Der PC mit dem 3D-Modell. Welche Geräte er hat, steht nur auf ihm selbst, in ~/.config/embercore/model.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub board: String,
    pub ram: String,
    /// Anschluss und LED-Anzahl, zu viel schadet nicht
    zones: Vec<(String, u32)>,
}
const LIMIT: Duration = Duration::from_secs(90);

/// Name eines Geräts und seine Farbe, sechs Hex-Zeichen, 000000 ist aus
pub type Color = (String, String);

#[derive(Debug, PartialEq)]
pub enum Fault {
    Missing,
    /// Zwei Programme gleichzeitig am RGB-Chip vermeiden
    Running,
    Busy,
    BadColor,
    Failed(String),
}

/// Warum ein einzelnes Gerät seine Farbe nicht bekommen hat
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Miss {
    Gone,
    /// Kennt weder „static“ noch „direct“
    NoMode,
    NoLeds,
    NotStatic,
}

#[derive(Debug, Default, PartialEq)]
pub struct Done {
    pub set: Vec<String>,
    pub missed: Vec<(String, Miss)>,
}

/// Ein Gerät für die Oberfläche; gleichnamige, etwa mehrere RAM-Riegel, sind eins
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub kind: String,
    pub count: usize,
    pub usable: bool,
}

struct Device {
    /// Damit wird es angesprochen. Nach Namen sucht OpenRGB nur ungefähr und träfe auch ähnlich benannte Geräte.
    index: String,
    name: String,
    kind: String,
    zones: Vec<String>,
    leds: Vec<String>,
    modes: Vec<String>,
}

/// Ohne die Datei gibt es kein Modell, sondern die Liste
pub fn home() -> Option<Home> {
    #[cfg(feature = "pruefung")]
    if let Ok(scene) = std::env::var("EMBERCORE_PRUEFUNG") { return (scene != "knapp").then(example) }
    parse_home(&fs::read_to_string(gtk::glib::user_config_dir().join("embercore/model")).ok()?)
}

/// Erste Zeile Mainboard, zweite RAM, beide wie in OpenRGB, danach je Anschluss Name und LED-Anzahl
fn parse_home(text: &str) -> Option<Home> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let (board, ram) = (lines.next()?.into(), lines.next()?.into());
    let zones = lines.filter_map(|l| l.rsplit_once(' ')).filter_map(|(zone, leds)| Some((zone.trim().into(), leds.parse().ok()?))).collect();
    Some(Home { board, ram, zones })
}

/// Für die Prüfungen
#[cfg(any(test, feature = "pruefung"))]
pub fn example() -> Home {
    parse_home("Example Board X1\nExample Memory\nARGB1 30\nARGB2 24").unwrap()
}

/// Namen mit Leerzeichen stehen in der Liste in einfachen Anführungszeichen
fn words(line: &str) -> Vec<String> {
    let mut words = vec![];
    for (i, part) in line.split('\'').enumerate() {
        if i % 2 == 1 { words.push(part.to_string()) } else { words.extend(part.split_whitespace().map(str::to_string)) }
    }
    words
}

/// Zerlegt die Ausgabe von --list-devices
fn parse(list: &str) -> Vec<Device> {
    let mut devices: Vec<Device> = vec![];
    for line in list.lines() {
        if let Some((index, name)) = line.split_once(": ").filter(|(i, _)| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())) {
            devices.push(Device { index: index.into(), name: name.trim().into(), kind: String::new(), zones: vec![], leds: vec![], modes: vec![] });
        } else if let (Some(device), Some((key, value))) = (devices.last_mut(), line.trim_start().split_once(':')) {
            match key {
                "Type" => device.kind = value.trim().into(),
                "Modes" => device.modes = words(value),
                "Zones" => device.zones = words(value),
                "LEDs" => device.leds = words(value),
                _ => {}
            }
        }
    }
    devices
}

impl Device {
    /// „Static“ rechnet das Gerät selbst und bleibt auch ohne OpenRGB stehen, deshalb zuerst. Der aktive Modus steht in eckigen Klammern.
    fn mode(&self) -> Option<&'static str> {
        ["static", "direct"].into_iter().find(|wanted| self.modes.iter().any(|m| m.trim_matches(['[', ']']).eq_ignore_ascii_case(wanted)))
    }

    fn has_leds(&self, home: &Home) -> bool {
        home.zones.iter().all(|(zone, _)| self.leds.iter().any(|led| {
            led.strip_prefix(zone.as_str()).is_some_and(|rest| rest.trim_start_matches([',', ' ']).starts_with("LED"))
        }))
    }
}

/// Als AppImage in einem dieser Ordner (dort landet es mit ujust und Gear Lever), aus der Paketverwaltung oder als Flatpak
fn find(home: &Path) -> Option<PathBuf> {
    let files = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let mut found: Vec<PathBuf> = ["AppImages", "Applications"].iter().flat_map(|d| files(&home.join(d)))
        .flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] })
        .filter(|p| p.is_file() && p.file_name().is_some_and(|n| {
            let n = n.to_string_lossy().to_lowercase();
            n.contains("openrgb") && n.ends_with(".appimage")
        })).collect();
    found.sort();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let flatpak = [PathBuf::from("/var/lib/flatpak/exports/bin"), home.join(".local/share/flatpak/exports/bin")];
    found.pop().or_else(|| std::env::split_paths(&path).chain(flatpak)
        .flat_map(|d| [d.join("openrgb"), d.join("org.openrgb.OpenRGB")]).find(|p| p.is_file()))
}

fn running() -> bool {
    fs::read_dir("/proc").into_iter().flatten().flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("comm")).ok()).any(|name| name.trim().eq_ignore_ascii_case("openrgb"))
}

fn run(program: &Path, args: &[&str]) -> Result<String, Fault> {
    let failed = |text: String| Fault::Failed(text);
    let mut child = Command::new(program).arg("--noautoconnect").args(args)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
        .process_group(0) // ein AppImage startet weitere Prozesse, bei Zeitüberschreitung sollen alle enden
        .spawn().map_err(|e| failed(format!("OpenRGB does not start: {e}")))?;
    let mut pipe = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut out = vec![];
        if let Some(pipe) = &mut pipe { let _ = pipe.read_to_end(&mut out); }
        String::from_utf8_lossy(&out).into_owned()
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < LIMIT => std::thread::sleep(Duration::from_millis(50)),
            other => {
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                let _ = child.wait();
                return Err(failed(other.err().map_or("OpenRGB does not answer.".into(), |e| e.to_string())));
            }
        }
    };
    if !status.success() { return Err(failed(format!("OpenRGB reports an error ({status})."))) }
    reader.join().map_err(|_| failed("The output of OpenRGB cannot be read.".into()))
}

fn valid(color: &str) -> bool {
    color.len() == 6 && color.bytes().all(|b| b.is_ascii_hexdigit())
}

fn store() -> PathBuf {
    gtk::glib::user_config_dir().join("embercore/lights")
}

/// Zuletzt gesetzte Farben
pub fn saved() -> Vec<Color> {
    load(&store())
}

/// Je Zeile Farbe und Gerät: `FF0000 Example Memory`
fn load(store: &Path) -> Vec<Color> {
    fs::read_to_string(store).unwrap_or_default().lines().filter_map(|line| line.split_once(' '))
        .filter(|(color, name)| valid(color) && !name.is_empty()).map(|(color, name)| (name.into(), color.into())).collect()
}

/// Fragt OpenRGB, was sich beleuchten lässt. Ändert nichts, dauert aber einige Sekunden.
pub fn look() -> Result<Vec<Found>, Fault> {
    look_with(find(&gtk::glib::home_dir()))
}

fn look_with(program: Option<PathBuf>) -> Result<Vec<Found>, Fault> {
    let program = program.ok_or(Fault::Missing)?;
    if running() { return Err(Fault::Running) }
    let mut all: Vec<Found> = vec![];
    for device in parse(&run(&program, &["--list-devices"])?) {
        match all.iter_mut().find(|f| f.name == device.name) {
            Some(same) => same.count += 1,
            None => all.push(Found { usable: device.mode().is_some(), name: device.name, kind: device.kind, count: 1 }),
        }
    }
    Ok(all)
}

/// Für den Autostart: setzt die gemerkten Farben, und zwar zweimal. Am 27.12.2026 blieb es kurz nach dem Einschalten
/// beim ersten Mal dunkel, obwohl das Board Erfolg meldete; dasselbe Sekunden später wirkte.
pub fn restore() -> Result<(), Fault> {
    restore_once()?;
    if saved().is_empty() { return Ok(()) }
    std::thread::sleep(Duration::from_secs(10));
    restore_once()
}

/// Kurz nach dem Anmelden ist die Hardware vielleicht noch nicht bereit, deshalb bis zu drei Versuche
fn restore_once() -> Result<(), Fault> {
    let mut left = saved();
    let mut tries = 0;
    while !left.is_empty() {
        let fault = match apply(&left) {
            Ok(done) => {
                eprintln!("Lights set: {}", done.set.join(", "));
                left.retain(|(name, _)| done.missed.iter().any(|(m, _)| m == name));
                Fault::Failed(format!("{:?}", done.missed))
            }
            // Dann ist jemand anderes dran oder Warten hilft nicht
            Err(fault @ (Fault::Missing | Fault::Running | Fault::Busy)) => return Err(fault),
            Err(fault) => fault,
        };
        if left.is_empty() { break }
        tries += 1;
        if tries == 3 { return Err(fault) }
        std::thread::sleep(Duration::from_secs(10));
    }
    Ok(())
}

/// Setzt diese Geräte, alle anderen bleiben, wie sie sind. Dauert einige Sekunden, also nie im Fensterthread aufrufen.
pub fn apply(wanted: &[Color]) -> Result<Done, Fault> {
    apply_and_save(wanted, find(&gtk::glib::home_dir()), home().as_ref(), &store())
}

fn apply_and_save(wanted: &[Color], program: Option<PathBuf>, home: Option<&Home>, store: &Path) -> Result<Done, Fault> {
    let failed = |e: std::io::Error| Fault::Failed(format!("Cannot write {}: {e}", store.display()));
    if let Some(folder) = store.parent() { fs::create_dir_all(folder).map_err(failed)? }
    // Die Sperre gilt auch zwischen Fenster und Autostart
    let lock = fs::OpenOptions::new().create(true).append(true).open(store).map_err(failed)?;
    if lock.try_lock().is_err() { return Err(Fault::Busy) }
    let done = apply_with(wanted, program, home)?;
    let mut colors = load(store);
    for (name, color) in wanted.iter().filter(|(name, _)| done.set.contains(name)) {
        match colors.iter_mut().find(|c| c.0 == *name) {
            Some(old) => old.1 = color.clone(),
            None => colors.push((name.clone(), color.clone())),
        }
    }
    fs::write(store, colors.iter().map(|(name, color)| format!("{color} {name}\n")).collect::<String>()).map_err(failed)?;
    Ok(done)
}

fn apply_with(wanted: &[Color], program: Option<PathBuf>, home: Option<&Home>) -> Result<Done, Fault> {
    if wanted.iter().any(|(_, color)| !valid(color)) { return Err(Fault::BadColor) }
    let program = program.ok_or(Fault::Missing)?;
    if running() { return Err(Fault::Running) }

    let devices = parse(&run(&program, &["--list-devices"])?);
    let mut done = Done::default();
    let mut args: Vec<&str> = vec![];
    for (name, color) in wanted {
        let same: Vec<&Device> = devices.iter().filter(|d| d.name == *name).collect();
        let Some(first) = same.first() else { done.missed.push((name.clone(), Miss::Gone)); continue };
        let Some(mode) = first.mode() else { done.missed.push((name.clone(), Miss::NoMode)); continue };
        if let Some(home) = home.filter(|h| h.board == *name && !first.has_leds(h)) {
            // Ohne LED-Anzahl bleiben die Anschlüsse dunkel. OpenRGB merkt sie sich in seinen eigenen Einstellungen.
            let sizes: Option<Vec<_>> = home.zones.iter()
                .map(|(zone, leds)| Some((first.zones.iter().position(|z| z == zone)?.to_string(), leds.to_string()))).collect();
            let Some(sizes) = sizes else { done.missed.push((name.clone(), Miss::NoLeds)); continue };
            let mut args = vec!["--device", &first.index];
            for (zone, leds) in &sizes { args.extend(["--zone", zone, "--size", leds]) }
            args.extend(["--mode", mode, "--color", color]);
            run(&program, &args)?;
        }
        for device in same {
            args.extend(["--device", &device.index, "--mode", mode]);
            if mode == "static" { args.extend(["--brightness", "100"]) }
            args.extend(["--color", color]);
        }
        done.set.push(name.clone());
    }
    if args.is_empty() { return Ok(done) }
    run(&program, &args)?;

    // Nur bei diesem Board ist sicher, dass es seinen Modus ehrlich zurückmeldet
    if let Some(home) = home && let Some(at) = done.set.iter().position(|name| *name == home.board) {
        let after = parse(&run(&program, &["--list-devices"])?);
        let miss = match after.iter().find(|d| d.name == home.board) {
            None => Some(Miss::Gone),
            Some(d) if !d.has_leds(home) => Some(Miss::NoLeds),
            Some(d) if !d.modes.iter().any(|m| m == "[Static]") => Some(Miss::NotStatic),
            Some(_) => None,
        };
        if let Some(miss) = miss { done.missed.push((done.set.remove(at), miss)) }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const BOARD: &str = "Example Board X1";
    const RAM: &str = "Example Memory";

    /// Gekürzte echte Ausgabe, dazu Geräte, wie andere sie haben
    fn list(leds: bool, mode: &str) -> String {
        let leds = if leds { "RGB1 'ARGB1 LED 1' 'ARGB1 LED 2' 'ARGB2 LED 1'" } else { "RGB1" };
        let ram = "Example Memory\n  Type:           DRAM\n  Location:       I2C: /dev/i2c-4, address 0x59\n  \
            Modes: [Direct]\n  Zones: 'Memory Zone'\n";
        format!("0: {ram}\n1: {ram}\n2: {BOARD}\n  Type:           Motherboard\n  Modes: Direct {mode} 'Double flashing'\n  \
            Zones: RGB1 'With spaces' ARGB1 ARGB2 ONBOARD\n  LEDs: {leds}\n\n3: 8 Key Pad\n  Type:           Keypad\n  \
            Modes: ['Color pulse'] Direct Static\n\n4: Lamp\n  Type:           LED Strip\n  Modes: [Breathing] 'Not static'\n")
    }

    fn colors(list: &[(&str, &str)]) -> Vec<Color> {
        list.iter().map(|(name, color)| (name.to_string(), color.to_string())).collect()
    }

    #[test]
    fn reads_devices() {
        let all = parse(&list(true, "[Static]"));
        assert_eq!(all.iter().map(|d| (d.index.as_str(), d.kind.as_str(), d.mode())).collect::<Vec<_>>(),
            [("0", "DRAM", Some("direct")), ("1", "DRAM", Some("direct")), ("2", "Motherboard", Some("static")), ("3", "Keypad", Some("static")), ("4", "LED Strip", None)]);
        assert_eq!((all[2].name.as_str(), all[2].zones.iter().position(|z| z == "ARGB1")), (BOARD, Some(2)));
        assert!(all[2].has_leds(&example()) && !parse(&list(false, "Static"))[2].has_leds(&example()));
        assert!(parse("").is_empty() && parse("  Modes: Direct\nrubbish\n: x\n").is_empty());
    }

    #[test]
    fn reads_model_file() {
        assert_eq!(parse_home("\n Board \nMemory\n\nMy header 12\nrubbish\nA x\n"),
            Some(Home { board: "Board".into(), ram: "Memory".into(), zones: vec![("My header".into(), 12)] }));
        assert_eq!((parse_home(""), parse_home("Board\n")), (None, None));
    }

    /// Ein falsches OpenRGB, das seine Argumente mitschreibt
    #[test]
    fn talks_to_openrgb() {
        let home = std::env::temp_dir().join(format!("embercore-licht-{}", std::process::id()));
        let folder = home.join("AppImages");
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("OpenRGB-1.0.AppImage");
        let install = |text: &str, code: u8| {
            fs::write(folder.join("liste"), text).unwrap();
            fs::write(&program, format!("#!/bin/sh\ncd '{}'\nfor a in \"$@\"; do printf '%s|' \"$a\" >> aufrufe; done; echo >> aufrufe\n\
                case \"$2\" in --list-devices) cat liste;; *) exit {code};; esac\n", folder.display())).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            let _ = fs::remove_file(folder.join("aufrufe"));
        };
        let calls = || fs::read_to_string(folder.join("aufrufe")).unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
        let set = |wanted: &[(&str, &str)]| apply_with(&colors(wanted), find(&home), Some(&example()));
        let done = |set: &[&str], missed: &[(&str, Miss)]| Ok(Done { set: set.iter().map(|s| s.to_string()).collect(),
            missed: missed.iter().map(|(name, miss)| (name.to_string(), *miss)).collect() });

        install(&list(true, "[Static]"), 0);
        assert_eq!(find(&home).as_deref(), Some(program.as_path()));
        for bad in ["", "0000F", "0000FFF", "#0000FF", "GG0000", "00 0FF", "ä0000"] { assert_eq!(set(&[(RAM, "00FF00"), (BOARD, bad)]), Err(Fault::BadColor)) }
        assert!(calls().is_empty());
        let found = look_with(find(&home)).unwrap();
        assert_eq!(found.iter().map(|f| (f.name.as_str(), f.count, f.usable)).collect::<Vec<_>>(),
            [(RAM, 2, true), (BOARD, 1, true), ("8 Key Pad", 1, true), ("Lamp", 1, false)]);
        assert_eq!(calls(), ["--noautoconnect|--list-devices|"], "Suchen ändert nichts");

        install(&list(true, "[Static]"), 0);
        assert_eq!(set(&[(BOARD, "0000ff")]), done(&[BOARD], &[]));
        assert_eq!(calls(), ["--noautoconnect|--list-devices|", "--noautoconnect|--device|2|--mode|static|--brightness|100|--color|0000ff|",
            "--noautoconnect|--list-devices|"]);
        install(&list(true, "[Static]"), 0);
        assert_eq!(set(&[(BOARD, "0000FF"), (RAM, "FF0000")]), done(&[BOARD, RAM], &[]));
        assert_eq!(calls()[1], "--noautoconnect|--device|2|--mode|static|--brightness|100|--color|0000FF|\
            --device|0|--mode|direct|--color|FF0000|--device|1|--mode|direct|--color|FF0000|", "beide Riegel");

        // Fremde Geräte; was fehlt oder nichts kann, hält die anderen nicht auf
        install(&list(true, "[Static]"), 0);
        assert_eq!(set(&[("Mouse", "00FF00"), ("8 Key Pad", "00FF00"), ("Lamp", "00FF00")]),
            done(&["8 Key Pad"], &[("Mouse", Miss::Gone), ("Lamp", Miss::NoMode)]));
        assert_eq!(calls()[1..], ["--noautoconnect|--device|3|--mode|static|--brightness|100|--color|00FF00|"]);
        install(&list(true, "[Static]"), 0);
        assert_eq!(set(&[("Key", "00FF00")]), done(&[], &[("Key", Miss::Gone)]), "nur der ganze Name zählt");
        assert_eq!(calls().len(), 1, "dann wird nichts gesetzt");

        // Gemerkt wird nur, was wirklich gesetzt wurde
        let store = home.join("embercore/lights");
        let save = |wanted: &[(&str, &str)]| apply_and_save(&colors(wanted), find(&home), Some(&example()), &store);
        save(&[("Mouse", "00FF00")]).unwrap();
        assert_eq!(load(&store), []);
        save(&[(RAM, "00FF00")]).unwrap();
        save(&[(BOARD, "0000FF"), (RAM, "00FF11")]).unwrap();
        assert_eq!(load(&store), colors(&[(RAM, "00FF11"), (BOARD, "0000FF")]));
        install(&list(true, "[Direct]"), 0);
        assert_eq!(save(&[(BOARD, "FF0000"), (RAM, "FF0000")]), done(&[RAM], &[(BOARD, Miss::NotStatic)]).map_err(|_: Fault| unreachable!()));
        assert_eq!(load(&store), colors(&[(RAM, "FF0000"), (BOARD, "0000FF")]));
        let other = fs::File::open(&store).unwrap();
        other.lock().unwrap();
        assert_eq!(save(&[(BOARD, "FF0000")]), Err(Fault::Busy));
        fs::write(&store, "9A2A00\nFF00 --size\nFF0000 \n0000FF Lamp\n").unwrap();
        assert_eq!(load(&store), colors(&[("Lamp", "0000FF")]), "kaputte Zeilen");

        install(&list(false, "[Static]"), 0);
        assert_eq!(set(&[(BOARD, "FF0000")]), done(&[], &[(BOARD, Miss::NoLeds)]));
        assert!(calls()[1].contains("--device|2|--zone|2|--size|30|--zone|3|--size|24|--mode|static|--color|FF0000|"));
        install(&list(true, "[Static]"), 3);
        assert!(matches!(set(&[(BOARD, "FF0000")]), Err(Fault::Failed(_))));
        assert_eq!(apply_with(&colors(&[(BOARD, "FF0000")]), None, None), Err(Fault::Missing));
        install(&list(false, "Static"), 0);
        assert_eq!(apply_with(&colors(&[(BOARD, "FF0000")]), find(&home), None), done(&[BOARD], &[]), "ohne Modell wie jedes andere Gerät");
        assert_eq!(calls().len(), 2);
        fs::remove_dir_all(&home).unwrap();
    }
}
