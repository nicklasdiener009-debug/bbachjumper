//! What a base notices by itself, and what raiders can do against it. No dice: every tool has
//! a fixed reach, and every tool has one thing that beats it.
use crate::host::since;
use crate::state::{Raid, Work};
use crate::{Outcome, RaidId, Raids, Rules, Side};
use ff_api::{EntityId, PlayerId, Refusal, SiteId, TeamId};
use ff_base::wire_enum;

wire_enum! {
    /// The defence tools that raiders can beat.
    #[derive(Copy, PartialOrd, Ord)]
    pub enum Tool {
        /// Rings when somebody walks through.
        1 Tripwire {},
        /// Cackle at whoever comes close. Soft boots get closer.
        2 Geese {},
        /// Rings at the first blow against a wall, and is heard in other worlds.
        3 Bell {},
        /// Sees far, and says where and how many.
        4 Mirror {},
        /// Follow the smell of a key part.
        5 Dogs {},
        /// Falls shut when a key part is pulled out.
        6 Portcullis {},
        /// Steps off its post and fights, until it is struck down or its post is wound back.
        7 Clockwork {},
        /// Looks like a machine with a good key part.
        8 FalseHeart {},
        /// No tool, but a real machine that looks just as good. A touchstone works on it in
        /// the same way, or a refusal would tell which is which.
        9 RealHeart {},
        /// Wounds whoever steps on it.
        10 SpikeBed {},
        /// Holds whoever steps into it.
        11 Snare {},
        /// No tool, but a wall or door that somebody can climb over with a hook.
        12 Wall {},
    }
}

wire_enum! {
    /// What raiders bring along. Each is used up on one tool.
    #[derive(Copy)]
    pub enum Trick {
        1 Cutters {},
        2 Felt {},
        3 Smoke {},
        4 Bait {},
        5 Wedge {},
        6 Key {},
        7 Touchstone {},
        8 Board {},
        9 Hook {},
    }
}

impl Tool {
    /// What beats this tool. Against geese only soft boots help.
    pub fn beaten_by(self) -> Option<Trick> {
        Some(match self {
            Self::Tripwire {} => Trick::Cutters {},
            Self::Geese {} => return None,
            Self::Bell {} => Trick::Felt {},
            Self::Mirror {} => Trick::Smoke {},
            Self::Dogs {} => Trick::Bait {},
            Self::Portcullis {} => Trick::Wedge {},
            Self::SpikeBed {} => Trick::Board {},
            Self::Snare {} => Trick::Cutters {},
            Self::Clockwork {} => Trick::Key {},
            Self::Wall {} => Trick::Hook {},
            Self::FalseHeart {} | Self::RealHeart {} => Trick::Touchstone {},
        })
    }
}

/// A defence tool as it stands in the world.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Standing {
    pub id: EntityId,
    pub tool: Tool,
    pub site: SiteId,
    pub owner: TeamId,
}

/// What a raider does that a tool may notice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    /// Walked through the wire.
    Through,
    /// Is this far away. Geese hear, so no wall helps. `soft`: wears soft boots.
    Near { mm: u64, soft: bool },
    /// Stands this far away in the sight of the tool, one of so many that it sees now.
    Seen { mm: u64, raiders: u8 },
    /// Hit a wall of the site.
    Blow,
    /// Carries a key part, at this site: dogs smell it wherever it goes.
    Scent { at: SiteId },
}

/// Goes to the raided team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Alarm {
    pub tool: EntityId,
    /// A mirror tower says where, and dogs where the thief is. A tripwire or geese are heard
    /// where they are.
    pub site: Option<SiteId>,
    /// Only a mirror tower counts.
    pub raiders: Option<u8>,
    /// Heard also by members who are in another world.
    pub across: bool,
}

/// A raider at work on a tool.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Beating {
    pub player: PlayerId,
    pub trick: Trick,
    pub on: Standing,
}

