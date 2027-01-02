//! What a cheating client can ask for that no honest one would, and what it must not get.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Bad, Pos, Rng, Wire, STEPS_PER_TICK};
use ff_content::*;
use ff_world::World;
use std::collections::BTreeSet;

/// A hollow heart stands for a key part. Whatever is done to the machine, it never turns into one.
#[test]
fn a_hollow_heart_never_becomes_a_real_one() {
    let mut part = String::new();
    let mut c = easy_content(true);
    let first = c.stages.iter().position(|s| s.order == 1).unwrap();
    for id in ["mine_head_1", "mine_head_2"] {
        let mine = c.find_machine(id).unwrap();
        c.machines[usize::from(mine.0)].tiers[0].stage = StageId(first as u16);
    }
    let mine = c.machine(c.find_machine("mine_head_1").unwrap()).unwrap();
    part.push_str(&c.item(mine.tiers[0].key_part.unwrap()).unwrap().id);
    let costs: Vec<String> = mine.tiers[0].build_cost.iter().map(|(i, _)| c.item(*i).unwrap().id.clone()).collect();
    c.balance.insert("raid_steal_tier".into(), 1);
    let mut g = Game::new(c);
    g.conjure(&["plank", "peg", "rope", "timber_beam", "iron_strap", "hollow_heart"]);
    let costs: Vec<&str> = costs.iter().map(String::as_str).collect();
    g.conjure(&costs);
    let (_, ore) = g.deposit(g.item("iron_ore")).unwrap();
    g.walk(ore.x, ore.z + 6000);
    let mine = g.place("mine_head_1", ore.x, ore.z, 0);
    g.act(PlayerCommand::Upgrade { entity: mine });
    g.act(PlayerCommand::SetSwitch { entity: mine, on: false });
    let (hollow, hearts) = (g.item("hollow_heart"), g.has("hollow_heart"));
    g.act(PlayerCommand::PlacePart { machine: mine, item: hollow });
    assert_eq!((g.has("hollow_heart"), g.has(&part)), (hearts - 1, 0));

    g.conjure(&["braced_frame", "steel_bar", "windlass"]);
    let kind = MachineId(g.w.content().find_machine("mine_head_2").unwrap().0);
    let _ = g.attempt(PlayerCommand::Refit { entity: mine, kind });
    assert_eq!(g.has(&part), 0, "a hollow heart became a real one");
    g.assert_balanced();
    let _ = g.attempt(PlayerCommand::Remove { entity: mine });
    assert_eq!((g.has("hollow_heart"), g.has(&part)), (hearts, 0));
    g.assert_balanced();
}

/// Ada of team 0 and Eve of team 1 at Ada's Market Hall, each with a stack of something.
struct Stalls {
    g: Game,
    ada: PlayerId,
    eve: PlayerId,
    hall: EntityId,
    plank: ItemId,
    peg: ItemId,
}

impl Stalls {
    fn new() -> Self {
        let mut c = easy_content(true);
        c.machines.iter_mut().filter(|m| m.id == "market_hall" || m.id == "chest").for_each(|m| m.build_cost.clear());
        let mut g = Game::new(c);
        let (ada, eve) = (g.me, g.join("Eve", 1));
        let at = g.pos();
        let hall = g.place("market_hall", at.x, at.z - 12_000, 0);
        let (plank, peg) = (g.item("plank"), g.item("peg"));
        g.conjure(&["plank"]);
        g.me = eve;
        g.walk(at.x + 1500, at.z);
        g.conjure(&["peg"]);
        g.me = ada;
        Self { g, ada, eve, hall, plank, peg }
    }

    fn has(&self, who: PlayerId, item: ItemId) -> u32 {
        self.g.w.players().get(who).unwrap().bag.count(item)
    }

    /// What everybody has of both goods. Nothing of it may ever go missing or double.
    fn all(&self) -> [(u32, u32); 2] {
        [self.ada, self.eve].map(|p| (self.has(p, self.plank), self.has(p, self.peg)))
    }

    fn offer(&mut self, who: PlayerId, with: PlayerId, goods: &[(ItemId, u32)]) -> Result<(), Refusal> {
        self.g.try_as(who, PlayerCommand::DealOffer { with, goods: goods.iter().copied().collect() })
    }

    /// Agrees to what `who` is shown right now.
    fn agree(&mut self, who: PlayerId, with: PlayerId) -> Result<(), Refusal> {
        let seen = self.g.w.deals_for(who).iter().find(|d| d.with == with).map_or(0, |d| d.their_number);
        self.g.try_as(who, PlayerCommand::DealAgree { with, seen })
    }

    fn lots(&mut self) {
        let (ada, eve, plank, peg) = (self.ada, self.eve, self.plank, self.peg);
        self.offer(ada, eve, &[(plank, 10)]).unwrap();
        self.offer(eve, ada, &[(peg, 5)]).unwrap();
    }

    fn open(&self, who: PlayerId) -> bool {
        self.g.w.deals_for(who).iter().any(|d| d.mine.is_some() || d.theirs.is_some())
    }
}

