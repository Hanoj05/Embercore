//! Oberflächentest mit Beispieldaten und mit echter Messung, siehe `pruefen.sh`.

use crate::cooling::{Cooling, Fan, Trouble};
use crate::light::{Done, Fault, Found, Miss, example as example_home};
use crate::model::{Model, Part};
use crate::sample::{App, Gpu, Ident, Proc, Snap, Usage};
use crate::window::Ui;
use adw::prelude::*;
use gtk::{gdk, glib, graphene};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

const GB: f64 = 1073741824.0;

/// Gleichmäßiges Auf und Ab ohne Zufall, damit jedes Bild gleich aussieht
fn wave(t: f64, seed: f64) -> f64 {
    let s = |f: f64, p: f64| (t * f + seed * p).sin();
    let slow = 0.5 + 0.28 * s(0.031, 1.7) + 0.18 * s(0.083, 4.1);
    (slow + 0.09 * s(0.23, 2.3) + 0.05 * s(0.61, 5.9) + 0.03 * s(1.7, 3.3)).max(0.03)
}

fn example(scene: &str, t: usize) -> Snap {
    let time = t as f64;
    // Name, Symbol, CPU, Speicher in GB, Grafik, Platte in MB/s, Prozesse
    type Wish = (&'static str, &'static str, f64, f64, f64, f64, usize);
    let quiet: &[Wish] = &[
        ("Zen Browser", "app.zen_browser.zen", 9.0, 3.4, 9.0, 0.6, 22), ("Blender", "org.blender.Blender", 5.0, 2.1, 4.0, 0.1, 1),
        ("Discord", "com.discordapp.Discord", 3.0, 0.9, 2.0, 0.1, 9), ("OBS Studio", "com.obsproject.Studio", 4.0, 0.7, 6.0, 3.0, 4),
        ("Files", "org.gnome.Nautilus", 1.0, 0.2, 0.5, 0.3, 2), ("Text Editor", "org.gnome.TextEditor", 0.4, 0.1, 0.1, 0.0, 1),
    ];
    let game: &[Wish] = &[
        ("Neon Harbor", "applications-games", 46.0, 11.5, 88.0, 60.0, 14), ("OBS Studio", "com.obsproject.Studio", 10.0, 0.9, 7.0, 9.0, 4),
        ("Zen Browser", "app.zen_browser.zen", 8.0, 3.4, 1.0, 0.6, 22), ("Discord", "com.discordapp.Discord", 5.0, 0.9, 1.0, 0.1, 9),
        ("Steam", "steam", 3.0, 0.8, 0.5, 14.0, 11), ("Files", "org.gnome.Nautilus", 0.3, 0.2, 0.1, 0.0, 2),
    ];
    let system: &[Wish] = &[
        ("GNOME Shell", "view-app-grid-symbolic", 2.4, 0.5, 3.0, 0.0, 5), ("System", "computer-symbolic", 1.5, 0.8, 0.0, 0.8, 48),
        ("Background services", "emblem-system-symbolic", 0.8, 0.6, 0.0, 0.1, 61),
    ];
    let (list, more) = match scene { "spiel" => (game, 0.0), "knapp" => (game, 9.0), _ => (quiet, 0.0) };
    let mut next = 2000;
    let apps: Vec<App> = list.iter().chain(system).enumerate().map(|(i, (name, icon, cpu, mem, gpu, disk, count))| {
        let w = wave(time, i as f64 + 1.0);
        let mem = mem + if i == 2 { more * time / 300.0 } else { 0.0 };
        let shares: Vec<f64> = (0..*count).map(|n| 0.55f64.powi(n as i32)).collect();
        let sum: f64 = shares.iter().sum();
        let mut app = App { ident: Arc::new(Ident { name: name.to_string(), icon: Some(icon.to_string()), guarded: icon.ends_with("-symbolic") }),
            usage: Usage::default(), procs: vec![] };
        for (n, share) in shares.iter().map(|s| s / sum).enumerate() {
            next += 7;
            let usage = Usage { cpu: cpu * w * 1.6 * share, mem: mem * GB * share * (0.96 + 0.04 * w), gpu: (gpu * (0.8 + 0.4 * w) * share).min(97.0),
                vram: gpu * 0.05 * GB * share, disk: disk * 1048576.0 * (w * 2.0 - 0.7).max(0.0) * share };
            app.usage.add(usage);
            app.procs.push(Proc { pid: next, start: 1, name: if n == 0 { *name } else { "helper (renderer)" }.into(), own: !app.ident.guarded, stopped: false, usage });
        }
        app
    }).collect();
    let sum = |of: fn(&Usage) -> f64| apps.iter().map(|a| of(&a.usage)).sum::<f64>();
    let cpu = (sum(|u| u.cpu) * 1.04).min(100.0);
    let disk = sum(|u| u.disk);
    Snap {
        cpu, cores: (0..20).map(|i| (cpu * (0.4 + 1.2 * wave(time, i as f64 + 30.0))).min(100.0)).collect(),
        cpu_temp: Some(44.0 + cpu * 0.4), mem: sum(|u| u.mem) + 2.1 * GB, mem_total: 31.2 * GB, swap: 1.4 * GB,
        gpu: Some(Gpu { load: (sum(|u| u.gpu) + 1.0).min(99.0), temp: 66.0, vram: 1.2 * GB + sum(|u| u.vram), vram_total: 8.0 * GB }),
        read: disk * 0.7, write: disk * 0.3, down: 3e6 * wave(time, 50.0), up: 6e5 * wave(time, 60.0), apps, ..Snap::default()
    }
}

