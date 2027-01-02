//! The world of our own while it runs: who may come in, and where friends find it. The menus of the
//! running game reach it through the client, the lobby keeps what was chosen.

use crate::lobby::{is_private_link, own_addresses};
use crate::router::{is_shared, Asked, Hole, Routers};
use ff_server::{Owner, Rights, Wish};
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// So often we look whether this computer has got other addresses: a cable, another network, a VPN.
const LOOK_AGAIN: Duration = Duration::from_secs(10);
/// Well before the router forgets it.
const RENEW: Duration = Duration::from_secs(20 * 60);
/// After a no.
const ASK_AGAIN: Duration = Duration::from_secs(5 * 60);
/// The end of the game waits so long for a slow router. The thread finishes on its own after that, which is why
/// the engine keeps the library loaded.
const LAST_WAIT: Duration = Duration::from_secs(3);

/// Who may come in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Open {
    pub friends: bool,
    /// From other houses, too: the router is asked to let them in.
    pub far: bool,
}

/// What became of asking the router, by the words of `friends.door.*` in the menus.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Door {
    #[default]
    Asking,
    Open,
    Shared,
    No,
}

#[derive(Default)]
struct State {
    open: Open,
    door: Door,
    /// Wakes the thread that looks after the ways in. Gone when the world ends.
    wake: Option<Sender<()>>,
}

pub struct Host {
    pub owner: Owner,
    state: Mutex<State>,
}

impl Host {
    pub fn new(open: Open) -> Arc<Self> {
        Arc::new(Self { owner: Owner::default(), state: Mutex::new(State { open, ..State::default() }) })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn open(&self) -> Open {
        self.state().open
    }

    pub fn let_in(&self, open: Open) {
        self.owner.wish(Wish::LetFriendsIn(open.friends));
        let mut state = self.state();
        if state.open != open {
            (state.open, state.door) = (open, Door::Asking);
        }
        if let Some(wake) = &state.wake {
            let _ = wake.send(());
        }
    }

    /// What the player must know about their own world, by the words of `refused.*`. Once each:
    /// friends can't come in although the player wished it, or the world can't be saved.
    pub fn trouble(&self) -> Option<&'static str> {
        if self.owner.failed() {
            self.state().open.friends = false;
            return Some("port_taken");
        }
        self.owner.unsaved().then_some("not_saved")
    }

    /// For the page about friends.
    pub fn about(&self) -> Value {
        let state = self.state();
        let door = match state.door {
            _ if !(state.open.friends && state.open.far) => "",
            Door::Asking => "asking",
            Door::Open => "open",
            Door::Shared => "shared",
            Door::No => "no",
        };
        let people = self.owner.people().into_iter();
        let people = people.map(|p| {
            let rights = rights(p.rights);
            let code = p.back_with.map(|c| c.text().to_owned());
            json!({"name": p.name, "team": p.team, "online": p.online, "me": p.owner, "code": code, "out": p.out, "rights": rights})
        });
        let invited = self.owner.invited().into_iter().map(
            |i| json!({"name": i.name, "code": i.code.text(), "rights": rights(i.rights), "hours_left": i.hours_left}),
        );
        json!({
            "friends": state.open.friends, "far": state.open.far, "door": door, "people": people.collect::<Vec<_>>(),
            "invited": invited.collect::<Vec<_>>(),
        })
    }
}

fn rights(rights: Rights) -> Value {
    json!({
        "guest": !rights.is_member(), "store": rights.may_store(),
        "dismantle": rights.may_dismantle(), "trade": rights.may_trade(),
    })
}

/// One world at a time deals with the router.
static ASKING: Mutex<()> = Mutex::new(());

/// The thread that keeps the ways in to one running world.
pub struct Ways {
    host: Arc<Host>,
    thread: Option<JoinHandle<()>>,
}

impl Ways {
    /// `port`: where the world listens.
    pub fn keep(host: Arc<Host>, port: u16) -> Self {
        let (wake, woken) = channel();
        host.state().wake = Some(wake);
        ff_client_core::tunnel::host(port);
        ff_client_core::tunnel::welcome(host.open().friends);
        let theirs = host.clone();
        let work = move || look_after(&theirs, port, &woken);
        let thread = std::thread::Builder::new().name("ways in".into()).spawn(work).ok();
        Self { host, thread }
    }

    /// The world is ending: the router is told, without waiting for it.
    pub fn end(&self) {
        self.host.state().wake = None;
    }

    pub fn is_over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Ways {
    fn drop(&mut self) {
        self.end();
        let start = Instant::now();
        while !self.is_over() && start.elapsed() < LAST_WAIT {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn look_after(host: &Host, port: u16, woken: &Receiver<()>) {
    // The hole, the addresses it was made for, and when to ask again.
    let mut hole: Option<Hole> = None;
    // Of a world before this one the thread may still be closing its way in, which can be the same.
    let mut alone = None;
    let (mut asked_from, mut again): (Vec<Ipv4Addr>, Option<Instant>) = (vec![], None);
    loop {
        let open = host.open();
        let here = if open.friends { own_addresses() } else { vec![] };
        if open.friends && open.far {
            let homes: Vec<Ipv4Addr> =
                here.iter().copied().filter(|ip| !ip.is_loopback() && !is_private_link(*ip)).collect();
            if homes != asked_from || again.is_none_or(|at| Instant::now() >= at) {
                alone.get_or_insert_with(|| ASKING.lock().unwrap_or_else(PoisonError::into_inner));
                if homes != asked_from {
                    // Another network: what was opened for the old address leads nowhere.
                    if let Some(old) = hole.take() {
                        old.close();
                    }
                }
                let (door, wait) = match Routers::near(&homes).open(port) {
                    // This computer itself is on the internet.
                    Asked::No if homes.iter().any(|ip| !is_shared(*ip)) => {
                        if let Some(old) = hole.take() {
                            old.close();
                        }
                        (Door::Open, RENEW)
                    }
                    Asked::Open(new) => {
                        if let Some(old) = hole.take().filter(|old| !new.is_same_way(old)) {
                            old.close();
                        }
                        hole = Some(new);
                        (Door::Open, RENEW)
                    }
                    // One lost answer: what the router promised still holds.
                    Asked::No if hole.as_ref().is_some_and(Hole::holds) => (Door::Open, ASK_AGAIN),
                    no => {
                        if let Some(old) = hole.take() {
                            old.close();
                        }
                        (if matches!(no, Asked::Shared) { Door::Shared } else { Door::No }, ASK_AGAIN)
                    }
                };
                (asked_from, again) = (homes, Some(Instant::now() + wait));
                let mut state = host.state();
                // The player may have thought better of it meanwhile.
                if state.open == open {
                    state.door = door;
                }
            }
        } else if let Some(hole) = hole.take() {
            again = None;
            hole.close();
        } else {
            again = None;
            alone = None;
        }
        let near = here.iter().map(|ip| format!("{ip}:{port}"));
        let mut places: Vec<String> =
            near.chain(hole.as_ref().map(|h| h.outside.to_string())).chain(ff_client_core::tunnel::place()).collect();
        places.dedup();
        host.owner.wish(Wish::FoundAt(places));
        ff_client_core::tunnel::welcome(open.friends);
        match woken.recv_timeout(LOOK_AGAIN) {
            Err(RecvTimeoutError::Disconnected) => break,
            _ => while woken.try_recv().is_ok() {},
        }
    }
    if let Some(hole) = hole {
        hole.close();
    }
}
