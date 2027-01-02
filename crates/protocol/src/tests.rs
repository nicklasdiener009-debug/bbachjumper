use super::*;
use crate::{TallSeen, TeamShare};
use ff_api::*;
use ff_base::{Bad, Pos, Rng, StateHash, Wire};
use ff_content::*;

fn step(number: u32) -> Move {
    Move { number, right: -1, forward: 127, turn: 300, jump: true, sprint: false, crouch: false, look_up: 0 }
}

fn swing(number: u32) -> Swing {
    Swing { number, seen: 300, yaw: -1, pitch: 1, turn: 300, reach: -1, buttons: 5, right: -1, forward: 127 }
}

/// One of each, as bytes. A change here means a new `PROTOCOL`.
fn client_messages() -> Vec<(ClientMessage, Channel, Vec<u8>)> {
    use Channel::*;
    use ClientMessage::*;
    vec![
        (
            Hello {
                name: "Al".into(),
                team: TeamId(3),
                token: Token("xyz".into()),
                run: 300,
                code: JoinCode::typed("k"),
            },
            Reliable,
            vec![1, 2, 65, 108, 3, 3, 120, 121, 122, 172, 2, 1, 75],
        ),
        (
            Commands {
                list: vec![
                    Numbered { number: 1, after: 0, command: PlayerCommand::Mine { deposit: DepositId(4) } },
                    Numbered { number: 300, after: 200, command: PlayerCommand::Remove { entity: EntityId(200) } },
                ],
            },
            Reliable,
            vec![2, 2, 1, 0, 9, 4, 172, 2, 200, 1, 4, 200, 1],
        ),
        (
            Moves { list: vec![Move { look_up: -30, ..step(1) }, step(2)] },
            Lossy,
            vec![3, 2, 1, 1, 254, 1, 172, 2, 1, 0, 0, 59, 2, 1, 254, 1, 172, 2, 1, 0, 0, 0],
        ),
        (RequestSite { site: SiteId(5) }, Reliable, vec![4, 5]),
        (Ping { id: 200 }, Lossy, vec![5, 200, 1]),
        (Bye {}, Reliable, vec![6]),
        (Ask {}, Reliable, vec![7]),
        (Swings { list: vec![swing(9)] }, Lossy, vec![8, 1, 9, 172, 2, 1, 2, 172, 2, 1, 5, 1, 254, 1]),
        (Ready { yes: true, map: StateHash([7; 16]), wants: 3 }, Reliable, [vec![9, 1], vec![7; 16], vec![3]].concat()),
        (Say { text: "hi".into() }, Reliable, vec![10, 2, 104, 105]),
        (Point { pos: Pos::new(1, -1, 2) }, Reliable, vec![11, 2, 1, 4]),
        (Emote { kind: 8 }, Reliable, vec![12, 8]),
        (Voice { number: 300, sound: vec![9, 8] }, Lossy, vec![13, 172, 2, 2, 9, 8]),
        (Hears { team: true, others: false }, Reliable, vec![14, 1, 0]),
        (LookOver {}, Reliable, vec![15]),
        (Holds { tool: ff_content::ItemId(5) }, Reliable, vec![16, 5]),
    ]
}

fn built_at(entity: u32) -> crate::BuiltAt {
    let kind = BuildKind::Machine { id: MachineId(4) };
    crate::BuiltAt { entity: EntityId(entity), kind, pos: Pos::new(1, -1, 2) }
}

fn blade() -> Blade {
    Blade {
        player: PlayerId(4),
        team: TeamId(1),
        pos: Pos::new(1, -1, 2),
        turn: 300,
        going: (-1, 1),
        yaw: -2,
        pitch: 2,
        yaw_speed: -3,
        pitch_speed: 3,
        reach: -4,
        lift: 4,
        doing: SwordDoing::WindsUp { stab: true, steps: 30 },
        since: 9,
        side: -90,
        gear: GearCode([1, 2, 3, 0, 0]),
    }
}

fn block() -> Placed {
    let kind = BuildKind::Machine { id: MachineId(3) };
    Placed {
        entity: EntityId(7),
        team: TeamId(1),
        site: SiteId(2),
        shape: Shape::Block { kind, pos: Pos::new(1, -1, 2), turn: 3 },
    }
}

fn line() -> Placed {
    let port = |e, port| PortRef { entity: EntityId(e), port };
    let points = vec![Pos::new(0, 0, 0), Pos::new(1, 0, 0)];
    let shape = Shape::Line { kind: TransportId(1), from: port(5, 0), to: port(6, 2), points };
    Placed { entity: EntityId(8), team: TeamId(1), site: SiteId(2), shape }
}

