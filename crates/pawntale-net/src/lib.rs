// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Discovery, invitations, game and chat over iroh. This crate knows nothing about graphics.
//!
//! The app talks to [`Net`], which works in its own thread and never makes the app wait:
//! commands go in with [`Net::send`], events come out with [`Net::poll`].
mod host;
mod invitation;
mod line;
mod message;
mod neighbourhood;
mod table;
#[cfg(test)]
mod tests;

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use pawntale_core::{
    Ending, Start, TimeControl,
    shakmaty::{Color, Move},
};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

pub use invitation::{BadInvitation, Invitation, parse_invitation};
/// Who a player is: the public half of their key. It can be saved, compared and shown.
pub use iroh::EndpointId as PeerId;
pub use table::LONGEST_SCENE;

/// Who plays at this computer. To change it, drop the [`Net`] and start a new one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    /// Only phrases and emoji in the chat, and on the internet always through a relay.
    pub child: bool,
    /// Play through a relay on the internet, so that the other player cannot see the address of this computer.
    pub hide_address: bool,
}

/// What the inviting player proposes. A rematch keeps it, with the colours swapped.
#[derive(Clone, Debug, PartialEq)]
pub struct Terms {
    /// None means no time limit.
    pub control: Option<TimeControl>,
    /// The colour of the player who invites. If it should be random, the app throws the coin.
    pub inviter: Color,
    pub start: Start,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Say {
    Text(String),
    /// The number of a ready-made phrase. Everybody sees it in their own language.
    Phrase(u8),
    Emoji(u8),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Be visible on the local network and look for others there. Switching it off during a game with a neighbour
    /// takes effect after that game.
    Nearby(bool),
    /// Let remembered players call over the internet.
    Reachable(bool),
    /// The remembered players. They may call over the internet without an invitation.
    Known(Vec<PeerId>),
    /// Ask these remembered players again and again whether they are there. [`Event::Friend`] brings the answers.
    Watch(Vec<PeerId>),
    /// Never hear from this player again. Ends a game with them.
    Block(PeerId),
    Unblock(PeerId),

    /// Make an invitation for the internet. [`Event::Invitation`] brings it. It works once.
    Invite(Terms),
    Join(Invitation),
    /// Invite a player nearby or a remembered one.
    Call {
        peer: PeerId,
        terms: Terms,
    },
    /// Take back an invitation or stop calling.
    Cancel,
    /// The answers to [`Event::Invited`].
    Accept,
    Decline,

    Move {
        mv: Move,
        thought: Duration,
        left: Option<Duration>,
    },
    /// On the own turn it goes out together with the next move. If the app shows an offer from the other player, it
    /// sends `AnswerDraw(true)` instead, because that offer may be gone already.
    OfferDraw,
    AnswerDraw(bool),
    ClaimDraw,
    Resign,
    TimeIsUp,
    /// The other player's time is up, but their program does not say so. Works after [`Event::TheirTimeIsUp`].
    ClaimTime,
    AskTakeBack,
    AnswerTakeBack(bool),
    AskRematch,
    AnswerRematch(bool),

    Say(Say),
    /// Do not report anything the other player says.
    Mute(bool),
    /// End the meeting. Leaving a running game loses it.
    Leave,

    /// As if somebody pulled out the cable (false) and put it back (true).
    #[cfg(test)]
    Cable(bool),
}

/// Somebody on the local network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbour {
    pub peer: PeerId,
    pub name: String,
    pub busy: bool,
}

/// What we know about a remembered player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Not there, or they do not remember us.
    Away,
    Here,
    Playing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opponent {
    pub peer: PeerId,
    pub name: String,
    /// They play with a child profile, so there is no free text in the chat.
    pub child: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Draw,
    TakeBack,
    Rematch,
}

