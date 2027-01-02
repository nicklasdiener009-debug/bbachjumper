//! The C interface. `include/ff_menus.h` says what each part means; the structs here must have
//! the same fields in the same order (`tests/c/try.c` would notice).
//!
//! The only place with unsafe code. Callers promise what the header says about pointers.
#![allow(unsafe_code)]

use crate::{Door, Keys, Menus, Painted, Play, Screen, Want};
use egui::{pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, TextureId};
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::ptr::{null, null_mut};

const VERSION: u32 = 1;
/// Points that one notch of the wheel moves a list.
pub(crate) const NOTCH: f32 = 60.0;

type Answer = unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_char;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfmDoor {
    with: *mut c_void,
    ask: Option<Answer>,
    send: Option<Answer>,
}

#[repr(C)]
pub struct FfmVertex {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    colour: [u8; 4],
}

#[repr(C)]
pub struct FfmPart {
    texture: u64,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    vertices: *const FfmVertex,
    vertex_count: usize,
    indices: *const u32,
    index_count: usize,
}

#[repr(C)]
pub struct FfmPatch {
    texture: u64,
    whole: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    reserved: u32,
    pixels: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfmHold {
    kind: *const c_char,
    id: *const c_char,
}

#[repr(C)]
pub struct FfmPicture {
    patches: *const FfmPatch,
    patch_count: usize,
    parts: *const FfmPart,
    part_count: usize,
    gone: *const u64,
    gone_count: usize,
    holds: *const FfmHold,
    hold_count: usize,
    open: u32,
    reserved: u32,
}

#[repr(C)]
pub struct FfmPlay {
    slots: *const FfmHold,
    slot_count: usize,
    held: FfmHold,
    hint: *const c_char,
    hint_is_bad: u32,
    taking: f32,
}

/// The engine's side of the door.
struct Outside {
    with: *mut c_void,
    ask: Answer,
    send: Answer,
}

impl Outside {
    fn call(&self, what: Answer, text: &Value) -> Value {
        let Ok(text) = CString::new(text.to_string()) else { return Value::Null };
        // SAFETY: the caller of `ffm_open` promised working functions and answers that last.
        let answer = unsafe { read(what(self.with, text.as_ptr())) };
        answer.and_then(|a| serde_json::from_str(&a).ok()).unwrap_or(Value::Null)
    }
}

impl Door for Outside {
    fn ask(&self, question: &Value) -> Value {
        self.call(self.ask, question)
    }
    fn send(&mut self, wish: &Value) -> Value {
        self.call(self.send, wish)
    }
}

struct Sample(ff_screens::Screens);

impl Door for Sample {
    fn ask(&self, question: &Value) -> Value {
        self.0.ask(question)
    }
    fn send(&mut self, wish: &Value) -> Value {
        self.0.send(wish)
    }
}

/// What the last picture points to.
#[derive(Default)]
struct Kept {
    vertices: Vec<Vec<FfmVertex>>,
    indices: Vec<Vec<u32>>,
    pixels: Vec<Vec<u8>>,
    texts: Vec<CString>,
    patches: Vec<FfmPatch>,
    parts: Vec<FfmPart>,
    gone: Vec<u64>,
    holds: Vec<FfmHold>,
    picture: Option<Box<FfmPicture>>,
}

pub struct FfmMenus {
    menus: Menus,
    door: Box<dyn Door>,
    events: Vec<Event>,
    /// In pixels; none while it is outside the window.
    mouse: Option<Pos2>,
    pixels: f32,
    with: Modifiers,
    kept: Kept,
    /// What the engine hasn't been told yet, and the last it was told.
    news: VecDeque<CString>,
    told: CString,
    /// A mistake inside happened: from then on nothing is drawn, and the game goes on.
    broken: bool,
}

/// # Safety
/// `text` is null or ends with a zero.
unsafe fn read(text: *const c_char) -> Option<String> {
    // SAFETY: promised by the caller.
    (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned())
}

/// # Safety
/// `list` is null or has `count` parts.
unsafe fn list<'a, T>(list: *const T, count: usize) -> &'a [T] {
    if list.is_null() || count == 0 {
        return &[];
    }
    // SAFETY: promised by the caller.
    unsafe { std::slice::from_raw_parts(list, count) }
}

/// No mistake in here may run on into the engine.
///
/// # Safety
/// `menus` is null or comes from `ffm_open` and isn't closed yet.
unsafe fn with<T>(menus: *mut FfmMenus, otherwise: T, act: impl FnOnce(&mut FfmMenus) -> T) -> T {
    // SAFETY: promised by the caller.
    let Some(m) = (unsafe { menus.as_mut() }) else { return otherwise };
    if m.broken {
        return otherwise;
    }
    match catch_unwind(AssertUnwindSafe(|| act(m))) {
        Ok(answer) => answer,
        Err(_) => {
            m.broken = true;
            otherwise
        }
    }
}

/// For another crate in the same library, with a door of its own.
#[doc(hidden)]
pub fn start(version: u32, door: impl FnOnce() -> Option<Box<dyn Door>>) -> *mut FfmMenus {
    if version != VERSION {
        return null_mut();
    }
    let made = catch_unwind(AssertUnwindSafe(|| {
        let door = door()?;
        let menus = Menus::new(&*door);
        menus.read_ahead();
        Some(FfmMenus {
            menus,
            door,
            events: vec![],
            mouse: None,
            pixels: 1.0,
            with: Modifiers::NONE,
            kept: Kept::default(),
            news: VecDeque::new(),
            told: CString::default(),
            broken: false,
        })
    }));
    made.ok().flatten().map_or(null_mut(), |m| Box::into_raw(Box::new(m)))
}

#[no_mangle]
pub extern "C" fn ffm_version() -> u32 {
    VERSION
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_open(version: u32, door: *const FfmDoor) -> *mut FfmMenus {
    // SAFETY: the caller passes a door or null; it is copied.
    let door = unsafe { door.as_ref() }.copied();
    start(version, || {
        let door = door?;
        Some(Box::new(Outside { with: door.with, ask: door.ask?, send: door.send? }))
    })
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_open_sample(version: u32, root: *const c_char) -> *mut FfmMenus {
    // SAFETY: the caller passes a text or null.
    let root = unsafe { read(root) };
    start(version, || {
        let root = root?;
        let root = Path::new(&root);
        let game = std::fs::read_to_string(root.join("crates/screens/sample/game.json")).ok()?;
        let all = ff_screens::Catalogue::load(&root.join("content"), "en").ok()?;
        Some(Box::new(Sample(ff_screens::Screens::new(all, serde_json::from_str(&game).ok()?))))
    })
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_close(menus: *mut FfmMenus) {
    if !menus.is_null() {
        // SAFETY: the handle comes from `ffm_open` and is closed only once.
        let menus = unsafe { Box::from_raw(menus) };
        let _ = catch_unwind(AssertUnwindSafe(|| drop(menus)));
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_show(menus: *mut FfmMenus, screen: *const c_char, about: u64) -> u32 {
    unsafe {
        with(menus, 0, |m| match read(screen) {
            // A key of its own, but no screen: the team is shown where the player looks.
            Some(name) if name == "ping" => {
                m.menus.point();
                1
            }
            // The window is to be closed. 0: let it.
            Some(name) if name == "quit" => m.menus.ask_leave(&*m.door).into(),
            // The same: no screen, the menus know what is in the bag.
            Some(name) if name == "eat" => {
                m.menus.eat(&mut *m.door);
                1
            }
            Some(name) if name == "grow" => {
                m.menus.grow(&mut *m.door);
                1
            }
            // The key of a quick slot, counted from 0.
            Some(name) if name == "slot" => {
                m.menus.use_slot(about as usize, &mut *m.door);
                1
            }
            name => match name.and_then(|name| Screen::named(&name, about)) {
                Some(screen) => {
                    m.menus.open(screen.of_store(&*m.door));
                    1
                }
                None => 0,
            },
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_hide(menus: *mut FfmMenus) {
    unsafe { with(menus, (), |m| m.menus.close()) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_refuse(menus: *mut FfmMenus, why: *const c_char) {
    unsafe { with(menus, (), |m| m.menus.refuse(&read(why).unwrap_or_default())) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_play(menus: *mut FfmMenus, play: *const FfmPlay) {
    unsafe {
        with(menus, (), |m| {
            let Some(p) = play.as_ref() else { return };
            let both = |h: &FfmHold| (read(h.kind).unwrap_or_default(), read(h.id).unwrap_or_default());
            m.menus.play = Play {
                slots: list(p.slots, p.slot_count).iter().map(both).collect(),
                held: both(&p.held),
                hint: read(p.hint).unwrap_or_default(),
                hint_is_bad: p.hint_is_bad != 0,
                taking: if p.taking.is_finite() { p.taking.clamp(0.0, 1.0) } else { 0.0 },
                keys: std::mem::take(&mut m.menus.play.keys),
            };
        });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_mouse(menus: *mut FfmMenus, x: f32, y: f32) {
    unsafe {
        with(menus, (), |m| {
            if x.is_finite() && y.is_finite() {
                m.mouse = Some(pos2(x, y));
                m.events.push(Event::PointerMoved(pos2(x / m.pixels, y / m.pixels)));
            }
        });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_mouse_gone(menus: *mut FfmMenus) {
    unsafe {
        with(menus, (), |m| {
            if m.mouse.take().is_some() {
                m.events.push(Event::PointerGone);
            }
        });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_button(menus: *mut FfmMenus, button: u32, down: u32) {
    unsafe {
        with(menus, (), |m| {
            let button = match button {
                0 => PointerButton::Primary,
                1 => PointerButton::Secondary,
                2 => PointerButton::Middle,
                _ => return,
            };
            let Some(at) = m.mouse else { return };
            m.events.push(Event::PointerButton {
                pos: pos2(at.x / m.pixels, at.y / m.pixels),
                button,
                pressed: down != 0,
                modifiers: m.with,
            });
        });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_wheel(menus: *mut FfmMenus, notches: f32) {
    unsafe {
        with(menus, (), |m| {
            if notches.is_finite() {
                m.events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, notches * NOTCH),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: m.with,
                });
            }
        });
    }
}

fn key_of(key: u32) -> Option<Key> {
    const NAMED: [Key; 14] = [
        Key::Enter,
        Key::Escape,
        Key::Tab,
        Key::Backspace,
        Key::Delete,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Space,
    ];
    match key {
        1..=14 => Some(NAMED[key as usize - 1]),
        48..=57 | 65..=90 => Key::from_name(&char::from(key as u8).to_string()),
        _ => None,
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_key(menus: *mut FfmMenus, key: u32, down: u32, with_keys: u32) {
    unsafe {
        with(menus, (), |m| {
            let command = with_keys & 2 != 0;
            m.with = Modifiers {
                shift: with_keys & 1 != 0,
                command,
                ctrl: command,
                alt: with_keys & 4 != 0,
                mac_cmd: false,
            };
            if let Some(key) = key_of(key) {
                match key {
                    Key::V if command && down != 0 => return m.tell(&json!({"paste": true})),
                    Key::C if command && down != 0 => m.events.push(Event::Copy),
                    Key::X if command && down != 0 => m.events.push(Event::Cut),
                    _ => {}
                }
                m.events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed: down != 0,
                    repeat: false,
                    modifiers: m.with,
                });
            }
        });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_text(menus: *mut FfmMenus, text: *const c_char) {
    unsafe {
        with(menus, (), |m| {
            let text: String = read(text).unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
            // With Alt as well it is AltGr, which writes signs on many keyboards.
            let shortcut = m.with.command && !m.with.alt;
            if !text.is_empty() && !shortcut {
                m.events.push(Event::Text(text));
            }
        });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_frame(menus: *mut FfmMenus, width: u32, height: u32, seconds: f64) -> *const FfmPicture {
    unsafe {
        with(menus, null(), |m| {
            if width == 0 || height == 0 || !seconds.is_finite() {
                return null();
            }
            for why in m.door.refused() {
                m.menus.refuse(&why);
            }
            for news in m.door.news() {
                m.menus.hear(&news);
            }
            let events = std::mem::take(&mut m.events);
            let painted = m.menus.frame(&mut *m.door, [width, height], seconds, events);
            m.pixels = painted.pixels;
            let wants = m.menus.wants();
            m.kept = Kept::default();
            let mut holds = vec![];
            for want in wants {
                match want {
                    Want::Hold { kind, id } => holds.push([kind, id]),
                    Want::Slot { slot, kind, id } => m.tell(&json!({"slot": slot, "kind": kind, "id": id})),
                    Want::Set { what, to } => m.tell(&json!({"set": what, "to": to})),
                    Want::Keys(changed) => m.tell(&json!({"keys": changed})),
                    Want::UsualKeys => m.tell(&json!({"usual_keys": true})),
                    Want::PadButtons(changed) => m.tell(&json!({"pad": changed})),
                    Want::Leave => m.tell(&json!({"leave": true})),
                    Want::Home => m.tell(&json!({"home": true})),
                    Want::Act(action) => m.tell(&json!({"act": action})),
                    Want::Paste => m.tell(&json!({"paste": true})),
                    Want::Copy(text) => m.tell(&json!({"copy": text})),
                    Want::Sound(name) => m.tell(&json!({"sound": name})),
                }
            }
            m.kept.keep(painted, holds, m.menus.is_open())
        })
    }
}

impl FfmMenus {
    fn tell(&mut self, news: &Value) {
        self.news.extend(CString::new(news.to_string()));
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_settings(menus: *mut FfmMenus, settings: *const c_char) -> u32 {
    unsafe {
        with(menus, 0, |m| {
            let given = read(settings).and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(Value::Null);
            let (Some(values), Some(keys)) = (given["values"].as_object(), given["keys"].as_object()) else {
                return 0;
            };
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            let all = |keys: &Map<String, Value>| keys.iter().map(|(a, key)| (a.clone(), text(key))).collect();
            m.menus.set(
                values.clone(),
                Keys {
                    labels: all(keys),
                    names: given["names"].as_object().map(all).unwrap_or_default(),
                    taken: given["taken"].as_array().into_iter().flatten().map(text).collect(),
                    pad: given["pad"].as_object().map(all).unwrap_or_default(),
                },
            );
            1
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_change_key(menus: *mut FfmMenus, action: *const c_char) -> u32 {
    unsafe { with(menus, 0, |m| read(action).is_some_and(|a| m.menus.change_key(&a)).into()) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_pad(menus: *mut FfmMenus, pad: u32) {
    unsafe { with(menus, (), |m| m.menus.set_pad(pad != 0)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_pressed(menus: *mut FfmMenus, key: *const c_char) -> u32 {
    unsafe { with(menus, 0, |m| read(key).is_some_and(|k| m.menus.pressed(&k)).into()) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_news(menus: *mut FfmMenus) -> *const c_char {
    unsafe {
        with(menus, null(), |m| match m.news.pop_front() {
            Some(news) => {
                m.told = news;
                m.told.as_ptr()
            }
            None => null(),
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_paste(menus: *mut FfmMenus, text: *const c_char) {
    unsafe { with(menus, (), |m| m.menus.paste(&read(text).unwrap_or_default())) }
}

/// Ours are the numbers that count up; the engine's own textures aren't used.
fn number(id: TextureId) -> u64 {
    match id {
        TextureId::Managed(n) => n,
        TextureId::User(n) => u64::MAX - n,
    }
}

impl Kept {
    fn keep(&mut self, mut painted: Painted, holds: Vec<[String; 2]>, open: bool) -> *const FfmPicture {
        let pixels = painted.pixels;
        for (id, changes) in &painted.textures.set {
            for change in changes {
                let egui::ImageData::Color(image) = &change.image;
                let [width, height] = change.image.resolution();
                let [x, y] = change.pos.unwrap_or([0, 0]);
                let bytes =
                    image.pixels().iter().map(|c| [c.b(), c.g(), c.r(), c.a()]).collect::<Vec<_>>().into_flattened();
                self.patches.push(FfmPatch {
                    texture: number(*id),
                    whole: u32::from(change.pos.is_none()),
                    x: x as u32,
                    y: y as u32,
                    width: width as u32,
                    height: height as u32,
                    reserved: 0,
                    pixels: bytes.as_ptr(),
                });
                self.pixels.push(bytes);
            }
        }
        self.gone = painted.textures.free.iter().map(|id| number(*id)).collect();
        painted.textures.clear();
        for shape in painted.shapes {
            let egui::epaint::Primitive::Mesh(mesh) = shape.primitive else { continue };
            let vertices: Vec<FfmVertex> = mesh
                .vertices
                .iter()
                .map(|v| FfmVertex {
                    x: v.pos.x * pixels,
                    y: v.pos.y * pixels,
                    u: v.uv.x,
                    v: v.uv.y,
                    colour: v.color.to_array(),
                })
                .collect();
            let edge = |v: f32| (v * pixels).round() as i32;
            let cut = shape.clip_rect;
            self.parts.push(FfmPart {
                texture: number(mesh.texture_id),
                left: edge(cut.min.x),
                top: edge(cut.min.y),
                right: edge(cut.max.x),
                bottom: edge(cut.max.y),
                vertices: vertices.as_ptr(),
                vertex_count: vertices.len(),
                indices: mesh.indices.as_ptr(),
                index_count: mesh.indices.len(),
            });
            self.vertices.push(vertices);
            self.indices.push(mesh.indices);
        }
        for hold in holds {
            let [kind, id] = hold.map(|t| CString::new(t).unwrap_or_default());
            self.holds.push(FfmHold { kind: kind.as_ptr(), id: id.as_ptr() });
            self.texts.extend([kind, id]);
        }
        let picture = FfmPicture {
            patches: self.patches.as_ptr(),
            patch_count: self.patches.len(),
            parts: self.parts.as_ptr(),
            part_count: self.parts.len(),
            gone: self.gone.as_ptr(),
            gone_count: self.gone.len(),
            holds: self.holds.as_ptr(),
            hold_count: self.holds.len(),
            open: u32::from(open),
            reserved: 0,
        };
        &**self.picture.insert(Box::new(picture))
    }
}
