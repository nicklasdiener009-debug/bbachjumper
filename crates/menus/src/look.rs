//! Colours, letters and pictures of all screens. `measured.rs` and `fine.rs` draw with them. Sizes are in
//! points; a window is always 720 points high.

use crate::figure::Figure;
use egui::epaint::text::{FontData, FontDefinitions};
use egui::{
    pos2, vec2, Color32, ColorImage, Context, FontFamily, FontId, Painter, Rect, TextureHandle, TextureOptions, Vec2,
};
use serde_json::Value;
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const TEXT: Color32 = rgb(0xF6F1E7);
pub const SOFT: Color32 = rgb(0xB4AFA5);
/// Headlines.
pub const HEAD: Color32 = rgb(0xF6F1E7);
/// What the player can act on, and what is theirs.
pub const GOLD: Color32 = rgb(0xFFE7BE);
pub const EMBER: Color32 = rgb(0xFF9440);
/// Dark rims around signs on the world, and words on the pale button.
pub const COAL: Color32 = rgb(0x0E0D0B);
/// Meanings. Never the only sign: a word, a number or an icon always says the same.
pub const GOOD: Color32 = rgb(0xAFC48C);
pub const BAD: Color32 = rgb(0xFF6A4C);
pub const CALM: Color32 = rgb(0x9DBBC9);

/// Smallest text that stays readable on a 1280 x 720 window and on a MacBook.
pub const SMALL: f32 = 15.0;
pub const BODY: f32 = 17.0;
pub const BIG: f32 = 21.0;
pub const TITLE: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Regular,
    Medium,
    Bold,
    /// Names and headlines.
    Title,
}

impl Weight {
    fn family(self) -> FontFamily {
        FontFamily::Name(
            match self {
                Self::Regular | Self::Medium => "medium",
                Self::Bold | Self::Title => "bold",
            }
            .into(),
        )
    }

    pub fn font(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }
}

/// Pictures of the models by content id, from `art/models`.
pub(crate) const MODELS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/models.rs"));
const MODEL: usize = 256;
/// The goods again, from `art/large`, each read when it is shown larger than `MODEL`.
pub(crate) const LARGE: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/large.rs"));
/// The house of the great clock with none to all five great deliveries made: `clock.0` to `clock.5`.
pub(crate) const HOUSE: &str = "clock.";
/// So many beside and below each other on one sheet: 2048 pixels, which every graphics card takes.
const SHEET: usize = 8;

/// The pictures, and the pieces of `fine.rs` by their names.
pub struct Look {
    icons: Sheet,
    /// Pictures of the finished models.
    models: Vec<Models>,
    large: RefCell<Vec<Large>>,
    pub figure: Figure,
    /// The same person from close by.
    pub bust: Figure,
    /// A round soft shade; see `measured.rs`.
    pub soft: TextureHandle,
    pub pieces: crate::pieces::Pieces,
    pub tools: crate::tool_look::Tools,
    backdrop: OnceCell<TextureHandle>,
    private_world: OnceCell<TextureHandle>,
}

/// Pictures of models on one sheet, read when the first of them is seen, or before by `Look::read_ahead`.
struct Models {
    files: &'static [(&'static str, &'static [u8])],
    sheet: OnceCell<Sheet>,
    coming: OnceCell<Receiver<Made>>,
}

impl Models {
    /// None: a thread is still at it. A picture that comes a moment later is better than a game that stands still.
    fn sheet(&self, ctx: &Context) -> Option<&Sheet> {
        if self.sheet.get().is_none() {
            let made = match self.coming.get().map(Receiver::try_recv) {
                Some(Ok(made)) => made,
                Some(Err(TryRecvError::Empty)) => {
                    ctx.request_repaint();
                    return None;
                }
                _ => Made::of_files(self.files, MODEL),
            };
            let _ = self.sheet.set(made.load(ctx, "models"));
        }
        self.sheet.get()
    }
}

/// One of `LARGE`, at full and half size. A thread of its own makes it ready, so that no picture of the game waits.
struct Large {
    key: &'static str,
    coming: Receiver<[ColorImage; 2]>,
    sizes: Option<[TextureHandle; 2]>,
}

/// So many large pictures are kept, the last ones seen.
const KEPT: usize = 6;

