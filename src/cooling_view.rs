//! Die Seite „Kühlung“: Temperaturen, Lüfter und Pumpe, oder ein Hinweis, was fehlt.

use crate::cooling::{Cooling, Fan, Trouble, token_file};
use crate::draw::{BLUE, GREEN, Picture, RED, Rgb, Rotor, ring, rotor, warmth};
use crate::table::{label, set};
use adw::prelude::*;
use std::cell::RefCell;

struct Card {
    card: gtk::Box,
    picture: Picture<Rotor>,
    name: gtk::Label,
    value: gtk::Label,
    duty: gtk::Label,
}

pub struct CoolingView {
    pub widget: gtk::Stack,
    temps: [(Picture<(f64, Rgb)>, gtk::Label); 2],
    flows: [gtk::FlowBox; 2],
    cards: [RefCell<Vec<Card>>; 2],
    title: gtk::Label,
    hint: gtk::Label,
}

fn column(children: &[&gtk::Label]) -> gtk::Box {
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
    for child in children { column.append(*child) }
    column
}

impl Card {
    fn new() -> Self {
        let picture = Picture::new(112, 112, Rotor { share: 0.0, color: GREEN, pump: false, still: false }, rotor);
        let [name, value, duty] = [&["leise", "fett"][..], &["zahl", "gross"], &["zahl"]].map(|c| label("", c));
        let card = gtk::Box::builder().spacing(20).css_classes(["glas", "karte"]).build();
        card.append(&picture.area);
        card.append(&column(&[&name, &value, &duty]));
        Self { card, picture, name, value, duty }
    }

    fn show(&self, fan: &Fan) {
        let still = fan.rpm == Some(0);
        set(&self.name, &fan.name);
        set(&self.value, &match fan.rpm {
            Some(0) if fan.alarm => "Not spinning!".into(),
            Some(0) => "stopped".into(),
            Some(rpm) => format!("{rpm} rpm"),
            None => "no speed reading".into(),
        });
        set(&self.duty, &fan.duty.map_or(String::new(), |d| format!("driven at {d:.0}%")));
        let pump = fan.name.to_lowercase().contains("pump");
        let color = if fan.alarm { RED } else if pump { BLUE } else { GREEN };
        self.picture.set(Rotor { share: fan.duty.unwrap_or(0.0) / 100.0, color, pump, still });
        if fan.alarm { self.card.add_css_class("alarm") } else { self.card.remove_css_class("alarm") }
    }
}

impl CoolingView {
    pub fn new() -> Self {
        let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["seite"]).build();
        let row = gtk::Box::builder().spacing(16).homogeneous(true).build();
        let temps = ["Processor", "Graphics card"].map(|name| {
            let (picture, value) = (Picture::new(112, 112, (0.0, GREEN), ring), label("–", &["zahl", "riesig"]));
            let line = gtk::Box::builder().spacing(24).css_classes(["glas", "karte"]).build();
            line.append(&picture.area);
            line.append(&column(&[&label(name, &["leise", "fett"]), &value]));
            row.append(&line);
            (picture, value)
        });
        body.append(&row);
        let flows = ["In the case", "On the graphics card, which controls them itself"].map(|name| {
            let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true)
                .min_children_per_line(2).max_children_per_line(3).column_spacing(16).row_spacing(16).build();
            body.append(&label(name, &["leise", "fett", "gruppe"]));
            body.append(&flow);
            flow
        });
        let scroll = gtk::ScrolledWindow::builder().child(&body).hscrollbar_policy(gtk::PolicyType::Never).build();

        let (title, hint) = (label("", &["urteil"]), label("", &["leise"]));
        for l in [&title, &hint] { l.set_wrap(true) }
        hint.set_max_width_chars(80);
        hint.set_selectable(true);
        hint.set_focusable(false);
        let trouble = column(&[&title, &hint]);
        trouble.set_spacing(10);
        trouble.set_halign(gtk::Align::Center);
        let widget = gtk::Stack::builder().vexpand(true).build();
        widget.add_named(&trouble, Some("hinweis"));
        widget.add_named(&scroll, Some("werte"));
        let this = Self { widget, temps, flows, cards: Default::default(), title, hint };
        this.notice("One moment", "Asking CoolerControl.");
        this
    }

    fn notice(&self, title: &str, hint: &str) {
        set(&self.title, title);
        set(&self.hint, hint);
        self.widget.set_visible_child_name("hinweis");
    }

    pub fn show(&self, state: &Result<Cooling, Trouble>) {
        let file = token_file().display().to_string();
        let cooling = match state {
            Ok(cooling) => cooling,
            Err(Trouble::Unreachable) => return self.notice("CoolerControl cannot be reached",
                "Embercore keeps asking. The fans are controlled by CoolerControl or the mainboard, not by Embercore.\nTo check: systemctl status coolercontrold\nGet CoolerControl: https://docs.coolercontrol.org"),
            Err(Trouble::NoToken) => return self.notice("CoolerControl needs an access token",
                &format!("In CoolerControl, create a token without “Write Access” under Access → Access Tokens. Paste it into this file and save, Embercore notices it by itself:\n{file}")),
            Err(Trouble::OpenToken) => return self.notice("Others can read the token file",
                &format!("Embercore only uses it once nobody but you can read it:\nchmod 600 {file}")),
            Err(Trouble::Refused) => return self.notice("CoolerControl rejects the token",
                &format!("It may have expired or been deleted. Create a new one and put it here:\n{file}")),
            Err(Trouble::Strange(what)) => return self.notice("Unexpected answer from CoolerControl", what),
        };
        for ((picture, value), temp) in self.temps.iter().zip([cooling.cpu, cooling.gpu]) {
            set(value, &temp.map_or("–".into(), |t| format!("{t:.0} °C")));
            picture.set((temp.unwrap_or(0.0) / 100.0, warmth(temp.unwrap_or(0.0))));
        }
        for ((flow, cards), fans) in self.flows.iter().zip(&self.cards).zip([&cooling.fans, &cooling.gpu_fans]) {
            let mut cards = cards.borrow_mut();
            while cards.len() < fans.len() {
                let card = Card::new();
                flow.append(&card.card);
                cards.push(card);
            }
            for (i, card) in cards.iter().enumerate() {
                if let Some(child) = card.card.parent() { child.set_visible(i < fans.len()) }
                if let Some(fan) = fans.get(i) { card.show(fan) }
            }
        }
        self.widget.set_visible_child_name("werte");
    }

    /// Etwas steht, obwohl es laufen soll, oder ist sehr heiß
    pub fn alarm(state: &Result<Cooling, Trouble>) -> bool {
        state.as_ref().is_ok_and(|c| c.fans.iter().any(|f| f.alarm)
            || [c.cpu, c.gpu].into_iter().flatten().any(|t| t >= 95.0))
    }
}