fn server_messages() -> Vec<(ServerMessage, Channel, Vec<u8>)> {
    use Channel::*;
    use ServerMessage::*;
    let mut hash = vec![5, 2, 200, 1];
    hash.extend([7; 16]);
    let mut welcome = vec![1, 4, 3, 172, 2, 200, 1, 1];
    welcome.extend([7; 16]);
    welcome.extend(b"\x08JBAAAAAA");
    welcome.extend([172, 2, 12]);
    let answered = |number, answer| Answered { number, step: 300, answer };
    let you = OwnBody { pos: Pos::new(1, -1, 2), rest: (1, 2, 300), up: -1, ride: None, crawls: true };
    let place = MountPlace {
        entity: EntityId(200),
        pos: Pos::new(1, -1, 2),
        heading: 300,
        speed: -1,
        rider: Some(PlayerId(4)),
        rider_away: true,
        health_pct: 90,
        down: false,
    };
    let luggage = Some(vec![(ItemId(3), 50)]);
    let hound = Some(HoundSeen { minder: Some(PlayerId(4)), order: 2, wound_pct: 50, growls: true });
    let traits = (100, 110, 120);
    let mount = Mount { kind: TransportId(3), team: TeamId(1), place, luggage, traits, young: true, hound };
    let place_bytes = vec![200, 1, 2, 1, 4, 172, 2, 1, 1, 4, 1, 90, 0];
    let body = Body {
        player: PlayerId(4),
        team: TeamId(1),
        pos: Pos::new(1, -1, 2),
        turn: 300,
        moving: Moving::WALKS.and(Moving::IN_AIR),
        look_up: 30,
    };
    let busy = BodyNews {
        player: PlayerId(4),
        doing: crate::Doing::Working {},
        since: 100,
        at: Some(EntityId(200)),
        in_hand: Some(ItemId(3)),
        worn: Worn([Some(ItemId(5)), None, None, None, None, None, Some(ItemId(300))]),
        look: ff_api::Look::of([1, 1, 3, 0, 0, 0, 0, 0, 0]).unwrap(),
    };
    vec![
        (
            Welcome {
                player: PlayerId(4),
                team: TeamId(3),
                step: 300,
                done: 200,
                same_run: true,
                map: StateHash([7; 16]),
                code: JoinCode::from_random(28),
                world: 300,
                scale: 12,
            },
            Reliable,
            welcome,
        ),
        (
            Answers {
                list: vec![
                    answered(1, Answer::Done {}),
                    answered(2, Answer::Refused { why: Refusal::NoRoom {} }),
                    answered(3, Answer::Forgotten {}),
                ],
            },
            Reliable,
            vec![2, 3, 1, 172, 2, 1, 2, 172, 2, 2, 6, 3, 172, 2, 3],
        ),
        (
            SiteSnapshot { site: SiteId(2), tick: 9, part: 0, parts: 1, bytes: Blob(vec![255, 0]) },
            Reliable,
            vec![3, 2, 9, 0, 1, 2, 255, 0],
        ),
        (
            SiteChanges { site: SiteId(2), list: vec![(9, SiteChange::SetSwitch { entity: EntityId(1), on: true })] },
            Reliable,
            vec![4, 2, 1, 9, 7, 1, 1],
        ),
        (SiteHash { site: SiteId(2), tick: 200, hash: StateHash([7; 16]) }, Reliable, hash),
        (
            Buildings { placed: vec![block(), line()], removed: vec![EntityId(6)] },
            Reliable,
            vec![6, 2, 7, 1, 2, 1, 1, 3, 2, 1, 4, 3, 8, 1, 2, 2, 1, 5, 0, 6, 2, 2, 0, 0, 0, 2, 0, 0, 1, 6],
        ),
        (Bag { slots: vec![None, Some(Stack { item: ItemId(3), amount: 50 })] }, Reliable, vec![7, 2, 0, 1, 3, 50]),
        (
            Bodies { step: 300, your_move: 9, you, list: vec![body].into() },
            Lossy,
            vec![8, 172, 2, 9, 2, 1, 4, 1, 2, 172, 2, 1, 0, 1, 1, 40, 4, 1, 2, 1, 4, 44, 1, 60],
        ),
        (Events { list: vec![Event::Left { player: PlayerId(4) }] }, Reliable, vec![9, 1, 2, 4]),
        (Unlocks { list: vec![UnlockId(1), UnlockId(7)] }, Reliable, vec![10, 2, 1, 7]),
        (Pong { id: 200, step: 300 }, Lossy, vec![11, 200, 1, 172, 2]),
        (Bye { reason: "ab".into(), again: true, end: End::Closed {} }, Reliable, vec![12, 2, 97, 98, 1, 2]),
        (SiteLeft { site: SiteId(5) }, Reliable, vec![13, 5]),
        (
            Team {
                news: TeamNews {
                    folk: vec![FolkNews {
                        player: PlayerId(4),
                        trades: vec![Trade::Porter {}],
                        meal: Some((ItemId(5), 30)),
                        drink: None,
                        skills: vec![1, 12],
                        ranks: vec![(1, 4)],
                        grown: vec![(12, 25)],
                    }],
                    stage: StageId(2),
                    finished: false,
                    coins: 300,
                    delivery: vec![Delivery { item: ItemId(4), all: 200, missing: 5 }],
                    begun: vec![(UnlockId(6), vec![(ItemId(7), 8)])],
                    offers: vec![Offer { item: ItemId(9), price: 10, left: 11 }],
                    market: MarketNews {
                        next_bell: 5,
                        full_left: 6,
                        goods: vec![MarketGood { item: ItemId(7), percent: 110, fresh: 8 }],
                    },
                    lessons: vec![LessonNews { unlock: UnlockId(3), done: 2, have: vec![5, 0] }],
                    raid: RaidNews {
                        hour: 3,
                        starts: 200,
                        closed: true,
                        agreed: vec![PlayerId(4)],
                        needed: 2,
                        bound: true,
                        raiding: false,
                        raided: true,
                        away: 0,
                    },
                    order: None,
                    clocks: vec![ClockNews {
                        clock: ClockId(2),
                        mended: true,
                        bonus: 1,
                        missing: vec![(ItemId(4), 5)],
                        drawings: vec![UnlockId(6)],
                    }],
                    crests: vec![(TeamId(2), 9)],
                    great_clock: 3,
                    great_shares: vec![TeamShare { team: TeamId(2), pct: 60, built: 3 }],
                    guilds: vec![(PlayerId(4), Calling { main: Some(Guild::Carters {}), ..Calling::default() })],
                    members: 2,
                    village: VillageNews {
                        goods: vec![VillageGood { item: ItemId(8), store: EntityId(6) }],
                        most: 5,
                        next_in: 9,
                        rest: vec![7],
                    },
                    aim: Some(Aim::Unlock { unlock: UnlockId(6) }),
                },
            },
            Reliable,
            vec![
                14, 2, 0, 172, 2, 1, 4, 200, 1, 5, 1, 6, 1, 7, 8, 1, 9, 10, 11, 5, 6, 1, 7, 110, 8, 1, 3, 2, 2, 5, 0,
                3, 200, 1, 1, 1, 4, 2, 1, 0, 1, 0, 0, 1, 2, 1, 1, 1, 4, 5, 1, 6, 1, 2, 9, 3, 1, 2, 60, 3, 1, 4, 1, 1,
                1, 5, 30, 0, 2, 1, 12, 1, 1, 4, 1, 12, 25, 1, 4, 1, 4, 0, 0, 0, 2, 1, 8, 6, 5, 9, 1, 7, 1, 1, 6,
            ],
        ),
        (Doors { list: vec![(EntityId(200), true), (EntityId(3), false)] }, Reliable, vec![15, 2, 200, 1, 1, 3, 0]),
        (
            World { name: "ab".into(), teams: vec![TeamCount { members: 2, online: 1, places: 4 }], private: true },
            Reliable,
            vec![16, 2, 97, 98, 1, 2, 1, 4, 1],
        ),
        (
            Mounts { step: 300, list: vec![mount], gone: vec![EntityId(6)] },
            Reliable,
            [&[20, 172, 2, 1, 3, 1][..], &place_bytes, &[1, 1, 3, 50, 100, 110, 120, 1, 1, 1, 4, 2, 50, 1, 1, 6]]
                .concat(),
        ),
        (Rides { step: 300, list: vec![place] }, Lossy, [&[21, 172, 2, 1][..], &place_bytes].concat()),
        (
            Carts {
                list: vec![CartSeen {
                    entity: EntityId(200),
                    kind: TransportId(3),
                    team: TeamId(1),
                    way: vec![(300, Pos::new(1, -1, 2)), (301, Pos::new(0, 0, 0))],
                    waits: true,
                    trip: Some(CartTrip { route: EntityId(7), stop: 1, why: 1, luggage: vec![(ItemId(3), 50)] }),
                }],
                gone: vec![EntityId(6)],
            },
            Reliable,
            vec![22, 1, 200, 1, 3, 1, 2, 172, 2, 2, 1, 4, 173, 2, 0, 0, 0, 1, 1, 7, 1, 1, 1, 3, 50, 1, 6],
        ),
        (
            Routes {
                list: vec![RouteSeen {
                    entity: EntityId(7),
                    stops: vec![RouteStop {
                        yard: EntityId(5),
                        load: true,
                        only: None,
                        via: vec![Pos::new(1, -1, 2)],
                        wait: None,
                    }],
                }],
                gone: vec![EntityId(6)],
            },
            Reliable,
            vec![23, 1, 7, 1, 5, 1, 0, 1, 2, 1, 4, 0, 1, 6],
        ),
        (
            Doing { step: 300, list: vec![BodyNews::nothing(PlayerId(1)), busy] },
            Reliable,
            vec![24, 172, 2, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 4, 3, 100, 1, 200, 1, 1, 3, 65, 5, 172, 2, 1, 1, 3],
        ),
        (
            Fighters { step: 300, your_move: 9, part: 1, you: None, list: vec![blade()].into() },
            Lossy,
            vec![
                30, 172, 2, 9, 1, 0, 1, 0, 4, 1, 2, 1, 4, 44, 1, 1, 2, 254, 255, 2, 0, 5, 6, 7, 8, 1, 1, 30, 9, 179, 1,
                1, 2, 3, 0,
            ],
        ),
        (
            Health {
                life: 90,
                parts: vec![100, 0, 1, 2, 3, 4, 5],
                lies: Some(300),
                wounds: vec![32, 1, 0, 6, 0, 20, 24],
                walk_pct: 60,
                runs: false,
            },
            Reliable,
            vec![31, 90, 7, 100, 0, 1, 2, 3, 4, 5, 1, 172, 2, 7, 32, 1, 0, 6, 0, 20, 24, 60, 0],
        ),
        (
            Parcels {
                list: vec![ParcelSeen { entity: EntityId(7), pos: Pos::new(1, -1, 2), items: vec![(ItemId(3), 50)] }],
                gone: vec![EntityId(6)],
            },
            Reliable,
            vec![32, 1, 7, 2, 1, 4, 1, 3, 50, 1, 6],
        ),
        (Needs { food: 40, water: 100 }, Reliable, vec![78, 40, 100]),
        (Gear { gear: GearCode([1, 2, 3, 0, 0]) }, Reliable, vec![33, 1, 2, 3, 0]),
        (
            Pieces {
                list: vec![Piece { item: ItemId(3), maker: TeamId(2), left: 30, parts: 9, works: Default::default() }],
            },
            Reliable,
            vec![43, 1, 3, 2, 158, 36],
        ),
        (
            Mates { list: vec![crate::Mate { player: PlayerId(1), name: "a".into(), x: 1, z: -1, turn: 2, well: 90 }] },
            Reliable,
            vec![35, 1, 1, 1, 97, 2, 1, 2, 90],
        ),
        (
            TeamMap {
                marks: vec![crate::MarkSeen { id: EntityId(5), x: 1, z: -1, kind: 2 }],
                found: vec![(1, -1)],
                built: vec![(-1, 1)],
            },
            Reliable,
            vec![36, 1, 5, 2, 1, 2, 1, 2, 1, 1, 1, 2],
        ),
        (
            TradeOffers {
                list: vec![OfferSeen {
                    yard: EntityId(7),
                    team: TeamId(1),
                    pos: Pos::new(1, -1, 64),
                    barter: Barter {
                        give: Stack { item: ItemId(2), amount: 10 },
                        want: Stack { item: ItemId(3), amount: 20 },
                    },
                }],
            },
            Reliable,
            vec![37, 1, 7, 1, 2, 1, 128, 1, 2, 10, 3, 20],
        ),
        (
            Party { ready: vec![PlayerId(4)], why: Some(Refusal::NoRoom {}), open: vec![StateHash([7; 16])] },
            Reliable,
            [vec![38, 1, 4, 1, 6, 1], vec![7; 16]].concat(),
        ),
        (
            Round {
                exits_open: 300,
                ends: 400,
                leaves: Some(9),
                danger: 2,
                chests: vec![(EntityId(1), ItemId(3), 5)],
                pocket: vec![(ItemId(4), 6)],
            },
            Reliable,
            vec![39, 172, 2, 144, 3, 1, 9, 2, 1, 1, 3, 5, 1, 4, 6],
        ),
        (
            Finds {
                list: vec![FindSeen {
                    number: 1,
                    kind: 2,
                    pos: Pos::new(1, -1, 2),
                    lands: 300,
                    ends: 200,
                    holder: Some(TeamId(3)),
                    percent: 60,
                    opened: None,
                    left: 5,
                }],
            },
            Reliable,
            vec![34, 1, 1, 2, 2, 1, 4, 172, 2, 200, 1, 1, 3, 60, 0, 5],
        ),
        (
            OldMachines { searched: vec![(1, -1)], at: Some((2, 3)), percent: 40 },
            Reliable,
            vec![40, 1, 2, 1, 1, 4, 6, 40],
        ),
        (
            Discoveries { clocks: vec![(ClockId(1), true)], places: vec![(3, -4, 2)] },
            Reliable,
            vec![82, 1, 1, 1, 1, 6, 7, 2],
        ),
        (Abroad { address: "ab".into(), ticket: "c".into() }, Reliable, vec![45, 2, 97, 98, 1, 99]),
        (Said { player: PlayerId(1), name: "a".into(), text: "hi".into() }, Reliable, vec![41, 1, 1, 97, 2, 104, 105]),
        (
            Pointed { player: PlayerId(1), name: "a".into(), pos: Pos::new(1, -1, 2) },
            Reliable,
            vec![42, 1, 1, 97, 2, 1, 4],
        ),
        (
            Game {
                step: 300,
                list: vec![
                    GameSeen { id: 7, kind: 2, pos: Pos::new(1, -1, 2), heading: 300, fleeing: true },
                    // The last kind there is.
                    GameSeen { id: 8, kind: ff_api::GAME_KINDS - 1, pos: Pos::default(), heading: 0, fleeing: false },
                ],
            },
            Lossy,
            vec![44, 172, 2, 2, 7, 2, 2, 1, 4, 172, 2, 1, 8, ff_api::GAME_KINDS - 1, 0, 0, 0, 0, 0],
        ),
        (
            Calls {
                list: vec![CallSeen {
                    number: 1,
                    kind: 2,
                    pos: Pos::new(1, -1, 2),
                    begins: 300,
                    ends: 200,
                    given: 7,
                    answered: true,
                    left: 5,
                    fresh: 0,
                }],
            },
            Reliable,
            vec![46, 1, 1, 2, 2, 1, 4, 172, 2, 200, 1, 7, 1, 5, 0],
        ),
        (EmptyChests { at: vec![Pos::new(1, -1, 2)] }, Reliable, vec![47, 1, 2, 1, 4]),
        (
            WayIn { code: JoinCode::typed("k"), places: vec!["a.b:1".into()] },
            Reliable,
            vec![53, 1, 75, 1, 5, 97, 46, 98, 58, 49],
        ),
        (
            WallStores {
                list: vec![WallStoreSeen {
                    store: EntityId(9),
                    health_pct: 80,
                    walls: vec![(StructureId(2), 3)],
                    eats: vec![(ItemId(4), 300)],
                    pct: 200,
                    parts: vec![(3, 1)],
                    joined: 1,
                    tools: vec![(BuildKind::Machine { id: MachineId(5) }, true)],
                }],
            },
            Reliable,
            vec![54, 1, 9, 80, 1, 2, 3, 1, 4, 172, 2, 200, 1, 1, 3, 1, 1, 1, 1, 5, 1],
        ),
        (
            RaidReport {
                report: crate::RaidReport {
                    by: Some(vec!["a".into()]),
                    at: Some(vec![]),
                    lost: vec![RaidLoot { item: ItemId(1), amount: 1, part: true, from: Some((MachineId(2), 3)) }],
                    won: vec![RaidLoot { item: ItemId(4), amount: 300, part: false, from: None }],
                    dropped: vec![],
                    takers: vec![RaidTaker {
                        name: "b".into(),
                        goods: vec![RaidLoot { item: ItemId(1), amount: 2, part: false, from: None }],
                    }],
                    walls_broken: 2,
                    walls_there: 3,
                    bonus_pct: 10,
                    bonus_days: 7,
                },
            },
            Reliable,
            vec![
                55, 1, 1, 1, 97, 1, 0, 1, 1, 1, 1, 1, 2, 3, 1, 4, 172, 2, 0, 0, 0, 1, 1, 98, 1, 1, 2, 0, 0, 2, 3, 10, 7,
            ],
        ),
        (
            RaidSight {
                sight: Some(crate::RaidSight {
                    ends: 300,
                    foes: vec!["a".into()],
                    attack: Some(RaidAttack {
                        land: Some(Pos::new(1, -1, 2)),
                        inside: true,
                        fell: false,
                        full: false,
                        from: 5,
                        sack: 6,
                        most: 7,
                        pulled: Some(300),
                        carries: Some(ItemId(3)),
                    }),
                    raided: true,
                    stolen: Some(ItemId(4)),
                    lying: vec![(Pos::new(1, -1, 2), 9)],
                    walls: vec![(EntityId(7), 80)],
                }),
            },
            Reliable,
            vec![
                56, 1, 172, 2, 1, 1, 97, 1, 1, 2, 1, 4, 1, 0, 0, 5, 6, 7, 1, 172, 2, 1, 3, 1, 1, 4, 1, 2, 1, 4, 9, 1,
                7, 80,
            ],
        ),
        (
            Hidden { cellars: vec![(EntityId(7), vec![(ItemId(3), 300)])], wound: vec![EntityId(8)] },
            Reliable,
            vec![66, 1, 7, 1, 3, 172, 2, 1, 8],
        ),
        (
            GroundSeen {
                veins: vec![(DepositId(300), true)],
                lodes: vec![crate::LodeSeen {
                    place: 2,
                    pos: Pos::new(1, -1, 2),
                    resource: ff_content::ResourceId(3),
                    purity_pct: 300,
                    site: SiteId(4),
                }],
                heard: vec![crate::HeardSeen {
                    reading: Reading { ore: None, x: 1, z: -1, near_mm: 0, far_mm: 300, quarter: 0, deep: false },
                    voice: 0,
                }],
            },
            Reliable,
            vec![79, 1, 172, 2, 1, 1, 2, 2, 1, 4, 3, 172, 2, 4, 1, 0, 2, 1, 0, 172, 2, 0, 0, 0],
        ),
        (Rod { seeks: Some(ItemId(3)), until: Some(300) }, Reliable, vec![80, 1, 3, 1, 172, 2]),
        (
            Cover {
                loom: EntityId(4),
                at: Pos::new(1, 0, -1),
                low: (-1, 2),
                width: 2,
                first: true,
                more: false,
                mine: true,
                door: Some((0, 2)),
                runs: vec![crate::SkinRun { count: 2, kind: 1, top: 2500 }],
            },
            Reliable,
            vec![87, 4, 2, 0, 1, 1, 4, 2, 1, 0, 1, 1, 0, 4, 1, 2, 1, 136, 39],
        ),
        (CoverPart { loom: EntityId(4), now: crate::SkinNow::Woven {}, grown: 7 }, Reliable, vec![88, 4, 2, 7]),
        (CoverGone { loom: EntityId(4) }, Reliable, vec![89, 4]),
        (
            Signs {
                seen: vec![SignSeen {
                    on: SignedOn::Thing { entity: EntityId(7) },
                    item: ItemId(3),
                    amount: 300,
                    maker: TeamId(1),
                }],
                sold: vec![SignSold { item: ItemId(3), amount: 4, maker: TeamId(1), by: "a".into(), tick: 300 }],
                makers: vec![(TeamId(1), vec!["b".into()])],
            },
            Reliable,
            vec![72, 1, 1, 7, 3, 172, 2, 1, 1, 3, 4, 1, 1, 97, 172, 2, 1, 1, 1, 1, 98],
        ),
        (
            Spider {
                own: Some(SpiderSeen { spider: PlayerId(4), until: Some(300), left: 9, pos: Pos::new(1, -1, 2) }),
            },
            Reliable,
            vec![73, 1, 4, 1, 172, 2, 9, 2, 1, 4],
        ),
        (
            Waking { bed: Some(EntityId(7)), beds: vec![(EntityId(7), Pos::new(1, -1, 2))] },
            Reliable,
            vec![58, 1, 7, 1, 7, 2, 1, 4],
        ),
        (
            Deals {
                list: vec![crate::DealSeen {
                    with: PlayerId(2),
                    team: TeamId(1),
                    name: "Bo".into(),
                    mine: Some(vec![(ItemId(3), 4)]),
                    theirs: None,
                    their_number: 5,
                    agreed: true,
                    they_agreed: false,
                }],
            },
            Reliable,
            vec![74, 1, 2, 1, 2, 66, 111, 1, 1, 3, 4, 0, 5, 1, 0],
        ),
        (
            Works { list: vec![crate::WorkSeen { work: 1, stage: 1, stages: 2, goods: vec![(ItemId(3), 48, 12, 7)] }] },
            Reliable,
            vec![84, 1, 1, 1, 2, 1, 3, 48, 12, 7],
        ),
        (
            Fallen {
                list: vec![crate::Fallen { at: Pos::new(1, -1, 2), turn: 64, lies: true }],
                up: vec![Pos::new(-1, 0, 1)],
            },
            Reliable,
            vec![59, 1, 2, 1, 4, 64, 1, 1, 1, 0, 2],
        ),
        (Burnt { list: vec![crate::BurntSeen { x: 1, z: -1, left: 20 }] }, Reliable, vec![76, 1, 2, 1, 20]),
        (Tracks { list: vec![crate::TrackSeen { x: 1, z: -1, wear: 4 }] }, Reliable, vec![83, 1, 2, 1, 4]),
        (
            Hour { hour: crate::HourSeen { ahead: 1, run: 2, from: 3, storm: 200, leads: true, rests: false } },
            Reliable,
            vec![77, 1, 2, 3, 200, 1, 1, 0],
        ),
        (
            Outlines {
                list: vec![OutlineSeen {
                    entity: EntityId(7),
                    kind: BuildKind::Machine { id: MachineId(4) },
                    pos: Pos::new(1, -1, 2),
                    turn: QuarterTurn::new(3),
                    fitted: vec![(ItemId(3), 50)],
                }],
                gone: vec![EntityId(6)],
            },
            Reliable,
            vec![62, 1, 7, 1, 4, 2, 1, 4, 3, 1, 3, 50, 1, 6],
        ),
        (
            Drifts {
                list: vec![DriftSeen {
                    from: Pos::new(1, -1, 2),
                    to: Pos::new(1, 0, 0),
                    item: ItemId(3),
                    amount: 50,
                    there: 200,
                }],
            },
            Reliable,
            vec![63, 1, 2, 1, 4, 2, 0, 0, 3, 50, 200, 1],
        ),
        (
            Skyline {
                list: vec![TallSeen { entity: EntityId(7), machine: MachineId(4), pos: Pos::new(1, -1, 2), turn: 3 }],
            },
            Reliable,
            vec![64, 1, 7, 4, 2, 1, 4, 3],
        ),
        (
            Overview {
                overview: crate::FactoryOverview {
                    machines: 9,
                    working: 4,
                    short: vec![crate::ShortSeen { item: ItemId(3), waiting: 2, stored: 50, from: built_at(7) }],
                    stuck: vec![crate::TroubleSeen {
                        at: built_at(7),
                        state: crate::Stopped::Waits {},
                        about: Some(ItemId(3)),
                        begins: crate::Begins::TooLittle { from: built_at(8) },
                        holds: 5,
                    }],
                },
            },
            Reliable,
            vec![75, 9, 4, 1, 3, 2, 50, 7, 1, 4, 2, 1, 4, 1, 7, 1, 4, 2, 1, 4, 1, 1, 3, 3, 8, 1, 4, 2, 1, 4, 5],
        ),
        (
            Dams {
                dams: vec![DamSeen { dam: EntityId(3), team: TeamId(1), held: 75, forced_until: 200 }],
                wheels: vec![WheelSeen {
                    wheel: EntityId(4),
                    percent: 30,
                    by: vec![DamTouch { dam: EntityId(3), team: TeamId(1), helps: false, percent: 70 }],
                }],
            },
            Reliable,
            vec![67, 1, 3, 1, 75, 200, 1, 1, 4, 30, 1, 3, 1, 0, 70],
        ),
        (Noises { list: vec![crate::NoiseSeen { way: 6, strength: 3 }] }, Reliable, vec![68, 1, 6, 3]),
        (
            Sizes { step: 5, list: vec![crate::SizeNews { player: PlayerId(4), small: true, changed: false }] },
            Reliable,
            vec![85, 5, 1, 4, 1, 0],
        ),
        (
            Apprentices {
                list: vec![crate::ApprenticeSeen {
                    stand: EntityId(3),
                    team: TeamId(1),
                    from: Pos::new(1, -1, 2),
                    to: Pos::new(1, 0, 0),
                    since: 5,
                    until: 200,
                    does: ff_api::ApprenticeDoes::Gathers { item: ItemId(4) },
                    holds: Some(ItemId(4)),
                    legs: 9,
                    minutes: 60,
                }],
            },
            Reliable,
            vec![69, 1, 3, 1, 2, 1, 4, 2, 0, 0, 5, 200, 1, 5, 4, 1, 4, 9, 60],
        ),
        (
            Voice { player: PlayerId(4), here: true, mate: false, number: 2, name: "a".into(), sound: vec![9] },
            Lossy,
            vec![60, 4, 1, 0, 2, 1, 97, 1, 9],
        ),
        (
            GearNews { news: crate::GearNews::Kit { on: vec![(4, 7)], now: 3, tuned: Default::default() } },
            Reliable,
            vec![70, 1, 1, 4, 7, 3, 0],
        ),
        (GearSight { sight: crate::GearSight::Clouds { list: vec![] } }, Reliable, vec![71, 2, 0]),
    ]
}

