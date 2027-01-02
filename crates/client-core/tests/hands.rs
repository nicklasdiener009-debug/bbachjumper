//! Building by looking and clicking, the land and what the team knows.

use ff_api::{BuildKind, EntityId, Ground, Refusal};
use ff_client_core::*;
use std::sync::Arc;

const FRAME: u64 = 16_667;

fn land() -> Client {
    Client::offline(Arc::new(content().unwrap()))
}

/// Looks from the eyes of the player at a place this far east, up and north, in millimetres.
fn look(c: &mut Client, east: f64, up: f64, north: f64) -> Sight {
    let [x, y, z] = c.me().feet;
    let eye = [x, y + 1700.0, z];
    c.look(eye, [east, up - 1700.0, north])
}

/// Looks down at the middle of something from the south.
fn look_at(c: &mut Client, entity: EntityId) -> Sight {
    let b = c.building().solid(entity).unwrap();
    let middle = |a: i32, b: i32| (f64::from(a) + f64::from(b)) / 2.0;
    let at = [middle(b.low.x, b.high.x), middle(b.low.y, b.high.y), middle(b.low.z, b.high.z)];
    let sight = c.look([at[0], at[1] + 3000.0, at[2] - 5000.0], [0.0, -3000.0, 5000.0]);
    assert_eq!(sight.hit.unwrap().entity, Some(entity));
    sight
}

fn machine(c: &Client, id: &str) -> Choice {
    Choice::Block(BuildKind::Machine { id: c.content().find_machine(id).unwrap() })
}

fn newest(c: &mut Client) -> Option<EntityId> {
    c.update(FRAME);
    let new = |n: Note| if let Note::Built { entity, .. } = n { Some(entity) } else { None };
    c.notes().into_iter().find_map(new)
}

fn place(c: &mut Client, id: &str, north: f64) -> EntityId {
    let choice = machine(c, id);
    assert!(c.hold(Some(choice)));
    let [x, y, z] = c.me().feet;
    let ghost = c.look([x, y + 9000.0, z + north], [0.0, -1.0, 0.0]).ghost.unwrap();
    assert_eq!((ghost.ready, &ghost.allowed), (true, &Ok(())));
    assert!(c.click() > 0 && c.click() == 0, "a look is good for one click");
    newest(c).unwrap()
}

#[test]
fn a_belt_by_two_clicks() {
    let mut c = land();
    let (a, b) = (place(&mut c, "chest", 6000.0), place(&mut c, "chest", 14_000.0));
    let belt = c.content().find_transport("belt_1").unwrap();
    assert!(c.hold(Some(c.choice_of(belt))));

    let ghost = look_at(&mut c, a).ghost.unwrap();
    assert!(matches!(&ghost.ghost, Ghost::Line { from: Some(s), .. } if s.port.entity == a));
    assert!(!ghost.ready);
    assert_eq!(c.click(), 0);
    // Halfway, over open land: nothing to build yet, but it has a price.
    let me = c.me().feet;
    let half = c.look([me[0] + 5000.0, me[1] + 3000.0, me[2] + 9000.0], [0.1, -1.0, 0.1]).ghost.unwrap();
    assert!(!half.ready && !half.cost.is_empty());
    let ghost = look_at(&mut c, b).ghost.unwrap();
    let Ghost::Line { points, from: Some(from), to: Some(to), .. } = &ghost.ghost else { panic!("{ghost:?}") };
    assert_eq!((from.port.entity, to.port.entity), (a, b));
    assert_eq!((ghost.ready, &ghost.allowed), (true, &Ok(())));
    let long: u64 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
    assert!(long > 3000 && !ghost.cost.is_empty());
    let number = c.click();
    let line = newest(&mut c).unwrap();
    assert!(number > 0 && matches!(c.building().get(line).unwrap().shape, Shape::Line { .. }));

    // Taking it away again.
    c.hold(Some(Choice::Remove));
    // The belt goes along, and shows it before the click.
    assert_eq!(look_at(&mut c, a).ghost.unwrap().ghost, Ghost::Mark { entities: vec![a, line], area: None });
    assert!(c.click() > 0);
    c.update(FRAME);
    assert!(c.building().get(a).is_none() && c.building().get(line).is_none());
    assert_eq!(look(&mut c, 0.0, 500.0, 6000.0).hit.unwrap().entity, None);
}

