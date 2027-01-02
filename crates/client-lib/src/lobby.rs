//! What comes before the game: the player's worlds, the way into one, and the server of a world of
//! their own, which runs in this program on a thread of its own. The player joins that one over the
//! network like all others, so there is only one way to play.

use crate::host::{Host, Open, Ways};
use crate::real::link;
use crate::router::towards;
use crate::{shelf, twice};
use ff_client_core::{Client, State};
use ff_content::Content;
use ff_menus::Door;
use ff_protocol::ANY_TEAM;
use ff_screens::start::{Book, Enter, Invitation, Older, Start, World};
use ff_screens::Screens;
use ff_server::{run, Options, Owner, Server, Speed, Stop};
use ff_terrain::Map;
use serde_json::{json, Value};
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

const BOOK: &str = "worlds.json";
const WORLDS: &str = "worlds";
/// The first world of a player listens here, the next ones close by.
const FIRST_PORT: u16 = 4020;
const PORTS: u16 = 100;
const PORT_TRIES: u64 = 8;
/// Addresses of this computer in one invitation.
const MOST_ADDRESSES: usize = 6;
/// How the server's words begin when the port was not to be had.
const CANT_LISTEN: &str = "can't listen";

/// The server of our own world.
struct Home {
    world: u64,
    /// The player was in it.
    played: bool,
    stop: Stop,
    /// Its address, once it listens, and a word for the player about how it opened.
    ready: Receiver<(String, Option<&'static str>)>,
    thread: Option<JoinHandle<Result<(), String>>>,
    /// What the player may do with it while it runs.
    host: Arc<Host>,
    /// Since it listens.
    ways: Option<Ways>,
}

impl Home {
    /// `before` is the same world, still being saved. `mend`: the player goes back to its last good moment.
    /// `back`: to this step, though nothing is wrong.
    fn start(
        folder: PathBuf,
        content: Arc<Content>,
        land: Arc<Map>,
        (round, shelf): (Vec<Arc<Map>>, Vec<Arc<Map>>),
        world: &World,
        before: Option<Self>,
        mend: bool,
        back: Option<u64>,
    ) -> Self {
        let stop = Stop::default();
        let (tell, ready) = channel();
        let host = Host::new(Open { friends: world.friends, far: world.far });
        let (theirs, world, owner) = (stop.clone(), world.clone(), host.owner.clone());
        let id = world.id;
        let work = move || {
            drop(before);
            let new = !ff_save::has_world(&folder);
            let open =
                |how: How| open_at_a_port(&folder, &content, &land, (&round, &shelf), (&world, &owner), new, how);
            let (second, word) = match back {
                Some(step) => (How::Back(step), "went_back"),
                None if mend => (How::Mend, "mended"),
                None => (How::Updated, "updated"),
            };
            let first =
                back.map_or_else(|| open(How::Strict), |step| Err(format!("the player went back to step {step}")));
            let (server, remark) = match first {
                // After a crash the log is played again. When the game was updated in between, that
                // goes a little differently, which nobody at home can judge. The new rules check
                // every command of it, so the world is a good one. The old one is kept beside it.
                Err(why) if !new => {
                    let copy = copy_world(&folder).map_err(|e| match back {
                        Some(_) => format!("Your world is as it was. There must be a copy before it goes back: {e}"),
                        None => format!("{why} ({e})"),
                    })?;
                    match open(second) {
                        Ok(server) => {
                            (keep_copy(&folder, &copy, &why).map(|()| server).map_err(|e| e.to_string())?, Some(word))
                        }
                        // Then it was something else. A second try that got far enough to change
                        // the world leaves the copy, so that nothing of before is lost.
                        Err(e) => {
                            let same = names(&folder) == names(&copy);
                            let _ = if same { fs::remove_dir_all(&copy) } else { keep_copy(&folder, &copy, &why) };
                            return Err(match back {
                                Some(_) if same => format!("Your world is as it was. It can't go back to then: {e}"),
                                Some(_) => e,
                                None => why,
                            });
                        }
                    }
                }
                done => (done?, None),
            };
            let remark = remark.or(server.land_changed().then_some("land_changed"));
            // Nobody waits any more: then it stops at once.
            let _ = tell.send((server.invitation(), remark));
            run(server, Speed::Real, None, &theirs, None)
        };
        let thread = std::thread::Builder::new().name("own world".into()).spawn(work);
        Self { world: id, played: false, stop, ready, thread: thread.ok(), host, ways: None }
    }

