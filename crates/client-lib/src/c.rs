//! The functions of `include/ff_game.h`, which need more than one of the crates in here.
//!
//! Callers promise what the header says about pointers.
#![allow(unsafe_code)]

use crate::cover::{cover, FfCover};
use crate::draw::Drawing;
use crate::host::Host;
use crate::real::{Known, Real};
use crate::shade::Shade;
use crate::sound::{Hears, Listening};
use crate::weather::{turned, weather, FfWeather};
use crate::Lobby;
use ff_api::{EntityId, Event};
use ff_client_core::c::{
    ff_frame, read_sized, read_text, round_maps, with, write_text, FfBlow, FfClient, FfFights, FfMe, FfOre, FfPoint,
    FfPos, FfRoundMap, FfSpell, FfSword,
};
use ff_drawing::{BatchHead, Good, Moved, Pile, Row};
use ff_menus::c::{start, FfmMenus};
use ff_menus::{Blow, Door, Fight, Rival, Spell};
use ff_sound::{Head, Speaker, Volumes};
use ff_terrain::Map;
use serde_json::Value;
use std::cell::RefCell;
use std::ffi::{c_char, CStr, CString};
use std::mem::offset_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{null, null_mut};
use std::sync::Arc;

const BAD_CALL: i32 = -1;
const NO_SUCH_THING: i32 = 1;

/// The same fields as in `ff_draw.h`.
#[repr(C)]
pub struct FfDraw {
    size: u32,
    clock: f32,
    batches: *const BatchHead,
    batch_count: usize,
    rows: *const Row,
    row_count: usize,
    piles: *const Pile,
    pile_count: usize,
    goods: *const Good,
    good_count: usize,
    moved: *const Moved,
    moved_count: usize,
}

/// What this library keeps with a running game.
struct Guest {
    drawing: Drawing,
    face: FfDraw,
    missing: CString,
    shade: Shade,
}

fn guest(client: &mut FfClient) -> Option<&mut Guest> {
    client.guest.as_mut()?.downcast_mut()
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_prepare(
    client: *mut FfClient,
    text: *const c_char,
    why: *mut c_char,
    why_size: usize,
) -> i32 {
    // SAFETY: the caller passes a text that ends with a zero, or null.
    let text = (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) });
    let mut done = Err("a mistake inside the library, or no game".to_owned());
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, (), |c| {
            let text = text.and_then(|t| t.to_str().ok()).ok_or("the text can't be read".to_owned());
            done = text.and_then(|t| crate::prepare(&mut c.client, t));
        })
    };
    let Err(wrong) = done else { return 0 };
    // SAFETY: the caller has `why_size` bytes at `why`, or passes null.
    unsafe { write_text(&wrong, why, why_size) };
    BAD_CALL
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_draw_models(client: *mut FfClient, marks: *const c_char) -> i32 {
    // SAFETY: the caller passes a text that ends with a zero, or null.
    let marks = (!marks.is_null()).then(|| unsafe { CStr::from_ptr(marks) });
    let Some(drawing) = marks.and_then(|m| m.to_str().ok()).and_then(|m| Drawing::new(m).ok()) else {
        return BAD_CALL;
    };
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, BAD_CALL, |c| {
            c.guest =
                Some(Box::new(Guest { drawing, face: empty(), missing: CString::default(), shade: Shade::default() }));
            0
        })
    }
}

