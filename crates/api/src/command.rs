use crate::gear::{BrewAct, CraftAct, KeepAct};
use crate::{
    Aim, Arrival, Barter, DepositId, EntityId, Filter, GearAct, GroundAct, GuildAct, PlayerId, PortRef, RouteStop,
    Signal, Size, TeamId, TripId,
};
use ff_base::{wire_enum, wire_struct, Bad, Pos, Reader, Wire};
use ff_content::{
    ClockId, Guild, ItemId, Lines, MachineId, RecipeId, StageId, StructureId, Trade, TransportId, UnlockId, Works,
};
use std::collections::{BTreeMap, BTreeSet};

/// One piece of gear that a player owns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece {
    /// The goods it was made from, or that a weapon made by hand counts as.
    pub item: ItemId,
    /// Whose maker's mark it carries: the team of whoever first put it on. Between worlds `OWN_MAKER` stands for
    /// the team of whoever carries it, for team numbers differ from world to world.
    pub maker: TeamId,
    /// The blows it can still take or give, less than 512.
    pub left: u16,
    /// What it is put together from, as `ff_combat::Parts` and `ff_combat::Plies` pack it. 0 is what the factory makes.
    pub parts: u32,
    /// What it is beyond that, and what became of it. Nothing for one like any other.
    pub works: Works,
}

impl Piece {
    /// What is left of it and its parts in one number, as the lists of the ledger have it. For pieces from before there
    /// were parts it is what is left.
    pub fn packed(&self) -> u32 {
        u32::from(self.left & 511) | self.parts << 9
    }

    pub fn unpacked(item: ItemId, maker: TeamId, packed: u32) -> Self {
        Self { item, maker, left: (packed & 511) as u16, parts: packed >> 9, works: Works::default() }
    }
}

impl Wire for Piece {
    fn put(&self, out: &mut Vec<u8>) {
        self.item.put(out);
        self.maker.put(out);
        if !self.works.is_plain() {
            ((self.left & 511) | (MORE_PARTS as u16) << 9).put(out);
            (self.parts | WITH_WORKS).put(out);
            return self.works.put(out);
        }
        // as from when there were fewer parts, which had 7 bits; all of them set says that the parts follow
        let few = self.parts.min(MORE_PARTS);
        ((self.left & 511) | (few as u16) << 9).put(out);
        if few == MORE_PARTS {
            self.parts.put(out);
        }
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let mut piece = Self::unpacked(Wire::get(r)?, Wire::get(r)?, u16::get(r)?.into());
        if piece.parts == MORE_PARTS {
            piece.parts = Wire::get(r)?;
            if piece.parts & WITH_WORKS != 0 {
                piece.parts &= !WITH_WORKS;
                piece.works = Wire::get(r)?;
                // one form for each thing
                if piece.works.is_plain() || piece.parts >= 1 << 23 {
                    return Err(Bad::Value);
                }
                return Ok(piece);
            }
            if piece.parts < MORE_PARTS || piece.parts >= 1 << 23 {
                return Err(Bad::Value);
            }
        }
        Ok(piece)
    }
}

/// See `Piece::put`.
const MORE_PARTS: u32 = 127;
/// In the parts of the longer form: what the piece is beyond them follows.
const WITH_WORKS: u32 = 1 << 23;

/// What somebody fights with and wears, as `ff_combat::Gear` counts it: the weapon, the armour on head, body and limbs
/// with what it is of above its make, and what the weapon is put together from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct GearCode(pub [u32; 5]);

/// The weapon and the armour on head, body and limbs, all as the factory makes them.
impl From<[u8; 4]> for GearCode {
    fn from([weapon, head, body, limbs]: [u8; 4]) -> Self {
        Self([weapon.into(), head.into(), body.into(), limbs.into(), 0])
    }
}

/// Set in the first byte when the longer form follows. No weapon has so high a number.
const LONG_FORM: u8 = 0x40;

impl Wire for GearCode {
    /// Four bytes wherever the form from before there were so many materials can say it.
    fn put(&self, out: &mut Vec<u8>) {
        let [weapon, head, body, limbs, parts] = self.0;
        let weapon = weapon as u8 & !LONG_FORM;
        if head.max(body).max(limbs) < 16 && parts < MORE_PARTS {
            let above = [parts & 7, parts >> 3 & 3, parts >> 5];
            let [head, body, limbs] = [0, 1, 2].map(|n| ([head, body, limbs][n] | above[n] << 4) as u8);
            return [weapon, head, body, limbs].put(out);
        }
        [weapon | LONG_FORM].put(out);
        [head, body, limbs].iter().for_each(|n| (*n as u16).put(out));
        parts.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let [weapon] = <[u8; 1]>::get(r)?;
        if weapon & LONG_FORM != 0 {
            let [head, body, limbs] = [u16::get(r)?, u16::get(r)?, u16::get(r)?].map(u32::from);
            let parts = u32::get(r)?;
            // one form for each thing
            if head.max(body).max(limbs) < 16 && parts < MORE_PARTS {
                return Err(Bad::Value);
            }
            return Ok(Self([(weapon & !LONG_FORM).into(), head, body, limbs, parts]));
        }
        let all = <[u8; 3]>::get(r)?.map(u32::from);
        let [metal, grip, fitting] = all.map(|n| n >> 4);
        if metal > 7 || grip > 3 || fitting > 3 {
            return Err(Bad::Value);
        }
        let parts = metal | grip << 3 | fitting << 5;
        if parts == MORE_PARTS {
            return Err(Bad::Value); // written in the longer form
        }
        let [head, body, limbs] = all.map(|n| n & 15);
        Ok(Self([weapon.into(), head, body, limbs, parts]))
    }
}

