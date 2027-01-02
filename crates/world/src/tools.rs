//! What hands get: a tree wants an axe and rock a pickaxe, rarer ores a better one. The best tool in the bag is used by
//! itself, and one of a player's own comes into the hand by itself too. Without one, sticks and loose stones come off,
//! which make the first tools. The rule is `Content::by_hand`, so that the client shows the same.
//!
//! Own tools are put together from parts, see docs/plan/TOOLS.md. What each head does beyond being quick is here.

use crate::{stacks, Piece, World};
use ff_api::{Event, PlayerId, Stack};
use ff_base::Rng;
use ff_content::{ByHand, Does, Habit, ItemId, OwnTool, RodHears, Stat, ToolKind, Trick, CHOSEN_TOOLS};
use ff_progress::Work;
use std::sync::Arc;

/// How much faster a swing makes anybody at most, in percent.
const MOST_SWING: u32 = 300;

/// The place of the tool, see [`ff_content::PLACES`].
pub(crate) const TOOL: usize = 8;

fn habit_of(kind: ToolKind) -> Habit {
    match kind {
        ToolKind::Axe => Habit::Felling,
        ToolKind::Pick => Habit::Mining,
        ToolKind::Sickle => Habit::Reaping,
        ToolKind::Spade => Habit::Digging,
        ToolKind::Rod => Habit::Listening,
    }
}

impl World {
    pub(crate) fn own_tools(&self, player: PlayerId) -> Vec<OwnTool> {
        let pieces = self.pieces(player).iter().map(|p| (p.item, p.parts, p.works.tag));
        self.content.own_tools(pieces, |place| self.fights.kits.on(player, place.into()))
    }

    /// `ByHand::own` is which of the pieces of this player it is.
    pub(crate) fn by_hand(&self, player: PlayerId, item: ItemId) -> ByHand {
        let bag = self.players.get(player).map(|p| &p.bag);
        self.content.by_hand(item, |i| bag.map_or(0, |b| b.count(i)), &self.own_tools(player))
    }

    /// The rod they hear with, for what they look for. See `Content::best_rod`.
    pub fn rod(&self, player: PlayerId) -> Option<RodHears> {
        let bag = self.players.get(player)?.bag.slots().iter().flatten().map(|s| s.item);
        self.content.best_rod(self.seeks(player), bag, &self.own_tools(player))
    }

    /// The piece that is on in the place of the tool.
    fn tool_at(&self, player: PlayerId) -> Option<usize> {
        self.fights.tagged(player, self.fights.kits.on(player, TOOL)?)
    }

    /// The own tool in somebody's hand.
    pub fn held_tool(&self, player: PlayerId) -> Option<&Piece> {
        self.tool_at(player).map(|n| &self.pieces(player)[n])
    }

    /// The tool that waits in somebody's hand, who used `last` one the last time.
    pub fn tool_at_hand(&self, player: PlayerId, last: Option<ItemId>) -> Option<ItemId> {
        let bag = self.players.get(player)?.bag.slots();
        let own = self.held_tool(player).map(|p| p.item);
        self.content.tool_at_hand(last, own.into_iter().chain(bag.iter().flatten().map(|s| s.item)))
    }

    /// The tool in the hands of somebody who gathers right now.
    pub fn tool_used(&self, player: PlayerId) -> Option<ItemId> {
        let (_, item) = self.players.miners().find(|(who, _)| *who == player)?;
        self.by_hand(player, item).tool
    }

    /// Before the players move, after their paces are set: who lost the tool stops, and an own tool comes into the hand
    /// of who gathers with it.
    pub(crate) fn set_tool_paces(&mut self) {
        let miners: Vec<_> = self.players.miners().collect();
        for (player, item) in miners {
            let hand = self.by_hand(player, item);
            if hand.item != item {
                self.players.stop_mining(player);
            } else if let Some(n) = hand.own {
                self.take_up(player, n);
            }
        }
    }

    pub(crate) fn take_up(&mut self, player: PlayerId, n: usize) {
        let tag = self.pieces(player)[n].works.tag;
        if tag == 0 || self.tool_at(player) == Some(n) || self.may_change_gear(player).is_err() {
            return;
        }
        self.put_on(player, tag);
    }

