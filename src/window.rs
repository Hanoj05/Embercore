//! Das Fenster: drei Seiten, der Verlauf, und welcher Moment davon gerade zu sehen ist.

use crate::cooling::{Cooling, Trouble};
use crate::cooling_view::CoolingView;
use crate::draw::{self, BLUE, History, PINK, Picture, Rgb, SLOTS, Tick, heat};
use crate::light_view::LightView;
use crate::metric::{Metric, bytes};
use crate::sample::Snap;
use crate::table::{Table, class, label, set};
use crate::verdict::{Level, judge};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// Sekunden im Verlauf
const SPAN: usize = 300;
/// Striche im Verlauf, jeder fasst zwei Messungen zusammen
const TICKS: usize = SPAN / 2;
const PAGES: [(&str, &str); 3] = [("leistung", "Performance"), ("kuehlung", "Cooling"), ("licht", "Lighting")];

enum Gauge {
    Cores(Picture<Vec<f64>>),
    Ring(Picture<(f64, Rgb)>),
    Past(Picture<History>),
}

struct Tile {
    button: gtk::ToggleButton,
    value: gtk::Label,
    note: gtk::Label,
    gauge: Gauge,
}

pub struct Ui {
    pub window: adw::ApplicationWindow,
    pages: gtk::Stack,
    switch: adw::ToggleGroup,
    pub chart: Picture<History>,
    pub table: Rc<Table>,
    title: gtk::Label,
    detail: gtk::Label,
    big: [gtk::Label; 4],
    axis: [gtk::Label; 2],
    chip: gtk::Label,
    back: gtk::Button,
    pub search: gtk::SearchEntry,
    tiles: Vec<Tile>,
    cooling: CoolingView,
    /// Hält die Seite „Licht“ am Leben, ihre Knöpfe kennen sie nur schwach
    #[cfg_attr(not(feature = "pruefung"), expect(dead_code))]
    pub light: Rc<LightView>,
    history: RefCell<VecDeque<Rc<Snap>>>,
    /// Nummer der neuesten Messung; frühere Momente werden über ihre Nummer gemerkt und wandern mit
    newest: Cell<usize>,
    metric: Cell<Metric>,
    hover: Cell<Option<usize>>,
    pin: Cell<Option<usize>>,
    /// Farbe je App; bleibt, solange die App zu den größten gehört
    slots: RefCell<HashMap<String, usize>>,
}

/// Farbe eines Messwerts: Auslastung wird mit der Last wärmer, Platten und Netz haben eine feste
fn tone(metric: Metric, value: f64, snap: &Snap) -> Rgb {
    match metric {
        Metric::Cpu | Metric::Gpu => heat(value / 100.0),
        Metric::Mem => heat(value / snap.mem_total.max(1.0)),
        Metric::Disk => BLUE,
        Metric::Net => PINK,
    }
}

fn paint(label: &gtk::Label, [r, g, b]: Rgb) {
    let c = |v: f64| (v * 65535.0) as u16;
    let list = gtk::pango::AttrList::new();
    list.insert(gtk::pango::AttrColor::new_foreground(c(r), c(g), c(b)));
    if label.attributes().as_ref() != Some(&list) { label.set_attributes(Some(&list)) }
}

fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