/// See [`Piece::maker`]. No world has a team with this number.
pub const OWN_MAKER: TeamId = TeamId(u16::MAX);

wire_enum! {
    /// Everything that reaches the simulation from outside. All of it is logged.
    pub enum Command {
        1 Player { player: PlayerId, command: PlayerCommand },
        2 Server { command: ServerCommand },
    }
}

wire_enum! {
    /// What a player wants. Never what happens.
    pub enum PlayerCommand {
        /// Direction relative to the view. Holds until the next one.
        1 Move { right: Axis, forward: Axis, turn: u16, jump: bool, sprint: bool },
        /// `pos` is the middle of the floor.
        2 Place { kind: BuildKind, pos: Pos, turn: QuarterTurn },
        /// A belt, lift or shaft between two ports, through the points in `via`.
        3 PlaceLine { kind: TransportId, from: PortRef, to: PortRef, via: Vec<Pos> },
        4 Remove { entity: EntityId },
        5 SetRecipe { entity: EntityId, recipe: Option<RecipeId> },
        6 SetSwitch { entity: EntityId, on: bool },
        7 Take { entity: EntityId, item: ItemId, amount: u32 },
        8 Put { entity: EntityId, item: ItemId, amount: u32 },
        9 Mine { deposit: DepositId },
        /// Gathers wood at the tree that stands at `at`, like `Mine` until the player walks.
        83 Chop { at: Pos },
        /// Cold water on the hot rock behind an own Fire Stack.
        85 Quench { fire: EntityId },
        /// Offers fodder out of the bag to a wild animal within reach. A flock of sheep then follows this player, also
        /// from somebody else, and gives its wool beside an own Stock Pen. A wild horse belongs to the team from then on.
        111 Coax { animal: u16 },
        /// At the great clock, by a member of the team that is furthest with it: calls an early night, or a storm, over
        /// everybody. The bell rings before it comes, and then the clock needs a rest.
        112 TurnHour { storm: bool },
        /// Opens an own Flood Gate, or lets the logs in the bag go down an own Log Slide.
        89 Release { entity: EntityId },
        /// Sets how much a Mill Dam holds back, in percent, in steps of 5. Its own team sets what it likes;
        /// anybody else may only force it open (0), and only while a wheel of theirs loses water to it.
        95 Sluice { dam: EntityId, held: u8 },
        /// The hands let go of what they gather, at once and in the middle of a stroke. Fine when they gather nothing.
        118 StopGathering {},
        /// Takes a small find that lies or grows here, or what is in a chest of the land. Nothing is taken by walking
        /// past. `NoRoom` when the bag is full.
        109 PickUpFind { at: Pos },
        /// The next step at an own outline: goods go in, or a blow of the hammer falls.
        88 Raise { outline: EntityId },
        10 CraftByHand { recipe: RecipeId, times: u16 },
        /// Brings a part of what an unlock costs. It is reached with the last missing piece,
        /// and more than is missing is refused. `amount` 0 only when nothing is missing any
        /// more, which can be so after the content has changed.
        11 GiveForUnlock { unlock: UnlockId, item: ItemId, amount: u32 },
        /// The same for the big delivery that ends the team's stage.
        12 GiveForStage { item: ItemId, amount: u32 },
        /// At a Market Hall of the team, within reach. The team gets the coins.
        13 Sell { market: EntityId, item: ItemId, amount: u32 },
        14 Buy { market: EntityId, item: ItemId, amount: u32 },
        /// Empties the queue of `CraftByHand`. What has been begun is still finished.
        15 StopCrafting {},
        /// Puts the own bag, or a chest of the team, in this order: the items in `order` first,
        /// the rest after them as they lay. It only moves stacks, and lasts.
        94 Arrange { entity: Option<EntityId>, order: Vec<ItemId> },
        /// Takes `amount` off a stack of `item` in the own bag that has `stack` pieces, and lays it into a free
        /// slot. It stays a stack of its own; what is picked up later fills it like any other.
        103 SplitStack { item: ItemId, stack: u32, amount: u32 },
        /// How fast a machine works, in percent. Faster takes more power than it gives.
        16 SetSpeed { entity: EntityId, speed: u8 },
        /// Puts the broken safety pin of a shaft network back, at a generator or gearbox.
        17 ResetPin { entity: EntityId },
        /// What the exit `port` of a sorter lets through.
        18 SetFilter { entity: EntityId, port: u8, filter: Filter },
        /// The most a store takes of a good; `item` `None` for every good without a number of its own,
        /// so that `Some(0)` there keeps everything else out. `most` `None` lifts the limit. What is in
        /// the store stays, and hands and belts are stopped alike.
        123 SetStoreLimit { entity: EntityId, item: Option<ItemId>, most: Option<u32> },
        /// When a clutch of a shaft line opens by itself: 1 first, up to 3, and 0 never.
        49 SetRank { entity: EntityId, rank: u8 },
        /// Ties a signal rope between two things of the team, or cuts it. From a store, tank, belt or machine to a
        /// watcher it says what is watched, in place of what was watched before. From a lever, watcher or signal gate
        /// it goes to a gate, or to something with a switch, which is on only while all that is tied to it is on.
        107 Wire { from: EntityId, to: EntityId, on: bool },
        /// When a watcher or signal gate says yes.
        108 SetSignal { entity: EntityId, signal: Signal },
        /// Raiders whose team has a homing stone standing at home: back there, without loot.
        /// The server finishes it; moving or a hit stops it. Once in a raid.
        19 UseHomingStone {},
        /// Agrees to a raid at this hour. When half of the team does, all are bound. Hours count
        /// from 1970.
        20 SignUp { hour: u32 },
        /// Where to wake after being struck down: beside this bedroll of the own team, or where it began. Also while lying.
        84 WakeAt { bed: Option<EntityId> },
        /// Takes the own agreement back, until sign-up closes.
        21 CancelSignUp {},
        /// One blow against a wall of the team that is raided.
        22 Damage { structure: EntityId },
        /// Starts to pull the key part out. The server finishes it; moving or a hit stops it.
        23 Steal { machine: EntityId },
        24 DropPart {},
        25 PickUpPart {},
        /// Puts a key part from the bag into a machine.
        26 PlacePart { machine: EntityId, item: ItemId },
        /// Through the portal, to the team that is raided.
        27 Cross { raid: u64 },
        /// Out again, alive and with everything carried.
        28 Exit {},
        /// Puts a defence tool of the raided team out of order with an item, which is used up.
        /// The server finishes it; moving or a hit stops it.
        29 BeatTool { structure: EntityId, item: ItemId },
        /// Into the saddle of a horse, into a skiff or to the handles of a hand cart. From then on
        /// `Move` steers it, and the player is where it is. Or along on a cart, wagon or barge
        /// of the own team, which goes on with its round.
        30 Mount { entity: EntityId },
        /// Off again, to a free place beside it.
        31 Dismount {},
        /// A round of stops for horse carts: a new one, or in place of an old one that has
        /// no carts. `Remove` takes it away again. Given at one of its yards.
        32 SetRoute { route: Option<EntityId>, stops: Vec<RouteStop> },
        /// Puts one more cart on a route, at the nearest of its yards. `Remove` gives back
        /// a cart with everything on it.
        33 AssignCart { route: EntityId, kind: TransportId },
        /// Shuts or opens a door or gate of the own team, within reach. `Blocked` when
        /// somebody, a horse or a belt is in the way of its leaf.
        34 SetDoor { entity: EntityId, shut: bool },
        /// Pays for the next tier of a machine. If it asks for a key part, `PlacePart` puts
        /// that in.
        35 Upgrade { entity: EntityId },
        /// Mends an own wall, floor, door or gate during a raid, for the share of its price
        /// that the damage is of its health. `Busy` while a raider is at it.
        55 Repair { structure: EntityId },
        /// Puts a part from the bag into a slot of a machine (0 tool, 1 drive, 2 mount), or
        /// takes it out into the bag.
        40 SetPart { machine: EntityId, slot: u8, item: Option<ItemId> },
        /// Lays a belt or lift of another kind in the place of this one. The goods stay on it, the
        /// price of the old one comes back and the new one is paid. It gets a new id.
        41 Replace { entity: EntityId, kind: TransportId },
        /// A machine that digs becomes another kind where it stands, keeping what hangs on it.
        45 Refit { entity: EntityId, kind: MachineId },
        /// Takes the sword in the hand. From then on `Fight` moves the player, not `Move`.
        36 Draw {},
        /// Puts it away. `Busy` in the middle of a strike, a guard or a blow whose end is still
        /// open.
        37 Sheathe {},
        /// What somebody with a sword in the hand wants in one step. Holds until the next one.
        /// Angles in 1/1000 degree: where the hand points, `yaw` to the right and `pitch` up as
        /// seen from the body. `turn` is where the body wants to face. `reach` 1 for a thrust, -1
        /// for hands held close. `buttons`: 1 strike, 2 guard, 4 step aside, 8 duck, 16 kick. `seen` is the step in
        /// which the others were as the player's screen shows them now.
        38 Fight { seen: u64, yaw: i32, pitch: i32, turn: u16, reach: i8, buttons: u8, right: Axis, forward: Axis },
        /// Takes all of them down together, each with the lines that hang on it, or none.
        /// What doesn't fit into the bag waits in a parcel at the player's feet; `Take`
        /// empties it. Horses and hand carts too, but no carts on routes and no routes.
        39 RemoveMany { entities: Marked },
        /// Takes up one or two trades, or lays them down. Only on the own team's land.
        /// Refused when the bag holds more than would fit afterwards.
        56 ChooseTrades { first: Option<Trade>, second: Option<Trade> },
        /// Learns a skill, by its number in the content, or gives it back. Only on the own team's land.
        79 SetSkill { skill: u8, on: bool },
        /// Uses a skill that needs a word: which one follows from what the player is doing. With a weapon in the hand it
        /// is thrown at whom they aim at, or else a war cry; else walls hold fast during a
        /// raid, a broken wall stands again, or the player looks around. `Busy` while it rests.
        86 UseSkill {},
        /// Eats a meal or drinks a drink out of the bag.
        57 Eat { item: ItemId },
        /// Drinks a few handfuls of open water where one stands. `NotPossibleHere` away from water,
        /// `Invalid` with no thirst at all.
        113 DrinkWater {},
        /// Treats an own wound with something out of the bag. It takes some seconds of standing still with empty
        /// hands, and is used up only at the end. `part`: 0 head, 1 chest, 2 belly, 3 left arm, 4 right arm,
        /// 5 left leg, 6 right leg. `NotPossibleHere` when it would not help there.
        60 Treat { item: ItemId, part: u8 },
        /// Treats a wounded player of the own team close by, faster than they could. The world chooses the wound and,
        /// out of the bag of the one who treats, what helps most for its time. As above, a step of theirs ends it;
        /// so does a blow on either of the two.
        92 TreatMate { mate: PlayerId },
        /// Brings goods to a guild clock within reach. `bonus` 0 mends it; 1 to 4 choose what
        /// a mended clock helps with, and the first choice costs nothing: `amount` 0.
        42 GiveForClock { clock: ClockId, bonus: u8, item: ItemId, amount: u32 },
        /// Keeps one of the drawings that a clock of the team offers.
        43 KeepDrawing { clock: ClockId, unlock: UnlockId },
        /// Joins a guild. The first one is free; changing over takes that guild's price out of the bag.
        46 ChooseGuild { guild: Guild },
        /// Everything else that has to do with guilds, see `GuildAct`.
        114 Guild { act: GuildAct },
        /// Refines an own machine: so many steps in each line from now on. What is added is paid for out of the bag, and what
        /// is taken out gives nothing back.
        115 Refine { machine: EntityId, lines: Lines },
        /// What a prospector does with a dowsing rod, see `GroundAct`.
        116 Ground { act: GroundAct },
        /// Sets what the team works towards, for everybody in it, or takes the goal away. Anybody of the team may.
        117 Aim { at: Option<Aim> },
        /// Chooses what to fight with and wear, as `ff-combat` counts them: the weapon, then head,
        /// body and limbs. Holds from then on. `Busy` while a sword is drawn nearby.
        44 Equip { gear: GearCode },
        /// Makes the own piece of this kind that is in use whole again, for goods from the bag.
        62 Mend { item: ItemId },
        /// Smiths a weapon or a piece of armour by hand from goods in the bag and takes it in use. `what` and `work` are
        /// as `ff_combat::Smithed` and `ff_combat::good_work` have them, `parts` as `Piece::parts`. Refused where `Equip`
        /// is, and on an expedition. Whoever has three of a kind already gives up the most worn one.
        80 Forge { what: u8, parts: u32, work: [u8; 6] },
        /// Everything else that is done with gear, see `GearAct`.
        99 Gear { act: GearAct },
        /// A mark on the team's map, at a place on the land in millimetres. `kind` is one of
        /// `MARK_KINDS`.
        47 Mark { x: i32, z: i32, kind: u8 },
        /// Anybody of the team may take a mark away.
        48 Unmark { mark: EntityId },
        /// Puts a barter offer on a cart yard of the own team, within reach, or takes it off.
        /// Carts of other teams with a stop there swap goods as it says.
        50 OfferTrade { yard: EntityId, offer: Option<Barter> },
        /// A raider takes from a cart of the raided team what the sack still holds, and stops
        /// it for a while.
        51 RobCart { cart: EntityId },
        /// A raider takes from a chest or machine of the raided team what the sack still holds.
        /// The raider's client never learns what is in there, so the world chooses.
        61 RobStore { store: EntityId },
        /// Digs a cellar under an own floor: a store that no other team is told of. From then on `Put` and `Take` at that
        /// floor fill and empty it. Raiders find it only by knocking on the floor, which is `RobStore` too.
        93 DigCellar { floor: EntityId },
        /// `on`: sets a clockwork spider down at the own feet and steers it, or goes on with the own one that waits. From
        /// then on `Move` and `Creep` are its steps, and the own body stands there. Not `on`: lets go, and it waits.
        101 SteerSpider { on: bool },
        /// A hand on a spider within reach. One of the own team goes into the bag. One of another team is caught, and
        /// one that lies there already is taken apart. The number is that by which it is told of among the bodies.
        102 TakeSpider { spider: PlayerId },
        /// Takes the order the wharf posted to the team, at its Market Hall.
        52 AcceptOrder { market: EntityId, item: ItemId },
        /// Hands goods from the bag over for that order.
        53 DeliverOrder { market: EntityId, item: ItemId, amount: u32 },
        /// At the own Market Hall: goods from the bag for a public work, by its number. Only what it still needs is taken.
        122 GiveForWork { market: EntityId, work: u8, item: ItemId, amount: u32 },
        /// Has the villages bring a good to this chest from now on, for a small team, or nothing any more.
        76 AskVillage { store: EntityId, item: Option<ItemId> },
        /// The team's maker's mark, 1 to [`CRESTS`]. No two teams have the same.
        54 SetCrest { crest: u8 },
        /// Chooses how to look, to others and in the own hands. Holds from then on; at any time.
        58 SetLook { look: Look },
        /// Marks a thing of the own bag, by its kind: 0 nothing, 1 a favourite, 2 locked.
        124 Keep { item: ItemId, mark: u8 },
        /// Like `CraftByHand`, but `times` counts single pieces of what the recipe makes. A run that gives several
        /// hands over one; the rest is kept for the player and given out on the next ones, with no goods and no time.
        125 CraftPieces { recipe: RecipeId, times: u16 },
        /// The nearest free horse of the team comes here, if it hears it: within `horse_call_mm`.
        77 CallHorse {},
        /// Walks bent low, until the next `Move`: slow, quiet and seen later. As there, relative to the view.
        90 Creep { right: Axis, forward: Axis, turn: u16 },
        /// Wraps an own machine in wool and grease, so that it is heard less far and works slower, or takes that off
        /// again. The goods go from the bag into it, and come back.
        96 Muffle { machine: EntityId, on: bool },
        /// Beside an own apprentice's stand: from now on it watches what the player does, or, `on` false, it has seen
        /// enough and does the same over and over.
        97 Teach { stand: EntityId, on: bool },
        /// Winds an own apprentice up, by hand for a few minutes or with a Winding Spring from the bag for long.
        98 Wind { stand: EntityId, spring: bool },
        /// On an expedition: from the bag into the safe pocket, whose content comes home also after a death, or back
        /// `out` of it. Not in with a key part, and not within 10 s of a hit.
        81 Pocket { item: ItemId, amount: u32, out: bool },
        /// Lays something out of the bag on the ground at the player's feet. At home it is a parcel of the team, and
        /// whoever of the team takes it has it. On an expedition what was found is for anybody; what was brought is
        /// only for its owner until their trip is over.
        82 DropItems { item: ItemId, amount: u32 },
        /// A hand on a clockwork hound of the own team, within reach: it is wound up when it has nearly run down, else
        /// it follows, or stays. `CallHorse` sends one that follows for what lies around, or calls it.
        100 Heel { hound: EntityId },
        /// Lays goods from the bag out for a player of another team who stands at the same Market Hall, or changes
        /// the lot, which takes back both agreements. An empty lot asks for a gift. At most [`MOST_DEALT`] kinds.
        104 DealOffer { with: PlayerId, goods: BTreeMap<ItemId, u32> },
        /// Agrees to the lot of theirs with the number `seen`; `Invalid` when it has changed since. When both have
        /// agreed, the two lots change bags at once, or nothing does.
        105 DealAgree { with: PlayerId, seen: u64 },
        /// Takes the own lot back, or turns theirs down. Nothing moves.
        106 DealEnd { with: PlayerId },
        /// Hands goods from the bag over for the team at the great event where the player stands: no more than it still
        /// asks for.
        119 GiveToCall { item: ItemId, amount: u32 },
        /// A small player returns to full size, where there is room for them.
        120 Grow {},
        /// Takes hold of a hand crank, or lets it go. It turns only while held.
        126 Crank { machine: EntityId, on: bool },
    }
}