impl Raids {
    /// A raider gave a sign near this tool. An answer means that it goes off now; the same
    /// tool stays quiet for a while after that. `bell`: a bell stands at the same site.
    pub fn notice(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        on: Standing,
        sign: Sign,
        bell: Option<EntityId>,
    ) -> Option<Alarm> {
        // Asked before the raid is borrowed for changes.
        let smelt = self.scent(now, on) == Some(player);
        let (_, raid) = self.raider(now, player).ok()?;
        if raid.team != on.owner {
            return None;
        }
        let noticed = match (on.tool, sign) {
            (Tool::Tripwire {} | Tool::SpikeBed {} | Tool::Snare {}, Sign::Through) | (Tool::Bell {}, Sign::Blow) => {
                true
            }
            (Tool::Geese {}, Sign::Near { mm, soft }) => mm <= if soft { rules.geese_soft_mm } else { rules.geese_mm },
            (Tool::Mirror {}, Sign::Seen { mm, .. }) => mm <= rules.mirror_mm,
            (Tool::Dogs {}, Sign::Scent { .. }) => smelt,
            _ => false,
        };
        let rested = since(now, raid.rang.get(&on.id).copied(), rules.alarm_again);
        if !noticed || !rested || !raid.works(now, on.id) {
            return None;
        }
        raid.rang.insert(on.id, now);
        let mirror = on.tool == Tool::Mirror {};
        let loud = on.tool == Tool::Bell {} || (mirror && bell.is_some_and(|b| raid.works(now, b)));
        Some(Alarm {
            tool: on.id,
            site: match sign {
                // Dogs lead to where the thief is now.
                Sign::Scent { at } => Some(at),
                _ => mirror.then_some(on.site),
            },
            raiders: if let Sign::Seen { raiders, .. } = sign { Some(raiders) } else { None },
            across: loud,
        })
    }

    /// Starts to beat a tool. The world has checked reach and takes the item now, whatever
    /// comes of it. `tick` finishes the work; a hit, a step or a blow stops it.
    pub fn beat(&mut self, rules: &Rules, now: u64, by: Beating) -> Result<(), Refusal> {
        let (_, raid) = self.raider(now, by.player)?;
        if raid.team != by.on.owner {
            return Err(Refusal::NotYours {});
        }
        if by.on.tool.beaten_by() != Some(by.trick) {
            return Err(Refusal::NotPossibleHere {});
        }
        // Nobody climbs with a key part in both arms.
        if by.on.tool == (Tool::Wall {}) && raid.carrier() == Some(by.player) {
            return Err(Refusal::Busy {});
        }
        let works = raid.works(now, by.on.id);
        let me = raid.visitors.get_mut(&by.player).expect("raider() found it");
        if !works || me.beating.is_some() || me.pull.is_some() || me.homing.is_some() {
            return Err(Refusal::Busy {});
        }
        let lasts = match by.on.tool {
            Tool::Mirror {} => Some(rules.smoke),
            Tool::Dogs {} => Some(rules.bait),
            // A wall stays what it is, for the next one who comes with a hook too.
            Tool::Wall {} => Some(0),
            _ => None,
        };
        me.beating = Some(Work {
            on: by.on.id,
            done: now.saturating_add(if by.on.tool == (Tool::Wall {}) { rules.climb } else { rules.beat }),
            lasts,
            real: by.on.tool == Tool::RealHeart {},
        });
        Ok(())
    }

    /// A tool that raiders have struck down is out of order until their raid is over.
    pub fn struck_down(&mut self, tool: Standing) {
        let theirs = |r: &&mut Raid| r.team == tool.owner && r.side == Side::Raided {};
        for raid in self.raids.values_mut().filter(theirs) {
            raid.beaten.insert(tool.id, raid.ends);
        }
    }

    /// The tool that this raider is at work on.
    pub fn beating(&self, player: PlayerId) -> Option<EntityId> {
        self.raids.values().find_map(|r| r.visitors.get(&player)?.beating.as_ref().map(|w| w.on))
    }

    /// False while raiders have beaten this tool. After the raid all work again.
    pub fn works(&self, now: u64, tool: EntityId) -> bool {
        self.raids.values().all(|r| r.works(now, tool))
    }

