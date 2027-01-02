//! What the owner of a world on their own computer may do while it runs. The program that holds the
//! server asks for it, never anybody over the network: there is no message for any of it.

use crate::game::{Entry, Game};
use crate::invite::Rights;
use crate::server::{say, Client, Server};
use ff_base::STEPS_PER_SECOND;
use ff_net::ConnectionId;
use ff_protocol::{End, JoinCode, ServerMessage};
use ff_save::State;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// The goodbye must be out before the server stops to listen outside.
const GOODBYE_STEPS: u64 = STEPS_PER_SECOND;
const SHUT: &str = "The owner has closed this world to friends.";
const SENT_OUT: &str = "The owner has sent you out of this world.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Whether others than the owner may be here. It holds at once.
    LetFriendsIn(bool),
    /// Each `host:port` where friends find this server now, for their invitations.
    FoundAt(Vec<String>),
    /// This player goes and needs the code of their team to come back, which is a new one from now on.
    /// Whoever then comes under the name with the new code is them again, with all that is theirs: so it
    /// also lets somebody back in who has a new computer.
    SendOut(String),
    /// A private home only: a new invitation for one person, by the name they will play under, good for so many hours.
    Invite { name: String, rights: Rights, hours: u32 },
    /// Takes back the invitation for this name.
    Revoke(String),
    /// What this player of a private home may do from now on.
    SetRights { name: String, rights: Rights },
}

/// An invitation that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invited {
    pub name: String,
    pub code: JoinCode,
    pub rights: Rights,
    pub hours_left: u32,
}

/// Somebody who has played here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub team: u16,
    pub online: bool,
    pub owner: bool,
    /// Sent out: the code of their team lets them back in, which can be another team than the owner's.
    pub back_with: Option<JoinCode>,
    /// What they may do in a private home. All of it in every other world.
    pub rights: Rights,
    /// Sent out of a private home: only an invitation lets them back.
    pub out: bool,
}

#[derive(Default)]
struct Desk {
    wishes: Vec<Wish>,
    people: Vec<Person>,
    invited: Vec<Invited>,
    /// The port could not be opened to others.
    failed: bool,
    /// The last save failed.
    unsaved: bool,
}

/// Both ends are the same. The game holds one, the server another.
#[derive(Clone, Default)]
pub struct Owner(Arc<Mutex<Desk>>);

impl Owner {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn wish(&self, wish: Wish) {
        self.desk().wishes.push(wish);
    }

    /// In the order of their names, as of a moment ago.
    pub fn people(&self) -> Vec<Person> {
        self.desk().people.clone()
    }

    /// Of a private home, in the order of their names, without those that have ended.
    pub fn invited(&self) -> Vec<Invited> {
        self.desk().invited.clone()
    }

    /// Letting friends in didn't work. Says so once.
    pub fn failed(&self) -> bool {
        std::mem::take(&mut self.desk().failed)
    }

    /// The world can't be saved; what is played is still noted in the log. Says so once, and
    /// again after the time of a save for as long as it lasts.
    pub fn unsaved(&self) -> bool {
        std::mem::take(&mut self.desk().unsaved)
    }
}

impl Server {
    /// Once a tick of the home world, after it.
    pub(crate) fn serve_owner(&mut self) -> Result<(), String> {
        let Some(owner) = self.options.desk.clone() else { return Ok(()) };
        let wishes = std::mem::take(&mut owner.desk().wishes);
        let changed = !wishes.is_empty();
        for wish in wishes {
            match wish {
                Wish::LetFriendsIn(yes) => self.let_friends_in(yes, &owner)?,
                Wish::FoundAt(places) if places != self.places => {
                    self.places = places;
                    self.way += 1;
                }
                Wish::FoundAt(_) => {}
                Wish::SendOut(name) => self.send_out(&name)?,
                Wish::Invite { name, rights, hours } => self.invite(name, rights, hours)?,
                Wish::Revoke(name) => {
                    let _ = self.home.carry_out(&Entry::Revoke { name })?;
                }
                Wish::SetRights { name, rights } => {
                    if !self.is_owner(&name) {
                        let _ = self.home.carry_out(&Entry::Rights { name, rights: rights.0 })?;
                    }
                }
            }
        }
        let step = self.home.game.step();
        match self.home.unsaved {
            None => owner.desk().unsaved = false,
            // Not at every try: with a long log there is one every second.
            Some(since) if step.saturating_sub(since).is_multiple_of(self.options.save_every_steps) => {
                owner.desk().unsaved = true;
            }
            Some(_) => {}
        }
        if self.leaves_at.is_some_and(|at| step >= at) {
            self.leaves_at = None;
            if let Err(e) = self.listener.move_to(Ipv4Addr::LOCALHOST.into()) {
                // Nobody but the owner comes in all the same.
                say(&format!("the port stays open: {e}"));
            }
        }
        if changed || step.is_multiple_of(STEPS_PER_SECOND) {
            let (people, invited) = (self.people(), self.invited());
            let mut desk = owner.desk();
            (desk.people, desk.invited) = (people, invited);
        }
        Ok(())
    }

