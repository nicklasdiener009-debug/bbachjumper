//! What is in a game, line by line, in words. A kept save has these lines beside it, and
//! each of them must still be true after loading.
//!
//! Lines may be added here. A line that changes is no longer found in the old saves.

use crate::keep::{name, Kept};
use ff_api::{BuildKind, EntityId, Filter, Stack, TeamId};
use ff_base::Pos;
use ff_building::Shape;
use ff_content::{Content, Form, ItemId};
use ff_save::{Head, State};
use ff_server::Game;
use std::collections::BTreeMap;
use std::fmt::Write;

const ALWAYS: &str = "# True with every content";
const THAT_DAY: &str = "# True with the content of that day";

/// For a new save. The head of the file is not compared with the game but with the file.
pub fn write(kept: &Kept, head: &Head, game: &Game) -> String {
    let versions: Vec<_> = kept.versions().iter().map(|(id, v)| format!("{} {v}", name(*id))).collect();
    let mut text = format!("step {}\nstate hash {:?}\nsections {}\n", head.step, head.hash, versions.join(", "));
    for (title, lines) in [(ALWAYS, always(game)), (THAT_DAY, that_day(game))] {
        let _ = write!(text, "\n{title}\n{}\n", lines.join("\n"));
    }
    text
}

/// The first lines of what was written, then those of the two parts.
pub fn parts(text: &str) -> [Vec<&str>; 3] {
    let (first, rest) = text.split_once(ALWAYS).unwrap();
    let (always, that_day) = rest.split_once(THAT_DAY).unwrap();
    [first, always, that_day].map(|part| part.lines().filter(|l| !l.is_empty()).collect())
}

/// Lines that are not true any more.
pub fn lost<'a>(written: &[&'a str], now: &[String]) -> Vec<&'a str> {
    written.iter().filter(|line| !now.iter().any(|l| l == *line)).copied().collect()
}

fn at(p: Pos) -> String {
    format!("at {} {} {}", p.x, p.y, p.z)
}

fn item(c: &Content, item: ItemId) -> &str {
    c.item(item).map_or("?", |i| &i.id)
}

fn amounts(c: &Content, all: impl IntoIterator<Item = (ItemId, u32)>) -> String {
    let list: Vec<_> = all.into_iter().map(|(i, n)| format!("{} {n}", item(c, i))).collect();
    if list.is_empty() {
        "nothing".into()
    } else {
        list.join(", ")
    }
}

fn stacks(c: &Content, all: &[Stack]) -> String {
    amounts(c, all.iter().map(|s| (s.item, s.amount)))
}