    fn is_over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished) && self.ways.as_ref().is_none_or(Ways::is_over)
    }

    fn stop(&self) {
        self.stop.now();
        self.ways.iter().for_each(Ways::end);
    }

    /// How it ended. Waits for that.
    fn end(&mut self) -> Result<(), String> {
        let broken = || Err("Your world stopped because of a mistake in the game.".to_owned());
        self.thread.take().map_or_else(broken, |t| t.join().unwrap_or_else(|_| broken()))
    }

    /// Why it ended without being asked to, if it did.
    fn ended(&mut self) -> Option<String> {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished).then(|| {
            let why = self.end().err().unwrap_or("Your world has stopped.".into());
            eprintln!("world {} has stopped: {why}", self.world);
            why
        })
    }
}

impl Drop for Home {
    /// Saves everything, and nothing of this library runs on.
    fn drop(&mut self) {
        self.stop();
        if let Some(Ok(Err(why))) = self.thread.take().map(JoinHandle::join) {
            eprintln!("the world didn't stop in good order: {why}");
        }
    }
}

/// For what no server said.
fn ended(text: &str) -> Value {
    json!({"state": "ended", "text": text})
}

/// How a world is opened after a crash.
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// Only if everything comes out as it was.
    Strict,
    /// By the rules of the game as it is now.
    Updated,
    /// As far as it is whole. The rest is given up.
    Mend,
    /// As the save of this step has it. The rest is given up.
    Back(u64),
}

/// Opens our own world, or makes it when it is `new`.
/// Tries another port when another program was faster.
fn open_at_a_port(
    folder: &Path,
    content: &Arc<Content>,
    land: &Arc<Map>,
    (round, shelf): (&[Arc<Map>], &[Arc<Map>]),
    (world, owner): (&World, &Owner),
    new: bool,
    how: How,
) -> Result<Server, String> {
    // Who plays alone can't be found in the network, and their system has nothing to ask them.
    let ip = if world.friends { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    let mut last = world.port;
    for attempt in 0.. {
        // Each try begins to look somewhere else, or it would find the port that just failed.
        let port = free_port(last, world.id + attempt, ip);
        let options = Options {
            listen: SocketAddr::from((ip, port)),
            // The last try may have made the world already.
            new: (new && !ff_save::has_world(folder)).then(random),
            name: world.name.clone(),
            one_team: !world.open,
            private: world.private,
            owner: Some(ff_base::hash32(world.token.as_bytes())),
            desk: Some(owner.clone()),
            shut: !world.friends,
            accept_other_build: how != How::Strict,
            accept_difference: how != How::Strict,
            recover_to: match how {
                How::Strict | How::Updated => None,
                How::Mend => Some(u64::MAX),
                How::Back(step) => Some(step),
            },
            recover_only_there: matches!(how, How::Back(_)),
            round_maps: round.to_vec(),
            shelf: shelf.to_vec(),
            ..Options::default()
        };
        match Server::open(folder, content.clone(), land.clone(), options) {
            // Another program was faster. It may be gone again already, so the error tells.
            Err(why) if attempt < PORT_TRIES && why.starts_with(CANT_LISTEN) => last = 0,
            done => return done,
        }
    }
    unreachable!("the last try returns")
}

/// The files of a world by name, but not the two that every try writes.
fn names(folder: &Path) -> Vec<std::ffi::OsString> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = files.map(|f| f.file_name()).filter(|n| n != "epoch" && n != "lock").collect();
    names.sort();
    names
}