impl PlayerCommand {
    /// Whether only a small player can do it, where the two sizes differ: everything that places, changes, loads,
    /// empties or takes away what is built. Every command is listed, so that a new one has to be sorted in. What
    /// raiders do to others is ruled by the raids (`OnlySmall` for them comes with their rules).
    pub fn needs_small(&self) -> bool {
        match self {
            Self::Place { .. }
            | Self::PlaceLine { .. }
            | Self::Remove { .. }
            | Self::RemoveMany { .. }
            | Self::SetRecipe { .. }
            | Self::SetSwitch { .. }
            | Self::SetSpeed { .. }
            | Self::SetRank { .. }
            | Self::SetFilter { .. }
            | Self::SetStoreLimit { .. }
            | Self::Crank { .. }
            | Self::SetSignal { .. }
            | Self::Wire { .. }
            | Self::ResetPin { .. }
            | Self::SetDoor { .. }
            | Self::Arrange { entity: Some(_), .. }
            | Self::Take { .. }
            | Self::Put { .. }
            | Self::Release { .. }
            | Self::Sluice { .. }
            | Self::Raise { .. }
            | Self::Upgrade { .. }
            | Self::Repair { .. }
            | Self::SetPart { .. }
            | Self::Replace { .. }
            | Self::Refit { .. }
            | Self::PlacePart { .. }
            | Self::BeatTool { .. }
            | Self::SetRoute { .. }
            | Self::AssignCart { .. }
            | Self::OfferTrade { .. }
            | Self::DigCellar { .. }
            | Self::Refine { .. }
            | Self::Muffle { .. }
            | Self::Teach { .. }
            | Self::Wind { .. }
            | Self::Heel { .. }
            | Self::Sell { .. }
            | Self::Buy { .. }
            | Self::AcceptOrder { .. }
            | Self::DeliverOrder { .. }
            | Self::GiveForWork { .. }
            | Self::AskVillage { .. }
            | Self::Quench { .. } => true,
            // What is made or changed at a built workshop or vat, and a hand lent to a machine.
            Self::Gear { act } => match act {
                GearAct::Craft { act } => !matches!(
                    act,
                    CraftAct::Wear { .. } | CraftAct::Second { .. } | CraftAct::Change {} | CraftAct::Don { .. }
                ),
                GearAct::Keep { act } => !matches!(act, KeepAct::Plate { .. }),
                GearAct::Brew { act } => matches!(act, BrewAct::Set { .. } | BrewAct::Fill { .. }),
                // What the claw takes up, the world looks at.
                GearAct::Wind { .. } | GearAct::Arm { .. } => false,
            },
            Self::Guild { act } => matches!(act, GuildAct::LendHand { .. }),
            Self::Arrange { entity: None, .. }
            | Self::Move { .. }
            | Self::Creep { .. }
            | Self::Mine { .. }
            | Self::Chop { .. }
            | Self::Coax { .. }
            | Self::TurnHour { .. }
            | Self::StopGathering {}
            | Self::PickUpFind { .. }
            | Self::CraftByHand { .. }
            | Self::StopCrafting {}
            | Self::CraftPieces { .. }
            | Self::Keep { .. }
            | Self::SplitStack { .. }
            | Self::GiveForUnlock { .. }
            | Self::GiveForStage { .. }
            | Self::GiveForClock { .. }
            | Self::KeepDrawing { .. }
            | Self::GiveToCall { .. }
            | Self::UseHomingStone {}
            | Self::SignUp { .. }
            | Self::CancelSignUp {}
            | Self::WakeAt { .. }
            | Self::Damage { .. }
            | Self::Steal { .. }
            | Self::RobCart { .. }
            | Self::RobStore { .. }
            | Self::DropPart {}
            | Self::PickUpPart {}
            | Self::Cross { .. }
            | Self::Exit {}
            | Self::Mount { .. }
            | Self::Dismount {}
            | Self::CallHorse {}
            | Self::Draw {}
            | Self::Sheathe {}
            | Self::Fight { .. }
            | Self::ChooseTrades { .. }
            | Self::ChooseGuild { .. }
            | Self::SetSkill { .. }
            | Self::UseSkill {}
            | Self::Eat { .. }
            | Self::DrinkWater {}
            | Self::Treat { .. }
            | Self::TreatMate { .. }
            | Self::Ground { .. }
            | Self::Aim { .. }
            | Self::Equip { .. }
            | Self::Mend { .. }
            | Self::Forge { .. }
            | Self::Mark { .. }
            | Self::Unmark { .. }
            | Self::SetCrest { .. }
            | Self::SetLook { .. }
            | Self::SteerSpider { .. }
            | Self::TakeSpider { .. }
            | Self::Pocket { .. }
            | Self::DropItems { .. }
            | Self::DealOffer { .. }
            | Self::DealAgree { .. }
            | Self::DealEnd { .. }
            | Self::Grow {} => false,
        }
    }