impl Ui {
    pub fn new(app: &adw::Application) -> Rc<Self> {
        let switch = adw::ToggleGroup::builder().css_classes(["seiten"]).valign(gtk::Align::Center).build();
        for (name, title) in PAGES { switch.add(adw::Toggle::builder().name(name).label(title).build()) }
        let search = gtk::SearchEntry::builder().placeholder_text("App or process").width_request(230)
            .valign(gtk::Align::Center).css_classes(["suche"]).build();
        let back = gtk::Button::builder().label("Back to now").valign(gtk::Align::Center).css_classes(["zurueck"]).visible(false).build();
        let top = gtk::Box::builder().spacing(12).css_classes(["oben"]).build();
        top.append(&switch);
        top.append(&gtk::Box::builder().hexpand(true).build());
        top.append(&back);
        top.append(&search);
        top.append(&gtk::WindowControls::builder().side(gtk::PackType::End).valign(gtk::Align::Center).build());

        // Links die Aussage und die große Zahl
        let (title, detail) = (label("", &["urteil"]), label("", &["leise"]));
        for l in [&title, &detail] {
            l.set_wrap(true);
            l.set_max_width_chars(1);
        }
        let big = [&["riese", "zahl"][..], &["einheit"], &["fett"], &["leise"]].map(|c| label("", c));
        for l in &big[..2] { l.set_valign(gtk::Align::Baseline) }
        big[3].set_ellipsize(gtk::pango::EllipsizeMode::End);
        big[3].set_max_width_chars(16);
        let about = column(2);
        about.set_valign(gtk::Align::Center);
        about.set_margin_start(14);
        about.append(&big[2]);
        about.append(&big[3]);
        let number = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        number.append(&big[0]);
        number.append(&big[1]);
        number.append(&about);
        let words = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).width_request(350).build();
        words.append(&title);
        words.append(&detail);
        words.append(&gtk::Box::builder().vexpand(true).build());
        words.append(&number);

        // Rechts der Verlauf mit Achse
        let chart = Picture::new(300, 186, History::default(), draw::history);
        chart.area.set_hexpand(true);
        chart.area.set_vexpand(true);
        chart.area.set_focusable(true);
        chart.area.set_cursor_from_name(Some("crosshair"));
        chart.area.add_css_class("verlauf");
        chart.area.set_accessible_role(gtk::AccessibleRole::Img);
        chart.area.update_property(&[gtk::accessible::Property::Label("History of the last 5 minutes, the arrow keys go back")]);
        let axis = [&["leise", "zahl"][..]; 2].map(|c| label("", c));
        let scale = gtk::Box::builder().orientation(gtk::Orientation::Vertical).width_request(74).build();
        for (i, l) in [&axis[0], &axis[1], &label("0", &["leise", "zahl"])].into_iter().enumerate() {
            if i > 0 { scale.append(&gtk::Box::builder().vexpand(true).build()) }
            l.set_xalign(1.0);
            scale.append(l);
        }
        let ends = gtk::CenterBox::builder().css_classes(["zeiten"]).build();
        ends.set_start_widget(Some(&label("5 min ago", &["leise"])));
        ends.set_end_widget(Some(&label("now", &["leise"])));
        let chip = gtk::Label::builder().css_classes(["marke", "zahl"]).halign(gtk::Align::Start).visible(false).build();
        let times = gtk::Overlay::builder().child(&ends).build();
        times.add_overlay(&chip);
        let plot = gtk::Grid::builder().column_spacing(14).row_spacing(4).hexpand(true).build();
        plot.attach(&scale, 0, 0, 1, 1);
        plot.attach(&chart.area, 1, 0, 1, 1);
        plot.attach(&times, 1, 1, 1, 1);
        let hero = gtk::Box::builder().spacing(24).vexpand(false).vexpand_set(true).css_classes(["held"]).build();
        // Fest 350 breit, sonst rückt der Verlauf mit jeder neuen Überschrift
        hero.append(&adw::Clamp::builder().maximum_size(350).tightening_threshold(350).child(&words).build());
        hero.append(&plot);

        let strip = gtk::Box::builder().homogeneous(true).spacing(12).css_classes(["kacheln"]).build();
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 1190px").expect("condition"));
        let mut tiles: Vec<Tile> = vec![];
        for metric in Metric::ALL {
            let (value, note) = (label("–", &["wert", "zahl"]), label("", &["leise"]));
            note.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let (area, gauge) = match metric {
                Metric::Cpu => { let p = Picture::new(96, 40, vec![], draw::cores); (p.area.clone(), Gauge::Cores(p)) }
                Metric::Mem | Metric::Gpu => { let p = Picture::new(48, 48, (0.0, BLUE), draw::ring); (p.area.clone(), Gauge::Ring(p)) }
                _ => { let p = Picture::new(48, 36, History::default(), draw::history); (p.area.clone(), Gauge::Past(p)) }
            };
            area.set_valign(gtk::Align::Center);
            narrow.add_setter(&area, "visible", Some(&false.to_value()));
            let texts = column(0);
            texts.set_hexpand(true);
            texts.append(&label(metric.name(), &["fett"]));
            texts.append(&value);
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            head.append(&texts);
            head.append(&area);
            let content = column(0);
            content.append(&head);
            content.append(&note);
            let button = gtk::ToggleButton::builder().child(&content).css_classes(["glas", "kachel"]).build();
            button.update_property(&[gtk::accessible::Property::Label(metric.name())]);
            if let Some(first) = tiles.first() { button.set_group(Some(&first.button)) }
            strip.append(&button);
            tiles.push(Tile { button, value, note, gauge });
        }
        tiles[0].button.set_active(true);