#[test]
fn golden_messages() {
    for (message, channel, bytes) in client_messages() {
        assert_eq!(message.encode(), Ok((channel, bytes.clone())), "{message:?}");
        assert_eq!(ClientMessage::decode(channel, &bytes), Ok(message));
    }
    for (message, channel, bytes) in server_messages() {
        assert_eq!(message.encode(), Ok((channel, bytes.clone())), "{message:?}");
        assert_eq!(ServerMessage::decode(channel, &bytes), Ok(message));
    }
    // Every kind has its example, and numbers are never given twice.
    let tags = |kinds: &[Kind]| kinds.iter().map(|k| k.tag).collect::<Vec<_>>();
    assert_eq!(tags(ClientMessage::KINDS), client_messages().iter().map(|m| m.2[0]).collect::<Vec<_>>());
    assert_eq!(tags(ServerMessage::KINDS), server_messages().iter().map(|m| m.2[0]).collect::<Vec<_>>());
    for kind in ClientMessage::KINDS.iter().chain(ServerMessage::KINDS) {
        assert!(kind.channel == Channel::Reliable || kind.largest <= LARGEST_LOSSY, "{}", kind.name);
    }
}

#[test]
fn golden_ride() {
    let ride = Ride { entity: EntityId(200), kind: TransportId(3), heading: 300, speed: -1, rest: (1, 2, 3), up: -2 };
    let bytes = [200, 1, 3, 172, 2, 1, 1, 2, 3, 3];
    assert_eq!(ride.to_bytes(), bytes);
    assert_eq!(Ride::from_bytes(&bytes), Ok(ride));
}