#[test]
fn two_teams_swap_goods_face_to_face() {
    let mut s = Stalls::new();
    let (ada, eve, plank, peg) = (s.ada, s.eve, s.plank, s.peg);
    let [(planks, _), (_, pegs)] = s.all();
    s.lots();
    let seen = s.g.w.deals_for(eve);
    assert_eq!((seen[0].with, seen[0].team, seen[0].name.as_str()), (ada, TeamId(0), "Ada"));
    assert_eq!(seen[0].theirs, Some([(plank, 10)].into()));
    assert_eq!(seen[0].mine, Some([(peg, 5)].into()));
    s.agree(ada, eve).unwrap();
    assert!(s.g.w.deals_for(eve)[0].they_agreed);
    assert_eq!((s.has(ada, plank), s.has(eve, plank)), (planks, 0), "one yes moves nothing");

    // Saved and loaded in the middle of it, it goes on.
    s.g.w = loaded(&s.g.w, &s.g.w.sections()).unwrap();
    s.agree(eve, ada).unwrap();
    assert_eq!(s.all(), [(planks - 10, 5), (10, pegs - 5)]);
    assert!(!s.open(ada) && !s.open(eve));
    s.g.assert_balanced();
    // The same agreement again does nothing.
    assert_eq!(s.g.try_as(eve, PlayerCommand::DealAgree { with: ada, seen: 1 }), Err(Refusal::NotPossibleHere {}));
}

/// Swapping the lot just before the other one says yes, or agreeing to what was never shown.
#[test]
fn a_changed_lot_is_never_agreed_to() {
    let mut s = Stalls::new();
    let (ada, eve, plank, peg) = (s.ada, s.eve, s.plank, s.peg);
    let before = s.all();
    s.lots();
    let shown = s.g.w.deals_for(eve)[0].their_number;
    s.agree(ada, eve).unwrap();
    // Ada takes nearly all of it away again. Eve's yes, on its way, names the old lot.
    s.offer(ada, eve, &[(plank, 1)]).unwrap();
    assert_eq!(s.g.try_as(eve, PlayerCommand::DealAgree { with: ada, seen: shown }), Err(Refusal::Invalid {}));
    let d = &s.g.w.deals_for(eve)[0];
    assert!(!d.agreed && !d.they_agreed);
    // Eve agrees to the new one, and then Eve's own changes take Eve's yes back.
    s.agree(eve, ada).unwrap();
    s.offer(eve, ada, &[(peg, 6)]).unwrap();
    s.agree(ada, eve).unwrap();
    assert_eq!(s.all(), before, "one yes only");
    // Turning to somebody else and back is a new lot, too.
    s.g.try_as(ada, PlayerCommand::DealEnd { with: eve }).unwrap();
    assert!(!s.open(ada) && !s.open(eve));
    s.lots();
    assert_eq!(s.g.try_as(eve, PlayerCommand::DealAgree { with: ada, seen: shown }), Err(Refusal::Invalid {}));
    assert_eq!(s.all(), before);
}

#[test]
fn what_cannot_be_traded_is_refused() {
    let mut s = Stalls::new();
    let (ada, eve, plank, peg) = (s.ada, s.eve, s.plank, s.peg);
    let mate = s.g.join("Bea", 0);
    let c = s.g.w.content().clone();
    let part = c.machines.iter().flat_map(|m| &m.tiers).find_map(|t| t.key_part).unwrap();
    let liquid = ItemId(c.items.iter().position(|i| i.form != Form::Solid).unwrap() as u16);
    let many: Vec<(ItemId, u32)> = (0..9).map(|n| (ItemId(n), 1)).collect();
    let before = s.all();
    let has = s.has(ada, plank);
    for (goods, why) in [
        (vec![(plank, has + 1)], Refusal::NotEnoughItems {}),
        (vec![(plank, u32::MAX)], Refusal::NotEnoughItems {}),
        (vec![(peg, 1)], Refusal::NotEnoughItems {}),
        (vec![(plank, 0)], Refusal::Invalid {}),
        (vec![(part, 1)], Refusal::Invalid {}),
        (vec![(liquid, 1)], Refusal::Invalid {}),
        (vec![(ItemId(u16::MAX), 1)], Refusal::Invalid {}),
        (many, Refusal::Invalid {}),
    ] {
        assert_eq!(s.offer(ada, eve, &goods), Err(why), "{goods:?}");
    }
    assert_eq!(s.offer(ada, ada, &[]), Err(Refusal::NotPossibleHere {}));
    assert_eq!(s.offer(ada, mate, &[]), Err(Refusal::NotPossibleHere {}), "the same team");
    assert_eq!(s.offer(ada, PlayerId(999), &[]), Err(Refusal::NoSuchThing {}));
    // Somebody else can neither agree to nor call off what is between two others.
    s.lots();
    let seen = s.g.w.deals_for(eve)[0].their_number;
    let steal = PlayerCommand::DealAgree { with: ada, seen };
    assert_eq!(s.g.try_as(mate, steal), Err(Refusal::NotPossibleHere {}));
    assert_eq!(s.g.try_as(mate, PlayerCommand::DealEnd { with: eve }), Err(Refusal::NoSuchThing {}));
    assert!(s.open(ada));
    // Two empty lots are no trade.
    s.offer(ada, eve, &[]).unwrap();
    s.offer(eve, ada, &[]).unwrap();
    assert_eq!(s.agree(ada, eve), Err(Refusal::Invalid {}));
    assert_eq!(s.all(), before);
    s.g.assert_balanced();
}

