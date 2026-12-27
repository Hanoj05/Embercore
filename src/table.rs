//! Die Liste der Apps mit aufklappbaren Prozessen, Einfrieren und Beenden.

use crate::draw::{self, Picture, Rgb};
use crate::metric::Metric;
use crate::sample::{App, Proc, Snap, Usage, start_of};
use adw::prelude::*;
use gtk::{gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

const COLUMNS: [Metric; 4] = [Metric::Cpu, Metric::Mem, Metric::Gpu, Metric::Disk];
/// Mehr Prozesse zeigt eine aufgeklappte App nicht; die Suche findet auch die übrigen
const SHOWN: usize = 15;

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).css_classes(classes.iter().map(|c| c.to_string()).collect::<Vec<_>>()).build()
}

pub fn set(label: &gtk::Label, text: &str) {
    if label.text() != text { label.set_text(text) }
}

pub fn class(widget: &impl IsA<gtk::Widget>, name: &str, on: bool) {
    if on { widget.add_css_class(name) } else { widget.remove_css_class(name) }
}

/// Symbol einer App; fehlt es im Thema oder auf der Platte, das allgemeine
pub fn icon(name: Option<&str>) -> gio::Icon {
    let theme = gtk::IconTheme::for_display(&gtk::gdk::Display::default().expect("no display"));
    name.filter(|n| if n.starts_with('/') { std::path::Path::new(n).exists() } else { n.starts_with('.') || theme.has_icon(n) })
        .and_then(|n| gio::Icon::for_string(n).ok())
        .unwrap_or_else(|| gio::ThemedIcon::new("application-x-executable-symbolic").upcast())
}

/// Vier rechtsbündige Zahlenspalten, in App- und Prozesszeilen gleich breit
struct Cells([gtk::Label; 4]);

impl Cells {
    fn new(parent: &gtk::Box) -> Self {
        Self(COLUMNS.map(|_| {
            let cell = gtk::Label::builder().xalign(1.0).width_request(88).css_classes(["zahl"]).build();
            parent.append(&cell);
            cell
        }))
    }

    fn show(&self, usage: &Usage, metric: Metric) {
        for (cell, column) in self.0.iter().zip(COLUMNS) {
            let text = column.text(column.of(usage));
            class(cell, "still", text.starts_with("0 ") || text == "0%");
            class(cell, "aktiv", column == metric);
            set(cell, &text);
        }
    }
}

struct Line {
    line: gtk::Box,
    name: gtk::Label,
    pid: gtk::Label,
    cells: Cells,
    end: gtk::Button,
    proc: Rc<RefCell<Option<Proc>>>,
}

struct Row {
    row: gtk::ListBoxRow,
    count: gtk::Label,
    bar: Picture<(f64, Rgb)>,
    cells: Cells,
    arrow: gtk::Image,
    reveal: gtk::Revealer,
    lines_box: gtk::Box,
    lines: RefCell<Vec<Line>>,
    more: gtk::Label,
    freeze: gtk::Button,
    end: gtk::Button,
}

pub struct Table {
    pub widget: gtk::Box,
    list: gtk::ListBox,
    heads: [gtk::Label; 4],
    empty: gtk::Label,
    toasts: adw::ToastOverlay,
    rows: RefCell<HashMap<String, Rc<Row>>>,
    order: Rc<RefCell<HashMap<String, usize>>>,
    hovered: Cell<bool>,
    pub query: RefCell<String>,
    /// Aufgeklappte App
    pub open: RefCell<Option<String>>,
    pub on_open: RefCell<Option<Box<dyn Fn()>>>,
    /// Letzte Messung, auch wenn gerade ein früherer Moment zu sehen ist: beenden kann man nur, was jetzt läuft
    live: RefCell<Rc<Snap>>,
}

fn matches(app: &App, query: &str) -> bool {
    app.ident.name.to_lowercase().contains(query) || app.procs.iter().any(|p| hit(p, query))
}

