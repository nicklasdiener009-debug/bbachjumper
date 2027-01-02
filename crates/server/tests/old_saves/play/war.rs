//! A raid hour between the two teams, with people of their own so that nobody else in the
//! script is kept from what they do. In the end there is a raid that runs: one raider has
//! brought goods home, one was struck down and their sack goes back, one still carries a
//! sack and fights, a wall is broken and a defender lies on the ground.

use super::{Near, Script};
use ff_api::*;
use ff_base::{STEPS_PER_SECOND, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_combat::{Gear, Parts};
use ff_content::{Content, RANKS};

const HOUR: u32 = 500_000;

/// New teams may raid at once, after a short sign-up, walls break quickly, and a team has
/// room for the people of this part.
pub fn with_early_raids(mut c: Content) -> Content {
    let numbers = [
        ("team_most_players", 8),
        ("raid_sign_up_closes_seconds", 10),
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("raid_agree_least", 1),
        ("raid_agree_pct", 12),
        ("raid_ram_health_1", 400),
        ("raid_ram_health_2", 400),
        ("raid_ram_health_3", 400),
        ("raid_sack_value_stage_1", 1_000_000),
        ("raid_sack_value_stage_2", 1_000_000),
        ("raid_sack_value_stage_3", 1_000_000),
    ];
    for (id, value) in numbers {
        assert!(c.balance.insert(id.into(), value).is_some(), "{id} is not in the balance files");
    }
    // Nobody in these games gets as far as to a guard, so it comes with the first chest.
    let [chest, guard] = ["chest", "clockwork_guard"].map(|id| c.find_machine(id).unwrap());
    c.unlocks.iter_mut().filter(|u| u.machines.contains(&chest)).for_each(|u| u.machines.push(guard));
    c
}

/// Who still fights in the end.
pub struct War {
    defender: PlayerId,
    raider: PlayerId,
    archer: PlayerId,
}

/// Makes a weapon by hand, which is in use at once. Everybody who strikes here has one, of different parts.
fn arm(s: &mut Script, who: PlayerId, weapon: u8, parts: Parts) {
    let cost = ff_combat::forge_cost(s.game.world.content(), weapon, parts).unwrap();
    for (item, amount) in cost {
        s.get(who, item, amount);
    }
    s.act(who, PlayerCommand::Forge { what: weapon, parts: parts.packed(), work: [0; 6] });
}

/// `callers` sign up, one of each team.
pub fn begin(s: &mut Script, blue: Near, callers: &[PlayerId]) -> War {
    let [jo, kim] = ["Jo", "Kim"].map(|name| s.join(name, 1));
    let [gil, hal, ivo] = ["Gil", "Hal", "Ivo"].map(|name| s.join(name, 0));
    // chosen long before any sword is drawn, and saved in a section of its own
    for id in ["padded_cap", "padded_jack"] {
        s.get(jo, s.item(id), 1);
    }
    arm(s, jo, 0, Parts { head: 3, grip: 1, fitting: 2, ..Parts::default() });
    let sword = s.game.world.fights().gear(jo);
    s.act(jo, PlayerCommand::Equip { gear: Gear { armour: [1, 1, 0], ..sword }.code() });
    arm(s, hal, 0, Parts::default());
    arm(s, ivo, 0, Parts { head: 1, ..Parts::default() });
    let lou = s.join("Quin", 1);
    arm(s, lou, 5, Parts { head: 1, grip: 2, fitting: 3, ..Parts::default() });
    for _ in 0..8 {
        s.get(lou, s.item("arrow"), 1);
    }
    s.visit(jo, blue, -330, 0);
    let chest = s.machine(jo, "chest", blue(-330, -45), 0);
    s.put(jo, chest, "plank", 100);
    let wall = s.structure(jo, "timber_wall", blue(-330, 50), 0);

    let in_ticks = (20 * TICKS_PER_SECOND) as u32;
    s.server(ServerCommand::HourAhead { hour: HOUR, in_ticks });
    callers.iter().for_each(|who| s.act(*who, PlayerCommand::SignUp { hour: HOUR }));
    s.until(60, "raid hour", |s| s.game.world.raids().needs_match(s.game.world.tick()) == Some(HOUR));
    s.server(ServerCommand::MatchHere { hour: HOUR });

    // Gil breaks the wall, takes goods and carries them home, then stops playing before
    // they are handed out.
    s.visit(gil, blue, -330, 20);
    for _ in 0..600 {
        if s.game.world.raids().is_broken(wall) {
            break;
        }
        let _ = s.attempt(gil, PlayerCommand::Damage { structure: wall });
        s.run(STEPS_PER_SECOND);
    }
    assert!(s.game.world.raids().is_broken(wall));
    s.fill_sack(gil, blue, chest, 20);
    let back = blue(-330, 0);
    s.walk(gil, back.0, back.1);
    // Goods are handed out once a second. If he gets home in that very tick, wait one more or one less here.
    s.run(STEPS_PER_TICK);
    s.goes_home(gil, 0);
    s.server(ServerCommand::Leave { player: gil });

    // Hal strikes Kim down, who defends and so lies long. Then Jo strikes Hal down, and what
    // Hal took goes back.
    s.fill_sack(hal, blue, chest, 15);
    s.fill_sack(ivo, blue, chest, 10);
    s.visit(ivo, blue, -350, 0);
    s.visit(kim, blue, -300, 0);
    s.strike(hal, kim, |s| s.game.world.fights().has_fallen(kim));
    s.put_away(hal);
    s.strike(jo, hal, |s| s.game.world.fights().has_fallen(hal));
    s.put_away(jo);
    // The next hour can already be told while the raids of this one run.
    s.until(60, "end of the hour", |s| s.game.world.raids().next_hour().is_none());
    let in_ticks = (1800 * TICKS_PER_SECOND) as u32;
    s.server(ServerCommand::HourAhead { hour: HOUR + 1, in_ticks });
    War { defender: jo, raider: ivo, archer: lou }
}

impl War {
    /// Jo wounds Ivo, and both keep their swords in their hands.
    pub fn last_blows(&self, s: &mut Script) {
        let (jo, ivo) = (self.defender, self.raider);
        s.strike(jo, ivo, |s| s.game.world.fights().hurt(ivo).is_some());
        s.act(ivo, PlayerCommand::Draw {});
        s.act(self.archer, PlayerCommand::Draw {});
        let command = s.bow(true);
        s.act(self.archer, command);
        for who in [jo, ivo] {
            let command = s.blade(0, 0, 0);
            s.act(who, command);
        }
    }
}

impl War {
    /// An arrow that is still in the air when the game is kept.
    pub fn loose(&self, s: &mut Script) {
        let command = s.bow(false);
        s.act(self.archer, command);
        s.run(1);
        while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
            s.run(1);
        }
    }
}