    /// Done with the hands from a menu: a drawn weapon is put away by itself for it, when the fight allows that.
    pub fn from_menu(&self) -> bool {
        matches!(
            self,
            Self::CraftByHand { .. }
                | Self::CraftPieces { .. }
                | Self::Eat { .. }
                | Self::Treat { .. }
                | Self::SplitStack { .. }
                | Self::DropItems { .. }
                | Self::Pocket { .. }
                | Self::Take { .. }
                | Self::Put { .. }
                | Self::Arrange { .. }
                | Self::Forge { .. }
                | Self::Equip { .. }
                | Self::Mend { .. }
                | Self::Gear { act: GearAct::Craft { act: crate::CraftAct::Change {} | crate::CraftAct::Don { .. } } }
        )
    }
}

wire_enum! {
    pub enum BuildKind {
        1 Machine { id: MachineId },
        /// A splitter, merger or gearbox. Lines go through `PlaceLine`.
        2 Junction { id: TransportId },
        3 Structure { id: StructureId },
        /// A riding horse or a hand cart. Once it stands there it is no building any more.
        4 Vehicle { id: TransportId },
    }
}

wire_enum! {
    /// What the server itself reports to the simulation.
    pub enum ServerCommand {
        /// First command after every start. `epoch` rises with each start.
        1 Started { epoch: u32 },
        /// A new player, or one who comes back. `name` tells them apart. The world refuses
        /// one that is empty, longer than `LONGEST_NAME` or holds control characters.
        2 Join { name: String, team: TeamId },
        /// The connection is gone. The body stays where it is.
        3 Leave { player: PlayerId },
        /// The next full hour begins in so many ticks. The simulation has no clock.
        10 HourAhead { hour: u32, in_ticks: u32 },
        /// A world knows only its own side. Each direction of a match is its own raid.
        11 RaidOpens { raid: u64, hour: u32, team: TeamId, side: RaidSide, raiders: u8 },
        /// The lobby found nobody for this team.
        12 NoRaid { team: TeamId, hour: u32 },
        /// Called off: a server was down. Then it was as if there had been no raid.
        13 RaidCloses { raid: u64, called_off: bool },
        /// This hour has begun and no lobby finds opponents: the world matches its own teams.
        14 MatchHere { hour: u32 },
        20 Depart { player: PlayerId, home: u64, host: u64 },
        21 TripOpened { trip: TripId },
        22 TripEnded { trip: TripId, goods: BTreeMap<ItemId,u64> },
        23 OpenRound { size: Size },
        24 Admit { group: Vec<Arrival> },
        25 TurnAway { trip: TripId },
        26 Settled { trip: TripId },
        /// A raider from another world, whose trip is open. `raid` is the one they join.
        30 VisitRaid { raid: u64, name: String, trip: TripId, goods: BTreeMap<ItemId,u64> },
        /// The ledger has closed that trip with what the world said goes home.
        31 VisitSettled { trip: TripId },
        /// The pieces of gear that cross with a trip. It comes just before the command that moves the player: at home
        /// before `TripEnded`, with those that come back; on the host before `Admit` or `VisitRaid`, with those that
        /// arrive.
        32 CarryPieces { trip: TripId, pieces: Vec<Piece> },
        /// Told to a round before a group of this team is admitted: how far the team is at home, and which of the goods
        /// that lie in chests it can make. Chests hold things for the team that opens them.
        33 TeamAhead { team: TeamId, stage: StageId, makes: Vec<ItemId> },
        /// Told to a round before a group of this team is admitted: the kinds of things that its players have asked
        /// for at the gate, as the loot tables count them, from 1.
        34 TeamWants { team: TeamId, kinds: Vec<u8> },
        /// What a raider of this world did in the other one, as the ledger has it from there. It comes just before
        /// `TripEnded`. Heard twice, it counts once.
        35 RaidedThere { trip: TripId, deeds: Deeds },
        36 NeverWent { trip: TripId },
    }
}