/// Whether going back can help. Not when the trouble is not in what the folder holds.
fn worth_rescuing(why: &str) -> bool {
    !["newer build", "the land this world", CANT_LISTEN, "another server", "the disk is full"]
        .iter()
        .any(|other| why.contains(other))
}

/// `worlds/7` to `worlds/7.new`, which it gives.
fn copy_world(folder: &Path) -> std::io::Result<PathBuf> {
    let copy = folder.with_extension("new");
    remove_folder(&copy)?;
    // Half a copy would only fill the disk.
    copy_folder(folder, &copy).inspect_err(|_| drop(remove_folder(&copy)))?;
    Ok(copy)
}

/// With the folders in it: the expeditions and their ledger are part of the world.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut how = fs::DirBuilder::new();
    // The key of the server is in there.
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut how, 0o700);
    how.create(to)?;
    for file in fs::read_dir(from)? {
        let file = file?;
        let kind = file.file_type()?;
        if kind.is_dir() {
            copy_folder(&file.path(), &to.join(file.file_name()))?;
        } else if kind.is_file() {
            fs::copy(file.path(), to.join(file.file_name()))?;
        }
    }
    Ok(())
}

/// As `worlds/7.before`, in the place of the one of last time. Why it was needed stands beside the
/// world: with the same build it is a fault of ours, not an update.
fn keep_copy(folder: &Path, copy: &Path, why: &str) -> std::io::Result<()> {
    fs::write(copy.join("why.txt"), why)?;
    let before = folder.with_extension("before");
    remove_folder(&before)?;
    fs::rename(copy, before)
}

