//! Das 3D-Modell des PCs: fertig gerenderte Blickwinkel, die hier in den gewählten Lichtfarben zusammengesetzt werden.
//! Wie `modell/pc.dat` entsteht, steht in `modell/packen.py`.

use crate::draw::Rgb;
use adw::prelude::*;
use gtk::{cairo, gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

static DATA: &[u8] = include_bytes!("../modell/pc.dat");
/// So viele Bildpunkte ziehen am Bild drehen einen Blickwinkel weiter
const PULL: f64 = 16.0;

/// Eine Lichtgruppe, die eine eigene Farbe haben kann
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part { Case, Ram }

struct Frame {
    size: usize,
    /// Rechner ohne Licht, schon mit der Deckkraft verrechnet
    base: Vec<u8>,
    alpha: Vec<u8>,
    /// Rot: Kühlblock, Grün: Lüfter, Blau: RAM
    light: Vec<u8>,
}

pub fn frames() -> usize {
    u32::from_le_bytes(DATA[..4].try_into().expect("vier Bytes")) as usize
}

/// shortcut: drei RGB-Puffer je Blickwinkel, die Deckkraft bräuchte nur einen Kanal
fn load(index: usize) -> Frame {
    let mut at = 4;
    let mut next = || {
        let length = u32::from_le_bytes(DATA[at..at + 4].try_into().expect("vier Bytes")) as usize;
        at += 4 + length;
        &DATA[at - length..at]
    };
    for _ in 0..index * 3 { next(); }
    let mut size = 0;
    let [base, alpha, light] = [next(), next(), next()].map(|bytes| {
        let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)).expect("pc.dat is damaged");
        let mut loader = gdk::TextureDownloader::new(&texture);
        loader.set_format(gdk::MemoryFormat::R8g8b8);
        size = texture.width() as usize;
        let (pixels, stride) = loader.download_bytes();
        assert_eq!(stride, size * 3, "rows without gaps");
        pixels.to_vec()
    });
    Frame { size, base, alpha, light }
}

impl Frame {
    fn compose(&self, case: Rgb, ram: Rgb) -> cairo::ImageSurface {
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, self.size as i32, self.size as i32).expect("Bildspeicher");
        let stride = surface.stride() as usize;
        {
            let mut out = surface.data().expect("Bildspeicher");
            for (y, row) in out.chunks_exact_mut(stride).enumerate() {
                for x in 0..self.size {
                    let i = (y * self.size + x) * 3;
                    let [aio, fans, bars] = [0, 1, 2].map(|c| self.light[i + c] as f32 / 255.0);
                    let power = |tone: Rgb| tone.iter().copied().fold(0.0, f64::max) as f32;
                    // Je Lichtgruppe: Farbe, Stärke und ein heller Kern wie bei einer echten LED
                    let sources = [(case, (aio + fans).min(1.0)), (ram, bars)].map(|(tone, amount)| {
                        (tone, amount, (amount - 0.8).max(0.0) * 0.7 * power(tone))
                    });
                    // Wo es leuchtet, tritt das Studiolicht zurück, sonst würde Blau auf den hellen Schaufeln zu Lila
                    let calm = 1.0 - 0.85 * sources.iter().map(|(tone, amount, _)| amount * power(*tone)).sum::<f32>().min(1.0);
                    let mut top = self.alpha[i];
                    let mut px = [0u8; 3];
                    for c in 0..3 {
                        let glow = sources.iter().map(|(tone, amount, core)| tone[c] as f32 * amount + (1.0 - tone[c] as f32) * core).sum::<f32>().min(1.0);
                        px[c] = 255 - ((255.0 - self.base[i + c] as f32 * calm) * (1.0 - glow)) as u8;
                        top = top.max(px[c]);
                    }
                    row[x * 4..x * 4 + 4].copy_from_slice(&u32::from_be_bytes([top, px[0], px[1], px[2]]).to_ne_bytes());
                }
            }
        }
        surface
    }

    fn part_at(&self, x: usize, y: usize) -> Option<Part> {
        let i = (y * self.size + x) * 3;
        let [aio, fans, bars] = [0, 1, 2].map(|c| self.light[i + c]);
        let case = aio.max(fans);
        (case.max(bars) > 90).then_some(if bars > case { Part::Ram } else { Part::Case })
    }
}

type OnPart = Box<dyn Fn(Part)>;

pub struct Model {
    pub area: gtk::DrawingArea,
    pub on_part: RefCell<Option<OnPart>>,
    index: Cell<usize>,
    colors: Cell<[Rgb; 2]>,
    frame: RefCell<Option<Frame>>,
    image: RefCell<Option<cairo::ImageSurface>>,
}