/// Whatever numbers the content has: nobody loses their place, their goods or their buildings.
pub fn always(game: &Game) -> Vec<String> {
    let (w, c) = (&game.world, game.world.content());
    let mut lines = vec![format!("epoch {}", w.epoch())];
    for team in (0..w.map().starts()).map(ff_api::TeamId) {
        let Some(t) = w.progress().team(team) else { continue };
        lines.push(format!("team {}: stage {}", team.0, c.stage(t.stage()).unwrap().id));
        lines.extend(t.unlocked().iter().map(|u| format!("team {}: has {}", team.0, c.unlock(*u).unwrap().id)));
    }
    for (id, p) in w.players().all() {
        lines.push(format!("player {}: {} of team {}, {}", id.0, p.name, p.team.0, at(p.pos)));
        lines.push(format!("player {}: here {}, put away {}", id.0, p.here, p.put_away));
        // A raider from another world has no key here.
        let Some(person) = game.person(&p.name) else {
            assert!(w.guests().here.contains_key(&id) || !p.here, "{} is nobody", p.name);
            continue;
        };
        lines.push(format!("player {}: {} commands done, {} answers", id.0, person.done, person.answers.len()));
    }
    // Liquids may spill when a tank shrinks, and what is being made by hand counts with the
    // recipes of today.
    let mut goods = w.factory().inside();
    let bags = w.players().all().flat_map(|(_, p)| p.bag.slots().iter().flatten());
    let bags = bags.map(|s| (s.item, u64::from(s.amount)));
    let parcels = w.parcels().values().flat_map(|p| &p.items).map(|(i, n)| (*i, u64::from(*n)));
    let teams = (0..w.map().starts()).map(ff_api::TeamId);
    let cellars: Vec<_> = teams.clone().flat_map(|team| w.cellars_of(team)).collect();
    let hidden = cellars.iter().flat_map(|(_, goods)| goods.iter()).map(|(i, n)| (*i, u64::from(*n)));
    for (i, n) in
        bags.chain(parcels).chain(hidden).chain(w.animals().inside()).chain(w.carts().inside()).chain(w.loot())
    {
        *goods.entry(i).or_default() += n;
    }
    let solid = goods.into_iter().filter(|(i, n)| *n > 0 && c.item(*i).unwrap().form == Form::Solid);
    lines.extend(solid.map(|(i, n)| format!("goods: {} {n}", item(c, i))));
    let mut kinds = BTreeMap::<&str, u32>::new();
    for (entity, built) in w.building().all() {
        *kinds.entry(kind(c, &built.shape)).or_default() += 1;
        if let Shape::Block { pos, turn, .. } = &built.shape {
            lines.push(format!("building {}: {}, turn {turn}", entity.0, at(*pos)));
        }
    }
    lines.extend(kinds.iter().map(|(kind, n)| format!("buildings: {n} {kind}")));
    for (floor, goods) in cellars {
        lines.push(format!("cellar under {}: {}", floor.0, amounts(c, goods.iter().map(|(i, n)| (*i, *n)))));
    }
    lines.extend(teams.flat_map(|team| w.wound_up(team)).map(|post| format!("wound up: {}", post.0)));
    for (keeper, lots) in &w.signs().lots {
        let lot = |((i, maker), n): (&(ItemId, TeamId), &u64)| format!("{} {n} of team {}", item(c, *i), maker.0);
        lines.push(format!("signs in {keeper:?}: {}", lots.iter().map(lot).collect::<Vec<_>>().join(", ")));
    }
    for s in &w.signs().sold {
        lines.push(format!("sold with a sign: {} {} of team {} by {}", item(c, s.item), s.amount, s.maker.0, s.by.0));
    }
    for (id, x) in w.spiders() {
        let how = if x.steered { "steered" } else { "alone" };
        lines.push(format!("spider {}: of player {}, {}, {} steps left, {how}", id.0, x.owner.0, at(x.pos), x.left));
    }
    for (id, p) in w.parcels() {
        let items = amounts(c, p.items.iter().map(|(i, n)| (*i, *n)));
        lines.push(format!("parcel {}: of team {}, {}, with {items}", id.0, p.team.0, at(p.pos)));
    }
    raids(game, &mut lines);
    fights(game, &mut lines);
    lines
}

/// The raid hour, the raids that run, and whose the goods are that are in no bag or store.
fn raids(game: &Game, lines: &mut Vec<String>) {
    let (w, c) = (&game.world, game.world.content());
    let (raids, raiders) = (w.raids(), w.raiders());
    lines.push(format!("raid hour ahead: {:?}", raids.next_hour()));
    for team in (0..w.map().starts()).map(ff_api::TeamId) {
        let (bound, raided) = (raids.is_bound(team), raids.is_raided(team));
        lines.push(format!("team {}: bound {bound}, raided {raided}", team.0));
    }
    for (id, m) in &raiders.matches {
        let (by, at) = (m.raiders.0, m.raided.0);
        lines.push(format!("raid {id}: team {by} raids team {at} as raid {}", m.raiding));
    }
    for (player, raid, team) in raids.visitors() {
        lines.push(format!("visitor {}: in raid {} at team {}", player.0, raid.0, team.0));
    }
    let goods = |all: &BTreeMap<ItemId, u64>| {
        let list: Vec<_> = all.iter().map(|(i, n)| format!("{} {n}", item(c, *i))).collect();
        list.join(", ")
    };
    lines.extend(raiders.sacks.iter().map(|(p, all)| format!("player {}: in the sack {}", p.0, goods(all))));
    lines.extend(raiders.brought.iter().map(|(p, all)| format!("player {}: brought home {}", p.0, goods(all))));
    lines.extend(raiders.returned.iter().map(|(t, all)| format!("team {}: gets back {}", t.0, goods(all))));
    for (wall, until) in &raiders.broken {
        lines.push(format!("wall {}: broken, waits until {until}", wall.0));
    }
    lines.extend(w.seen().map(|(p, tick)| format!("player {}: seen at tick {tick}", p.0)));
    lines.extend(w.played().map(|(t, ticks)| format!("team {}: played {ticks} ticks", t.0)));
    lines.extend(w.played_today().map(|t| format!("team {}: played today", t.0)));
}