fn remove_folder(folder: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The one of last time, or one that nobody uses. Each world begins to look at another one, so that
/// friends who wait for one world don't knock at the next.
fn free_port(last: u16, world: u64, ip: Ipv4Addr) -> u16 {
    let near = (0..PORTS).map(|n| FIRST_PORT + ((world - 1 + u64::from(n)) % u64::from(PORTS)) as u16);
    let first = Some(last).filter(|p| *p > 0);
    first.into_iter().chain(near).find(|p| is_free(ip, *p)).unwrap_or(0)
}

fn is_free(ip: Ipv4Addr, port: u16) -> bool {
    UdpSocket::bind((ip, port)).is_ok()
}

/// Where others in the same network find this computer. Nothing is sent for it: the system only
/// says from which address it would.
fn own_address() -> Ipv4Addr {
    towards((Ipv4Addr::new(192, 0, 2, 1), 9).into()).unwrap_or(Ipv4Addr::LOCALHOST)
}

/// A private network has these, and so has a network at home. 25 and 26 are what some programs
/// for private networks give out.
fn is_private(ip: Ipv4Addr) -> bool {
    ip.is_private() || is_private_link(ip)
}

/// Addresses that private networks between houses give out, such as Tailscale or Hamachi.
pub fn is_private_link(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    matches!(first, 25 | 26) || (first == 100 && (64..128).contains(&second))
}

/// Adapters of virtual machines on this computer, which no friend can reach.
/// Windows names them in words. VirtualBox's may look like any other, but not by its address.
fn only_inside(adapter: &str, ip: IpAddr) -> bool {
    let name = adapter.to_ascii_lowercase();
    ["docker", "br-", "veth", "virbr", "vmnet", "vboxnet", "bridge1"].iter().any(|start| name.starts_with(start))
        || ["vmware", "virtualbox"].iter().any(|part| name.contains(part))
        || matches!(ip, IpAddr::V4(ip) if ip.octets()[..3] == [192, 168, 56])
}

/// Where friends may find this computer: in the network at home, and over private networks to
/// other houses. Apart from the usual one, never a public address.
pub fn own_addresses() -> Vec<Ipv4Addr> {
    let found = if_addrs::get_if_addrs().unwrap_or_default().into_iter();
    let found = found.filter(|i| !i.is_loopback() && !only_inside(&i.name, i.ip()));
    let found = found.filter_map(|i| match i.ip() {
        IpAddr::V4(ip) if is_private(ip) => Some(ip),
        _ => None,
    });
    in_order(own_address(), found.collect())
}

/// The usual one first, then those of private networks between houses. Few enough to try.
fn in_order(usual: Ipv4Addr, mut others: Vec<Ipv4Addr>) -> Vec<Ipv4Addr> {
    others.sort_by_key(|ip| (!is_private_link(*ip), *ip));
    let mut all = if usual.is_loopback() && !others.is_empty() { vec![] } else { vec![usual] };
    for ip in others {
        if !all.contains(&ip) {
            all.push(ip);
        }
    }
    all.truncate(MOST_ADDRESSES);
    all
}

/// The address as friends get it: `ip:port,ip:port#fingerprint`.
fn found_at(ips: &[Ipv4Addr], port: u16, print: &str) -> String {
    let places = ips.iter().map(|ip| format!("{ip}:{port}"));
    let places: Vec<String> = places.chain(ff_client_core::tunnel::place()).collect();
    format!("{}#{print}", places.join(","))
}

/// Each hasher of the standard library starts with random keys of the system.
fn random() -> u64 {
    RandomState::new().hash_one(0)
}

/// A new token. As the keys of one thread follow each other, all goes through one hash.
fn secret() -> String {
    let bytes: Vec<u8> = (0..8).flat_map(|n| RandomState::new().hash_one(n).to_le_bytes()).collect();
    ff_base::hash32(&bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Only one game at a time works with this folder. The system lets go of it, also after a crash.
fn hold(folder: &Path) -> Result<fs::File, String> {
    let path = folder.join("in-use");
    let open = fs::create_dir_all(folder).and_then(|()| fs::File::create(&path));
    let file = open.map_err(|e| format!("{}: {e}", path.display()))?;
    match file.try_lock() {
        Err(fs::TryLockError::WouldBlock) => Err("The game is running already.".into()),
        // Some disks can't lock. Then the player has to take care.
        _ => Ok(file),
    }
}

/// It holds the player's tokens, the only proof of who owns a world.
fn write_book(folder: &Path, book: &Book) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(book)?;
    fs::create_dir_all(folder)?;
    twice::write(&folder.join(BOOK), &bytes)
}

fn read_book(folder: &Path) -> Result<Book, String> {
    let parse = |bytes: &[u8]| serde_json::from_slice(bytes).map_err(|e| e.to_string());
    Ok(twice::read(&folder.join(BOOK), u64::MAX, parse)?.unwrap_or_default())
}

/// The main menu's side of everything.
pub struct Lobby {
    folder: PathBuf,
    content: Arc<Content>,
    land: Arc<Map>,
    /// The land of the expeditions, for the worlds of our own and for every game we enter.
    round: Vec<Arc<Map>>,
    shelf: Vec<Arc<Map>>,
    screens: Screens,
    start: Start,
    /// Where we are going or are.
    world: Option<u64>,
    /// The player chose to go back to the last good moment of a damaged one.
    mending: bool,
    /// The step that the player chose to go back to.
    back: Option<u64>,
    home: Option<Home>,
    /// Where the game that was handed out notes a newer address of the world of a friend.
    found: Option<Arc<Mutex<Option<String>>>>,
    /// Being saved and stopped.
    old: Vec<Home>,
    /// On its way in.
    client: Option<Client>,
    /// The game was handed out.
    inside: bool,
    /// How the last way in ended, as `link` tells it.
    ended: Option<Value>,
    /// Held as long as we live: a second game would write over our book. The last to go.
    _only: fs::File,
}

impl Lobby {
    /// `folder` is the player's own, for the book and their worlds.
    pub fn new(folder: PathBuf, content: Arc<Content>, land: Arc<Map>) -> Result<Self, String> {
        let only = hold(&folder)?;
        crate::crash::keep_in(&folder);
        let mut start = Start { book: read_book(&folder)?, now: now(), ..Start::default() };
        // When the book was lost, a new world must not begin in the folder of an old one.
        let folders = fs::read_dir(folder.join(WORLDS)).into_iter().flatten().flatten();
        let last = folders.filter_map(|f| f.file_name().to_str()?.parse().ok()).max();
        start.book.used(last.unwrap_or(0));
        let screens = crate::real::screens("en")?;
        let mut lobby = Self {
            folder,
            content,
            land,
            round: vec![],
            shelf: vec![],
            screens,
            start,
            world: None,
            mending: false,
            back: None,
            home: None,
            found: None,
            old: vec![],
            client: None,
            inside: false,
            ended: None,
            _only: only,
        };
        lobby.start.count_the_day();
        lobby.sweep();
        if lobby.start.book.worlds.iter().any(|w| w.deleted.is_some()) {
            // A day that can't be noted is counted again.
            let _ = lobby.keep();
        }
        Ok(lobby)
    }

    /// Removes the worlds that nobody can bring back any more. One that can't be removed now stays
    /// in the book, out of sight, for the next time.
    fn sweep(&mut self) {
        let busy = |id: u64| self.home.iter().chain(&self.old).any(|h| h.world == id);
        let gone = self.start.book.worlds.iter().filter(|w| w.mine && w.deleted == Some(0) && !busy(w.id));
        let gone: Vec<u64> = gone.map(|w| w.id).collect();
        if gone.is_empty() {
            return;
        }
        // Half a folder must not come back at the next start.
        if self.keep().is_err() {
            return;
        }
        let mut removed = vec![];
        for id in gone {
            let place = self.place(id);
            // The world itself goes last: until then all of it is known.
            let mut all = ["new", "before"].map(|part| place.with_extension(part)).into_iter().chain([place]);
            match all.try_for_each(|folder| remove_folder(&folder)) {
                Ok(()) => removed.push(id),
                Err(e) => eprintln!("world {id} can't be removed yet: {e}"),
            }
        }
        if !removed.is_empty() {
            self.start.book.worlds.retain(|w| !removed.contains(&w.id));
            let _ = self.keep();
        }
    }

    /// One of the lands a new private world takes by its seed. The same packs let a friend into such a world.
    pub fn with_shelf_land(mut self, land: Arc<Map>) -> Self {
        self.shelf.push(land);
        self
    }

    /// Without this nobody can set off on an expedition.
    pub fn with_round_land(mut self, land: Arc<Map>) -> Self {
        self.round.push(land);
        self
    }

    fn keep(&self) -> Result<(), &'static str> {
        write_book(&self.folder, &self.start.book).map_err(|e| {
            eprintln!("{}: {e}", self.folder.display());
            "not_kept"
        })
    }

    fn entered(&mut self) -> Option<&mut World> {
        let id = self.world?;
        self.start.book.worlds.iter_mut().find(|w| w.id == id)
    }

    /// The folder of a world of our own.
    fn place(&self, world: u64) -> PathBuf {
        self.folder.join(WORLDS).join(world.to_string())
    }

    fn enter(&mut self, enter: &Enter) {
        self.leave();
        self.world = Some(enter.world);
        let Some(world) = self.entered().cloned() else { return };
        if world.mine {
            let (folder, mend, back) = (self.place(world.id), self.mending, self.back);
            let before = self.old.iter().position(|h| h.world == world.id).map(|n| self.old.remove(n));
            self.home = Some(Home::start(
                folder,
                self.content.clone(),
                self.land.clone(),
                (self.round.clone(), self.shelf.clone()),
                &world,
                before,
                mend,
                back,
            ));
        } else {
            let new = Invitation { address: world.address.clone(), code: world.code.clone() };
            let Invitation { address, code } = world.offered.clone().unwrap_or(new);
            self.connect(&world, &address, &code);
        }
    }

    /// Straight into our own world that was played last, or a new one. False: it can't be kept.
    pub fn first(&mut self) -> bool {
        let last = self
            .start
            .book
            .worlds
            .iter()
            .filter(|w| w.mine && w.deleted.is_none())
            .max_by_key(|w| w.played)
            .map(|w| w.id);
        if self.start.book.name.is_empty() {
            self.send(&json!({"do": "rename_player", "name": "Player"}));
        }
        let wish = match last {
            Some(world) => json!({"do": "play_world", "world": world}),
            None => json!({"do": "start_world", "name": "Home", "friends": false, "open": false}),
        };
        self.send(&wish)["ok"] == true
    }

    /// Into the world of this invitation, as when it is pasted into the menu. False: it is none.
    pub fn join(&mut self, invitation: &str) -> bool {
        if self.start.book.name.is_empty() {
            self.send(&json!({"do": "rename_player", "name": "Player"}));
        }
        self.send(&json!({"do": "join_world", "invitation": invitation}))["ok"] == true
    }

    fn connect(&mut self, world: &World, address: &str, code: &str) {
        let (content, land) = (self.content.clone(), self.land.clone());
        let name = if world.who.is_empty() { &self.start.book.name } else { &world.who };
        let made = Client::connect_with_code(content, land, address, name, ANY_TEAM, &world.token, code);
        match made {
            Ok(mut client) => {
                client.keep_blueprints_in(self.folder.join(shelf::FILE));
                client.keep_muted_in(self.folder.join("muted.txt"));
                let client = self.shelf.iter().cloned().fold(client, Client::with_shelf_land);
                self.client = Some(self.round.iter().cloned().fold(client, Client::with_round_land));
            }
            Err(why) => self.end(ended(&why)),
        }
    }

    /// Didn't get in. Which world it was stays known, for the menu to say.
    fn end(&mut self, link: Value) {
        self.client = None;
        self.go_home();
        self.ended = Some(link);
    }

    /// Our own world is saved and stops, while the menus go on.
    fn go_home(&mut self) {
        // One that was asked already why it stopped has nothing more to say.
        if let Some(mut home) = self.home.take().filter(|home| home.thread.is_some()) {
            home.stop();
            home.played = self.inside;
            self.old.push(home);
        }
    }

    /// Out of the world, or not into it after all.
    /// Close the client that `update` gave first, or it sees a broken line.
    pub fn leave(&mut self) {
        self.note_changes();
        self.client = None;
        self.found = None;
        self.go_home();
        self.world = None;
        self.inside = false;
        self.ended = None;
        self.start.now = now();
    }

    /// Lets time pass, once a picture. Gives the game once the player is in it.
    pub fn update(&mut self, microseconds: u64) -> Option<Client> {
        self.look_after_old_ones();
        let ready = self.home.as_ref().map(|home| home.ready.try_recv());
        match ready {
            Some(Ok((address, remark))) => self.at_home(&address, remark),
            // On the way in it is the reason; later `problem` tells.
            Some(Err(TryRecvError::Disconnected)) if !self.inside => {
                if let Some(why) = self.home.as_mut().and_then(Home::ended) {
                    // Going back is the player's choice. Whoever tried it already is told what is wrong.
                    let mut link = ended(&why);
                    link["mend"] = json!(
                        !self.mending
                            && self.back.is_none()
                            && worth_rescuing(&why)
                            && self.world.is_some_and(|id| ff_save::has_world(&self.place(id)))
                    );
                    self.end(link);
                }
            }
            _ => {}
        }
        let client = self.client.as_mut()?;
        client.update(microseconds);
        let (named, book_name) =
            (client.world().map(|(name, _)| (name.to_owned(), client.is_private())), self.start.book.name.clone());
        match client.state().clone() {
            State::Connecting => None,
            State::Ended(_) => {
                let link = link(client);
                self.end(link);
                None
            }
            State::Playing => {
                let now = now();
                if let Some(world) = self.entered() {
                    world.played = now;
                    world.accept();
                    if world.who.is_empty() {
                        world.who = book_name;
                    }
                    if let Some((name, private)) = named {
                        // Also of our own: what the save says counts, not what the book remembers.
                        world.private = private;
                        if !world.mine {
                            world.name = ff_screens::start::tidy(&name);
                        }
                    }
                }
                // It is played all the same.
                let _ = self.keep();
                self.inside = true;
                let client = self.client.take();
                self.found = client.as_ref().map(Client::found);
                client
            }
        }
    }

    fn look_after_old_ones(&mut self) {
        while let Some(n) = self.old.iter().position(Home::is_over) {
            let mut home = self.old.remove(n);
            self.sweep();
            let Err(why) = home.end() else { continue };
            eprintln!("world {} didn't stop in good order: {why}", home.world);
            if home.played && self.world.is_none() {
                self.ended = Some(json!({"state": "ended", "before": true, "text": why}));
            }
        }
    }

    /// Our own world listens at `ip:port#fingerprint`.
    fn at_home(&mut self, address: &str, remark: Option<&'static str>) {
        let Some((place, print)) = address.split_once('#') else { return };
        let port = place.rsplit_once(':').and_then(|(_, port)| port.parse().ok()).unwrap_or(0);
        let Some(world) = self.entered() else { return };
        world.port = port;
        let world = world.clone();
        self.connect(&world, &format!("{}:{port}#{print}", Ipv4Addr::LOCALHOST), "");
        if let Some(client) = &mut self.client {
            client.found_at(found_at(&own_addresses(), port, print));
            if let Some(home) = &mut self.home {
                client.keep(home.host.clone());
                home.ways = Some(Ways::keep(home.host.clone(), port));
            }
            if let Some(word) = remark {
                client.remark(word);
            }
        }
    }

    /// What the player has changed during the game, and where a friend's world has moved to, goes
    /// into the book.
    fn note_changes(&mut self) {
        let open = self.home.as_ref().map(|home| home.host.open());
        let found = self.found.as_ref().and_then(|f| f.lock().unwrap_or_else(PoisonError::into_inner).take());
        let Some(world) = self.entered() else { return };
        let before = world.clone();
        match open {
            Some(Open { friends, far }) => (world.friends, world.far) = (friends, far),
            None => world.found_at(found.as_deref().unwrap_or_default()),
        }
        if *world != before {
            // It is tried again with the next change, and when the next world is entered.
            let _ = self.keep();
        }
    }

    /// During the game, often: why our own world stopped, if it did. Says so once.
    pub fn problem(&mut self) -> Option<String> {
        self.note_changes();
        self.home.as_mut().filter(|_| self.inside)?.ended().inspect(|_| self.home = None)
    }

    /// Where a world of our own can go back to. Not to where it is. One of less than a minute ago counts, too: the
    /// server saves just before a lot is taken down.
    fn older(&self, world: u64) -> Vec<Older> {
        let moments = ff_save::moments(&self.place(world));
        let newest = moments.first().map_or(0, |m| m.step);
        let days = |m: &ff_save::Moment| m.written.elapsed().map_or(0, |d| d.as_secs() / 86_400);
        let minutes = |step| (newest - step) / (60 * ff_base::STEPS_PER_SECOND);
        let all = moments.iter().skip(1).map(|m| Older { step: m.step, minutes: minutes(m.step), days: days(m) });
        all.collect()
    }

    /// Minutes since a world of our own was saved last. Nothing for one that isn't here.
    fn saved(&self, world: u64) -> Option<u64> {
        let moments = ff_save::moments(&self.place(world));
        moments.first().map(|m| m.written.elapsed().map_or(0, |d| d.as_secs() / 60))
    }

    fn link(&self) -> Value {
        let mut link = match (&self.client, &self.ended) {
            (Some(client), _) => link(client),
            (None, Some(ended)) => ended.clone(),
            // Our own world is still being opened: not one step of the way in is done.
            _ if self.home.is_some() => json!({"state": "connecting", "step": 0}),
            _ => return json!(self.start.link),
        };
        let world = self.start.book.worlds.iter().find(|w| Some(w.id) == self.world);
        link["friend"] = json!(world.is_some_and(|w| !w.mine));
        link["world"] = json!(self.world);
        link["name"] = json!(world.map_or("", |w| w.name.as_str()));
        link
    }
}

impl Door for Lobby {
    fn ask(&self, question: &Value) -> Value {
        if question["ask"] == "link" {
            return self.link();
        }
        if question["ask"] == "errors" {
            return json!(crate::crash::report());
        }
        if question["ask"] == "older" {
            return json!(question["world"].as_u64().map_or(vec![], |world| self.older(world)));
        }
        if question["ask"] == "saved" {
            return json!({"minutes": question["world"].as_u64().and_then(|world| self.saved(world))});
        }
        self.start.ask(question).unwrap_or_else(|| self.screens.ask(question))
    }

    fn send(&mut self, wish: &Value) -> Value {
        if wish["do"] == "stop_joining" {
            self.leave();
            return json!({"ok": true});
        }
        self.start.now = now();
        let before = self.start.book.clone();
        let done = self.start.send(wish, &mut secret).unwrap_or(Err("not_possible_here"));
        let done = done.and_then(|enter| {
            // A world that isn't in the book would be lost, and so would who we are in it.
            // What can't be kept has not happened.
            self.keep().inspect_err(|_| self.start.book = before)?;
            if let Some(enter) = enter {
                self.mending = wish["mend"] == true;
                self.back = wish["back_to"].as_u64();
                self.enter(&enter);
            } else if wish["do"] == "delete_world" {
                self.sweep();
            }
            Ok(())
        });
        done.map_or_else(|why| json!({"refused": why}), |()| json!({"ok": true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It would need a copy of the world, on the same disk.
    #[test]
    fn a_full_disk_is_no_damage() {
        let error = std::io::ErrorKind::StorageFull.into();
        let full = ff_save::Error::File { doing: "writing", name: "epoch".into(), error };
        assert_eq!(full.to_string(), "the disk is full: writing epoch");
        assert!(!worth_rescuing(&full.to_string()) && worth_rescuing("0000000007.log: damaged"));
    }

    #[test]
    fn an_invitation_names_home_and_private_networks_and_nothing_public() {
        let ip = |text: &str| text.parse::<Ipv4Addr>().unwrap();
        assert!(["192.168.1.5", "10.0.0.2", "172.20.1.1", "100.101.2.3", "25.1.2.3"].iter().all(|a| is_private(ip(a))));
        assert!(!["8.8.8.8", "100.200.0.1", "169.254.1.1"].iter().any(|a| is_private(ip(a))));
        let home = ip("192.168.1.5");
        let all = in_order(home, vec![home, ip("10.8.0.2"), ip("100.101.2.3")]);
        assert_eq!(all, [home, ip("100.101.2.3"), ip("10.8.0.2")]);
        assert_eq!(found_at(&all[..2], 4020, "ab"), "192.168.1.5:4020,100.101.2.3:4020#ab");
        let at = |text: &str| IpAddr::V4(ip(text));
        assert!(only_inside("VMware Network Adapter VMnet8", at("192.168.80.1")));
        assert!(only_inside("Ethernet 2", at("192.168.56.1")) && !only_inside("ZeroTier One", at("192.168.192.10")));
        // Without a way out of the house, a private network is still better than only ourselves.
        assert_eq!(in_order(Ipv4Addr::LOCALHOST, vec![home]), [home]);
        assert_eq!(in_order(Ipv4Addr::LOCALHOST, vec![]), [Ipv4Addr::LOCALHOST]);
    }
}