/// Ada plays alone. She has a cellar with something in it, and a guard that is wound up. Eve has robbed her.
pub fn hidden(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    s.buy_unlocks(ada, 0, None);
    let start = s.map.start(TeamId(0));
    let red = |x: i32, z: i32| (start.x + x * 100, start.z + z * 100);
    let floor = s.structure(ada, "plank_floor", red(-40, 0), 0);
    let price = s.game.world.building().cost(&s.content, floor).unwrap();
    s.get_all(ada, &price.into_iter().map(|(item, n)| (item, n * 10)).collect());
    s.act(ada, PlayerCommand::DigCellar { floor });
    s.put(ada, floor, "nail", 30);
    let chest = s.machine(ada, "chest", red(0, -45), 0);
    s.put(ada, chest, "plank", 100);
    let post = s.machine(ada, "clockwork_guard", red(0, 45), 0);
    let item = s.item("winding_key");
    s.get(ada, item, 1);
    s.act(ada, PlayerCommand::PlacePart { machine: post, item });

    s.server(ServerCommand::HourAhead { hour: HOUR, in_ticks: (20 * TICKS_PER_SECOND) as u32 });
    [ada, eve].iter().for_each(|who| s.act(*who, PlayerCommand::SignUp { hour: HOUR }));
    s.until(60, "raid hour", |s| s.game.world.raids().needs_match(s.game.world.tick()) == Some(HOUR));
    s.server(ServerCommand::MatchHere { hour: HOUR });
    s.visit(eve, &red, 0, -20);
    s.act(eve, PlayerCommand::Take { entity: chest, item: s.item("plank"), amount: 20 });
    s.goes_home(eve, 1);
    s.go_on_with(content);
    s.run(100);
    while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    let w = &s.game.world;
    assert!(w.cellars_of(TeamId(0)).any(|(_, goods)| !goods.is_empty()));
    assert_eq!((w.wound_up(TeamId(0)).count(), w.raid_takers(TeamId(0)).len()), (1, 1));
    assert!(!w.signs().lots.is_empty(), "what she took bears a mark");
    s
}