/// What was built and what is gone since the last update.
///
/// # Safety
/// The handle is open, or null.
unsafe fn news(client: *mut FfClient) -> Option<(Vec<EntityId>, Vec<EntityId>)> {
    // SAFETY: the frame and what it points to stay until the next update.
    unsafe {
        let f = ff_frame(client).as_ref()?;
        let built = (0..f.built_count).map(|n| EntityId((*f.built.add(n)).entity)).collect();
        Some((built, (0..f.gone_count).map(|n| EntityId(*f.gone.add(n))).collect()))
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_draw(client: *mut FfClient) -> *const FfDraw {
    // SAFETY: the caller passes a handle that is open, or null.
    let Some((built, gone)) = (unsafe { news(client) }) else { return null() };
    // SAFETY: as above.
    unsafe {
        with(client, null(), |c| {
            // Taken out for the moment, because it looks at the client.
            let Some(mut kept) = c.guest.take() else { return null() };
            let mut face = null();
            if let Some(g) = kept.downcast_mut::<Guest>() {
                if !built.is_empty() || !gone.is_empty() {
                    g.shade.changed();
                }
                let placed: Vec<EntityId> = (c.events.iter())
                    .filter_map(|e| if let Event::Placed { entity, .. } = e { Some(*entity) } else { None })
                    .collect();
                let t = g.drawing.show(&c.client, &built, &placed, &gone);
                g.face = FfDraw {
                    clock: t.clock,
                    batches: t.batches.as_ptr(),
                    batch_count: t.batches.len(),
                    rows: t.rows.as_ptr(),
                    row_count: t.rows.len(),
                    piles: t.piles.as_ptr(),
                    pile_count: t.piles.len(),
                    goods: t.goods.as_ptr(),
                    good_count: t.goods.len(),
                    moved: t.moved.as_ptr(),
                    moved_count: t.moved.len(),
                    ..empty()
                };
                face = &raw const g.face;
                // Who rides along is shown on the cart as it is drawn.
                let drawn = t.moved.iter().map(|m| {
                    let speed = m.data[1].abs() * std::f32::consts::TAU * ff_drawing::WHEEL;
                    (EntityId(m.entity), [m.at.x, m.at.y, m.at.z], m.facing.turn, speed)
                });
                c.client.set_drawn_carts(drawn);
            }
            c.guest = Some(kept);
            face
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_draw_raise(client: *mut FfClient, entity: u32, metres: f32) -> i32 {
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, BAD_CALL, |c| {
            if c.client.building().get(EntityId(entity)).is_none() {
                return NO_SUCH_THING;
            }
            let Some(g) = guest(c) else { return BAD_CALL };
            g.drawing.raise(EntityId(entity), (metres >= 0.0).then_some(metres));
            0
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_draw_missing(client: *mut FfClient) -> *const c_char {
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, null(), |c| {
            let Some(g) = guest(c) else { return null() };
            let Some(name) = g.drawing.missing().and_then(|n| CString::new(n).ok()) else { return null() };
            g.missing = name;
            g.missing.as_ptr()
        })
    }
}

fn empty() -> FfDraw {
    FfDraw {
        size: size_of::<FfDraw>() as u32,
        clock: 0.0,
        batches: null(),
        batch_count: 0,
        rows: null(),
        row_count: 0,
        piles: null(),
        pile_count: 0,
        goods: null(),
        good_count: 0,
        moved: null(),
        moved_count: 0,
    }
}

/// The game's side of the sound.
pub struct FfSound(Listening);

/// The sound card's side.
pub struct FfSpeaker(Speaker);

/// The same fields as in the header.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfHears {
    size: u32,
    seconds: f32,
    eye: FfPoint,
    turn: f32,
    wind: f32,
    night: f32,
    /// All, people, factory, around, menus.
    volumes: [f32; 5],
    rain: f32,
    music: f32,
    scene: u32,
    voices: f32,
    others: u32,
}

/// Lets no panic out to the engine.
fn calm<T>(bad: T, work: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(bad)
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_sound_open(speaker: *mut *mut FfSpeaker) -> *mut FfSound {
    if speaker.is_null() {
        return null_mut();
    }
    let Some((game, card)) = calm(None, || Listening::new().ok()) else { return null_mut() };
    // SAFETY: the caller gives a place for the second handle.
    unsafe { *speaker = Box::into_raw(Box::new(FfSpeaker(card))) };
    Box::into_raw(Box::new(FfSound(game)))
}

/// # Safety
/// `count` of them stand at `first`, unless there are none.
unsafe fn listed<'a, T>(first: *const T, count: usize) -> &'a [T] {
    if count == 0 {
        return &[];
    }
    // SAFETY: as promised.
    unsafe { std::slice::from_raw_parts(first, count) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_sound_hear(sound: *mut FfSound, client: *mut FfClient, now: *const FfHears) -> i32 {
    // SAFETY: the caller passes handles that are open, or null, and `now` with its size.
    let (Some(sound), Some(now)) = (unsafe { (sound.as_mut(), now.as_ref()) }) else { return BAD_CALL };
    // SAFETY: as above.
    let Some((built, gone)) = (unsafe { news(client) }) else { return BAD_CALL };
    let whole = |x: f32| if x.is_finite() { x } else { 0.0 };
    let share = |x: f32| whole(x).clamp(0.0, 1.0);
    // Below 0: the sound takes it from the sky.
    let sky = |x: f32| if whole(x) < 0.0 { -1.0 } else { share(x) };
    let eye = [now.eye.x, now.eye.y, now.eye.z].map(|v| whole(v as f32));
    let [all, people, factory, around, menus] = now.volumes.map(share);
    let hears = Hears {
        seconds: whole(now.seconds),
        head: Head { at: eye, turn: whole(now.turn) },
        wind: sky(now.wind),
        night: sky(now.night),
        rain: sky(now.rain),
        volumes: Volumes { all, people, factory, around, menus },
        music: share(now.music),
        voices: share(now.voices),
        others: now.others != 0,
        menu: now.scene == 1,
    };
    if now.size as usize != size_of::<FfHears>() {
        return BAD_CALL;
    }
    // SAFETY: the frame and what it points to stay until the next update.
    let (notes, doors, blows) = unsafe {
        let Some(f) = ff_frame(client).as_ref() else { return BAD_CALL };
        let blows = f.fights.as_ref().map_or(&[][..], |f| listed(f.blows, f.blow_count));
        (listed(f.notes, f.note_count), listed(f.doors, f.door_count), blows)
    };
    // SAFETY: as above.
    unsafe {
        with(client, BAD_CALL, |c| {
            sound.0.voices(&mut c.client, &hears);
            let kept = c.guest.as_ref().and_then(|g| g.downcast_ref::<Guest>());
            sound.0.hear(&c.client, kept.map(|g| &g.drawing), &built, &gone, &hears);
            sound.0.told(&c.client, notes, doors, &built);
            sound.0.fought(&c.client, blows);
            c.captions.extend(sound.0.captions());
            // Where no menus read them, they don't pile up.
            c.captions.drain(..c.captions.len().saturating_sub(64));
            0
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_sound_speak(
    sound: *mut FfSound,
    client: *mut FfClient,
    samples: *const f32,
    count: usize,
    channels: u32,
    rate: u32,
    talking: u32,
) -> i32 {
    // SAFETY: the caller passes a handle that is open, or null.
    let Some(sound) = (unsafe { sound.as_mut() }) else { return BAD_CALL };
    if samples.is_null() && count > 0 {
        return BAD_CALL;
    }
    // SAFETY: the caller has `count` numbers there, and an open client or null.
    unsafe {
        let samples = listed(samples, count);
        with(client, BAD_CALL, |c| {
            let channels = channels as usize;
            let good = match talking {
                2 => sound.0.try_out(&mut c.client, samples, channels, rate),
                on => sound.0.speak(&mut c.client, samples, channels, rate, on != 0),
            };
            if good {
                0
            } else {
                NO_SUCH_THING
            }
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_sound_play(
    sound: *mut FfSound,
    name: *const c_char,
    at: *const FfPoint,
    strength: f32,
) -> i32 {
    // SAFETY: the caller passes an open handle, a text that ends with a zero, and a place, or null.
    let (sound, at) = unsafe { (sound.as_mut(), at.as_ref()) };
    let (Some(sound), false) = (sound, name.is_null()) else { return BAD_CALL };
    // SAFETY: as above.
    let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return BAD_CALL };
    let at = at.map(|p| [p.x, p.y, p.z].map(|v| v as f32));
    if !strength.is_finite() || at.is_some_and(|p| p.iter().any(|v| !v.is_finite())) {
        return BAD_CALL;
    }
    calm(BAD_CALL, || if sound.0.play(name, at, strength.clamp(0.0, 4.0)) { 0 } else { NO_SUCH_THING })
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_speaker_fill(speaker: *mut FfSpeaker, samples: *mut f32, frames: u32) {
    if samples.is_null() {
        return;
    }
    // SAFETY: the caller gives room for two samples per frame.
    let out = unsafe {
        samples.write_bytes(0, frames as usize * 2);
        std::slice::from_raw_parts_mut(samples, frames as usize * 2)
    };
    // SAFETY: the caller passes a handle that is open, or null, and used by one thread.
    if let Some(speaker) = unsafe { speaker.as_mut() } {
        calm((), || speaker.0.fill(out));
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_sound_close(sound: *mut FfSound) {
    if !sound.is_null() {
        // SAFETY: it comes from `ff_sound_open` and is closed only once.
        drop(unsafe { Box::from_raw(sound) });
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_speaker_close(speaker: *mut FfSpeaker) {
    if !speaker.is_null() {
        // SAFETY: it comes from `ff_sound_open` and is closed only once.
        drop(unsafe { Box::from_raw(speaker) });
    }
}

/// What the menus show of the own fight.
fn fight(me: &FfMe, fights: &FfFights, swords: &[FfSword], blows: &[FfBlow], spells: &[FfSpell]) -> Fight {
    let place = |p: &FfPoint| [p.x, p.z];
    let own = swords.iter().find(|s| s.own != 0);
    let from = |b: &FfBlow| {
        let striker = swords.iter().find(|s| s.player == b.by);
        place(striker.map_or(&b.at, |s| &s.feet))
    };
    Fight {
        player: me.player as u32,
        armed: own.is_some(),
        weapon: own.map_or(0, |s| s.weapon),
        doing: own.map_or(0, |s| s.doing),
        since: own.map_or(0.0, |s| s.since),
        length: own.map_or(0.0, |s| s.length),
        side: own.map_or(0.0, |s| s.side),
        life: fights.life as f32 / 100.0,
        breath: fights.breath,
        strike_breath: fights.strike_breath,
        hold: [fights.hold_least, fights.hold_most],
        lies: fights.lies != 0,
        gets_up_in: fights.gets_up_in,
        feet: place(&me.feet),
        // where the eyes look; the body follows them more slowly
        turn: me.turn as f32 * 360.0 / 65_536.0,
        answer: fights.answer,
        blows: blows
            .iter()
            .map(|b| Blow { what: b.what, by: b.by, who: b.who, damage: b.damage, from: from(b) })
            .collect(),
        rivals: swords
            .iter()
            .filter(|s| own.is_some_and(|own| own.team != s.team))
            .map(|s| Rival {
                feet: place(&s.feet),
                turn: s.turn,
                weapon: s.weapon,
                doing: s.doing,
                stab: s.stab != 0,
                spent: s.spent != 0,
                since: s.since,
                side: s.side,
            })
            .collect(),
        spells: spells
            .iter()
            .map(|s| Spell { spell: s.spell, at: place(&s.at), radius: s.radius, left: s.left })
            .collect(),
    }
}

/// The running game behind the menus.
struct GameDoor {
    client: *mut FfClient,
    known: RefCell<Known>,
}

impl GameDoor {
    fn open(&self, act: impl FnOnce(&mut Real) -> Value) -> Value {
        let mut answer = Value::Null;
        let mut known = self.known.borrow_mut();
        // SAFETY: the caller of `ffm_open_game` promised that the game outlives the menus and is
        // used by the same thread.
        unsafe { with(self.client, (), |c| answer = act(&mut known.door(&mut c.client))) };
        answer
    }
}

impl Door for GameDoor {
    fn fight(&mut self) -> Option<Fight> {
        // SAFETY: the caller of `ffm_open_game` promised that the game outlives the menus and is
        // used by the same thread; what the frame points to stays until the next update.
        unsafe {
            let frame = ff_frame(self.client).as_ref()?;
            let fights = frame.fights.as_ref()?;
            unsafe fn list<'a, T>(from: *const T, count: usize) -> &'a [T] {
                // SAFETY: the frame says how many there are.
                if count == 0 {
                    &[]
                } else {
                    unsafe { std::slice::from_raw_parts(from, count) }
                }
            }
            let swords = list(fights.swords, fights.sword_count);
            let blows = list(fights.blows, fights.blow_count);
            let spells = list(fights.spells, fights.spell_count);
            Some(fight(&frame.me, fights, swords, blows, spells))
        }
    }

    fn ask(&self, question: &Value) -> Value {
        self.open(|door| door.ask(question))
    }

    fn land(&self) -> Option<Arc<ff_menus::relief::Shape>> {
        let mut land = None;
        self.open(|door| {
            land = door.land();
            Value::Null
        });
        land
    }

    fn send(&mut self, wish: &Value) -> Value {
        self.open(|door| door.send(wish))
    }

    fn news(&mut self) -> Vec<Value> {
        let mut told = vec![];
        // SAFETY: as in `open`.
        unsafe {
            with(self.client, (), |c| {
                told.extend(c.events.iter().filter_map(|e| crate::news(&c.client, e)));
                told.extend(
                    std::mem::take(&mut c.captions).into_iter().map(|what| serde_json::json!({ "what": what })),
                );
            });
        }
        told
    }

    fn refused(&mut self) -> Vec<String> {
        // SAFETY: as above; the frame and its notes stay until the next update.
        let answered: Vec<(u32, u32, i32)> = unsafe {
            let Some(f) = ff_frame(self.client).as_ref() else { return vec![] };
            (0..f.note_count).map(|n| &*f.notes.add(n)).map(|n| (n.what, n.number, n.why)).collect()
        };
        let known = self.known.get_mut();
        let ours = answered
            .into_iter()
            .filter(|(what, number, _)| matches!(*what, DONE | REFUSED | NOT_KNOWN) && known.sent(*number));
        let words = ours.filter_map(|(what, _, why)| match what {
            REFUSED => Some(word(why)),
            NOT_KNOWN => Some("not_known"),
            _ => None,
        });
        let mut remark = None;
        // SAFETY: as in `open`.
        unsafe {
            with(self.client, (), |c| {
                remark = c.client.take_remark().or_else(|| c.client.kept::<Host>().and_then(Host::trouble));
            });
        };
        words.chain(remark).map(String::from).collect()
    }
}

/// What comes before the game.
pub struct FfStart(Lobby);

/// The same fields as in the header.
#[repr(C)]
pub struct FfStartHow {
    size: u32,
    folder: *const c_char,
    map: *const u8,
    map_size: usize,
    round_map: *const u8,
    round_map_size: usize,
    round_maps: *const FfRoundMap,
    round_map_count: usize,
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_open(
    version: u32,
    how: *const FfStartHow,
    why: *mut c_char,
    why_size: usize,
) -> *mut FfStart {
    let make = || -> Result<Lobby, String> {
        // SAFETY: the caller passes a struct whose first field says how large it is, or null.
        let how = unsafe { read_sized(how, offset_of!(FfStartHow, round_map)) }
            .filter(|_| version == ff_client_core::c::VERSION);
        let how = how.ok_or("the header and the library do not belong together")?;
        // SAFETY: the caller passes a text that ends with a zero, or null.
        let folder = unsafe { read_text(how.folder) }.filter(|f| !f.is_empty()).ok_or("the folder is missing")?;
        let content = Arc::new(ff_client_core::content()?);
        let land = if how.map.is_null() {
            Map::test_map(&content)
        } else {
            // SAFETY: the caller has `map_size` bytes at `map`.
            let bytes = unsafe { std::slice::from_raw_parts(how.map, how.map_size) };
            Map::from_pack(&content, bytes).map_err(|e| format!("the map can't be read: {e}"))?
        };
        let lobby = Lobby::new(folder.into(), content.clone(), Arc::new(land))?;
        // SAFETY: the caller supplies all listed map buffers for this call.
        let maps =
            unsafe { round_maps(&content, how.round_map, how.round_map_size, how.round_maps, how.round_map_count) }?;
        Ok(maps.into_iter().fold(lobby, Lobby::with_round_land))
    };
    match calm(Err("a mistake inside the library".into()), make) {
        Ok(lobby) => Box::into_raw(Box::new(FfStart(lobby))),
        Err(wrong) => {
            // SAFETY: the caller has `why_size` bytes at `why`, or passes null.
            unsafe { write_text(&wrong, why, why_size) };
            null_mut()
        }
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_first(start: *mut FfStart) -> i32 {
    // SAFETY: the caller passes a handle that is open, or null.
    let Some(start) = (unsafe { start.as_mut() }) else { return BAD_CALL };
    if calm(false, || start.0.first()) {
        0
    } else {
        BAD_CALL
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_update(start: *mut FfStart, microseconds: u64) -> *mut FfClient {
    // SAFETY: the caller passes a handle that is open, or null.
    let Some(start) = (unsafe { start.as_mut() }) else { return null_mut() };
    let client = calm(None, || start.0.update(microseconds).map(|client| Box::new(FfClient::running(client))));
    client.map_or(null_mut(), Box::into_raw)
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_join(start: *mut FfStart, invitation: *const c_char) -> i32 {
    // SAFETY: the caller passes a handle that is open, or null.
    let Some(start) = (unsafe { start.as_mut() }) else { return BAD_CALL };
    // SAFETY: the caller passes a text that ends with a zero, or null.
    let Some(invitation) = (unsafe { read_text(invitation) }) else { return BAD_CALL };
    if calm(false, || start.0.join(invitation)) {
        0
    } else {
        BAD_CALL
    }
}

/// The store's network for friends is there, and we are `me` in it. 0: it is gone.
#[no_mangle]
pub extern "C" fn ff_tunnel_open(me: u64) {
    calm((), || ff_client_core::tunnel::open(me));
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_tunnel_arrived(friend: u64, bytes: *const u8, size: usize) {
    if bytes.is_null() {
        return;
    }
    // SAFETY: the caller has `size` bytes at `bytes`.
    let bytes = unsafe { std::slice::from_raw_parts(bytes, size) };
    calm((), || ff_client_core::tunnel::arrived(friend, bytes));
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_tunnel_take(friend: *mut u64, into: *mut u8, room: usize) -> usize {
    // SAFETY: the caller has one number at `friend`, or passes null.
    let Some(friend) = (unsafe { friend.as_mut() }) else { return 0 };
    if into.is_null() {
        return 0;
    }
    // SAFETY: the caller has `room` bytes at `into`.
    let into = unsafe { std::slice::from_raw_parts_mut(into, room) };
    calm(None, || ff_client_core::tunnel::take(into)).map_or(0, |(who, size)| {
        *friend = who;
        size
    })
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_invite_line(client: *mut FfClient, into: *mut c_char, room: usize) -> i32 {
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, 0, |c| {
            let Some(line) = crate::real::invite_line(&c.client).filter(|l| l.len() < room) else { return 0 };
            // SAFETY: the caller has `room` bytes at `into`, or passes null.
            write_text(&line, into, room);
            1
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_error_take(why: *mut c_char, why_size: usize) -> i32 {
    let Some(line) = calm(None, crate::crash::take) else { return 0 };
    // SAFETY: the caller has `why_size` bytes at `why`, or passes null.
    unsafe { write_text(&line, why, why_size) };
    1
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_problem(start: *mut FfStart, why: *mut c_char, why_size: usize) -> i32 {
    // SAFETY: the caller passes a handle that is open, or null.
    let Some(start) = (unsafe { start.as_mut() }) else { return BAD_CALL };
    let Some(wrong) = calm(None, || start.0.problem()) else { return 0 };
    // SAFETY: the caller has `why_size` bytes at `why`, or passes null.
    unsafe { write_text(&wrong, why, why_size) };
    1
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_leave(start: *mut FfStart) {
    // SAFETY: the caller passes a handle that is open, or null.
    if let Some(start) = unsafe { start.as_mut() } {
        calm((), || start.0.leave());
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_start_close(start: *mut FfStart) {
    if !start.is_null() {
        // SAFETY: it comes from `ff_start_open` and is closed only once.
        calm((), || drop(unsafe { Box::from_raw(start) }));
    }
}

/// The lobby behind the main menu.
struct StartDoor(*mut FfStart);

impl Door for StartDoor {
    fn ask(&self, question: &Value) -> Value {
        // SAFETY: the caller of `ffm_open_start` promised that the start outlives the menus and is
        // used by the same thread.
        unsafe { self.0.as_ref() }.map_or(Value::Null, |start| start.0.ask(question))
    }

    fn send(&mut self, wish: &Value) -> Value {
        // SAFETY: the same.
        unsafe { self.0.as_mut() }.map_or(Value::Null, |start| start.0.send(wish))
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_open_start(version: u32, start: *mut FfStart) -> *mut FfmMenus {
    if start.is_null() {
        return null_mut();
    }
    ff_menus::c::start(version, || Some(Box::new(StartDoor(start)) as Box<dyn Door>))
}

/// Lodes are counted from here on, so that none has the number of an ore place of the map.
const LODES_FROM: i32 = 1 << 20;

/// `FfNote.what` of an answer to a wish.
const DONE: u32 = 1;
const REFUSED: u32 = 2;
const NOT_KNOWN: u32 = 12;

/// The words of the menus for the answers in `ff_client.h`.
fn word(why: i32) -> &'static str {
    match why {
        1 => "no_such_thing",
        2 => "too_far",
        3 => "not_yours",
        4 => "not_unlocked",
        5 => "not_enough_items",
        6 => "no_room",
        13 => "not_possible_here",
        14 => "busy",
        _ => "other",
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ffm_open_game(version: u32, client: *mut FfClient) -> *mut FfmMenus {
    if client.is_null() {
        return null_mut();
    }
    start(version, || Some(Box::new(GameDoor { client, known: RefCell::new(Known::new("en").ok()?) })))
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_weather(client: *mut FfClient, held: *const c_char, out: *mut FfWeather) -> i32 {
    // SAFETY: the caller passes a text that ends with a zero, or null.
    let held = if held.is_null() { Ok("") } else { unsafe { CStr::from_ptr(held) }.to_str() };
    // SAFETY: the caller passes a place with its size filled in, or null.
    if out.is_null() || unsafe { (&raw const (*out).size).read() } as usize != size_of::<FfWeather>() {
        return BAD_CALL;
    }
    // SAFETY: it is as large as it says.
    let (Ok(held), Some(out)) = (held, unsafe { out.as_mut() }) else { return BAD_CALL };
    // SAFETY: the caller passes a handle that is open, or null.
    let made = unsafe {
        with(client, None, |c| {
            let tick = c.client.moment().0;
            weather(tick, c.client.content().season_look(tick), turned(&c.client), held).ok()
        })
    };
    made.map_or(BAD_CALL, |w| {
        *out = w;
        0
    })
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_empty_chests(client: *mut FfClient, at: *mut FfPos, room: usize) -> usize {
    if at.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, 0, |c| {
            let empty = c.client.empty_chests();
            for (i, pos) in empty.iter().take(room).enumerate() {
                at.add(i).write(FfPos::from(pos));
            }
            empty.len().min(room)
        })
    }
}

/// A tree or rock that is down, as in the header.
#[repr(C)]
pub struct FfFallen {
    at: FfPos,
    turn: f32,
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_fallen(client: *mut FfClient, list: *mut FfFallen, room: usize) -> usize {
    // SAFETY: the caller passes a handle that is open, or null, and room for so many.
    unsafe {
        with(client, 0, |c| {
            let fallen = c.client.fallen();
            for (i, ((x, y, z), turn)) in fallen.iter().take(if list.is_null() { 0 } else { room }).enumerate() {
                let at = FfPos::from(&ff_base::Pos::new(*x, *y, *z));
                list.add(i).write(FfFallen { at, turn: f32::from(*turn) / 256.0 });
            }
            fallen.len()
        })
    }
}

/// A square of grass that burns or is burnt, as in the header.
#[repr(C)]
pub struct FfBurnt {
    at: FfPos,
    heat: f32,
    black: f32,
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_burnt(client: *mut FfClient, list: *mut FfBurnt, room: usize) -> usize {
    // SAFETY: the caller passes a handle that is open, or null, and room for so many.
    unsafe {
        with(client, 0, |c| {
            let (tick, part) = c.client.moment();
            let now = tick as f64 + f64::from(part);
            let number = |id: &str| c.client.content().balance.get(id).map_or(0.0, |v| *v as f64);
            let (long, green) = (number("grass_fire_seconds"), number("grass_fire_regrows_seconds"));
            let burnt = c.client.burnt();
            for (i, ((x, z), ends)) in burnt.iter().take(if list.is_null() { 0 } else { room }).enumerate() {
                let middle = |n: i32| n.saturating_mul(ff_api::BURN_MM).saturating_add(ff_api::BURN_MM / 2);
                let left = (*ends as f64 - now) / ff_base::TICKS_PER_SECOND as f64;
                let since = long - left;
                let part = |v: f64| v.clamp(0.0, 1.0) as f32;
                list.add(i).write(FfBurnt {
                    at: FfPos::from(&c.client.land().land().on_ground(middle(*x), middle(*z))),
                    heat: part(since / 2.0).min(part(left / 5.0)),
                    black: part((since - 1.0) / 6.0).min(part((green + left) / 180.0)),
                });
            }
            burnt.len()
        })
    }
}

/// A rock that comes down a slope, as in the header.
#[repr(C)]
pub struct FfRock {
    at: FfPos,
    heading: f32,
    roll: f32,
    size: f32,
    speed: f32,
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_rocks(client: *mut FfClient, list: *mut FfRock, room: usize) -> usize {
    // SAFETY: the caller passes a handle that is open, or null, and room for so many.
    unsafe {
        with(client, 0, |c| {
            let rocks = crate::rocks::rocks(&c.client);
            for (i, r) in rocks.iter().take(if list.is_null() { 0 } else { room }).enumerate() {
                let (at, heading) = (FfPos::from(&r.at), r.heading);
                list.add(i).write(FfRock { at, heading, roll: r.roll, size: r.size, speed: r.speed });
            }
            rocks.len()
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_lodes(client: *mut FfClient, list: *mut FfOre, room: usize) -> usize {
    // SAFETY: the caller passes a handle that is open, or null, and as much room as it says.
    unsafe {
        with(client, 0, |c| {
            let lodes = c.client.known_ground().map_or(&[][..], |ground| &ground.lodes);
            for (i, lode) in lodes.iter().take(if list.is_null() { 0 } else { room }).enumerate() {
                let item = c.client.content().resource(lode.resource).map_or(-1, |r| r.item.0.into());
                list.add(i).write(FfOre {
                    number: LODES_FROM + i32::from(lode.place),
                    resource: lode.resource.0.into(),
                    item,
                    purity: lode.purity_pct.into(),
                    site: lode.site.0.into(),
                    pos: (&lode.pos).into(),
                });
            }
            lodes.len()
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_floods(client: *mut FfClient, at: *mut FfPos, room: usize) -> usize {
    if at.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, 0, |c| {
            let floods = c.client.floods();
            for (i, (flood, level)) in floods.iter().take(room / 2).enumerate() {
                for (k, corner) in [flood.low, flood.high].into_iter().enumerate() {
                    at.add(2 * i + k).write(FfPos::from(&ff_base::Pos { y: *level, ..corner }));
                }
            }
            floods.len().min(room / 2)
        })
    }
}

/// The light around the eye, as in the header.
#[repr(C)]
pub struct FfShade {
    size: u32,
    level: u32,
    eye: FfPoint,
    sun: [f32; 3],
    cell: f32,
    corner: FfPoint,
    sky: *const [u8; 4],
    back: *const [u8; 4],
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_shade(client: *mut FfClient, shade: *mut FfShade) -> i32 {
    // SAFETY: the caller passes a struct with its size filled in, or null.
    let Some(shade) = (unsafe { shade.as_mut() }) else { return BAD_CALL };
    let (e, sun) = (shade.eye, shade.sun);
    let far = [e.x, e.y, e.z].iter().any(|v| !(-1e6..=1e6).contains(v));
    if shade.size as usize != size_of::<FfShade>() || far || sun.iter().any(|v| !(-1.01..=1.01).contains(v)) {
        return BAD_CALL;
    }
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, BAD_CALL, |c| {
            // Both parts of the client at once, so not with `guest`.
            let Some(g) = c.guest.as_mut().and_then(|g| g.downcast_mut::<Guest>()) else { return BAD_CALL };
            if !g.shade.look(&c.client, &g.drawing, [e.x, e.y, e.z].map(|v| v as f32), sun) {
                return 0;
            }
            let Some(done) = &g.shade.done else { return 0 };
            let [x, y, z] = done.low.map(f64::from);
            shade.level = done.level as u32;
            shade.cell = done.cell;
            shade.corner = FfPoint { x, y, z };
            shade.sky = done.lit.sky.as_ptr();
            shade.back = done.lit.back.as_ptr();
            1
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_cover(client: *mut FfClient, about: *mut FfCover, heights: *mut f32) -> i32 {
    // SAFETY: the caller passes a place with its size filled in, or null.
    let Some(about) = (unsafe { about.as_mut() }) else { return BAD_CALL };
    if about.size as usize != size_of::<FfCover>() || !about.fits() || heights.is_null() {
        return BAD_CALL;
    }
    // SAFETY: the caller has room for `cells` times `cells`, and `fits` keeps that small.
    let heights = unsafe { std::slice::from_raw_parts_mut(heights, about.cells as usize * about.cells as usize) };
    // SAFETY: the caller passes a handle that is open, or null.
    unsafe {
        with(client, BAD_CALL, |c| {
            // Both parts of the client at once, so not with `guest`.
            let Some(g) = c.guest.as_ref().and_then(|g| g.downcast_ref::<Guest>()) else { return BAD_CALL };
            cover(&g.drawing, &c.client, about, heights);
            0
        })
    }
}