    /// The own tool at `n` goes before faster ones of its kind from now on, or no longer does. Whether that is new.
    pub(crate) fn choose_tool(&mut self, player: PlayerId, n: usize, wants: bool) -> bool {
        let piece = self.pieces(player)[n];
        let Some(made) = self.content.made(piece.item, piece.parts) else { return false };
        let (place, tag) = (CHOSEN_TOOLS + made.kind as u8, piece.works.tag);
        let on = &mut self.fights.kit_mut(player).on;
        let was = on.get(&place) == Some(&tag);
        if wants && tag > 0 {
            on.insert(place, tag);
        } else if was {
            on.remove(&place);
        }
        was != wants
    }

    /// The own tool with this tag goes before others of its kind, unless another one of them does already.
    pub(crate) fn choose_if_none(&mut self, player: PlayerId, tag: u16) {
        let Some(n) = self.fights.tagged(player, tag) else { return };
        let piece = self.pieces(player)[n];
        let place = self.content.made(piece.item, piece.parts).map(|m| usize::from(CHOSEN_TOOLS) + m.kind as usize);
        if place.is_some_and(|place| self.fights.kits.on(player, place).is_none()) {
            self.choose_tool(player, n, true);
        }
    }

    /// How fast somebody gathers now, in percent of bare hands. `knack` is what they can by themselves; the tool, its
    /// swing and their gear come on top. The wrong tool in the hand takes away what gear says about gathering.
    pub(crate) fn hand_pace(&self, player: PlayerId, knack: u32) -> u32 {
        let Some(item) = self.players.gathering(player) else { return knack };
        let hand = self.by_hand(player, item);
        let kind = |i: ItemId| self.content.item(i).and_then(|i| i.tool).map(|t| t.kind);
        let held = self.held_tool(player).map(|p| kind(p.item));
        let fits = held.is_none_or(|held| held == hand.tool.and_then(kind));
        let gear = self.fights.sum(player).filter(|_| fits).map_or(0, |s| i64::from(s.stats[Stat::Gather as usize]));
        // the swing of a scythe helps no axe
        let own = hand.own.and_then(|n| self.pieces(player).get(n));
        let made = own.and_then(|p| self.content.made(p.item, p.parts));
        let swings = made.is_some_and(|m| matches!(m.trick(), Trick::Swing { .. }));
        let swing = if swings { self.amount_of(player, Does::Swing).min(MOST_SWING) } else { 0 };
        let pace = u64::from(knack) * u64::from(hand.pace_pct) / 100 * (100 + gear).max(10) as u64 / 100;
        (pace * u64::from(100 + swing) / 100).min(10_000) as u32
    }

    /// Whether now is one of the `good` times out of so many. The same for the same world.
    fn luck(&self, player: PlayerId, of: &str, times: u64, good: u64) -> bool {
        Rng::new(self.seed, &format!("{of} {} {}", player.0, self.step)).below(times.max(1)) < good
    }

    /// A few pieces more for the bag, if there is room for all of them.
    fn gets(&mut self, player: PlayerId, item: ItemId, amount: u32) -> bool {
        let content = Arc::clone(&self.content);
        let more: Vec<Stack> = stacks(&[(item, amount)]).collect();
        amount > 0 && self.players.bag_mut(player).is_some_and(|bag| bag.add(&content, &more).is_ok())
    }