impl Look {
    pub fn new(ctx: &Context) -> Self {
        letters(ctx);
        let icons = read_png(include_bytes!("../art/icons.png"));
        let cells: Value = serde_json::from_str(include_str!("../art/icons.json")).expect("made by make_icons.py");
        let n = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let cell = n(&cells["cell"]);
        let cell_of =
            cells["at"].as_object().into_iter().flatten().map(|(k, at)| (k.clone(), vec2(n(&at[0]), n(&at[1]))));
        Self {
            icons: Made::new(icons, cell, cell_of.collect()).load(ctx, "icons"),
            models: MODELS
                .chunks(SHEET * SHEET)
                .map(|files| Models { files, sheet: OnceCell::new(), coming: OnceCell::new() })
                .collect(),
            large: RefCell::default(),
            figure: Figure::default(),
            bust: Figure::bust(),
            soft: ctx.load_texture("soft shade", soft(), TextureOptions::LINEAR),
            pieces: Default::default(),
            tools: Default::default(),
            backdrop: OnceCell::new(),
            private_world: OnceCell::new(),
        }
    }

    /// Makes all sheets of models ready in a few threads. One takes a quarter of a second, and the first bag shows several.
    pub fn read_ahead(&self) {
        let mut to = vec![];
        for m in &self.models {
            let (ready, coming) = channel();
            if m.coming.set(coming).is_ok() {
                to.push((m.files, ready));
            }
        }
        to.reverse(); // the first ones hold what everybody carries
        let to = Arc::new(Mutex::new(to));
        for _ in 0..3 {
            let to = to.clone();
            std::thread::spawn(move || loop {
                let next = to.lock().ok().and_then(|mut t| t.pop());
                let Some((files, ready)) = next else { return };
                if ready.send(Made::of_files(files, MODEL)).is_err() {
                    return; // the menus are gone
                }
            });
        }
    }

    /// Hands one sheet that is ready to the graphics chip. For every picture, so that no menu has to do it.
    pub fn take_ready(&self, ctx: &Context) {
        for m in self.models.iter().filter(|m| m.sheet.get().is_none()) {
            if let Some(made) = m.coming.get().and_then(|c| c.try_recv().ok()) {
                let _ = m.sheet.set(made.load(ctx, "models"));
                return;
            }
        }
    }

    /// The picture of a private world: a model of a home under a glass bell, made by `assets/source/models/fine/bell.py`.
    pub fn private_world(&self, ctx: &Context) -> &TextureHandle {
        self.private_world.get_or_init(|| {
            let picture = read_webp(include_bytes!("../art/private_world.webp"));
            ctx.load_texture("private world", picture, TextureOptions::LINEAR)
        })
    }

    /// The picture behind the start screen: one of the great machines, rendered from the game's own models.
    pub fn backdrop(&self, ctx: &Context) -> &TextureHandle {
        self.backdrop.get_or_init(|| {
            ctx.load_texture("backdrop", read_png(include_bytes!("../art/backdrop.png")), TextureOptions::LINEAR)
        })
    }

    /// Where the thing lies in the square of its picture, 0 to 1. None: there is no picture of it.
    pub fn model_bounds(&self, ctx: &Context, key: &str) -> Option<Rect> {
        self.model(key)?.sheet(ctx)?.bounds.get(key).copied()
    }

    pub fn has_icon(&self, key: &str) -> bool {
        self.icons.at.contains_key(key)
    }

    /// A piece that the screens stand on, by its name: a line, a shade or nothing, never a box.
    pub fn plate(&self, p: &Painter, name: &str, on: Rect) {
        crate::measured::piece(p, name, on);
    }

    pub fn icon(&self, p: &Painter, key: &str, on: Rect, tint: Color32) {
        let sign = key.strip_prefix("ui.");
        if !sign.is_some_and(|name| crate::fine::sign(p, name, on, tint)) && !self.paint_large(p, key, on, tint) {
            let sheet = self.model(key).map_or(Some(&self.icons), |m| m.sheet(p.ctx()));
            if let Some(sheet) = sheet {
                sheet.paint(p, key, on, tint);
            }
        }
    }