/// Goods that have left the bag in the meantime, or a bag with no room: all or nothing.
#[test]
fn the_swap_is_all_or_nothing() {
    let mut s = Stalls::new();
    let (ada, eve, plank, peg) = (s.ada, s.eve, s.plank, s.peg);
    s.lots();
    s.agree(ada, eve).unwrap();
    // Ada's planks go on the ground before Eve says yes.
    let have = s.has(ada, plank);
    let at = s.g.pos();
    let chest = s.g.place("chest", at.x - 4000, at.z, 0);
    s.g.act(PlayerCommand::Put { entity: chest, item: plank, amount: have - 3 });
    let before = s.all();
    assert_eq!(s.agree(eve, ada), Err(Refusal::NotEnoughItems {}));
    assert_eq!(s.all(), before);
    // Eve fills every slot; what Ada gives then has nowhere to go.
    s.offer(ada, eve, &[(plank, 3)]).unwrap();
    s.g.me = eve;
    let solid: Vec<String> = (s.g.w.content().items.iter())
        .filter(|i| i.form == Form::Solid && i.id != "plank" && i.id != "peg")
        .map(|i| i.id.clone())
        .collect();
    let room = |s: &Stalls| s.g.w.players().get(eve).unwrap().bag.slots().iter().any(Option::is_none);
    for id in &solid {
        if !room(&s) {
            break;
        }
        s.g.conjure(&[id]);
    }
    assert!(!room(&s));
    s.offer(eve, ada, &[(peg, 1)]).unwrap();
    let before = s.all();
    s.agree(eve, ada).unwrap();
    assert_eq!(s.agree(ada, eve), Err(Refusal::NoRoom {}));
    assert_eq!(s.all(), before);
    s.g.assert_balanced();
}

#[test]
fn walking_away_leaving_and_drawing_call_it_off() {
    let mut s = Stalls::new();
    let (ada, eve) = (s.ada, s.eve);
    let at = s.g.pos();
    let before = s.all();
    s.lots();
    s.agree(ada, eve).unwrap();
    s.g.me = eve;
    s.g.walk(at.x + 12_000, at.z);
    assert!(!s.open(ada) && s.g.w.deals_for(ada).is_empty());
    assert_eq!(s.agree(ada, eve), Err(Refusal::NotPossibleHere {}));
    assert_eq!(s.offer(ada, eve, &[]), Err(Refusal::TooFar {}));
    s.g.walk(at.x + 1500, at.z);
    assert!(!s.open(ada), "it doesn't come back by itself");

    s.lots();
    s.g.try_as(eve, PlayerCommand::Draw {}).unwrap();
    s.g.run(1);
    assert!(!s.open(ada));
    assert_eq!(s.offer(ada, eve, &[]), Err(Refusal::Busy {}));
    s.g.run(120);
    s.g.try_as(eve, PlayerCommand::Sheathe {}).unwrap();

    s.lots();
    s.agree(eve, ada).unwrap();
    s.g.w.apply(&leave(eve)).unwrap();
    assert!(!s.open(ada));
    assert_eq!(s.agree(ada, eve), Err(Refusal::NotPossibleHere {}));
    s.g.w.apply(&join("Eve", 1)).unwrap();
    assert!(!s.open(ada) && !s.open(eve));

    // Without the hall there is no trading place.
    s.lots();
    s.g.me = ada;
    s.g.act(PlayerCommand::Remove { entity: s.hall });
    s.g.run(1);
    assert!(!s.open(ada));
    assert_eq!(s.offer(ada, eve, &[]), Err(Refusal::TooFar {}));
    assert_eq!(s.all(), before);
    s.g.assert_balanced();
}

/// Everything that belongs to a team and that nobody else may change.
fn belongings(w: &World, team: TeamId) -> String {
    let c = w.content();
    let mut all = String::new();
    let mut add = |what: &dyn std::fmt::Debug| all += &format!("{what:?}\n");
    for (id, p) in w.players().all().filter(|(_, p)| p.team == team) {
        add(&(id, p.pos, p.bag.slots(), w.look(id)));
        add(&(w.folk(id), w.calling(id), w.pieces(id), w.fights().gear(id)));
    }
    for (id, b) in w.building().all().filter(|(_, b)| b.team == team) {
        let view = w.factory().view(c, id).map(|v| (v.tier, v.part_missing, v.recipe, v.on, v.rank, v.inside));
        add(&(id, b.site, &b.shape, w.building().shut(id), view, w.factory().parts(id)));
        add(&(w.factory().craft(id), w.factory().lines(id)));
    }
    for (id, m) in w.animals().all().filter(|(_, m)| m.team == team) {
        add(&(id, m.pos, m.rider, &m.luggage, m.health));
    }
    for (id, r) in w.carts().routes().filter(|(_, r)| r.team == team) {
        add(&(id, &r.stops, w.carts().all().filter(|(_, c)| c.route == id).collect::<Vec<_>>()));
    }
    for (id, p) in w.parcels().iter().filter(|(_, p)| p.team == team) {
        add(&(id, &p.items, p.pos));
    }
    for (id, o) in w.outlines().iter().filter(|(_, o)| o.team == team) {
        add(&(id, o));
    }
    add(&(w.cellars_of(team).collect::<Vec<_>>(), w.wound_up(team).collect::<Vec<_>>()));
    let t = w.progress().team(team).unwrap();
    add(&(t.coins(), t.unlocked(), t.begun(c), t.delivery(c), w.trade_offers().filter(|o| o.1.team == team).count()));
    add(&w.crests().find(|(t, _)| *t == team));
    add(&w.team_marks(team).map(|t| &t.marks));
    all
}