        let toasts = adw::ToastOverlay::new();
        let table = Table::new(&toasts);
        let load = column(0);
        load.append(&hero);
        load.append(&strip);
        load.append(&table.widget);
        let (cooling, light) = (CoolingView::new(), LightView::new());
        let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(160).build();
        for (widget, (name, _)) in [load.upcast_ref::<gtk::Widget>(), cooling.widget.upcast_ref(), light.widget.upcast_ref()].into_iter().zip(PAGES) {
            pages.add_named(widget, Some(name));
        }
        let body = column(0);
        body.append(&gtk::WindowHandle::builder().child(&top).build());
        body.append(&pages);
        let wall = gtk::Picture::builder().content_fit(gtk::ContentFit::Fill).can_shrink(true).can_target(false)
            .accessible_role(gtk::AccessibleRole::Presentation).build();
        let layers = gtk::Overlay::builder().child(&wall).build();
        layers.add_overlay(&body);
        layers.set_measure_overlay(&body, true);
        toasts.set_child(Some(&layers));
        let window = adw::ApplicationWindow::builder().application(app).title("Embercore").content(&toasts)
            .default_width(1200).default_height(860).width_request(960).height_request(740).css_classes(["embercore"]).build();
        window.add_breakpoint(narrow);
        search.set_key_capture_widget(Some(&window));
        glib::spawn_future_local(async move {
            // shortcut: folgt einem neuen Hintergrundbild erst beim nächsten Start
            if let Ok(Some(texture)) = gio::spawn_blocking(draw::backdrop).await { wall.set_paintable(Some(&texture)) }
        });