fn hit(proc: &Proc, query: &str) -> bool {
    proc.name.to_lowercase().contains(query) || proc.pid.to_string().starts_with(query)
}

/// Schickt ein Signal an genau diese Prozesse. Gibt zurück, wie viele es bekommen haben.
fn signal(procs: &[Proc], signal: i32) -> usize {
    procs.iter().filter(|p| {
        // Die PID könnte inzwischen jemand anderem gehören
        p.pid > 1 && p.pid as u32 != std::process::id() && start_of(p.pid) == Some(p.start)
            && unsafe { libc::kill(p.pid, signal) } == 0
    }).count()
}

fn frozen(app: &App) -> bool {
    !app.procs.is_empty() && app.procs.iter().all(|p| p.stopped)
}

impl Table {
    pub fn new(toasts: &adw::ToastOverlay) -> Rc<Self> {
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["apps"]).build();
        let head = gtk::Box::builder().spacing(14).css_classes(["kopf"]).build();
        head.append(&gtk::Label::builder().label("App").xalign(0.0).hexpand(true).build());
        let heads = COLUMNS.map(|c| {
            let cell = gtk::Label::builder().label(c.name()).xalign(1.0).width_request(88).build();
            head.append(&cell);
            cell
        });
        head.append(&gtk::Box::builder().width_request(28).build());
        let empty = label("", &["leer"]);
        empty.set_xalign(0.5);
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
        inner.append(&list);
        inner.append(&empty);
        let scroll = gtk::ScrolledWindow::builder().child(&inner).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["glas", "tabelle"]).build();
        widget.append(&head);
        widget.append(&scroll);

        let order = Rc::new(RefCell::new(HashMap::<String, usize>::new()));
        let places = order.clone();
        list.set_sort_func(move |a, b| {
            let order = places.borrow();
            let at = |row: &gtk::ListBoxRow| order.get(row.widget_name().as_str()).copied().unwrap_or(usize::MAX);
            at(a).cmp(&at(b)).into()
        });
        let this = Rc::new(Self {
            widget, list, heads, empty, toasts: toasts.clone(), rows: RefCell::default(), order, hovered: Cell::new(false),
            query: RefCell::default(), open: RefCell::default(), on_open: RefCell::default(), live: RefCell::default(),
        });
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&this);
        motion.connect_contains_pointer_notify(move |m| {
            if let Some(t) = weak.upgrade() { t.hovered.set(m.contains_pointer()) }
        });
        this.list.add_controller(motion);
        let weak = Rc::downgrade(&this);
        this.list.connect_row_activated(move |_, row| {
            if let Some(t) = weak.upgrade() { t.toggle(&row.widget_name()) }
        });
        this
    }

    pub fn toggle(&self, name: &str) {
        let next = (self.open.borrow().as_deref() != Some(name)).then(|| name.to_string());
        self.open.replace(next);
        if let Some(f) = &*self.on_open.borrow() { f() }
    }

    pub fn set_live(&self, snap: &Rc<Snap>) {
        self.live.replace(snap.clone());
    }

    /// `ranks`: geglätteter Verbrauch je App. `resort`: neu sortieren, auch wenn die Maus über der Liste steht.
    pub fn show(self: &Rc<Self>, snap: &Snap, metric: Metric, ranks: &HashMap<&str, f64>, slots: &HashMap<String, usize>, resort: bool) {
        for (head, column) in self.heads.iter().zip(COLUMNS) { class(head, "aktiv", column == metric) }
        let query = self.query.borrow().trim().to_lowercase();
        let open = self.open.borrow().clone();
        let mut apps: Vec<&App> = snap.apps.iter().filter(|a| query.is_empty() || matches(a, &query)).collect();
        let rank = |a: &App| ranks.get(a.ident.name.as_str()).copied().unwrap_or(0.0);
        apps.sort_by(|a, b| rank(b).total_cmp(&rank(a)).then_with(|| a.ident.name.cmp(&b.ident.name)));
        let most = apps.iter().map(|a| metric.of(&a.usage)).fold(0.0, f64::max);

        let mut rows = self.rows.borrow_mut();
        rows.retain(|name, row| {
            let keep = apps.iter().any(|a| a.ident.name == *name);
            if !keep { self.list.remove(&row.row) }
            keep
        });
        // Unter der Maus springt keine Zeile weg; Neues kommt solange ans Ende
        let keep_order = self.hovered.get() && !resort;
        if keep_order {
            let old = self.order.borrow();
            apps.sort_by_key(|a| old.get(&a.ident.name).copied().unwrap_or(usize::MAX));
        }
        let order: HashMap<String, usize> = apps.iter().enumerate().map(|(i, a)| (a.ident.name.clone(), i)).collect();
        let moved = *self.order.borrow() != order;
        self.order.replace(order);
        for app in &apps {
            let name = &app.ident.name;
            let row = rows.entry(name.clone()).or_insert_with(|| {
                let row = self.row(app);
                self.list.append(&row.row);
                row
            }).clone();
            let icy = frozen(app);
            let count = match app.procs.len() {
                _ if icy => "frozen".into(),
                0 | 1 => String::new(),
                n => format!("{n} processes"),
            };
            set(&row.count, &count);
            class(&row.row, "eis", icy);
            class(&row.row, "offen", open.as_deref() == Some(name));
            let value = metric.of(&app.usage);
            row.bar.set((if most > 0.0 { value / most } else { 0.0 }, draw::slot(slots.get(name).copied())));
            row.cells.show(&app.usage, metric);
            let opened = open.as_deref() == Some(name);
            if row.reveal.reveals_child() != opened {
                row.reveal.set_reveal_child(opened);
                row.arrow.set_icon_name(Some(if opened { "pan-up-symbolic" } else { "pan-down-symbolic" }));
                row.row.update_state(&[gtk::accessible::State::Expanded(Some(opened))]);
            }
            if opened { self.show_procs(&row, app, metric, &query, keep_order) }
        }
        if moved { self.list.invalidate_sort() }
        self.empty.set_visible(apps.is_empty());
        set(&self.empty, &if query.is_empty() { String::new() } else { format!("No app and no process is called “{query}”.") });
    }

    fn row(self: &Rc<Self>, app: &App) -> Rc<Row> {
        let name = app.ident.name.clone();
        let line = gtk::Box::builder().spacing(14).css_classes(["zeile"]).build();
        let image = gtk::Image::builder().gicon(&icon(app.ident.icon.as_deref())).pixel_size(28).build();
        line.append(&image);
        let title = label(&name, &["name"]);
        title.set_ellipsize(pango::EllipsizeMode::End);
        line.append(&title);
        let count = label("", &["leise"]);
        count.set_hexpand(true);
        line.append(&count);
        let bar = Picture::new(160, 12, (0.0, draw::slot(None)), draw::bar);
        line.append(&bar.area);
        let cells = Cells::new(&line);
        let arrow = gtk::Image::builder().icon_name("pan-down-symbolic").width_request(28).css_classes(["leise"]).build();
        line.append(&arrow);

        let button = |text: &str, icon: &str| {
            let content = adw::ButtonContent::builder().label(text).icon_name(icon).build();
            gtk::Button::builder().child(&content).css_classes(["knopf"]).build()
        };
        let freeze = button("Freeze", "media-playback-pause-symbolic");
        let end = button("Quit…", "process-stop-symbolic");
        end.add_css_class("ende");
        let actions = gtk::Box::builder().spacing(8).css_classes(["aktionen"]).build();
        if app.ident.guarded {
            let text = if app.procs.is_empty() { "Work of the kernel and processes that ran for less than a second." }
                else { "Belongs to the system. You can quit single processes of your own on the right." };
            actions.append(&label(text, &["leise"]));
        } else {
            actions.append(&freeze);
            actions.append(&end);
        }
        let lines_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let more = label("", &["leise", "mehr"]);
        let detail = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["prozesse"]).build();
        detail.append(&actions);
        detail.append(&lines_box);
        detail.append(&more);
        let reveal = gtk::Revealer::builder().child(&detail).build();
        let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        outer.append(&line);
        outer.append(&reveal);
        let row = gtk::ListBoxRow::builder().child(&outer).build();
        row.set_widget_name(&name);
        row.update_property(&[gtk::accessible::Property::Label(&name)]);

        let (weak, key) = (Rc::downgrade(self), name.clone());
        freeze.connect_clicked(move |_| if let Some(t) = weak.upgrade() { t.freeze(&key) });
        let weak = Rc::downgrade(self);
        end.connect_clicked(move |_| if let Some(t) = weak.upgrade() { t.ask(&name, None) });
        Rc::new(Row { row, count, bar, cells, arrow, reveal, lines_box, lines: RefCell::default(), more, freeze, end })
    }

    fn show_procs(self: &Rc<Self>, row: &Row, app: &App, metric: Metric, query: &str, keep_order: bool) {
        let me = std::process::id() as i32;
        let icy = frozen(app);
        if let Some(content) = row.freeze.child().and_downcast::<adw::ButtonContent>() {
            content.set_label(if icy { "Let it continue" } else { "Freeze" });
            content.set_icon_name(if icy { "media-playback-start-symbolic" } else { "media-playback-pause-symbolic" });
        }
        let alive = self.live.borrow().apps.iter().any(|a| a.ident.name == app.ident.name);
        // Sich selbst einzufrieren ließe sich nicht mehr rückgängig machen
        let own_window = app.procs.iter().any(|p| p.pid == me);
        row.freeze.set_sensitive(alive && !own_window);
        row.freeze.set_tooltip_text(Some(if own_window { "This is where Embercore itself is running" }
            else { "Pauses the app without closing it. It stops using the processor but keeps its memory." }));
        row.end.set_sensitive(alive);

        let mut lines = row.lines.borrow_mut();
        let old: HashMap<i32, usize> = lines.iter().enumerate().filter_map(|(i, l)| Some((l.proc.borrow().as_ref()?.pid, i))).collect();
        let mut procs: Vec<&Proc> = app.procs.iter().collect();
        procs.sort_by(|a, b| metric.of(&b.usage).total_cmp(&metric.of(&a.usage)).then(b.usage.mem.total_cmp(&a.usage.mem)));
        if keep_order { procs.sort_by_key(|p| old.get(&p.pid).copied().unwrap_or(usize::MAX)) }
        if !query.is_empty() { procs.sort_by_key(|p| !hit(p, query)) }
        let hidden = procs.len().saturating_sub(SHOWN);
        procs.truncate(SHOWN);
        while lines.len() < procs.len() {
            let line = self.line();
            row.lines_box.append(&line.line);
            lines.push(line);
        }
        for (i, line) in lines.iter().enumerate() {
            let proc = procs.get(i);
            line.line.set_visible(proc.is_some());
            line.proc.replace(proc.map(|p| (*p).clone()));
            let Some(p) = proc else { continue };
            set(&line.name, &p.name);
            set(&line.pid, &p.pid.to_string());
            line.cells.show(&p.usage, metric);
            line.end.set_sensitive(p.own && alive);
        }
        row.more.set_visible(hidden > 0);
        set(&row.more, &format!("and {hidden} more that use less"));
    }

    fn line(self: &Rc<Self>) -> Line {
        let line = gtk::Box::builder().spacing(14).css_classes(["prozess"]).build();
        let name = label("", &[]);
        name.set_ellipsize(pango::EllipsizeMode::End);
        line.append(&name);
        let pid = label("", &["leise", "zahl"]);
        pid.set_hexpand(true);
        line.append(&pid);
        let cells = Cells::new(&line);
        let end = gtk::Button::builder().icon_name("window-close-symbolic").width_request(28)
            .tooltip_text("Quit process…").css_classes(["flat", "circular", "klein"]).build();
        line.append(&end);
        let proc = Rc::new(RefCell::new(None::<Proc>));
        let (weak, current) = (Rc::downgrade(self), proc.clone());
        end.connect_clicked(move |_| {
            let proc = current.borrow().clone();
            if let (Some(t), Some(p)) = (weak.upgrade(), proc) { t.ask(&p.name.clone(), Some(p)) }
        });
        Line { line, name, pid, cells, end, proc }
    }

    fn say(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(text)).timeout(4).build());
    }

    fn procs_of(&self, name: &str) -> Vec<Proc> {
        self.live.borrow().apps.iter().find(|a| a.ident.name == name && !a.ident.guarded).map(|a| a.procs.clone()).unwrap_or_default()
    }

    pub fn freeze(&self, name: &str) {
        let procs = self.procs_of(name);
        let icy = !procs.is_empty() && procs.iter().all(|p| p.stopped);
        if procs.iter().any(|p| p.pid as u32 == std::process::id()) { return }
        let reached = signal(&procs, if icy { libc::SIGCONT } else { libc::SIGSTOP });
        self.say(&match (reached, icy) {
            (0, _) => format!("{name} cannot be frozen."),
            (_, true) => format!("{name} continues."),
            _ => format!("{name} is frozen."),
        });
    }

    /// Fragt nach und beendet dann eine ganze App oder einen einzelnen Prozess
    pub fn ask(self: &Rc<Self>, name: &str, single: Option<Proc>) {
        let what = match &single {
            Some(p) => format!("Process {} will be closed.", p.pid),
            None => match self.procs_of(name).len() {
                1 => "One process will be closed.".into(),
                n => format!("All {n} processes will be closed."),
            },
        };
        let dialog = adw::AlertDialog::new(Some(&format!("Quit {name}?")), Some(&format!(
            "{what} Anything unsaved may be lost.\n\n“Quit” leaves time to clean up, “Force quit” does not.")));
        dialog.add_responses(&[("nein", "Cancel"), ("sofort", "Force quit"), ("ja", "Quit")]);
        dialog.set_response_appearance("sofort", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("ja", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("ja"));
        dialog.set_close_response("nein");
        let (this, name) = (self.clone(), name.to_string());
        dialog.connect_response(None, move |_, answer| if answer != "nein" { this.end(&name, single.as_ref(), answer == "sofort") });
        dialog.present(Some(&self.widget));
    }

    pub fn end(self: &Rc<Self>, name: &str, single: Option<&Proc>, now: bool) {
        // Erst jetzt nachsehen: während der Frage kann die App Prozesse gestartet haben
        let procs = single.map_or_else(|| self.procs_of(name), |p| vec![p.clone()]);
        let reached = signal(&procs, if now { libc::SIGKILL } else { libc::SIGTERM });
        if reached == 0 {
            let alive = procs.iter().any(|p| start_of(p.pid) == Some(p.start));
            return self.say(&if alive { format!("{name} belongs to another user.") } else { format!("{name} is no longer running.") });
        }
        if now { return self.say(&format!("{name} was forced to quit.")) }
        signal(&procs, libc::SIGCONT); // Eingefrorenes bekommt die Bitte sonst nie mit
        self.say(&format!("{name} is closing."));
        let (this, name) = (self.clone(), name.to_string());
        glib::timeout_add_local_once(Duration::from_secs(5), move || {
            let left: Vec<Proc> = procs.into_iter().filter(|p| p.own && start_of(p.pid) == Some(p.start)).collect();
            if left.is_empty() { return }
            let toast = adw::Toast::builder().title(glib::markup_escape_text(&format!("{name} is still running.")))
                .button_label("Force quit").timeout(8).build();
            toast.connect_button_clicked(move |_| { signal(&left, libc::SIGKILL); });
            this.toasts.add_toast(toast);
        });
    }
}
