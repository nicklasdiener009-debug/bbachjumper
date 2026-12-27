//! `Stage` over `ff_net::clockwork`.

use crate::common::*;
use ff_net::clockwork::{self, Relay};
use ff_net::relay::PERFECT;
use std::net::SocketAddr;

#[derive(Default)]
struct Near(Vec<Relay>);

impl Lines for Near {
    fn open(&mut self, server: SocketAddr) -> SocketAddr {
        let line = Relay::start(server, PERFECT, self.0.len() as u64);
        let address = line.address;
        self.0.push(line);
        address
    }

    fn pass(&mut self, microseconds: u64) {
        clockwork::pass(microseconds);
    }
}

#[allow(dead_code)] // each test program uses only a part
impl Stage {
    /// Every player and every bad line has to come from `clockwork`.
    pub fn clocked(name: &str) -> Self {
        Self::new(name, REAL).on_the_clock()
    }

    /// Before the first player joins.
    pub fn on_the_clock(mut self) -> Self {
        self.near = Some(Box::new(Near::default()));
        self
    }
    /// The time of day goes on with the steps too, before the first of them. With the real one the world is told the
    /// next full hour again whenever the machine is faster or slower than the game, and passes it on to the players.
    /// That puts other packets on a bad line, so others are lost, and the run depends on how busy the machine is.
    pub fn with_its_own_day(self) -> Self {
        CLOCKED.set(Some(CLOCKED_FROM));
        self
    }
}
