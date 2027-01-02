//! What the areas of the simulation share: ids, commands, events, changes to sites.
//! Owner: simulation core. A change here is announced to every area.

mod aim;
mod calling;
mod command;
mod event;
mod gear;
mod ground;
mod site;
mod space;
mod trip;

pub use command::{
    crest_of, Axis, BuildKind, Command, Deeds, GearCode, Look, Marked, Piece, PlayerCommand, QuarterTurn, RaidSide,
    Refusal, ServerCommand, CRESTS, DEAL_ASKED, DEAL_OFF, DEAL_STRUCK, MARK_KINDS, MOST_DEALT, MOST_MARKS, OWN_MAKER,
};
/// The structure that holds a river back, see `PlayerCommand::Sluice`; its sluice is set in steps of so many
/// percent.
pub const MILL_DAM: &str = "mill_dam";
pub const SLUICE_STEP: u8 = 5;

pub use aim::Aim;
pub use calling::{Calling, GuildAct, Worked};
pub use event::{
    ApprenticeDoes, ApprenticeSign, Audience, DamSign, Event, Help, HoundSign, RaiseSign, SignedOn, SpiderEnd,
    VeinSign, APPRENTICE_STAND,
};
pub use ff_content::{Craft, Guild, Lines, Marks, Trade, Works};
pub use gear::*;
pub use ground::{GroundAct, Reading};
pub use site::{
    fits_label, Barter, Deposit, Filter, PortRef, RouteStop, Signal, SiteChange, Stack, LONGEST_WAIT, MOST_ARRANGED,
    MOST_INPUTS, MOST_LABEL, MOST_LIMITS, TILL_FULL,
};
pub use space::{BodySize, Box3, Ground, Solids};

/// How near to the middle of an ore patch or grove a player gathers from it: all over it.
pub const GATHER_REACH_MM: u64 = 14_000;
/// What is built this close to a tree or rock leans on it: when it goes, its stump stays there as dead support.
pub const LEANS_MM: i32 = 500;
pub use trip::{Arrival, Size, TripId};

/// No name of a player has more characters. One takes at most 4 bytes.
pub const LONGEST_NAME: usize = 24;
/// The clockwork guard of a base that has stepped off is told of as a player with this number plus that of its post.
pub const BASE_GUARDS: u32 = 3 << 30;
/// What the claw of the tool arm carries is named by this plus its player, when it is a fallen mate.
pub const CARRIED_MATES: u32 = 1 << 28;
/// What lies dropped on an expedition is numbered from here on.
pub const PILES: u32 = 1 << 31;
/// From here up to `BASE_GUARDS` are the strays: clockwork guards that walk the home world at night.
pub const STRAYS: u32 = 5 << 29;
/// A clockwork spider is told of as a body with this number plus its own. They end where the guards of an expedition begin.
pub const SPIDERS: u32 = 3 << 29;
/// Grass burns in squares of this size.
pub const BURN_MM: i32 = 8_000;
/// The side of a patch that carts wear into the ground, and how many depths of it are told apart.
pub const TRACK_MM: i32 = 2_000;
pub const TRACK_LEVELS: u8 = 4;
/// Who struck or came, when it was a wild beast: this plus its kind (1 a boar, 3 a wolf).
pub const BEASTS: u32 = 1 << 30;
/// So many kinds of game there are, see `ff_animals::wild::KINDS`. A message with one more is refused as a whole.
pub const GAME_KINDS: u8 = 10;

/// On an expedition wagons are numbered from here on, 16 apart. The numbers after a wagon's own are its crates.
pub const WAGONS: u32 = 1 << 20;
pub const MOST_WAGONS: u32 = 16;

/// The wagon that a crate is on. `None` for a chest of the land.
pub fn wagon_of(chest: EntityId) -> Option<EntityId> {
    let n = chest.0.checked_sub(WAGONS)?;
    (n / 16 < MOST_WAGONS && n % 16 > 0).then_some(EntityId(WAGONS + n / 16 * 16))
}