#[test]
fn golden_opening() {
    let ours = Opening { protocol: 0x0102, content: [7; 32] };
    let mut bytes = b"FFNW\x02\x01".to_vec();
    bytes.extend([7; 32]);
    assert_eq!(ours.encode(), bytes);
    assert_eq!(Opening::decode(&bytes), Ok(ours));
    assert_eq!(ours.answer(&ours).encode(), bytes);
    let no = Reply::refuse(ours, "full");
    bytes.extend(b"full");
    assert_eq!(no.encode(), bytes);
    assert_eq!(Reply::decode(&bytes), Ok(no));
    assert_eq!(Opening::decode(&bytes), Err(NotOurs));
    assert_eq!(Opening::decode(b"GET / HTTP/1.1"), Err(NotOurs));
}

#[test]
fn a_mismatch_gets_a_readable_refusal() {
    let server = Opening { protocol: 5, content: [1; 32] };
    let refusal = |protocol, content| {
        let reply = server.answer(&Opening { protocol, content });
        assert_eq!(Reply::decode(&reply.encode()), Ok(reply.clone()));
        reply.refusal
    };
    assert_eq!(refusal(5, [1; 32]), None);
    assert!(refusal(4, [1; 32]).is_some_and(|t| t.contains("update your game")));
    assert!(refusal(6, [1; 32]).is_some_and(|t| t.contains("server needs an update")));
    assert!(refusal(5, [2; 32]).is_some_and(|t| t.contains("different game data")));
    // Too long a text is cut between two letters; an empty one still refuses.
    let long = Reply::refuse(server, &"ü".repeat(900));
    assert_eq!(Reply::decode(&long.encode()).map(|r| r.refusal.map(|t| t.len())), Ok(Some(1000)));
    assert!(Reply::decode(&Reply::refuse(server, "").encode()).is_ok_and(|r| r.refusal.is_some()));
}