/// Who fights whom, who is hurt or lies on the ground, and what those with a sword want.
fn fights(game: &Game, lines: &mut Vec<String>) {
    let fights = game.world.fights();
    lines.push(format!("fights: clock since step {}", fights.began()));
    for group in fights.groups() {
        for (id, f) in group.who.iter().zip(&group.fight.fighters) {
            let others: Vec<_> = group.who.iter().map(|p| p.0).collect();
            let how = format!("bare {}, alive {}, life {}", f.bare, f.alive, f.life);
            lines.push(format!("fighter {}: with {others:?}, team {}, {how}", id.0, f.team));
        }
    }
    for id in game.world.players().all().map(|(id, _)| id) {
        if let Some(h) = fights.hurt(id) {
            lines.push(format!("player {}: life {}, parts {:?}, hurt at step {}", id.0, h.life, h.parts, h.since));
        }
    }
    for id in game.world.players().all().map(|(id, _)| id) {
        if let Some(w) = fights.wounds(id) {
            let until = format!("dizzy until {}, numb until {}", w.dizzy, w.numb);
            lines.push(format!("player {}: bleeds {:?}, bones {:?}, {until}", id.0, w.bleeds, w.bones));
        }
    }
    lines.extend(fights.fallen().map(|(p, until)| format!("player {}: lies until step {until}", p.0)));
    for (id, w) in fights.wishes() {
        let hand = format!("yaw {}, pitch {}, turn {}, reach {}", w.yaw, w.pitch, w.turn, w.reach);
        let walks = format!("buttons {}, walks {} {}", w.buttons, w.right.get(), w.forward.get());
        lines.push(format!("player {}: wished at step {}, {hand}, {walks}", id.0, w.seen));
    }
}

fn kind<'a>(c: &'a Content, shape: &Shape) -> &'a str {
    match shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => &c.machine(*id).unwrap().id,
        Shape::Block { kind: BuildKind::Structure { id }, .. } => &c.structure(*id).unwrap().id,
        Shape::Block { kind: BuildKind::Junction { id } | BuildKind::Vehicle { id }, .. } => {
            &c.transport(*id).unwrap().id
        }
        Shape::Line { kind, .. } => &c.transport(*kind).unwrap().id,
    }
}

