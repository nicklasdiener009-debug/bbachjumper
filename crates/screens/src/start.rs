//! What comes before the game: the worlds this player knows, invitations of friends, and how the
//! line to a world is doing. No network and no files: whoever holds the [`Book`] keeps it and
//! carries out each [`Enter`].

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The longest name of a player or a world, in letters.
pub const LONGEST_NAME: usize = 24;
/// Of a name on the internet.
const LONGEST_HOST: usize = 253;
/// Places in one invitation, as many as the client core tries.
const MOST_PLACES: usize = 8;
/// On so many days of play a deleted world of our own can be brought back.
const DAYS_DELETED: u64 = 7;

/// What a friend sends: where a world is, and the code of a team in it.
/// `host:port#fingerprint/CODE`, or without the last part to begin a team of one's own. Before the
/// `#` there may be several `host:port` with commas between: at home and over a private network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    /// `host:port#fingerprint`, or with several places, as the client core takes it.
    pub address: String,
    /// Empty when there is none.
    pub code: String,
}

impl std::str::FromStr for Invitation {
    type Err = ();

    /// Finds it in the middle of a message, too.
    fn from_str(text: &str) -> Result<Self, ()> {
        let word = text.split_whitespace().find(|w| w.contains('#')).ok_or(())?;
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && !"[]".contains(c));
        let (place, rest) = word.split_once('#').ok_or(())?;
        let (fingerprint, code) = rest.split_once('/').unwrap_or((rest, ""));
        let found = |place: &str| {
            place.rsplit_once(':').is_some_and(|(host, port)| {
                (1..=LONGEST_HOST).contains(&host.len())
                    && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]%".contains(c))
                    && port.parse::<u16>().is_ok_and(|p| p > 0)
            })
        };
        let plain = |t: &str| t.chars().all(|c| c.is_ascii_alphanumeric());
        let code: String = code.chars().filter(|c| *c != '-').collect();
        let whole = place.split(',').count() <= MOST_PLACES
            && place.split(',').all(found)
            && fingerprint.len() == 64
            && fingerprint.chars().all(|c| c.is_ascii_hexdigit())
            && plain(&code);
        if !whole {
            return Err(());
        }
        Ok(Self { address: format!("{place}#{fingerprint}"), code: code.to_uppercase() })
    }
}

impl std::fmt::Display for Invitation {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.address)?;
        if self.code.is_empty() {
            return Ok(());
        }
        write!(f, "/{}", self.code)
    }
}

/// A world this player has started or joined.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct World {
    /// Never used twice, also the name of its folder when it is our own.
    pub id: u64,
    /// Our own have one; a friend's tells it once we are in.
    pub name: String,
    /// It runs on this computer.
    pub mine: bool,
    /// In a world of our own: others may come in. Else nobody finds it, not even in the same house.
    pub friends: bool,
    /// Friends from other houses, too: then the router is asked to let them in.
    pub far: bool,
    /// In a world of our own: other teams may begin here, too.
    pub open: bool,
    /// A land for one team alone: nobody else ever begins there, and nobody raids a home. Chosen when it begins and never
    /// changed. The world of a friend tells it once we are in.
    pub private: bool,
    pub address: String,
    pub code: String,
    /// From a new invitation, until it has let us in: anybody can write one.
    #[serde(skip)]
    pub offered: Option<Invitation>,
    /// Who we are there. A name belongs to its player for good, so a new one counts only for new worlds.
    pub who: String,
    /// Proves to this one world that we are who we were. Never the same for two worlds, or the
    /// owner of one could play as us in the other. Never leaves this computer otherwise.
    pub token: String,
    /// In a world of our own: where it listened last, so that friends find it there again, or 0.
    pub port: u16,
    /// Seconds since 1970 of the last time in it, or 0.
    pub played: u64,
    /// The player deleted this world of our own: on so many more days it can be brought back.
    /// 0: nobody can bring it back, so its folder is to be removed, and then it.
    pub deleted: Option<u64>,
    /// The day since 1970 that was counted last.
    pub day: u64,
}

