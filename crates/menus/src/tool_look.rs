//! Tools as they are put together: a picture of the haft, one of what is bound around it and one of the head lie over each
//! other, all seen by one eye. `art/tools` holds them, made by `assets/source/models/fine/tool_pictures.py`: a head for
//! every metal, the hafts and bindings for each shape of haft, and the lines of all of them for what isn't there.

use crate::kit::text_of;
use crate::look::{halved, read_webp};
use crate::measured::LIT;
use egui::{pos2, vec2, Color32, ColorImage, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::OnceLock;

const LAYERS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/tools.rs"));
/// How wide the square of a whole tool is in the pictures.
const WIDE: f32 = 1024.0;
/// So many pictures are kept, the last ones seen, and so many are made ready at the same time.
const KEPT: usize = 260;
const AT_ONCE: usize = 8;

/// Where each picture lies in the square of its tool, in points of that.
fn places() -> &'static BTreeMap<String, [f32; 4]> {
    static PLACES: OnceLock<BTreeMap<String, [f32; 4]>> = OnceLock::new();
    PLACES.get_or_init(|| serde_json::from_str(include_str!("../art/tools/layers.json")).expect("made by the script"))
}

/// The parts of a tool, by the names that their pictures have.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Tool {
    /// `axe`, `pick`, `spade`, `sickle`, `rod`, and `scythe`, which has a haft of its own.
    pub shape: String,
    pub head: String,
    pub metal: String,
    pub haft: String,
    /// Empty: nothing.
    pub binding: String,
}

/// How a part is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Is {
    There,
    /// Its lines, so clear.
    Missing(f32),
}

impl Tool {
    /// From the ids of its four parts, as the answer to `tools` has them.
    pub fn read(kind: &str, parts: &Value) -> Self {
        let id = |n: usize| text_of(&parts[n]);
        let short = |n: usize, start: &str| id(n).strip_prefix(start).unwrap_or_default().to_owned();
        let shape = if id(0) == "scythe" { "scythe" } else { kind };
        let (head, metal) = (id(0).to_owned(), short(1, "metal_"));
        Self { shape: shape.to_owned(), head, metal, haft: short(2, "haft_"), binding: short(3, "bind_") }
    }

    /// The pictures of haft, binding and head, there or only as lines.
    fn layers(&self, is: [Is; 3]) -> [Option<(String, Is)>; 3] {
        let key = |kind: &str, of: &str, what: &str, line: &str, is: Is| match is {
            Is::There => (format!("{kind}.{of}.{what}"), is),
            Is::Missing(_) => (format!("line.{kind}.{of}{line}"), is),
        };
        let binding = (!self.binding.is_empty())
            .then(|| key("bind", &self.shape, &self.binding, &format!(".{}", self.binding), is[1]));
        [
            Some(key("haft", &self.shape, &self.haft, ".oak", is[0])),
            binding,
            Some(key("head", &self.head, &self.metal, "", is[2])),
        ]
    }
}

/// A picture at one of its sizes: each is half as wide as the one before.
struct Layer {
    key: &'static str,
    halves: u8,
    coming: Option<Receiver<ColorImage>>,
    made: Option<TextureHandle>,
}

#[derive(Default)]
pub struct Tools(RefCell<Vec<Layer>>);

impl Tools {
    /// A whole tool in this square: how its haft, its binding and its head are drawn. `apart` from 1 to 0 lets the parts
    /// come together, one after the other.
    pub fn paint(&self, p: &Painter, on: Rect, tool: &Tool, is: [Is; 3], apart: f32) {
        let scale = on.width() / WIDE;
        // Along the haft, which runs from the lower left to the upper right.
        let up = vec2(0.64, -0.77);
        for (n, layer) in tool.layers(is).into_iter().enumerate() {
            let Some((key, is)) = layer else { continue };
            let Some(place) = places().get(&key) else { continue };
            // Each has its own part of the time.
            let own = ((1.0 - apart) * 2.0 - n as f32 * 0.5).clamp(0.0, 1.0);
            let left = (1.0 - own).powi(3);
            let away = [vec2(0.0, 0.0), up * -0.22, up * 0.3][n] * left * on.width();
            let first = on.min + vec2(place[0], place[1]) * scale + away;
            let at = Rect::from_min_size(first, vec2(place[2], place[3]) * scale);
            if own < 1.0 && is == Is::There {
                self.lines(p, tool, n, on, 0.8 * left);
            }
            self.layer(p, &key, at, is, own);
        }
    }

    /// The lines of one part where it belongs.
    fn lines(&self, p: &Painter, tool: &Tool, n: usize, on: Rect, strength: f32) {
        let all = tool.layers([Is::Missing(strength); 3]);
        let Some((key, is)) = &all[n] else { return };
        let Some(place) = places().get(key) else { return };
        let scale = on.width() / WIDE;
        let at = Rect::from_min_size(on.min + vec2(place[0], place[1]) * scale, vec2(place[2], place[3]) * scale);
        self.layer(p, key, at, *is, 1.0);
    }