/// The rest. Other numbers in the content may change these: a recipe that no longer fits is
/// put aside, a tank that shrank spills, a speed that is no longer allowed comes down.
pub fn that_day(game: &Game) -> Vec<String> {
    let (w, c) = (&game.world, game.world.content());
    let mut lines = vec![];
    for team in (0..w.map().starts()).map(ff_api::TeamId) {
        // A private home has one team.
        let Some(t) = w.progress().team(team) else { continue };
        let who = format!("team {}", team.0);
        lines.push(format!("{who}: {} coins", t.coins()));
        for (unlock, missing) in t.begun(c) {
            lines.push(format!("{who}: {} still needs {}", c.unlock(unlock).unwrap().id, amounts(c, missing)));
        }
        let missing = t.delivery(c).into_iter().map(|(i, _, missing)| (i, missing));
        lines.push(format!("{who}: its stage still needs {}", amounts(c, missing)));
        let offers = w.progress().offers(c, team, w.tick()).unwrap().into_iter().map(|o| (o.item, o.left));
        lines.push(format!("{who}: can still buy today {}", amounts(c, offers)));
    }
    for (id, p) in w.players().all() {
        let bag = p.bag.slots().iter().flatten().map(|s| (s.item, s.amount));
        lines.push(format!("player {}: carries {}", id.0, amounts(c, bag)));
        for (recipe, times) in w.players().crafting(id) {
            lines.push(format!("player {}: makes {} {times} times", id.0, c.recipe(recipe).unwrap().id));
        }
    }
    lines.push(format!("in work by hand: {}", stacks(c, &w.players().items_in_work())));
    for (entity, built) in w.building().all() {
        let mut line = format!("building {}: {} of team {}", entity.0, kind(c, &built.shape), built.team.0);
        let _ = write!(line, " on site {}", built.site.0);
        match &built.shape {
            Shape::Block { .. } => machine(game, entity, &mut line),
            Shape::Line { from, to, .. } => {
                let ends = [from, to].map(|p| format!("{}/{}", p.entity.0, p.port));
                let _ = write!(line, " from {} to {}", ends[0], ends[1]);
                if let Some(belt) = w.factory().belt_view(entity) {
                    let _ = write!(line, ", {} ticks long, ", belt.travel);
                    line += &amounts(c, belt.items.iter().map(|(i, travelled, _)| (*i, *travelled)));
                }
            }
        }
        lines.push(line);
    }
    for (entity, m) in w.animals().all() {
        let id = &c.transport(m.kind).unwrap().id;
        let rider = m.rider.map(|p| p.0);
        lines.push(format!("vehicle {}: {id} of team {}, {}, rider {rider:?}", entity.0, m.team.0, at(m.pos)));
        let (g, inside) = (&m.gait, amounts(c, m.luggage.items()));
        lines.push(format!("vehicle {}: heading {}, speed {}, health {}", entity.0, g.heading, g.speed, m.health));
        lines.push(format!("vehicle {}: with {inside}", entity.0));
    }
    for (entity, r) in w.carts().routes() {
        for (s, road) in r.stops.iter().zip(&r.roads) {
            let only = s.only.map(|i| item(c, i));
            let head = format!("route {} of team {}: yard {}", entity.0, r.team.0, s.yard.0);
            lines.push(format!("{head}, load {}, only {only:?}, {} points", s.load, road.len()));
        }
    }
    for (entity, cart) in w.carts().all() {
        let place = format!("on route {} to stop {}, {:?}", cart.route.0, cart.stop, cart.phase);
        lines.push(format!("cart {}: {place}, with {}", entity.0, amounts(c, cart.luggage.items())));
    }
    let book = |i: ItemId, all: &[(&str, u64)]| {
        let some: Vec<_> = all.iter().filter(|(_, n)| *n > 0).map(|(what, n)| format!("{what} {n}")).collect();
        format!("{}: {}", item(c, i), some.join(", "))
    };
    for (i, b) in w.balance() {
        let came = [("gathered", b.gathered), ("made by hand", b.crafted), ("given back", b.refunded)];
        let went = [("used by hand", b.used), ("spent", b.spent), ("delivered", b.delivered), ("sold", b.sold)];
        lines.push(book(*i, &[&came[..], &[("bought", b.bought)], &went].concat()));
    }
    for (i, f) in w.factory().flows() {
        let came = [("extracted", f.extracted), ("made by machines", f.made), ("put in", f.put)];
        let went = [("used by machines", f.used), ("burnt", f.burnt), ("taken out", f.taken)];
        lines.push(book(*i, &[came, went].concat()));
    }
    lines
}

fn machine(game: &Game, entity: EntityId, line: &mut String) {
    let (w, c) = (&game.world, game.world.content());
    if let Some(shut) = w.building().shut(entity) {
        let _ = write!(line, ", shut {shut}");
    }
    let Some(v) = w.factory().view(c, entity) else { return };
    let recipe = v.recipe.map(|r| &c.recipe(r).unwrap().id);
    let _ = write!(line, ", on {}, recipe {recipe:?}, speed {}", v.on, v.speed);
    let _ = write!(line, ", tier {}, part missing {}, power {}", v.tier, v.part_missing, v.power_pct);
    for (port, filter) in &v.filters {
        let filter = match filter {
            Filter::Items { items } => items.iter().map(|i| item(c, *i)).collect::<Vec<_>>().join(" or "),
            Filter::Nothing {} => "no goods".into(),
            Filter::Anything {} => "all goods".into(),
            Filter::Unnamed {} => "the unnamed".into(),
            Filter::Overflow {} => "the overflow".into(),
            Filter::Share { parts } => format!("a share of {parts}"),
        };
        let _ = write!(line, ", exit {port} for {filter}");
    }
    let _ = write!(line, ", with {}", stacks(c, &v.inside));
}

/// After loading a save and saving it again.
pub fn hash(game: &Game) -> ff_base::StateHash {
    ff_save::hash_sections(&game.sections())
}