/// Ada has left one clockwork spider behind and steers another; Eve has let go of hers.
pub fn spiders(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    let [on, off] = [true, false].map(|on| PlayerCommand::SteerSpider { on });
    let item = s.item("clockwork_spider");
    let ahead = |forward| PlayerCommand::Creep { right: Axis::new(20), forward: Axis::new(forward), turn: 9000 };
    for (who, team) in [(ada, 0), (eve, 1)] {
        s.buy_unlocks(who, team, None);
        s.get(who, item, 2);
        s.act(who, on.clone());
        s.act(who, ahead(100));
        s.run(200);
        s.act(who, off.clone());
    }
    // Beyond its range, whoever sets down another one gives the first up.
    let start = s.map.start(TeamId(0));
    s.walk(ada, start.x, start.z - 255_000);
    s.act(ada, on);
    s.act(ada, ahead(-90));
    s.go_on_with(content);
    s.run(100);
    while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    let all: Vec<_> = s.game.world.spiders().map(|(_, x)| (x.owner, x.lies(), x.steered)).collect();
    assert_eq!(all, [(ada, true, false), (eve, false, false), (ada, false, true)]);
    s
}

/// Two of different teams whose skills have grown while they fought. One of them sees where the other goes, and has
/// given a skill back that had grown.
pub fn web(content: Content) -> Script {
    let mut c = content.clone();
    (1..=RANKS).for_each(|n| _ = c.balance.insert(format!("skill_rank_{n}"), 0));
    c.balance.insert("fight_wounds_at_home".into(), 1);
    c.skills.iter_mut().for_each(|s| (s.stage, s.rank, s.needs) = (1, 1, vec![]));
    let mut s = Script::new(c);
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    let set = |s: &mut Script, who, id: &str, on| {
        let skill = s.content.skills.iter().find(|s| s.id == id).unwrap().number;
        s.act(who, PlayerCommand::SetSkill { skill, on });
        skill
    };
    // practice of any kind, and some of the most common goods as in every kept world
    for who in [ada, eve] {
        s.get(who, s.item("plank"), 5);
    }
    let thread = set(&mut s, ada, "red_thread", true);
    let long = set(&mut s, ada, "long_arm", true);
    set(&mut s, eve, "second_wind", true);
    s.get(ada, s.item("plank"), 10);
    set(&mut s, ada, "long_arm", false);
    arm(&mut s, ada, 0, Parts::default());
    let start = s.map.start(TeamId(0));
    s.walk(eve, start.x, start.z - 150_000);
    s.strike(ada, eve, |s| s.game.world.senses(ada).is_some());
    s.go_on_with(content);
    while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    let w = &s.game.world;
    assert!(w.worn_for(ada, thread) > 0 && w.worn_for(ada, long) > 0);
    assert!(!w.learner(ada).unwrap().skills.contains(&long));
    s
}

/// Two of one team on their way to a goal of their own choice: both have brought a part of what a step before it costs.
/// Another team has a great delivery as its goal.
pub fn goals(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, bo, eve) = (s.join("Ada", 0), s.join("Bo", 0), s.join("Eve", 1));
    let unlock = |id: &str| content.find_unlock(id).unwrap();
    let far = Aim::Unlock { unlock: unlock("the_portal") };
    s.act(ada, PlayerCommand::Aim { at: Some(far) });
    let stage = content.find_stage("heavens").unwrap();
    s.act(eve, PlayerCommand::Aim { at: Some(Aim::Delivery { stage }) });
    let next = unlock("first_tools");
    let (item, amount) = content.unlock(next).unwrap().cost[0];
    for who in [ada, bo, eve] {
        s.get(who, s.item("plank"), 5);
    }
    for who in [ada, bo] {
        s.get(who, item, 3);
        s.act(who, PlayerCommand::GiveForUnlock { unlock: next, item, amount: 3 });
    }
    s.go_on_with(content);
    while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    let w = &s.game.world;
    let begun = w.progress().team(TeamId(0)).unwrap().begun(w.content());
    assert!(amount > 6 && begun[0].0 == next && begun[0].1.contains(&(item, amount - 6)), "{begun:?}");
    assert_eq!((w.team_aim(TeamId(0)), w.team_aim(TeamId(1))), (Some(far), Some(Aim::Delivery { stage })));
    s
}

impl Script {
    /// A raider walks to the own land, until they are no guest any more.
    fn goes_home(&mut self, who: PlayerId, team: u16) {
        let home = self.game.world.map().start(TeamId(team));
        while self.game.world.raids().visitors().any(|(raider, ..)| raider == who) {
            let at = self.pos(who);
            let (dx, dz) = (home.x - at.x, home.z - at.z);
            let most = dx.abs().max(dz.abs()).max(1);
            let part = |d: i32| (i64::from(d) * 127 / i64::from(most)) as i8;
            self.steer(who, part(dx), part(dz), false);
            self.run(1);
        }
    }