    /// Whether it drew the fine picture: only where the usual one would be blown up, and once it is ready.
    fn paint_large(&self, p: &Painter, key: &str, on: Rect, tint: Color32) -> bool {
        let pixels = on.width() * p.ctx().pixels_per_point();
        if pixels <= MODEL as f32 {
            return false;
        }
        let Ok(n) = LARGE.binary_search_by_key(&key, |(k, _)| k) else { return false };
        let (key, bytes) = LARGE[n];
        let mut kept = self.large.borrow_mut();
        let mut one = match kept.iter().position(|l| l.key == key) {
            Some(at) => kept.remove(at),
            None => {
                let (ready, coming) = channel();
                std::thread::spawn(move || {
                    let full = fitted(key, &read_webp(bytes)).0;
                    let half = halved(&full);
                    // Nobody may want it any more.
                    let _ = ready.send([full, half]);
                });
                Large { key, coming, sizes: None }
            }
        };
        if one.sizes.is_none() {
            if let Ok(made) = one.coming.try_recv() {
                one.sizes =
                    Some(made.map(|p_| p.ctx().load_texture(format!("large {key}"), p_, TextureOptions::LINEAR)));
            } else {
                p.ctx().request_repaint();
            }
        }
        if let Some([full, half]) = &one.sizes {
            let from = if full.resolution()[0] as f32 > pixels * 1.6 { half } else { full };
            p.image(from.id(), on, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        }
        let drawn = one.sizes.is_some();
        kept.push(one);
        if kept.len() > KEPT {
            kept.remove(0);
        }
        drawn
    }

    /// Whether there is a picture of the real thing.
    pub fn has_model(&self, key: &str) -> bool {
        self.model(key).is_some()
    }

    fn model(&self, key: &str) -> Option<&Models> {
        // `build.rs` sorts them.
        let n = MODELS.binary_search_by_key(&key, |(k, _)| k).ok()?;
        self.models.get(n / (SHEET * SHEET))
    }
}

/// Pictures side by side in cells of one size, at full, half and quarter size, so that small ones
/// stay smooth.
struct Sheet {
    sizes: Vec<TextureHandle>,
    /// How many cells lie beside and below each other.
    cells: Vec2,
    cell: f32,
    at: BTreeMap<String, Vec2>,
    /// For pictures of models: the part of the cell that the thing itself covers.
    bounds: BTreeMap<String, Rect>,
}

/// A sheet that the graphics chip doesn't have yet.
struct Made {
    sizes: [ColorImage; 3],
    cells: Vec2,
    cell: f32,
    at: BTreeMap<String, Vec2>,
    bounds: BTreeMap<String, Rect>,
}

impl Made {
    fn new(full: ColorImage, cell: f32, at: BTreeMap<String, Vec2>) -> Self {
        let cells = vec2(full.resolution()[0] as f32, full.resolution()[1] as f32) / cell;
        let half = halved(&full);
        let quarter = halved(&half);
        Self { sizes: [full, half, quarter], cells, cell, at, bounds: BTreeMap::new() }
    }

    fn load(self, ctx: &Context, name: &str) -> Sheet {
        let all = self.sizes.into_iter().enumerate();
        let sizes = all.map(|(i, p)| ctx.load_texture(format!("{name} {i}"), p, TextureOptions::LINEAR)).collect();
        Sheet { sizes, cells: self.cells, cell: self.cell, at: self.at, bounds: self.bounds }
    }