impl World {
    /// The new invitation was a good one.
    pub fn accept(&mut self) {
        if let Some(Invitation { address, code }) = self.offered.take() {
            (self.address, self.code) = (address, code);
        }
    }

    /// The server itself says that friends find it here now. Another one is not believed.
    pub fn found_at(&mut self, address: &str) {
        if let Some(new) = address.parse::<Invitation>().ok().filter(|i| same_world(&i.address, &self.address)) {
            self.address = new.address;
        }
    }
}

/// What is kept between two evenings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub version: u32,
    /// How friends see this player.
    pub name: String,
    pub worlds: Vec<World>,
    next: u64,
}

/// Go into this world now.
#[derive(Clone, Debug, PartialEq)]
pub struct Enter {
    pub world: u64,
    /// It is our own and doesn't exist yet.
    pub new: bool,
}

/// How the line to the world is doing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    /// `none`, `connecting`, `playing` or `ended`.
    pub state: String,
    /// We were in this world already and were cut off.
    pub before: bool,
    /// Seconds until the next try; 0 while one runs.
    pub wait_s: f64,
    /// Of coming in, while it connects: the step under way, 1 to 4; 0 while our own world is opened.
    pub step: u8,
    /// Why it ended, by the words of `link.why.*` in the menus.
    pub why: String,
    /// Or in words for a person, when it is none of those.
    pub text: String,
    /// The world, for a person.
    pub name: String,
    /// Its number in the list.
    pub world: u64,
    /// It is our own and damaged, and the player may go back to its last good moment.
    pub mend: bool,
    /// It is a friend's world, so the menus say what keeps one out of it.
    pub friend: bool,
}

/// A moment that a world of our own can go back to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Older {
    /// For `play_world`, as `back_to`.
    pub step: u64,
    /// Minutes of play since then, which are lost.
    pub minutes: u64,
    /// Whole days since then.
    pub days: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Start {
    pub book: Book,
    pub link: Link,
    /// For samples. The game reads them from the folder of a world.
    pub older: Vec<Older>,
    /// For samples, too: minutes since a world of our own was saved last.
    pub saved: Option<u64>,
    /// Seconds since 1970.
    pub now: u64,
}

/// A computer at home gets a new address now and then. The fingerprint stays, and nobody else can have it.
fn same_world(a: &str, b: &str) -> bool {
    let print = |address: &str| address.split_once('#').map(|(_, print)| print.to_ascii_lowercase());
    print(a) == print(b)
}

/// Text from somebody else, on one line, without letters that nobody sees or that turn others around.
pub fn clean(text: &str, longest: usize) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}')
            || matches!(c, '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().filter(|c| !hidden(*c)).take(longest).collect()
}

pub fn tidy(name: &str) -> String {
    clean(name, LONGEST_NAME)
}

impl Book {
    /// These numbers were given to worlds before, even if the book doesn't know any more.
    pub fn used(&mut self, id: u64) {
        self.next = self.next.max(id);
    }
}

impl Start {
    /// Answers `start`, `invitation`, `older`, `saved` and `link`.
    pub fn ask(&self, question: &Value) -> Option<Value> {
        match question["ask"].as_str()? {
            "start" => {
                let mut worlds: Vec<&World> = self.book.worlds.iter().filter(|w| w.deleted != Some(0)).collect();
                worlds.sort_by_key(|w| (w.deleted.is_some(), std::cmp::Reverse(w.played), w.id));
                let shown = worlds.iter().map(|w| {
                    let days = (w.played > 0).then(|| self.now.saturating_sub(w.played) / 86_400);
                    let host = w.address.split(['#', ',']).next().unwrap_or_default();
                    json!({"id": w.id, "name": w.name, "mine": w.mine, "open": w.open, "private": w.private, "who": w.who, "friends": w.friends, "far": w.far, "host": host, "days": days, "deleted": w.deleted})
                });
                Some(json!({"name": self.book.name, "worlds": shown.collect::<Vec<_>>()}))
            }
            "invitation" => {
                let read = question["text"].as_str().unwrap_or_default().parse::<Invitation>();
                let known =
                    |i: &Invitation| self.book.worlds.iter().any(|w| !w.mine && same_world(&w.address, &i.address));
                Some(match read {
                    Ok(i) => json!({"ok": true, "team": !i.code.is_empty(), "known": known(&i)}),
                    Err(()) => json!({"ok": false}),
                })
            }
            "older" => Some(json!(self.older)),
            "saved" => Some(json!({"minutes": self.saved})),
            "link" => Some(json!(self.link)),
            _ => None,
        }
    }