async fn wait(ms: u64) {
    glib::timeout_future(Duration::from_millis(ms)).await;
}

fn check(label: &str, ok: bool, found: impl std::fmt::Debug) {
    if ok { println!("OK   {label}") } else { println!("FAIL {label}: {found:?}") }
}

async fn picture(ui: &Ui, name: &str) {
    wait(500).await;
    let folder = std::env::var("EMBERCORE_BILDER").expect("EMBERCORE_BILDER");
    let (w, h) = (ui.window.width(), ui.window.height());
    // Kurz nach einer Größenänderung ist das Fenster manchmal noch nicht gezeichnet
    let mut node = None;
    for _ in 0..20 {
        let snapshot = gtk::Snapshot::new();
        gtk::WidgetPaintable::new(Some(&ui.window)).snapshot(snapshot.upcast_ref::<gdk::Snapshot>(), w as f64, h as f64);
        node = snapshot.to_node();
        if node.is_some() { break }
        wait(100).await;
    }
    let node = node.expect("leeres Bild");
    let area = graphene::Rect::new(0.0, 0.0, w as f32, h as f32);
    let texture = ui.window.renderer().expect("kein Renderer").render_texture(&node, Some(&area));
    texture.save_to_png(format!("{folder}/{name}.png")).expect("Bild speichern");
}

pub fn start(ui: &Rc<Ui>) -> bool {
    let Ok(scene) = std::env::var("EMBERCORE_PRUEFUNG") else { return false };
    let ui = ui.clone();
    let real = scene == "echt";
    glib::spawn_future_local(async move {
        if real { live(&ui).await } else { examples(&ui, &scene).await }
        println!("FERTIG");
        std::process::exit(0);
    });
    !real // die echte Prüfung braucht die laufende Messung
}

