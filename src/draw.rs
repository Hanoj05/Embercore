//! Alles Gemalte: Verlauf, Ringe, Balken, Kerne, Lüfter und der Hintergrund. Farben: Gruvbox Material.

use adw::prelude::*;
use gtk::cairo::{Context, LineCap, LinearGradient, RadialGradient};
use gtk::{gdk, gdk_pixbuf, gio};
use std::cell::RefCell;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

pub type Rgb = [f64; 3];

pub const fn hex(v: u32) -> Rgb {
    [(v >> 16 & 255) as f64 / 255.0, (v >> 8 & 255) as f64 / 255.0, (v & 255) as f64 / 255.0]
}

pub const INK: Rgb = hex(0xddc7a1);
pub const GREEN: Rgb = hex(0xa9b665);
pub const YELLOW: Rgb = hex(0xd8a657);
pub const ORANGE: Rgb = hex(0xe78a4e);
pub const RED: Rgb = hex(0xea6962);
pub const BLUE: Rgb = hex(0x7daea3);
pub const PINK: Rgb = hex(0xd3869b);
const GREY: Rgb = hex(0x928374);
/// Farben der größten Apps
pub const SLOTS: [Rgb; 7] = [ORANGE, GREEN, BLUE, YELLOW, PINK, hex(0x89b482), RED];

/// Je voller, desto wärmer
pub fn heat(share: f64) -> Rgb {
    match share { s if s > 0.85 => RED, s if s > 0.62 => ORANGE, s if s > 0.42 => YELLOW, _ => GREEN }
}

/// Farbe einer Temperatur; 70 °C unter Last sind für beide Chips normal
pub fn warmth(celsius: f64) -> Rgb {
    match celsius { c if c >= 90.0 => RED, c if c >= 78.0 => ORANGE, c if c >= 60.0 => YELLOW, _ => GREEN }
}

pub fn slot(slot: Option<usize>) -> Rgb {
    slot.map_or(GREY, |i| SLOTS[i])
}

/// Eine Zeichenfläche mit ihrem Zustand; malt nur neu, wenn der sich ändert
pub struct Picture<T> {
    pub area: gtk::DrawingArea,
    state: Rc<RefCell<T>>,
}

impl<T: PartialEq + 'static> Picture<T> {
    pub fn new(width: i32, height: i32, state: T, paint: fn(&Context, f64, f64, &T)) -> Self {
        let state = Rc::new(RefCell::new(state));
        let area = gtk::DrawingArea::builder().content_width(width).content_height(height)
            .accessible_role(gtk::AccessibleRole::Presentation).build();
        let shared = state.clone();
        area.set_draw_func(move |_, cr, w, h| paint(cr, w as f64, h as f64, &shared.borrow()));
        Self { area, state }
    }

    pub fn set(&self, state: T) {
        if *self.state.borrow() != state {
            self.state.replace(state);
            self.area.queue_draw();
        }
    }
}

fn ink(cr: &Context, c: Rgb, alpha: f64) {
    cr.set_source_rgba(c[0], c[1], c[2], alpha);
}

fn pill(cr: &Context, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    let r = radius.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, PI * 1.5);
    cr.close_path();
    let _ = cr.fill();
}

/// Ein Strich im Verlauf: Höhe 0 bis 1, Farbe, Anteil der hervorgehobenen App
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick { pub share: f64, pub color: Rgb, pub part: Option<f64> }

#[derive(Default, PartialEq)]
pub struct History {
    /// Älteste zuerst; `None`: da lief Embercore noch nicht
    pub ticks: Vec<Option<Tick>>,
    /// Farbe der hervorgehobenen App
    pub part: Option<Rgb>,
    pub cursor: Option<usize>,
}

pub fn history(cr: &Context, w: f64, h: f64, s: &History) {
    let step = w / s.ticks.len().max(1) as f64;
    let width = (step * 0.66).max(1.0);
    if h > 100.0 {
        ink(cr, INK, 0.10);
        for y in [0.0, h / 2.0, h - 1.0] { cr.rectangle(0.0, y, w, 1.0) }
        let _ = cr.fill();
    }
    for (i, tick) in s.ticks.iter().enumerate() {
        let x = i as f64 * step + (step - width) / 2.0;
        let Some(tick) = tick else {
            ink(cr, INK, 0.13);
            pill(cr, x, h - width, width, width, width);
            continue;
        };
        // Was nach dem gezeigten Moment kam, tritt zurück
        let alpha = if s.cursor.is_some_and(|c| i > c) { 0.32 } else { 1.0 };
        let high = (h * tick.share.min(1.0)).max(width);
        let [r, g, b] = tick.color;
        let fade = LinearGradient::new(0.0, 0.0, 0.0, h);
        let alpha_here = if s.part.is_some() { alpha * 0.45 } else { alpha };
        fade.add_color_stop_rgba(0.0, r, g, b, alpha_here);
        fade.add_color_stop_rgba(1.0, r, g, b, alpha_here * 0.5);
        let _ = cr.set_source(&fade);
        pill(cr, x, h - high, width, high, width);
        if let (Some(color), Some(part)) = (s.part, tick.part.filter(|p| *p > 0.0)) {
            let high = (h * part.min(1.0)).max(width).min(high);
            ink(cr, color, alpha);
            pill(cr, x, h - high, width, high, width);
        }
    }
    if let Some(c) = s.cursor {
        ink(cr, INK, 1.0);
        pill(cr, (c as f64 + 0.5) * step - 1.0, 0.0, 2.0, h, 1.0);
    }
}