    /// One part alone, as large as it fits into this place: 0 the haft, 1 the binding, 2 the head.
    pub fn part(&self, p: &Painter, on: Rect, tool: &Tool, n: usize, is: Is) {
        let Some((key, is)) = tool.layers([is; 3])[n].clone() else { return };
        let Some([_, _, wide, tall]) = places().get(&key).copied() else { return };
        let scale = (on.width() / wide).min(on.height() / tall);
        self.layer(p, &key, Rect::from_center_size(on.center(), vec2(wide, tall) * scale), is, 1.0);
    }

    fn layer(&self, p: &Painter, key: &str, on: Rect, is: Is, strength: f32) {
        let Ok(n) = LAYERS.binary_search_by_key(&key, |(k, _)| k) else { return };
        let (key, bytes) = LAYERS[n];
        let wide = places().get(key).map_or(1.0, |place| place[2]);
        let halves = (wide / (on.width() * p.pixels_per_point()).max(1.0) * 1.25).log2().floor().clamp(0.0, 3.0) as u8;
        let mut kept = self.0.borrow_mut();
        // Also those that are out of sight by now, or they would keep the others waiting for ever.
        for one in kept.iter_mut() {
            match one.coming.as_ref().map(Receiver::try_recv) {
                None => continue,
                Some(Err(TryRecvError::Empty)) => {
                    p.ctx().request_repaint();
                    continue;
                }
                Some(Ok(image)) => {
                    let name = format!("tool {} {}", one.key, one.halves);
                    one.made = Some(p.ctx().load_texture(name, image, TextureOptions::LINEAR));
                }
                Some(_) => {}
            }
            one.coming = None;
        }
        match kept.iter().position(|l| l.key == key && l.halves == halves) {
            Some(at) => {
                let one = kept.remove(at);
                kept.push(one);
            }
            None if kept.iter().filter(|l| l.coming.is_some()).count() >= AT_ONCE => p.ctx().request_repaint(),
            None => {
                let (ready, coming) = channel();
                std::thread::spawn(move || {
                    let image = (0..halves).fold(read_webp(bytes), |image, _| halved(&image));
                    // Nobody may want it any more.
                    let _ = ready.send(image);
                });
                p.ctx().request_repaint();
                kept.push(Layer { key, halves, coming: Some(coming), made: None });
            }
        }
        // Until it is ready, another size of the same picture.
        let of = kept.iter().filter(|l| l.key == key && l.made.is_some());
        if let Some(sheet) = of.min_by_key(|l| l.halves.abs_diff(halves)).and_then(|l| l.made.as_ref()) {
            let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            match is {
                Is::There => _ = p.image(sheet.id(), on, whole, Color32::from_white_alpha((255.0 * strength) as u8)),
                Is::Missing(clear) => {
                    for by in [vec2(-0.8, 0.0), vec2(0.8, 0.0), vec2(0.0, -0.8), vec2(0.0, 0.8)] {
                        p.image(sheet.id(), on.translate(by), whole, LIT.gamma_multiply(0.2 * clear * strength));
                    }
                    p.image(sheet.id(), on, whole, LIT.gamma_multiply(clear * strength));
                }
            }
        }
        if kept.len() > KEPT {
            kept.remove(0);
        }
    }
}

/// The square around this middle.
pub fn square(middle: Pos2, side: f32) -> Rect {
    Rect::from_center_size(middle, Vec2::splat(side))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part of the content has its pictures, for every shape of haft that it can come with.
    #[test]
    fn every_part_has_its_pictures() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/data/tool_parts");
        let mut all: Vec<Value> = vec![];
        for file in std::fs::read_dir(folder).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            all.extend(serde_json::from_slice::<Vec<Value>>(&bytes).unwrap());
        }
        let of = |slot: &str| all.iter().filter(|p| p["part"] == slot).collect::<Vec<_>>();
        let has = |key: &str| {
            assert!(LAYERS.binary_search_by_key(&key, |(k, _)| k).is_ok(), "no picture of {key}");
            assert!(places().contains_key(key), "no place for {key}");
        };
        for head in of("head") {
            let kind = text_of(&head["tools"][0]);
            for metal in of("metal") {
                if metal["tools"].as_array().is_some_and(|t| !t.iter().any(|t| t == kind)) {
                    continue;
                }
                for haft in of("haft") {
                    for binding in of("binding") {
                        let ids = serde_json::json!([head["id"], metal["id"], haft["id"], binding["id"]]);
                        let tool = Tool::read(kind, &ids);
                        for is in [Is::There, Is::Missing(1.0)] {
                            tool.layers([is; 3]).into_iter().flatten().for_each(|(key, _)| has(&key));
                        }
                    }
                }
            }
        }
    }
}