fn pick<T: Clone>(rng: &mut Rng, list: &[T]) -> Option<T> {
    (!list.is_empty()).then(|| list[rng.below(list.len() as u64) as usize].clone())
}

/// Every kind of command, aimed at things that are there, with numbers of every size.
fn aimed(w: &World, player: PlayerId, rng: &mut Rng) -> PlayerCommand {
    use PlayerCommand as C;
    let (c, me) = (w.content(), w.players().get(player).unwrap());
    let things = w.building().all().map(|(e, _)| e).chain(w.animals().all().map(|(e, _)| e));
    let things = things.chain(w.carts().routes().map(|(e, _)| e)).chain(w.carts().all().map(|(e, _)| e));
    let things: Vec<EntityId> = things.chain(w.parcels().keys().copied()).chain(w.outlines().keys().copied()).collect();
    let mut entity = || match rng.below(30) {
        0 => EntityId(rng.below(u64::from(u32::MAX) + 1) as u32),
        _ => pick(rng, &things).unwrap_or_default(),
    };
    let (entity, other) = (entity(), entity());
    // Something that lies in it or in the own bag, or anything.
    let inside = w.factory().contents(c, entity).into_iter().chain(me.bag.slots().iter().flatten().copied());
    let known: Vec<ItemId> = inside.map(|s| s.item).chain(c.find_item("hollow_heart")).collect();
    let item = match rng.below(8) {
        0 => ItemId(rng.below(c.items.len() as u64 + 2) as u16),
        1..5 => known[0],
        _ => pick(rng, &known).unwrap(),
    };
    let amount = pick(rng, &[0, 1, 1, 2, 5, 10, 60, 1000, u32::MAX, u32::MAX - 1]).unwrap();
    let around = |rng: &mut Rng, mm: u64| rng.below(2 * mm) as i32 - mm as i32;
    let pos = Pos::new(me.pos.x + around(rng, 12_000), me.pos.y + around(rng, 600), me.pos.z + around(rng, 12_000));
    let small = rng.below(6) as u8;
    let any = |rng: &mut Rng, n: usize| rng.below(n as u64 + 1) as u16;
    let line = TransportId(any(rng, c.transports.len()));
    let port = |entity, rng: &mut Rng| PortRef { entity, port: rng.below(5) as u8 };
    let yes = rng.below(2) == 0;
    let trades: Vec<Trade> = c.trades.iter().map(|t| t.0).collect();
    let guilds: Vec<Guild> = c.guilds.iter().map(|g| g.guild).collect();
    let marks = [0, 1].into_iter().filter_map(|t| w.team_marks(TeamId(t))).flat_map(|t| &t.marks);
    let marks: Vec<EntityId> = marks.map(|m| m.id).collect();
    // Now and then the hour that is really coming.
    let hour = w.raids().next_hour().filter(|_| yes).map_or(amount, |h| h.0);
    let clock = ClockId(rng.below(4) as u16);
    match rng.below(97) {
        0 => C::Place {
            kind: BuildKind::Machine { id: MachineId(any(rng, c.machines.len())) },
            pos,
            turn: QuarterTurn::new(small),
        },
        1 => C::Place { kind: BuildKind::Junction { id: line }, pos, turn: QuarterTurn::new(small) },
        2 => C::Place {
            kind: BuildKind::Structure { id: StructureId(any(rng, c.structures.len())) },
            pos,
            turn: QuarterTurn::new(small),
        },
        3 => C::Place { kind: BuildKind::Vehicle { id: line }, pos, turn: QuarterTurn::new(small) },
        4 => C::PlaceLine {
            kind: line,
            from: port(entity, rng),
            to: port(other, rng),
            via: if yes { vec![] } else { vec![pos] },
        },
        5 => C::Remove { entity },
        6 => C::SetRecipe { entity, recipe: yes.then(|| RecipeId(any(rng, c.recipes.len()))) },
        7 => C::SetSwitch { entity, on: yes },
        8..12 => C::Take { entity, item, amount },
        12..15 => C::Put { entity, item, amount },
        15 => C::CraftByHand { recipe: RecipeId(any(rng, c.recipes.len())), times: amount as u16 },
        16 => C::GiveForUnlock { unlock: UnlockId(any(rng, c.unlocks.len())), item, amount },
        17 => C::GiveForStage { item, amount },
        18 => C::Sell { market: entity, item, amount },
        19 => C::Buy { market: entity, item, amount },
        20 if yes => C::StopGathering {},
        20 => C::StopCrafting {},
        21 => C::SetSpeed { entity, speed: amount as u8 },
        22 => C::ResetPin { entity },
        23 => C::SetFilter { entity, port: small, filter: Filter::Share { parts: amount as u8 } },
        24 => C::SetRank { entity, rank: small },
        25 => C::Damage { structure: entity },
        26 => C::Steal { machine: entity },
        27 => C::DropPart {},
        28 => C::PickUpPart {},
        29 | 30 => C::PlacePart { machine: entity, item },
        31 => C::Cross { raid: w.raids().visitors().next().map_or(1, |(_, raid, _)| raid.0) },
        32 => C::Exit {},
        33 => C::BeatTool { structure: entity, item },
        34 => C::Mount { entity },
        35 => C::Dismount {},
        36 => {
            let stop = |yard| RouteStop { yard, load: yes, only: None, via: vec![], wait: None };
            C::SetRoute { route: (small == 0).then_some(entity), stops: vec![stop(entity), stop(other)] }
        }
        37 => C::AssignCart { route: entity, kind: line },
        38 => C::SetDoor { entity, shut: yes },
        39 | 40 => C::Upgrade { entity },
        41 => C::Repair { structure: entity },
        42 => C::SetPart { machine: entity, slot: small, item: yes.then_some(item) },
        43 => C::Replace { entity, kind: line },
        44 => C::Refit { entity, kind: MachineId(any(rng, c.machines.len())) },
        45 => match Marked::new(&[entity, other]) {
            Some(entities) => C::RemoveMany { entities },
            None => C::UseHomingStone {},
        },
        46 => C::OfferTrade {
            yard: entity,
            offer: yes.then_some(Barter { give: Stack { item, amount }, want: Stack { item: known[0], amount } }),
        },
        47 => C::RobCart { cart: entity },
        48 => C::SetCrest { crest: small },
        49 => C::Eat { item },
        50 => C::ChooseTrades { first: pick(rng, &trades), second: pick(rng, &trades).filter(|_| yes) },
        51 => C::ChooseGuild { guild: pick(rng, &guilds).unwrap() },
        52 => C::Equip { gear: [small, rng.below(4) as u8, rng.below(4) as u8, rng.below(4) as u8].into() },
        53 => C::Mark { x: pos.x, z: pos.z, kind: small },
        54 => C::Unmark { mark: pick(rng, &marks).unwrap_or(entity) },
        55 => C::Mine { deposit: DepositId(any(rng, w.map().deposits().count())) },
        56 => C::SignUp { hour },
        57 => C::CancelSignUp {},
        58 => C::Treat { item, part: small },
        59 | 60 => C::GiveForClock { clock, bonus: small, item, amount },
        61 => C::KeepDrawing { clock, unlock: UnlockId(any(rng, c.unlocks.len())) },
        62 => C::Mend { item },
        63 | 64 => C::RobStore { store: entity },
        65 => C::SetLook { look: Look::from_bytes([small, rng.below(256) as u8, small]).unwrap_or_default() },
        66 if yes => C::CallHorse {},
        66 => C::Heel { hound: entity },
        67 => {
            let (mut feet, reach) = (vec![], Pos::new(4000, 4000, 4000));
            let low = me.pos.plus(Pos::new(-4000, -4000, -4000));
            w.map().land().standing(&Box3 { low, high: me.pos.plus(reach) }, &mut |_, foot, _| feet.push(foot));
            C::Chop { at: pick(rng, &feet).unwrap_or(pos) }
        }
        68 => C::Forge { what: small, parts: u32::from(small) << rng.below(12), work: [small; 6] },
        69 => C::Quench { fire: entity },
        70 => C::Raise { outline: entity },
        71 => C::Release { entity },
        72 => C::WakeAt { bed: yes.then_some(entity) },
        73 => C::DigCellar { floor: entity },
        74 => C::SteerSpider { on: yes && rng.below(3) == 0 },
        75 => C::TakeSpider { spider: PlayerId(SPIDERS + rng.below(6) as u32) },
        76 => C::Arrange { entity: yes.then_some(entity), order: known.clone() },
        77 => C::Sluice { dam: entity, held: small * 5 },
        78 => C::Muffle { machine: entity, on: rng.below(2) == 0 },
        79..=82 => C::Gear { act: gear(w, player, rng, (entity, item, pos), amount) },
        83 => C::PickUpFind { at: pos },
        84 => C::Teach { stand: entity, on: yes },
        85 => C::Wind { stand: entity, spring: yes },
        86 => C::Wire { from: entity, to: other, on: yes },
        87 => C::SetSignal { entity, signal: if yes { Signal::Works {} } else { Signal::Any {} } },
        92 => C::SetStoreLimit { entity, item: yes.then_some(item), most: (small > 5).then_some(amount) },
        94 => C::SetStoreLabel { entity, label: if yes { "Mine".into() } else { String::new() } },
        95 => C::RemoveSpilling { entity },
        96 => C::SetRecipeSpilling { entity, recipe: yes.then(|| RecipeId(any(rng, c.recipes.len()))) },
        88 => C::TreatMate { mate: PlayerId(rng.below(8) as u32) },
        89 => C::Coax { animal: rng.below(20_000) as u16 },
        90 => C::TurnHour { storm: yes },
        91 => C::DrinkWater {},
        _ => match small {
            0 if yes => C::AcceptOrder { market: entity, item },
            0 => match rng.below(6) {
                5 => {
                    let (unlock, stage) = (UnlockId(any(rng, c.unlocks.len())), StageId(any(rng, c.stages.len())));
                    let at = if rng.below(2) == 0 { Aim::Unlock { unlock } } else { Aim::Delivery { stage } };
                    C::Aim { at: (rng.below(4) > 0).then_some(at) }
                }
                0 => {
                    let lines =
                        [(0, small), (4, 1)].into_iter().filter_map(|(l, n)| Lines::default().with(l, n)).next_back();
                    C::Refine { machine: entity, lines: lines.unwrap_or_default() }
                }
                1 => C::Guild { act: GuildAct::Side { guild: pick(rng, &guilds) } },
                2 if rng.below(2) == 0 => C::Crank { machine: entity, on: rng.below(2) == 0 },
                2 => C::Guild { act: GuildAct::LendHand { machine: entity } },
                3 if yes => C::Ground { act: GroundAct::Listen {} },
                3 => C::Ground { act: GroundAct::Seek { ore: (small > 0).then_some(item) } },
                _ => {
                    let guild = w.guild_of(player).or_else(|| pick(rng, &guilds)).unwrap();
                    C::Guild { act: GuildAct::Work { guild, rank: small, pick: 1 + rng.below(3) as u8 } }
                }
            },
            1 if yes => C::GiveForWork { market: entity, work: small % 6, item, amount },
            1 => C::DeliverOrder { market: entity, item, amount },
            2 => C::AskVillage { store: entity, item: yes.then_some(item) },
            3 if rng.below(4) == 0 => C::Draw {},
            3 if yes => C::Creep { right: Axis::new(127), forward: Axis::new(-127), turn: amount as u16 },
            4 => match rng.below(4) {
                0 => C::UseSkill {},
                1 => C::SetSkill { skill: rng.below(50) as u8, on: yes },
                2 => C::Pocket { item, amount, out: yes },
                _ => C::DropItems { item, amount },
            },
            5 => match rng.below(6) {
                0 => C::DealOffer { with: PlayerId(small.into()), goods: [(item, amount)].into() },
                1 => C::DealAgree { with: PlayerId(rng.below(4) as u32), seen: rng.below(8) },
                2 => C::DealEnd { with: PlayerId(rng.below(4) as u32) },
                3 => C::GiveToCall { item, amount },
                4 => C::Grow {},
                _ => C::SplitStack { item, stack: amount.saturating_add(u32::from(small)), amount },
            },
            _ => C::Sheathe {},
        },
    }
}

