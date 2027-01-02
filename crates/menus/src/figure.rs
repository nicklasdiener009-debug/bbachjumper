//! The player as they look and what they wear: layers made by `assets/source/models/fine/figure_pictures.py`,
//! the skin and the cloth in the colours of `ff_api::Look`.

use crate::look::{read_png, rgb};
use egui::{pos2, vec2, Color32, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// The colours to choose from, in the order of `ff_api::Look`. `FFPeople` in the engine paints
/// with the same ones; the first of each list is the model as it was painted.
pub const SKIN: [u32; 5] = [0xC08A68, 0xD9A98A, 0xA8704C, 0x7E4F35, 0x57372A];
pub const DYE: [u32; 6] = [0x8A7A5C, 0x6E2A22, 0x2E4A63, 0x3F5A34, 0x8C6A24, 0x4A3550];
pub const HAIR: [u32; 5] = [0x553C27, 0x27211D, 0x865530, 0xA2865D, 0x959390];
/// The colours in which the pictures of hair and cloth were made, without a hue, so that all others can be laid over them.
const PALE: u32 = 0x898989;
const LINEN: u32 = 0x7B7B7B;
/// The faces of men, on which a beard grows.
pub const BEARDED: [u8; 3] = [0, 2, 3];

macro_rules! layers {
    ($folder:literal $($name:literal)*) => { &[$(($name, include_bytes!(concat!("../art/", $folder, "/", $name, ".png")) as &[u8])),*] };
}
type Pictures = &'static [(&'static str, &'static [u8])];
const BUST: Pictures = layers!["bust" "whole" "cloth" "cap" "face_0" "tone_0" "face_1" "tone_1" "face_2" "tone_2" "face_3" "tone_3" "face_4" "tone_4" "hair_0" "hair_1" "hair_2"
    "hair_3" "hair_4" "hair_cap" "beard_1" "beard_2" "beard_3"
    "smith" "smith_cloth" "smith_face" "smith_tone" "smith_hair" "smith_cap"
    "wright" "wright_cloth" "wright_face" "wright_tone" "wright_hair" "wright_cap"];
const LAYERS: Pictures = layers!["figure" "whole" "skin" "cloth" "cap" "face_0" "tone_0" "face_1" "tone_1" "face_2" "tone_2" "face_3" "tone_3" "face_4" "tone_4" "hair_0" "hair_1" "hair_2"
    "hair_3" "hair_4" "hair_cap" "beard_1" "beard_2" "beard_3" "padded_head" "padded_body" "padded_limbs"
    "riveted_head" "riveted_body" "riveted_limbs" "plate_head" "plate_body" "plate_limbs"
    "smith" "smith_skin" "smith_cloth" "smith_face" "smith_tone" "smith_hair" "smith_cap" "smith_field"
    "smith_padded_head" "smith_padded_body" "smith_padded_limbs" "smith_riveted_head" "smith_riveted_body" "smith_riveted_limbs" "smith_plate_head" "smith_plate_body" "smith_plate_limbs" "smith_liner_body" "smith_liner_limbs"
    "wright" "wright_skin" "wright_cloth" "wright_face" "wright_tone" "wright_hair" "wright_cap" "wright_field"
    "wright_padded_head" "wright_padded_body" "wright_padded_limbs" "wright_riveted_head" "wright_riveted_body" "wright_riveted_limbs" "wright_plate_head" "wright_plate_body" "wright_plate_limbs" "wright_liner_body" "wright_liner_limbs"];
/// What the layers of each choice of `figure` begin with; the first is put together from its choices.
const FIGURES: [&str; 3] = ["", "smith", "wright"];
const MAKES: [&str; 4] = ["", "padded", "riveted", "plate"];

struct Layer {
    at: Vec2,
    size: Vec2,
    /// How light it was painted, for the two that get a colour.
    tone: [f32; 3],
    /// Read when it is first seen, at full and at half size.
    sizes: RefCell<Option<[TextureHandle; 2]>>,
}

/// So much nearer the figure can be brought at most.
const NEAREST: f32 = 2.4;

/// How near somebody looks at a figure, and at which part of it. The default is the whole figure.
#[derive(Clone, Copy, Default, Debug)]
pub struct Close {
    /// Times larger than the whole figure; below 1 counts as 1.
    near: f32,
    /// What is in the middle of the window, away from the middle of the figure, as a part of the figure.
    shift: Vec2,
}

impl Close {
    pub fn near(&self) -> f32 {
        self.near.clamp(1.0, NEAREST)
    }

    /// Where the whole figure is painted, of which `window` shows its part.
    pub fn place(&self, window: Rect) -> Rect {
        let size = window.size() * self.near();
        Rect::from_center_size(window.center() - self.shift * size, size)
    }

    /// The wheel over `at`: what is under the pointer stays there. `notches` above 0 brings nearer.
    pub fn wheel(&mut self, window: Rect, at: Pos2, notches: f32) {
        let before = self.place(window);
        let under = (at - before.center()) / before.size();
        self.near = (self.near() * 1.15_f32.powf(notches)).clamp(1.0, NEAREST);
        self.shift = under - (at - window.center()) / (window.size() * self.near);
        self.hold();
    }

    /// Pulled with the mouse by this much.
    pub fn drag(&mut self, window: Rect, by: Vec2) {
        self.shift -= by / (window.size() * self.near());
        self.hold();
    }

    /// The window never leaves the figure.
    fn hold(&mut self) {
        let most = 0.5 - 0.5 / self.near();
        self.shift = vec2(self.shift.x.clamp(-most, most), self.shift.y.clamp(-most, most));
    }
}

pub struct Figure {
    size: Vec2,
    pictures: Pictures,
    layers: BTreeMap<&'static str, Layer>,
    /// Whether the sides fade out just now.
    fades: Cell<bool>,
}

impl Default for Figure {
    fn default() -> Self {
        Self::of(LAYERS, include_str!("../art/figure/figure.json"))
    }
}

impl Figure {
    /// Head and shoulders, large, without armour: for choosing how one looks.
    pub fn bust() -> Self {
        Self::of(BUST, include_str!("../art/bust/figure.json"))
    }

    fn of(pictures: Pictures, told: &str) -> Self {
        let told: Value = serde_json::from_str(told).expect("our own file");
        let n = |v: &Value| v.as_f64().unwrap_or(1.0) as f32;
        let two = |v: &Value| vec2(n(&v[0]), n(&v[1]));
        let layer = |name: &str| {
            let of = &told["layers"][name];
            let tone = std::array::from_fn(|i| n(&of["tone"][i]));
            Layer { at: two(&of["at"]), size: two(&of["size"]), tone, sizes: RefCell::default() }
        };
        Self {
            size: two(&told["size"]),
            pictures,
            layers: pictures.iter().map(|(name, _)| (*name, layer(name))).collect(),
            fades: Cell::default(),
        }
    }

    /// Where the figure stands in this room.
    pub fn place(&self, room: Rect) -> Rect {
        let grow = (room.width() / self.size.x).min(room.height() / self.size.y);
        Rect::from_center_size(room.center(), self.size * grow)
    }

    /// The same with soft sides, where the picture ends and the body doesn't.
    pub fn paint_fading(&self, p: &Painter, on: Rect, look: [u8; 9], worn: [u64; 3], seen: f32) {
        self.fades.set(true);
        self.paint(p, on, look, worn, seen);
        self.fades.set(false);
    }

    /// `look` as `ff_api::Look::choices` gives it, `worn` the makes on head, body and limbs. `seen` below 1 is a shadow of it.
    pub fn paint(&self, p: &Painter, on: Rect, look: [u8; 9], worn: [u64; 3], seen: f32) {
        let mut p = p.clone();
        p.multiply_opacity(seen);
        let p = &p;
        let [skin, bare, dye, face, _, hair, tint, beard, figure] = look;
        let toned = |name: &str, colours: &[u32], chosen| self.layer(p, on, name, self.tint(name, colours, chosen));
        let make = |part: usize| MAKES.get(worn[part] as usize).copied().unwrap_or_default();
        if let Some(who) = FIGURES.get(usize::from(figure)).filter(|who| !who.is_empty()) {
            // Armour goes over what is made for it, which also fills what has none.
            let field = worn[1] > 0 || worn[2] > 0;
            if field {
                self.layer(p, on, &format!("{who}_field"), Color32::WHITE);
            } else {
                self.layer(p, on, who, Color32::WHITE);
                toned(&format!("{who}_skin"), &SKIN, skin);
                toned(&format!("{who}_cloth"), &DYE, dye);
            }
            self.layer(p, on, &format!("{who}_face"), Color32::WHITE);
            toned(&format!("{who}_tone"), &SKIN, skin);
            for (part, name) in [(2, "limbs"), (1, "body")].into_iter().filter(|_| field) {
                let make = if make(part).is_empty() { "liner" } else { make(part) };
                self.layer(p, on, &format!("{who}_{make}_{name}"), Color32::WHITE);
            }
            let head = match make(0) {
                "" if bare == 0 => "cap".to_owned(),
                "" => "hair".to_owned(),
                make => format!("{make}_head"),
            };
            self.layer(p, on, &format!("{who}_{head}"), Color32::WHITE);
            return;
        }
        self.layer(p, on, "whole", Color32::WHITE);
        toned("skin", &SKIN, skin);
        toned("cloth", &DYE, dye);
        self.layer(p, on, &format!("face_{face}"), Color32::WHITE);
        toned(&format!("tone_{face}"), &SKIN, skin);
        if beard > 0 && worn[0] < 2 && BEARDED.contains(&face) {
            toned(&format!("beard_{beard}"), &HAIR, tint);
        }
        if worn[0] == 0 && bare == 0 {
            toned("hair_cap", &HAIR, tint);
            self.layer(p, on, "cap", Color32::WHITE);
        } else if worn[0] == 0 {
            // No braid through a breastplate: a knot, as in the world.
            let hair = if hair == 4 && worn[1] > 0 { 3 } else { hair };
            toned(&format!("hair_{hair}"), &HAIR, tint);
        }
        for (part, name) in [(2, "limbs"), (1, "body"), (0, "head")] {
            let make = make(part);
            if !make.is_empty() {
                self.layer(p, on, &format!("{make}_{name}"), Color32::WHITE);
            }
        }
    }

    fn tint(&self, name: &str, colours: &[u32], chosen: u8) -> Color32 {
        let of = |hex: u32| rgb(hex).to_array().map(f32::from);
        let first = match chosen {
            _ if colours == HAIR => PALE,
            1.. if colours == DYE => LINEN,
            _ => colours[0],
        };
        let (painted, now) = (of(first), of(colours.get(usize::from(chosen)).copied().unwrap_or(colours[0])));
        let Some(tone) = self.layers.get(name).map(|l| l.tone) else { return Color32::WHITE };
        let [r, g, b] = std::array::from_fn(|i| (now[i] / painted[i] * tone[i] * 255.0).round().min(255.0) as u8);
        Color32::from_rgb(r, g, b)
    }

    fn layer(&self, p: &Painter, on: Rect, name: &str, tint: Color32) {
        let Some(layer) = self.layers.get(name) else { return };
        let mut sizes = layer.sizes.borrow_mut();
        let sizes = sizes.get_or_insert_with(|| load(p.ctx(), name, self.pictures));
        let grow = on.width() / self.size.x;
        let small = usize::from(grow * p.ctx().pixels_per_point() < 0.62);
        let place = Rect::from_min_size(on.min + layer.at * grow, layer.size * grow);
        let id = sizes[small].id();
        if !self.fades.get() {
            p.image(id, place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            return;
        }
        // Columns, each side of one as clear as it is far from the end of the whole picture.
        const COLUMNS: u32 = 24;
        let mut mesh = egui::Mesh::with_texture(id);
        for n in 0..=COLUMNS {
            let u = n as f32 / COLUMNS as f32;
            let x = egui::lerp(place.left()..=place.right(), u);
            let in_ = ((x - on.left()).min(on.right() - x) / (on.width() * 0.16)).clamp(0.0, 1.0);
            let colour = tint.gamma_multiply(in_ * in_ * (3.0 - 2.0 * in_));
            for (y, v) in [(place.top(), 0.0), (place.bottom(), 1.0)] {
                mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(u, v), color: colour });
            }
            if n > 0 {
                let i = n * 2;
                mesh.add_triangle(i - 2, i - 1, i);
                mesh.add_triangle(i - 1, i + 1, i);
            }
        }
        p.add(egui::Shape::mesh(mesh));
    }
}