wire_struct! {
    /// What a raider did on a trip to another world. That world says so when it closes the trip, never a client.
    #[derive(Copy, Default)]
    pub struct Deeds {
        /// They really attacked the base, and did not just stand outside.
        pub attacked: bool,
        /// They fell, or their body was taken for lost, while the raid went on: they are out of it.
        pub fell: bool,
        /// Pieces of wall that broke under their blow.
        pub walls: u32,
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum RaidSide {
        /// The team goes through the portal.
        1 Raiding {},
        /// Raiders come into this world.
        2 Raided {},
    }
}

wire_enum! {
    /// Why a command was not carried out. Nothing changed in that case.
    pub enum Refusal {
        1 NoSuchThing {},
        2 TooFar {},
        3 NotYours {},
        4 NotUnlocked {},
        5 NotEnoughItems {},
        6 NoRoom {},
        7 Blocked {},
        8 PortTaken {},
        9 WrongPort {},
        10 TooLong {},
        11 TooSteep {},
        12 AcrossSites {},
        13 NotPossibleHere {},
        14 Busy {},
        15 NotInGame {},
        16 Invalid {},
        /// The team has as many sites as it may.
        17 TooManySites {},
        /// Building and working what is built is for small hands.
        18 OnlySmall {},
        /// A full-size body would not fit here. `clear` is the nearest place where it would.
        20 NoRoomToGrow { clear: Option<Pos> },
        21 NotWhileRiding {},
        /// Pulls a cart, carries a key part.
        22 NotWhileHauling {},
        /// Lies on the ground, or was hit a moment ago.
        23 NotWhileFighting {},
        24 AlreadySmall {},
        /// The thing is locked: it is not dropped, sold, used up or put away until the lock is off.
        25 Locked {},
    }
}

/// How far one way of movement is pressed: -127 to 127, so that both ways are equally fast.
/// Other bytes are refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Axis(i8);

impl Axis {
    /// -128 counts as -127.
    pub fn new(part: i8) -> Self {
        Self(part.max(-i8::MAX))
    }

    pub fn get(self) -> i8 {
        self.0
    }
}

impl Wire for Axis {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        Some(i8::get(r)?).filter(|n| *n != i8::MIN).map(Self).ok_or(Bad::Value)
    }
}

