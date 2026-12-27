//! Friends through a store's network (Steam). The store carries datagrams between two computers by
//! the players' numbers, and finds a way also between houses that no router lets through. The game
//! speaks UDP. Between the two stands this: a socket of this computer for each friend.
//!
//! The engine has the store's library. It tells what `arrived` from a friend and sends on what `take`
//! gives, often, and knows nothing else. Nothing here reads what is carried: it is encrypted between
//! the game and the server, as on any line.
//!
//! A world found this way is written `steam-<number>:1` among its places.

use std::collections::{BTreeMap, VecDeque};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Mutex, MutexGuard, PoisonError};

const PREFIX: &str = "steam-";
/// More friends than any world takes.
const MOST_FRIENDS: usize = 32;
/// The network library sends no datagram as large.
const LARGEST: usize = 2048;
/// What waits for the engine. A line loses datagrams anyway, so more are dropped.
const MOST_WAITING: usize = 1024;

struct Way {
    socket: UdpSocket,
    /// Where our game speaks from, when we joined them. `None` for a friend who joined us.
    game: Option<SocketAddr>,
    joined_by_us: bool,
}

#[derive(Default)]
struct Tunnel {
    /// Our own number. 0: there is no store.
    me: u64,
    /// Where our own world listens, or listened.
    server: Option<u16>,
    /// New friends may knock at it.
    welcome: bool,
    ways: BTreeMap<u64, Way>,
    waiting: VecDeque<(u64, Vec<u8>)>,
}

static TUNNEL: Mutex<Tunnel> =
    Mutex::new(Tunnel { me: 0, server: None, welcome: false, ways: BTreeMap::new(), waiting: VecDeque::new() });

fn tunnel() -> MutexGuard<'static, Tunnel> {
    TUNNEL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The store is there, and we are `me` in it. 0: it is gone.
pub fn open(me: u64) {
    *tunnel() = Tunnel { me, ..Tunnel::default() };
}

/// How friends find the world of this computer through the store.
pub fn place() -> Option<String> {
    let me = tunnel().me;
    (me != 0).then(|| format!("{PREFIX}{me}:1"))
}

/// Our own world listens at this port now. Every way of before is forgotten: whoever we had joined
/// may now join us, and friends of another world of ours don't belong to this one.
pub fn host(port: u16) {
    let mut tunnel = tunnel();
    (tunnel.server, tunnel.welcome) = (Some(port), false);
    tunnel.ways.clear();
}

/// Whether friends may come to our world. Those who are there keep their way, so that they are told
/// when they have to go, or when the world closes.
pub fn welcome(open: bool) {
    tunnel().welcome = open;
}

/// The number in `steam-<number>`, the host of a place.
pub(crate) fn friend_of(host: &str) -> Option<u64> {
    host.strip_prefix(PREFIX)?.parse().ok().filter(|n| *n != 0)
}

fn socket(from: Ipv4Addr) -> Option<UdpSocket> {
    let socket = UdpSocket::bind((from, 0)).or_else(|_| UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))).ok()?;
    socket.set_nonblocking(true).ok()?;
    Some(socket)
}

/// Where the game sends what is meant for this friend. `None` without a store.
pub(crate) fn near(friend: u64) -> Option<SocketAddr> {
    let mut tunnel = tunnel();
    if tunnel.me == 0 || friend == tunnel.me {
        return None;
    }
    if !tunnel.ways.get(&friend).is_some_and(|w| w.joined_by_us) {
        if tunnel.ways.len() >= MOST_FRIENDS {
            tunnel.ways.clear();
        }
        let way = Way { socket: socket(Ipv4Addr::LOCALHOST)?, game: None, joined_by_us: true };
        tunnel.ways.insert(friend, way);
    }
    tunnel.ways.get(&friend)?.socket.local_addr().ok()
}

/// A datagram came from this friend.
pub fn arrived(friend: u64, bytes: &[u8]) {
    let mut tunnel = tunnel();
    if tunnel.me == 0 || friend == 0 || bytes.len() > LARGEST {
        return;
    }
    // What the game sent before this answer tells where the answer goes.
    tunnel.read();
    if !tunnel.ways.contains_key(&friend) {
        // Somebody new knocks at our own world.
        let room = tunnel.welcome && tunnel.ways.len() < MOST_FRIENDS;
        let Some(port) = tunnel.server.filter(|_| room) else { return };
        // The server counts connections by address, so each friend speaks from their own, where
        // the system has more than one address for itself (macOS has one).
        let [a, b] = u16::try_from(tunnel.ways.len() + 1).unwrap_or(1).to_be_bytes();
        let Some(socket) = socket(Ipv4Addr::new(127, 83, a, b)) else { return };
        if socket.connect((Ipv4Addr::LOCALHOST, port)).is_err() {
            return;
        }
        tunnel.ways.insert(friend, Way { socket, game: None, joined_by_us: false });
    }
    let Some(way) = tunnel.ways.get(&friend) else { return };
    // Lost like any other datagram when it can't be handed on.
    let _ = match way.game {
        Some(game) => way.socket.send_to(bytes, game),
        None if !way.joined_by_us => way.socket.send(bytes),
        None => return,
    };
}

/// The next datagram to send through the store: copied to `into`, and for whom. `None`: none waits.
pub fn take(into: &mut [u8]) -> Option<(u64, usize)> {
    let mut tunnel = tunnel();
    if tunnel.waiting.is_empty() {
        tunnel.read();
    }
    loop {
        let (friend, bytes) = tunnel.waiting.pop_front()?;
        if let Some(room) = into.get_mut(..bytes.len()) {
            room.copy_from_slice(&bytes);
            return Some((friend, bytes.len()));
        }
    }
}

impl Tunnel {
    fn read(&mut self) {
        let mut buffer = [0; LARGEST];
        for (friend, way) in &mut self.ways {
            // An error may stand between datagrams: Windows tells here that nobody listened.
            let mut errors = 0;
            while errors < 4 && self.waiting.len() < MOST_WAITING {
                match way.socket.recv_from(&mut buffer) {
                    Ok((n, from)) => {
                        if way.joined_by_us {
                            // A game that comes back speaks from another socket.
                            way.game = Some(from);
                        }
                        self.waiting.push_back((*friend, buffer[..n].to_vec()));
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => errors += 1,
                }
            }
        }
    }
}