#[test]
fn a_ghost_says_why_not_and_what_it_costs() {
    let mut c = land();
    let choice = machine(&c, "chest");
    c.hold(Some(choice));
    let cost = c.content().machine(c.content().find_machine("chest").unwrap()).unwrap().build_cost.clone();
    let ghost = |c: &mut Client, north: f64| look(c, 0.0, 0.0, north).ghost.unwrap();
    assert_eq!((ghost(&mut c, 6000.0).allowed, ghost(&mut c, 6000.0).cost), (Ok(()), cost.clone()));
    let near = ghost(&mut c, 300.0);
    assert_eq!((near.allowed, near.cost), (Err(Refusal::Blocked {}), cost));

    c.rotate(-1);
    c.raise(3);
    c.fine_grid(true);
    let Ghost::Block { turn, places, .. } = ghost(&mut c, 6000.0).ghost else { panic!() };
    assert_eq!(turn, 3);
    assert!(places[0].y > c.land().height(places[0].x, places[0].z) + 1000);
    assert!(!c.back() && look(&mut c, 0.0, 0.0, 6000.0).ghost.is_none());

    // What can't be held, and looks that are none.
    let cart = c.content().transports.iter().position(|t| t.kind == ff_content::TransportKind::Cart).unwrap();
    let cart = c.choice_of(ff_content::TransportId(cart as u16));
    assert!(!c.hold(Some(cart)));
    for bad in [[0.0; 3], [f64::NAN, 0.0, 1.0], [f64::INFINITY, 0.0, 0.0]] {
        assert_eq!(c.look(c.me().feet, bad), Sight::default());
        assert_eq!(c.look(bad.map(|v| v * f64::INFINITY), [0.0, 0.0, 1.0]), Sight::default());
    }
    assert_eq!(c.click(), 0);
}

#[test]
fn a_ghost_that_collides_names_what_is_in_its_way() {
    let mut c = land();
    let chest = place(&mut c, "chest", 6000.0);
    let choice = machine(&c, "chest");
    assert!(c.hold(Some(choice)));
    let [x, y, z] = c.me().feet;
    // The land just beyond it: the new one would reach back into it.
    let ghost = c.look([x, y + 9000.0, z + 8400.0], [0.0, -1.0, 0.0]).ghost.unwrap();
    assert!(ghost.allowed.is_err(), "{ghost:?}");
    let Ghost::Block { kind, places, turn, size } = &ghost.ghost else { panic!("{ghost:?}") };
    assert_eq!(c.in_the_way(kind, places, *turn, *size), vec![chest]);
    // Well clear of it, nothing is.
    let ghost = c.look([x, y + 9000.0, z + 14_000.0], [0.0, -1.0, 0.0]).ghost.unwrap();
    let Ghost::Block { kind, places, turn, size } = &ghost.ghost else { panic!("{ghost:?}") };
    assert!(c.in_the_way(kind, places, *turn, *size).is_empty());
}

#[test]
fn ore_is_seen_where_it_lies() {
    let mut c = land();
    let (id, ore) = c.land().deposits().map(|(id, o)| (id, o.clone())).next().unwrap();
    let at = [ore.pos.x, ore.pos.y, ore.pos.z].map(f64::from);
    let sight = c.look([at[0], at[1] + 5000.0, at[2] - 5000.0], [0.0, -1.0, 1.0]);
    assert_eq!(sight.ore, Some(id));
    // All over the patch, not only its middle.
    assert_eq!(c.look([at[0], at[1] + 5000.0, at[2] - 15_000.0], [0.0, -1.0, 1.0]).ore, Some(id));
    assert_eq!(c.look([at[0], at[1] + 5000.0, at[2] - 25_000.0], [0.0, -1.0, 1.0]).ore, None);
}

#[test]
fn a_tree_is_chopped_where_it_stands() {
    let content = Arc::new(content().unwrap());
    let mut map = ff_terrain::Map::test_map(&content);
    let [x, _, z] = Client::offline(content.clone()).me().feet;
    map.plant("oak", x as i32, z as i32 + 4000);
    map.plant("boulder", x as i32 + 4000, z as i32);
    let log = content.find_item("oak_log").unwrap();
    let mut c = Client::offline_on(content, Arc::new(map));
    let sight = look(&mut c, 0.0, 1500.0, 4000.0);
    assert_eq!((sight.use_would, sight.gathers), (Use::Gather, Some(log)));
    let stone = c.content().find_item("limestone");
    assert_eq!(look(&mut c, 4000.0, 1500.0, 0.0).gathers, stone, "a rock gives stone");
    assert_eq!(look(&mut c, 0.0, 1500.0, -4000.0).gathers, None);
}

#[test]
fn a_bush_is_picked_where_it_grows() {
    let content = Arc::new(content().unwrap());
    let test = ff_terrain::Map::test_map(&content);
    let [x, _, z] = Client::offline(content.clone()).me().feet;
    let mut pack = ff_terrain::Pack::read(&test.to_pack()).unwrap();
    pack.land.plant("hazel", 0, 0, x as i32, z as i32 + 3000);
    let nuts = content.find_item("hazelnuts");
    let map = ff_terrain::Map::new(&content, pack).unwrap();
    let mut c = Client::offline_on(content, Arc::new(map));
    let sight = look(&mut c, 0.0, 200.0, 3000.0);
    assert_eq!((sight.use_would, sight.gathers), (Use::Gather, nuts));
    // At the height of the eyes, too, where most of its nuts hang.
    assert_eq!(look(&mut c, 0.0, 1700.0, 3000.0).gathers, nuts);
    assert_eq!(look(&mut c, 3000.0, 200.0, 0.0).gathers, None);
    let foot = c.land().land().on_ground(x as i32, z as i32 + 3000);
    assert!(c.is_bush(foot) && !c.is_bush(foot.plus(ff_base::Pos::new(500, 0, 0))));
}
