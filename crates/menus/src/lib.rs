//! The screens and the quiet display during play, without an engine. They lay themselves out
//! and come out as triangles with textures; whoever shows the game paints those and passes in
//! the mouse, the keys and the size of the window. See README.md.

pub mod c;
mod figure;
mod fine;
pub mod kit;
pub mod look;
pub mod measured;
pub mod pieces;
mod record;
pub mod relief;
pub mod screens;
pub mod tool_look;
pub mod words;

pub use screens::fight::{Blow, Fight, Rival, Spell};

use egui::{pos2, vec2, Align2, Color32, Rect, Ui};
use kit::Kit;
use look::{Look, Weight};
use screens::{
    bag::Bag,
    blueprints::Blueprints,
    build::Build,
    character::Character,
    chat::Chat,
    clocks::Clocks,
    contract::Contract,
    craft::Craft,
    deals::Deals,
    fallen::Fallen,
    friends::Friends,
    gear::Gear,
    guild::Guild,
    health::Health,
    hud::Hud,
    link::Link,
    machine::Machine,
    map::Map,
    notebook::Notebook,
    overview::Overview,
    planner::Planner,
    quick::{self, Thing},
    raid::{Raid, Report},
    rail,
    skills::Skills,
    stage::Stage,
    start::Start,
    team::Team,
    toolbench::Tools,
    trades::Trades,
    wall_store::WallStore,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Where everything on the screens comes from: the questions and wishes of
/// `crates/screens/README.md`.
pub trait Door {
    fn ask(&self, question: &Value) -> Value;
    fn send(&mut self, wish: &Value) -> Value;
    /// The shape of the land, for the map.
    fn land(&self) -> Option<Arc<relief::Shape>> {
        None
    }
    /// The own fight as it stands now, for the display during play. Asked once a picture, so it has
    /// to be cheap; none where nothing is fought.
    fn fight(&mut self) -> Option<Fight> {
        None
    }
    /// What happened since the last picture, each with a word for it: `news.<what>` in the texts.
    /// Asked once a picture.
    fn news(&mut self) -> Vec<Value> {
        vec![]
    }
    /// Why wishes failed that were sent before, by the words of [`Menus::refuse`]. Asked once a picture.
    fn refused(&mut self) -> Vec<String> {
        vec![]
    }
}

/// What the player wants outside of the menus.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Something to build comes into the hands: "machine", "junction", "structure", "line" or
    /// "vehicle", and its id.
    Hold { kind: String, id: String },
    /// This quick slot, counted from 0, holds this from now on: "item" or a kind of `Hold`, and its id. Both empty:
    /// nothing. Whoever fills `Play::slots` keeps it.
    Slot { slot: usize, kind: String, id: String },
    /// A setting was changed: its name in `Menus::settings`, and its new value.
    Set { what: String, to: Value },
    /// These actions got another key: the action, and the name of its key as in `Menus::set`.
    Keys(BTreeMap<String, String>),
    /// Every action gets back the key that it had at first.
    UsualKeys,
    /// These actions got another button of the controller, as in `screens/pad.rs`.
    PadButtons(BTreeMap<String, String>),
    /// Out of the game.
    Leave,
    /// Out of this world and back to `Screen::Start`.
    Home,
    /// What lies in the clipboard goes to `Menus::paste`.
    Paste,
    /// This goes into the clipboard.
    Copy(String),
    /// Do what the key of this action of `FFKeys.cpp` does.
    Act(&'static str),
    /// Something was pressed: play this sound of `crates/sound/data/sounds.json`.
    Sound(&'static str),
}

/// The key of each action. The actions are the `settings.key.*` of `text/settings.json`.
#[derive(Clone, Debug, Default)]
pub struct Keys {
    /// What is written on it, for people.
    pub labels: BTreeMap<String, String>,
    /// The engine's own name for it. Only an action that stands here can get another key.
    pub names: BTreeMap<String, String>,
    /// Keys that do something fixed and can't be given to an action, by those names.
    pub taken: Vec<String>,
    /// The button of the controller for each action that has one, as in `screens/pad.rs`. Empty: the usual ones.
    pub pad: BTreeMap<String, String>,
}

/// Always closes a screen, or nobody could get back to the settings.
const ESCAPE: &str = "Escape";

/// What a screen wants after a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Stay,
    Close,
    Wish(Value),
    /// One after the other, whatever the answers are.
    Wishes(Vec<Value>),
    /// Copies what went wrong lately, for the player to send.
    Report,
    /// A wish that, when it is carried out, closes the screen and says these words.
    Then(Value, String),
    /// The same without words.
    Done(Value),
    /// A line that stays for a moment, by the key of its text.
    Say(&'static str),
    /// The screen needs another answer at once.
    Ask,
    /// Another screen in place of this one.
    Open(Screen),
    /// The reason, by its word in `ff-api`.
    Refused(String),
    /// The screen for making by hand, with this recipe laid out.
    Craft(String),
    /// The bag, with this thing chosen.
    Bag(String),
    /// What the display shows of a plan or a recipe during play: the answer to this question. Asked again, nothing.
    Follow(Value),
    /// Onto the first quick slot that is free.
    Quick(Thing),
    Want(Want),
    /// The player said yes to leaving, see [`screens::leave`].
    Sure(Want),
}

/// What the player's side knows and the display shows.
#[derive(Clone, Debug, Default)]
pub struct Play {
    /// What the number keys take in hand: kind and id, as in `Want::Slot`.
    pub slots: Vec<(String, String)>,
    pub held: (String, String),
    /// One line of help, and whether it says that something can't be done.
    pub hint: String,
    pub hint_is_bad: bool,
    /// How far taking away is, 0 to 1.
    pub taking: f32,
    /// What is written on the key of each action, such as "bag": "I". `text/settings.json` names
    /// the actions, as `settings.key.<action>`.
    pub keys: BTreeMap<String, String>,
}

/// A frame, ready to be painted in order. Places are in points: multiply by `pixels`.
pub struct Painted {
    pub shapes: Vec<egui::ClippedPrimitive>,
    /// Textures that are new, changed or no longer used.
    pub textures: egui::TexturesDelta,
    pub pixels: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Build,
    Machine(u64),
    Bag,
    /// Everything that is made by hand.
    Craft,
    /// A chest or a tank, with the bag beside it.
    Chest(u64),
    Stage,
    Contract,
    /// Trading face to face with another team.
    Deals,
    Guild,
    Health,
    /// Weapon and armour.
    Gear,
    /// How one looks and how strong one is.
    Character,
    Trades,
    /// What the player has learned by doing.
    Skills,
    /// What tools are put together from.
    Tools,
    Notebook,
    /// The whole factory: what is short, what stands still and why.
    Overview,
    Map,
    Planner,
    Blueprints,
    Settings,
    /// Who may come in, and the invitation.
    Friends,
    Raid,
    RaidReport,
    Clocks,
    /// Struck down. Opens by itself, and goes when the player stands again.
    Fallen,
    WallStore(u64),
    /// Who is in the team, its mark and the code that lets others in.
    Team,
    /// The chat of the team.
    Chat,
    /// Everything with a key of its own, for a controller.
    Pages,
    /// What one can show with the body.
    Gestures,
    /// The main menu, before any world.
    Start,
}

impl Screen {
    /// Its line in `crates/sound/data/events.json`, which says how it sounds when it opens.
    fn sound(self) -> &'static str {
        match self {
            Self::Build => "Screen.Build",
            Self::Machine(_) => "Screen.Machine",
            Self::Bag => "Screen.Bag",
            Self::Craft => "Screen.Craft",
            Self::Chest(_) => "Screen.Chest",
            Self::Stage => "Screen.Stage",
            Self::Contract => "Screen.Contract",
            Self::Deals => "Screen.Deals",
            Self::Guild => "Screen.Guild",
            Self::Health => "Screen.Health",
            Self::Gear => "Screen.Gear",
            Self::Character => "Screen.Character",
            Self::Trades => "Screen.Trades",
            Self::Skills => "Screen.Skills",
            Self::Tools => "Screen.Tools",
            Self::Notebook => "Screen.Notebook",
            Self::Overview => "Screen.Overview",
            Self::Map => "Screen.Map",
            Self::Planner => "Screen.Planner",
            Self::Friends => "Screen.Friends",
            Self::Team => "Screen.Team",
            Self::Blueprints => "Screen.Blueprints",
            Self::Settings => "Screen.Settings",
            Self::Raid => "Screen.Raid",
            Self::RaidReport => "Screen.RaidReport",
            Self::Clocks => "Screen.Clocks",
            Self::Fallen => "Screen.Fallen",
            Self::WallStore(_) => "Screen.WallStore",
            Self::Chat => "Screen.Chat",
            Self::Gestures => "Screen.Gestures",
            Self::Pages => "Screen.Pages",
            Self::Start => "Screen.Start",
        }
    }

    pub fn named(name: &str, about: u64) -> Option<Self> {
        match name {
            "build_menu" => Some(Self::Build),
            "machine" => Some(Self::Machine(about)),
            "bag" => Some(Self::Bag),
            "craft" => Some(Self::Craft),
            "stage" => Some(Self::Stage),
            "contract" => Some(Self::Contract),
            "deals" => Some(Self::Deals),
            "guild" => Some(Self::Guild),
            "team" => Some(Self::Team),
            "health" => Some(Self::Health),
            "gear" => Some(Self::Gear),
            "character" => Some(Self::Character),
            "trades" => Some(Self::Trades),
            "skills" => Some(Self::Skills),
            "tools" => Some(Self::Tools),
            "notebook" => Some(Self::Notebook),
            "overview" => Some(Self::Overview),
            "map" => Some(Self::Map),
            "chat" => Some(Self::Chat),
            "gestures" => Some(Self::Gestures),
            "pages" => Some(Self::Pages),
            "planner" => Some(Self::Planner),
            "blueprints" => Some(Self::Blueprints),
            "settings" => Some(Self::Settings),
            "friends" => Some(Self::Friends),
            "raid" => Some(Self::Raid),
            "clocks" => Some(Self::Clocks),
            "raid_report" => Some(Self::RaidReport),
            "wall_store" => Some(Self::WallStore(about)),
            "start" => Some(Self::Start),
            "chest" => Some(Self::Chest(about)),
            _ => None,
        }
    }

    /// To the engine a wall store is one more store. Its own screen comes first, and from there one looks inside.
    pub fn of_store(self, door: &dyn Door) -> Self {
        match self {
            Self::Chest(e) if door.ask(&json!({"ask": "chest", "entity": e}))["machine"] == "wall_store" => {
                Self::WallStore(e)
            }
            other => other,
        }
    }
}

/// Seconds between two looks at the core.
const PACE: f64 = 0.25;
/// Seconds that a refusal stays.
const NOTICE: f64 = 2.6;
/// Seconds in which a page comes up over the game. Turning from page to page is at once.
const COMES_UP: f64 = 0.14;

pub struct Menus {
    pub play: Play,
    /// The keys as they are written on the keyboard; `play.keys` has what is written on what is in use.
    labels: BTreeMap<String, String>,
    /// A controller is in use.
    pad: bool,
    /// Letters to point at, in place of a keyboard.
    letters: screens::pad::Letters,
    /// What the player can set, with its value now: "view" (degrees from left to right), "mouse",
    /// "camera", "sound", "machines", "people", "around", "interface", "music", "voices" (percent), "voice_others",
    /// "upside_down" and "fullscreen" (true or false), "quality" (-1 as delivered, 0 to 2), and "text": the size
    /// of all menus in percent, which is carried out here. `screens/picture.rs` lists those of the graphics page, with
    /// "windows" for the sizes that "window" can have; "counter" is carried out here too. The page shows only what is here.
    pub settings: serde_json::Map<String, Value>,
    names: BTreeMap<String, String>,
    taken: Vec<String>,
    /// The button of each action, see `screens/pad.rs`.
    buttons: BTreeMap<String, String>,
    /// The action that gets the next key; with `pad::ROW` before it, the next button.
    waiting: Option<String>,
    counter: screens::picture::Counter,
    /// A key that was just chosen turns no page yet: it may still be held down.
    chosen_at: f64,
    /// When a page last came up over the game.
    opened_at: f64,
    /// The size of everything, once the player lets go of its knob.
    scale: f32,
    ctx: egui::Context,
    kit: Kit,
    open: Option<Screen>,
    build: Build,
    machine: Machine,
    bag: Bag,
    craft: Craft,
    stage: Stage,
    /// How the season's contest stands, as last heard; null while none runs.
    contest: Value,
    contract: Contract,
    deals: Deals,
    guild: Guild,
    team: Team,
    health: Health,
    gear: Gear,
    character: Character,
    trades: Trades,
    skills: Skills,
    tools: Tools,
    notebook: Notebook,
    overview: Overview,
    record: record::Record,
    map: Map,
    chat: Chat,
    /// Who spoke lately.
    near: Value,
    /// The player pointed; told with the next frame.
    pointing: bool,
    /// The player chose to eat from the list of everything; done with the next frame.
    eating: bool,
    planner: Planner,
    blueprints: Blueprints,
    raid: Raid,
    clocks: Clocks,
    fallen: Fallen,
    /// Whether the player lay on the ground in the last picture.
    lay: bool,
    report: Report,
    wall_store: WallStore,
    start: Start,
    /// No world runs: whatever closes, the main menu is there again.
    before: bool,
    link: Link,
    /// Leaving, which waits for a yes.
    leaving: Option<screens::leave::Asked>,
    /// Is there a server.
    online: bool,
    friends: Friends,
    hud: Hud,
    asked: f64,
    now: f64,
    notice: (String, f64),
    /// The player had no room to grow: where there is some is still to be asked.
    blocked: bool,
    wants: Vec<Want>,
    pasted: Vec<egui::Event>,
    /// What came after a click in the same picture; see `one_click`.
    later: Vec<egui::Event>,
    /// The tip about making one thing has stood on a page.
    made_tip_seen: bool,
}

/// egui looks where the mouse is at the end of a picture. With few pictures a second the mouse is often gone again by
/// then, and the click would be lost: so whatever follows a click waits for the next picture.
fn one_click(mut events: Vec<egui::Event>) -> (Vec<egui::Event>, Vec<egui::Event>) {
    let click = |e: &egui::Event| matches!(e, egui::Event::PointerButton { .. });
    let first = events.iter().position(click).unwrap_or(events.len());
    let end = events[first..].iter().position(|e| !click(e)).map_or(events.len(), |n| first + n);
    let later = events.split_off(end);
    (events, later)
}

impl Menus {
    pub fn new(door: &dyn Door) -> Self {
        let ctx = egui::Context::default();
        let words = words::Words::new(door.ask(&json!({"ask": "catalogue"})));
        let kit = Kit {
            look: Look::new(&ctx),
            words,
            spoken: Default::default(),
            making: vec![],
            made: None,
            near: Default::default(),
            pad: false,
            hides: false,
            use_key: "E".into(),
            keys: Default::default(),
            clicked: Default::default(),
            top: Default::default(),
        };
        ctx.global_style_mut(style);
        Self {
            play: Play::default(),
            labels: Default::default(),
            pad: false,
            letters: Default::default(),
            settings: Default::default(),
            made_tip_seen: false,
            names: BTreeMap::new(),
            taken: vec![],
            buttons: screens::pad::usual(),
            waiting: None,
            counter: Default::default(),
            chosen_at: f64::MIN,
            opened_at: f64::MIN,
            record: Default::default(),
            scale: 1.0,
            ctx,
            kit,
            open: None,
            build: Build::default(),
            machine: Machine::default(),
            bag: Bag::default(),
            craft: Craft::default(),
            stage: Stage::default(),
            contest: Value::Null,
            contract: Contract::default(),
            deals: Deals::default(),
            guild: Guild::default(),
            team: Team::default(),
            health: Health::default(),
            gear: Gear::default(),
            character: Character::default(),
            trades: Trades::default(),
            skills: Skills::default(),
            tools: Tools::default(),
            notebook: Notebook::default(),
            overview: Overview::default(),
            map: Map::default(),
            chat: Chat::default(),
            near: Value::Null,
            pointing: false,
            eating: false,
            later: vec![],
            planner: Planner::default(),
            blueprints: Blueprints::default(),
            raid: Raid::default(),
            clocks: Clocks::default(),
            fallen: Fallen::default(),
            lay: false,
            report: Report::default(),
            wall_store: WallStore::default(),
            start: Start::default(),
            before: false,
            link: Link::default(),
            leaving: None,
            online: false,
            friends: Friends::default(),
            hud: Hud::default(),
            asked: f64::NEG_INFINITY,
            now: 0.0,
            notice: (String::new(), 0.0),
            blocked: false,
            wants: vec![],
            pasted: vec![],
        }
    }

    pub fn open(&mut self, screen: Screen) {
        if self.open != Some(screen) {
            self.wants.push(Want::Sound(screen.sound()));
            self.end_mic_test();
        }
        if self.open.is_none() {
            self.opened_at = self.now;
        }
        self.open = Some(screen);
        self.asked = f64::NEG_INFINITY;
        self.waiting = None;
        self.leaving = None;
        self.letters.field = None;
        self.before |= screen == Screen::Start;
        match screen {
            Screen::Start => {}
            Screen::Build => self.build.opened(),
            Screen::Machine(entity) => self.machine.turn_to(entity),
            Screen::Stage => self.stage = Stage::default(),
            Screen::Contract => self.contract = Contract::default(),
            Screen::Deals => self.deals = Deals::default(),
            Screen::Guild => self.guild = Guild::default(),
            Screen::Team => self.team = Team::default(),
            Screen::Health => self.health = Health::default(),
            Screen::Gear => self.gear = Gear::default(),
            Screen::Character => self.character = Character::default(),
            Screen::Trades => self.trades = Trades::default(),
            Screen::Skills => self.skills.again(),
            Screen::Tools => self.tools.again(),
            Screen::Notebook => self.notebook = Notebook::default(),
            Screen::Overview => self.overview = Overview::default(),
            Screen::Map => self.map.opened(),
            Screen::Chat => self.chat = Chat::default(),
            Screen::Planner => self.planner.opened(),
            Screen::Blueprints => self.blueprints.opened(),
            Screen::Settings | Screen::Gestures | Screen::Pages => {}
            Screen::Friends => self.friends = Friends::default(),
            Screen::Raid => self.raid = Raid::default(),
            Screen::Clocks => self.clocks = Clocks::default(),
            Screen::Fallen => self.fallen = Fallen::opened(self.now),
            Screen::RaidReport => self.report = Report::default(),
            Screen::WallStore(entity) => self.wall_store = WallStore::about(entity),
            Screen::Bag => self.bag.turn_to(None),
            Screen::Craft => self.craft.opened(),
            Screen::Chest(entity) => self.bag.turn_to(Some(entity)),
        }
    }

    /// The eating key, during play: eats or drinks out of the bag, see [`screens::trades::next_fare`].
    pub fn eat(&mut self, door: &mut dyn Door) {
        if self.open.is_some() {
            return;
        }
        let about = door.ask(&json!({"ask": "trades"}));
        let Some(fare) = screens::trades::next_fare(kit::list(&about["fare"])) else {
            self.notice = (self.kit.say("bag.nothing_to_eat"), self.now + NOTICE);
            return;
        };
        let item = kit::text_of(&fare["item"]);
        match door.send(&json!({"do": "eat", "item": item}))["refused"].as_str() {
            Some(why) => self.refuse(why),
            None => {
                let key = if kit::yes(&fare["drink"]) { "bag.drank" } else { "bag.ate" };
                let name = self.kit.words.name("item", item);
                self.notice = (self.kit.words.with(key, &[("name", &name)]), self.now + NOTICE);
            }
        }
    }

    /// The key that ends being small, during play. It costs nothing; who is tall already hears nothing.
    pub fn grow(&mut self, door: &mut dyn Door) {
        if self.open.is_some() || !kit::yes(&door.ask(&json!({"ask": "body"}))["small"]) {
            return;
        }
        if let Some(why) = door.send(&json!({"do": "grow"}))["refused"].as_str() {
            self.refuse(why);
        }
        self.asked = f64::NEG_INFINITY;
    }

    /// The key of a quick slot, counted from 0, during play. Goods come into the hand here; what is built the engine
    /// takes in hand itself, and only a drawn weapon goes away for it.
    pub fn use_slot(&mut self, slot: usize, door: &mut dyn Door) {
        let thing = self.play.slots.get(slot).filter(|(_, id)| !id.is_empty()).filter(|_| self.open.is_none());
        let Some((kind, id)) = thing.cloned() else { return };
        let armed = self.hud.quick.armed;
        let wish = if kind == quick::ITEM {
            let bite = door.ask(&json!({"ask": "body"}))["bite"]["item"].take();
            quick::wish(&id, &door.ask(&json!({"ask": "gear"})), &bite, armed)
        } else if armed {
            json!({"do": "sheathe"})
        } else {
            return;
        };
        if let Some(why) = door.send(&wish)["refused"].as_str() {
            self.refuse(why);
        }
        // Seen at once which one it is.
        self.asked = f64::NEG_INFINITY;
    }

    /// Puts something on a quick slot, or takes it off.
    fn put_on_slot(&mut self, slot: usize, thing: Option<Thing>) {
        if thing.as_ref().is_some_and(|t| !self.hud.quick.fits(&self.kit, t)) {
            self.notice = (self.kit.say("quick.not_this"), self.now + NOTICE);
            return;
        }
        let Some(place) = self.play.slots.get_mut(slot) else { return };
        let (kind, id) = thing.map(|t| (t.kind, t.id)).unwrap_or_default();
        *place = (kind.clone(), id.clone());
        self.wants.push(Want::Slot { slot, kind, id });
        self.asked = f64::NEG_INFINITY;
    }

    /// The quick slots under an open window, and the number keys that put what the pointer is on there.
    fn show_slots(&mut self, ui: &mut Ui, seen: bool) {
        let mut put = if seen { self.hud.quick.show(ui, &self.kit, &self.play) } else { vec![] };
        let near = self.kit.near.borrow_mut().take();
        if let Some(near) = near.filter(|_| !ui.ctx().egui_wants_keyboard_input()) {
            use egui::Key::{Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9};
            let keys = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0];
            let pressed = ui.input(|i| keys.iter().position(|k| i.key_pressed(*k)));
            put.extend(pressed.map(|n| (n, Some(near))));
        }
        for (slot, thing) in put {
            self.put_on_slot(slot, thing);
        }
    }

    /// Shows the team where the player looks, during play.
    pub fn point(&mut self) {
        self.pointing |= self.open.is_none();
    }

    /// The microphone test ends with the page that started it, so that nobody forgets it on.
    fn end_mic_test(&mut self) {
        if self.settings.get("mic_test").is_some_and(kit::yes) {
            self.settings.insert("mic_test".into(), json!(false));
            self.wants.push(Want::Set { what: "mic_test".into(), to: json!(false) });
        }
    }

    /// The tip of the first minutes that belongs to the open page, if it was not put away: how one thing is made,
    /// and one example beside the first shaping machine. Both only while those lessons run.
    fn tip(&self) -> Option<(&'static str, String)> {
        let order = self.hud.lesson_order();
        let (name, words) = match self.open? {
            Screen::Craft | Screen::Bag if order == 1 => {
                let key = self.kit.keys.get("bag").map_or("I", |k| k);
                ("tip_make", self.kit.words.with("first.make", &[("k_bag", key)]))
            }
            Screen::Machine(_) if (1..=2).contains(&order) => ("tip_shape", self.machine.example(&self.kit)?),
            _ => return None,
        };
        (!self.settings.get(name).is_some_and(|v| kit::num(v) == 1.0)).then_some((name, words))
    }

    /// Kept like a setting, so that it does not come again.
    fn put_away(&mut self, tip: &str) {
        if !self.settings.get(tip).is_some_and(|v| kit::num(v) == 1.0) {
            self.settings.insert(tip.into(), json!(1.0));
            self.wants.push(Want::Set { what: tip.into(), to: json!(1.0) });
        }
    }

    pub fn close(&mut self) {
        self.end_mic_test();
        match self.open {
            // Closing it changes nothing.
            None | Some(Screen::Start) => {}
            Some(Screen::Chest(_)) => self.wants.push(Want::Sound("chest_shuts")),
            Some(
                Screen::Notebook | Screen::Overview | Screen::Guild | Screen::Clocks | Screen::Trades | Screen::Skills,
            ) => {
                self.wants.push(Want::Sound("book_shuts"));
            }
            Some(_) => self.wants.push(Want::Sound("menu_close")),
        }
        self.open = self.before.then_some(Screen::Start);
        self.waiting = None;
        self.leaving = None;
        self.letters.field = None;
        self.asked = f64::NEG_INFINITY;
    }

    /// The screen has the mouse; the player's body stands still.
    pub fn is_open(&self) -> bool {
        self.open.is_some() || self.link.ended()
    }

    /// What `Want::Paste` asked for, or the player pasted with the keys.
    pub fn paste(&mut self, text: &str) {
        let taken = match self.open {
            Some(Screen::Start) => self.start.paste(text),
            Some(Screen::Blueprints) => self.blueprints.paste(text),
            _ => false,
        };
        if !taken {
            self.pasted.push(egui::Event::Paste(text.to_owned()));
        }
    }

    /// Says shortly why something didn't work, by a word of `Refusal`.
    pub fn refuse(&mut self, why: &str) {
        let bite = self.hud.bite();
        if why == "only_small" && !bite.is_null() {
            self.hud.news.only_small(&self.kit, &bite, self.now);
            return;
        }
        // Where there is room is asked next.
        self.blocked = why == "no_room_to_grow";
        self.asked = if self.blocked { f64::NEG_INFINITY } else { self.asked };
        let key = format!("refused.{why}");
        let key = if self.kit.words.knows(&key) { &key } else { "refused.other" };
        self.notice = (self.kit.say(key), self.now + NOTICE);
    }

    /// Something happened. It stands in the list during play, and what can't wait also shows over an open page.
    pub fn hear(&mut self, news: &Value) {
        // More than a line can say: it has a leaf of its own.
        if news["what"] == "brought_home" || news["what"] == "while_away" {
            self.hud.tell_home(news.clone());
            return;
        }
        if news["what"] == "contest" {
            self.contest = news.clone();
            return;
        }
        if news["what"].as_str().is_some_and(|w| w.starts_with("contest_")) {
            self.contest = Value::Null;
        }
        if news["what"] == "crafted" {
            // Whoever has made something needs no telling how. Only a tip that was seen is kept by the engine.
            if self.made_tip_seen {
                self.put_away("tip_make");
            } else {
                self.settings.insert("tip_make".into(), json!(1.0));
            }
            self.made(news["item"].as_str().unwrap_or_default());
        }
        let subtitles = self.settings.get("subtitles").and_then(Value::as_f64) == Some(1.0);
        let caption = news["what"].as_str().filter(|w| w.starts_with("caption_"));
        // Most sounds say nothing that has to be read: they have no words.
        if caption.is_some_and(|w| !subtitles || !self.kit.words.knows(&format!("news.{w}"))) {
            return;
        }
        let Some(line) = self.hud.news.hear(&self.kit.words, news, self.now) else { return };
        if self.open.is_some() && line.mood == screens::news::Mood::Bad {
            self.notice = (line.words, self.now + NOTICE * 2.0);
        }
    }

    /// How long a run of what is under work takes, and whether it waits for its bench.
    fn watch_the_work(&mut self, door: &dyn Door) {
        let Some(first) = self.kit.making.first_mut() else { return };
        let bag = door.ask(&json!({"ask": "bag"}));
        let Some(r) = kit::list(&bag["by_hand"]).iter().find(|r| r["recipe"] == first.recipe.as_str()) else { return };
        first.seconds = kit::num(&r["seconds"]);
        first.waits = r["bench"].as_str().filter(|_| !kit::yes(&r["near"])).map(str::to_owned);
        // After a wait the run is counted anew.
        if first.waits.is_some() {
            first.since = None;
        }
    }

    /// One run of what is made by hand is done: a bench or a machine tells of nothing else.
    fn made(&mut self, item: &str) {
        let words = &self.kit.words;
        let Some(n) = self.kit.making.iter().position(|m| words.product_of(&m.recipe) == item) else { return };
        self.kit.made = Some((self.kit.making[n].recipe.clone(), self.now));
        self.kit.making[n].done += 1;
        self.kit.making[n].since = None;
        if self.kit.making[n].done >= self.kit.making[n].times {
            self.kit.making.remove(n);
        }
    }

    /// Keeps count of what was wished to be made by hand: the server tells only of each run that is done.
    fn keep_count(&mut self, wish: &Value) {
        match wish["do"].as_str() {
            Some("craft_by_hand") => self.kit.making.push(kit::Making {
                recipe: wish["recipe"].as_str().unwrap_or_default().to_owned(),
                times: wish["times"].as_u64().unwrap_or(1),
                done: 0,
                seconds: 1.0,
                since: None,
                waits: None,
            }),
            Some("stop_crafting") => self.kit.making.clear(),
            _ => {}
        }
    }

    /// Where in points the first thing lies that can be pressed and says these words, or else begins with them.
    pub fn place_of(&self, words: &str) -> Option<Rect> {
        let spoken = self.kit.spoken.borrow();
        let exact = spoken.iter().find(|(w, _, on)| *on && w == words);
        exact.or_else(|| spoken.iter().find(|(w, _, on)| *on && w.starts_with(words))).map(|(_, r, _)| *r)
    }

    /// What the player can set and the keys, as they are now.
    pub fn set(&mut self, settings: serde_json::Map<String, Value>, keys: Keys) {
        self.settings = settings;
        self.labels = keys.labels;
        self.buttons = if keys.pad.is_empty() { screens::pad::usual() } else { keys.pad };
        self.write_keys();
        self.names = keys.names;
        self.taken = keys.taken;
        self.waiting = None;
    }

    /// Whether a controller or the keyboard and mouse were used last.
    pub fn set_pad(&mut self, pad: bool) {
        if self.pad != pad {
            self.pad = pad;
            self.letters.field = None;
            if !pad && self.waiting.as_ref().is_some_and(|w| w.starts_with(screens::pad::ROW)) {
                self.waiting = None;
            }
            self.write_keys();
        }
    }

    /// What the screens write on keys: those of what is in use.
    fn write_keys(&mut self) {
        self.play.keys = if self.pad { screens::pad::labels(&self.labels, &self.buttons) } else { self.labels.clone() };
        self.kit.pad = self.pad;
        self.kit.use_key = self.play.keys.get("interact").map_or("E", |k| k).to_owned();
        self.kit.keys.clone_from(&self.play.keys);
    }

    /// A button of the controller that the engine passes on while a page is open.
    fn pad_button(&mut self, key: &str) -> bool {
        if let Some(row) = self.waiting.clone() {
            if let Some(action) = row.strip_prefix(screens::pad::ROW) {
                self.take_button(action, key);
                return true;
            }
            // No action of the keyboard moves onto the controller.
            self.waiting = None;
            self.notice = (self.kit.say("settings.pad_not_a_key"), self.now + NOTICE);
            return true;
        }
        let Some(open) = self.open.filter(|_| self.leaving.is_none()) else { return false };
        match key {
            "Gamepad_LeftShoulder" | "Gamepad_RightShoulder" => {
                let Some(to) = rail::beside(open, key == "Gamepad_RightShoulder").filter(|_| !self.before) else {
                    return false;
                };
                self.open(to);
                self.wants.push(Want::Sound("menu_press"));
            }
            // The other button of the mouse, where the pointer is.
            "Gamepad_FaceButton_Left" => {
                let Some(pos) = self.ctx.input(|i| i.pointer.latest_pos()) else { return false };
                let press = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                };
                self.pasted.extend([press(true), press(false)]);
            }
            "Gamepad_FaceButton_Top" => {
                self.letters.field = match self.letters.field {
                    Some(_) => None,
                    None => screens::pad::focused_field(&self.ctx),
                };
            }
            // Start and View, which opened a page, close it too.
            "Gamepad_Special_Right" | "Gamepad_Special_Left" => self.close(),
            _ => return false,
        }
        true
    }

    /// A button for the action that waits: `row` may begin with `pad::HOLD`, once the modifier was pressed.
    fn take_button(&mut self, row: &str, key: &str) {
        use screens::pad::{may_have, HOLD, MODIFIER, ROW};
        let held = row.starts_with(HOLD);
        let action = row.trim_start_matches(HOLD).to_owned();
        if key == MODIFIER {
            // Once: with it. Twice: the old button stays.
            self.waiting = (!held).then(|| format!("{ROW}{HOLD}{action}"));
            return;
        }
        // View and Menu close the page and open others.
        if key.starts_with("Gamepad_Special") {
            self.waiting = None;
            return;
        }
        // Sticks that are only pushed say nothing.
        if !may_have(key, true) {
            return;
        }
        if !may_have(key, held) {
            self.notice = (self.kit.say("settings.pad_taken"), self.now + NOTICE);
            return;
        }
        self.waiting = None;
        let new = if held { format!("{HOLD}{key}") } else { key.to_owned() };
        let old = self.buttons.get(&action).cloned().unwrap_or_default();
        if old == new {
            return;
        }
        // Two actions never share a button: the other one gets the old one of this.
        let mut changed = BTreeMap::from([(action.clone(), new.clone())]);
        for (other, its) in &self.buttons {
            if *its == new && *other != action {
                changed.insert(other.clone(), old.clone());
            }
        }
        self.buttons.extend(changed.clone());
        self.write_keys();
        self.wants.push(Want::PadButtons(changed));
    }

    /// The window is to be closed: asked like leaving by the settings. False: nothing is asked (again),
    /// so let it close.
    pub fn ask_leave(&mut self, door: &dyn Door) -> bool {
        if self.leaving.is_some() || self.link.ended() {
            return false;
        }
        if self.open.is_none() {
            self.open(Screen::Settings);
        }
        self.leaving = Some(screens::leave::Asked::new(Want::Leave, door, !self.before));
        true
    }

    /// The next key is for this action, as if the player had clicked on it. False when it has none
    /// that can be changed.
    pub fn change_key(&mut self, action: &str) -> bool {
        let can = self.open == Some(Screen::Settings) && self.names.get(action).is_some_and(|key| key != ESCAPE);
        if can {
            self.waiting = Some(action.to_owned());
        }
        can
    }

    /// Tells of a key or mouse button that went down, by the engine's name for it. True: it was
    /// waited for and is used up, so nothing else may happen with it.
    pub fn pressed(&mut self, key: &str) -> bool {
        if key == ESCAPE {
            return false;
        }
        let pad = key.starts_with("Gamepad_");
        self.set_pad(pad);
        if pad {
            return self.pad_button(key);
        }
        let Some(action) = self.waiting.clone() else { return self.turn(key) };
        if self.taken.iter().any(|t| t == key) {
            self.notice = (self.kit.say("settings.taken_key"), self.now + NOTICE);
            return true;
        }
        self.waiting = None;
        self.chosen_at = self.now;
        let old = self.names.insert(action.clone(), key.to_owned()).unwrap_or_default();
        if old == key {
            return true;
        }
        // Two actions never share a key: the other one gets the old key of this one.
        let mut changed = BTreeMap::from([(action.clone(), key.to_owned())]);
        for (other, its) in &mut self.names {
            if *its == key && *other != action {
                its.clone_from(&old);
                changed.insert(other.clone(), old.clone());
            }
        }
        self.wants.push(Want::Keys(changed));
        true
    }

    /// The key of a page turns to it while another one is open, and closes its own. Not while the
    /// player writes something.
    fn turn(&mut self, key: &str) -> bool {
        let Some(open) = self
            .open
            .filter(|_| self.now - self.chosen_at > 0.6 && !self.before && !self.ctx.egui_wants_keyboard_input())
            .filter(|_| self.leaving.is_none())
        else {
            return false;
        };
        let actions = self.names.iter().filter(|(_, its)| *its == key);
        let Some(to) = actions.filter_map(|(action, _)| rail::by_key(action, open)).next() else { return false };
        match to {
            Some(page) => self.open(page),
            None => self.close(),
        }
        self.wants.push(Want::Sound("menu_press"));
        true
    }

    /// How large the window is in points.
    pub fn points(&self) -> egui::Vec2 {
        self.ctx.content_rect().size()
    }

    pub fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    /// For the game: makes the pictures ready in a thread before a screen needs them.
    pub fn read_ahead(&self) {
        self.kit.look.read_ahead();
    }

    /// `size` in pixels, `now` in seconds since the start.
    pub fn frame(&mut self, door: &mut dyn Door, size: [u32; 2], now: f64, events: Vec<egui::Event>) -> Painted {
        let mut all = std::mem::take(&mut self.later);
        all.extend(events);
        all.append(&mut self.pasted);
        let (events, later) = one_click(all);
        self.later = later;
        // Not while the mouse holds the knob, or that would run away from under it.
        if !self.ctx.input(|i| i.pointer.any_down()) {
            let percent = self.settings.get("text").and_then(Value::as_f64).unwrap_or(100.0);
            self.scale = percent.clamp(screens::settings::SMALLEST, screens::settings::LARGEST) as f32 / 100.0;
        }
        let pixels = (size[0] as f32 / 1280.0).min(size[1] as f32 / 720.0).max(0.5) * self.scale;
        self.now = now;
        self.counter.picture(now);
        if let Some(first) = self.kit.making.first_mut().filter(|m| m.waits.is_none()) {
            first.since.get_or_insert(now);
        }
        if std::mem::take(&mut self.eating) {
            self.eat(door);
        }
        if std::mem::take(&mut self.pointing) {
            if let Some(why) = door.send(&json!({"do": "point"}))["refused"].as_str() {
                self.refuse(why);
            }
        }
        if now - self.asked >= PACE {
            self.ask(door);
        }
        if self.open == Some(Screen::Notebook) {
            self.notebook.stride(door);
        }
        self.hud.fight.calm = self.settings.get("camera").and_then(Value::as_f64) == Some(0.0);
        let fight = door.fight();
        self.hud.quick.armed = fight.as_ref().is_some_and(|f| f.armed);
        self.hud.fight.update(fight, now);
        self.lie_down(door);
        if !self.before && self.record.look(door, now) {
            let notebook = door.ask(&json!({"ask": "notebook"}));
            if let Some(id) = self.record.earn(&notebook["awards"]) {
                let name = self.kit.say(&format!("award.{id}"));
                let words = self.kit.words.with("notebook.award_new", &[("name", &name)]);
                self.notice = (words, now + NOTICE * 2.0);
            }
        }
        // Every picture, or the signs would lag behind the look.
        if self.open.is_none() {
            self.hud.sights = door.ask(&json!({"ask": "sights"}));
            self.hud.voices = door.ask(&json!({"ask": "voices"}));
        }
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0] as f32, size[1] as f32) / pixels)),
            time: Some(now),
            focused: true,
            max_texture_side: Some(8192),
            events,
            ..Default::default()
        };
        if let Some(v) = input.viewports.get_mut(&input.viewport_id) {
            v.native_pixels_per_point = Some(pixels);
        }
        let ctx = self.ctx.clone();
        self.kit.look.take_ready(&ctx);
        self.kit.spoken.borrow_mut().clear();
        let mut next = Next::Stay;
        let out = ctx.run_ui(input, |ui| next = self.show(ui));
        for command in &out.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.wants.push(Want::Copy(text.clone()));
            }
        }
        if self.kit.clicked.take() {
            self.wants.push(Want::Sound("menu_press"));
        }
        self.follow(door, next);
        Painted {
            shapes: ctx.tessellate(out.shapes, out.pixels_per_point),
            textures: out.textures_delta,
            pixels: out.pixels_per_point,
        }
    }

    /// Whoever is struck down chooses where to wake; whatever screen was open is out of reach now anyway.
    fn lie_down(&mut self, door: &dyn Door) {
        let lies = self.hud.fight.lies() && !self.before;
        // Words that somebody is writing are not taken from them.
        if lies && !self.lay && self.open == Some(Screen::Chat) {
            return;
        }
        if lies && !self.lay {
            if door.ask(&json!({"ask": "fallen"})).is_null() {
                return; // not known yet, or nobody wakes here
            }
            self.open(Screen::Fallen);
        } else if !lies && self.open == Some(Screen::Fallen) {
            self.close();
        }
        self.lay = lies;
    }

    fn ask(&mut self, door: &dyn Door) {
        self.asked = self.now;
        if !self.before {
            self.link.refresh(door, self.now);
            self.hud.feel(door, self.now);
        }
        if self.before {
            self.record = Default::default();
        }
        match self.open {
            Some(Screen::Build) => self.build.refresh(door),
            Some(Screen::Machine(_)) => self.machine.refresh(door, &self.planner.followed),
            Some(Screen::Bag | Screen::Chest(_)) => self.bag.refresh(door),
            Some(Screen::Craft) => self.craft.refresh(door, &self.planner.followed),
            Some(Screen::Stage) => self.stage.refresh(door),
            Some(Screen::Contract) => self.contract.refresh(door),
            Some(Screen::Deals) => self.deals.refresh(door),
            Some(Screen::Guild) => self.guild.refresh(door),
            Some(Screen::Team) => self.team.refresh(door),
            Some(Screen::Health) => self.health.refresh(door),
            Some(Screen::Gear) => self.gear.refresh(door),
            Some(Screen::Character) => self.character.refresh(door),
            Some(Screen::Trades) => self.trades.refresh(door),
            Some(Screen::Skills) => self.skills.refresh(door),
            Some(Screen::Tools) => self.tools.refresh(door),
            Some(Screen::Notebook) => self.notebook.refresh(door),
            Some(Screen::Overview) => self.overview.refresh(door),
            Some(Screen::Map) => self.map.refresh(door),
            Some(Screen::Chat) => self.chat.refresh(door),
            Some(Screen::Planner) => self.planner.refresh(door, &self.kit),
            Some(Screen::Blueprints) => self.blueprints.refresh(door),
            Some(Screen::Settings) => self.online = kit::yes(&door.ask(&json!({"ask": "invite"}))["online"]),
            Some(Screen::Friends) => self.friends.refresh(door),
            Some(Screen::Raid) => self.raid.refresh(door),
            Some(Screen::Clocks) => self.clocks.refresh(door),
            Some(Screen::Fallen) => self.fallen.refresh(door),
            Some(Screen::RaidReport) => self.report.refresh(door),
            Some(Screen::WallStore(_)) => self.wall_store.refresh(door),
            Some(Screen::Start) => self.start.refresh(door),
            Some(Screen::Gestures) => self.near = door.ask(&json!({"ask": "talk"})),
            Some(Screen::Pages) => {}
            None => self.hud.refresh(door, &self.planner.followed, self.now),
        }
        if !self.before {
            self.hud.quick.refresh(door, &self.play, self.open.is_some());
        }
        self.watch_the_work(door);
        if std::mem::take(&mut self.blocked) {
            let clear = door.ask(&json!({"ask": "body"}))["clear"].take();
            if !clear.is_null() {
                let way = self.kit.say(&format!("notebook.way.{}", kit::num(&clear["eighth"])));
                let m = self.kit.words.number(kit::num(&clear["m"]), 1);
                let words = self.kit.words.with("hud.small.clear", &[("m", &m), ("way", &way)]);
                self.notice = (words, self.now + 2.0 * NOTICE);
            }
        }
    }

    fn show(&mut self, ui: &mut Ui) -> Next {
        self.kit.hides = self.settings.get("hide_names").and_then(Value::as_f64) == Some(1.0);
        // Before the game there is nothing to turn to.
        let page = self.open.filter(|s| !self.before && rail::entry(*s).is_some());
        self.kit.top.set(None);
        if self.open.is_some() {
            // Never from nothing: the first picture already shows where the page is.
            let come = ((self.now - self.opened_at) / COMES_UP).clamp(0.0, 1.0) as f32;
            ui.multiply_opacity(0.3 + 0.7 * come * (2.0 - come));
        }
        // What asked stays to be seen under the question, but takes nothing.
        if self.link.ended() {
            self.leaving = None;
        }
        if self.leaving.is_some() {
            ui.disable();
        }
        // Back puts the letters away first.
        let lettered = self.letters.field.is_some();
        let mut next = match self.open {
            // Nothing else can be done any more.
            _ if self.link.ended() => Next::Stay,
            Some(Screen::Start) => self.start.show(ui, &self.kit),
            Some(Screen::Build) => self.build.show(ui, &self.kit),
            Some(Screen::Machine(_)) => self.machine.show(ui, &self.kit, &self.record),
            Some(Screen::Bag | Screen::Chest(_)) => self.bag.show(ui, &self.kit),
            Some(Screen::Stage) => self.stage.show(ui, &self.kit, &self.contest),
            Some(Screen::Craft) => self.craft.show(ui, &self.kit),
            Some(Screen::Contract) => self.contract.show(ui, &self.kit),
            Some(Screen::Deals) => self.deals.show(ui, &self.kit),
            Some(Screen::Team) => self.team.show(ui, &self.kit),
            Some(Screen::Guild) => self.guild.show(ui, &self.kit),
            Some(Screen::Health) => self.health.show(ui, &self.kit),
            Some(Screen::Gear) => self.gear.show(ui, &self.kit),
            Some(Screen::Character) => self.character.show(ui, &self.kit),
            Some(Screen::Trades) => self.trades.show(ui, &self.kit),
            Some(Screen::Tools) => self.tools.show(ui, &self.kit),
            Some(Screen::Skills) => {
                let key = self.names.get("use_skill").map_or("I", |k| k);
                self.skills.show(ui, &self.kit, key)
            }
            Some(Screen::Notebook) => self.notebook.show(ui, &self.kit, &self.record),
            Some(Screen::Overview) => self.overview.show(ui, &self.kit),
            Some(Screen::Map) => self.map.show(ui, &self.kit),
            Some(Screen::Chat) => self.chat.show(ui, &self.kit),
            Some(Screen::Gestures) => screens::gestures::show(ui, &self.kit, &self.near),
            Some(Screen::Pages) => match screens::pages::show(ui, &self.kit) {
                (Some(action), _) => {
                    let does = screens::pages::does(action);
                    self.pointing |= does == screens::pages::Does::Point;
                    self.eating |= does == screens::pages::Does::Eat;
                    screens::pages::next(action)
                }
                (None, next) => next,
            },
            Some(Screen::Planner) => self.planner.show(ui, &self.kit),
            Some(Screen::Blueprints) => self.blueprints.show(ui, &self.kit, &self.play.keys),
            Some(Screen::Raid) => self.raid.show(ui, &self.kit),
            Some(Screen::Clocks) => self.clocks.show(ui, &self.kit),
            Some(Screen::Fallen) => self.fallen.show(ui, &self.kit, self.hud.fight.gets_up_in(), self.now),
            Some(Screen::RaidReport) => self.report.show(ui, &self.kit),
            Some(Screen::WallStore(_)) => self.wall_store.show(ui, &self.kit),
            Some(Screen::Settings) => screens::settings::show(
                ui,
                &self.kit,
                &mut self.settings,
                &self.labels,
                self.pad.then_some(&self.buttons),
                &self.names,
                &mut self.waiting,
                self.online,
            ),
            Some(Screen::Friends) => self.friends.show(ui, &self.kit),
            None => {
                let wide = self.settings.get("view").and_then(Value::as_f64);
                self.hud.show(ui, &self.kit, &self.play, self.now, wide);
                Next::Stay
            }
        };
        // Over the row of buildings only while one hangs on the pointer: before that they stand in its place.
        let dragged = egui::DragAndDrop::has_payload_of_type::<Thing>(ui.ctx());
        if matches!(self.open, Some(Screen::Bag | Screen::Build | Screen::Chest(_))) {
            self.show_slots(ui, dragged || self.open != Some(Screen::Build));
        }
        if let (Some(page), Some(top), Next::Stay) = (page, self.kit.top.get(), &next) {
            next = rail::show(ui, &self.kit, page, top).map_or(Next::Stay, Next::Open);
        }
        if !self.before {
            next = self.link.show(ui, &self.kit, self.now).unwrap_or(next);
        }
        if let Some(asked) = &self.leaving {
            let answer = asked.show(ui, &self.kit);
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            next = match answer {
                Next::Stay if !escape => Next::Stay,
                Next::Sure(want) => Next::Sure(want),
                _ => {
                    self.leaving = None;
                    Next::Stay
                }
            };
            self.show_notice(ui);
            return next;
        }
        self.show_notice(ui);
        if let Some((name, words)) = self.tip() {
            self.made_tip_seen |= name == "tip_make";
            if screens::tip::show(ui.ctx(), &self.kit, &words) {
                self.put_away(name);
            }
        }
        if self.settings.get("counter").is_some_and(kit::yes) {
            self.counter.show(ui, &self.kit, self.open.is_some());
        }
        if self.pad && self.open.is_some() {
            self.write_with_letters(ui);
        }
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if escape && lettered {
            self.letters.field = None;
            return next;
        }
        if self.open.is_some() && next == Next::Stay && escape {
            // The first one only keeps the old key.
            if self.open == Some(Screen::Start) {
                self.start.back();
                return Next::Stay;
            }
            return if self.waiting.take().is_some() { Next::Stay } else { Next::Close };
        }
        next
    }

    /// The letters of a controller, and the line that says what its buttons do here.
    fn write_with_letters(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let field = screens::pad::focused_field(&ctx);
        // A press on a field brings the letters up.
        if let (None, Some(id)) = (self.letters.field, field) {
            // Asked one after the other: egui can't be asked from within a question to it.
            let released = ctx.input(|i| i.pointer.latest_pos().filter(|_| i.pointer.primary_released()));
            let on_it = released.zip(ctx.read_response(id)).is_some_and(|(at, r)| r.rect.contains(at));
            if on_it {
                self.letters.field = field;
            }
        }
        if self.letters.field.is_some() && field.is_some() {
            // Another field was pointed at: they write there now.
            self.letters.field = field;
        }
        // Gone with its page.
        if self.letters.field.is_some_and(|id| ctx.read_response(id).is_none()) {
            self.letters.field = None;
        }
        match self.letters.show(&ctx, &self.kit) {
            Some(screens::pad::Typed::Letter(c)) => self.pasted.push(egui::Event::Text(c.to_string())),
            Some(screens::pad::Typed::Rubout) => self.pasted.push(egui::Event::Key {
                key: egui::Key::Backspace,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }),
            Some(screens::pad::Typed::Done) => self.letters.field = None,
            None => {}
        }
        // A press on a letter is a press beside the field, which gets the keyboard back.
        if let Some(id) = self.letters.field {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let tabs = !self.before && self.open.is_some_and(|open| rail::beside(open, true).is_some());
        screens::pad::prompts(ui, &self.kit, tabs, field.is_some() || self.letters.field.is_some());
    }

    fn show_notice(&self, ui: &Ui) {
        let moment = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("moment"));
        let key = self.play.keys.get("stage").map(String::as_str);
        let screen = ui.ctx().content_rect();
        self.hud.news.show_moment(&ui.ctx().layer_painter(moment), &self.kit, key, screen, self.now);
        let left = (self.notice.1 - self.now) as f32;
        if left <= 0.0 {
            return;
        }
        let mut p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("notice")));
        p.multiply_opacity((left / 0.4).min(1.0));
        let galley = p.layout_no_wrap(self.notice.0.clone(), Weight::Bold.font(look::BODY), look::TEXT);
        let screen = ui.ctx().content_rect();
        let on = Rect::from_center_size(screen.center_bottom() - vec2(0.0, 64.0), galley.size() + vec2(44.0, 24.0));
        self.kit.look.plate(&p, "ribbon_bad", on);
        self.kit.write(&p, on.center(), Align2::CENTER_CENTER, &self.notice.0, look::BODY, look::TEXT, Weight::Bold);
    }

    fn follow(&mut self, door: &mut dyn Door, next: Next) {
        match next {
            Next::Stay => {}
            Next::Ask => self.ask(door),
            Next::Close => self.close(),
            Next::Open(screen) => {
                self.open(screen);
                self.ask(door);
            }
            Next::Refused(why) => self.refuse(&why),
            Next::Craft(recipe) => {
                self.open(Screen::Craft);
                self.craft.crafting.choose(&recipe);
                self.ask(door);
            }
            Next::Bag(item) => {
                self.open(Screen::Bag);
                self.bag.choose(&item);
                self.ask(door);
            }
            Next::Follow(question) => {
                let same = self.planner.followed == question;
                self.planner.followed = if same { Value::Null } else { question };
                self.ask(door);
            }
            Next::Quick(thing) => {
                let slots = &self.play.slots;
                let there = slots.iter().any(|(kind, id)| *kind == thing.kind && *id == thing.id);
                match slots.iter().position(|(_, id)| id.is_empty()).filter(|_| !there) {
                    Some(slot) => self.put_on_slot(slot, Some(thing)),
                    None if there => {}
                    None => self.notice = (self.kit.say("quick.full"), self.now + NOTICE),
                }
            }
            Next::Say(key) => self.notice = (self.kit.say(key), self.now + NOTICE),
            Next::Then(wish, words) => match door.send(&wish)["refused"].as_str() {
                Some(why) => {
                    self.refuse(why);
                    self.ask(door);
                }
                None => {
                    self.close();
                    self.notice = (words, self.now + NOTICE * 2.0);
                }
            },
            Next::Done(wish) => match door.send(&wish)["refused"].as_str() {
                Some(why) => self.refuse(why),
                None => self.close(),
            },
            Next::Report => {
                if let Some(text) = door.ask(&json!({"ask": "errors"})).as_str() {
                    self.notice = (self.kit.say("settings.report_copied"), self.now + NOTICE * 2.0);
                    self.wants.push(Want::Copy(text.to_owned()));
                }
            }
            Next::Wishes(wishes) => {
                for wish in wishes {
                    let answer = door.send(&wish);
                    // Before the game the last one is what counts; in it some may well not fit.
                    if let Some(why) = answer["refused"].as_str().filter(|_| self.before) {
                        self.refuse(why);
                    }
                }
                self.ask(door);
            }
            Next::Want(want) if matches!(want, Want::Leave | Want::Home) && !self.link.ended() => {
                self.leaving = Some(screens::leave::Asked::new(want, door, !self.before));
            }
            Next::Want(want) | Next::Sure(want) => {
                self.leaving = None;
                // Whoever sets something goes on looking at the settings.
                if matches!(want, Want::Leave | Want::Home) {
                    // Another world has another stock of machines, and may know nothing of the plan.
                    self.planner.followed = Value::Null;
                    self.kit.making.clear();
                }
                if matches!(want, Want::Hold { .. } | Want::Leave | Want::Home | Want::Act(_)) {
                    self.close();
                }
                if matches!(want, Want::Copy(_)) {
                    self.notice = (self.kit.say("settings.copied"), self.now + NOTICE);
                }
                self.wants.push(want);
            }
            Next::Wish(wish) => {
                let answer = door.send(&wish);
                match answer["refused"].as_str() {
                    Some(why) => self.refuse(why),
                    None => self.keep_count(&wish),
                }
                self.ask(door);
            }
        }
    }
}