impl Model {
    pub fn new(colors: [Rgb; 2]) -> Rc<Self> {
        let area = gtk::DrawingArea::builder().content_width(440).content_height(440).hexpand(true).vexpand(true).focusable(true)
            .accessible_role(gtk::AccessibleRole::Img).tooltip_text("Drag to turn the PC, click a light to select it").css_classes(["verlauf"]).build();
        area.update_property(&[gtk::accessible::Property::Label("3D model of your PC in the chosen colors, the arrow keys turn it")]);
        let this = Rc::new(Self { area, on_part: RefCell::default(), index: Cell::new(frames() / 4), colors: Cell::new(colors),
            frame: RefCell::default(), image: RefCell::default() });
        let weak = Rc::downgrade(&this);
        this.area.set_draw_func(move |_, cr, w, h| if let Some(t) = weak.upgrade() { t.paint(cr, w as f64, h as f64) });

        let (drag, start) = (gtk::GestureDrag::new(), Rc::new(Cell::new(0)));
        let (weak, from) = (Rc::downgrade(&this), start.clone());
        drag.connect_drag_begin(move |_, _, _| if let Some(t) = weak.upgrade() { from.set(t.index.get()); t.area.grab_focus(); });
        let weak = Rc::downgrade(&this);
        drag.connect_drag_update(move |_, dx, _| if let Some(t) = weak.upgrade() { t.turn_to(start.get() as f64 - dx / PULL) });
        let weak = Rc::downgrade(&this);
        drag.connect_drag_end(move |g, dx, dy| {
            let (Some(t), Some((x, y))) = (weak.upgrade(), g.start_point()) else { return };
            if dx.hypot(dy) < 5.0 && let (Some(part), Some(f)) = (t.part_under(x, y), &*t.on_part.borrow()) { f(part) }
        });
        this.area.add_controller(drag);
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&this);
        motion.connect_motion(move |_, x, y| if let Some(t) = weak.upgrade() {
            t.area.set_cursor_from_name(Some(if t.part_under(x, y).is_some() { "pointer" } else { "grab" }));
        });
        this.area.add_controller(motion);
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&this);
        keys.connect_key_pressed(move |_, key, _, _| {
            let (Some(t), Some(step)) = (weak.upgrade(), match key { gdk::Key::Left => Some(-1.0), gdk::Key::Right => Some(1.0), _ => None })
                else { return glib::Propagation::Proceed };
            t.turn_to(t.index.get() as f64 + step);
            glib::Propagation::Stop
        });
        this.area.add_controller(keys);
        this
    }

    pub fn turn_to(&self, index: f64) {
        let index = index.round().clamp(0.0, frames() as f64 - 1.0) as usize;
        if self.index.replace(index) != index {
            self.frame.replace(None);
            self.redraw();
        }
    }

    pub fn set(&self, colors: [Rgb; 2]) {
        if self.colors.replace(colors) != colors { self.redraw() }
    }

    fn redraw(&self) {
        self.image.replace(None);
        self.area.queue_draw();
    }

    /// Lage des Bilds in der Fläche: Kantenlänge, links, oben
    fn place(&self) -> (f64, f64, f64) {
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        (w.min(h), (w - w.min(h)) / 2.0, (h - w.min(h)) / 2.0)
    }

    pub fn part_under(&self, x: f64, y: f64) -> Option<Part> {
        let (edge, left, top) = self.place();
        let (x, y) = ((x - left) / edge, (y - top) / edge);
        let frame = self.frame.borrow();
        let frame = frame.as_ref().filter(|_| (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y))?;
        frame.part_at((x * frame.size as f64) as usize, (y * frame.size as f64) as usize)
    }

    /// Gezeichnet wird erst, wenn die Seite zu sehen ist; vorher kostet das Modell nichts
    fn paint(&self, cr: &cairo::Context, _: f64, _: f64) {
        let mut frame = self.frame.borrow_mut();
        let frame = frame.get_or_insert_with(|| load(self.index.get()));
        let [case, ram] = self.colors.get();
        let mut image = self.image.borrow_mut();
        let image = image.get_or_insert_with(|| frame.compose(case, ram));
        let (edge, left, top) = self.place();
        cr.translate(left, top);
        cr.scale(edge / frame.size as f64, edge / frame.size as f64);
        let _ = cr.set_source_surface(&*image, 0.0, 0.0);
        let _ = cr.paint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_each_part() {
        // Vier Punkte: Kühlblock, RAM, beides aus, Rechner ohne Licht
        let f = Frame { size: 2, base: vec![0; 12], alpha: [[0; 3], [0; 3], [0; 3], [255; 3]].concat(),
            light: [[180, 0, 0], [0, 0, 180], [0; 3], [0; 3]].concat() };
        let mut image = f.compose([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let stride = image.stride() as usize;
        let data = image.data().unwrap();
        let px = |x: usize, y: usize| u32::from_ne_bytes(data[y * stride + x * 4..y * stride + x * 4 + 4].try_into().unwrap()).to_be_bytes();
        let ([a, r, g, _], [_, r2, g2, _]) = (px(0, 0), px(1, 0));
        assert!(a == r && r > 170 && g == 0 && r2 == 0 && g2 > 170, "{:?} {:?}", px(0, 0), px(1, 0));
        assert_eq!((px(0, 1), px(1, 1)), ([0; 4], [255, 0, 0, 0]));
        assert_eq!([(0, 0), (1, 0), (0, 1)].map(|(x, y)| f.part_at(x, y)), [Some(Part::Case), Some(Part::Ram), None]);
    }

    #[test]
    fn data_is_complete() {
        assert!(frames() >= 9);
        let start = std::time::Instant::now();
        let last = load(frames() - 1);
        last.compose([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        println!("Blickwinkel laden und färben: {:?}", start.elapsed());
        assert!(last.size >= 600 && [&last.base, &last.alpha, &last.light].iter().all(|p| p.len() == last.size * last.size * 3));
    }
}