/// Everything that can be done with gear, docs/plan/GEAR.md: with own pieces, and with things of others.
fn gear(w: &World, me: PlayerId, rng: &mut Rng, at: (EntityId, ItemId, Pos), amount: u32) -> GearAct {
    let (entity, item, at) = at;
    let rules = &w.content().gear;
    let tags: Vec<u16> = w.pieces(me).iter().map(|p| p.works.tag).chain([rng.below(5) as u16]).collect();
    let piece = pick(rng, &tags).unwrap();
    let numbers: Vec<u16> = rules.components.iter().map(|c| c.number).chain([0, 0, 0, 9999]).collect();
    let goods: Vec<ItemId> = rules.patterns.iter().flat_map(|p| p.goods.iter().copied()).collect();
    let mut parts = vec![];
    for _ in 0..rng.below(4) {
        parts.push(pick(rng, &numbers).unwrap());
    }
    let (small, yes) = (rng.below(12) as u8, rng.below(2) == 0);
    let base = if yes { 0 } else { rng.below(1 << 14) as u32 };
    match rng.below(20) {
        19 => GearAct::Craft { act: CraftAct::Refit { piece, base, work: [100; 6] } },
        0..=2 => {
            let act = CraftAct::Make { item: pick(rng, &goods).unwrap_or(item), base, parts, work: [100; 6] };
            GearAct::Craft { act }
        }
        3 => GearAct::Craft { act: CraftAct::Swap { piece, socket: small, part: pick(rng, &numbers).unwrap() } },
        4 | 5 => GearAct::Craft { act: CraftAct::Wear { piece, on: yes } },
        6 => GearAct::Keep { act: KeepAct::Plate { piece, plate: small } },
        7 => GearAct::Keep { act: KeepAct::Mend { piece } },
        8 => GearAct::Wind { act: WindAct::Begin { piece } },
        9 => GearAct::Wind { act: if yes { WindAct::Stop {} } else { WindAct::Loose { piece } } },
        10 => GearAct::Arm { act: ArmAct::Head { head: yes.then_some(item) } },
        11 => GearAct::Arm { act: ArmAct::Hook { at } },
        12 => GearAct::Arm { act: ArmAct::Claw { entity } },
        13 => GearAct::Arm { act: ArmAct::Drill { entity } },
        14 => GearAct::Arm { act: ArmAct::LetGo {} },
        15 => {
            let act = BrewAct::Write { page: small, name: "Fog".into(), mix: yes.then_some(Mix { parts }) };
            GearAct::Brew { act }
        }
        16 => GearAct::Brew { act: BrewAct::Set { vat: entity, page: yes.then_some(small) } },
        17 => GearAct::Brew { act: BrewAct::Fill { vat: entity, amount: amount as u16 } },
        _ if yes => GearAct::Brew { act: BrewAct::Lay { piece } },
        _ => GearAct::Brew { act: BrewAct::Throw { piece, yaw: amount as i32, pitch: 0 } },
    }
}