    /// A bow held up and drawn, or let go.
    fn bow(&self, drawn: bool) -> PlayerCommand {
        PlayerCommand::Fight {
            seen: self.game.world.step() + 1,
            yaw: 0,
            pitch: 80_000,
            turn: 0,
            reach: 0,
            buttons: u8::from(drawn),
            right: Axis::new(0),
            forward: Axis::new(0),
        }
    }

    /// From the raided team's chest.
    #[track_caller]
    fn fill_sack(&mut self, who: PlayerId, blue: Near, chest: EntityId, amount: u32) {
        self.visit(who, blue, -330, -20);
        let item = self.item("plank");
        self.act(who, PlayerCommand::Take { entity: chest, item, amount });
    }

    /// A sword with the hand on the left.
    fn blade(&self, turn: u16, buttons: u8, forward: i8) -> PlayerCommand {
        PlayerCommand::Fight {
            seen: self.game.world.step() + 1,
            yaw: -70_000,
            pitch: 30_000,
            turn,
            reach: 0,
            buttons,
            right: Axis::new(0),
            forward: Axis::new(forward),
        }
    }

    /// `by` steps south of `who`, draws and strikes until `enough`.
    #[track_caller]
    fn strike(&mut self, by: PlayerId, who: PlayerId, enough: impl Fn(&Self) -> bool) {
        let at = self.pos(who);
        self.walk(by, at.x, at.z - 1100);
        self.act(by, PlayerCommand::Draw {});
        for n in 0..6000 {
            if enough(self) {
                return;
            }
            let (from, to) = (self.pos(by), self.pos(who));
            let (x, z) = (f64::from(to.x - from.x), f64::from(to.z - from.z));
            // A whole turn is 65,536, and 0 looks along z.
            let turn = x.atan2(z) / std::f64::consts::TAU * 65_536.0;
            let forward = if x.hypot(z) > 1200.0 { 127 } else { 0 };
            let command = self.blade((turn.round() as i32) as u16, u8::from(n % 90 < 20), forward);
            self.act(by, command);
            self.run(1);
        }
        panic!("no blow of {by:?} told on {who:?}: {:?} and {:?}", self.pos(by), self.pos(who));
    }

    /// Not in the middle of a blow, so it may take a moment.
    #[track_caller]
    fn put_away(&mut self, who: PlayerId) {
        for _ in 0..600 {
            if self.attempt(who, PlayerCommand::Sheathe {}).is_ok() {
                return;
            }
            let command = self.blade(0, 0, 0);
            self.act(who, command);
            self.run(1);
        }
        panic!("the sword stays in the hand");
    }
}

/// Two of one team mark things in their bags: one locks and favours, the other only favours.
pub fn keeps(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, bo) = (s.join("Ada", 0), s.join("Bo", 0));
    let (plank, nail) = (s.item("plank"), s.item("nail"));
    for who in [ada, bo] {
        s.get(who, plank, 5);
    }
    s.act(ada, PlayerCommand::Keep { item: plank, mark: 2 });
    s.act(ada, PlayerCommand::Keep { item: nail, mark: 1 });
    s.act(bo, PlayerCommand::Keep { item: plank, mark: 1 });
    s.go_on_with(content);
    while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    assert_eq!((s.game.world.marks(ada).count(), s.game.world.marks(bo).count()), (2, 1));
    s
}

/// Two who make by the piece: one is owed the rest of a run and has a press waiting, the other has one waiting for
/// its goods.
pub fn portions(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, bo) = (s.join("Ada", 0), s.join("Bo", 0));
    let open = |k: usize| {
        let id = ff_content::RecipeId(k as u16);
        content.unlocks.iter().any(|u| u.how == ff_content::How::Start && u.recipes.contains(&id))
    };
    let several = |(k, r): &(usize, &ff_content::Recipe)| {
        open(*k) && r.by_hand && r.inputs.len() == 1 && r.outputs.len() == 1 && r.outputs[0].1 > 2 && r.ticks > 0
    };
    let (k, recipe) = content.recipes.iter().enumerate().find(several).expect("a recipe by hand that gives several");
    let id = ff_content::RecipeId(k as u16);
    let (from, need) = recipe.inputs[0];
    // every kept save holds planks
    let plank = s.item("plank");
    s.get(bo, plank, 5);
    s.get(ada, from, need);
    s.act(ada, PlayerCommand::CraftPieces { recipe: id, times: 1 });
    s.run(2000);
    s.act(bo, PlayerCommand::CraftPieces { recipe: id, times: 2 });
    s.go_on_with(content);
    while !s.game.world.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    assert_eq!(s.game.world.players().portions().len(), 2);
    s
}
