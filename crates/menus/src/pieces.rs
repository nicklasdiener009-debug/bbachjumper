//! A thing that is put together from its own pieces before the player's eyes: a thin outline of light stands there, and
//! the pieces fly in and close it. The pieces lie in `art/parts`, cut by `assets/source/models/fine/menu_parts.py`; their
//! colours are those of the large picture.

use crate::look::{framing, read_png, read_webp, LARGE, MODELS};
use crate::measured::LIT;
use egui::epaint::Mesh;
use egui::{pos2, vec2, Color32, ColorImage, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

const PARTS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/parts.rs"));
/// How wide the sheet is on which the pieces lie beside each other.
const SHEET: usize = 1024;
/// So many things are kept, the last ones seen.
const KEPT: usize = 6;
/// Which part of the whole time one piece flies.
const FLIES: f32 = 0.3;

/// One piece: where it lies on the sheet, and where in the picture it belongs.
struct Piece {
    sheet: Rect,
    home: Rect,
}

/// All pieces of one thing before they are with the graphics card.
struct Cut {
    pieces: Vec<Piece>,
    sheet: ColorImage,
    lines: ColorImage,
    /// How the picture is laid into its cell, see `framing`.
    scale: f32,
    middle: [f32; 2],
}

struct Thing {
    key: &'static str,
    coming: Receiver<Option<Cut>>,
    made: Option<(Cut, [TextureHandle; 2])>,
}

/// The lines of a thing, how they are laid into its cell, and where the middle of the picture is.
type Lines = (ColorImage, f32, [f32; 2]);

/// The edges of one thing alone, small, for pages with many things that aren't there yet.
struct Outline {
    key: &'static str,
    /// So many times smaller than the large picture.
    finer: usize,
    /// None once it is here, or if there is none.
    coming: Option<Receiver<Option<Lines>>>,
    /// The picture, how it is laid into its cell, and how wide it is in the points of that.
    made: Option<(TextureHandle, f32, [f32; 2])>,
}

/// So many outlines are kept.
const OUTLINES: usize = 192;
/// And so many are made ready at the same time.
const AT_ONCE: usize = 8;
/// How many times smaller than the large picture an outline is: the lines of a small one would fall between its pixels.
fn finer(pixels: f32) -> usize {
    match pixels {
        170.0.. => 3,
        85.0.. => 6,
        _ => 12,
    }
}

#[derive(Default)]
pub struct Pieces(RefCell<Vec<Thing>>, RefCell<Vec<Outline>>);

impl Pieces {
    /// Draws the thing as far as it is made, `share` from 0 to 1, in the same place as its picture would have; what is
    /// missing is lines, as clear as `lines`. False: there are no pieces of it, or they are not ready yet.
    pub fn paint(&self, p: &Painter, key: &str, on: Rect, share: f32, lines: f32) -> bool {
        self.draw(p, key, on, share, lines, false)
    }

    /// The same for something that isn't being made just now: every piece is there or missing, none is on its way.
    pub fn still(&self, p: &Painter, key: &str, on: Rect, share: f32, lines: f32) -> bool {
        self.draw(p, key, on, share, lines, true)
    }

    /// Only the lines of a thing, small, in the same place as its picture would have. False: there is no picture of it, or
    /// they are not ready yet.
    pub fn outline(&self, p: &Painter, key: &str, on: Rect, strength: f32) -> bool {
        let of =
            |all: &[(&'static str, &'static [u8])]| all.binary_search_by_key(&key, |(k, _)| k).ok().map(|n| all[n]);
        let pixels = on.width() * p.pixels_per_point();
        let (key, finer, from) = match (of(PARTS), of(LARGE), of(MODELS)) {
            (Some((key, parts)), Some((_, large)), _) => (key, finer(pixels), Err((large, parts))),
            // Without pieces its small picture has to do.
            (_, _, Some((key, small))) => (key, if pixels < 110.0 { 2 } else { 1 }, Ok(small)),
            _ => return false,
        };
        let mut kept = self.1.borrow_mut();
        // Also those that are out of sight by now, or they would keep the others waiting for ever.
        for one in kept.iter_mut() {
            match one.coming.as_ref().map(Receiver::try_recv) {
                None => continue,
                Some(Err(TryRecvError::Empty)) => {
                    p.ctx().request_repaint();
                    continue;
                }
                Some(Ok(Some((image, scale, middle)))) => {
                    let sheet = p.ctx().load_texture(format!("outline {}", one.key), image, TextureOptions::LINEAR);
                    one.made = Some((sheet, scale, middle));
                }
                Some(_) => {}
            }
            one.coming = None;
        }
        let one = match kept.iter().position(|o| o.key == key && o.finer == finer) {
            Some(at) => kept.remove(at),
            None if kept.iter().filter(|o| o.coming.is_some()).count() >= AT_ONCE => {
                p.ctx().request_repaint();
                return false;
            }
            None => {
                let (ready, coming) = channel();
                std::thread::spawn(move || {
                    // Nobody may want it any more.
                    let _ = ready.send(match from {
                        Err((large, parts)) => edges(key, &read_webp(large), &read_webp(parts), finer),
                        Ok(small) => {
                            let picture = read_png(small);
                            edges(key, &picture, &traced(&picture), finer)
                        }
                    });
                });
                p.ctx().request_repaint();
                Outline { key, finer, coming: Some(coming), made: None }
            }
        };
        if let Some((sheet, scale, middle)) = &one.made {
            let side = (sheet.resolution()[0] * finer) as f32;
            let first = on.center() - vec2(middle[0], middle[1]) * *scale / side * on.width();
            let place = Rect::from_min_size(first, Vec2::splat(*scale * on.width()));
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            for by in [vec2(-0.8, 0.0), vec2(0.8, 0.0), vec2(0.0, -0.8), vec2(0.0, 0.8)] {
                p.image(sheet.id(), place.translate(by), whole, LIT.gamma_multiply(0.2 * strength));
            }
            p.image(sheet.id(), place, whole, LIT.gamma_multiply(strength));
        }
        let drawn = one.made.is_some();
        kept.push(one);
        if kept.len() > OUTLINES {
            kept.remove(0);
        }
        drawn
    }

    fn draw(&self, p: &Painter, key: &str, on: Rect, share: f32, lines: f32, still: bool) -> bool {
        let Ok(n) = PARTS.binary_search_by_key(&key, |(k, _)| k) else { return false };
        let (key, parts) = PARTS[n];
        let Ok(n) = LARGE.binary_search_by_key(&key, |(k, _)| k) else { return false };
        let mut kept = self.0.borrow_mut();
        let mut one = match kept.iter().position(|t| t.key == key) {
            Some(at) => kept.remove(at),
            None => {
                let (ready, coming) = channel();
                std::thread::spawn(move || {
                    // Nobody may want it any more.
                    let _ = ready.send(cut(key, &read_webp(LARGE[n].1), &read_webp(parts)));
                });
                Thing { key, coming, made: None }
            }
        };
        if one.made.is_none() {
            match one.coming.try_recv() {
                Ok(Some(mut cut)) => {
                    let load = |name: &str, image: &mut ColorImage| {
                        let image = std::mem::replace(image, ColorImage::filled([1, 1], Color32::TRANSPARENT));
                        p.ctx().load_texture(format!("{name} {key}"), image, TextureOptions::LINEAR)
                    };
                    let sheets = [load("pieces", &mut cut.sheet), load("lines", &mut cut.lines)];
                    one.made = Some((cut, sheets));
                }
                Err(TryRecvError::Empty) => p.ctx().request_repaint(),
                _ => {}
            }
        }
        if let Some((cut, sheets)) = &one.made {
            cut.paint(p, sheets, on, share, lines, still);
        }
        let drawn = one.made.is_some();
        kept.push(one);
        if kept.len() > KEPT {
            kept.remove(0);
        }
        drawn
    }
}

impl Cut {
    fn paint(&self, p: &Painter, sheets: &[TextureHandle; 2], on: Rect, share: f32, lines: f32, still: bool) {
        let side = sheets[1].resolution()[0] as f32;
        let to = |at: Pos2| {
            let from = vec2(at.x - self.middle[0], at.y - self.middle[1]) * self.scale / side;
            on.center() + from * on.width()
        };
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if lines > 0.0 && share < 1.0 {
            // Twice: once wide and faint, as a shine, and once as the line itself.
            let place = Rect::from_min_max(to(pos2(0.0, 0.0)), to(pos2(side, side)));
            for by in [vec2(-1.2, 0.0), vec2(1.2, 0.0), vec2(0.0, -1.2), vec2(0.0, 1.2)] {
                p.image(sheets[1].id(), place.translate(by), whole, LIT.gamma_multiply(0.16 * lines));
            }
            p.image(sheets[1].id(), place, whole, LIT.gamma_multiply(lines));
        }
        let count = self.pieces.len() as f32;
        let mut mesh = Mesh::with_texture(sheets[0].id());
        for (n, piece) in self.pieces.iter().enumerate() {
            let begins = n as f32 / count.max(1.0) * (1.0 - FLIES);
            let mut part = ((share - begins) / FLIES).clamp(0.0, 1.0);
            if still {
                part = part.round();
            }
            if part <= 0.0 {
                continue;
            }
            let left = (1.0 - part).powi(3);
            let home = Rect::from_min_max(to(piece.home.min), to(piece.home.max));
            // Out of the middle, a little upwards; what lies in the middle comes from above.
            let out = home.center() - on.center() + vec2(0.0, -0.12 * on.height());
            let way = out / out.length().max(1.0);
            let middle = home.center() + way * left * on.width() * 0.45;
            let turn = left * if n % 2 == 0 { 0.8 } else { -0.8 };
            let (sin, cos) = turn.sin_cos();
            let half = home.size() * 0.5 * (1.0 + 0.12 * left);
            let colour = Color32::from_white_alpha((255.0 * (part * 5.0).min(1.0)) as u8);
            let first = mesh.vertices.len() as u32;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let at = vec2(half.x * x, half.y * y);
                let pos = middle + vec2(at.x * cos - at.y * sin, at.x * sin + at.y * cos);
                let uv = pos2(
                    if x < 0.0 { piece.sheet.left() } else { piece.sheet.right() },
                    if y < 0.0 { piece.sheet.top() } else { piece.sheet.bottom() },
                );
                mesh.vertices.push(egui::epaint::Vertex { pos, uv, color: colour });
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
        p.add(Shape::mesh(mesh));
    }
}

/// The lines alone, made smaller without getting faint.
fn edges(key: &str, picture: &ColorImage, parts: &ColorImage, finer: usize) -> Option<Lines> {
    let (scale, middle) = framing(key, picture)?;
    let [w, h] = parts.resolution();
    let small = [w / finer, h / finer];
    let mean = |x: usize, y: usize| {
        let all = (0..finer * finer).map(|i| parts.pixels()[(y * finer + i / finer) * w + x * finer + i % finer].g());
        let (sum, most) = all.fold((0, 0), |(sum, most), n| (sum + u32::from(n), most.max(n)));
        // A line that goes through it once lights it, and many faint ones stay faint.
        Color32::from_white_alpha((sum / finer as u32).min(u32::from(most)) as u8)
    };
    let lines = (0..small[0] * small[1]).map(|i| mean(i % small[0], i / small[0])).collect();
    Some((ColorImage::new(small, lines), scale, middle))
}

/// Lines for a thing that was never cut into pieces: where its picture ends, and where light and dark meet in it.
fn traced(picture: &ColorImage) -> ColorImage {
    let [w, h] = picture.resolution();
    let mut soft: Vec<[f32; 2]> = picture
        .pixels()
        .iter()
        .map(|c| [f32::from(c.a()), 0.3 * f32::from(c.r()) + 0.6 * f32::from(c.g()) + 0.1 * f32::from(c.b())])
        .collect();
    let near = |of: &[[f32; 2]], x: usize, y: usize, dx: i32, dy: i32| {
        let (x, y) = (x as i32 + dx, y as i32 + dy);
        let inside = x >= 0 && y >= 0 && x < w as i32 && y < h as i32;
        if inside {
            of[y as usize * w + x as usize]
        } else {
            [0.0; 2]
        }
    };
    // Grain of wood and straw is no line.
    for (dx, dy) in [(1, 0), (0, 1), (1, 0), (0, 1)] {
        let old = soft.clone();
        for (i, to) in soft.iter_mut().enumerate() {
            let [a, b, c] = [-1, 0, 1].map(|n| near(&old, i % w, i / w, dx * n, dy * n));
            *to = [0, 1].map(|k| 0.25 * a[k] + 0.5 * b[k] + 0.25 * c[k]);
        }
    }
    let slope: Vec<[f32; 2]> = (0..w * h)
        .map(|i| {
            let at = |dx, dy| near(&soft, i % w, i / w, dx, dy);
            let (right, left, down, up) = (at(1, 0), at(-1, 0), at(0, 1), at(0, -1));
            // The rim counts as much as the strongest line inside.
            let [rim, inner] = [0, 1].map(|k| [right[k] - left[k], down[k] - up[k]]);
            if rim[0].hypot(rim[1]) > 40.0 {
                rim
            } else {
                inner.map(|v| 2.0 * v)
            }
        })
        .collect();
    let steep = |x: usize, y: usize, dx: i32, dy: i32| {
        let [a, b] = near(&slope, x, y, dx, dy);
        a.hypot(b)
    };
    let line = |i: usize| {
        let (x, y, [a, b]) = (i % w, i / w, slope[i]);
        let here = a.hypot(b);
        // Only the crest, so that a line stays thin.
        let way = |v: f32| if v.abs() > 0.38 * here { v.signum() as i32 } else { 0 };
        let (dx, dy) = (way(a), way(b));
        let crest = here >= steep(x, y, dx, dy) && here > steep(x, y, -dx, -dy);
        if crest {
            ((here - 26.0) * 4.0).clamp(0.0, 255.0) as u8
        } else {
            0
        }
    };
    ColorImage::new([w, h], (0..w * h).map(|i| Color32::from_rgb(0, line(i), 0)).collect())
}

/// Cuts the picture along the pieces and lays them beside each other.
fn cut(key: &str, picture: &ColorImage, parts: &ColorImage) -> Option<Cut> {
    let [w, h] = picture.resolution();
    if parts.resolution() != [w, h] {
        return None;
    }
    let (scale, middle) = framing(key, picture)?;
    let mut of: Vec<u8> = parts.pixels().iter().map(|c| c.r()).collect();
    // The soft rim of the picture belongs to the piece beside it.
    for _ in 0..2 {
        let old = of.clone();
        for i in (0..w * h).filter(|i| old[*i] == 0 && picture.pixels()[*i].a() > 0) {
            let (x, y) = (i % w, i / w);
            let near = [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)];
            of[i] = near.iter().filter(|(there, _)| *there).map(|(_, n)| old[*n]).max().unwrap_or(0);
        }
    }
    let most = usize::from(*of.iter().max()?);
    let mut boxes = vec![([w, h], [0usize, 0usize]); most + 1];
    for (i, n) in of.iter().enumerate() {
        let (low, high) = &mut boxes[usize::from(*n)];
        *low = [low[0].min(i % w), low[1].min(i / w)];
        *high = [high[0].max(i % w + 1), high[1].max(i / w + 1)];
    }
    // The tallest first, in rows, with a clear pixel around each so that none shines into the next.
    let mut found: Vec<usize> = (1..=most).filter(|n| boxes[*n].1[0] > 0).collect();
    found.sort_by_key(|n| std::cmp::Reverse(boxes[*n].1[1] - boxes[*n].0[1]));
    let (mut x, mut y, mut tall) = (1, 1, 0);
    let mut places = vec![[0usize; 2]; most + 1];
    let span = |n: usize| [boxes[n].1[0] - boxes[n].0[0], boxes[n].1[1] - boxes[n].0[1]];
    for &n in &found {
        let [wide, high] = span(n);
        if x + wide + 1 > SHEET.max(w + 2) {
            (x, y, tall) = (1, y + tall + 2, 0);
        }
        places[n] = [x, y];
        (x, tall) = (x + wide + 2, tall.max(high));
    }
    let size = [SHEET.max(w + 2), y + tall + 1];
    let mut sheet = ColorImage::filled(size, Color32::TRANSPARENT);
    let mut pieces = vec![];
    found.sort_unstable();
    for &n in &found {
        let ([left, top], [wide, high]) = (boxes[n].0, span(n));
        let [x, y] = places[n];
        for row in 0..high {
            for col in 0..wide {
                let from = (top + row) * w + left + col;
                if usize::from(of[from]) == n {
                    sheet.pixels_mut()[(y + row) * size[0] + x + col] = picture.pixels()[from];
                }
            }
        }
        let on = |v: usize, of: usize| v as f32 / of as f32;
        pieces.push(Piece {
            sheet: Rect::from_min_max(
                pos2(on(x, size[0]), on(y, size[1])),
                pos2(on(x + wide, size[0]), on(y + high, size[1])),
            ),
            home: Rect::from_min_size(pos2(left as f32, top as f32), Vec2::new(wide as f32, high as f32)),
        });
    }
    let lines = parts.pixels().iter().map(|c| Color32::from_white_alpha(c.g())).collect();
    Some(Cut { pieces, sheet, lines: ColorImage::new([w, h], lines), scale, middle })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cut fits the picture it was made for, and all of the picture belongs to some piece.
    #[test]
    fn the_pieces_make_the_whole_picture() {
        for key in ["item.barrel", "item.pulley", "item.stone_axe"] {
            let of = |all: &[(&str, &'static [u8])]| read_webp(all.iter().find(|(k, _)| *k == key).expect(key).1);
            let picture = of(LARGE);
            let cut = cut(key, &picture, &of(PARTS)).expect(key);
            assert!(cut.pieces.len() > 3, "{key}: {}", cut.pieces.len());
            let seen = |c: &ColorImage| c.pixels().iter().filter(|c| c.a() > 128).count() as f64;
            assert!(seen(&cut.sheet) > 0.99 * seen(&picture), "{key}: {} of {}", seen(&cut.sheet), seen(&picture));
        }
    }

    /// A thing without pieces has lines too: thin ones, along its rim and inside it.
    #[test]
    fn every_picture_has_lines() {
        for key in ["structure.plank_floor", "arms.gale", "machine.hearth"] {
            let picture = read_png(MODELS.iter().find(|(k, _)| *k == key).expect(key).1);
            let lit = traced(&picture).pixels().iter().filter(|c| c.g() > 100).count();
            let seen = picture.pixels().iter().filter(|c| c.a() > 128).count();
            assert!(lit > 150 && lit * 2 < seen, "{key}: {lit} of {seen}");
        }
    }
}