    /// Carries out `start_world`, `join_world`, `play_world`, `forget_world`, `rename_world`, `delete_world`,
    /// `restore_world` and `rename_player`.
    /// `None`: not one of these. `secret` makes a new token.
    pub fn send(
        &mut self,
        wish: &Value,
        secret: &mut dyn FnMut() -> String,
    ) -> Option<Result<Option<Enter>, &'static str>> {
        let text = |key: &str| wish[key].as_str().unwrap_or_default();
        let known = wish["world"].as_u64().and_then(|id| self.book.worlds.iter().position(|w| w.id == id));
        let missing = Some(Err("no_such_thing"));
        let ours = |w: &World| w.mine && w.deleted.is_none();
        Some(match wish["do"].as_str()? {
            "rename_player" => {
                self.book.name = tidy(text("name"));
                Ok(None)
            }
            "forget_world" => {
                // A world of our own is a folder full of work: `delete_world`.
                let Some(n) = known.filter(|n| !self.book.worlds[*n].mine) else { return missing };
                self.book.worlds.remove(n);
                Ok(None)
            }
            "rename_world" => {
                let Some(n) = known.filter(|n| ours(&self.book.worlds[*n])) else { return missing };
                let name = tidy(text("name"));
                if name.is_empty() {
                    return Some(Err("no_world_name"));
                }
                self.book.worlds[n].name = name;
                Ok(None)
            }
            "delete_world" => {
                let Some(n) = known.filter(|n| self.book.worlds[*n].mine) else { return missing };
                let today = self.now / 86_400;
                let world = &mut self.book.worlds[n];
                if world.deleted.is_none() {
                    world.day = today;
                }
                world.deleted = match (world.deleted, wish["for_good"] == true) {
                    (None, true) => return missing,
                    (Some(_), true) => Some(0),
                    (deleted, false) => deleted.or(Some(DAYS_DELETED)),
                };
                Ok(None)
            }
            "restore_world" => {
                let there = |w: &World| w.mine && w.deleted.is_some_and(|left| left > 0);
                let Some(n) = known.filter(|n| there(&self.book.worlds[*n])) else { return missing };
                self.book.worlds[n].deleted = None;
                Ok(None)
            }
            "let_friends_in" => {
                let Some(n) = known.filter(|n| ours(&self.book.worlds[*n])) else { return missing };
                let world = &mut self.book.worlds[n];
                world.friends = wish["friends"].as_bool().unwrap_or(world.friends);
                world.far = wish["far"].as_bool().unwrap_or(world.far);
                Ok(None)
            }
            "start_world" | "join_world" | "play_world" if self.book.name.is_empty() => Err("no_name"),
            "start_world" => {
                let name = tidy(text("name"));
                if name.is_empty() {
                    return Some(Err("no_world_name"));
                }
                let friends = wish["friends"].as_bool().unwrap_or(false);
                let private = wish["private"].as_bool().unwrap_or(false);
                let open = friends && !private && wish["open"].as_bool().unwrap_or(false);
                let far = friends && wish["far"].as_bool().unwrap_or(false);
                Ok(Some(self.add(World {
                    name,
                    mine: true,
                    friends,
                    far,
                    open,
                    private,
                    token: secret(),
                    ..World::default()
                })))
            }
            "join_world" => match text("invitation").parse::<Invitation>() {
                Err(()) => Err("bad_invitation"),
                Ok(i) => match self.book.worlds.iter_mut().find(|w| !w.mine && same_world(&w.address, &i.address)) {
                    // The same person as before, now with the code of a team, or in another place.
                    Some(world) => {
                        let code = if i.code.is_empty() { world.code.clone() } else { i.code };
                        world.offered = Some(Invitation { code, ..i });
                        if world.played == 0 {
                            world.accept();
                        }
                        Ok(Some(Enter { world: world.id, new: false }))
                    }
                    None => {
                        let new = World { address: i.address, code: i.code, token: secret(), ..World::default() };
                        Ok(Some(Enter { new: false, ..self.add(new) }))
                    }
                },
            },
            "play_world" => {
                let Some(n) = known.filter(|n| self.book.worlds[*n].deleted.is_none()) else { return missing };
                self.book.worlds[n].offered = None;
                Ok(Some(Enter { world: self.book.worlds[n].id, new: false }))
            }
            _ => return None,
        })
    }

    /// Once at every start of the game. Only one day counts then, however far the clock went: it may
    /// be wrong, and nobody loses a world because they were away.
    pub fn count_the_day(&mut self) {
        let today = self.now / 86_400;
        for world in self.book.worlds.iter_mut().filter(|w| w.day != today) {
            if let Some(left) = &mut world.deleted {
                *left = left.saturating_sub(1);
                world.day = today;
            }
        }
    }

    fn add(&mut self, mut world: World) -> Enter {
        let worlds = &mut self.book.worlds;
        self.book.next = worlds.iter().map(|w| w.id).max().unwrap_or(0).max(self.book.next) + 1;
        world.id = self.book.next;
        worlds.push(world);
        Enter { world: self.book.next, new: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRINT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn send(start: &mut Start, wish: Value) -> Result<Option<Enter>, &'static str> {
        let n = start.book.worlds.len();
        start.send(&wish, &mut || format!("secret {n}")).unwrap()
    }

    #[test]
    fn an_invitation_is_found_in_a_message() {
        let whole = format!("play.example:4020#{PRINT}/ABCDEFGH");
        let read: Invitation = format!("Come and play!\n  <{whole}>, tonight #fun").parse().unwrap();
        assert_eq!((read.address.as_str(), read.code.as_str()), (&whole[..whole.len() - 9], "ABCDEFGH"));
        assert_eq!(read.to_string(), whole);
        let typed: Invitation = format!("[::1]:4020#{PRINT}/abcd-efgh").parse().unwrap();
        assert_eq!((typed.to_string(), typed.code), (format!("[::1]:4020#{PRINT}/ABCDEFGH"), "ABCDEFGH".into()));
        let both: Invitation = format!("192.168.1.5:4020,100.70.1.2:4020#{PRINT}/ABCDEFGH,").parse().unwrap();
        assert_eq!(both.address, format!("192.168.1.5:4020,100.70.1.2:4020#{PRINT}"));
        assert!(format!("a:1,b#{PRINT}").parse::<Invitation>().is_err());
        let own: Invitation = format!("10.0.0.2:4020#{PRINT}").parse().unwrap();
        assert_eq!(own.code, "");
        for bad in [
            "",
            "hello",
            "#",
            "host#",
            "host:1#ab/",
            &whole[..60],
            &format!("host:0#{PRINT}"),
            &format!("host#{PRINT}"),
        ] {
            assert!(bad.parse::<Invitation>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_world_is_started_joined_and_found_again() {
        let mut s = Start { now: 10 * 86_400, ..Start::default() };
        let begin = json!({"do": "start_world", "name": "  Our   valley ", "friends": true, "open": true});
        assert_eq!(send(&mut s, begin.clone()), Err("no_name"));
        send(&mut s, json!({"do": "rename_player", "name": "Ada"})).unwrap();
        assert_eq!(send(&mut s, json!({"do": "start_world", "name": " "})), Err("no_world_name"));
        assert_eq!(send(&mut s, begin), Ok(Some(Enter { world: 1, new: true })));
        let join = |code: &str| json!({"do": "join_world", "invitation": format!("friend:4020#{PRINT}{code}")});
        assert_eq!(send(&mut s, join("")), Ok(Some(Enter { world: 2, new: false })));
        // The code comes later: still the same person in the same world.
        assert_eq!(send(&mut s, join("/ABCDEFGH")), Ok(Some(Enter { world: 2, new: false })));
        // It moved. Once we were in, only an address that has let us in replaces the old one.
        let moved = format!("10.0.0.7:4021#{PRINT}");
        let wish = json!({"do": "join_world", "invitation": moved});
        s.book.worlds[1].played = 9;
        let old = s.book.worlds[1].address.clone();
        assert_eq!(send(&mut s, wish.clone()), Ok(Some(Enter { world: 2, new: false })));
        assert_eq!(s.book.worlds[1].address, old);
        s.book.worlds[1].accept();
        assert_eq!((s.book.worlds[1].address.as_str(), s.book.worlds[1].code.as_str()), (moved.as_str(), "ABCDEFGH"));
        s.book.worlds[1].played = 0;
        assert_eq!(send(&mut s, join("")), Ok(Some(Enter { world: 2, new: false })));
        let [ours, theirs] = &s.book.worlds[..] else { panic!() };
        assert_eq!((ours.name.as_str(), ours.open, ours.mine), ("Our valley", true, true));
        assert_eq!((theirs.code.as_str(), theirs.token.as_str()), ("ABCDEFGH", "secret 1"));
        assert_ne!(ours.token, theirs.token, "nobody may play as us elsewhere");

        s.book.worlds[1].played = 7 * 86_400;
        let shown = s.ask(&json!({"ask": "start"})).unwrap();
        assert_eq!((&shown["worlds"][0]["host"], &shown["worlds"][0]["days"]), (&json!("friend:4020"), &json!(3)));
        assert_eq!(shown["worlds"][1]["days"], Value::Null);
        assert!(!shown.to_string().contains("secret"), "the menus need no secrets");

        assert_eq!(send(&mut s, json!({"do": "forget_world", "world": 1})), Err("no_such_thing"), "our own work");
        assert_eq!(send(&mut s, json!({"do": "forget_world", "world": 2})), Ok(None));
        assert_eq!(send(&mut s, json!({"do": "play_world", "world": 2})), Err("no_such_thing"));
        // Its number isn't used again, so that no old folder gets a new world.
        assert_eq!(send(&mut s, join("")), Ok(Some(Enter { world: 3, new: false })));

        let kept: Book = serde_json::from_str(&serde_json::to_string(&s.book).unwrap()).unwrap();
        assert_eq!(kept, s.book);
    }

    #[test]
    fn a_world_of_our_own_is_renamed_and_deleted() {
        let mut s = Start { now: 1000 * 86_400, ..Start::default() };
        s.book.name = "Ada".into();
        send(&mut s, json!({"do": "start_world", "name": "Home"})).unwrap();
        let wish = |what: &str| json!({"do": what, "world": 1, "name": " The  mill "});
        assert_eq!(send(&mut s, json!({"do": "rename_world", "world": 1, "name": " "})), Err("no_world_name"));
        assert_eq!(send(&mut s, wish("rename_world")), Ok(None));
        assert_eq!(s.book.worlds[0].name, "The mill");
        let for_good = json!({"do": "delete_world", "world": 1, "for_good": true});
        assert_eq!(send(&mut s, for_good.clone()), Err("no_such_thing"), "never in one step");
        assert_eq!(send(&mut s, wish("restore_world")), Err("no_such_thing"));

        let left = |s: &Start| s.ask(&json!({"ask": "start"})).unwrap()["worlds"][0]["deleted"].clone();
        assert_eq!(left(&s), Value::Null);
        send(&mut s, wish("delete_world")).unwrap();
        assert_eq!(left(&s), json!(7));
        for what in ["play_world", "rename_world", "let_friends_in"] {
            assert_eq!(send(&mut s, wish(what)), Err("no_such_thing"), "{what}");
        }
        s.count_the_day();
        assert_eq!(left(&s), json!(7), "the same day");
        // A clock that jumps years takes one day, too, and so does one that jumps back.
        for (now, days) in [(9000, 6), (1000, 5), (1001, 4), (1002, 3), (1003, 2), (1004, 1)] {
            s.now = now * 86_400;
            s.count_the_day();
            send(&mut s, wish("delete_world")).unwrap();
            assert_eq!(left(&s), json!(days));
        }
        send(&mut s, wish("restore_world")).unwrap();
        assert!(send(&mut s, wish("play_world")).unwrap().is_some());

        send(&mut s, wish("delete_world")).unwrap();
        assert_eq!(left(&s), json!(7), "all of them again");
        for day in 2001..=2007 {
            s.now = day * 86_400;
            s.count_the_day();
        }
        assert!(s.book.worlds[0].deleted == Some(0) && left(&s).is_null());
        assert_eq!(send(&mut s, wish("restore_world")), Err("no_such_thing"));
        s.book.worlds[0].deleted = Some(3);
        send(&mut s, for_good).unwrap();
        assert_eq!(s.book.worlds[0].deleted, Some(0));

        // Only our own: a friend's is forgotten.
        let join = json!({"do": "join_world", "invitation": format!("friend:4020#{PRINT}")});
        send(&mut s, join).unwrap();
        for what in ["rename_world", "delete_world"] {
            assert_eq!(send(&mut s, json!({"do": what, "world": 2, "name": "x"})), Err("no_such_thing"));
        }
    }

    #[test]
    fn no_world_is_pushed_out_by_others() {
        let mut s = Start::default();
        s.book.name = "Ada".into();
        // Where no friends come in, no other teams do either.
        send(&mut s, json!({"do": "start_world", "name": "Home", "open": true})).unwrap();
        let home = s.book.worlds.last().unwrap();
        assert!(!home.open && !home.friends);
        for n in 1..=80 {
            // Each one is another world.
            let invitation = format!("host:4020#{n:064x}");
            send(&mut s, json!({"do": "join_world", "invitation": invitation})).unwrap();
        }
        // In each of them somebody waits for us: our character and all that is theirs.
        assert_eq!(s.book.worlds.len(), 81);
        assert!(s.book.worlds[0].mine);
        assert_eq!(s.book.worlds.last().unwrap().id, 81);
    }

    #[test]
    fn a_private_world_is_for_one_team() {
        let mut s = Start::default();
        s.book.name = "Ada".into();
        let begin = json!({"do": "start_world", "name": "Ours", "friends": true, "open": true, "private": true});
        assert_eq!(send(&mut s, begin), Ok(Some(Enter { world: 1, new: true })));
        send(&mut s, json!({"do": "start_world", "name": "Ours", "friends": true, "open": true})).unwrap();
        let [ours, shared] = &s.book.worlds[..] else { panic!() };
        assert!(ours.private && ours.friends && !ours.open);
        assert!(!shared.private && shared.open);
        assert_ne!(ours.token, shared.token, "somebody else in each of them");
        // Books of before know none.
        let old: World = serde_json::from_value(json!({"id": 4, "mine": true})).unwrap();
        assert!(!old.private);
    }

    #[test]
    fn text_of_strangers_stays_on_its_line() {
        assert_eq!(clean("a\u{202e}b\u{200b}c\r\n  d\u{7}", 300), "abc d");
        assert_eq!(clean(&"x".repeat(900), 300).len(), 300);
        for host in ["evil\u{202e}host", "a;b", &"x".repeat(300)] {
            assert!(format!("{host}:4020#{PRINT}").parse::<Invitation>().is_err(), "{host}");
        }
    }
}