async fn examples(ui: &Rc<Ui>, scene: &str) {
    for t in 0..300 { ui.push(example(scene, t)) }
    picture(ui, &format!("{scene}-1-prozessor")).await;
    for (i, name) in ["speicher", "grafik", "platten", "netz"].iter().enumerate() {
        ui.choose(i + 1);
        picture(ui, &format!("{scene}-{}-{name}", i + 2)).await;
    }
    ui.choose(0);
    ui.pin_age(142);
    check("Zurückspulen zeigt den Rückweg", ui.headline().1, ui.headline());
    let area = ui.chart.area.compute_bounds(&ui.window).expect("Verlauf hat keinen Platz");
    let under = ui.window.pick((area.x() + area.width() / 2.0).into(), (area.y() + 20.0).into(), gtk::PickFlags::DEFAULT);
    check("Die Maus erreicht den Verlauf", under.as_ref().is_some_and(|w| w == ui.chart.area.upcast_ref::<gtk::Widget>()), &under);
    let ages = [0.0, 0.5, 0.999].map(|x| ui.age_at(x));
    check("Links ist alt, rechts ist jetzt", ages[0] >= 297 && (145..155).contains(&ages[1]) && ages[2] == 0, ages);
    ui.table.toggle("Zen Browser");
    picture(ui, &format!("{scene}-6-zurueck")).await;
    for t in 300..310 { ui.push(example(scene, t)) }
    check("Der Moment bleibt beim Weiterlaufen", ui.headline().1, ui.headline());
    ui.search.set_text("gibtsnicht");
    picture(ui, &format!("{scene}-7-suche")).await;
    ui.search.set_text("");
    ui.table.ask("Zen Browser", None);
    picture(ui, &format!("{scene}-10-frage")).await;
    if let Some(dialog) = ui.window.visible_dialog() { dialog.force_close() }
    ui.window.set_default_size(960, 740);
    picture(ui, &format!("{scene}-9-schmal")).await;
    let fan = |name: &str, rpm, duty| Fan { name: name.into(), rpm: Some(rpm), duty: Some(duty), alarm: false };
    let mut cooling = Cooling { cpu: Some(71.0), gpu: Some(66.0), gpu_fans: vec![fan("Fan 1", 1480, 46.0), fan("Fan 2", 0, 0.0)],
        fans: vec![fan("Radiator", 922, 33.0), fan("Pump", 3092, 75.0), fan("Front", 1023, 40.0)] };
    ui.window.set_default_size(1200, 860);
    ui.open_page("kuehlung");
    ui.show_cooling(&Ok(cooling.clone()));
    picture(ui, &format!("{scene}-11-kuehlung")).await;
    (cooling.fans[1].rpm, cooling.fans[1].alarm) = (Some(0), true);
    ui.show_cooling(&Ok(cooling));
    picture(ui, &format!("{scene}-12-pumpe-steht")).await;
    for (i, trouble) in [Trouble::Unreachable, Trouble::NoToken, Trouble::OpenToken, Trouble::Refused, Trouble::Strange("Answer 500 to /status".into())].into_iter().enumerate() {
        ui.show_cooling(&Err(trouble));
        if i < 2 { picture(ui, &format!("{scene}-13-hinweis-{i}")).await }
    }
    // Hier wird nie „Anwenden“ gedrückt, das träfe die echte Beleuchtung
    ui.open_page("licht");
    picture(ui, &format!("{scene}-14-licht")).await;
    if let Some(model) = &ui.light.model { lights_at_home(ui, model, scene).await } else { lights(ui, scene).await }
    ui.open_page("leistung");
    let title = ui.headline().0;
    let wanted = match scene { "knapp" => "Memory is running low", "spiel" => "maxed out", _ => "All quiet" };
    let now = crate::verdict::judge(&[Rc::new(example(scene, 299))]).title;
    check("Urteil passt zur Lage", now.contains(wanted) || title.contains(wanted), (now, title));
    // Breite Zahlen dürfen das Fenster nicht sprengen, GTK warnt sonst
    let mut busy = example(scene, 310);
    (busy.read, busy.down) = (888.0 * 1048576.0, 888.0 * 1048576.0);
    ui.push(busy);
    ui.pin_age(0);
    picture(ui, &format!("{scene}-17-breite-zahlen")).await;
}

/// Das Modell statt der Liste
async fn lights_at_home(ui: &Rc<Ui>, model: &Model, scene: &str) {
    let home = example_home();
    let color = |name: &str, code: &str| (name.to_string(), code.to_string());
    let (w, h) = (model.area.width() as usize, model.area.height() as usize);
    let found: Vec<Part> = (0..w * h).step_by(7).filter_map(|i| model.part_under((i % w) as f64, (i / w) as f64)).collect();
    check("Lüfter und RAM lassen sich im Modell anklicken", found.contains(&Part::Case) && found.contains(&Part::Ram), found.len());
    ui.light.choose(Some(1));
    ui.light.pick([1.0, 0.0, 0.39]);
    check("Nur der RAM wird geschickt", ui.light.wanted() == [color(&home.ram, "FF0063")], ui.light.wanted());
    ui.light.choose(Some(0));
    check("Geänderter RAM bleibt vorgemerkt", ui.light.wanted() == [color(&home.board, "0000FF"), color(&home.ram, "FF0063")], ui.light.wanted());
    ui.light.pick([0.0, 0.78, 1.0]);
    model.turn_to(0.0);
    ui.light.finish(&ui.light.wanted(), Ok(Done { set: vec![home.board, home.ram], missed: vec![] }));
    picture(ui, &format!("{scene}-15-licht-zwei-farben")).await;
    ui.light.choose(None);
    ui.light.pick([0.0; 3]);
    model.turn_to(99.0);
    ui.light.finish(&ui.light.wanted(), Err(Fault::Missing));
    picture(ui, &format!("{scene}-16-licht-aus")).await;
}

