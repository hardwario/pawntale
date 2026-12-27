// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Connects the table with a player at another computer.
use std::{collections::HashMap, fs, path::Path, thread::JoinHandle, time::Duration};

use bevy::{prelude::*, time::Real};
use pawntale_core::{
    file::{ChatLine, Speaker},
    jiff::Timestamp,
    shakmaty::Color as Side,
};
use pawntale_net::{
    Command, Event, Invitation, Neighbour, Net, NoGame, NotSent, Opponent, Parting, PeerId, Presence, Profile,
    Question, Say, Terms, new_key,
};

use crate::{
    board::Hand,
    emoji::EMOJI,
    place,
    settings::{Friend, Settings},
    sound::{Sound, Sounds},
    table::{Purpose, Seat, Table, Wish, index},
    texts::{Texts, fill},
    ui::{Nav, Screen},
    wake::Waker,
};

/// How long a new name has to rest before others see it. A new connection for every letter would be too much.
const TYPING: Duration = Duration::from_millis(1200);

/// Where we are on the way to a game with somebody else.
#[derive(Default, Clone, PartialEq, Debug)]
pub enum Meeting {
    #[default]
    None,
    /// The invitation for a friend far away is being made.
    Preparing,
    /// The friend has not used it yet.
    Waiting(Invitation),
    Joining,
    /// We invited somebody, who has not answered yet.
    Calling(String),
    /// Somebody invites us.
    Invited {
        by: Opponent,
        terms: Terms,
        me: Side,
    },
    /// We are at the same table, during a game and after it.
    Together(Opponent),
}

#[derive(Resource, Default)]
pub struct Link {
    net: Option<Net>,
    /// The old network, while it says goodbye.
    closing: Option<JoinHandle<()>>,
    profile: Profile,
    /// A profile that waits until the player has finished typing.
    next: Option<(Profile, Duration)>,
    /// Nobody touches the network before the player wants to play with others.
    pub wanted: bool,
    told: Option<Told>,
    pub neighbours: Vec<Neighbour>,
    /// The friends who have answered, or not, since the player looks at them.
    friends: HashMap<PeerId, Presence>,
    pub no_nearby: bool,
    /// Since when we look for others and see nobody.
    pub alone: Option<Duration>,
    pub meeting: Meeting,
    pub interrupted: bool,
    /// The other player's time is up, but their program does not say so.
    pub their_time_is_up: bool,
    /// Who would like another game.
    pub we_ask_rematch: bool,
    pub they_ask_rematch: bool,
    pub muted: bool,
}

/// What the network knows from the settings.
#[derive(PartialEq, Clone)]
struct Told {
    nearby: bool,
    friends: Vec<PeerId>,
    /// Those that the player sees now.
    watched: Vec<PeerId>,
    blocked: Vec<PeerId>,
}

/// The secret that proves who we are. It never leaves this computer.
fn key(folder: &Path) -> [u8; 32] {
    let file = folder.join("identity.key");
    if let Ok(bytes) = fs::read(&file)
        && let Ok(key) = bytes.try_into()
    {
        return key;
    }
    let key = new_key();
    let _ = fs::create_dir_all(folder);
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let saved = options.open(&file).and_then(|mut f| std::io::Write::write_all(&mut f, &key));
    if let Err(e) = saved {
        warn!("the identity was not saved, so friends will not recognise this computer: {e}");
    }
    key
}

/// The name that others see.
pub fn my_name(settings: &Settings) -> String {
    let name = settings.name.trim();
    if name.is_empty() { settings.language.texts().player.to_owned() } else { name.chars().take(40).collect() }
}

fn profile(settings: &Settings) -> Profile {
    Profile { name: my_name(settings), child: settings.child, hide_address: settings.hide_address || settings.child }
}

/// The friends on the screen for playing with others: the last ones we played with.
pub fn shown(settings: &Settings) -> &[Friend] {
    &settings.friends[..settings.friends.len().min(8)]
}

