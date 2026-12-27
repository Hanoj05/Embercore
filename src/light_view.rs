//! Die Seite „Lighting“: Gerät und Farbe wählen, sehen, wie es aussehen wird, anwenden.
//! Links steht eine Liste dessen, was OpenRGB gefunden hat, oder das Modell eines PCs, siehe `light::home`.

use crate::draw::{Picture, Rgb, glow, hex, swatch};
use crate::light::{self, Color, Done, Fault, Found, Miss};
use crate::model::{Model, Part};
use crate::table::{class, label, set};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const COLORS: [(&str, u32); 10] = [("Blue", 0x0000ff), ("Turquoise", 0x00c8ff), ("Green", 0x00ff00), ("Yellow", 0xffb400), ("Orange", 0xff4600),
    ("Red", 0xff0000), ("Pink", 0xff0064), ("White", 0xffffff), ("Warm white", 0xff9632), ("Off", 0x000000)];
/// Was am Modell zu sehen ist, in der Reihenfolge von `Part`
const PARTS: [&str; 2] = ["Fans + pump", "Memory"];

/// Ein Gerät, das eine eigene Farbe haben kann
struct Lamp {
    name: String,
    about: String,
    usable: bool,
    /// Farbton bei voller Helligkeit und Helligkeit in Prozent
    tone: (Rgb, f64),
    /// Seit dem letzten Anwenden verändert; Unberührtes bleibt am echten Rechner, wie es ist
    touched: bool,
    applied: Option<String>,
}

impl Lamp {
    fn new(name: &str, saved: &[Color]) -> Self {
        let applied = saved.iter().find(|c| c.0 == name).map(|c| c.1.to_uppercase());
        Self { name: name.into(), about: String::new(), usable: true, tone: applied.as_deref().map_or((hex(COLORS[0].1), 100.0), tone_of), touched: false, applied }
    }

    fn color(&self) -> Rgb {
        self.tone.0.map(|c| c * self.tone.1 / 100.0)
    }

    fn code(&self) -> String {
        self.color().map(|c| format!("{:02X}", (c * 255.0).round() as u8)).concat()
    }
}

/// Eine Zeile der Liste; ohne Gerät ist es „Everything“
struct Card {
    button: gtk::ToggleButton,
    lamp: Option<usize>,
    picture: Picture<Rgb>,
}

pub struct LightView {
    pub widget: gtk::Box,
    pub model: Option<Rc<Model>>,
    /// „suche“ oder „geraete“, nur ohne Modell
    left: gtk::Stack,
    list: gtk::Box,
    hint: gtk::Label,
    search: [gtk::Button; 2],
    side: gtk::Box,
    choice: adw::ToggleGroup,
    cards: RefCell<Vec<Card>>,
    swatches: Vec<(Rgb, Picture<(Rgb, bool)>)>,
    hue: gtk::Scale,
    level: gtk::Scale,
    button: gtk::Button,
    spinner: adw::Spinner,
    status: gtk::Label,
    lamps: RefCell<Vec<Lamp>>,
    /// Was gerade gefärbt wird; `None` ist alles
    chosen: Cell<Option<usize>>,
    /// Die Regler werden gerade vom Programm gestellt, nicht von der Hand
    quiet: Cell<bool>,
}

fn from_hue(hue: f64) -> Rgb {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + hue / 60.0) % 6.0;
        1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

/// Zerlegt eine gemerkte Farbe wieder in Farbton und Helligkeit
fn tone_of(code: &str) -> (Rgb, f64) {
    let color = hex(u32::from_str_radix(code, 16).unwrap_or_default());
    let max = color.into_iter().fold(0.0, f64::max);
    if max == 0.0 { (color, 100.0) } else { (color.map(|c| c / max), max * 100.0) }
}

fn hue_of([r, g, b]: Rgb) -> Option<f64> {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d <= 0.0 { return None }
    Some(60.0 * if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 })
}

/// Die Art, wie OpenRGB sie nennt, in Worten
fn about(found: &Found) -> String {
    let kind = match found.kind.as_str() { "DRAM" => "Memory", "" => "Unknown", kind => kind };
    let kind = if found.count > 1 { format!("{kind}, {} pieces", found.count) } else { kind.into() };
    if found.usable { kind } else { format!("{kind}. Cannot show a single fixed color") }
}

