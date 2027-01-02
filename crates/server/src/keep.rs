//! `ff-server keep FOLDER`: a server that stays on by itself. It reads what the owner wrote into
//! `settings.txt`, comes back after a mistake, takes an update of the game along, keeps copies of the
//! world, and writes down what friends need to come in. Whatever starts it with the computer only has
//! to start this one program.

use crate::files::{make_private, random, write_private};
use crate::invite::Rights;
use crate::owner::{Owner, Wish};
use crate::program::Failed;
use crate::run::{run, Speed, Stop};
use crate::say::{said, say};
use crate::server::{Options, Server};
use ff_content::Content;
use ff_terrain::Map;
use std::collections::BTreeMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FIRST_SETTINGS: &str = "\
# Settings of this server. Change what is behind the = and start the server again.

# How players see this world before they come in.
name = Our world

# The door of this computer. A router has to pass it on (UDP) if friends come from outside.
port = 4020

# Where friends from outside find this server, such as myname.example.org:4020. Empty: only at home.
found-at =

# yes: only one team, for friends who play together. no: up to all teams of the world, each with its own code.
one-team = no

# yes: a new world is a private home: one team, and only who is invited comes in, also the first. Write names into
# invite.txt while the server runs. It counts only when the world is made.
private = no

# A copy of the world is made once a day when nobody plays. So many are kept, 0 for none.
copies = 7

# The line of a lobby, for raids between worlds. Empty: only raids inside this world.
lobby =
";
const KNOWN: [&str; 7] = ["name", "port", "found-at", "one-team", "private", "copies", "lobby"];
/// So long holds an invitation from `invite.txt`.
const INVITED_HOURS: u32 = 72;

/// It has to be looked at by somebody. Whatever starts this program should not start it again.
const NEEDS_YOU: u8 = 4;
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// Whoever ran for so long is well again.
const WELL: Duration = Duration::from_secs(600);
const DAY: Duration = Duration::from_secs(24 * 3600);
const COPY: &str = ".copy";
/// A copy that is not whole yet.
const PART: &str = "part";
/// So many copies are kept that were made before a world was changed on opening.
const BEFORE: usize = 5;
/// Here stands why nobody can play. Gone as soon as the world is open.
/// So long `send_out.txt` must have been left alone.
const RESTED: Duration = Duration::from_secs(2);
const PROBLEM: &str = "problem.txt";

struct Settings(BTreeMap<String, String>);

impl Settings {
    fn read(text: &str) -> Result<Self, String> {
        let mut all = BTreeMap::new();
        // Some editors on Windows put an invisible sign in front.
        for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line.split_once('=').ok_or(format!("line {}: there is no =", n + 1))?;
            if !KNOWN.contains(&name.trim()) {
                return Err(format!("line {}: nothing is called {}", n + 1, name.trim()));
            }
            all.insert(name.trim().to_owned(), value.trim().to_owned());
        }
        Ok(Self(all))
    }

    fn get(&self, name: &str) -> &str {
        self.0.get(name).map_or("", String::as_str)
    }

    fn number<T: std::str::FromStr>(&self, name: &str, usual: T) -> Result<T, String> {
        match self.get(name) {
            "" => Ok(usual),
            text => text.parse().map_err(|_| format!("{name} can't be {text}")),
        }
    }

    fn options(&self, rounds: &[Arc<Map>]) -> Result<Options, String> {
        let port: u16 = self.number("port", 4020)?;
        let places: Vec<String> =
            self.get("found-at").split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect();
        if port == 0 {
            return Err("port can't be 0".into());
        }
        if let Some(bad) = places.iter().find(|p| !ff_protocol::is_place(p)) {
            return Err(format!("found-at needs a name or address and a port, such as my.example.org:4020, not {bad}"));
        }
        if places.len() > ff_protocol::MOST_PLACES {
            return Err(format!("found-at can't have more than {} places", ff_protocol::MOST_PLACES));
        }
        let yes = |name: &str| match self.get(name) {
            "yes" => Ok(true),
            "no" | "" => Ok(false),
            other => Err(format!("{name} is yes or no, not {other}")),
        };
        let private = yes("private")?;
        let one_team = yes("one-team")?;
        Ok(Options {
            listen: SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)),
            name: self.get("name").to_owned(),
            found_at: places,
            one_team,
            private,
            // Whatever the setting says today: a world that is private stays so.
            by_invitation: true,
            lobby: Some(self.get("lobby").to_owned()).filter(|l| !l.is_empty()),
            round_maps: rounds.to_vec(),
            build: crate::program::build(),
            ..Options::default()
        })
    }
}