/// Eve sends nearly every command at the things of Ada's team, at peace and in a raid. Nothing
/// is ever made out of nothing, and what is Ada's changes only by what a raider may do.
#[test]
fn a_stranger_changes_nothing_that_is_not_theirs() {
    let (mut tried, mut sent, mut raids) = (BTreeSet::new(), BTreeSet::new(), 0);
    for seed in 0..18 {
        let mut c = easy_content(true);
        let first = c.stages.iter().position(|s| s.order == 1).unwrap();
        c.machines.iter_mut().flat_map(|m| &mut m.tiers).for_each(|t| t.stage = StageId(first as u16));
        for (id, value) in [
            ("raid_length_seconds", 600),
            ("raid_present_seconds", 30),
            ("raid_opens_within_seconds", 5),
            ("raid_sign_up_closes_seconds", 10),
            ("raid_first_stage", 1),
            ("raid_first_played_hours", 0),
            ("raid_steal_tier", 1),
            ("raid_pull_seconds", 1),
            ("raid_cross_wait_seconds", 1),
        ] {
            assert!(c.balance.insert(id.into(), value).is_some(), "{id}");
        }
        let mut g = Game::new(c);
        let (ada, eve) = (g.me, g.join("Eve", 1));
        let (home, peace) = (g.pos(), seed % 3 == 0);
        let things = [
            ("chest", -4, 0),
            ("shaping_bench", -4, 5),
            ("cart_stop", 15, -10),
            ("shaping_bench", 2, 5),
            ("timber_wall", 0, -6),
            ("cart_stop", 15, 12),
            ("bedroll", -8, 3),
            ("plank_floor", -4, -6),
        ];
        g.conjure(&["plank", "peg", "nail", "rope", "iron_bar", "timber_beam", "iron_strap", "steel_frame"]);
        g.conjure(&["brick_panel", "workshop_heart", "hollow_heart", "cut_stone", "cut_stone"]);
        g.conjure(&["braced_frame", "goods_cart", "gear_shaft", "linen_thread", "flax_fibre"]);
        let built = things.map(|(id, x, z)| g.place(id, home.x + x * 1000, home.z + z * 1000, 0));
        let (whole, false_one) = (built[1], built[3]);
        for bench in [whole, false_one] {
            g.act(PlayerCommand::Upgrade { entity: bench });
        }
        g.act(PlayerCommand::PlacePart { machine: whole, item: g.item("workshop_heart") });
        g.act(PlayerCommand::SetSwitch { entity: false_one, on: false });
        g.act(PlayerCommand::PlacePart { machine: false_one, item: g.item("hollow_heart") });
        let plank = g.item("plank");
        g.act(PlayerCommand::Put { entity: built[0], item: plank, amount: 40 });
        g.conjure(&["plank", "peg"]);
        g.act(PlayerCommand::DigCellar { floor: built[7] });
        g.act(PlayerCommand::Put { entity: built[7], item: plank, amount: 10 });
        let stop = |yard, load| RouteStop { yard, load, only: None, via: vec![], wait: None };
        g.walk(home.x + 6000, home.z);
        g.conjure(&["plank"]);
        g.act(PlayerCommand::Put { entity: built[2], item: plank, amount: 20 });
        g.act(PlayerCommand::SetRoute { route: None, stops: vec![stop(built[2], true), stop(built[5], false)] });
        let route = g.w.carts().routes().next().unwrap().0;
        g.act(PlayerCommand::AssignCart { route, kind: g.line("cart") });
        // And one that Ada has only begun to raise, as from now on.
        let mut c = g.w.content().as_ref().clone();
        c.balance.insert("raise_by_hand".into(), 1);
        // Everything is heavy, so that it stays an outline.
        c.balance.insert("raise_heavy_m3".into(), 1);
        c.balance.insert("tools_needed".into(), 0);
        g.w = World::from_sections(c.into(), g.w.map().clone(), &g.w.sections()).unwrap();
        let bench = kind(g.w.content(), "shaping_bench");
        let pos = floor(&g.w, size(g.w.content(), &bench).unwrap(), home.x + 6000, home.z - 4000, 0);
        g.act(PlayerCommand::Place { kind: bench, pos, turn: QuarterTurn::new(0) });
        let outline = *g.w.outlines().keys().next().unwrap();
        g.act(PlayerCommand::Raise { outline });
        let mut rng = Rng::new(seed, "cheats");
        if !peace {
            let ahead = ServerCommand::HourAhead { hour: 500_000, in_ticks: 400 };
            g.w.apply(&Command::Server { command: ahead }).unwrap();
            for player in [ada, eve] {
                g.try_as(player, PlayerCommand::SignUp { hour: 500_000 }).unwrap();
            }
            g.run(400 * STEPS_PER_TICK as u32);
            let command = ServerCommand::MatchHere { hour: 500_000 };
            g.w.apply(&Command::Server { command }).unwrap();
        }
        for player in [ada, eve] {
            g.me = player;
            let (jack, axe, meal) = ("padded_jack", "fine_axe", "bread");
            for id in ["plank", "wedge", "touchstone", "cutters", "clockwork_spider", jack, axe, meal] {
                if g.w.content().find_item(id).is_some() {
                    g.conjure(&[id]);
                }
            }
        }
        for n in 0..4000 {
            if n % 40 == 0 {
                // Whatever things cost, now and then somebody has it.
                let c = g.w.content().clone();
                let costs = c.machines.iter().map(|m| &m.build_cost).chain(c.transports.iter().map(|t| &t.build_cost));
                let cost = pick(&mut rng, &costs.collect::<Vec<_>>()).unwrap();
                for (item, _) in cost {
                    let recipe = g.recipe(&format!("~{}", c.item(*item).unwrap().id));
                    let craft = PlayerCommand::CraftByHand { recipe, times: 1 };
                    let _ = g.w.apply(&Command::Player { player: eve, command: craft });
                }
                g.run(20);
            }
            // Ada's team goes on with its own work.
            if n % 5 == 0 {
                let command = aimed(&g.w, ada, &mut rng);
                if matches!(
                    command,
                    PlayerCommand::Remove { .. }
                        | PlayerCommand::RemoveMany { .. }
                        | PlayerCommand::RemoveSpilling { .. }
                ) && n % 8 != 0
                {
                    continue; // or soon nothing would be left
                }
                let text = format!("{command:?}");
                let _ = g.w.apply(&Command::Player { player: ada, command });
                assert_eq!(g.w.imbalance(), [], "seed {seed}: at home {text}");
            }
            if n % 60 == 0 && g.w.players().get(eve).unwrap().here {
                // To another spot around Ada's things, as far as the way is free.
                let (x, z) = (home.x + rng.below(24_000) as i32 - 12_000, home.z + rng.below(24_000) as i32 - 12_000);
                for _ in 0..900 {
                    let (dx, dz) = (x - g.pos().x, z - g.pos().z);
                    let part = |d: i32| Axis::new((d / 20).clamp(-127, 127) as i8);
                    let go = PlayerCommand::Move {
                        right: part(dx),
                        forward: part(dz),
                        turn: 0,
                        jump: n % 7 == 0,
                        sprint: true,
                    };
                    let _ = g.w.apply(&Command::Player { player: eve, command: go });
                    g.run(1);
                }
                let _ = g.w.apply(&Command::Player { player: eve, command: stand() });
                raids += u32::from(g.w.raids().visitors().any(|(p, ..)| p == eve));
            }
            let command = aimed(&g.w, eve, &mut rng);
            sent.insert(command.to_bytes()[0]);
            let before = belongings(&g.w, TeamId(0));
            let raider = g.w.raids().visitors().any(|(p, ..)| p == eve);
            let text = format!("{command:?}");
            let name = text.split([' ', '{']).next().unwrap().to_string();
            let done = g.w.apply(&Command::Player { player: eve, command });
            let loot = raider && ["Take", "Damage", "RobCart", "RobStore"].contains(&name.as_str());
            if !loot || done.is_err() {
                let after = belongings(&g.w, TeamId(0));
                assert!(before == after, "seed {seed}: {text} gave {done:?}\n{before}\n{after}");
            }
            assert_eq!(g.w.imbalance(), [], "seed {seed}: {text}");
            if done.is_ok() {
                tried.insert(name);
            }
            if rng.below(4) == 0 {
                g.run(rng.below(40) as u32);
                assert_eq!(g.w.imbalance(), [], "seed {seed}: a while after {text}");
            }
        }
        let saved = g.w.sections();
        assert!(loaded(&g.w, &saved).unwrap().sections() == saved);
    }
    println!("{raids} looks as a raider, done: {tried:?}");
    // Whoever adds a command adds it to `aimed`. Movements are sent all along, and those of a fight are tried in
    // `crates/combat`.
    let known = |tag: &u8| PlayerCommand::from_bytes(&[*tag]) != Err(Bad::Value);
    let not_aimed = [1, 38];
    let missing: Vec<u8> = (0..=255).filter(known).filter(|t| !sent.contains(t) && !not_aimed.contains(t)).collect();
    assert!(missing.is_empty(), "no stranger tries the commands with these numbers: {missing:?}");
    assert!(raids > 20 && tried.contains("Damage") && tried.contains("Steal"), "{raids} {tried:?}");
}