/// So many kinds of goods fit into one lot of a trade.
pub const MOST_DEALT: usize = 8;
/// What `Event::Deal` says: somebody lays out goods for you, the goods have changed bags, it is off.
pub const DEAL_ASKED: u8 = 0;
pub const DEAL_STRUCK: u8 = 1;
pub const DEAL_OFF: u8 = 2;

/// Kinds of marks on the map: 0 meet here, 1 danger, 2 dig here.
pub const MARK_KINDS: u8 = 3;
/// A team has at most so many marks.
pub const MOST_MARKS: usize = 20;

/// How something stands: 0 to 3 quarter turns, see `Pos::quarter_turns`. Other bytes are
/// refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct QuarterTurn(u8);

impl QuarterTurn {
    /// Four are a whole turn and count as none.
    pub fn new(turns: u8) -> Self {
        Self(turns % 4)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Wire for QuarterTurn {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        Some(u8::get(r)?).filter(|n| *n < 4).map(Self).ok_or(Bad::Value)
    }
}

/// Things that one command takes down together: 1 to `Marked::MOST`, none twice. Written in
/// rising order, so the order in which they were marked can't matter. Other bytes are refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Marked(BTreeSet<EntityId>);

impl Marked {
    pub const MOST: usize = 50;

    /// `None` when there is nothing, too much, or something twice.
    pub fn new(entities: &[EntityId]) -> Option<Self> {
        let set: BTreeSet<EntityId> = entities.iter().take(Self::MOST + 1).copied().collect();
        (set.len() == entities.len()).then_some(Self(set)).filter(Self::good)
    }