fn arc(cr: &Context, w: f64, h: f64, thick: f64, share: f64, color: Rgb) {
    let r = w.min(h) / 2.0 - thick / 2.0;
    cr.set_line_width(thick);
    cr.set_line_cap(LineCap::Round);
    ink(cr, INK, 0.12);
    cr.new_sub_path();
    cr.arc(w / 2.0, h / 2.0, r, 0.0, TAU);
    let _ = cr.stroke();
    if share > 0.004 {
        ink(cr, color, 1.0);
        cr.arc(w / 2.0, h / 2.0, r, -PI / 2.0, -PI / 2.0 + TAU * share.min(1.0));
        let _ = cr.stroke();
    }
}

/// Anteil und Farbe
pub fn ring(cr: &Context, w: f64, h: f64, (share, color): &(f64, Rgb)) {
    arc(cr, w, h, w.min(h) * 0.12, *share, *color);
}

/// Anteil und Farbe
pub fn bar(cr: &Context, w: f64, h: f64, (share, color): &(f64, Rgb)) {
    let y = h / 2.0 - 6.0;
    ink(cr, INK, 0.10);
    pill(cr, 0.0, y, w, 12.0, 6.0);
    if w * share >= 1.0 {
        ink(cr, *color, 1.0);
        pill(cr, 0.0, y, (w * share.min(1.0)).max(12.0), 12.0, 6.0);
    }
}

#[allow(clippy::ptr_arg)] // so reicht `Picture` seinen Zustand weiter
pub fn cores(cr: &Context, w: f64, h: f64, loads: &Vec<f64>) {
    let step = w / loads.len().max(1) as f64;
    let width = (step * 0.62).min(12.0);
    for (i, load) in loads.iter().enumerate() {
        let (x, share) = (i as f64 * step + (step - width) / 2.0, load / 100.0);
        ink(cr, INK, 0.12);
        pill(cr, x, 0.0, width, h, 5.0);
        ink(cr, heat(share), 1.0);
        let high = (h * share.min(1.0)).max(width.min(5.0));
        pill(cr, x, h - high, width, high, 5.0);
    }
}

#[derive(PartialEq)]
pub struct Rotor { pub share: f64, pub color: Rgb, pub pump: bool, pub still: bool }

/// Lüfter oder Pumpe, außen herum die Ansteuerung in Prozent
pub fn rotor(cr: &Context, w: f64, h: f64, s: &Rotor) {
    arc(cr, w, h, 9.0, s.share, s.color);
    let r = w.min(h) / 2.0 - 18.0;
    let _ = cr.save();
    cr.translate(w / 2.0, h / 2.0);
    blades(cr, r, if s.still { GREY } else { s.color }, if s.still { 0.35 } else { 0.8 }, if s.pump { 6 } else { 7 }, s.pump);
    let _ = cr.restore();
}

fn blades(cr: &Context, r: f64, color: Rgb, alpha: f64, count: u32, pump: bool) {
    ink(cr, color, alpha);
    for i in 0..count {
        let _ = cr.save();
        cr.rotate(TAU * i as f64 / count as f64);
        if pump {
            cr.set_line_width(r * 0.13);
            cr.set_line_cap(LineCap::Round);
            cr.move_to(r * 0.36, 0.0);
            cr.curve_to(r * 0.6, 0.0, r * 0.8, r * 0.18, r * 0.86, r * 0.42);
            let _ = cr.stroke();
        } else {
            // Schaufel: an der Nabe schmal, nach außen breiter und nach vorn gebogen, außen vom Kreis begrenzt
            let at = |radius: f64, angle: f64| (r * radius * angle.cos(), r * radius * angle.sin());
            let ((x1, y1), (x2, y2), (x3, y3)) = (at(0.50, 0.02), at(0.80, 0.22), at(1.0, 0.62));
            cr.arc(0.0, 0.0, r * 0.28, -0.25, 0.30);
            cr.curve_to(x1 * 1.05, y1 + r * 0.22, x2, y2 + r * 0.22, x3, y3);
            cr.arc_negative(0.0, 0.0, r, 0.62, -0.02);
            let ((x1, y1), (x2, y2), (x3, y3)) = (at(0.80, -0.22), at(0.50, -0.36), at(0.28, -0.25));
            cr.curve_to(x1, y1, x2, y2, x3, y3);
            cr.close_path();
            let _ = cr.fill();
        }
        let _ = cr.restore();
    }
    cr.new_sub_path();
    cr.arc(0.0, 0.0, r * 0.22, 0.0, TAU);
    let _ = cr.fill();
}