    /// Lays single pictures beside each other.
    fn of_files(files: &[(&str, &[u8])], cell: usize) -> Self {
        let across = (files.len() as f32).sqrt().ceil().max(1.0) as usize;
        let down = files.len().div_ceil(across).max(1);
        let mut full = ColorImage::filled([across * cell, down * cell], Color32::TRANSPARENT);
        let mut at = BTreeMap::new();
        let mut bounds = BTreeMap::new();
        for (n, (key, bytes)) in files.iter().enumerate() {
            let (picture, covers) = fitted(key, &read_png(bytes));
            bounds.insert((*key).to_owned(), covers);
            assert_eq!(picture.resolution(), [cell; 2], "{key} has another size");
            let (x, y) = (n % across, n / across);
            for row in 0..cell {
                let to = (y * cell + row) * across * cell + x * cell;
                full.pixels_mut()[to..to + cell].copy_from_slice(&picture.pixels()[row * cell..(row + 1) * cell]);
            }
            at.insert((*key).to_owned(), vec2(x as f32, y as f32));
        }
        Self { bounds, ..Self::new(full, cell as f32, at) }
    }
}

impl Sheet {
    fn paint(&self, p: &Painter, key: &str, on: Rect, tint: Color32) {
        let Some(cell) = self.at.get(key) else { return };
        let pixels = on.width() * p.ctx().pixels_per_point();
        // Half as large from 1.6 pixels of the picture for one of the screen.
        let small = (self.cell / pixels.max(1.0) * 1.25).log2().floor().clamp(0.0, 2.0);
        let sheet = &self.sizes[small as usize];
        // Half a pixel in from the edge, so that neighbours don't shine through.
        let inset = 0.5 / (sheet.resolution_vec2().x / self.cells.x);
        let uv = Rect::from_min_max(
            pos2((cell.x + inset) / self.cells.x, (cell.y + inset) / self.cells.y),
            pos2((cell.x + 1.0 - inset) / self.cells.x, (cell.y + 1.0 - inset) / self.cells.y),
        );
        p.image(sheet.id(), on, uv, tint);
    }
}

/// How a model's picture is laid into its cell so that all look equally big: by how much it grows, and which point of
/// it comes into the middle. None for an empty one.
pub(crate) fn framing(key: &str, of: &ColorImage) -> Option<(f32, [f32; 2])> {
    let (low, high) = covered(of)?;
    let [w, h] = of.resolution();
    // The house of the great clock grows from picture to picture and stays in its place.
    if key.starts_with(HOUSE) {
        return Some((1.0, [w as f32 / 2.0, h as f32 / 2.0]));
    }
    let long = (high[0] - low[0]).max(high[1] - low[1]) as f32;
    let scale = (w.min(h) as f32 * 0.9 / long).clamp(0.9, 1.5);
    Some((scale, [(low[0] + high[0]) as f32 / 2.0, (low[1] + high[1]) as f32 / 2.0]))
}

/// The box around everything that can be seen.
fn covered(of: &ColorImage) -> Option<([usize; 2], [usize; 2])> {
    let [w, h] = of.resolution();
    let (mut low, mut high) = ([w, h], [0, 0]);
    for (i, _) in of.pixels().iter().enumerate().filter(|(_, c)| c.a() > 16) {
        let (x, y) = (i % w, i / w);
        low = [low[0].min(x), low[1].min(y)];
        high = [high[0].max(x + 1), high[1].max(y + 1)];
    }
    (high[0] > low[0]).then_some((low, high))
}

/// A model's picture as the menus show it: as large as its cell allows, so that all look equally
/// big, in the warm light of the windows, and with a shadow under it.
fn fitted(key: &str, of: &ColorImage) -> (ColorImage, Rect) {
    let [w, h] = of.resolution();
    let (Some((scale, middle)), Some((low, high))) = (framing(key, of), covered(of)) else {
        return (of.clone(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
    };
    // Between the four pixels around a point; outside there is nothing.
    let at = |x: f32, y: f32| -> [f32; 4] {
        let (left, top) = (x.floor(), y.floor());
        let mut sum = [0.0; 4];
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (left + dx, top + dy);
            if px >= 0.0 && py >= 0.0 && (px as usize) < w && (py as usize) < h {
                let part = (1.0 - (x - px).abs()) * (1.0 - (y - py).abs());
                let colour = of.pixels()[py as usize * w + px as usize].to_array();
                for (s, c) in sum.iter_mut().zip(colour) {
                    *s += part * f32::from(c);
                }
            }
        }
        sum
    };
    let mut moved = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            let from = |v: usize, size: usize, middle: f32| (v as f32 + 0.5 - size as f32 / 2.0) / scale + middle - 0.5;
            moved[y * w + x] = at(from(x, w, middle[0]), from(y, h, middle[1]));
        }
    }
    // The shadow: where the thing is, a little lower, and soft.
    let far = (h / 32).max(1);
    let mut shade = vec![0.0f32; w * h];
    for y in far..h {
        for x in 0..w {
            shade[y * w + x] = moved[(y - far) * w + x][3];
        }
    }
    for _ in 0..2 {
        for (step, long, lines) in [(1, w, h), (w, h, w)] {
            for line in 0..lines {
                let first = line * if step == 1 { w } else { 1 };
                let old: Vec<f32> = (0..long).map(|i| shade[first + i * step]).collect();
                for i in 0..long {
                    let near = &old[i.saturating_sub(far)..(i + far + 1).min(long)];
                    shade[first + i * step] = near.iter().sum::<f32>() / (2 * far + 1) as f32;
                }
            }
        }
    }
    let pixels = moved
        .iter()
        .zip(&shade)
        .enumerate()
        .map(|(n, (c, shade))| {
            let alpha = c[3];
            // Light falls on the rim that looks up and to the left.
            let (x, y) = (n % w, n / w);
            let edge = if x >= 3 && y >= 3 { (alpha - moved[(y - 3) * w + x - 3][3]).max(0.0) } else { 0.0 };
            let warm = |v: f32, by: f32, rim: f32| (v * by + edge * rim).clamp(0.0, alpha);
            let under = shade * 0.55 * (1.0 - alpha / 255.0);
            Color32::from_rgba_premultiplied(
                warm(c[0], 1.10, 0.22) as u8,
                warm(c[1], 1.02, 0.15) as u8,
                warm(c[2], 0.90, 0.06) as u8,
                (alpha + under).min(255.0) as u8,
            )
        })
        .collect();
    let half = vec2((high[0] - low[0]) as f32 / w as f32, (high[1] - low[1]) as f32 / h as f32) * scale / 2.0;
    let covers = Rect::from_center_size(pos2(0.5, 0.5), half * 2.0);
    (ColorImage::new([w, h], pixels), covers)
}