    fn good(&self) -> bool {
        (1..=Self::MOST).contains(&self.0.len())
    }

    /// In rising order.
    pub fn iter(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.0.iter().copied()
    }
}

impl Wire for Marked {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        Some(Self(Wire::get(r)?)).filter(Self::good).ok_or(Bad::Value)
    }
}

/// How a player has chosen to look, several choices in each byte: see `Look::choices`. Only the picture
/// reads it. All zero is how everybody looks who never chose.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Look {
    head: u8,
    hair: u8,
    clothes: u8,
}

impl Wire for Look {
    fn put(&self, out: &mut Vec<u8>) {
        self.bytes().iter().for_each(|b| b.put(out));
    }
    /// Whether these choices exist is for the world to say.
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let (head, hair, clothes) = Wire::get(r)?;
        Ok(Self { head, hair, clothes })
    }
}

/// Where each choice of a `Look` lies: which byte, from which bit on, how many bits.
const PLACES: [(usize, u8, u8); 9] =
    [(0, 0, 3), (1, 0, 1), (2, 0, 3), (0, 3, 3), (1, 1, 2), (2, 3, 3), (1, 5, 3), (1, 3, 2), (0, 6, 2)];

impl Look {
    /// How long each list of choices is: skin, without the cap, dye of the clothes, face, build, hair, its colour, beard,
    /// figure. The Smith and the Millwright have a face and hair of their own, so for them those choices only wait.
    pub const CHOICES: [u8; 9] = [5, 2, 6, 5, 3, 5, 5, 4, 3];