/// Die Liste, die alle anderen sehen
async fn lights(ui: &Rc<Ui>, scene: &str) {
    let color = |name: &str, code: &str| (name.to_string(), code.to_string());
    let found = |name: &str, kind: &str, count, usable| Found { name: name.into(), kind: kind.into(), count, usable };
    ui.light.found(Err(Fault::Missing));
    check("Ohne Geräte gibt es nichts zu senden", ui.light.wanted().is_empty(), ui.light.wanted());
    picture(ui, &format!("{scene}-15-licht-fehlt")).await;
    let all = vec![found("Example Board X1", "Motherboard", 1, true), found("Example Memory", "DRAM", 4, true), found("Example Keyboard", "Keyboard", 1, true),
        found("Example Mouse", "Mouse", 1, true), found("Example Strip", "LED Strip", 1, false)];
    ui.light.found(Ok(all.clone()));
    check("Alles heißt alles, was eine Farbe kann", ui.light.wanted().len() == 4, ui.light.wanted());
    ui.light.pick([0.0, 0.78, 1.0]);
    ui.light.finish(&ui.light.wanted(), Ok(Done { set: ui.light.wanted().into_iter().map(|w| w.0).collect(), missed: vec![] }));
    ui.light.choose(Some(1));
    ui.light.pick([1.0, 0.0, 0.39]);
    ui.light.choose(Some(2));
    ui.light.pick([1.0, 0.5, 0.0]);
    ui.light.found(Ok(all));
    check("Neue Suche behält die Farben", ui.light.wanted()[1..3] == [color("Example Memory", "FF0063"), color("Example Keyboard", "FF8000")], ui.light.wanted());
    ui.light.choose(Some(2));
    picture(ui, &format!("{scene}-16-licht-liste")).await;
    ui.light.finish(&ui.light.wanted(), Ok(Done { set: vec![], missed: vec![("Example Mouse".into(), Miss::Gone)] }));
    picture(ui, &format!("{scene}-16-licht-fehler")).await;
    ui.light.found(Ok(vec![found("Example Mouse", "Mouse", 1, true)]));
    check("Ein einzelnes Gerät ist gleich gewählt", ui.light.wanted().iter().any(|w| w.0 == "Example Mouse"), ui.light.wanted());
}

/// Friert den Beispielprozess aus `pruefen.sh` ein, taut ihn auf und beendet ihn
async fn live(ui: &Rc<Ui>) {
    wait(3500).await;
    let name = "embercoreprobe";
    let find = || Some(ui.latest()?.apps.iter().find(|a| a.ident.name == name)?.procs.clone());
    let Some([proc]) = find().as_deref().and_then(|p| <&[Proc; 1]>::try_from(p).ok()).cloned() else {
        return check("Beispielprozess gefunden", false, find());
    };
    check("Beispielprozess gefunden", true, ());
    ui.table.toggle(name);
    let state = || std::fs::read_to_string(format!("/proc/{}/stat", proc.pid)).ok().and_then(|s| s.rsplit(')').next()?.trim().chars().next());
    ui.table.freeze(name);
    wait(1800).await;
    check("eingefroren", state() == Some('T') && find().is_some_and(|p| p[0].stopped), state());
    ui.table.freeze(name);
    wait(1800).await;
    check("läuft weiter", state() == Some('S') && find().is_some_and(|p| !p[0].stopped), state());
    ui.table.freeze(name);
    wait(1800).await;
    picture(ui, "echt-eis").await;
    ui.table.end(name, Some(&Proc { start: proc.start + 1, ..proc.clone() }), true);
    wait(300).await;
    check("fremde PID bleibt verschont", state() == Some('T'), state());
    ui.table.end(name, None, false);
    wait(1800).await;
    check("beendet, auch aus dem Eis", state().is_none() && find().is_none(), state());
    ui.search.set_text("");
    wait(9000).await;
    picture(ui, "echt").await;
}
