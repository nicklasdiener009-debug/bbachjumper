//! The player as they look and what they wear: layers made by `assets/source/models/fine/figure_pictures.py`,
//! the skin and the cloth in the colours of `ff_api::Look`.

use crate::look::{read_png, rgb};
use egui::{pos2, vec2, Color32, Context, Painter, Rect, TextureHandle, TextureOptions, Vec2};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The colours to choose from, in the order of `ff_api::Look`. `FFPeople` in the engine paints
/// with the same ones; the first of each list is the model as it was painted.
pub const SKIN: [u32; 5] = [0xC08A68, 0xD9A98A, 0xA8704C, 0x7E4F35, 0x57372A];
/// The last one is the champion's gold: only for a team that has won a season contest.
pub const DYE: [u32; 7] = [0x8A7A5C, 0x6E2A22, 0x2E4A63, 0x3F5A34, 0x8C6A24, 0x4A3550, 0xD9A82C];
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
    "hair_3" "hair_4" "hair_cap" "beard_1" "beard_2" "beard_3"];
const LAYERS: Pictures = layers!["figure" "whole" "skin" "cloth" "cap" "face_0" "tone_0" "face_1" "tone_1" "face_2" "tone_2" "face_3" "tone_3" "face_4" "tone_4" "hair_0" "hair_1" "hair_2"
    "hair_3" "hair_4" "hair_cap" "beard_1" "beard_2" "beard_3" "padded_head" "padded_body" "padded_limbs"
    "riveted_head" "riveted_body" "riveted_limbs" "plate_head" "plate_body" "plate_limbs"];
const MAKES: [&str; 4] = ["", "padded", "riveted", "plate"];

struct Layer {
    at: Vec2,
    size: Vec2,
    /// How light it was painted, for the two that get a colour.
    tone: [f32; 3],
    /// Read when it is first seen, at full and at half size.
    sizes: RefCell<Option<[TextureHandle; 2]>>,
}

pub struct Figure {
    size: Vec2,
    pictures: Pictures,
    layers: BTreeMap<&'static str, Layer>,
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
        }
    }

    /// Where the figure stands in this room.
    pub fn place(&self, room: Rect) -> Rect {
        let grow = (room.width() / self.size.x).min(room.height() / self.size.y);
        Rect::from_center_size(room.center(), self.size * grow)
    }

    /// `look` as `ff_api::Look::choices` gives it, `worn` the makes on head, body and limbs. `seen` below 1 is a shadow of it.
    pub fn paint(&self, p: &Painter, on: Rect, look: [u8; 8], worn: [u64; 3], seen: f32) {
        let mut p = p.clone();
        p.multiply_opacity(seen);
        let p = &p;
        self.layer(p, on, "whole", Color32::WHITE);
        let [skin, bare, dye, face, _, hair, tint, beard] = look;
        let toned = |name: &str, colours: &[u32], chosen| self.layer(p, on, name, self.tint(name, colours, chosen));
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
            let make = MAKES.get(worn[part] as usize).copied().unwrap_or_default();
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
        p.image(sizes[small].id(), place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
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