    /// The traps and alarms that raiders have put out of order until now.
    pub fn out_of_order(&self, now: u64) -> impl Iterator<Item = EntityId> + '_ {
        self.raids
            .values()
            .flat_map(move |r| r.beaten.iter().filter(move |(_, until)| now < **until).map(|(id, _)| *id))
    }

    /// Its own people have set this trap or alarm again.
    pub fn work_again(&mut self, tool: EntityId) {
        for raid in self.raids.values_mut() {
            raid.beaten.remove(&tool);
        }
    }

    /// A portcullis is down for a while after a key part was pulled out at its site, for
    /// everybody, also when the part has left. It rises early when the part is back in its
    /// machine or the gate is wedged.
    pub fn is_shut(&self, now: u64, gate: Standing, site_of: &dyn Fn(EntityId) -> SiteId) -> bool {
        let here = |r: &&Raid| r.shut.is_some_and(|s| now < s.until && site_of(s.machine) == gate.site);
        gate.tool == Tool::Portcullis {}
            && self.raids.values().filter(|r| r.team == gate.owner).find(here).is_some_and(|r| r.works(now, gate.id))
    }

    /// Whether any gate may still be down, or has just risen. Cheap, to ask before looking
    /// for gates at all.
    pub fn any_shut(&self, now: u64) -> bool {
        self.raids.values().any(|r| r.shut.is_some_and(|s| now <= s.until))
    }

    /// A raider uses the homing stone of their team. That one stands at home, only the world
    /// can know. It works once in a
    /// raid, not with a key part in the hands, and leaves the sack behind: it is for
    /// defending, not for getting loot out. `tick` finishes it; a hit or a step stops it.
    pub fn go_home(&mut self, rules: &Rules, now: u64, player: PlayerId) -> Result<(), Refusal> {
        let (_, raid) = self.raider(now, player)?;
        if raid.homed || raid.carrier() == Some(player) {
            return Err(Refusal::NotPossibleHere {});
        }
        let me = raid.visitors.get_mut(&player).expect("raider() found it");
        if me.homing.is_some() {
            return Err(Refusal::Busy {});
        }
        me.stop();
        me.homing = Some(now.saturating_add(rules.homing));
        Ok(())
    }

    /// Whether the bell in the hub of a machine rings when this raider pulls at it: it stays quiet for a while
    /// after it rang, like every alarm.
    pub fn hub_rings(&mut self, rules: &Rules, now: u64, player: PlayerId, machine: EntityId) -> bool {
        let Ok((_, raid)) = self.raider(now, player) else { return false };
        let rested = since(now, raid.rang.get(&machine).copied(), rules.alarm_again);
        if rested {
            raid.rang.insert(machine, now);
        }
        rested
    }

    /// The tools that have gone off in the last `lasts` ticks and still work, and how many ticks ago.
    pub fn rang_within(&self, now: u64, lasts: u64) -> impl Iterator<Item = (EntityId, u64)> + '_ {
        self.raids.values().flat_map(move |raid| {
            let all = raid.rang.iter().map(move |(id, at)| (*id, now.saturating_sub(*at)));
            all.filter(move |(id, ago)| *ago < lasts && raid.works(now, *id))
        })
    }

    /// Whom the dogs of this team follow: whoever carries one of its key parts.
    pub fn scent(&self, now: u64, dogs: Standing) -> Option<PlayerId> {
        let raid = self.raids.values().find(|r| r.team == dogs.owner && r.side == Side::Raided {})?;
        raid.carrier().filter(|_| now < raid.ends && dogs.tool == Tool::Dogs {} && raid.works(now, dogs.id))
    }
}

impl Raid {
    pub(crate) fn works(&self, now: u64, tool: EntityId) -> bool {
        self.beaten.get(&tool).is_none_or(|until| now >= *until)
    }

    /// Finishes the work of raiders on defence tools, and the way home by stone.
    pub(crate) fn beat_tools(&mut self, id: RaidId, now: u64, out: &mut Vec<Outcome>) {
        // The team has one stone. Whoever began first gets it, the others stay.
        let first = self.visitors.iter().filter_map(|(p, v)| Some((v.homing?, *p))).min();
        if let Some((_, player)) = first.filter(|(done, _)| now >= *done && !self.homed) {
            self.homed = true;
            self.visitors.remove(&player);
            self.visitors.values_mut().for_each(|v| v.homing = None);
            out.push(Outcome::WentHome { raid: id, player });
        }
        for (player, v) in &mut self.visitors {
            if let Some(work) = v.beating.take_if(|w| now >= w.done) {
                if work.real {
                    out.push(Outcome::WasReal { raid: id, player: *player, machine: work.on });
                    continue;
                }
                let until = work.lasts.map_or(self.ends, |l| work.done.saturating_add(l).min(self.ends));
                if work.lasts != Some(0) {
                    let had = self.beaten.entry(work.on).or_default();
                    *had = until.max(*had);
                }
                out.push(Outcome::ToolBeaten { raid: id, player: *player, tool: work.on, until });
            }
        }
    }
}