/// White that fades to nothing at the rim of a circle, to be tinted and stretched.
fn soft() -> ColorImage {
    const SIDE: usize = 128;
    let half = SIDE as f32 / 2.0;
    let pixels = (0..SIDE * SIDE)
        .map(|n| {
            let (x, y) = ((n % SIDE) as f32 + 0.5 - half, (n / SIDE) as f32 + 0.5 - half);
            let part = (1.0 - x.hypot(y) / half).max(0.0);
            // Smooth at the middle and at the rim.
            Color32::from_white_alpha((part * part * (3.0 - 2.0 * part) * 255.0) as u8)
        })
        .collect();
    ColorImage::new([SIDE; 2], pixels)
}

fn letters(ctx: &Context) {
    let fonts: [(&str, &'static [u8]); 2] =
        [("medium", include_bytes!("../art/text-medium.ttf")), ("bold", include_bytes!("../art/text-bold.ttf"))];
    let mut all = FontDefinitions::empty();
    for (name, bytes) in fonts {
        all.font_data.insert(name.to_owned(), FontData::from_static(bytes).into());
        all.families.insert(FontFamily::Name(name.into()), vec![name.to_owned()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        all.families.insert(family, vec!["medium".to_owned()]);
    }
    ctx.set_fonts(all);
}

pub(crate) fn read_png(bytes: &[u8]) -> ColorImage {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Pictures of models keep their colours in a table, which makes them half as large.
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().expect("our own picture");
    let mut out = vec![0; reader.output_buffer_size().expect("our own picture")];
    let info = reader.next_frame(&mut out).expect("our own picture");
    let size = [info.width as usize, info.height as usize];
    if info.color_type == png::ColorType::Rgb {
        ColorImage::from_rgb(size, &out[..info.buffer_size()])
    } else {
        ColorImage::from_rgba_unmultiplied(size, &out[..info.buffer_size()])
    }
}

pub(crate) fn read_webp(bytes: &[u8]) -> ColorImage {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).expect("our own picture");
    let size = decoder.dimensions();
    let mut out = vec![0; decoder.output_buffer_size().expect("our own picture")];
    decoder.read_image(&mut out).expect("our own picture");
    let size = [size.0 as usize, size.1 as usize];
    if decoder.has_alpha() {
        ColorImage::from_rgba_unmultiplied(size, &out)
    } else {
        ColorImage::from_rgb(size, &out)
    }
}

pub(crate) fn halved(p: &ColorImage) -> ColorImage {
    let size = [p.resolution()[0] / 2, p.resolution()[1] / 2];
    let at = |x: usize, y: usize| p.pixels()[y * p.resolution()[0] + x].to_array();
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let four = [at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1)];
            let mean = |c: usize| (four.iter().map(|p| u32::from(p[c])).sum::<u32>() / 4) as u8;
            pixels.push(Color32::from_rgba_premultiplied(mean(0), mean(1), mean(2), mean(3)));
        }
    }
    ColorImage::new(size, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_are_ready_before_a_menu_needs_them() {
        let ctx = Context::default();
        let mut look = Look::new(&ctx);
        look.models = MODELS[..4]
            .chunks(2)
            .map(|files| Models { files, sheet: OnceCell::new(), coming: OnceCell::new() })
            .collect();
        look.read_ahead();
        let ready = |look: &Look| look.models.iter().filter(|m| m.sheet.get().is_some()).count();
        for _ in 0..600 {
            let before = ready(&look);
            look.take_ready(&ctx);
            assert!(ready(&look) <= before + 1, "one for each picture of the game");
            if ready(&look) == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(ready(&look), 2);
        // The same as when a menu had to make them itself.
        let own = Made::of_files(look.models[1].files, MODEL).load(&ctx, "own");
        assert_eq!(look.models[1].sheet(&ctx).unwrap().bounds, own.bounds);
        assert_eq!(look.models[1].sheet(&ctx).unwrap().at, own.at);
    }
}