        let ui = Rc::new(Self {
            window, pages, switch, chart, table, title, detail, big, axis, chip, back, search, tiles, cooling, light, history: RefCell::default(),
            newest: Cell::new(0), metric: Cell::new(Metric::Cpu), hover: Cell::new(None), pin: Cell::new(None), slots: RefCell::default(),
        });
        ui.connect();
        ui.refresh(true);
        ui
    }

    fn connect(self: &Rc<Self>) {
        macro_rules! with_ui {
            (|$ui:ident $(, $arg:ident $(: $kind:ty)?)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                move |$($arg $(: $kind)?),*| if let Some($ui) = weak.upgrade() { $body }
            }};
        }
        for (tile, metric) in self.tiles.iter().zip(Metric::ALL) {
            tile.button.connect_toggled(with_ui!(|ui, b| if b.is_active() { ui.metric.set(metric); ui.refresh(true) }));
        }
        self.switch.connect_active_name_notify(with_ui!(|ui, s| {
            let Some(name) = s.active_name() else { return };
            ui.pages.set_visible_child_name(&name);
            ui.search.set_visible(name == PAGES[0].0);
            ui.back.set_visible(false);
            ui.refresh(true);
        }));
        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(with_ui!(|ui, _m, x: f64, _y: f64| ui.point(Some(x))));
        motion.connect_leave(with_ui!(|ui, _m| ui.point(None)));
        self.chart.area.add_controller(motion);
        let click = gtk::GestureClick::new();
        click.connect_pressed(with_ui!(|ui, _g, _n: i32, x: f64, _y: f64| {
            ui.pin.set(ui.moment_at(x));
            ui.chart.area.grab_focus();
            ui.refresh(true);
        }));
        self.chart.area.add_controller(click);
        *self.table.on_open.borrow_mut() = Some(Box::new(with_ui!(|ui| ui.refresh(false))));
        self.back.connect_clicked(with_ui!(|ui, _w| ui.to_now()));
        self.search.connect_search_changed(with_ui!(|ui, s| {
            ui.table.query.replace(s.text().into());
            if !s.text().is_empty() { ui.open_page(PAGES[0].0) }
            ui.refresh(true);
        }));
        self.search.connect_stop_search(with_ui!(|ui, s| if s.text().is_empty() { ui.to_now() } else { s.set_text("") }));
        self.window.connect_suspended_notify(with_ui!(|ui, _w| ui.refresh(false)));

        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(ui) = weak.upgrade() else { return glib::Propagation::Proceed };
            let step = match key { gdk::Key::Left => 2, gdk::Key::Right => -2, _ => return glib::Propagation::Proceed };
            ui.step(step);
            glib::Propagation::Stop
        });
        self.chart.area.add_controller(keys);

        let shortcuts = gtk::ShortcutController::new();
        shortcuts.set_scope(gtk::ShortcutScope::Global);
        type Action = Box<dyn Fn(&Rc<Ui>)>;
        let add = |keys: &str, action: Action| {
            let run = with_ui!(|ui| action(&ui));
            let action = gtk::CallbackAction::new(move |_, _| { run(); glib::Propagation::Stop });
            shortcuts.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string(keys), Some(action)));
        };
        add("<Control>f", Box::new(|ui| { ui.open_page(PAGES[0].0); ui.search.grab_focus(); }));
        add("<Control>w|<Control>q", Box::new(|ui| ui.window.close()));
        for (i, (name, _)) in PAGES.into_iter().enumerate() {
            add(&format!("<Control>{}", i + 1), Box::new(move |ui| ui.open_page(name)));
        }
        self.window.add_controller(shortcuts);
        // Nicht global: Escape soll zuerst einen offenen Dialog schließen
        let escape = gtk::ShortcutController::new();
        escape.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string("Escape"), Some(gtk::CallbackAction::new({
            let run = with_ui!(|ui| ui.to_now());
            move |_, _| { run(); glib::Propagation::Stop }
        }))));
        self.window.add_controller(escape);
    }

    pub fn open_page(&self, name: &str) {
        self.switch.set_active_name(Some(name));
    }

    fn oldest(&self) -> usize {
        self.newest.get() + 1 - self.history.borrow().len().max(1)
    }

    /// Strich, in dem diese Messung steckt. Zusammengefasst wird nach Nummer, damit fertige Striche sich nicht mehr ändern.
    fn tick_of(&self, number: usize) -> Option<usize> {
        (TICKS - 1).checked_sub(self.newest.get() / 2 - number / 2)
    }

    fn moment_at(&self, x: f64) -> Option<usize> {
        let tick = (x / self.chart.area.width().max(1) as f64 * TICKS as f64).clamp(0.0, TICKS as f64 - 1.0) as usize;
        let number = (self.newest.get() / 2 + tick + 1).saturating_sub(TICKS) * 2 + 1;
        // Ganz rechts ist jetzt, das soll nicht stehen bleiben
        (tick < TICKS - 1).then(|| number.clamp(self.oldest(), self.newest.get()))
    }

    fn point(&self, x: Option<f64>) {
        let at = x.and_then(|x| self.moment_at(x));
        if self.hover.replace(at) != at { self.refresh(true) }
    }

    fn to_now(&self) {
        self.pin.set(None);
        self.hover.set(None);
        self.refresh(true);
    }

    fn step(&self, back: isize) {
        let newest = self.newest.get();
        let number = self.pin.get().unwrap_or(newest).saturating_add_signed(-back).max(self.oldest());
        self.pin.set((number < newest).then_some(number));
        self.refresh(true);
    }

    pub fn push(&self, snap: Snap) {
        let snap = Rc::new(snap);
        self.table.set_live(&snap);
        let mut history = self.history.borrow_mut();
        history.push_back(snap);
        if history.len() > SPAN { history.pop_front(); }
        drop(history);
        self.newest.set(self.newest.get() + 1);
        // Festgehaltenes, das hinten herausfällt, wird zum ältesten Moment
        for moment in [&self.pin, &self.hover] { moment.set(moment.get().map(|n| n.max(self.oldest()))) }
        self.refresh(false);
    }

    pub fn show_cooling(&self, state: &Result<Cooling, Trouble>) {
        self.cooling.show(state);
        if let Some(toggle) = self.switch.toggle_by_name(PAGES[1].0) {
            toggle.set_icon_name(CoolingView::alarm(state).then_some("dialog-warning-symbolic"));
        }
    }

    /// Striche für den Verlauf; `part`: Name der hervorgehobenen App
    fn ticks(&self, metric: Metric, max: f64, count: usize, part: Option<&str>) -> Vec<Option<Tick>> {
        let history = self.history.borrow();
        let (oldest, half) = (self.oldest(), self.newest.get() / 2);
        (0..count).map(|i| {
            let first = ((half + i + 1).checked_sub(count)?) * 2;
            let snaps: Vec<_> = (first..first + 2).filter_map(|n| history.get(n.checked_sub(oldest)?)).collect();
            if snaps.is_empty() { return None }
            let mean = |of: &dyn Fn(&Snap) -> f64| snaps.iter().map(|s| of(s)).sum::<f64>() / snaps.len() as f64;
            let total = mean(&|s| metric.total(s));
            Some(Tick {
                share: total / max, color: tone(metric, total, snaps[0]),
                part: part.map(|name| mean(&|s| s.apps.iter().find(|a| a.ident.name == name).map_or(0.0, |a| metric.of(&a.usage))) / max),
            })
        }).collect()
    }

    fn refresh(&self, resort: bool) {
        // Unsichtbar: nur weiter messen
        if self.window.is_suspended() || self.switch.active_name().is_some_and(|n| n != PAGES[0].0) { return }
        let metric = self.metric.get();
        let history = self.history.borrow();
        let moment = self.hover.get().or(self.pin.get());
        let age = moment.map_or(0, |n| self.newest.get().saturating_sub(n)).min(history.len().saturating_sub(1));
        let at = history.len().saturating_sub(age); // hinter dem gezeigten Moment
        let recent: Vec<Rc<Snap>> = history.range(at.saturating_sub(3)..at).cloned().collect();
        let verdict = judge(&recent);
        set(&self.title, verdict.title);
        class(&self.title, "ernst", verdict.level == Level::Critical);
        set(&self.detail, &verdict.detail);
        self.back.set_visible(self.pin.get().is_some());

        let empty = Rc::new(Snap::default());
        let snap = recent.last().unwrap_or(&empty);
        let mut ranks = HashMap::<&str, f64>::new();
        for app in history.range(at.saturating_sub(5)..at).flat_map(|s| &s.apps) {
            *ranks.entry(&app.ident.name).or_default() += metric.of(&app.usage);
        }
        self.color_apps(&ranks);

        let peak = |metric: Metric| history.iter().map(|s| metric.total(s)).fold(0.0, f64::max);
        let max = metric.scale(peak(metric), snap);
        for (l, v) in self.axis.iter().zip([max, max / 2.0]) { set(l, &metric.text(v)) }
        let slots = self.slots.borrow();
        let open = self.table.open.borrow().clone().filter(|_| metric != Metric::Net);
        self.chart.set(History {
            ticks: self.ticks(metric, max, TICKS, open.as_deref()),
            part: open.as_ref().map(|name| draw::slot(slots.get(name).copied())),
            cursor: moment.and_then(|n| self.tick_of(n)),
        });
        self.chip.set_visible(moment.is_some());
        if let Some(tick) = moment.and_then(|n| self.tick_of(n)) {
            set(&self.chip, &if age < 60 { format!("{age} s ago") } else { format!("{}:{:02} min ago", age / 60, age % 60) });
            let (room, own) = (self.chart.area.width(), self.chip.measure(gtk::Orientation::Horizontal, -1).1 - self.chip.margin_start());
            let x = ((tick as f64 + 0.5) / TICKS as f64 * room as f64) as i32;
            self.chip.set_margin_start((x - own / 2).clamp(0, (room - own).max(0)));
        }

        for (tile, m) in self.tiles.iter().zip(Metric::ALL) {
            let (value, color) = (m.total(snap), tone(m, m.total(snap), snap));
            let (text, note) = (m.text(value), self.note(m, snap));
            set(&tile.value, &text);
            paint(&tile.value, color);
            set(&tile.note, &note);
            match &tile.gauge {
                Gauge::Cores(p) => p.set(snap.cores.clone()),
                Gauge::Ring(p) => p.set((value / if m == Metric::Mem { snap.mem_total.max(1.0) } else { 100.0 }, color)),
                Gauge::Past(p) => p.set(History { ticks: self.ticks(m, m.scale(peak(m), snap), 14, None), ..History::default() }),
            }
            if m == metric {
                let (number, unit) = text.split_once(' ').or(text.strip_suffix('%').map(|n| (n, "%"))).unwrap_or((&text, ""));
                for (l, t) in self.big.iter().zip([number, unit, m.name(), &note]) { set(l, t) }
                for l in &self.big[..2] { paint(l, color) }
            }
            tile.button.set_tooltip_text(Some(&match m {
                Metric::Net => format!("{note}\nNetwork use per app cannot be measured without root."),
                _ => note,
            }));
        }
        self.tiles[2].button.set_sensitive(snap.gpu.is_some() || recent.is_empty());
        self.table.show(snap, metric, &ranks, &slots, resort);
    }

    /// Die größten Apps bekommen eine Farbe und behalten sie, solange sie vorn mitspielen
    fn color_apps(&self, ranks: &HashMap<&str, f64>) {
        let mut tops: Vec<_> = ranks.iter().filter(|r| *r.1 > 0.0).collect();
        tops.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
        let mut slots = self.slots.borrow_mut();
        slots.retain(|name, _| tops.iter().take(SLOTS.len()).any(|t| t.0 == name));
        for (name, _) in tops.into_iter().take(SLOTS.len()) {
            if !slots.contains_key(*name) && let Some(free) = (0..SLOTS.len()).find(|i| !slots.values().any(|s| s == i)) {
                slots.insert(name.to_string(), free);
            }
        }
    }

    fn note(&self, metric: Metric, snap: &Snap) -> String {
        match metric {
            Metric::Cpu => snap.cpu_temp.map(|t| format!("{t:.0} °C")).unwrap_or_default(),
            Metric::Mem if snap.swap > 1e8 => format!("of {}, {} swapped", bytes(snap.mem_total), bytes(snap.swap)),
            Metric::Mem => format!("of {}", bytes(snap.mem_total)),
            Metric::Gpu => snap.gpu.as_ref().map_or("no NVIDIA card".into(), |g| format!("{:.0} °C, {} of {}", g.temp, bytes(g.vram), bytes(g.vram_total))),
            Metric::Disk => format!("{}/s written", bytes(snap.write)),
            Metric::Net => format!("{}/s sent", bytes(snap.up)),
        }
    }
}

#[cfg(feature = "pruefung")]
impl Ui {
    pub fn pin_age(&self, age: usize) {
        self.pin.set(Some((self.newest.get() - age).max(self.oldest())));
        self.refresh(true);
    }

    pub fn choose(&self, i: usize) {
        self.tiles[i].button.set_active(true);
    }

    pub fn latest(&self) -> Option<Rc<Snap>> {
        self.history.borrow().back().cloned()
    }

    pub fn headline(&self) -> (String, bool) {
        (self.title.text().into(), self.back.is_visible())
    }

    /// Alter des Moments an dieser Stelle des Verlaufs, 0 bis 1
    pub fn age_at(&self, share: f64) -> usize {
        self.moment_at(share * self.chart.area.width() as f64).map_or(0, |n| self.newest.get() - n)
    }
}