    /// Each a place in its list, in the order of `CHOICES`.
    pub fn choices(self) -> [u8; 9] {
        let bytes = self.bytes();
        PLACES.map(|(byte, from, bits)| bytes[byte] >> from & ((1 << bits) - 1))
    }

    pub fn of(choices: [u8; 9]) -> Option<Self> {
        let mut bytes = [0; 3];
        for ((n, of), (byte, from, _)) in choices.into_iter().zip(Self::CHOICES).zip(PLACES) {
            if n >= of {
                return None;
            }
            bytes[byte] |= n << from;
        }
        let [head, hair, clothes] = bytes;
        Some(Self { head, hair, clothes })
    }

    pub fn bytes(self) -> [u8; 3] {
        [self.head, self.hair, self.clothes]
    }

    /// Only what `of` can give.
    pub fn from_bytes([head, hair, clothes]: [u8; 3]) -> Option<Self> {
        let told = Self { head, hair, clothes };
        Self::of(told.choices()).filter(|look| *look == told)
    }

    /// In one number, as the engine has it: the three bytes, the first one lowest.
    pub fn packed(self) -> u32 {
        u32::from_le_bytes([self.head, self.hair, self.clothes, 0])
    }

    pub fn from_packed(packed: u32) -> Option<Self> {
        let [head, hair, clothes, 0] = packed.to_le_bytes() else { return None };
        Self::from_bytes([head, hair, clothes])
    }
}

/// So many maker's marks there are, numbered from 1.
pub const CRESTS: u8 = 12;

/// The mark on what a team makes: the one it chose, else the one of its number.
pub fn crest_of(chosen: Option<u8>, team: crate::TeamId) -> u8 {
    chosen.unwrap_or((u32::from(team.0) % u32::from(CRESTS)) as u8 + 1)
}