/// Damaged messages are refused or are another valid message, which then has exactly
/// these bytes. They never panic.
#[test]
fn random_and_mutated_bytes_never_panic() {
    let mut rng = Rng::new(1, "protocol test");
    let mut samples: Vec<Vec<u8>> = client_messages().into_iter().map(|m| m.2).collect();
    samples.extend(server_messages().into_iter().map(|m| m.2));
    samples.push(Reply::refuse(Opening::ours([9; 32]), "full").encode());
    let mut accepted = 0;
    for round in 0..300_000 {
        let mut bytes = samples[rng.below(samples.len() as u64) as usize].clone();
        if round % 4 == 0 {
            bytes = (0..rng.below(40)).map(|_| rng.next_u64() as u8).collect();
            // Otherwise most would fail at the first byte.
            if let Some(tag) = bytes.first_mut() {
                *tag %= 32;
            }
        }
        for _ in 0..=rng.below(3) {
            let at = rng.below(bytes.len() as u64 + 1) as usize;
            match rng.below(4) {
                0 => bytes.truncate(at),
                1 => bytes.insert(at, rng.next_u64() as u8),
                2 if at < bytes.len() => bytes[at] ^= 1 << rng.below(8),
                _ if at < bytes.len() => bytes[at] = [0, 1, 127, 128, 255][rng.below(5) as usize],
                _ => {}
            }
        }
        for channel in [Channel::Reliable, Channel::Lossy] {
            if let Ok(m) = ClientMessage::decode(channel, &bytes) {
                assert_eq!(m.encode(), Ok((channel, bytes.clone())));
                accepted += 1;
            }
            if let Ok(m) = ServerMessage::decode(channel, &bytes) {
                assert_eq!(m.encode(), Ok((channel, bytes.clone())));
                accepted += 1;
            }
        }
        let _ = Opening::decode(&bytes);
        if let Ok(reply) = Reply::decode(&bytes) {
            assert_eq!(reply.encode(), bytes);
        }
    }
    assert!(accepted > 10_000, "only {accepted}");
}

#[test]
fn limits_hold_in_both_directions() {
    use ff_base::Wire;
    let mine = |number| Numbered { number, after: 0, command: PlayerCommand::Mine { deposit: DepositId(4) } };
    let point = Pos::new(0, 0, 0);
    let port = PortRef { entity: EntityId(1), port: 0 };
    let numbered = |number, command| Numbered { number, after: u32::MAX, command };
    let line = |points| {
        numbered(1, PlayerCommand::PlaceLine { kind: TransportId(1), from: port, to: port, via: vec![point; points] })
    };
    let bad = [
        ClientMessage::Hello {
            name: "x".repeat(LONGEST_NAME_BYTES + 1),
            team: TeamId(1),
            token: Token(String::new()),
            run: 1,
            code: JoinCode::default(),
        },
        ClientMessage::Hello {
            name: "x".into(),
            team: TeamId(1),
            token: Token("x".repeat(513)),
            run: 1,
            code: JoinCode::default(),
        },
        ClientMessage::Commands { list: vec![numbered(1, step(1).command())] },
        ClientMessage::Commands { list: vec![numbered(1, Move { crouch: true, ..step(1) }.command())] },
        ClientMessage::Commands { list: vec![mine(2), mine(2)] },
        ClientMessage::Commands { list: (0..65).map(mine).collect() },
        ClientMessage::Commands { list: vec![line(255)] },
        ClientMessage::Moves { list: vec![] },
        ClientMessage::Moves { list: vec![step(2), step(1)] },
        ClientMessage::Moves { list: (1..=7).map(step).collect() },
        ClientMessage::Moves { list: vec![Move { right: -128, ..step(1) }] },
        ClientMessage::Moves { list: vec![Move { look_up: 31, ..step(1) }] },
        ClientMessage::Moves { list: vec![step(1), Move { look_up: -31, ..step(2) }] },
        ClientMessage::Moves { list: vec![Move { look_up: i8::MIN, ..step(1) }] },
        ClientMessage::Commands { list: vec![numbered(1, swing(1).command(true))] },
        ClientMessage::Swings { list: vec![] },
        ClientMessage::Swings { list: vec![swing(2), swing(1)] },
        ClientMessage::Swings { list: (1..=7).map(swing).collect() },
        ClientMessage::Swings { list: vec![Swing { forward: -128, ..swing(1) }] },
        ClientMessage::Swings { list: vec![Swing { yaw: 180_001, ..swing(1) }] },
        ClientMessage::Swings { list: vec![Swing { pitch: i32::MIN, ..swing(1) }] },
        ClientMessage::Swings { list: vec![Swing { reach: 2, ..swing(1) }] },
        ClientMessage::Swings { list: vec![Swing { buttons: 32, ..swing(1) }] },
    ];
    for message in bad {
        assert!(message.encode().is_err(), "{message:?}");
        assert_eq!(ClientMessage::decode(message.kind().channel, &message.to_bytes()), Err(Bad::Value), "{message:?}");
    }
    assert!(ClientMessage::Commands { list: vec![line(254)] }.encode().is_ok());

    // The size counts before anything is read.
    let huge = [vec![1], vec![255; 2000]].concat();
    assert_eq!(ClientMessage::decode(Channel::Reliable, &huge), Err(Bad::Long));
    // The right message on the wrong channel.
    assert_eq!(ClientMessage::decode(Channel::Lossy, &[6]), Err(Bad::Value));
    assert_eq!(ClientMessage::decode(Channel::Reliable, &[5, 1]), Err(Bad::Value));
    assert_eq!(ClientMessage::decode(Channel::Reliable, &[]), Err(Bad::Short));

    let snapshot = |part, parts| {
        ServerMessage::SiteSnapshot { site: SiteId(1), tick: 1, part, parts, bytes: Blob(vec![]) }.encode()
    };
    assert!(snapshot(0, 1).is_ok() && snapshot(1, 1).is_err() && snapshot(0, 0).is_err() && snapshot(0, 513).is_err());
    let odd = Placed {
        shape: Shape::Block { kind: BuildKind::Junction { id: TransportId(1) }, pos: point, turn: 4 },
        ..block()
    };
    assert!(ServerMessage::Buildings { placed: vec![odd], removed: vec![] }.encode().is_err());

    let body =
        |look_up| Body { player: PlayerId(4), team: TeamId(1), pos: point, turn: 0, moving: Moving::STANDS, look_up };
    let nobody = BodyNews::nothing;
    let bodies = |look_up| ServerMessage::Bodies {
        step: 1,
        your_move: 1,
        you: OwnBody::default(),
        list: vec![body(look_up)].into(),
    };
    let doing = |list| ServerMessage::Doing { step: 300, list };
    assert!(
        bodies(-30).encode().is_ok() && doing(vec![BodyNews { since: 100, ..nobody(PlayerId(1)) }]).encode().is_ok()
    );
    let bad = [
        bodies(31),
        bodies(i8::MIN),
        // Begun later than now, at nothing that has a number, twice the same, too many.
        doing(vec![BodyNews { since: 101, ..nobody(PlayerId(1)) }]),
        doing(vec![BodyNews { at: Some(EntityId(0)), ..nobody(PlayerId(1)) }]),
        doing(vec![nobody(PlayerId(2)), nobody(PlayerId(2))]),
        doing((1..=129).map(|n| nobody(PlayerId(n))).collect()),
    ];
    for message in bad {
        assert!(message.encode().is_err(), "{message:?}");
        assert_eq!(ServerMessage::decode(message.kind().channel, &message.to_bytes()), Err(Bad::Value), "{message:?}");
    }
    // No such doing, and an eighth thing to wear.
    for bytes in [[24, 3, 1, 1, 7, 0, 0, 0, 0], [24, 3, 1, 1, 0, 0, 0, 0, 128]] {
        assert_eq!(ServerMessage::decode(Channel::Reliable, &bytes), Err(Bad::Value));
    }

    // Nine places for what is worn, and five kinds of tools of which one goes first.
    let on = |place| {
        let news = crate::GearNews::Kit { on: vec![(place, 7)], now: 0, tuned: Default::default() };
        ServerMessage::GearNews { news }.encode()
    };
    let good: Vec<u8> = (0..=255).filter(|place| on(*place).is_ok()).collect();
    assert_eq!(good, [0, 1, 2, 3, 4, 5, 6, 7, 8, 16, 17, 18, 19, 20]);
}