fn style(s: &mut egui::Style) {
    s.animation_time = 0.08;
    s.spacing.item_spacing = vec2(kit::GAP, kit::GAP);
    s.spacing.scroll = egui::style::ScrollStyle::solid();
    s.spacing.scroll.bar_width = 3.0;
    s.spacing.scroll.bar_inner_margin = 5.0;
    s.spacing.scroll.fade = egui::style::ScrollFadeStyle { strength: 0.0, size: 0.0 };
    s.spacing.tooltip_width = 320.0;
    let v = &mut s.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = measured::shade(0.94);
    v.window_stroke = egui::Stroke::NONE;
    v.extreme_bg_color = Color32::from_rgb(20, 15, 12);
    v.selection.bg_fill = Color32::from_rgb(122, 48, 32);
    v.selection.stroke = egui::Stroke::new(1.0, look::TEXT);
    v.text_cursor.stroke = egui::Stroke::new(2.0, look::TEXT);
    // A hint in an empty field has to be read, not guessed.
    v.weak_text_color = Some(look::SOFT);
    for (w, tone) in [
        (&mut v.widgets.inactive, 96),
        (&mut v.widgets.hovered, 150),
        (&mut v.widgets.active, 190),
        (&mut v.widgets.noninteractive, 60),
    ] {
        let bar = measured::BONE.gamma_multiply(tone as f32 / 255.0);
        w.bg_fill = bar;
        w.weak_bg_fill = bar;
        w.fg_stroke = egui::Stroke::new(1.0, bar);
        w.bg_stroke = egui::Stroke::NONE;
        w.corner_radius = egui::CornerRadius::ZERO;
    }
}