    fn people(&self) -> Vec<Person> {
        let game = &self.home.game;
        let online = |name: &str| self.clients.values().any(|c| c.name() == Some(name));
        let all = game.people().filter_map(|(name, p)| {
            let team = game.world.players().get(p.player)?.team.0;
            let private = game.is_private();
            let out = !game.has_key(name);
            let back_with = Game::code(game, ff_api::TeamId(team)).cloned().filter(|_| out && !private);
            let owner = Some(p.token) == self.options.owner;
            let rights = game.rights_of(name);
            Some(Person { name: name.into(), team, online: online(name), owner, back_with, rights, out })
        });
        all.collect()
    }

    fn invited(&self) -> Vec<Invited> {
        let now = now();
        let waiting = self.home.game.invites().filter(|(_, i)| now < i.until);
        let all = waiting.map(|(name, i)| Invited {
            name: name.clone(),
            code: i.code.clone(),
            rights: Rights(i.rights),
            hours_left: u32::try_from((i.until - now).div_ceil(3600)).unwrap_or(u32::MAX),
        });
        all.collect()
    }

    fn invite(&mut self, name: String, rights: Rights, hours: u32) -> Result<(), String> {
        let code = JoinCode::from_random(crate::files::random());
        let until = now().saturating_add(u64::from(hours) * 3600);
        let _ = self.home.carry_out(&Entry::Invite { name, code, rights: rights.0, until })?;
        Ok(())
    }

    fn let_friends_in(&mut self, yes: bool, owner: &Owner) -> Result<(), String> {
        if yes == !self.shut {
            return Ok(());
        }
        if yes {
            self.leaves_at = None;
            if let Err(e) = self.listener.move_to(IpAddr::V4(Ipv4Addr::UNSPECIFIED)) {
                say(&format!("nobody else can come in: {e}"));
                owner.desk().failed = true;
                return Ok(());
            }
            self.shut = false;
            return Ok(());
        }
        self.shut = true;
        self.leaves_at = Some(self.home.game.step() + GOODBYE_STEPS);
        let ours = |c: &Client| c.name().is_some_and(|name| self.is_owner(name));
        let others: Vec<ConnectionId> = self.clients.iter().filter(|(_, c)| !ours(c)).map(|(id, _)| *id).collect();
        for id in others {
            if matches!(self.clients.get(&id), Some(Client::New { .. })) {
                // It waits for a `Reply` and would take a goodbye for a fault. It tries again and hears it then.
                self.listener.disconnect(id);
                self.clients.remove(&id);
            } else {
                self.shut_out(id)?;
            }
        }
        Ok(())
    }

    /// Not a place for others at the moment.
    pub(crate) fn shut_out(&mut self, id: ConnectionId) -> Result<(), String> {
        self.leave(id)?;
        self.part(id, SHUT, true, End::Closed {});
        Ok(())
    }

    pub(crate) fn is_owner(&self, name: &str) -> bool {
        self.home.game.person(name).is_some_and(|p| Some(p.token) == self.options.owner)
    }

    fn send_out(&mut self, name: &str) -> Result<(), String> {
        if self.home.game.person(name).is_none() || self.is_owner(name) {
            return Ok(());
        }
        let theirs: Vec<ConnectionId> =
            self.clients.iter().filter(|(_, c)| c.name() == Some(name)).map(|(id, _)| *id).collect();
        for id in theirs {
            self.throw_out(id, SENT_OUT)?;
        }
        self.home.save_point(self.opening.content)?;
        let entry = Entry::Vacate { name: name.into(), code: JoinCode::from_random(crate::files::random()) };
        let _ = self.home.carry_out(&entry)?;
        // A trip that is under way goes on for whoever comes back.
        for place in self.rounds.places.values_mut().filter(|p| p.game.person(name).is_some()) {
            let _ = place.carry_out(&entry)?;
        }
        self.way += 1;
        Ok(())
    }

    /// Tells everybody the new way in who hasn't heard of it.
    pub(crate) fn tell_way_in(&mut self) {
        let way = self.way;
        let mut new = vec![];
        for (id, c) in &mut self.clients {
            if let Client::Playing(guest) = c {
                if guest.way_told != way && !crate::game::is_visitor(&guest.name) {
                    guest.way_told = way;
                    new.push((*id, guest.team));
                }
            }
        }
        // The code may be a tick old, and what is flushed by now is from before it.
        let step = self.home.game.step() + 1;
        for (id, team) in new {
            let code = Game::code(&self.home.game, team).cloned().unwrap_or_default();
            self.tell(id, &ServerMessage::WayIn { code, places: self.places.clone() }, Some((None, step)));
        }
    }
}

/// Seconds since 1970, by which invitations end.
pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