/// Events tell the truth in the order they come. If both players act at the same moment, the app may have shown
/// something else for a moment, and has to follow: see [`Event::Moved`], [`Event::Corrected`] and [`Event::Ended`].
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Everybody on the local network, whenever something changes there.
    Nearby(Vec<Neighbour>),
    /// This computer has no local network.
    NoNearby,
    /// Whether one of the players from [`Command::Watch`] is there. Comes again and again, also without a change.
    Friend(PeerId, Presence),

    /// The invitation is ready. Its text comes from `to_string()`.
    Invitation(Invitation),
    /// The other computer has answered and asks its player.
    Ringing(Opponent),
    /// Somebody wants to play, or a joined invitation says what it is for. `me` is the colour offered to us.
    Invited {
        by: Opponent,
        terms: Terms,
        me: Color,
    },
    /// Nothing came of inviting, joining, calling or being invited.
    NoGame(NoGame),

    /// A game begins. `number` is 1 for the first one and goes up with each rematch.
    Started {
        with: Opponent,
        me: Color,
        terms: Terms,
        number: u32,
    },
    /// The other player moved. Can also come when the game is already over here, because the move was on its way.
    /// Then it still belongs to the game.
    /// `doubtful` means that the time they measured does not fit what we saw.
    Moved {
        mv: Move,
        thought: Duration,
        left: Option<Duration>,
        doubtful: bool,
    },
    /// `count` half-moves went away and the game goes on after its first `len`, also if it was over. No question is
    /// open any more. This comes on both sides, so the app does nothing before.
    TakenBack {
        count: usize,
        len: usize,
    },
    /// Our last command came too late and did not count, for example a move after a takeback. The game has only
    /// `len` half-moves and goes on. If it is over, [`Event::Ended`] follows. Open questions stay open.
    Corrected {
        len: usize,
    },
    /// The game is over. This replaces any ending that the app has.
    Ended(Ending),

    /// The other player asks. If our own draw offer is open too, [`Event::Ended`] brings the agreement, so the app
    /// can forget this one.
    Asked(Question),
    /// The other player's question needs no answer any more.
    Lapsed(Question),
    /// Our question got a "no", or a move instead of an answer.
    Declined(Question),
    /// The other player's time has been up for a while. [`Command::ClaimTime`] wins the game.
    TheirTimeIsUp,

    Said(Say),
    NotSent(Say, NotSent),

    /// The connection is lost. The game stays and we keep trying.
    Interrupted,
    Resumed,
    /// The meeting is over.
    Parted(Parting),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoGame {
    /// One of the two is already playing.
    Busy,
    Declined,
    /// The other computer cannot be reached, or nobody answered there.
    NoAnswer,
    /// The one who invited us does not wait any more.
    Withdrawn,
    /// The invitation was used already or taken back, or the other player does not remember us.
    NotInvited,
    /// This computer has no connection to the internet.
    NoInternet,
    /// The other player needs another version of the game.
    OtherVersion,
    /// The start position or the time control cannot be played.
    BadTerms,
    /// This is our own invitation.
    Yourself,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSent {
    /// One of the two has a child profile.
    OnlyPhrases,
    TooFast,
    NoConnection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parting {
    /// The other player left.
    Left,
    /// The other program does not know the interrupted game any more.
    Gone,
    /// The two programs do not agree about the game, for example after a move that the rules do not allow.
    Mismatch,
}

/// A new key for a player. Keep it secret: whoever has it is this player.
pub fn new_key() -> [u8; 32] {
    iroh::SecretKey::generate().to_bytes()
}

/// A command with the number of events that the app had seen by then.
type Order = (Command, u64);

/// The events that wait for the app, and how to wake it up.
struct Outbox {
    events: Arc<Mutex<Vec<Event>>>,
    wake: Box<dyn Fn() + Send>,
    count: u64,
    /// The number of the last event that put another position on the board.
    turning_point: u64,
}

impl Outbox {
    fn put(&mut self, events: &mut Vec<Event>) {
        for e in &*events {
            self.count += 1;
            if matches!(e, Event::Started { .. } | Event::TakenBack { .. }) {
                self.turning_point = self.count;
            }
        }
        if !events.is_empty() {
            self.events.lock().unwrap_or_else(PoisonError::into_inner).append(events);
            (self.wake)();
        }
    }
}

/// The network. Dropping it says goodbye to the other player and closes everything within about two seconds,
/// normally much faster.
pub struct Net {
    id: PeerId,
    orders: Option<mpsc::UnboundedSender<Order>>,
    events: Arc<Mutex<Vec<Event>>>,
    /// How many events the app has seen.
    seen: AtomicU64,
    thread: Option<JoinHandle<()>>,
}

impl Net {
    /// `wake` is called in the network's thread whenever there is something to [`Net::poll`]. It must be quick.
    /// Nothing touches the network before the first command needs it.
    pub fn start(key: [u8; 32], profile: Profile, wake: impl Fn() + Send + 'static) -> Self {
        Self::start_in("pawntale", key, profile, wake)
    }

    /// `service` is the name under which players on the local network find each other. Tests use their own, so that they
    /// never disturb people who play on the same network.
    pub fn start_in(service: &'static str, key: [u8; 32], profile: Profile, wake: impl Fn() + Send + 'static) -> Self {
        let events = Arc::new(Mutex::new(vec![]));
        let outbox = Outbox { events: events.clone(), wake: Box::new(wake), count: 0, turning_point: 0 };
        let (orders, inbox) = mpsc::unbounded_channel();
        let key = iroh::SecretKey::from_bytes(&key);
        let id = key.public();
        let thread = std::thread::Builder::new()
            .name("network".into())
            .spawn(move || host::run(service, key, profile, inbox, outbox))
            .expect("the system can start a thread");
        Self { id, orders: Some(orders), events, seen: AtomicU64::new(0), thread: Some(thread) }
    }

    /// Who we are for others.
    pub fn id(&self) -> PeerId {
        self.id
    }

    /// Handle all events from [`Net::poll`] first. A move, a resignation or an answer that was meant for a position
    /// from before a takeback or a rematch does not count.
    pub fn send(&self, command: Command) {
        if let Some(orders) = &self.orders {
            // This only fails if the thread has crashed, and then nothing helps.
            let _ = orders.send((command, self.seen.load(Ordering::Relaxed)));
        }
    }

    /// Everything that happened since the last time. Never waits.
    pub fn poll(&self) -> Vec<Event> {
        let new = std::mem::take(&mut *self.events.lock().unwrap_or_else(PoisonError::into_inner));
        self.seen.fetch_add(new.len() as u64, Ordering::Relaxed);
        new
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