/// Runder Farbknopf und ob er gewählt ist
pub fn swatch(cr: &Context, w: f64, h: f64, (color, chosen): &(Rgb, bool)) {
    let r = w.min(h) / 2.0;
    if *chosen {
        ink(cr, INK, 1.0);
        cr.set_line_width(3.0);
        cr.arc(w / 2.0, h / 2.0, r - 1.5, 0.0, TAU);
        let _ = cr.stroke();
    }
    ink(cr, *color, 1.0);
    cr.arc(w / 2.0, h / 2.0, r - 7.0, 0.0, TAU);
    let _ = cr.fill_preserve();
    ink(cr, INK, 0.25);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

/// Ein leuchtender Punkt in seiner Farbe, ausgeschaltet nur ein matter Ring
pub fn glow(cr: &Context, w: f64, h: f64, color: &Rgb) {
    let (x, y, r) = (w / 2.0, h / 2.0, w.min(h) / 2.0);
    let power = color.iter().copied().fold(0.0, f64::max);
    let [red, green, blue] = *color;
    let halo = RadialGradient::new(x, y, r * 0.3, x, y, r);
    halo.add_color_stop_rgba(0.0, red, green, blue, 0.55 * power);
    halo.add_color_stop_rgba(1.0, red, green, blue, 0.0);
    let _ = cr.set_source(&halo);
    let _ = cr.paint();
    let core = RadialGradient::new(x, y, 0.0, x, y, r * 0.5);
    let bright = color.map(|c| c + (1.0 - c) * 0.55 * power);
    core.add_color_stop_rgb(0.0, bright[0], bright[1], bright[2]);
    core.add_color_stop_rgb(1.0, red, green, blue);
    let _ = cr.set_source(&core);
    cr.arc(x, y, r * 0.5, 0.0, TAU);
    let _ = cr.fill_preserve();
    ink(cr, INK, 0.25);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

/// Das Hintergrundbild des Schreibtischs, stark verkleinert und weichgezeichnet. Einmal gerechnet, kostet danach nichts.
pub fn backdrop() -> Option<gdk::Texture> {
    #[cfg(feature = "pruefung")]
    if let Ok(path) = std::env::var("EMBERCORE_WAND") { return blurred(path.into()) }
    let settings = gio::SettingsSchemaSource::default()?.lookup("org.gnome.desktop.background", true)
        .map(|_| gio::Settings::new("org.gnome.desktop.background"))?;
    blurred(gio::File::for_uri(&settings.string("picture-uri-dark")).path()?)
}

fn blurred(path: std::path::PathBuf) -> Option<gdk::Texture> {
    let small = gdk_pixbuf::Pixbuf::from_file_at_scale(path, 160, 100, false).ok()?;
    let (w, h, n, stride) = (160usize, 100usize, small.n_channels() as usize, small.rowstride() as usize);
    let raw = small.read_pixel_bytes();
    let mut px: Vec<Rgb> = (0..w * h).map(|i| [0, 1, 2].map(|c| raw[i / w * stride + i % w * n + c] as f64)).collect();
    // Drei Kastenfilter hintereinander sehen aus wie ein Gaußfilter
    for _ in 0..3 {
        for (dx, dy) in [(1i32, 0i32), (0, 1)] {
            px = (0..w * h).map(|i| {
                let near = (-5..=5).map(|k: i32| {
                    let x = (i as i32 % w as i32 + dx * k).clamp(0, w as i32 - 1);
                    let y = (i as i32 / w as i32 + dy * k).clamp(0, h as i32 - 1);
                    px[(y * w as i32 + x) as usize]
                });
                near.fold([0.0; 3], |a, b| [a[0] + b[0] / 11.0, a[1] + b[1] / 11.0, a[2] + b[2] / 11.0])
            }).collect();
        }
    }
    // Abgedunkelt und ins Warme gezogen, damit Schrift auf jedem Bild lesbar bleibt
    let base = hex(0x1d2021).map(|c| c * 255.0);
    let bytes: Vec<u8> = px.iter().flat_map(|p| [0, 1, 2].map(|c| (base[c] * 0.5 + p[c] * 0.72 * INK[c]) as u8)).collect();
    Some(gdk::MemoryTexture::new(w as i32, h as i32, gdk::MemoryFormat::R8g8b8, &gtk::glib::Bytes::from_owned(bytes), w * 3).upcast())
}