fn peers(all: &[Friend]) -> Vec<PeerId> {
    all.iter().filter_map(|f| f.id.parse().ok()).collect()
}

impl Link {
    fn send(&self, command: Command) {
        if let Some(net) = &self.net {
            net.send(command);
        }
    }

    pub fn ready(&self) -> bool {
        self.net.is_some()
    }

    /// Makes an invitation for a friend far away.
    pub fn invite(&mut self, terms: Terms) {
        self.meeting = Meeting::Preparing;
        self.send(Command::Invite(terms));
    }

    pub fn join(&mut self, invitation: Invitation) {
        self.meeting = Meeting::Joining;
        self.send(Command::Join(invitation));
    }

    pub fn call(&mut self, peer: PeerId, name: String, terms: Terms) {
        self.meeting = Meeting::Calling(name);
        self.send(Command::Call { peer, terms });
    }

    pub fn answer(&mut self, yes: bool) {
        if yes {
            self.send(Command::Accept);
        } else {
            self.send(Command::Decline);
            self.meeting = Meeting::None;
        }
    }

    pub fn cancel(&mut self) {
        self.send(Command::Cancel);
        self.meeting = Meeting::None;
    }

    pub fn opponent(&self) -> Option<&Opponent> {
        if let Meeting::Together(o) = &self.meeting { Some(o) } else { None }
    }

    /// Only ready-made phrases may be sent, because one of the two is a child.
    pub fn phrases_only(&self) -> bool {
        self.profile.child || self.opponent().is_some_and(|o| o.child)
    }

    pub fn say(&mut self, say: Say, table: &mut Table, texts: &Texts) {
        self.send(Command::Say(say.clone()));
        let me = table.me();
        write_down(table, me, &say, texts);
    }

    pub fn mute(&mut self, on: bool) {
        self.muted = on;
        self.send(Command::Mute(on));
    }

    pub fn rematch(&mut self) {
        if std::mem::take(&mut self.they_ask_rematch) {
            self.send(Command::AnswerRematch(true));
        } else {
            self.we_ask_rematch = true;
            self.send(Command::AskRematch);
        }
    }

    pub fn claim_time(&mut self) {
        self.send(Command::ClaimTime);
    }

    /// Ends the meeting. A game that is not finished is lost.
    pub fn leave(&mut self) {
        if self.opponent().is_some() {
            self.send(Command::Leave);
            self.part();
        }
    }

    fn part(&mut self) {
        self.meeting = Meeting::None;
        (self.interrupted, self.their_time_is_up) = (false, false);
        (self.we_ask_rematch, self.they_ask_rematch, self.muted) = (false, false, false);
    }

    /// Starts the network, and starts it again when the name or another part of the profile has changed.
    fn keep_running(&mut self, settings: &Settings, looking: bool, waker: &Waker, now: Duration) {
        if self.closing.as_ref().is_some_and(JoinHandle::is_finished) {
            self.closing = None;
        }
        self.wanted |= settings.reachable;
        if !self.wanted || self.closing.is_some() {
            return;
        }
        let wanted = profile(settings);
        if self.net.is_none() {
            let waker = waker.clone();
            let (key, wake) = (key(&place::data()), move || waker.wake());
            self.net = Some(if place::pretends() {
                Net::start_in("pawntale-test", key, wanted.clone(), wake)
            } else {
                Net::start(key, wanted.clone(), wake)
            });
            (self.profile, self.next, self.told) = (wanted, None, None);
        } else if wanted == self.profile {
            self.next = None;
        } else if self.next.as_ref().is_none_or(|n| n.0 != wanted) {
            self.next = Some((wanted, now + TYPING));
        } else if self.meeting == Meeting::None && self.next.as_ref().is_some_and(|n| now >= n.1) {
            // Saying goodbye can take a moment, so it happens elsewhere.
            let old = self.net.take();
            self.closing = Some(std::thread::spawn(move || drop(old)));
            self.neighbours.clear();
            self.friends.clear();
        }
        let Some(net) = &self.net else { return };
        let tell = Told {
            nearby: settings.visible_nearby,
            friends: peers(&settings.friends),
            watched: if looking { peers(shown(settings)) } else { vec![] },
            blocked: peers(&settings.blocked),
        };
        if self.told.as_ref() == Some(&tell) {
            return;
        }
        let old = self.told.take().unwrap_or(Told { nearby: false, friends: vec![], watched: vec![], blocked: vec![] });
        for &b in tell.blocked.iter().filter(|b| !old.blocked.contains(b)) {
            net.send(Command::Block(b));
        }
        for &b in old.blocked.iter().filter(|b| !tell.blocked.contains(b)) {
            net.send(Command::Unblock(b));
        }
        if tell.friends != old.friends {
            net.send(Command::Known(tell.friends.clone()));
            net.send(Command::Reachable(!tell.friends.is_empty()));
        }
        if tell.watched != old.watched {
            net.send(Command::Watch(tell.watched.clone()));
            self.friends.retain(|f, _| tell.watched.contains(f));
        }
        if tell.nearby != old.nearby {
            net.send(Command::Nearby(tell.nearby));
        }
        self.told = Some(tell);
    }

