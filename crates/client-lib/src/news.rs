//! What happened a moment ago, as the menus tell it: a word for it (`news.<what>` in their
//! texts) with whatever stands in that line. Nothing for what is seen or heard anyway.

use crate::glance::{place_at, place_of_any as place};
use crate::real::no_raids;
use ff_api::{
    ApprenticeSign, DamSign, Event, HoundSign, PlayerId, RaidSide, SignedOn, SpiderEnd, TeamId, VeinSign, BASE_GUARDS,
    BEASTS, STRAYS,
};
use ff_client_core::Client;
use ff_content::ItemId;
use serde_json::{json, Value};

/// As in `ff_animals::wild`.
const WILD_SHEEP: u8 = 8;
/// For [`ff_menus::Menus::hear`].
pub fn news(client: &Client, event: &Event) -> Option<Value> {
    let content = client.content();
    let item = |id: &ItemId| content.item(*id).map_or("", |i| &*i.id);
    let find = |kind: u16| content.finds.get(usize::from(kind)).map(|f| &*f.id);
    let call = |kind: u16| content.calls.get(usize::from(kind)).map(|c| &*c.id);
    let ours = |team: &TeamId| *team == client.team();
    Some(match event {
        // Other teams' comings and goings are theirs to know.
        Event::Joined { player, name, team } if *team == client.team() => {
            json!({"what": "joined", "player": player.0, "name": name, "me": Some(*player) == client.player()})
        }
        Event::Left { player } => json!({"what": "left", "player": player.0}),
        Event::Crafted { item: id, amount } => json!({"what": "crafted", "item": item(id), "n": amount}),
        Event::Unlocked { unlock } => {
            let u = content.unlock(*unlock)?;
            // What it opens, as the path's page names it, for the pictures of the moment.
            let gets: Vec<[&str; 2]> = (u.machines.iter().filter_map(|m| Some(["machine", &*content.machine(*m)?.id])))
                .chain(u.transports.iter().filter_map(|t| Some(["transport", &*content.transport(*t)?.id])))
                .chain(u.structures.iter().filter_map(|s| Some(["structure", &*content.structure(*s)?.id])))
                .chain(u.recipes.iter().filter_map(|r| Some(["recipe", &*content.recipe(*r)?.id])))
                .collect();
            json!({"what": "unlocked", "unlock": u.id, "gets": gets})
        }
        Event::StageReached { stage } => json!({"what": "stage", "stage": content.stage(*stage)?.id}),
        Event::Finished {} => json!({"what": "finished"}),
        Event::TreatingMate { by, mate, until, worked, .. } => {
            let mine = Some(*by) == client.player();
            let other = if mine { mate } else { by };
            let name = client.mates().iter().find(|m| m.player == *other).map_or("", |m| &*m.name);
            let left = client.nursing().map_or(0.0, |n| n.3.ceil());
            let what = match (*until > 0, mine, worked) {
                (true, true, _) => "treat_mate",
                (true, false, _) => "treated_by",
                (false, true, true) => "treat_mate_done",
                (false, false, true) => "treated_by_done",
                (false, _, false) => "treat_mate_ended",
            };
            json!({"what": what, "name": name, "n": left})
        }
        Event::Foaled { .. } => json!({"what": "foal"}),
        Event::Needy { drink, empty } => {
            let what = match (drink, empty) {
                (false, false) => "hungry",
                (false, true) => "starving",
                (true, false) => "thirsty",
                (true, true) => "parched",
            };
            json!({"what": what})
        }
        Event::Served { item: id } => json!({"what": "served", "item": item(id)}),
        Event::Heard { level, metres } => {
            json!({"what": if *level > 1 { "heard_further" } else { "heard" }, "n": metres})
        }
        Event::SignedUp { hour, agreed, needed } => {
            json!({"what": "signed_up", "hour": hour, "n": agreed, "of": needed})
        }
        Event::SignUpClosed { hour, enough } => {
            json!({"what": if *enough { "raid_on" } else { "too_few" }, "hour": hour})
        }
        Event::NoRaid { hour } => match no_raids(client) {
            Some(call) => json!({"what": "no_raid_now", "hour": hour, "call": call}),
            None => json!({"what": "no_raid", "hour": hour}),
        },
        Event::RaidStarted { side: RaidSide::Raided {}, .. } => json!({"what": "raiders"}),
        Event::RaidStarted { .. } => json!({"what": "raiding"}),
        Event::RaidEnded { counted, .. } => json!({"what": if *counted { "raid_over" } else { "raid_void" }}),
        Event::WallAttacked { structure } => json!({"what": "wall_attacked", "at": place(client, *structure)}),
        // Raiders are told of the walls they break, too: for them it is the way in.
        Event::WallBroken { structure } => {
            let foreign = client.building().get(*structure).is_some_and(|b| !ours(&b.team));
            json!({"what": if foreign { "breach" } else { "wall_broken" }, "at": place(client, *structure)})
        }
        Event::WallStands { structure } => json!({"what": "wall_stands", "at": place(client, *structure)}),
        Event::PartStolen { machine, item: id } => {
            json!({"what": "part_stolen", "item": item(id), "at": place(client, *machine)})
        }
        Event::PartDropped { .. } => json!({"what": "part_dropped"}),
        Event::PartBack { machine } => json!({"what": "part_back", "at": place(client, *machine)}),
        Event::PartLost { item: id, .. } => json!({"what": "part_lost", "item": item(id)}),
        Event::AlarmRang { tool, raiders, .. } => match raiders {
            Some(n) => json!({"what": "alarm_seen", "n": n, "at": place(client, *tool)}),
            None => match place(client, *tool) {
                Value::Null => json!({"what": "alarm"}),
                at => json!({"what": "alarm_by", "at": at}),
            },
        },
        Event::InSack { item: id, amount, .. } => json!({"what": "in_sack", "item": item(id), "n": amount}),
        Event::ToolBeaten { tool } => json!({"what": "tool_beaten", "at": place(client, *tool)}),
        Event::WasFalse { .. } => json!({"what": "was_false"}),
        Event::WasReal { .. } => json!({"what": "was_real"}),
        Event::FloorTried { hollow, .. } => json!({"what": if *hollow { "floor_hollow" } else { "floor_solid" }}),
        Event::GuardRises { post } => json!({"what": "guard_rises", "at": place(client, *post)}),
        Event::SignSeen { item: id, amount, on } => match on {
            SignedOn::Thing { entity } => {
                json!({"what": "sign_stored", "item": item(id), "n": amount, "at": place(client, *entity)})
            }
            SignedOn::Bag { .. } => json!({"what": "sign_carried", "item": item(id), "n": amount}),
            SignedOn::Worn { .. } => json!({"what": "sign_worn", "item": item(id)}),
        },
        Event::SignBack { item: id, amount } => json!({"what": "sign_back", "item": item(id), "n": amount}),
        Event::SignSold { item: id, amount, .. } => {
            // The newest of the board is this one, and only there the name stands.
            let by = client.signs_sold().iter().find(|s| s.item == *id && s.maker == client.team());
            let by = by.map_or("", |s| &s.by);
            let what = if by.is_empty() { "sign_sold_away" } else { "sign_sold" };
            json!({"what": what, "item": item(id), "n": amount, "by": by})
        }
        Event::SpiderStopped { team, pos, .. } if !ours(team) => {
            json!({"what": "spider_here", "at": place_at(client, *pos)})
        }
        Event::SpiderStopped { why, .. } => json!({"what": match why {
            SpiderEnd::Caught { .. } => "spider_caught",
            SpiderEnd::Trapped {} => "spider_trapped",
            SpiderEnd::Crushed {} => "spider_crushed",
            SpiderEnd::Drowned {} => "spider_drowned",
            SpiderEnd::Spent {} => "spider_spent",
            SpiderEnd::Far {} => "spider_far",
            SpiderEnd::Hurt {} => "spider_hurt",
        }}),
        Event::SpiderApart { team, learned, .. } => {
            let what = match (ours(team), learned) {
                (true, Some(_)) => "spider_lost_learned",
                (true, None) => "spider_lost",
                (false, Some(_)) => "spider_learned",
                (false, None) => "spider_apart",
            };
            json!({"what": what, "unlock": learned.and_then(|u| content.unlock(u)).map_or("", |u| &*u.id)})
        }
        Event::CartRobbed { .. } => json!({"what": "cart_robbed"}),
        Event::Deal { with, sign } => {
            let who = client.deals().iter().find(|d| d.with == *with);
            match *sign {
                ff_api::DEAL_ASKED => json!({"what": "deal_asked", "name": who.map_or("", |d| &*d.name)}),
                ff_api::DEAL_STRUCK => json!({"what": "deal_struck"}),
                _ => json!({"what": "deal_off"}),
            }
        }
        Event::TripOver { out } => json!({"what": if *out { "trip_home" } else { "trip_lost" }}),
        Event::TripLost { why, goods } => {
            let goods: Vec<Value> = goods.iter().map(|(id, n)| json!({"item": item(id), "amount": n})).collect();
            let why = ["guard", "player", "drowned", "time", "away"].get(usize::from(*why));
            json!({"what": "trip_report", "why": why, "goods": goods, "learnt": [], "places": 0})
        }
        Event::BroughtHome { goods, learnt, places } => {
            let goods: Vec<Value> = goods.iter().map(|(id, n)| json!({"item": item(id), "amount": n})).collect();
            let learnt: Vec<&str> = learnt.iter().filter_map(|u| content.unlock(*u)).map(|u| &*u.id).collect();
            json!({"what": "brought_home", "goods": goods, "learnt": learnt, "places": places})
        }
        Event::WhileAway { minutes, made, lost, walls, pins } => {
            let goods = |list: &[(ItemId, u32)]| -> Vec<Value> {
                list.iter().map(|(id, n)| json!({"item": item(id), "amount": n})).collect()
            };
            json!({"what": "while_away", "minutes": minutes, "goods": goods(made), "lost": goods(lost),
                "walls": walls, "pins": pins})
        }
        Event::Contest { item: id, bar, left_s, teams } => {
            let mine = teams.iter().find(|t| ours(&t.0));
            let best = teams.iter().filter(|t| !ours(&t.0)).map(|t| t.1).max();
            json!({"what": "contest", "item": item(id), "bar": bar, "left_s": left_s,
                "mine": mine.map_or(0, |t| t.1), "won": mine.map_or(0, |t| t.2), "best": best})
        }
        Event::ContestWon { team, item: id, .. } => {
            json!({"what": if ours(team) { "contest_ours" } else { "contest_theirs" }, "item": item(id)})
        }
        Event::WagonsSetOut {} => json!({"what": "wagons"}),
        Event::FloodRises { part, seconds } => json!({"what": match (*part, *seconds) {
            (0, 0) => "flood",
            (0, _) => "flood_soon",
            (_, 0) => "flood_higher",
            (_, _) => "flood_higher_soon",
        }}),
        // Only for who is in the way: the others hear it.
        Event::Falls { pos, to, rocks, seconds: 1.. } => {
            let me = client.me().pos;
            let (near, middle) = (u64::from(*rocks) * 25_000 + 12_000, [pos.x.midpoint(to.x), pos.z.midpoint(to.z)]);
            let flat = |x: i32, z: i32| ff_base::Pos::new(x, me.y, z);
            let long = flat(pos.x, pos.z).distance(flat(to.x, to.z)) / 2;
            if !me.within(flat(middle[0], middle[1]), long + near) {
                return None;
            }
            json!({"what": if *rocks { "rocks_soon" } else { "tree_soon" }})
        }
        Event::GrassFire { pos } if client.me().pos.within(*pos, 60_000) => json!({"what": "grass_fire"}),
        Event::GrassFire { .. } => return None,
        Event::HourTurned { storm, seconds, .. } => {
            json!({"what": if *storm { "hour_storm" } else { "hour_night" }, "n": seconds})
        }
        Event::Coaxed { by, kind, pos } => match (Some(*by) == client.player(), *kind) {
            (true, WILD_SHEEP) => json!({"what": "flock_follows"}),
            (true, _) => json!({"what": "horse_tamed"}),
            (false, WILD_SHEEP) if client.me().pos.within(*pos, 30_000) => {
                json!({"what": "flock_led_off"})
            }
            _ => return None,
        },
        Event::Ranked { branch, rank } => {
            json!({"what": format!("ranked_{}", ff_content::BRANCHES.get(usize::from(*branch))?), "n": rank})
        }
        Event::WorkMade { player, guild, rank, pick, new: true } => {
            let work = &content.guild(*guild)?.work(*rank, *pick)?.id;
            json!({"what": "work_made", "work": work, "player": player.0, "me": Some(*player) == client.player()})
        }
        Event::VeinFound { player, ore, first, lode, .. } => {
            json!({"what": if *lode { "lode_found" } else { "vein_found" }, "item": item(ore), "first": first,
                "player": player.0, "me": Some(*player) == client.player()})
        }
        // The map shows what the rods of the others say.
        Event::Listened { player, reading: r } if Some(*player) == client.player() => {
            let what = if r.is_quiet() {
                "rod_quiet"
            } else if r.deep {
                "rod_deep"
            } else {
                "rod_pulls"
            };
            let ten = |mm: u32| f64::from(mm / 10_000) * 10.0;
            json!({"what": what, "item": r.ore.map(|ore| item(&ore)), "n": ten(r.near_mm), "of": ten(r.far_mm)})
        }
        Event::Listened { .. } => return None,
        Event::SkillUsed { by, skill, .. } => {
            let id = &content.skill(*skill)?.id;
            json!({"what": "skill", "skill": id, "player": by.0, "me": Some(*by) == client.player()})
        }
        Event::SkillGrew { skill, grade } => {
            json!({"what": "skill_grew", "skill": content.skill(*skill)?.id, "n": grade + 1})
        }
        Event::AimSet { player, at } => {
            // Who set it sees it on the page.
            if Some(*player) == client.player() {
                return None;
            }
            let what = if at.is_some() { "aim" } else { "no_aim" };
            let name = client.mates().iter().find(|m| m.player == *player).map_or("", |m| &m.name);
            json!({"what": what, "player": player.0, "name": name, "aim": at.and_then(|at| crate::real::aim_name(content, at))})
        }
        Event::Dam { dam, owner, sign } => {
            let what = match sign {
                DamSign::Set { .. } => "dam_set",
                DamSign::Forced { .. } if ours(owner) => "dam_forced",
                DamSign::Forced { .. } => "dam_opened",
                DamSign::Broken {} if ours(owner) => "dam_broken",
                DamSign::Broken {} => "dam_breached",
                DamSign::Drier { .. } => "dam_drier",
            };
            // Who it is: whose dam, or who forced our own.
            let team = match sign {
                DamSign::Forced { by } if ours(owner) => by.0,
                _ => owner.0,
            };
            let n = match sign {
                DamSign::Set { held } => *held,
                DamSign::Drier { lost } => *lost,
                _ => 0,
            };
            json!({"what": what, "name": team.to_string(), "n": n, "at": place(client, *dam)})
        }
        Event::Apprentice { stand, sign } => {
            let (what, n) = match sign {
                ApprenticeSign::Learned { legs } => ("apprentice_learned", *legs),
                ApprenticeSign::LostSight {} => ("apprentice_lost", 0),
                ApprenticeSign::RunDown {} => ("apprentice_down", 0),
            };
            json!({"what": what, "n": n, "at": place(client, *stand)})
        }
        Event::Vein { sign, .. } => match sign {
            VeinSign::Lit {} => json!({"what": "vein_lit"}),
            VeinSign::Glows {} => json!({"what": "vein_glows"}),
            VeinSign::Cools {} => json!({"what": "vein_cools"}),
            VeinSign::Cracked { item: id, amount } => json!({"what": "vein_cracked", "item": item(id), "n": amount}),
            VeinSign::Rings { metres } => json!({"what": "vein_rings", "n": metres}),
            VeinSign::Heart { item: id, amount } => json!({"what": "vein_heart", "item": item(id), "n": amount}),
            VeinSign::Silent {} => json!({"what": "vein_silent"}),
            VeinSign::Full {} => json!({"what": "flood_full"}),
            VeinSign::Flooded { item: id, amount } => json!({"what": "flood_done", "item": item(id), "n": amount}),
            VeinSign::Adrift { item: id, amount, seconds } => {
                json!({"what": "logs_adrift", "item": item(id), "n": amount, "seconds": seconds})
            }
            VeinSign::Landed { item: id, amount } => json!({"what": "logs_landed", "item": item(id), "n": amount}),
        },
        Event::Hound { sign, .. } => match sign {
            HoundSign::Growls { .. } => json!({"what": "hound_growls"}),
            HoundSign::Took { item: id, amount } => json!({"what": "hound_took", "item": item(id), "n": amount}),
            HoundSign::Wound {} => return None,
            HoundSign::RunDown {} => json!({"what": "hound_down"}),
        },
        Event::Danger { hunted: true, .. } => json!({"what": "hunted"}),
        Event::Danger { level, .. } => json!({"what": if *level > 1 { "danger_high" } else { "danger" }}),
        // The water, which takes the breath and strikes no leg.
        Event::Struck { by: PlayerId(0), who, part: 1, .. } if Some(*who) == client.player() => {
            json!({"what": "drowning"})
        }
        // Nobody's blow on the right leg is a fall, on the left one a trap: a spike bed hurts, and a snare only holds.
        Event::Struck { by: PlayerId(0), who, part, damage, .. } if Some(*who) == client.player() => {
            json!({"what": if *part == 6 { "fell_hard" } else if *damage > 0 { "spiked" } else { "snared" }})
        }
        Event::Noticed { by, who, .. } if Some(*who) == client.player() && (STRAYS..BASE_GUARDS).contains(&by.0) => {
            json!({"what": "stray"})
        }
        // Said again from right beside them, it is the snarl before a bite.
        Event::Noticed { by, who, pos }
            if Some(*who) == client.player()
                && *by == PlayerId(BEASTS + 3)
                && place_at(client, *pos)["m"].as_f64().is_some_and(|m| m < 4.0) =>
        {
            json!({"what": "wolf_snarls"})
        }
        Event::Noticed { by, who, .. } if Some(*who) == client.player() && *by == PlayerId(BEASTS + 3) => {
            json!({"what": "wolf"})
        }
        Event::Noticed { by, who, .. } if Some(*who) == client.player() && *by == PlayerId(BEASTS + 1) => {
            json!({"what": "boar"})
        }
        Event::Noticed { by, who, .. } if Some(*who) == client.player() && *by == PlayerId(BEASTS + 7) => {
            json!({"what": "stag"})
        }
        Event::Noticed { by, who, .. } if Some(*who) == client.player() && *by == PlayerId(BEASTS + 4) => {
            json!({"what": "hounds"})
        }
        Event::Struck { by, who, .. } if Some(*who) == client.player() && *by == PlayerId(BEASTS + 4) => {
            json!({"what": "hound_holds"})
        }
        Event::FindForetold { kind, pos } => {
            json!({"what": "find_foretold", "find": find(*kind)?, "at": place_at(client, *pos)})
        }
        Event::FindFell { kind, pos } => {
            json!({"what": "find_fell", "find": find(*kind)?, "at": place_at(client, *pos)})
        }
        Event::FindOpened { kind, team, .. } => {
            json!({"what": if ours(team) { "find_ours" } else { "find_theirs" }, "find": find(*kind)?})
        }
        Event::FindGone { kind } => json!({"what": "find_gone", "find": find(*kind)?}),
        Event::CallForetold { kind, pos } => {
            json!({"what": "call_foretold", "call": call(*kind)?, "at": place_at(client, *pos)})
        }
        Event::CallBegan { kind, pos } => {
            json!({"what": "call_began", "call": call(*kind)?, "at": place_at(client, *pos)})
        }
        Event::CallAnswered { kind, team } => {
            json!({"what": if ours(team) { "call_ours" } else { "call_theirs" }, "call": call(*kind)?})
        }
        Event::CallOver { kind } => json!({"what": "call_over", "call": call(*kind)?}),
        // What is otherwise only heard. The menus show these to whoever asked for subtitles.
        Event::Noticed { who, .. } if Some(*who) == client.player() => json!({"what": "caption_noticed"}),
        Event::Loosed { by, .. } if Some(*by) != client.player() => json!({"what": "caption_arrow"}),
        Event::SpellAimed { by, .. } if Some(*by) != client.player() => json!({"what": "caption_spell"}),
        Event::HorseDown { .. } => json!({"what": "caption_horse"}),
        // Heard without a place, as their own levers and gears are: so they are told from here.
        Event::HomingBegun { .. } => json!({"what": "caption_homing"}),
        Event::HomingBroken { .. } => json!({"what": "caption_homing_broken"}),
        _ => return None,
    })
}