fn explain(fault: &Fault) -> String {
    match fault {
        Fault::Missing => "OpenRGB is missing. You get it from openrgb.org or your app store.".into(),
        Fault::Running => "OpenRGB is still open. Please quit it completely, including its icon in the panel.".into(),
        Fault::Busy => "Another change is still being made.".into(),
        Fault::BadColor => "That is not a valid color.".into(),
        Fault::Failed(what) => what.clone(),
    }
}

impl LightView {
    pub fn new() -> Rc<Self> {
        let (home, saved) = (light::home(), light::saved());
        let lamps: Vec<Lamp> = if let Some(home) = &home { [&home.board, &home.ram].map(|name| Lamp::new(name, &saved)).into() }
            else { saved.iter().map(|(name, _)| Lamp { about: "Color saved".into(), ..Lamp::new(name, &saved) }).collect() };
        let model = home.map(|_| Model::new([hex(COLORS[0].1); 2]));
        let choice = adw::ToggleGroup::builder().css_classes(["seiten"]).homogeneous(false).visible(model.is_some()).build();
        for (name, title) in [("alles", "Everything"), ("0", PARTS[0]), ("1", PARTS[1])] { choice.add(adw::Toggle::builder().name(name).label(title).build()) }

        let grid = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true)
            .min_children_per_line(5).max_children_per_line(5).row_spacing(6).build();
        let mut buttons = vec![];
        let swatches = COLORS.map(|(name, value)| {
            let color = hex(value);
            let picture = Picture::new(56, 56, (color, value == COLORS[0].1), swatch);
            let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
            content.append(&picture.area);
            content.append(&gtk::Label::new(Some(name)));
            let button = gtk::Button::builder().child(&content).css_classes(["farbe"]).build();
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            grid.append(&button);
            buttons.push((button, color));
            (color, picture)
        }).into();
        let scale = |from: f64, to: f64, at: f64, class: &str, name: &str| {
            let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, from, to, 1.0);
            scale.set_value(at);
            scale.add_css_class(class);
            scale.update_property(&[gtk::accessible::Property::Label(name)]);
            scale
        };
        let (hue, level) = (scale(0.0, 359.0, 240.0, "farbton", "Hue"), scale(10.0, 100.0, 100.0, "helligkeit", "Brightness"));
        let spinner = adw::Spinner::builder().visible(false).build();
        let inner = gtk::Box::builder().spacing(10).halign(gtk::Align::Center).build();
        inner.append(&spinner);
        inner.append(&gtk::Label::new(Some("Apply")));
        let button = gtk::Button::builder().child(&inner).css_classes(["anwenden"]).build();
        let status = label("", &["leise"]);
        status.set_wrap(true);
        status.set_xalign(0.0);
        status.set_height_request(44);
        status.set_valign(gtk::Align::Start);

        let side = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).width_request(440)
            .valign(gtk::Align::Center).css_classes(["glas", "licht"]).build();
        let title = label("Lighting", &["urteil"]);
        for part in [title.upcast_ref::<gtk::Widget>(), choice.upcast_ref(), grid.upcast_ref(), label("Your own color", &["leise", "fett"]).upcast_ref(), hue.upcast_ref(),
            label("Brightness", &["leise", "fett"]).upcast_ref(), level.upcast_ref(), button.upcast_ref(), status.upcast_ref()] { side.append(part) }

        // Ohne Modell: erst suchen, dann die Liste
        let hint = label("", &["leise"]);
        hint.set_wrap(true);
        hint.set_max_width_chars(60);
        let find = gtk::Button::builder().label("Find lights").halign(gtk::Align::Start).css_classes(["anwenden", "suchen"]).build();
        let ask = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).halign(gtk::Align::Center).valign(gtk::Align::Center).build();
        for part in [label("Which lights do you have?", &["urteil"]).upcast_ref::<gtk::Widget>(), hint.upcast_ref(), find.upcast_ref()] { ask.append(part) }
        let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
        let again = gtk::Button::builder().label("Search again").halign(gtk::Align::Start).css_classes(["knopf"]).build();
        let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).valign(gtk::Align::Center).build();
        column.append(&list);
        column.append(&again);
        let scroll = gtk::ScrolledWindow::builder().child(&column).hscrollbar_policy(gtk::PolicyType::Never).build();
        let left = gtk::Stack::builder().hexpand(true).vexpand(true).build();
        left.add_named(&ask, Some("suche"));
        left.add_named(&scroll, Some("geraete"));

        let widget = gtk::Box::builder().spacing(24).css_classes(["seite"]).build();
        match &model { Some(model) => widget.append(&model.area), None => widget.append(&left) }
        widget.append(&side);

        let this = Rc::new(Self { widget, model, left, list, hint, search: [find, again], side, choice, cards: RefCell::default(), swatches, hue, level, button,
            spinner, status, lamps: RefCell::new(lamps), chosen: Cell::new(None), quiet: Cell::new(false) });
        for (button, color) in buttons {
            let weak = Rc::downgrade(&this);
            button.connect_clicked(move |_| if let Some(t) = weak.upgrade() { t.pick(color) });
        }
        let weak = Rc::downgrade(&this);
        this.hue.connect_value_changed(move |s| if let Some(t) = weak.upgrade().filter(|t| !t.quiet.get()) { t.pick(from_hue(s.value())) });
        let weak = Rc::downgrade(&this);
        this.level.connect_value_changed(move |s| if let Some(t) = weak.upgrade().filter(|t| !t.quiet.get()) { t.change(|tone| tone.1 = s.value()) });
        let weak = Rc::downgrade(&this);
        this.choice.connect_active_name_notify(move |c| if let Some(t) = weak.upgrade() { t.choose(c.active_name().and_then(|n| n.parse().ok())) });
        if let Some(model) = &this.model {
            let weak = Rc::downgrade(&this);
            *model.on_part.borrow_mut() = Some(Box::new(move |part: Part| if let Some(t) = weak.upgrade() { t.choose(Some(part as usize)) }));
        }
        let weak = Rc::downgrade(&this);
        this.button.connect_clicked(move |_| if let Some(t) = weak.upgrade() { t.apply() });
        for button in &this.search {
            let weak = Rc::downgrade(&this);
            button.connect_clicked(move |_| if let Some(t) = weak.upgrade() { t.look() });
        }
        this.fill();
        this
    }

    /// Fragt OpenRGB nach den Geräten
    fn look(self: &Rc<Self>) {
        let this = self.clone();
        for button in &self.search { button.set_sensitive(false) }
        set(&self.hint, "Asking OpenRGB. This takes a few seconds.");
        set(&self.status, "Asking OpenRGB. This takes a few seconds.");
        self.button.set_sensitive(false);
        glib::spawn_future_local(async move {
            let found = gio::spawn_blocking(light::look).await.unwrap_or(Err(Fault::Failed("Cancelled.".into())));
            this.found(found);
        });
    }

    pub fn found(self: &Rc<Self>, found: Result<Vec<Found>, Fault>) {
        for button in &self.search { button.set_sensitive(true) }
        self.button.set_sensitive(true);
        let problem = match &found {
            Err(fault) => Some(explain(fault)),
            Ok(found) if found.is_empty() => Some("OpenRGB found no lights. It may need extra permissions, see openrgb.org.".into()),
            Ok(_) => None,
        };
        if let Ok(found) = found {
            let mut old = self.lamps.take();
            let mut lamps: Vec<Lamp> = found.iter().map(|f| {
                let lamp = old.iter().position(|l| l.name == f.name).map_or_else(|| Lamp::new(&f.name, &[]), |i| old.remove(i));
                Lamp { about: about(f), usable: f.usable, ..lamp }
            }).collect();
            // Nur gemerkt, gerade nicht da
            lamps.extend(old.into_iter().filter(|l| l.applied.is_some()).map(|l| Lamp { about: "Not found right now".into(), usable: false, ..l }));
            self.lamps.replace(lamps);
            self.chosen.set(None);
            self.fill();
        }
        if let Some(problem) = problem {
            set(&self.hint, &problem);
            set(&self.status, &problem);
            class(&self.status, "fehler", true);
        }
    }

    /// Baut die Liste neu auf
    fn fill(self: &Rc<Self>) {
        if self.model.is_none() {
            while let Some(child) = self.list.first_child() { self.list.remove(&child) }
            let lamps = self.lamps.borrow();
            let mut rows: Vec<(Option<usize>, &str, &str, bool)> = lamps.iter().enumerate().map(|(i, l)| (Some(i), l.name.as_str(), l.about.as_str(), l.usable)).collect();
            if rows.iter().filter(|r| r.3).count() > 1 { rows.insert(0, (None, "Everything", "All lights in one color", true)) }
            let mut cards: Vec<Card> = vec![];
            for (lamp, name, about, usable) in rows {
                let picture = Picture::new(64, 64, [0.0; 3], glow);
                let title = label(name, &["name"]);
                title.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
                texts.append(&title);
                texts.append(&label(about, &["leise"]));
                let content = gtk::Box::builder().spacing(16).build();
                content.append(&picture.area);
                content.append(&texts);
                let button = gtk::ToggleButton::builder().child(&content).css_classes(["glas", "kachel", "lampe"]).sensitive(usable).build();
                button.update_property(&[gtk::accessible::Property::Label(&format!("{name}, {about}"))]);
                if let Some(first) = cards.first() { button.set_group(Some(&first.button)) }
                let weak = Rc::downgrade(self);
                button.connect_toggled(move |b| if let Some(t) = weak.upgrade().filter(|t| b.is_active() && !t.quiet.get()) { t.choose(lamp) });
                self.list.append(&button);
                cards.push(Card { button, lamp, picture });
            }
            // Bei nur einem Gerät gibt es kein „Everything“
            if cards.first().is_none_or(|c| c.lamp.is_some()) { self.chosen.set(lamps.iter().position(|l| l.usable)) }
            self.cards.replace(cards);
            self.left.set_visible_child_name(if lamps.is_empty() { "suche" } else { "geraete" });
            self.side.set_visible(lamps.iter().any(|l| l.usable));
            set(&self.hint, "Embercore asks OpenRGB what it can light up: mainboard, memory, fans, keyboard and more. Looking changes nothing.");
        }
        self.show();
    }

    pub fn choose(&self, lamp: Option<usize>) {
        if self.chosen.replace(lamp) != lamp { self.show() }
    }

    fn includes(&self, i: usize, lamp: &Lamp) -> bool {
        lamp.usable && self.chosen.get().is_none_or(|c| c == i)
    }

    pub fn pick(&self, tone: Rgb) {
        self.change(|t| t.0 = tone);
    }

    fn change(&self, edit: impl Fn(&mut (Rgb, f64))) {
        for (i, lamp) in self.lamps.borrow_mut().iter_mut().enumerate() {
            if !self.includes(i, lamp) { continue }
            edit(&mut lamp.tone);
            lamp.touched = true;
        }
        self.show();
    }

    /// Regler, Farbknöpfe, Liste und Modell auf den Stand des gewählten Teils bringen
    fn show(&self) {
        let lamps = self.lamps.borrow();
        let Some(first) = lamps.iter().enumerate().find(|(i, l)| self.includes(*i, l)).map(|(_, l)| l) else { return };
        let (tone, level) = first.tone;
        self.quiet.set(true);
        if let Some(hue) = hue_of(tone) { self.hue.set_value(hue) }
        self.level.set_value(level);
        if self.model.is_some() { self.choice.set_active_name(Some(&self.chosen.get().map_or("alles".into(), |c| c.to_string()))) }
        for card in &*self.cards.borrow() {
            card.picture.set(card.lamp.map_or(first.color(), |i| lamps[i].color()));
            if card.lamp == self.chosen.get() { card.button.set_active(true) }
        }
        self.quiet.set(false);
        self.level.set_sensitive(tone != [0.0; 3]);
        if let (Some(model), [case, ram, ..]) = (&self.model, &lamps[..]) { model.set([case.color(), ram.color()]) }
        for (color, picture) in &self.swatches { picture.set((*color, color.iter().zip(tone).all(|(a, b)| (a - b).abs() < 0.03))) }
        let same = lamps.iter().filter(|l| l.usable).all(|l| l.applied.as_ref() == Some(&l.code()));
        self.say(if same { "This is what you applied last." } else { "Preview. Only “Apply” changes the lights." });
    }

    fn say(&self, text: &str) {
        // Während OpenRGB arbeitet, bleibt dessen Stand stehen
        if self.button.is_sensitive() {
            set(&self.status, text);
            self.status.remove_css_class("fehler");
        }
    }

    /// Geschickt werden die gewählten Teile und alles, was seit dem letzten Mal geändert wurde
    pub fn wanted(&self) -> Vec<Color> {
        self.lamps.borrow().iter().enumerate().filter(|(i, l)| l.usable && (l.touched || self.includes(*i, l)))
            .map(|(_, l)| (l.name.clone(), l.code())).collect()
    }

    fn apply(self: &Rc<Self>) {
        let (this, wanted) = (self.clone(), self.wanted());
        set(&self.status, "OpenRGB is changing the lights. This takes a few seconds.");
        self.status.remove_css_class("fehler");
        self.button.set_sensitive(false);
        for button in &self.search { button.set_sensitive(false) }
        self.spinner.set_visible(true);
        for lamp in &mut *self.lamps.borrow_mut() { lamp.touched = false }
        glib::spawn_future_local(async move {
            let colors = wanted.clone();
            let result = gio::spawn_blocking(move || light::apply(&colors)).await.unwrap_or(Err(Fault::Failed("Cancelled.".into())));
            this.finish(&wanted, result);
        });
    }

    pub fn finish(&self, wanted: &[Color], result: Result<Done, Fault>) {
        self.button.set_sensitive(true);
        for button in &self.search { button.set_sensitive(true) }
        self.spinner.set_visible(false);
        let title = |name: &str| self.lamps.borrow().iter().zip(PARTS).find(|(l, _)| self.model.is_some() && l.name == name).map_or(name, |(_, part)| part).to_string();
        let text = match &result {
            Ok(done) => {
                let mut lines = vec![];
                // Die meisten Geräte lassen sich nicht zurücklesen
                if !done.set.is_empty() {
                    lines.push(if self.model.is_some() { "Done. Check that everything is lit.".to_string() }
                        else { "Done. If something stays dark, set its number of LEDs in OpenRGB once.".to_string() });
                }
                lines.extend(done.missed.iter().map(|(name, miss)| match miss {
                    Miss::Gone => format!("{}: OpenRGB did not find it.", title(name)),
                    Miss::NoMode => format!("{}: cannot show a single fixed color.", title(name)),
                    Miss::NoLeds => format!("{}: OpenRGB did not accept the number of LEDs, it may stay dark.", title(name)),
                    Miss::NotStatic => format!("{}: does not report the new color, it was probably not applied.", title(name)),
                }));
                lines.join("\n")
            }
            Err(fault) => explain(fault),
        };
        set(&self.status, &text);
        class(&self.status, "fehler", result.as_ref().map_or(true, |done| !done.missed.is_empty()));
        for lamp in &mut *self.lamps.borrow_mut() {
            let Some((_, color)) = wanted.iter().find(|w| w.0 == lamp.name) else { continue };
            match &result {
                Ok(done) if done.set.contains(&lamp.name) => lamp.applied = Some(color.clone()),
                Ok(_) => {}
                Err(_) => lamp.touched = true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hues() {
        assert_eq!(from_hue(0.0), [1.0, 0.0, 0.0]);
        assert_eq!(from_hue(120.0), [0.0, 1.0, 0.0]);
        assert_eq!(from_hue(240.0), [0.0, 0.0, 1.0]);
        for hue in [0.0, 17.0, 95.0, 181.0, 240.0, 359.0] { assert!((hue_of(from_hue(hue)).unwrap() - hue).abs() < 1e-6) }
        assert_eq!(hue_of([1.0; 3]), None);
    }

    #[test]
    fn saved_colors_come_back() {
        assert_eq!(tone_of("0000FF"), ([0.0, 0.0, 1.0], 100.0));
        assert_eq!(tone_of("000000"), ([0.0; 3], 100.0));
        for code in ["805A00", "1A0000", "33CC7F", "FFFFFF"] {
            let (tone, level) = tone_of(code);
            assert_eq!(tone.map(|c| format!("{:02X}", (c * level / 100.0 * 255.0).round() as u8)).concat(), code);
        }
    }
}