    /// Whether a friend is there, on our network or on the internet. None if we do not know yet.
    pub fn presence(&self, friend: PeerId) -> Option<Presence> {
        let near = self.neighbours.iter().find(|n| n.peer == friend);
        near.map(|n| if n.busy { Presence::Playing } else { Presence::Here })
            .or_else(|| self.friends.get(&friend).copied())
    }

    /// When a new name has rested long enough.
    pub fn next_change(&self) -> Option<Duration> {
        if self.closing.is_some() {
            return Some(Duration::ZERO);
        }
        self.next.as_ref().map(|n| n.1)
    }
}

/// Puts something that was said into the chat of the game.
fn write_down(table: &mut Table, side: Side, say: &Say, t: &Texts) {
    let text = match say {
        Say::Text(text) => text.clone(),
        Say::Phrase(n) => t.phrases().get(usize::from(*n)).copied().unwrap_or("…").to_owned(),
        Say::Emoji(n) => EMOJI.get(usize::from(*n)).copied().unwrap_or("…").to_owned(),
    };
    let from = side.fold_wb(Speaker::White, Speaker::Black);
    table.chat.push(ChatLine { at: Some(Timestamp::now()), from, text });
    table.unsaved = true;
}

fn no_game(t: &Texts, why: NoGame, name: &str) -> String {
    match why {
        NoGame::Busy => fill(t.busy_now, &[name]),
        NoGame::Declined => fill(t.declined, &[name]),
        NoGame::NoAnswer => t.not_reached.into(),
        NoGame::Withdrawn => t.withdrawn.into(),
        NoGame::NotInvited => t.code_used.into(),
        NoGame::NoInternet => t.no_internet.into(),
        NoGame::OtherVersion => t.other_version.into(),
        NoGame::BadTerms => t.wrong_moves.into(),
        NoGame::Yourself => t.own_code.into(),
    }
}

/// Sends what the player did, and does what the other computer says.
pub fn connect(
    time: Res<Time<Real>>,
    waker: Res<Waker>,
    sounds: Res<Sounds>,
    mut settings: ResMut<Settings>,
    mut table: ResMut<Table>,
    mut hand: ResMut<Hand>,
    mut nav: ResMut<Nav>,
    mut link: ResMut<Link>,
) {
    let now = time.elapsed();
    let link = &mut *link;
    let t = settings.language.texts();
    link.keep_running(&settings, nav.screen == Screen::Invite, &waker, now);
    let events = link.net.as_ref().map(Net::poll).unwrap_or_default();
    for event in events {
        receive(link, event, &mut settings, &mut table, &mut hand, &mut nav, &sounds, t, now);
    }
    let looking = link.net.is_some() && settings.visible_nearby && link.neighbours.is_empty();
    link.alone = looking.then(|| link.alone.unwrap_or(now));
    // Whoever starts something else has left the other player.
    if link.opponent().is_some() && !table.far() {
        link.leave();
    }
}