fn load(ctx: &Context, name: &str, pictures: Pictures) -> [TextureHandle; 2] {
    let bytes = pictures.iter().find(|(n, _)| *n == name).map(|(_, bytes)| *bytes).expect("a layer of the figure");
    let full = read_png(bytes);
    let half = crate::look::halved(&full);
    let load =
        |size: &str, p| ctx.load_texture(format!("figure {} {name} {size}", pictures.len()), p, TextureOptions::LINEAR);
    [load("full", full), load("half", half)]
}

#[cfg(test)]
mod close_tests {
    use super::*;

    #[test]
    fn what_is_under_the_pointer_stays_there_and_the_window_stays_on_the_figure() {
        let window = Rect::from_min_size(pos2(100.0, 50.0), vec2(200.0, 400.0));
        let mut close = Close::default();
        assert_eq!(close.place(window), window);
        let at = pos2(200.0, 150.0);
        let under = |c: &Close| (at - c.place(window).min) / c.place(window).size();
        let before = under(&close);
        close.wheel(window, at, 3.0);
        assert!(close.near() > 1.5 && (under(&close) - before).length() < 0.001, "{close:?}");
        close.drag(window, vec2(5000.0, -5000.0));
        assert!(close.place(window).contains_rect(window), "{close:?}");
        close.wheel(window, at, 100.0);
        assert_eq!(close.near(), NEAREST);
        close.wheel(window, at, -100.0);
        assert_eq!(close.place(window), window);
    }
}