ff_base::id! {
    /// A player of this world. Given out by the world, never by a client. 0 is never given
    /// out: in the action log it stands for the server.
    PlayerId(u32);
    TeamId(u16);
    /// An ore place with the factory around it. Sites are computed apart from each other.
    SiteId(u16);
    /// Anything built: machine, belt, shaft, wall. Never used twice in a world.
    EntityId(u32);
    /// A place in the ground where something can be extracted.
    DepositId(u16);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_base::{Bad, Pos, Reader, Wire};
    use ff_content::*;
    use std::fmt::Debug;

    /// All of these, in this order, make exactly these bytes, and can be read back.
    fn golden<T: Wire + PartialEq + Debug>(cases: Vec<(T, &[u8])>) {
        for (value, bytes) in cases {
            assert_eq!(value.to_bytes(), bytes, "{value:?}");
            assert_eq!(T::from_bytes(bytes), Ok(value));
        }
    }

    /// The tags of an enum are 1 to `last` and nothing else, so a new one needs a case here.
    fn tags<T: Wire>(last: u8) {
        tags_with::<T>(last, &[]);
    }

    /// The same with more groups, first and last tag of each: areas have their own numbers.
    fn tags_with<T: Wire>(last: u8, more: &[(u8, u8)]) {
        for tag in 0..=u8::MAX {
            // What follows the tag may be wrong or missing, but only an unknown tag leaves
            // everything behind it.
            let bytes = [&[tag][..], &[0; 40]].concat();
            let mut r = Reader::new(&bytes);
            let known = T::get(&mut r).is_ok() || r.left() < 40;
            assert_eq!(
                known,
                (1..=last).contains(&tag) || more.iter().any(|(first, last)| (*first..=*last).contains(&tag)),
                "tag {tag}"
            );
        }
    }

    fn lines() -> Lines {
        Lines::default().with(0, 3).and_then(|l| l.with(2, 5)).unwrap()
    }

    fn craft() -> Craft {
        Craft { guild: Guild::Weavers {}, marks: Marks::default().with(1, 1).and_then(|m| m.with(2, 2)).unwrap() }
    }

    /// One of each player command, as bytes. These bytes are in every log ever written:
    /// a change here means a new version of the action log.
    #[test]
    fn golden_commands() {
        let port = |e, p| PortRef { entity: EntityId(e), port: p };
        let cases: Vec<(PlayerCommand, &[u8])> = vec![
            (
                PlayerCommand::Move {
                    right: Axis::new(-1),
                    forward: Axis::new(127),
                    turn: 300,
                    jump: true,
                    sprint: false,
                },
                &[1, 1, 254, 1, 172, 2, 1, 0],
            ),
            (
                PlayerCommand::Place {
                    kind: BuildKind::Machine { id: MachineId(3) },
                    pos: Pos::new(1, -1, 2),
                    turn: QuarterTurn::new(3),
                },
                &[2, 1, 3, 2, 1, 4, 3],
            ),
            (
                PlayerCommand::PlaceLine {
                    kind: TransportId(1),
                    from: port(5, 0),
                    to: port(6, 2),
                    via: vec![Pos::new(0, 0, 0)],
                },
                &[3, 1, 5, 0, 6, 2, 1, 0, 0, 0],
            ),
            (PlayerCommand::Remove { entity: EntityId(200) }, &[4, 200, 1]),
            (PlayerCommand::SetRecipe { entity: EntityId(1), recipe: Some(RecipeId(9)) }, &[5, 1, 1, 9]),
            (PlayerCommand::SetSwitch { entity: EntityId(1), on: false }, &[6, 1, 0]),
            (PlayerCommand::SetRank { entity: EntityId(1), rank: 2 }, &[49, 1, 2]),
            (PlayerCommand::Wire { from: EntityId(1), to: EntityId(2), on: true }, &[107, 1, 2, 1]),
            (PlayerCommand::SetSignal { entity: EntityId(1), signal: Signal::Neither {} }, &[108, 1, 7]),
            (PlayerCommand::Take { entity: EntityId(1), item: ItemId(2), amount: 3 }, &[7, 1, 2, 3]),
            (PlayerCommand::Put { entity: EntityId(1), item: ItemId(2), amount: 3 }, &[8, 1, 2, 3]),
            (PlayerCommand::Mine { deposit: DepositId(4) }, &[9, 4]),
            (PlayerCommand::Quench { fire: EntityId(5) }, &[85, 5]),
            (PlayerCommand::Coax { animal: 300 }, &[111, 172, 2]),
            (PlayerCommand::TurnHour { storm: true }, &[112, 1]),
            (PlayerCommand::DrinkWater {}, &[113]),
            (PlayerCommand::Sluice { dam: EntityId(5), held: 75 }, &[95, 5, 75]),
            (PlayerCommand::PickUpFind { at: Pos::new(1, -1, 2) }, &[109, 2, 1, 4]),
            (PlayerCommand::Raise { outline: EntityId(5) }, &[88, 5]),
            (PlayerCommand::Chop { at: Pos::new(1, 0, -1) }, &[83, 2, 0, 1]),
            (PlayerCommand::CraftByHand { recipe: RecipeId(4), times: 5 }, &[10, 4, 5]),
            (PlayerCommand::GiveForUnlock { unlock: UnlockId(7), item: ItemId(2), amount: 200 }, &[11, 7, 2, 200, 1]),
            (PlayerCommand::GiveForStage { item: ItemId(2), amount: 3 }, &[12, 2, 3]),
            (
                PlayerCommand::GiveForClock { clock: ClockId(4), bonus: 1, item: ItemId(2), amount: 3 },
                &[42, 4, 1, 2, 3],
            ),
            (PlayerCommand::KeepDrawing { clock: ClockId(4), unlock: UnlockId(7) }, &[43, 4, 7]),
            (PlayerCommand::Sell { market: EntityId(1), item: ItemId(2), amount: 3 }, &[13, 1, 2, 3]),
            (PlayerCommand::Buy { market: EntityId(1), item: ItemId(2), amount: 3 }, &[14, 1, 2, 3]),
            (PlayerCommand::StopCrafting {}, &[15]),
            (PlayerCommand::Arrange { entity: Some(EntityId(300)), order: vec![ItemId(2)] }, &[94, 1, 172, 2, 1, 2]),
            (PlayerCommand::SetSpeed { entity: EntityId(1), speed: 200 }, &[16, 1, 200, 1]),
            (PlayerCommand::ResetPin { entity: EntityId(200) }, &[17, 200, 1]),
            (
                PlayerCommand::SetStoreLimit { entity: EntityId(1), item: Some(ItemId(2)), most: Some(30) },
                &[123, 1, 1, 2, 1, 30],
            ),
            (PlayerCommand::SetStoreLabel { entity: EntityId(1), label: "ab".into() }, &[127, 1, 2, 97, 98]),
            (PlayerCommand::RemoveSpilling { entity: EntityId(1) }, &[128, 1]),
            (PlayerCommand::SetRecipeSpilling { entity: EntityId(1), recipe: None }, &[131, 1, 0]),
            (PlayerCommand::SetFilter { entity: EntityId(1), port: 2, filter: Filter::Overflow {} }, &[18, 1, 2, 5]),
            (
                PlayerCommand::SetFilter { entity: EntityId(1), port: 2, filter: Filter::Share { parts: 3 } },
                &[18, 1, 2, 6, 3],
            ),
            (PlayerCommand::UseHomingStone {}, &[19]),
            (PlayerCommand::Upgrade { entity: EntityId(200) }, &[35, 200, 1]),
            (PlayerCommand::Replace { entity: EntityId(5), kind: TransportId(6) }, &[41, 5, 6]),
            (PlayerCommand::Refit { entity: EntityId(5), kind: MachineId(6) }, &[45, 5, 6]),
            (PlayerCommand::AcceptOrder { market: EntityId(1), item: ItemId(2) }, &[52, 1, 2]),
            (PlayerCommand::DeliverOrder { market: EntityId(1), item: ItemId(2), amount: 3 }, &[53, 1, 2, 3]),
            (
                PlayerCommand::GiveForWork { market: EntityId(1), work: 2, item: ItemId(3), amount: 4 },
                &[122, 1, 2, 3, 4],
            ),
            (PlayerCommand::AskVillage { store: EntityId(1), item: Some(ItemId(2)) }, &[76, 1, 1, 2]),
            (PlayerCommand::SetSkill { skill: 12, on: true }, &[79, 12, 1]),
            (PlayerCommand::UseSkill {}, &[86]),
            (PlayerCommand::SignUp { hour: 300 }, &[20, 172, 2]),
            (PlayerCommand::CancelSignUp {}, &[21]),
            (PlayerCommand::WakeAt { bed: Some(EntityId(5)) }, &[84, 1, 5]),
            (PlayerCommand::Mark { x: 1, z: -1, kind: 2 }, &[47, 2, 1, 2]),
            (PlayerCommand::Unmark { mark: EntityId(5) }, &[48, 5]),
            (PlayerCommand::SetCrest { crest: 7 }, &[54, 7]),
            (PlayerCommand::Damage { structure: EntityId(5) }, &[22, 5]),
            (PlayerCommand::Steal { machine: EntityId(5) }, &[23, 5]),
            (PlayerCommand::DropPart {}, &[24]),
            (PlayerCommand::PickUpPart {}, &[25]),
            (PlayerCommand::PlacePart { machine: EntityId(5), item: ItemId(6) }, &[26, 5, 6]),
            (PlayerCommand::SetPart { machine: EntityId(5), slot: 1, item: Some(ItemId(6)) }, &[40, 5, 1, 1, 6]),
            (PlayerCommand::Cross { raid: 9 }, &[27, 9]),
            (PlayerCommand::Exit {}, &[28]),
            (PlayerCommand::BeatTool { structure: EntityId(5), item: ItemId(6) }, &[29, 5, 6]),
            (PlayerCommand::Repair { structure: EntityId(5) }, &[55, 5]),
            (PlayerCommand::Mount { entity: EntityId(200) }, &[30, 200, 1]),
            (PlayerCommand::Dismount {}, &[31]),
            (
                PlayerCommand::SetRoute {
                    route: Some(EntityId(7)),
                    stops: vec![
                        RouteStop {
                            yard: EntityId(5),
                            load: true,
                            only: Some(ItemId(2)),
                            via: vec![Pos::new(1, 0, -1)],
                            wait: Some(300),
                        },
                        RouteStop { yard: EntityId(6), load: false, only: None, via: vec![], wait: None },
                    ],
                },
                &[32, 1, 7, 2, 5, 1, 1, 2, 1, 2, 0, 1, 1, 172, 2, 6, 0, 0, 0, 0],
            ),
            (PlayerCommand::AssignCart { route: EntityId(7), kind: TransportId(3) }, &[33, 7, 3]),
            (
                PlayerCommand::Place {
                    kind: BuildKind::Vehicle { id: TransportId(3) },
                    pos: Pos::new(1, -1, 2),
                    turn: QuarterTurn::new(3),
                },
                &[2, 4, 3, 2, 1, 4, 3],
            ),
            (PlayerCommand::SetDoor { entity: EntityId(200), shut: true }, &[34, 200, 1, 1]),
            (PlayerCommand::Draw {}, &[36]),
            (PlayerCommand::Sheathe {}, &[37]),
            (PlayerCommand::Equip { gear: GearCode([1, 2, 3, 0, 0]) }, &[44, 1, 2, 3, 0]),
            (PlayerCommand::Mend { item: ItemId(4) }, &[62, 4]),
            (PlayerCommand::Forge { what: 1, parts: 9, work: [85, 128, 1, 2, 3, 4] }, &[80, 1, 9, 85, 128, 1, 2, 3, 4]),
            (
                PlayerCommand::Fight {
                    seen: 300,
                    yaw: -70_000,
                    pitch: 100,
                    turn: 300,
                    reach: -1,
                    buttons: 3,
                    right: Axis::new(-1),
                    forward: Axis::new(127),
                },
                &[38, 172, 2, 223, 197, 8, 200, 1, 172, 2, 1, 3, 1, 254, 1],
            ),
            (
                PlayerCommand::RemoveMany { entities: Marked::new(&[EntityId(200), EntityId(7)]).unwrap() },
                &[39, 2, 7, 200, 1],
            ),
            (
                PlayerCommand::OfferTrade {
                    yard: EntityId(7),
                    offer: Some(Barter {
                        give: Stack { item: ItemId(2), amount: 10 },
                        want: Stack { item: ItemId(3), amount: 200 },
                    }),
                },
                &[50, 7, 1, 2, 10, 3, 200, 1],
            ),
            (PlayerCommand::RobCart { cart: EntityId(7) }, &[51, 7]),
            (PlayerCommand::RobStore { store: EntityId(7) }, &[61, 7]),
            (PlayerCommand::DigCellar { floor: EntityId(7) }, &[93, 7]),
            (PlayerCommand::SteerSpider { on: true }, &[101, 1]),
            (PlayerCommand::TakeSpider { spider: PlayerId(300) }, &[102, 172, 2]),
            (PlayerCommand::SetLook { look: crate::Look::of([1, 1, 3, 0, 0, 0, 0, 0, 0]).unwrap() }, &[58, 1, 1, 3]),
            (PlayerCommand::CallHorse {}, &[77]),
            (PlayerCommand::Heel { hound: EntityId(300) }, &[100, 172, 2]),
            (
                PlayerCommand::Creep { right: Axis::new(-1), forward: Axis::new(127), turn: 300 },
                &[90, 1, 254, 1, 172, 2],
            ),
            (PlayerCommand::Gear { act: GearAct::Wind { act: WindAct::Begin { piece: 300 } } }, &[99, 3, 1, 172, 2]),
            (PlayerCommand::Muffle { machine: EntityId(300), on: true }, &[96, 172, 2, 1]),
            (PlayerCommand::Teach { stand: EntityId(300), on: true }, &[97, 172, 2, 1]),
            (PlayerCommand::Wind { stand: EntityId(300), spring: true }, &[98, 172, 2, 1]),
            (PlayerCommand::Pocket { item: ItemId(3), amount: 300, out: true }, &[81, 3, 172, 2, 1]),
            (PlayerCommand::DropItems { item: ItemId(3), amount: 300 }, &[82, 3, 172, 2]),
            (PlayerCommand::SplitStack { item: ItemId(3), stack: 300, amount: 2 }, &[103, 3, 172, 2, 2]),
            (PlayerCommand::ChooseTrades { first: Some(Trade::Porter {}), second: None }, &[56, 1, 1, 0]),
            (PlayerCommand::Eat { item: ItemId(300) }, &[57, 172, 2]),
            (PlayerCommand::Treat { item: ItemId(300), part: 6 }, &[60, 172, 2, 6]),
            (PlayerCommand::TreatMate { mate: PlayerId(5) }, &[92, 5]),
            (PlayerCommand::ChooseGuild { guild: Guild::Alchemists {} }, &[46, 5]),
            (PlayerCommand::Guild { act: GuildAct::Side { guild: Some(Guild::Wardens {}) } }, &[114, 1, 1, 10]),
            (
                PlayerCommand::Guild { act: GuildAct::Work { guild: Guild::Smiths {}, rank: 2, pick: 3 } },
                &[114, 2, 1, 2, 3],
            ),
            (PlayerCommand::Guild { act: GuildAct::LendHand { machine: EntityId(300) } }, &[114, 3, 172, 2]),
            (PlayerCommand::Refine { machine: EntityId(300), lines: lines() }, &[115, 172, 2, 131, 10]),
            (PlayerCommand::Ground { act: GroundAct::Seek { ore: Some(ItemId(3)) } }, &[116, 1, 1, 3]),
            (PlayerCommand::Ground { act: GroundAct::Listen {} }, &[116, 2]),
            (PlayerCommand::Aim { at: Some(Aim::Unlock { unlock: UnlockId(300) }) }, &[117, 1, 1, 172, 2]),
            (PlayerCommand::Aim { at: Some(Aim::Delivery { stage: StageId(2) }) }, &[117, 1, 2, 2]),
            (PlayerCommand::Aim { at: None }, &[117, 0]),
            (PlayerCommand::StopGathering {}, &[118]),
            (PlayerCommand::DealOffer { with: PlayerId(300), goods: [(ItemId(3), 4)].into() }, &[104, 172, 2, 1, 3, 4]),
            (PlayerCommand::DealAgree { with: PlayerId(5), seen: 300 }, &[105, 5, 172, 2]),
            (PlayerCommand::DealEnd { with: PlayerId(5) }, &[106, 5]),
            (PlayerCommand::GiveToCall { item: ItemId(2), amount: 300 }, &[119, 2, 172, 2]),
            (PlayerCommand::Grow {}, &[120]),
            (PlayerCommand::Crank { machine: EntityId(300), on: true }, &[126, 172, 2, 1]),
        ];
        golden(cases);
        tags::<GuildAct>(3);
        tags::<GroundAct>(2);
        tags::<Aim>(2);
        tags_with::<PlayerCommand>(
            18,
            &[
                (19, 58),
                (60, 62),
                (76, 77),
                (79, 86),
                (88, 90),
                (92, 109),
                (111, 120),
                (122, 123),
                (126, 128),
                (131, 131),
            ],
        );
        golden(vec![
            (
                Command::Player { player: PlayerId(300), command: PlayerCommand::Mine { deposit: DepositId(4) } },
                &[1, 172, 2, 9, 4],
            ),
            (Command::Server { command: ServerCommand::Started { epoch: 300 } }, &[2, 1, 172, 2]),
            (
                Command::Server { command: ServerCommand::Join { name: "Al".into(), team: TeamId(1) } },
                &[2, 2, 2, 65, 108, 1],
            ),
            (Command::Server { command: ServerCommand::Leave { player: PlayerId(200) } }, &[2, 3, 200, 1]),
        ]);
        tags::<Command>(2);
        let trip = TripId { home: 1, epoch: 2, counter: 3 };
        golden::<ServerCommand>(vec![
            (ServerCommand::Depart { player: PlayerId(1), home: 2, host: 3 }, &[20, 1, 2, 3]),
            (ServerCommand::TripOpened { trip }, &[21, 1, 2, 3]),
            (ServerCommand::TripEnded { trip, goods: [(ItemId(4), 5)].into() }, &[22, 1, 2, 3, 1, 4, 5]),
        ]);
        let group = vec![Arrival { trip, player: PlayerId(4), goods: [(ItemId(5), 6)].into() }];
        golden::<ServerCommand>(vec![
            (ServerCommand::OpenRound { size: Size::Duo {} }, &[23, 2]),
            (ServerCommand::Admit { group }, &[24, 1, 1, 2, 3, 4, 1, 5, 6]),
            (ServerCommand::TurnAway { trip }, &[25, 1, 2, 3]),
            (ServerCommand::Settled { trip }, &[26, 1, 2, 3]),
            (
                ServerCommand::VisitRaid { raid: 4, name: "Al".into(), trip, goods: [(ItemId(5), 6)].into() },
                &[30, 4, 2, 65, 108, 1, 2, 3, 1, 5, 6],
            ),
            (ServerCommand::VisitSettled { trip }, &[31, 1, 2, 3]),
            (
                ServerCommand::CarryPieces {
                    trip,
                    pieces: vec![Piece {
                        item: ItemId(4),
                        maker: OWN_MAKER,
                        left: 5,
                        parts: 9,
                        works: Works::default(),
                    }],
                },
                &[32, 1, 2, 3, 1, 4, 255, 255, 3, 133, 36],
            ),
            (ServerCommand::TeamWants { team: TeamId(1), kinds: vec![2, 8] }, &[34, 1, 2, 2, 8]),
            (
                ServerCommand::TeamAhead { team: TeamId(1), stage: StageId(2), makes: vec![ItemId(3)] },
                &[33, 1, 2, 1, 3],
            ),
            (
                ServerCommand::RaidedThere { trip, deeds: Deeds { attacked: true, fell: false, walls: 300 } },
                &[35, 1, 2, 3, 1, 0, 172, 2],
            ),
            (ServerCommand::NeverWent { trip }, &[36, 1, 2, 3]),
        ]);
        tags_with::<ServerCommand>(3, &[(10, 14), (20, 26), (30, 36)]);
        golden(vec![
            (BuildKind::Machine { id: MachineId(3) }, &[1, 3]),
            (BuildKind::Junction { id: TransportId(200) }, &[2, 200, 1]),
            (BuildKind::Structure { id: StructureId(5) }, &[3, 5]),
        ]);
        golden(vec![(BuildKind::Vehicle { id: TransportId(200) }, &[4, 200, 1])]);
        tags::<BuildKind>(4);
    }

    #[test]
    fn fifty_things_can_be_marked_and_none_twice() {
        let first = |n: u32| (1..=n).map(EntityId).collect::<Vec<_>>();
        let marked = Marked::new(&first(50)).unwrap();
        assert_eq!(Marked::from_bytes(&marked.to_bytes()), Ok(marked));
        assert_eq!((Marked::new(&first(51)), Marked::new(&[])), (None, None));
        assert_eq!(Marked::new(&[EntityId(3), EntityId(1), EntityId(3)]), None);
        let read = |all: &[u32]| Marked::from_bytes(&all.to_vec().to_bytes());
        assert!(read(&[1, 2]).is_ok());
        let many: Vec<u32> = (1..=51).collect();
        for bad in [&[][..], &[1, 1], &[2, 1], &many] {
            assert_eq!(read(bad), Err(Bad::Value), "{bad:?}");
        }
    }

    #[test]
    fn values_out_of_range_are_refused() {
        let step = |right: u8, forward: u8| PlayerCommand::from_bytes(&[1, right, 1, forward, 1, 0, 0, 0]);
        // 253 1 is -127, 254 1 is 127, 255 1 is -128.
        assert!(step(253, 254).is_ok());
        assert_eq!((step(255, 254), step(253, 255)), (Err(Bad::Value), Err(Bad::Value)));
        assert_eq!((Axis::new(i8::MIN).get(), Axis::new(-127).get(), Axis::new(127).get()), (-127, -127, 127));
        let place = |turn| PlayerCommand::from_bytes(&[2, 1, 3, 2, 1, 4, turn]);
        assert!((0..4).all(|turn| place(turn).is_ok()));
        assert!((4..128).all(|turn| place(turn) == Err(Bad::Value)));
        assert_eq!(
            place(1),
            Ok(PlayerCommand::Place {
                kind: BuildKind::Machine { id: MachineId(3) },
                pos: Pos::new(1, -1, 2),
                turn: QuarterTurn::new(5),
            })
        );
    }

    #[test]
    fn golden_refusals() {
        use Refusal::*;
        let all = [
            NoSuchThing {},
            TooFar {},
            NotYours {},
            NotUnlocked {},
            NotEnoughItems {},
            NoRoom {},
            Blocked {},
            PortTaken {},
            WrongPort {},
            TooLong {},
            TooSteep {},
            AcrossSites {},
            NotPossibleHere {},
            Busy {},
            NotInGame {},
            Invalid {},
            TooManySites {},
        ];
        for (tag, refusal) in (1..).zip(all) {
            golden(vec![(refusal, &[tag])]);
        }
        golden(vec![(OnlySmall {}, &[18])]);
        golden(vec![(NoRoomToGrow { clear: None }, &[20, 0]), (NotWhileRiding {}, &[21])]);
        golden(vec![(NotWhileHauling {}, &[22]), (NotWhileFighting {}, &[23]), (AlreadySmall {}, &[24])]);
        // 19 is kept for what hides workshops.
        golden(vec![(WouldSpill {}, &[25])]);
        tags_with::<Refusal>(18, &[(20, 25)]);
    }

    #[test]
    fn golden_events() {
        let (entity, site, by) = (EntityId(300), SiteId(2), PlayerId(4));
        let (who, pos) = (PlayerId(5), Pos::new(1, -1, 2));
        golden(vec![
            (Event::Joined { player: by, name: "Al".into(), team: TeamId(1) }, &[1, 4, 2, 65, 108, 1]),
            (Event::Left { player: by }, &[2, 4]),
            (Event::Placed { entity, site, by }, &[3, 172, 2, 2, 4]),
            (Event::Removed { entity, site, by }, &[4, 172, 2, 2, 4]),
            (Event::GotItems { item: ItemId(5), amount: 200 }, &[5, 5, 200, 1]),
            (Event::Crafted { item: ItemId(5), amount: 200 }, &[6, 5, 200, 1]),
            (Event::Unlocked { unlock: UnlockId(7) }, &[7, 7]),
            (Event::StageReached { stage: StageId(2) }, &[8, 2]),
            (Event::Finished {}, &[9]),
            (Event::DoorMoved { entity, shut: true, by }, &[10, 172, 2, 1, 4]),
            (Event::HorseDown { entity, thrown: Some(by) }, &[40, 172, 2, 1, 4]),
            (Event::HorseUp { entity }, &[41, 172, 2]),
            (Event::Foaled { entity }, &[106, 172, 2]),
            (Event::RouteSet { route: entity, by }, &[42, 172, 2, 4]),
            (Event::RouteGone { route: entity, by }, &[43, 172, 2, 4]),
            (Event::WallStands { structure: entity }, &[44, 172, 2]),
            (Event::InSack { item: ItemId(3), amount: 4, room: 300 }, &[45, 3, 4, 172, 2]),
            (Event::FloorTried { floor: entity, hollow: true }, &[113, 172, 2, 1]),
            (Event::GuardRises { post: entity }, &[114, 172, 2]),
            (Event::SignSeen { item: ItemId(3), amount: 4, on: SignedOn::Thing { entity } }, &[120, 3, 4, 1, 172, 2]),
            (Event::SignSeen { item: ItemId(3), amount: 1, on: SignedOn::Worn { player: by } }, &[120, 3, 1, 3, 4]),
            (Event::SignBack { item: ItemId(3), amount: 4 }, &[121, 3, 4]),
            (Event::SignSold { item: ItemId(3), amount: 4, by }, &[124, 3, 4, 4]),
            (
                Event::SpiderStopped {
                    spider: PlayerId(1),
                    team: TeamId(2),
                    pos: Pos::new(1, -1, 0),
                    why: SpiderEnd::Caught { by: PlayerId(3) },
                },
                &[122, 1, 2, 2, 1, 0, 1, 3],
            ),
            (
                Event::SpiderApart { by: PlayerId(3), team: TeamId(2), learned: Some(ff_content::UnlockId(4)) },
                &[123, 3, 2, 1, 4],
            ),
            (Event::Struck { by, who, part: 6, damage: 300, pos }, &[50, 4, 5, 6, 172, 2, 2, 1, 4]),
            (Event::Blocked { by, who, parry: true, pos }, &[51, 4, 5, 1, 2, 1, 4]),
            (Event::Clashed { by, pos }, &[52, 4, 2, 1, 4]),
            (Event::Fell { who, by }, &[53, 5, 4]),
            (Event::GotUp { who }, &[54, 5]),
            (Event::NewBreath { who, life: 300 }, &[55, 5, 172, 2]),
            (Event::CartRobbed { cart: EntityId(7), pos }, &[73, 7, 2, 1, 4]),
            (Event::TripOver { out: true }, &[74, 1]),
            (
                Event::Raised { entity, pos: Pos::new(1, -1, 2), sign: RaiseSign::Hammered { left: 2 } },
                &[108, 172, 2, 2, 1, 4, 3, 2],
            ),
            (
                Event::BroughtHome { goods: vec![(ItemId(5), 200)], learnt: vec![UnlockId(7)], places: 4 },
                &[102, 1, 5, 200, 1, 1, 7, 4],
            ),
            (
                Event::Hound { entity, sign: HoundSign::Took { item: ItemId(5), amount: 200 } },
                &[119, 172, 2, 2, 5, 200, 1],
            ),
            (Event::Deal { with: by, sign: crate::DEAL_STRUCK }, &[129, 4, 1]),
            (Event::WagonsSetOut {}, &[105]),
            (
                Event::WhileAway { minutes: 4, made: vec![(ItemId(5), 6)], lost: vec![], walls: 2, pins: 1 },
                &[126, 4, 1, 5, 6, 0, 2, 1],
            ),
            (
                Event::Contest { item: ItemId(3), bar: 9, left_s: 60, teams: vec![(TeamId(1), 5, 2)] },
                &[127, 3, 9, 60, 1, 1, 5, 2],
            ),
            (Event::ContestWon { team: TeamId(3), item: ItemId(3), prize: Some(UnlockId(7)) }, &[128, 3, 3, 1, 7]),
            (Event::FloodRises { part: 1, seconds: 60 }, &[109, 1, 60]),
            (Event::Vein { entity, sign: VeinSign::Rings { metres: 7 } }, &[104, 172, 2, 5, 7]),
            (Event::Dam { dam: entity, owner: TeamId(3), sign: DamSign::Drier { lost: 30 } }, &[115, 172, 2, 3, 4, 30]),
            (
                Event::Apprentice { stand: entity, sign: ApprenticeSign::Learned { legs: 300 } },
                &[117, 172, 2, 1, 172, 2],
            ),
            (Event::Danger { level: 2, hunted: true }, &[87, 2, 1]),
            (Event::Ranked { branch: 1, rank: 2 }, &[101, 1, 2]),
            (
                Event::SkillUsed { by: PlayerId(1), skill: 2, pos: Pos::new(1, 0, -1), rest: 3 },
                &[107, 1, 2, 2, 0, 1, 3],
            ),
            (
                Event::Gear {
                    by,
                    pos: Pos::new(1, 0, -1),
                    sign: GearSign::Keep { sign: KeepSign::PlateLost { part: 1, plate: 2 } },
                },
                &[118, 4, 2, 0, 1, 2, 1, 1, 2],
            ),
            (Event::Heard { level: 2, metres: 600 }, &[116, 2, 216, 4]),
            (Event::Felled { by, pos: Pos::new(1, 0, -1), turn: 64 }, &[103, 4, 2, 0, 1, 64]),
            (
                Event::Falls { pos: Pos::new(1, 0, -1), to: Pos::new(2, 0, 1), rocks: true, seconds: 20 },
                &[130, 2, 0, 1, 4, 0, 2, 1, 20],
            ),
            (Event::FindForetold { kind: 1, pos: Pos::new(1, -1, 2) }, &[64, 1, 2, 1, 4]),
            (Event::FindFell { kind: 1, pos: Pos::new(1, -1, 2) }, &[65, 1, 2, 1, 4]),
            (Event::FindOpened { kind: 1, pos: Pos::new(1, -1, 2), team: TeamId(3) }, &[66, 1, 2, 1, 4, 3]),
            (Event::FindGone { kind: 1 }, &[67, 1]),
            (Event::OrderNews { item: ItemId(3), news: 2 }, &[75, 3, 2]),
            (Event::GuildChosen { player: who, guild: Guild::Smiths {} }, &[63, 5, 1]),
            (
                Event::WorkMade { player: who, guild: Guild::Masons {}, rank: 1, pick: 2, new: true },
                &[136, 5, 7, 1, 2, 1],
            ),
            (Event::HandLent { by: who, entity: EntityId(300), percent: 30, seconds: 45 }, &[137, 5, 172, 2, 30, 45]),
            (Event::SideChosen { player: who, guild: Some(ff_content::Guild::Masons {}) }, &[138, 5, 1, 7]),
            (
                Event::Listened {
                    player: who,
                    reading: Reading {
                        ore: Some(ItemId(3)),
                        x: 1,
                        z: -1,
                        near_mm: 5,
                        far_mm: 300,
                        quarter: 2,
                        deep: true,
                    },
                },
                &[139, 5, 1, 3, 2, 1, 5, 172, 2, 2, 1],
            ),
            (
                Event::VeinFound { player: who, ore: ItemId(3), first: true, by_rod: false, lode: false },
                &[140, 5, 3, 1, 0, 0],
            ),
            (Event::SkillGrew { skill: 12, grade: 2 }, &[141, 12, 2]),
            (Event::AimSet { player: by, at: Some(Aim::Delivery { stage: StageId(2) }) }, &[142, 4, 1, 2, 2]),
            (Event::AimSet { player: by, at: None }, &[142, 4, 0]),
            (Event::AimSet { player: who, at: Some(Aim::Unlock { unlock: UnlockId(300) }) }, &[142, 5, 1, 1, 172, 2]),
            (Event::Treating { item: ItemId(3), part: 6, until: 300 }, &[84, 3, 6, 172, 2]),
            (Event::Treated { item: ItemId(3), part: 6 }, &[85, 3, 6]),
            (
                Event::TreatingMate { by, mate: who, item: ItemId(3), part: 6, until: 300, worked: false },
                &[112, 4, 5, 3, 6, 172, 2, 0],
            ),
            (
                Event::Raised { entity, pos, sign: RaiseSign::Heaved { left: 2, help: Help::Mate {} } },
                &[108, 172, 2, 2, 1, 4, 5, 2, 4],
            ),
            (Event::CallForetold { kind: 1, pos: Pos::new(1, -1, 2) }, &[80, 1, 2, 1, 4]),
            (Event::CallBegan { kind: 1, pos: Pos::new(1, -1, 2) }, &[81, 1, 2, 1, 4]),
            (Event::CallAnswered { kind: 1, team: TeamId(3) }, &[82, 1, 3]),
            (Event::CallOver { kind: 1 }, &[83, 1]),
            (Event::HourTurned { by: TeamId(3), storm: true, seconds: 120 }, &[133, 3, 1, 120]),
            (Event::Served { item: ItemId(300) }, &[134, 172, 2]),
            (Event::Needy { drink: true, empty: false }, &[135, 1, 0]),
        ]);
        let more = [(20, 31), (40, 45), (50, 55), (59, 87), (101, 109), (112, 124), (126, 142)];
        tags_with::<Event>(10, &more);
        tags::<VeinSign>(11);
        tags::<DamSign>(4);
        tags::<RaiseSign>(5);
        tags::<Help>(5);
        tags::<HoundSign>(4);
        tags::<SignedOn>(3);
        golden(vec![
            (Audience::Player { player: by }, &[1, 4]),
            (Audience::Team { team: TeamId(200) }, &[2, 200, 1]),
            (Audience::Place { pos: Pos::new(1, -1, 64) }, &[3, 2, 1, 128, 1]),
            (Audience::World {}, &[4]),
        ]);
        tags::<Audience>(4);
    }

    #[test]
    fn golden_site_changes() {
        let port = |e, p| PortRef { entity: EntityId(e), port: p };
        let entity = EntityId(300);
        let deposit = Some(Deposit { item: ItemId(5), purity_pct: 150 });
        golden(vec![
            (
                SiteChange::AddMachine { entity, kind: MachineId(3), deposit, team: TeamId(0) },
                &[1, 172, 2, 3, 1, 5, 150, 1, 0],
            ),
            (
                SiteChange::AddMachine { entity, kind: MachineId(3), deposit: None, team: TeamId(0) },
                &[1, 172, 2, 3, 0, 0],
            ),
            (SiteChange::AddJunction { entity, kind: TransportId(4), team: TeamId(0) }, &[2, 172, 2, 4, 0]),
            (
                SiteChange::AddBelt {
                    entity,
                    kind: TransportId(4),
                    from: port(5, 1),
                    to: port(6, 0),
                    travel: 200,
                    gap: 9,
                },
                &[3, 172, 2, 4, 5, 1, 6, 0, 200, 1, 9],
            ),
            (
                SiteChange::AddShaft { entity, kind: TransportId(4), a: port(5, 1), b: port(6, 0) },
                &[4, 172, 2, 4, 5, 1, 6, 0],
            ),
            (SiteChange::Remove { entity }, &[5, 172, 2]),
            (SiteChange::SetRecipe { entity, recipe: Some(RecipeId(9)) }, &[6, 172, 2, 1, 9]),
            (SiteChange::SetRecipe { entity, recipe: None }, &[6, 172, 2, 0]),
            (SiteChange::SetSwitch { entity, on: true }, &[7, 172, 2, 1]),
            (SiteChange::SetRank { entity, rank: 2 }, &[22, 172, 2, 2]),
            (SiteChange::Wire { from: EntityId(1), to: entity, on: false }, &[33, 1, 172, 2, 0]),
            (
                SiteChange::SetSignal { entity, signal: Signal::Carries { item: Some(ItemId(2)) } },
                &[34, 172, 2, 3, 1, 2],
            ),
            (SiteChange::Take { entity, item: ItemId(2), amount: 3 }, &[8, 172, 2, 2, 3]),
            (SiteChange::Put { entity, item: ItemId(2), amount: 3 }, &[9, 172, 2, 2, 3]),
            (SiteChange::Beside { entity, others: vec![EntityId(1), EntityId(2)] }, &[29, 172, 2, 2, 1, 2]),
            (SiteChange::Arrange { entity, order: vec![ItemId(2)] }, &[30, 172, 2, 1, 2]),
            (SiteChange::Muffle { entity, on: true }, &[32, 172, 2, 1]),
            (SiteChange::Pour { entity, item: ItemId(2), litres: 3, out: true }, &[28, 172, 2, 2, 3, 1]),
            (
                SiteChange::AddPipe {
                    entity,
                    kind: TransportId(4),
                    from: port(5, 1),
                    to: port(6, 0),
                    heights: (-1, 300),
                },
                &[10, 172, 2, 4, 5, 1, 6, 0, 1, 216, 4],
            ),
            (SiteChange::SetSpeed { entity, speed: 250 }, &[11, 172, 2, 250, 1]),
            (SiteChange::ResetPin { entity }, &[12, 172, 2]),
            (SiteChange::SetStoreLimit { entity, item: None, most: Some(0) }, &[39, 172, 2, 0, 1, 0]),
            (SiteChange::SetStoreLabel { entity, label: "ab".into() }, &[40, 172, 2, 2, 97, 98]),
            (SiteChange::Drain { entity, going: vec![entity] }, &[41, 172, 2, 1, 172, 2]),
            (SiteChange::BreakPin { entity }, &[35, 172, 2]),
            (SiteChange::Online { team: TeamId(3), online: true }, &[13, 3, 1]),
            (
                SiteChange::SetFilter {
                    entity,
                    port: 1,
                    filter: Filter::Items { items: [ItemId(7), ItemId(2)].into() },
                },
                &[14, 172, 2, 1, 3, 2, 2, 7],
            ),
            (SiteChange::Upgrade { entity }, &[15, 172, 2]),
            (
                SiteChange::Relay { entity, new: EntityId(4), kind: TransportId(5), travel: 6, gap: 2 },
                &[18, 172, 2, 4, 5, 6, 2],
            ),
            (SiteChange::KeyPart { entity, inside: true }, &[16, 172, 2, 1]),
            (SiteChange::SetPart { entity, slot: 0, item: None }, &[17, 172, 2, 0, 0]),
            (SiteChange::Refit { entity, kind: MachineId(5) }, &[19, 172, 2, 5]),
            (
                SiteChange::Craft { entity, craft: Some(craft()), maker: Some(PlayerId(5)) },
                &[20, 172, 2, 1, 2, 9, 1, 5],
            ),
            (SiteChange::Learnt { maker: PlayerId(5), craft: craft() }, &[36, 5, 2, 9]),
            (SiteChange::Refine { entity, lines: lines() }, &[37, 172, 2, 131, 10]),
            (SiteChange::Aid { entity, speed: 10, force: 0 }, &[23, 172, 2, 10, 0]),
            (SiteChange::Flow { entity, percent: 145 }, &[31, 172, 2, 145, 1]),
            (
                SiteChange::Split {
                    entity,
                    junction: EntityId(4),
                    kind: TransportId(5),
                    inlet: 0,
                    outlet: 1,
                    first: EntityId(6),
                    second: EntityId(7),
                    travel_first: 8,
                    travel_second: 9,
                },
                &[21, 172, 2, 4, 5, 0, 1, 6, 7, 8, 9],
            ),
        ]);
        tags_with::<SiteChange>(23, &[(28, 37), (39, 41)]);
        tags::<Filter>(6);
        tags::<Signal>(7);
    }

    /// What the server says about raids, and for what clients hear of them.
    #[test]
    fn golden_raids() {
        let (raid, team, raiders) = (9, TeamId(1), 4);
        let commands: Vec<(ServerCommand, &[u8])> = vec![
            (ServerCommand::HourAhead { hour: 7, in_ticks: 300 }, &[10, 7, 172, 2]),
            (
                ServerCommand::RaidOpens { raid, hour: 7, team, side: RaidSide::Raided {}, raiders },
                &[11, 9, 7, 1, 2, 4],
            ),
            (ServerCommand::NoRaid { team, hour: 7 }, &[12, 1, 7]),
            (ServerCommand::RaidCloses { raid, called_off: true }, &[13, 9, 1]),
            (ServerCommand::MatchHere { hour: 7 }, &[14, 7]),
        ];
        for (command, bytes) in commands {
            assert_eq!(command.to_bytes(), bytes, "{command:?}");
            assert_eq!(ServerCommand::from_bytes(bytes), Ok(command));
        }
        let (machine, structure, item) = (EntityId(5), EntityId(5), ItemId(6));
        let events: Vec<(Event, &[u8])> = vec![
            (Event::SignedUp { hour: 7, agreed: 1, needed: 2 }, &[20, 7, 1, 2]),
            (Event::SignUpClosed { hour: 7, enough: true }, &[21, 7, 1]),
            (Event::NoRaid { hour: 7 }, &[22, 7]),
            (Event::RaidStarted { raid, side: RaidSide::Raiding {} }, &[23, 9, 1]),
            (Event::RaidEnded { raid, counted: true }, &[24, 9, 1]),
            (Event::WallAttacked { structure }, &[25, 5]),
            (Event::WallBroken { structure }, &[26, 5]),
            (Event::PartStolen { machine, item }, &[27, 5, 6]),
            (Event::PartDropped { pos: Pos::new(1, -1, 2) }, &[28, 2, 1, 4]),
            (Event::PartBack { machine }, &[29, 5]),
            (Event::PartLost { machine, item }, &[30, 5, 6]),
            (Event::AlarmRang { tool: structure, site: Some(SiteId(4)), raiders: Some(3) }, &[31, 5, 1, 4, 1, 3]),
            (Event::AlarmRang { tool: structure, site: None, raiders: None }, &[31, 5, 0, 0]),
            (Event::ToolBeaten { tool: structure }, &[59, 5]),
            (Event::WasFalse { machine }, &[60, 5]),
            (Event::WasReal { machine }, &[61, 5]),
            (Event::ClockChanged { clock: ClockId(4) }, &[62, 4]),
            (Event::HomingBegun { ticks: 200 }, &[68, 200, 1]),
            (Event::HomingBroken {}, &[69]),
            (Event::CameHome {}, &[70]),
        ];
        for (event, bytes) in events {
            assert_eq!(event.to_bytes(), bytes, "{event:?}");
            assert_eq!(Event::from_bytes(bytes), Ok(event));
        }
    }

    #[test]
    fn a_look_holds_every_choice() {
        use crate::Look;
        for (place, many) in Look::CHOICES.into_iter().enumerate() {
            for n in 0..many {
                let mut choices = Look::CHOICES.map(|of| of - 1);
                choices[place] = n;
                let look = Look::of(choices).unwrap();
                assert_eq!((look.choices(), Look::from_packed(look.packed())), (choices, Some(look)));
            }
            let mut wrong = [0; 9];
            wrong[place] = many;
            assert_eq!(Look::of(wrong), None);
        }
        // The same number is in unreal/Source/FFPeople/Private/FFLook.h.
        assert_eq!(Look::of([4, 1, 2, 3, 2, 4, 1, 3, 0]).unwrap().packed(), 2_243_868);
        assert_eq!(Look::of([4, 1, 2, 3, 2, 4, 1, 3, 2]).unwrap().packed(), 2_243_996);
        // What was chosen before there were faces stays the same.
        assert_eq!(Look::from_bytes([2, 1, 5]).unwrap().choices(), [2, 1, 5, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn boxes() {
        let a = Box3::standing(Pos::new(0, 0, 0), Pos::new(1001, 10, 3000), 1);
        assert_eq!((a.low, a.high), (Pos::new(-1500, 0, -500), Pos::new(1500, 10, 501)));
        let beside = Box3::standing(Pos::new(3000, 0, 0), Pos::new(3000, 10, 10), 0);
        assert!(!a.overlaps(&beside) && a.overlaps(&a));
        assert_eq!((a.distance(Pos::new(0, 5, 0)), a.distance(Pos::new(1504, 13, 0))), (0, 5));
        // A client can ask for any place.
        for edge in [i32::MIN, i32::MAX].map(|n| Pos::new(n, n, n)) {
            let far = Box3::standing(edge, Pos::new(i32::MAX, i32::MAX, i32::MAX), 1);
            assert!(far.low <= far.high && far.distance(edge) == 0 && !far.overlaps(&a));
        }
    }
}