#[test]
fn the_largest_values_fit() {
    let m = Move {
        number: u32::MAX,
        right: -127,
        forward: -127,
        turn: u16::MAX,
        jump: true,
        sprint: true,
        crouch: true,
        look_up: -30,
    };
    let list = (0..6).map(|i| Move { number: u32::MAX - 5 + i, ..m }).collect();
    let (_, bytes) = ClientMessage::Moves { list }.encode().unwrap();
    assert_eq!(bytes.len(), 98);
    let s = Swing {
        number: 0,
        seen: u64::MAX,
        yaw: -180_000,
        pitch: -180_000,
        turn: u16::MAX,
        reach: -1,
        buttons: 7,
        right: -127,
        forward: -127,
    };
    let list = (0..6).map(|i| Swing { number: u32::MAX - 5 + i, ..s }).collect();
    assert!(ClientMessage::Swings { list }.encode().is_ok());
    let health = ServerMessage::Health {
        life: 100,
        parts: vec![100; PARTS],
        lies: Some(u64::MAX),
        wounds: vec![63; PARTS],
        walk_pct: 100,
        runs: true,
    };
    assert!(health.encode().is_ok());
    let hello = ClientMessage::Hello {
        name: "x".repeat(LONGEST_NAME_BYTES),
        team: TeamId(u16::MAX),
        token: Token("x".repeat(512)),
        run: u64::MAX,
        code: JoinCode::typed(&"x".repeat(100)),
    };
    assert!(hello.encode().is_ok());
    assert!(ClientMessage::RequestSite { site: SiteId(u16::MAX) }.encode().is_ok());
    assert!(ClientMessage::Ping { id: u64::MAX }.encode().is_ok());
    let (player, team, map) = (PlayerId(u32::MAX), TeamId(u16::MAX), StateHash([255; 16]));
    assert!(ServerMessage::Welcome {
        player,
        team,
        step: u64::MAX,
        done: u32::MAX,
        same_run: true,
        map,
        code: JoinCode::typed(&"x".repeat(100)),
        world: u64::MAX,
        scale: u8::MAX,
    }
    .encode()
    .is_ok());
    assert!(ServerMessage::SiteLeft { site: SiteId(u16::MAX) }.encode().is_ok());
    assert!(ServerMessage::Pong { id: u64::MAX, step: u64::MAX }.encode().is_ok());
    let hash = StateHash([255; 16]);
    assert!(ServerMessage::SiteHash { site: SiteId(u16::MAX), tick: u64::MAX, hash }.encode().is_ok());
    let slots = vec![Some(Stack { item: ItemId(u16::MAX), amount: u32::MAX }); MOST_SLOTS];
    assert!(ServerMessage::Bag { slots }.encode().is_ok());
    assert!(ServerMessage::Bye { reason: "x".repeat(1000), again: true, end: End::Other {} }.encode().is_ok());
    let list = (0..4096).map(UnlockId).collect();
    assert!(ServerMessage::Unlocks { list }.encode().is_ok());
}