/// `mend`: give up what can't be read of a damaged world. Only when the owner says so.
/// `stay`: when it needs its owner it does nothing until it is stopped, instead of ending. For whatever would start it
/// again and again, as the tasks of Windows do.
pub fn keep(folder: &Path, mend: bool, stay: bool) -> Result<(), Failed> {
    let stop = Stop::default();
    stop.on_signals();
    let ended = keep_on(folder, mend, &stop);
    if let Err(why) = &ended {
        tell(folder, why);
        if stay {
            say(why);
        }
        while stay && !stop.asked() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    said();
    ended.map_err(|why| Failed(NEEDS_YOU, why))
}

/// The owner writes who has to go into `send_out.txt`, a name a line, while the server runs. Each gets
/// no further without the team's new code. `sent_out.txt` says what was done, with those codes: nobody
/// else may be left to read one.
fn send_out(folder: &Path, desk: &Owner) {
    let names = take_names(&folder.join("send_out.txt"));
    if names.is_empty() {
        return;
    }
    let mut done = String::new();
    for name in &names {
        let line = if desk.people().iter().any(|p| &p.name == name) {
            desk.wish(Wish::SendOut(name.clone()));
            match new_code(desk, name) {
                Some(code) => format!("{name} is sent out. Only with the code {code} they come back."),
                None => format!("{name} is being sent out"),
            }
        } else {
            format!("nobody called {name} has played here")
        };
        say(&line);
        done += &(line + "\n");
    }
    let note = folder.join("sent_out.txt");
    write_private(&note, done.as_bytes()).unwrap_or_else(|e| say(&format!("{}: {e}", note.display())));
}

/// The owner of a private home writes who may come into `invite.txt`, a name a line, while the server runs.
/// `invited.txt` gets a line for each, which only that person can use, once.
fn invite(folder: &Path, desk: &Owner, options: &Options, secret: &str) {
    let names = take_names(&folder.join("invite.txt"));
    if names.is_empty() {
        return;
    }
    let mut done = String::new();
    for name in &names {
        let code_of =
            |name: &str| desk.invited().into_iter().find(|i| i.name == name).map(|i| i.code.text().to_owned());
        // A waiting invitation is renewed: its old code is dead.
        let before = code_of(name);
        desk.wish(Wish::Invite { name: name.clone(), rights: Rights::ALL, hours: INVITED_HOURS });
        let code = (0..30).find_map(|_| {
            std::thread::sleep(Duration::from_millis(100));
            code_of(name).filter(|code| Some(code) != before.as_ref())
        });
        let Some(code) = code else {
            done += &format!("{name} can't be invited: no private home, no name to play under, playing here, or 32 invitations wait\n");
            continue;
        };
        let port = options.listen.port();
        let places = std::iter::once(format!("{}:{port}", own_address())).chain(options.found_at.iter().cloned());
        done += &format!("{name}, within {INVITED_HOURS} hours, one of:\n");
        places.for_each(|place| done += &format!("    {place}#{secret}/{code}\n"));
    }
    say(&format!("invitations written for {} names", names.len()));
    // The newest last: lines that are not handed on yet stay.
    let note = folder.join("invited.txt");
    let done = fs::read_to_string(&note).unwrap_or_default() + &done;
    write_private(&note, done.as_bytes()).unwrap_or_else(|e| say(&format!("{}: {e}", note.display())));
}

/// The names in such a file, a line each. The file is taken away.
fn take_names(file: &Path) -> Vec<String> {
    // Left until it has rested: it may still be written, and whoever just came in is not known yet.
    let written = fs::metadata(file).and_then(|m| m.modified()).ok();
    if written.and_then(|at| at.elapsed().ok()).is_none_or(|age| age < RESTED) {
        return vec![];
    }
    let Ok(bytes) = fs::read(file) else { return vec![] };
    // Editors of Windows write UTF-8 with a mark before it, and its older shell UTF-16.
    let text = match bytes.strip_prefix(&[0xff, 0xfe]) {
        Some(wide) => String::from_utf16_lossy(
            &wide.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>(),
        ),
        None => String::from_utf8_lossy(&bytes).into_owned(),
    };
    let names: Vec<String> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .collect();
    if names.is_empty() || fs::remove_file(file).is_err() {
        return vec![];
    }
    names
}

/// The server does it in its next moments, and then tells.
fn new_code(desk: &Owner, name: &str) -> Option<String> {
    (0..30).find_map(|_| {
        std::thread::sleep(Duration::from_millis(100));
        desk.people().into_iter().find(|p| p.name == name)?.back_with.map(|code| code.text().to_owned())
    })
}

/// For an owner who doesn't see what this program says.
fn tell(folder: &Path, why: &str) {
    let file = folder.join(PROBLEM);
    fs::write(&file, format!("{why}\n")).unwrap_or_else(|e| say(&format!("{}: {e}", file.display())));
}

fn keep_on(folder: &Path, mend: bool, stop: &Stop) -> Result<(), String> {
    let with = |what: &Path, e: std::io::Error| format!("{}: {e}", what.display());
    fs::create_dir_all(folder).map_err(|e| with(folder, e))?;
    let file = folder.join("settings.txt");
    if !file.exists() {
        fs::write(&file, FIRST_SETTINGS).map_err(|e| with(&file, e))?;
        say(&format!("wrote {} with the usual settings", file.display()));
    }
    let settings = fs::read_to_string(&file).map_err(|e| with(&file, e))?;
    let settings = Settings::read(&settings).map_err(|e| format!("{}: {e}", file.display()))?;
    let copies: usize = settings.number("copies", 7).map_err(|e| format!("{}: {e}", file.display()))?;
    let content = Arc::new(Content::load(&folder.join("content/data"))?);
    let land = Arc::new(map(&content, &folder.join("maps/world.ffmap"))?);
    // The same places and the same order as in the game.
    let mut rounds = files(&folder.join("maps"), "abbey.ffmap");
    rounds.extend(files(&folder.join("maps/expeditions"), ".ffmap"));
    let rounds = rounds.iter().map(|f| map(&content, f).map(Arc::new)).collect::<Result<Vec<_>, _>>()?;
    let mut options = settings.options(&rounds).map_err(|e| format!("{}: {e}", file.display()))?;
    let desk = Owner::default();
    options.desk = Some(desk.clone());
    // The lands of private homes, so that one that was moved here opens.
    let shelf = files(&folder.join("maps/shelf"), ".ffmap");
    options.shelf = shelf.iter().map(|f| map(&content, f).map(Arc::new)).collect::<Result<Vec<_>, _>>()?;

    let (world, kept) = (folder.join("world"), folder.join("copies"));
    let (mut wait, mut mend, mut copied) = (Duration::from_secs(1), mend, false);
    while !stop.asked() {
        if copies > 0 && is_due(&kept) && ff_save::has_world(&world) {
            copy(&world, &kept, &format!("{}{COPY}", now()), copies)
                .unwrap_or_else(|e| say(&format!("no copy of the world: {e}")));
        }
        let since = Instant::now();
        // On threads of their own, so that a mistake there doesn't end this one.
        let server = std::thread::scope(|s| {
            s.spawn(|| open(&world, &kept, &content, &land, &options, mend, &mut copied)).join()
        });
        let why = match server.unwrap_or_else(|_| Err(Trouble::Later("a mistake in this program".into()))) {
            Err(Trouble::NeedsYou(why)) => return Err(why),
            Err(Trouble::Later(why)) => why,
            Ok(server) => {
                mend = false;
                let lines = invitation(&server, &options);
                let note = folder.join("invitation.txt");
                write_private(&note, lines.as_bytes()).unwrap_or_else(|e| say(&with(&note, e)));
                let _ = fs::remove_file(folder.join(PROBLEM));
                println!("{lines}");
                let rest = if copies > 0 { stop.but_rest_at(Instant::now() + DAY) } else { stop.clone() };
                let secret = server.invitation().split_once('#').map_or_else(String::new, |l| l.1.to_owned());
                let running = std::thread::spawn(move || run(server, Speed::Real, None, &rest, None));
                while !running.is_finished() {
                    send_out(folder, &desk);
                    invite(folder, &desk, &options, &secret);
                    std::thread::sleep(Duration::from_millis(200));
                }
                match running.join() {
                    Ok(Ok(())) if stop.asked() => {
                        say("stopped in good order");
                        return Ok(());
                    }
                    Ok(Ok(())) => continue,
                    Ok(Err(why)) => why,
                    Err(_) => "a mistake in this program".into(),
                }
            }
        };
        if since.elapsed() > WELL {
            wait = Duration::from_secs(1);
        }
        let why = format!("the world stopped: {why}. It starts again in {} s", wait.as_secs());
        say(&why);
        tell(folder, &why);
        let until = Instant::now() + wait;
        while Instant::now() < until && !stop.asked() {
            std::thread::sleep(Duration::from_millis(100));
        }
        wait = (wait * 2).min(LONGEST_WAIT);
    }
    Ok(())
}

enum Trouble {
    /// It may be better in a while.
    Later(String),
    NeedsYou(String),
}

/// As it was, or else by the rules of an updated game. The world of before is copied first.
fn open(
    world: &Path,
    kept: &Path,
    content: &Arc<Content>,
    land: &Arc<Map>,
    options: &Options,
    mend: bool,
    copied: &mut bool,
) -> Result<Server, Trouble> {
    let new = !ff_save::has_world(world);
    let how = Options { new: new.then(random), ..options.clone() };
    let why = match Server::open(world, content.clone(), land.clone(), how) {
        Ok(server) => return Ok(server),
        Err(why) => why,
    };
    if passes(&why) {
        return Err(Trouble::Later(why));
    }
    if new || why.contains("newer build") {
        return Err(Trouble::NeedsYou(why));
    }
    if !*copied {
        copy(world, kept, &format!("before-{}", now()), BEFORE).map_err(|e| Trouble::Later(format!("no copy: {e}")))?;
        *copied = true;
    }
    say(&format!("the world doesn't open as it was ({why}). A copy of it is in {}", kept.display()));
    let how = Options {
        accept_other_build: true,
        accept_difference: true,
        recover_to: mend.then_some(u64::MAX),
        ..options.clone()
    };
    Server::open(world, content.clone(), land.clone(), how).map_err(|e| {
        if passes(&e) {
            return Trouble::Later(e);
        }
        let next = if mend {
            "Take one of the copies: put it in the place of the folder world."
        } else {
            "Start it once with --mend to go on without the damaged part, or put one of the copies in the place of the folder world."
        };
        Trouble::NeedsYou(format!("The world doesn't open: {e}\n{next}"))
    })
}

/// Not a fault of the world: another program, a full disk, a network that isn't there yet after a power cut.
fn passes(why: &str) -> bool {
    // The last one is in every refusal of the operating system.
    ["can't listen", "another server", "the disk is full", "can't find the lobby", "(os error "]
        .iter()
        .any(|w| why.contains(w))
}

/// What friends type in, for a person.
fn invitation(server: &Server, options: &Options) -> String {
    let line = server.invitation();
    let secret = line.split_once('#').map_or("", |l| l.1);
    let port = options.listen.port();
    let mut text = format!("{} is open.\n\nIn the same house:\n    {}:{port}#{secret}\n", options.name, own_address());
    if options.found_at.is_empty() {
        text += "\nFrom outside: not set up. README.txt says how.\n";
    } else {
        text += "\nFrom outside:\n";
        options.found_at.iter().for_each(|place| text += &format!("    {place}#{secret}\n"));
    }
    text += if server.is_private() {
        "\nA private home: write a name into invite.txt, and invited.txt gets the line for that person.\n"
    } else {
        "\nWhoever comes first founds a team. Its page \"Playing together\" then has a line for the others.\n"
    };
    if let Some(line) = server.lobby_line() {
        text += &format!("\nFor the owner of the lobby:\n    {line}\n");
    }
    text
}

/// Where others in the same network find this computer. Nothing is sent for it.
fn own_address() -> IpAddr {
    let ask = || {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
        socket.local_addr()
    };
    ask().map_or(Ipv4Addr::LOCALHOST.into(), |a| a.ip())
}

fn map(content: &Content, file: &Path) -> Result<Map, String> {
    let with = |e: String| format!("{}: {e}", file.display());
    let bytes = ff_save::read_file(file, ff_save::MAX_FILE).map_err(|e| with(e.to_string()))?;
    Map::from_pack(content, &bytes).map_err(|e| with(e.to_string()))
}

/// Those with this ending, sorted by name.
fn files(folder: &Path, end: &str) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
    let mut all: Vec<_> = all.filter(|f| f.to_str().is_some_and(|f| f.ends_with(end))).collect();
    all.sort();
    all
}

