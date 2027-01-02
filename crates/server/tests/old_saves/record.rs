//! Plays the script and keeps the game as the next save.
//! `cargo test -p ff-server --test old_saves record -- --ignored`

use crate::keep::{self, Kept};
use crate::play::{play, Script, Things};
use crate::summary;
use ff_animals::carts::Phase;
use ff_api::{BuildKind, EntityId, Filter, PlayerId, TeamId};
use ff_building::Shape;
use ff_content::{Content, TransportKind};
use ff_protocol::Answer;
use ff_save::{Head, State};
use std::collections::BTreeSet;
use std::sync::Arc;

/// For git. A usual one has 20 kB, and as much again for the content.
const MOST_BYTES: usize = 200_000;

#[test]
#[ignore = "writes into tests/saves"]
fn record() {
    let files = keep::files_of_today();
    let (s, things) = play(|| Content::from_files(&files).unwrap());
    everything_is_there(&s, &things);
    // Allocate the next numbers in sequence, even with parallel tests.
    save(s, &files);
    save(crate::play::wagons(keep::today()), &files);
    record_guests();
    record_hidden();
    record_spiders();
    record_web();
    record_goals();
    record_keeps();
    record_portions();
    record_tools();
    record_tracks();
    record_private();
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_hidden() {
    save(crate::play::hidden(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_spiders() {
    save(crate::play::spiders(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_private() {
    save(crate::play::private(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_woods() {
    save(crate::play::woods(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_gear() {
    save(crate::play::gear(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_web() {
    save(crate::play::web(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_goals() {
    save(crate::play::goals(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_tools() {
    save(crate::play::tools(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_tracks() {
    save(crate::play::tracks(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_ground() {
    save(crate::play::ground(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_guests() {
    let open = keep::with_open_raids(keep::files_of_today());
    save(crate::play::guests(Content::from_files(&open).unwrap()), &open);
}

fn save(s: Script, files: &std::collections::BTreeMap<String, Vec<u8>>) {
    let number = keep::all().last().map_or(1, |k| k.number + 1);
    let content = Content::from_files(files).unwrap();

    // The power of a network that the next tick weighs anew is not saved, so its last number
    // is gone after loading. The summary is of the loaded game.
    let content = Arc::new(content);
    let loaded = keep::load(&content, s.game.sections()).unwrap();
    assert_eq!(summary::hash(&loaded), summary::hash(&s.game));
    let sections = s.game.sections();
    let head = Head::new(s.game.step(), 1, content.hash, &sections);
    let mut kept = Kept { number, bytes: ff_save::encode(&head, &sections), text: String::new(), content: vec![] };
    kept.text = summary::write(&kept, &head, &loaded);
    let content = keep::pack(files);
    let sum = kept.bytes.len() + content.len() + kept.text.len();
    assert!(sum < MOST_BYTES, "{sum} bytes are too many");
    for (end, bytes) in [("save", &kept.bytes[..]), ("content", &content), ("txt", kept.text.as_bytes())] {
        let mut file = std::fs::File::create_new(keep::path(number, end)).expect("no save is ever replaced");
        std::io::Write::write_all(&mut file, bytes).unwrap();
        println!("{number}.{end}: {} bytes", bytes.len());
    }
}

/// A kind of state that is missing here would never be tested.
fn everything_is_there(s: &Script, t: &Things) {
    let (w, c) = (&s.game.world, s.game.world.content().clone());
    let view = |entity: EntityId| w.factory().view(&c, entity).unwrap();
    assert_eq!(w.imbalance(), []);
    assert_eq!(w.trips().unwrap().to_open().count(), 1);
    assert!(w.epoch() > 1 && w.step().is_multiple_of(ff_base::STEPS_PER_TICK));

    // Machines.
    let states = [(t.broken, "PinBroken"), (t.slowed, "Slowed"), (t.full, "OutputFull"), (t.geared, "Runs")];
    for (entity, state) in states {
        assert_eq!(s.state(entity), state, "{entity:?}");
        assert!(view(entity).recipe.is_some());
    }
    let geared = view(t.geared);
    assert!(geared.speed != 100 && geared.tier == 1 && geared.key_part.is_some() && !geared.part_missing);
    let hearth = view(t.without_part);
    assert!(!hearth.on && hearth.tier == 1 && hearth.part_missing && !hearth.inside.is_empty());
    assert!(!view(t.touched).inside.is_empty(), "fodder in a mill whose shaft is gone");
    let litres: u32 = view(t.cistern).inside.iter().map(|s| s.amount).sum();
    assert!(litres > 0);

    // Lines and junctions.
    let filters: Vec<_> = view(t.sorter).filters.into_iter().map(|(_, f)| f).collect();
    let is = |good: fn(&Filter) -> bool| filters.iter().any(good);
    assert!(is(|f| matches!(f, Filter::Items { items } if items.len() > 1)));
    assert!(is(|f| matches!(f, Filter::Unnamed {})) && is(|f| matches!(f, Filter::Overflow {})));
    let kinds: BTreeSet<String> = w
        .building()
        .all()
        .filter_map(|(_, built)| match &built.shape {
            Shape::Line { kind, .. } => Some(*kind),
            Shape::Block { kind: BuildKind::Junction { id }, .. } => Some(*id),
            Shape::Block { .. } => None,
        })
        .map(|kind| format!("{:?}", c.transport(kind).unwrap().kind))
        .collect();
    use TransportKind::*;
    for kind in [Belt, Splitter, Merger, Sorter, Pipe, Shaft, Gearbox] {
        assert!(kinds.contains(&format!("{kind:?}")), "no {kind:?}");
    }
    let belts = w.building().all().filter_map(|(entity, _)| w.factory().belt_view(entity));
    assert!(belts.filter(|b| b.items.len() > 1).count() > 3, "goods on belts");
    let is_junction = |shape: &Shape| matches!(shape, Shape::Block { kind: BuildKind::Junction { .. }, .. });
    let mut junctions = w.building().all().filter(|(_, b)| is_junction(&b.shape));
    assert!(junctions.any(|(entity, _)| !view(entity).inside.is_empty()), "goods waiting at an exit");
    let shut: BTreeSet<_> = w.building().all().filter_map(|(entity, _)| w.building().shut(entity)).collect();
    assert_eq!(shut.len(), 2, "an open door and a shut one");

    // A chest at a place, taken from.
    assert!(w.cache_is_empty(w.map().blocks().spots[0].pos));
    // Old machines.
    let hunted = |team| w.hunt(TeamId(team)).is_some_and(|h| !h.under.is_empty() || !h.searched.is_empty());
    assert!(hunted(0), "somebody has searched an old machine");

    // Parcels.
    assert!(w.parcels().values().any(|p| p.items.values().any(|n| *n > 0)), "a parcel with goods");

    // Horses and carts.
    let kinds = w.animals().all().map(|(_, m)| (c.transport(m.kind).unwrap().kind, m));
    let kinds: Vec<_> = kinds.collect();
    let horse = kinds.iter().find(|(kind, _)| *kind == Mount).unwrap().1;
    assert!(horse.rider.is_some() && horse.gait.speed > 0 && horse.luggage.items().count() > 0);
    assert_eq!(w.animals().aboard().count(), 1, "somebody rides along");
    assert!(w.animals().is_calling(), "a horse is on its way to who called it");
    let cart = kinds.iter().find(|(kind, _)| *kind == HandCart).unwrap().1;
    assert!(cart.luggage.items().count() > 0);
    let (_, route) = w.carts().routes().next().unwrap();
    assert!(route.stops.iter().any(|s| s.only.is_some()) && route.roads.iter().any(|r| r.len() > 2));
    assert!(route.stops.iter().any(|s| s.wait.is_some()));
    let carts: Vec<_> = w.carts().all().map(|(_, cart)| cart).collect();
    assert!(carts.iter().any(|c| matches!(c.phase, Phase::Road { .. }) && c.luggage.items().count() > 0));
    assert!(carts.iter().any(|c| matches!(c.phase, Phase::Stop { .. })));

    // Players.
    let players: Vec<(PlayerId, _)> = w.players().all().collect();
    assert!(players.iter().any(|(id, _)| w.wakes_at(*id).is_some()), "somebody wakes beside a bedroll");
    assert!(players.iter().any(|(_, p)| p.put_away) && players.iter().any(|(_, p)| !p.here && !p.put_away));
    assert!(players.iter().any(|(id, _)| w.players().crafting(*id).count() > 1));
    assert!(players.iter().any(|(_, p)| p.input.forward != 0));
    let mut later = w.clone();
    (0..600).for_each(|_| later.advance());
    let gathered = |w: &ff_world::World| w.balance().values().map(|b| b.gathered).sum::<u64>();
    assert!(gathered(&later) > gathered(w), "somebody is gathering");
    let answers = players.iter().flat_map(|(_, p)| &s.game.person(&p.name).unwrap().answers);
    let refused: BTreeSet<bool> = answers.map(|a| matches!(a.answer, Answer::Refused { .. })).collect();
    assert_eq!(refused.len(), 2, "answers of both kinds");

    // A raid hour with a raid that runs.
    let raiders = w.raiders();
    assert!(!raiders.matches.is_empty() && w.raids().visitors().count() > 0);
    assert!(!raiders.sacks.is_empty() && !raiders.brought.is_empty() && !raiders.returned.is_empty());
    assert!(!raiders.broken.is_empty(), "a broken wall");
    assert!(w.raids().next_hour().is_some(), "an hour ahead");
    assert!(w.raid_report(TeamId(0)).is_some_and(|r| r.by.is_some()), "a report of the raid");
    assert!(w.seen().count() > 0 && w.played().count() > 0 && w.played_today().count() > 0);

    // A fight.
    let fights = w.fights();
    assert!(fights.groups().iter().any(|g| g.fight.fighters.iter().filter(|f| !f.bare).count() > 1));
    let full = |p: PlayerId| fights.hurt(p).is_none();
    assert!(players.iter().any(|(id, _)| !full(*id) && !fights.has_fallen(*id)), "somebody is hurt");
    assert!(players.iter().any(|(id, _)| fights.wounds(*id).is_some_and(|w| w.bleeding())), "somebody bleeds");
    assert!(fights.fallen().count() > 0 && fights.wishes().count() > 1);

    assert!(players.iter().any(|(id, _)| fights.gear(*id) != Default::default()), "somebody has chosen");
    assert!(!fights.arrows().is_empty(), "an arrow in the air");
    assert!(players.iter().any(|(id, _)| !w.pieces(*id).is_empty()), "somebody owns a piece of gear");
    assert!(!w.wild().is_quiet(), "game on the run");
    let skilled = |p: PlayerId| w.learner(p).is_some_and(|l| !l.skills.is_empty());
    assert!(players.iter().any(|(id, _)| skilled(*id)), "somebody has learned a skill");

    let ada = s.game.person("Ada").unwrap().player;
    let calling = w.calling(ada).unwrap();
    assert!(calling.side.is_some() && calling.works.len() == 2, "a master work in each of two guilds");
    assert!(w.factory().aid(t.helped).unwrap().speed > 0, "a hand lent to a machine");
    assert!(!w.factory().lines(t.geared).is_plain(), "a refined machine");

    // Teams.
    let teams = [0, 1].map(|t| w.progress().team(TeamId(t)).unwrap());
    assert_ne!(teams[0].stage(), teams[1].stage());
    for (n, team) in teams.iter().enumerate() {
        assert!(!team.begun(&c).is_empty() && team.delivery(&c).iter().any(|(_, all, missing)| missing < all));
        assert!(s.game.code(TeamId(n as u16)).is_some());
    }
    assert!(teams[0].coins() > 0);
    assert!(w.book(TeamId(0)).is_some_and(|b| b.terms.is_some()));

    // Every number of the books.
    let sum = |of: fn(&ff_world::Balance) -> u64| w.balance().values().map(of).sum::<u64>();
    let books = [sum(|b| b.gathered), sum(|b| b.crafted), sum(|b| b.used), sum(|b| b.spent), sum(|b| b.refunded)];
    let books = [&books[..], &[sum(|b| b.delivered), sum(|b| b.sold), sum(|b| b.bought)]].concat();
    assert!(books.iter().all(|n| *n > 0), "{books:?}");
    let flows: Vec<_> = w.factory().flows().values().collect();
    assert!(flows.iter().any(|f| f.extracted > 0) && flows.iter().any(|f| f.made > 0));
    assert!(flows.iter().any(|f| f.used > 0) && flows.iter().any(|f| f.burnt > 0));
    assert!(flows.iter().any(|f| f.put > 0) && flows.iter().any(|f| f.taken > 0));
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_keeps() {
    save(crate::play::keeps(keep::today()), &keep::files_of_today());
}

#[test]
#[ignore = "writes into tests/saves"]
fn record_portions() {
    save(crate::play::portions(keep::today()), &keep::files_of_today());
}