    /// Somebody has got a piece by hand, and it is in the bag.
    pub(crate) fn mined(&mut self, player: PlayerId, item: ItemId, amount: u32) {
        let own = self.by_hand(player, item).own;
        let content = Arc::clone(&self.content);
        let piece = own.map(|n| self.pieces(player)[n]);
        let made = piece.and_then(|p| content.made(p.item, p.parts));
        let trick = made.map_or(&Trick::Plain, |m| m.trick());
        let tree = self.chopping_at(player);
        // Somebody else had the last of it in this very step. There is one yield, and no piece more.
        if tree.is_some_and(|at| self.left_of(at, item) == 0) {
            if let Some(bag) = self.players.bag_mut(player) {
                let _ = bag.take(&vec![(item, amount)]); // it went in a moment ago
            }
            self.players.stop_mining(player);
            return;
        }
        let two = matches!(trick, Trick::Twice { .. }) && tree.is_none_or(|at| self.left_of(at, item) > amount);
        let amount = amount + u32::from(two && self.gets(player, item, 1));
        self.count(|b| &mut b.gathered, &[(item, amount)]);
        self.tell(player, Event::GotItems { item, amount });
        if self.practise_gathering(player, item) {
            self.armful(player, item);
        }
        self.shows(player, crate::apprentice::Chore::Gather { item, amount, tree });
        let more = self.chopped(player, item, amount, trick);
        if let Some((made, n)) = made.zip(own) {
            match trick {
                Trick::Makes { into } => self.turns_into(player, item, *into, amount + more),
                Trick::Swing { to_pct, pieces } => {
                    let most = to_pct.saturating_sub(100);
                    let swing = self.amount_of(player, Does::Swing).min(MOST_SWING) + most.div_ceil((*pieces).max(1));
                    self.lay_on(player, Does::Swing, swing.min(most), self.number("tool_swing_seconds", 6) as u32);
                }
                Trick::Finds { .. } => {
                    let found = made.finds(&content, item);
                    let found = found.filter(|(every, _)| self.luck(player, "find", u64::from(*every), 1));
                    if let Some((_, found)) = found.filter(|(_, i)| self.gets(player, *i, 1)) {
                        self.count(|b| &mut b.gathered, &[(found, 1)]);
                        self.tell(player, Event::GotItems { item: found, amount: 1 });
                    }
                }
                _ => {}
            }
            self.tool_did(player, n, "gear_tool_gathers_per_wear");
        }
        self.happens(player, ff_content::When::Gather, None, amount);
    }

    /// An own tool gets used to its work, and wears once in so many times.
    pub(crate) fn tool_did(&mut self, player: PlayerId, n: usize, every: &str) {
        let piece = self.pieces(player)[n];
        let Some(made) = self.content.made(piece.item, piece.parts) else { return };
        let (habit, wear) = (habit_of(made.kind), u64::from(made.wear_pct()));
        self.gear_used(player, n, habit, 1);
        // What wears very fast is several blows older at once.
        let per = (self.number(every, 5).max(1) * wear).clamp(1, 1_000_000);
        let blows = 100 / per + u64::from(self.luck(player, "tool", per, 100 % per));
        for _ in 0..blows.min(100) {
            if self.pieces(player).get(n).is_some_and(|p| (p.item, p.works.tag) == (piece.item, piece.works.tag)) {
                self.wear_at(player, n);
            }
        }
    }

    /// What somebody has just got becomes something else, by the recipe for hands. What was in the bag before stays.
    fn turns_into(&mut self, player: PlayerId, from: ItemId, into: ItemId, new: u32) {
        let content = Arc::clone(&self.content);
        let Some((id, recipe)) = content.makes(from, into) else { return };
        let Some(team) = self.players.get(player).map(|p| p.team) else { return };
        if !self.progress.team(team).is_some_and(|t| t.may_make(id)) {
            return;
        }
        let (need, made) = (recipe.inputs[0].1.max(1), recipe.outputs[0].1);
        let Some(bag) = self.players.bag_mut(player) else { return };
        let has = bag.count(from);
        let times = has / need - has.saturating_sub(new) / need;
        let (used, made) = ((from, need * times), (into, made * times));
        let mut full = bag.clone();
        if times == 0
            || full.take(&vec![used]).is_err()
            || full.add(&content, &stacks(&[made]).collect::<Vec<_>>()).is_err()
        {
            return;
        }
        *bag = full;
        self.count(|b| &mut b.used, &[used]);
        self.count(|b| &mut b.crafted, &[made]);
        self.tell(player, Event::Crafted { item: into, amount: made.1 });
        // a player's team always has progress
        let _ = self.progress.note(&content, team, Work::Hand { recipe: id, runs: times });
    }
}