/// Tells the other computer what the player did. It has to happen before the next events arrive, because those can put
/// another position on the board.
pub fn tell(mut table: ResMut<Table>, link: Res<Link>) {
    if table.wishes.is_empty() {
        return;
    }
    for wish in std::mem::take(&mut table.wishes) {
        link.send(match wish {
            Wish::Move { mv, thought, left } => Command::Move { mv, thought, left },
            Wish::OfferDraw => Command::OfferDraw,
            Wish::AnswerDraw(yes) => Command::AnswerDraw(yes),
            Wish::ClaimDraw => Command::ClaimDraw,
            Wish::Resign => Command::Resign,
            Wish::TimeIsUp => Command::TimeIsUp,
            Wish::AskTakeBack => Command::AskTakeBack,
            Wish::AnswerTakeBack(yes) => Command::AnswerTakeBack(yes),
        });
    }
}

fn receive(
    link: &mut Link,
    event: Event,
    settings: &mut ResMut<Settings>,
    table: &mut Table,
    hand: &mut Hand,
    nav: &mut Nav,
    sounds: &Sounds,
    t: &Texts,
    now: Duration,
) {
    let them = !table.me();
    let name = link.opponent().map(|o| o.name.clone()).unwrap_or_default();
    match event {
        Event::Nearby(all) => link.neighbours = all,
        Event::NoNearby => link.no_nearby = true,
        Event::Friend(friend, presence) => {
            link.friends.insert(friend, presence);
        }
        Event::Invitation(i) => link.meeting = Meeting::Waiting(i),
        Event::Ringing(o) => link.meeting = Meeting::Calling(o.name),
        Event::Invited { by, terms, me } => {
            sounds.play(Sound::Message);
            link.meeting = Meeting::Invited { by, terms, me };
        }
        Event::NoGame(why) => {
            let name = match &link.meeting {
                Meeting::Calling(name) => name.clone(),
                Meeting::Invited { by, .. } => by.name.clone(),
                _ => t.player.to_owned(),
            };
            nav.note(no_game(t, why, &name), now);
            link.meeting = Meeting::None;
        }
        Event::Started { with, me, terms, number } => {
            let mut names = [my_name(settings), with.name.clone()];
            let mut seats = [Seat::Here, Seat::Far];
            if me.is_black() {
                names.reverse();
                seats.reverse();
            }
            let mut chat = if number > 1 { std::mem::take(&mut table.chat) } else { vec![] };
            if table.me() != me {
                // Messages belong to a colour, and the players have swapped them.
                for line in &mut chat {
                    line.from = if line.from == Speaker::White { Speaker::Black } else { Speaker::White };
                }
            }
            table.start(terms.start, terms.control, names, seats);
            table.chat = chat;
            if number > 1 {
                table.game.info.round = number.to_string();
            }
            table.wishes.clear();
            let id = with.peer.to_string();
            let friend = Friend { id, name: with.name.clone() };
            if settings.friends.first() != Some(&friend) {
                settings.friends.retain(|f| f.id != friend.id);
                settings.friends.insert(0, friend);
                settings.friends.truncate(50);
            }
            let muted = link.muted;
            link.part();
            link.muted = muted && number > 1;
            link.meeting = Meeting::Together(with);
            *hand = Hand::default();
            nav.dialog = None;
            nav.screen = Screen::Game;
            sounds.play(Sound::Message);
        }
        Event::Moved { mv, thought, left, doubtful } => {
            if !table.receive_with(mv, thought, left, now) {
                warn!("a move from the other computer does not fit");
            }
            link.their_time_is_up = false;
            if doubtful {
                nav.note(t.doubtful_time, now);
            }
        }
        Event::TakenBack { len, .. } => {
            let count = table.game.len().saturating_sub(len);
            table.take_back(count);
            table.correct(len);
            table.game.answer_draw(false);
            (link.we_ask_rematch, link.they_ask_rematch, link.their_time_is_up) = (false, false, false);
            // A move that was prepared for the old position.
            table.wishes.clear();
        }
        Event::Corrected { len } => {
            table.correct(len);
            table.wishes.clear();
        }
        Event::Ended(ending) => {
            table.conclude(ending);
            link.their_time_is_up = false;
            if matches!(nav.dialog, Some(crate::ui::Dialog::Resign | crate::ui::Dialog::Leave(_))) {
                nav.dialog = None;
            }
        }
        Event::Asked(Question::Draw) => {
            // Two offers at once are an agreement, and the end of the game comes with the next event.
            if table.game.offer().is_none() {
                table.game.offer_draw(them);
                sounds.play(Sound::Message);
            }
        }
        Event::Asked(Question::TakeBack) => {
            table.asked_take_back = true;
            sounds.play(Sound::Message);
        }
        Event::Asked(Question::Rematch) => {
            link.they_ask_rematch = true;
            sounds.play(Sound::Message);
        }
        Event::Lapsed(Question::Draw) => {
            if table.game.offer() == Some(them) {
                table.game.answer_draw(false);
            }
        }
        Event::Lapsed(Question::TakeBack) => table.asked_take_back = false,
        Event::Lapsed(Question::Rematch) => link.they_ask_rematch = false,
        Event::Declined(Question::Draw) => {
            if table.game.offer() == Some(!them) {
                table.game.answer_draw(false);
            }
            nav.note(t.draw_declined, now);
        }
        Event::Declined(Question::TakeBack) => {
            table.waiting_take_back = false;
            nav.note(t.take_back_declined, now);
        }
        Event::Declined(Question::Rematch) => {
            link.we_ask_rematch = false;
            nav.note(t.rematch_declined, now);
        }
        Event::TheirTimeIsUp => link.their_time_is_up = true,
        Event::Said(say) => {
            write_down(table, them, &say, t);
            sounds.play(Sound::Message);
        }
        Event::NotSent(say, why) => {
            // It is in our list already, so it goes away again.
            let mine = index(table.me());
            let last = table.chat.iter().rposition(|c| usize::from(c.from == Speaker::Black) == mine);
            if let Some(i) = last {
                table.chat.remove(i);
            }
            if let Say::Text(text) = say
                && nav.message.is_empty()
            {
                nav.message = text;
            }
            nav.note(
                match why {
                    NotSent::OnlyPhrases => fill(t.other_phrases_only, &[&name]),
                    NotSent::TooFast => t.too_fast.into(),
                    NotSent::NoConnection => t.no_connection.into(),
                },
                now,
            );
        }
        Event::Interrupted => link.interrupted = true,
        Event::Resumed => {
            link.interrupted = false;
            nav.note(t.connection_back, now);
        }
        Event::Parted(why) => {
            nav.note(if why == Parting::Mismatch { t.wrong_moves.into() } else { fill(t.left_game, &[&name]) }, now);
            link.part();
            // The game stays on the table, but nobody answers any more.
            if table.purpose == Purpose::Play && !table.game.is_over() {
                use pawntale_core::{Ending, Reason};
                table.conclude(Ending { winner: None, reason: Reason::Unknown });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identity_stays_the_same() {
        let folder = std::env::temp_dir().join(format!("pawntale-key-{}", std::process::id()));
        let first = key(&folder);
        assert_eq!(first, key(&folder));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(folder.join("identity.key")).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "nobody else may read it");
        }
        fs::write(folder.join("identity.key"), "broken").unwrap();
        assert_ne!(first, key(&folder));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_child_always_hides_its_address() {
        let mut s = Settings { child: true, name: " Ema ".into(), ..Settings::default() };
        assert!(profile(&s).hide_address);
        assert_eq!(profile(&s).name, "Ema");
        s.child = false;
        assert!(!profile(&s).hide_address);
        s.name.clear();
        assert!(!profile(&s).name.is_empty(), "others always see some name");
    }
}