/// Whether the newest copy is almost a day old, or there is none.
fn is_due(kept: &Path) -> bool {
    let newest = files(kept, COPY).pop();
    let age = newest.and_then(|f| fs::metadata(f).ok()?.modified().ok()?.elapsed().ok());
    age.is_none_or(|age| age + Duration::from_secs(600) > DAY)
}

/// Under this name if it became whole, and not at all otherwise. Of those with the same kind of name the newest `most`
/// are kept.
fn copy(world: &Path, kept: &Path, name: &str, most: usize) -> Result<(), String> {
    // Another server may be writing in it.
    let held = ff_save::hold(world).map_err(|e| e.to_string())?;
    let part = kept.join(PART);
    let away = || if part.exists() { fs::remove_dir_all(&part) } else { Ok(()) };
    let made = away().and_then(|()| copy_to(world, &part)).and_then(|()| fs::rename(&part, kept.join(name)));
    drop(held);
    if let Err(e) = made {
        // It would take the room that the world needs.
        let _ = away();
        return Err(e.to_string());
    }
    let daily = name.ends_with(COPY);
    let mut all = files(kept, "");
    all.retain(|f| {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        if daily {
            name.ends_with(COPY)
        } else {
            name.starts_with("before-")
        }
    });
    all[..all.len().saturating_sub(most)].iter().try_for_each(fs::remove_dir_all).map_err(|e| e.to_string())
}