/// Long lists become several messages, each within its limits, and nothing is lost.
#[test]
fn long_lists_are_split() {
    let far = Pos::new(i32::MIN, i32::MAX, i32::MIN);
    let bodies: Vec<Body> = (0..300)
        .map(|i| Body {
            player: PlayerId(u32::MAX - i),
            team: TeamId(u16::MAX),
            pos: far,
            turn: u16::MAX,
            moving: Moving::STANDS,
            look_up: -30,
        })
        .collect();
    let mut back = Vec::new();
    let you = OwnBody { pos: far, rest: (u16::MAX, u16::MAX, u16::MAX), up: i32::MIN, ride: None, crawls: false };
    let ride = Ride {
        entity: EntityId(u32::MAX),
        kind: TransportId(u16::MAX),
        heading: u16::MAX,
        speed: i32::MIN,
        rest: you.rest,
        up: i32::MIN,
    };
    let you = OwnBody { ride: Some(ride), ..you };
    assert_eq!(ServerMessage::bodies(1, 1, you, vec![]).count(), 1);
    for message in ServerMessage::bodies(u64::MAX, u32::MAX, you, bodies.clone()) {
        let (channel, bytes) = message.encode().unwrap();
        let Ok(ServerMessage::Bodies { list, .. }) = ServerMessage::decode(channel, &bytes) else { panic!() };
        back.extend(list);
    }
    assert_eq!(back, bodies);

    let news: Vec<BodyNews> = (0..300)
        .map(|i| BodyNews {
            player: PlayerId(u32::MAX - 300 + i),
            doing: Doing::Crafting {},
            since: u64::MAX / 3,
            at: Some(EntityId(u32::MAX)),
            in_hand: Some(ItemId(u16::MAX)),
            worn: Worn([Some(ItemId(u16::MAX)); 7]),
            look: ff_api::Look::of([4, 1, 5, 4, 2, 4, 4, 3, 2]).unwrap(),
        })
        .collect();
    let mut back = Vec::new();
    for message in ServerMessage::doing(u64::MAX, news.clone()) {
        let (channel, bytes) = message.encode().unwrap();
        let Ok(ServerMessage::Doing { list, .. }) = ServerMessage::decode(channel, &bytes) else { panic!() };
        back.extend(list);
    }
    assert_eq!(back, news);
    assert_eq!(ServerMessage::doing(1, vec![]).count(), 0);

    let place = MountPlace {
        entity: EntityId(u32::MAX),
        pos: far,
        heading: u16::MAX,
        speed: i16::MIN,
        rider: Some(PlayerId(u32::MAX)),
        rider_away: true,
        health_pct: 100,
        down: true,
    };
    let luggage = Some(vec![(ItemId(u16::MAX), u32::MAX); 256]);
    let kind = TransportId(u16::MAX);
    let hound = Some(HoundSeen { minder: Some(PlayerId(u32::MAX)), order: 2, wound_pct: 100, growls: true });
    let mount = Mount { kind, team: TeamId(u16::MAX), place, luggage, traits: (200, 200, 200), young: true, hound };
    let gone: Vec<_> = (0..5000).map(EntityId).collect();
    let (mut places, mut mounts, mut left) = (0, 0, 0);
    let all = ServerMessage::rides(u64::MAX, vec![place; 300]);
    for message in all.chain(ServerMessage::mounts(u64::MAX, vec![mount; 300], gone)) {
        let (channel, bytes) = message.encode().unwrap();
        match ServerMessage::decode(channel, &bytes).unwrap() {
            ServerMessage::Rides { list, .. } => places += list.len(),
            ServerMessage::Mounts { list, gone, .. } => (mounts, left) = (mounts + list.len(), left + gone.len()),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!((places, mounts, left), (300, 300, 5000));

    // The largest carts and routes that there can be.
    let trip =
        CartTrip { route: EntityId(u32::MAX), stop: 7, why: 5, luggage: vec![(ItemId(u16::MAX), u32::MAX); 256] };
    let cart = CartSeen {
        entity: EntityId(u32::MAX),
        kind: TransportId(u16::MAX),
        team: TeamId(u16::MAX),
        way: vec![(u64::MAX, far); 18],
        waits: true,
        trip: Some(trip),
    };
    let stop = RouteStop {
        yard: EntityId(u32::MAX),
        load: true,
        only: Some(ItemId(u16::MAX)),
        via: vec![far; 16],
        wait: None,
    };
    let route = RouteSeen { entity: EntityId(u32::MAX), stops: vec![stop; 8] };
    let gone: Vec<_> = (0..5000).map(EntityId).collect();
    let mut found = [0; 4];
    let all = ServerMessage::carts(vec![cart; 300], gone.clone());
    for message in all.chain(ServerMessage::routes(vec![route; 300], gone)) {
        let (channel, bytes) = message.encode().unwrap();
        match ServerMessage::decode(channel, &bytes).unwrap() {
            ServerMessage::Carts { list, gone } => {
                (found[0], found[1]) = (found[0] + list.len(), found[1] + gone.len())
            }
            ServerMessage::Routes { list, gone } => {
                (found[2], found[3]) = (found[2] + list.len(), found[3] + gone.len())
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(found, [300, 5000, 300, 5000]);

    let point = PlayerCommand::PlaceLine {
        kind: TransportId(1),
        from: PortRef { entity: EntityId(1), port: 0 },
        to: PortRef { entity: EntityId(1), port: 0 },
        via: vec![far; 254],
    };
    let list: Vec<_> = (1..=200).map(|n| Numbered { number: n, after: n, command: point.clone() }).collect();
    let sizes: Vec<usize> = ClientMessage::commands(list)
        .map(|m| {
            assert!(m.encode().is_ok());
            let ClientMessage::Commands { list } = m else { panic!() };
            list.len()
        })
        .collect();
    assert_eq!(sizes.iter().sum::<usize>(), 200);

    let answers = (0..500)
        .map(|i| Answered {
            number: u32::MAX - 500 + i,
            step: u64::MAX,
            answer: Answer::Refused { why: Refusal::TooFar {} },
        })
        .collect();
    assert!(ServerMessage::answers(answers).all(|m| m.encode().is_ok()));
    let placed = vec![block(); 20_000];
    let gone = (0..5000).map(EntityId).collect();
    let counts: usize = ServerMessage::buildings(placed, gone)
        .map(|m| {
            assert!(m.encode().is_ok());
            let ServerMessage::Buildings { placed, removed } = m else { panic!() };
            placed.len() + removed.len()
        })
        .sum();
    assert_eq!(counts, 25_000);
    let changes = vec![(3, SiteChange::Remove { entity: EntityId(1) }); 9000];
    assert!(ServerMessage::site_changes(SiteId(1), changes).all(|m| m.encode().is_ok()));
    let events =
        vec![Event::Joined { player: PlayerId(1), name: "x".repeat(LONGEST_NAME_BYTES), team: TeamId(1) }; 5000];
    assert!(ServerMessage::events(events).all(|m| m.encode().is_ok()));
    assert_eq!(ServerMessage::events(vec![]).count(), 0);
}

#[test]
fn a_snapshot_comes_back() {
    let mut rng = Rng::new(2, "snapshot");
    for size in [0, 1, PART_BYTES - 1, PART_BYTES, PART_BYTES + 1, 5 * PART_BYTES] {
        let state: Vec<u8> = (0..size).map(|_| rng.next_u64() as u8).collect();
        let parts = ServerMessage::site_snapshot(SiteId(3), 8, &state).unwrap();
        let mut all = SnapshotParts::default();
        let mut whole = None;
        for message in &parts {
            assert_eq!(whole, None);
            let (channel, bytes) = message.encode().unwrap();
            let Ok(ServerMessage::SiteSnapshot { tick, part, parts, bytes, .. }) =
                ServerMessage::decode(channel, &bytes)
            else {
                panic!()
            };
            whole = all.add(tick, part, parts, bytes).unwrap();
        }
        assert_eq!(whole, Some(state));
    }
    assert!(ServerMessage::site_snapshot(SiteId(3), 8, &vec![0; LARGEST_SNAPSHOT]).is_some());
    assert!(ServerMessage::site_snapshot(SiteId(3), 8, &vec![0; LARGEST_SNAPSHOT + 1]).is_none());
}

#[test]
fn wrong_snapshot_parts_are_refused() {
    let full = || Blob(vec![1; PART_BYTES]);
    let mut all = SnapshotParts::default();
    assert_eq!(all.add(1, 1, 3, full()), Err(SnapshotError)); // no start
    assert_eq!(all.add(1, 0, 3, full()), Ok(None));
    assert_eq!(all.add(1, 2, 3, full()), Err(SnapshotError)); // one missing
    assert_eq!(all.add(1, 0, 3, full()), Ok(None));
    assert_eq!(all.add(2, 1, 3, full()), Err(SnapshotError)); // another tick
    assert_eq!(all.add(1, 0, 2, Blob(vec![1])), Err(SnapshotError)); // a short one in the middle
    assert_eq!(all.add(1, 0, 0, Blob(vec![])), Err(SnapshotError));
    assert_eq!(all.add(1, u16::MAX, 0, Blob(vec![])), Err(SnapshotError));
    // A newer snapshot replaces an unfinished one.
    assert_eq!(all.add(1, 0, 3, full()), Ok(None));
    assert_eq!(all.add(5, 0, 1, Blob(vec![9])), Ok(Some(vec![9])));
}

#[test]
fn a_token_is_never_shown() {
    let hello = ClientMessage::Hello {
        name: "Al".into(),
        team: TeamId(1),
        token: Token("secret".into()),
        run: 1,
        code: JoinCode::typed("SECRET"),
    };
    assert!(!format!("{hello:?}").to_lowercase().contains("secret"));
}

fn drain(inbox: &mut MoveInbox) -> Vec<u32> {
    std::iter::from_fn(|| inbox.next_step().map(|m| m.number())).collect()
}

#[test]
fn a_move_is_used_once_and_in_order() {
    let mut inbox = MoveInbox::default();
    inbox.receive(&[step(1), step(2)]);
    inbox.receive(&[step(1), step(2), step(3)]);
    assert_eq!(inbox.next_step(), Some(step(1).into()));
    inbox.receive(&[step(1), step(2), step(3), step(4)]); // the same packet late or twice
    assert_eq!(drain(&mut inbox), [2, 3, 4]);
    inbox.receive(&[step(3), step(4)]);
    assert_eq!((inbox.next_step(), inbox.done()), (None, 4));
    // 5 is missing, so 6 comes next; 5 is then too old.
    inbox.receive(&[step(6)]);
    assert_eq!(drain(&mut inbox), [6]);
    inbox.receive(&[step(5), step(6), step(7)]);
    assert_eq!(drain(&mut inbox), [7]);
    // The first version of a number counts.
    inbox.receive(&[step(8)]);
    inbox.receive(&[Move { jump: false, ..step(8) }]);
    assert_eq!(inbox.next_step(), Some(step(8).into()));
}

#[test]
fn a_dead_line_is_noticed_once() {
    let mut inbox = MoveInbox::default();
    let noticed =
        |inbox: &mut MoveInbox| (0..200).filter(|_| inbox.next_step().is_none() && inbox.fell_silent()).count();
    assert_eq!(noticed(&mut inbox), 0, "nobody was under way");
    inbox.receive(&[step(1)]);
    assert_eq!(noticed(&mut inbox), 1);
    assert_eq!(inbox.walked(), 1 + MoveInbox::MOST_HELD);
    inbox.receive(&[step(90)]);
    assert_eq!((inbox.next_step().is_some(), inbox.fell_silent()), (true, false));
    assert_eq!(noticed(&mut inbox), 1);
}

#[test]
fn a_held_step_is_told_as_walked() {
    let mut inbox = MoveInbox::default();
    assert_eq!((inbox.next_step(), inbox.walked()), (None, 0));
    inbox.receive(&[step(1)]);
    inbox.next_step();
    // Two steps with nothing new: the body walked on.
    inbox.next_step();
    inbox.next_step();
    assert_eq!((inbox.done(), inbox.walked()), (1, 3));
    // The late ones arrive together: what still waits is walked already.
    inbox.receive(&[step(2), step(3), step(4)]);
    inbox.next_step();
    assert_eq!((inbox.done(), inbox.walked()), (2, 4));
    inbox.next_step();
    inbox.next_step();
    assert_eq!((inbox.done(), inbox.walked()), (4, 4));
    // Never more than half a second ahead.
    (0..100).for_each(|_| assert!(inbox.next_step().is_none()));
    assert_eq!(inbox.walked(), 4 + MoveInbox::MOST_HELD);
}

/// A game that stood still made no movements for that time, so none are late.
#[test]
fn a_stall_is_forgotten_with_the_next_movement() {
    let mut inbox = MoveInbox::default();
    inbox.receive(&[step(1)]);
    inbox.next_step();
    (0..60).for_each(|_| assert!(inbox.next_step().is_none()));
    for n in 2..100 {
        inbox.receive(&[step(n)]);
        inbox.next_step();
        assert_eq!((inbox.done(), inbox.walked()), (n, n));
    }
}

#[test]
fn nobody_saves_up_moves() {
    let mut inbox = MoveInbox::default();
    for n in 1..=100 {
        inbox.receive(&[step(n)]);
    }
    assert_eq!(drain(&mut inbox), [95, 96, 97, 98, 99, 100]);
    inbox.receive(&[step(u32::MAX)]);
    assert_eq!(drain(&mut inbox), [u32::MAX]);
    inbox.receive(&[step(u32::MAX), step(1)]);
    assert_eq!(drain(&mut inbox), [0; 0]);
}

/// Steps on foot and with a sword in the hand share their numbers, and only somebody who has one in the hand fights.
#[test]
fn moves_and_swings_take_turns() {
    let mut inbox = MoveInbox::default();
    inbox.receive(&[step(1), step(2)]);
    inbox.receive(&[swing(2), swing(3), swing(4)]);
    inbox.receive(&[step(4), step(5)]);
    let all: Vec<Stride> = std::iter::from_fn(|| inbox.next_step()).collect();
    assert_eq!(all, [step(1).into(), step(2).into(), swing(3).into(), swing(4).into(), step(5).into()]);
    assert!(matches!(all[2].command(true), PlayerCommand::Fight { seen: 300, buttons: 5, .. }));
    let PlayerCommand::Move { right, forward, turn: 300, jump: false, sprint: false } = all[2].command(false) else {
        panic!()
    };
    assert_eq!((right.get(), forward.get()), (-1, 127));
}

/// However many are in sight, each message goes into one packet, and none are lost on the way.
#[test]
fn a_crowd_with_swords_is_split() {
    let far = Pos::new(i32::MIN, i32::MAX, i32::MIN);
    let large = |i| Blade {
        player: PlayerId(u32::MAX - i),
        team: TeamId(u16::MAX),
        pos: far,
        turn: u16::MAX,
        going: (i16::MIN, i16::MIN),
        yaw: i16::MIN,
        pitch: i16::MIN,
        yaw_speed: i16::MIN,
        pitch_speed: i16::MIN,
        reach: i16::MIN,
        lift: i16::MIN,
        doing: SwordDoing::WindsUp { stab: true, steps: 255 },
        since: u16::MAX,
        side: i16::MIN,
        gear: GearCode([191, 511, 511, 511, (1 << 17) - 1]),
    };
    // a fighter for whom every number is as large as it can be
    let mut bytes: Vec<u8> = vec![];
    ff_combat::Fighter::extremes(&mut bytes);
    let fighter = ff_combat::Fighter::from_bytes(&bytes).unwrap();
    let you = Some(OwnFighter { middle: far, fighter });
    let list: Vec<Blade> = (0..64).map(large).collect();
    let (mut back, mut own) = (vec![], 0);
    for m in ServerMessage::fighters(u64::MAX, u32::MAX, you, list.clone()) {
        let (channel, bytes) = m.encode().unwrap();
        assert!(bytes.len() <= LARGEST_LOSSY);
        let Ok(ServerMessage::Fighters { you, list, .. }) = ServerMessage::decode(channel, &bytes) else { panic!() };
        own += u32::from(you.is_some());
        back.extend(list);
    }
    assert_eq!((back, own), (list, 1));
    assert_eq!(ServerMessage::fighters(1, 1, None, vec![]).count(), 1);
    assert_eq!(ServerMessage::fighters(1, 1, you, vec![]).count(), 1);
}

/// Packets lost, repeated and mixed up: what comes out always rises, and with six in
/// each packet almost nothing is missing.
#[test]
fn moves_over_a_bad_line() {
    let mut rng = Rng::new(3, "moves");
    let (mut inbox, mut used, mut under_way) = (MoveInbox::default(), Vec::new(), Vec::new());
    for now in 1..=6000u32 {
        let packet: Vec<Move> = (now.saturating_sub(5).max(1)..=now).map(step).collect();
        for _ in 0..1 + rng.below(20) / 19 {
            if rng.below(100) >= 8 {
                under_way.push((now + 6 + rng.below(4) as u32, packet.clone()));
            }
        }
        under_way.retain(|(at, packet)| {
            if *at == now {
                inbox.receive(packet);
            }
            *at > now
        });
        used.extend(inbox.next_step().map(|m| m.number()));
    }
    assert!(used.windows(2).all(|two| two[0] < two[1]));
    assert!(used.len() > 5900, "only {} of 6000", used.len());
}

#[test]
fn a_join_code_can_be_read_out() {
    // Only letters: it goes into the clipboard of the player.
    let hello = |code: &str| [&[1, 1, 65, 0, 0, 0, code.len() as u8][..], code.as_bytes()].concat();
    assert!(ClientMessage::decode(Channel::Reliable, &hello("ABC")).is_ok());
    assert!(ClientMessage::decode(Channel::Reliable, &hello("A\nB")).is_err());
    let mut rng = Rng::new(4, "codes");
    let mut letters = std::collections::BTreeSet::new();
    for _ in 0..1000 {
        let code = JoinCode::from_random(rng.next_u64());
        assert_eq!(code.text().len(), 8);
        letters.extend(code.text().chars());
        let (a, b) = code.text().split_at(4);
        assert_eq!(JoinCode::typed(&format!(" {} - {b}\n", a.to_lowercase())), code);
    }
    assert_eq!(letters.iter().collect::<String>(), "ABCDEFGHJKMNPRSTWXYZ");
}

/// What is seen of a fighter is enough to put one there who looks the same.
#[test]
fn a_blade_makes_the_fighter_it_was_made_of() {
    let whole = ff_combat::Fighter { alive: true, ..<_>::default() };
    let field = ff_combat::Field { middle: Pos::new(5000, 100, -7000), scale: 1 };
    let all = [
        SwordDoing::Nothing {},
        SwordDoing::WindsUp { stab: true, steps: 30 },
        SwordDoing::Strikes { stab: false, spent: true },
        SwordDoing::Strikes { stab: true, spent: false },
        SwordDoing::Recovers {},
        SwordDoing::Reels {},
        SwordDoing::Guards {},
        SwordDoing::StepsAside {},
        SwordDoing::Lies {},
        SwordDoing::Down { how: 0 },
        SwordDoing::Down { how: 1 },
        SwordDoing::Down { how: 2 },
        SwordDoing::Down { how: 3 },
        SwordDoing::Holds { role: 0, act: 3 },
        SwordDoing::Holds { role: 5, act: 5 },
        SwordDoing::Ducks { lean: -25, guards: false },
        SwordDoing::Ducks { lean: 12, guards: true },
        SwordDoing::Kicks { which: 1 },
    ];
    for doing in all {
        let one = Blade { doing, ..blade() };
        assert_eq!(Blade::of(one.player, &field, &one.fighter(&field, whole)), one);
    }
    // from very far away it takes no part
    assert!(!blade().fighter(&ff_combat::Field { middle: Pos::new(300_000, 0, 0), scale: 1 }, whole).alive);
}

/// Every button of a fight gets to the server.
#[test]
fn all_buttons_of_a_swing_are_possible() {
    assert!(Swing { buttons: 31, ..swing(1) }.possible());
    assert!(!Swing { buttons: 32, ..swing(1) }.possible());
}