/// With the folders in it, and safe from a power cut. The key of the server is in there, so nobody else may read it.
fn copy_to(from: &Path, to: &Path) -> std::io::Result<()> {
    make_private(to).map_err(std::io::Error::other)?;
    for file in fs::read_dir(from)? {
        let file = file?;
        let there = to.join(file.file_name());
        match file.file_type()? {
            kind if kind.is_dir() => copy_to(&file.path(), &there)?,
            // The lock is empty, and Windows lets nobody read it.
            kind if kind.is_file() && file.file_name() != "lock" => {
                fs::copy(file.path(), &there)?;
                fs::OpenOptions::new().write(true).open(there)?.sync_all()?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// The day and the time in Greenwich, so that the names sort: `2026-12-26_0417`.
fn now() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let ((year, month, day), minutes) = (date(seconds / 86_400), seconds / 60 % 1440);
    format!("{year}-{month:02}-{day:02}_{:02}{:02}", minutes / 60, minutes % 60)
}

/// Year, month and day of so many days after the first of January 1970.
fn date(mut days: u64) -> (u64, usize, u64) {
    let leap = |y: u64| y.is_multiple_of(4) && !y.is_multiple_of(100) || y.is_multiple_of(400);
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 0;
    for long in [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < long {
            break;
        }
        days -= long;
        month += 1;
    }
    (year, month + 1, days + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_have_their_date() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date(20_813), (2026, 12, 26));
        assert_eq!(date(20_818), (2026, 12, 31));
        assert_eq!(date(20_819), (2027, 1, 1));
    }

    #[test]
    fn copies_are_whole_and_not_too_many() {
        let folder = std::env::temp_dir().join(format!("ff-copies-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let (world, kept) = (folder.join("world"), folder.join("copies"));
        fs::create_dir_all(world.join("rounds")).unwrap();
        fs::write(world.join("rounds/1.save"), "a").unwrap();
        // What a power cut left of one.
        fs::create_dir_all(kept.join(PART).join("old")).unwrap();
        for n in 1..=4 {
            copy(&world, &kept, &format!("{n}{COPY}"), 2).unwrap();
        }
        copy(&world, &kept, "before-1", BEFORE).unwrap();
        let names: Vec<_> = files(&kept, "").iter().map(|f| f.file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["3.copy", "4.copy", "before-1"]);
        assert!(kept.join("4.copy/rounds/1.save").exists() && !kept.join("4.copy/old").exists());
        // Somebody plays in it.
        let held = ff_save::hold(&world).unwrap();
        assert!(copy(&world, &kept, "5.copy", 2).is_err());
        drop(held);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn settings_are_read_as_a_person_writes_them() {
        let usual = Settings::read(FIRST_SETTINGS).unwrap().options(&[]).unwrap();
        assert_eq!((usual.name.as_str(), usual.listen.port(), usual.one_team), ("Our world", 4020, false));
        assert!(usual.found_at.is_empty() && usual.lobby.is_none());
        let own = "\u{feff}name=A = B\r\n port = 5000 \r\n found-at = a.example.org:1, 1.2.3.4:5\r\none-team = yes";
        let own = Settings::read(own).unwrap().options(&[]).unwrap();
        assert_eq!((own.name.as_str(), own.listen.port(), own.one_team), ("A = B", 5000, true));
        assert_eq!(own.found_at, ["a.example.org:1", "1.2.3.4:5"]);
        assert!(Settings::read("prot = 1").is_err() && Settings::read("port").is_err());
        for bad in ["port = 0", "port = x", "found-at = here", "one-team = maybe"] {
            assert!(Settings::read(bad).unwrap().options(&[]).is_err(), "{bad}");
        }
    }
}
