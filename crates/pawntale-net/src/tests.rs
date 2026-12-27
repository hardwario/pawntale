// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole meetings between two or three players in one process, over the real network code.
//!
//! The internet tests are ignored by default. Run them with `cargo test -p pawntale-net internet -- --ignored`.
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use iroh::SecretKey;
use iroh_mdns_address_lookup::MdnsAddressLookup;
use pawntale_core::{
    Ending, Reason, Start, TimeControl,
    shakmaty::{CastlingMode, Chess, Color, Move, Position, uci::UciMove},
};

use crate::{
    Command, Event, Neighbour, Net, NoGame, NotSent, Opponent, Parting, PeerId, Presence, Profile, Question, Say,
    Terms,
    host::NO_INTERNET,
    line::{News, Opened, Port, Way, dial, online, relay},
    message::{ALPN, Msg, Refusal, VERSION, Want},
    new_key, parse_invitation,
};

const MATE: &str = "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5 c3b5 c6b5 c4b5 b8d7 e1c1 a8d8 d1d7 d8d7 h1d1 e7e6 b5d7 f6d7 b3b8 d7b8 d1d8";
const PATIENCE: Duration = Duration::from_secs(40);

struct Player {
    net: Net,
    news: VecDeque<Event>,
    bell: mpsc::Receiver<()>,
    position: Chess,
}

/// Players in different tests do not see each other, nor a real game on this network.
fn service() -> &'static str {
    let test = std::thread::current().name().unwrap_or_default().to_owned();
    let number = test.bytes().fold(7_u32, |n, b| n.wrapping_mul(31).wrapping_add(b.into()));
    format!("pt{number:08x}").leak()
}

fn profile(name: &str) -> Profile {
    Profile { name: name.into(), ..Profile::default() }
}

fn terms() -> Terms {
    Terms { control: Some(TimeControl::with_increment(5, 3)), inviter: Color::White, start: Start::default() }
}

impl Player {
    fn new(name: &str) -> Self {
        Self::with(profile(name), || {})
    }

    fn with(profile: Profile, wake: impl Fn() + Send + 'static) -> Self {
        let (ring, bell) = mpsc::channel();
        let net = Net::start_in(service(), new_key(), profile, move || {
            let _ = ring.send(());
            wake();
        });
        Self { net, news: VecDeque::new(), bell, position: Chess::default() }
    }

    fn id(&self) -> PeerId {
        self.net.id()
    }

    fn send(&self, c: Command) {
        self.net.send(c);
    }

    /// Waits for an event and forgets everything before it.
    fn wait<T>(&mut self, what: &str, wanted: impl Fn(&Event) -> Option<T>) -> T {
        let end = Instant::now() + PATIENCE;
        let mut skipped = vec![];
        loop {
            self.news.extend(self.net.poll());
            while let Some(e) = self.news.pop_front() {
                if let Some(found) = wanted(&e) {
                    return found;
                }
                skipped.push(e);
            }
            if self.bell.recv_timeout(end.saturating_duration_since(Instant::now())).is_err() {
                panic!("waited for {what}, but there was only {skipped:#?}");
            }
        }
    }

    fn expect(&mut self, wanted: Event) {
        self.wait(&format!("{wanted:?}"), |e| (*e == wanted).then_some(()));
    }

    /// Checks that something does not happen for a while.
    fn nothing(&mut self, unwanted: impl Fn(&Event) -> bool) {
        std::thread::sleep(Duration::from_millis(700));
        self.news.extend(self.net.poll());
        assert!(!self.news.iter().any(unwanted), "{:?}", self.news);
    }

    fn sees(&mut self, other: PeerId, wanted: impl Fn(&Neighbour) -> bool) -> Neighbour {
        self.wait("a neighbour", |e| match e {
            Event::Nearby(all) => all.iter().find(|n| n.peer == other && wanted(n)).cloned(),
            _ => None,
        })
    }

    fn read(&self, uci: &str) -> Move {
        uci.parse::<UciMove>().unwrap().to_move(&self.position).unwrap()
    }

    fn plays(&mut self, uci: &str) {
        let mv = self.read(uci);
        self.position.play_unchecked(mv);
        self.send(Command::Move { mv, thought: Duration::ZERO, left: Some(Duration::from_secs(300)) });
    }

    fn hears(&mut self, uci: &str) {
        let expected = self.read(uci);
        let mv = self.wait(uci, |e| if let Event::Moved { mv, .. } = e { Some(*mv) } else { None });
        assert_eq!(mv.to_uci(CastlingMode::Standard), expected.to_uci(CastlingMode::Standard));
        self.position.play_unchecked(mv);
    }

    fn started(&mut self) -> (Opponent, Color, u32) {
        self.position = Chess::default();
        self.wait("a game", |e| match e {
            Event::Started { with, me, number, .. } => Some((with.clone(), *me, *number)),
            _ => None,
        })
    }

    fn invited(&mut self) -> (Opponent, Terms, Color) {
        self.wait("an invitation", |e| match e {
            Event::Invited { by, terms, me } => Some((by.clone(), terms.clone(), *me)),
            _ => None,
        })
    }
}

fn play(white: &mut Player, black: &mut Player, moves: &str) {
    for (i, m) in moves.split_whitespace().enumerate() {
        let (a, b) = if i % 2 == 0 { (&mut *white, &mut *black) } else { (&mut *black, &mut *white) };
        a.plays(m);
        b.hears(m);
    }
}

fn over(winner: Option<Color>, reason: Reason) -> Event {
    Event::Ended(Ending { winner, reason })
}

/// Two players who see each other on the local network.
fn neighbours(a: Profile, b: Profile) -> (Player, Player) {
    let (mut a, mut b) = (Player::with(a, || {}), Player::with(b, || {}));
    a.send(Command::Nearby(true));
    b.send(Command::Nearby(true));
    a.sees(b.id(), |_| true);
    b.sees(a.id(), |_| true);
    (a, b)
}

/// The first one calls and plays White.
fn meet(a: Profile, b: Profile) -> (Player, Player) {
    let (mut a, mut b) = neighbours(a, b);
    a.send(Command::Call { peer: b.id(), terms: terms() });
    b.invited();
    b.send(Command::Accept);
    assert_eq!((a.started().1, b.started().1), (Color::White, Color::Black));
    (a, b)
}

fn ema_and_jonas() -> (Player, Player) {
    meet(profile("Ema"), profile("Jonas"))
}

#[test]
fn a_game_with_a_neighbour_from_the_invitation_to_checkmate() {
    let (mut ema, mut jonas) = (Player::new("Ema"), Player::new("Jonas 🐎"));
    ema.send(Command::Nearby(true));
    jonas.send(Command::Nearby(true));
    let found = ema.sees(jonas.id(), |_| true);
    assert_eq!((found.name.as_str(), found.busy), ("Jonas 🐎", false));
    let terms = Terms { control: Some(TimeControl::with_delay(3, 2)), inviter: Color::White, start: Start::default() };
    ema.send(Command::Call { peer: jonas.id(), terms: terms.clone() });
    let (by, offered, me) = jonas.invited();
    assert_eq!((by.name.as_str(), by.peer, by.child, me), ("Ema", ema.id(), false, Color::Black));
    assert_eq!(offered, terms);
    let with = ema.wait("ringing", |e| if let Event::Ringing(o) = e { Some(o.clone()) } else { None });
    assert_eq!(with.name, "Jonas 🐎");
    jonas.send(Command::Accept);
    assert_eq!(ema.started(), (with, Color::White, 1));
    assert_eq!(jonas.started(), (by, Color::Black, 1));
    play(&mut ema, &mut jonas, MATE);
    jonas.expect(over(Some(Color::White), Reason::Checkmate));
    ema.nothing(|e| matches!(e, Event::Ended(_) | Event::Parted(_)));
    jonas.send(Command::Leave);
    ema.expect(Event::Parted(Parting::Left));
    ema.nothing(|e| matches!(e, Event::Ended(_)));
}

#[test]
fn a_third_player_sees_that_we_are_busy() {
    let mut klara = Player::new("Klára");
    klara.send(Command::Nearby(true));
    let (ema, mut jonas) = ema_and_jonas();
    assert_eq!(klara.sees(ema.id(), |n| n.busy).name, "Ema");
    klara.send(Command::Call { peer: ema.id(), terms: terms() });
    klara.expect(Event::NoGame(NoGame::Busy));
    ema.send(Command::Call { peer: klara.id(), terms: terms() });
    klara.nothing(|e| matches!(e, Event::Invited { .. }));
    // When the game is over and the players part, Ema is free again.
    ema.send(Command::Leave);
    jonas.expect(over(Some(Color::Black), Reason::Abandoned));
    jonas.expect(Event::Parted(Parting::Left));
    klara.sees(ema.id(), |n| !n.busy);
}

#[test]
fn an_invitation_can_be_declined_and_taken_back() {
    let (mut ema, mut jonas) = neighbours(profile("Ema"), profile("Jonas"));
    ema.send(Command::Call { peer: jonas.id(), terms: terms() });
    jonas.invited();
    jonas.send(Command::Decline);
    ema.expect(Event::NoGame(NoGame::Declined));
    ema.send(Command::Call { peer: jonas.id(), terms: terms() });
    jonas.invited();
    ema.send(Command::Cancel);
    jonas.expect(Event::NoGame(NoGame::Withdrawn));
    // Too late to accept.
    jonas.send(Command::Accept);
    jonas.nothing(|e| matches!(e, Event::Started { .. }));
}

#[test]
fn a_blocked_player_cannot_reach_us() {
    let (mut ema, mut jonas) = neighbours(profile("Ema"), profile("Jonas"));
    jonas.send(Command::Block(ema.id()));
    let ema_id = ema.id();
    jonas.wait("a list without Ema", |e| {
        matches!(e, Event::Nearby(all) if all.iter().all(|n| n.peer != ema_id)).then_some(())
    });
    ema.send(Command::Call { peer: jonas.id(), terms: terms() });
    ema.expect(Event::NoGame(NoGame::Declined));
    jonas.nothing(|e| matches!(e, Event::Invited { .. }));
    jonas.send(Command::Unblock(ema.id()));
    ema.send(Command::Call { peer: jonas.id(), terms: terms() });
    jonas.invited();
    jonas.send(Command::Accept);
    ema.started();
    // Blocking during a game ends it.
    jonas.send(Command::Block(ema.id()));
    ema.expect(Event::Parted(Parting::Left));
}

#[test]
fn two_players_who_call_each_other_find_together() {
    let (mut ema, mut jonas) = neighbours(profile("Ema"), profile("Jonas"));
    ema.send(Command::Call { peer: jonas.id(), terms: terms() });
    jonas.send(Command::Call { peer: ema.id(), terms: terms() });
    // The call from the smaller id goes on, whatever arrives first.
    let (caller, called) = if ema.id() < jonas.id() { (&mut ema, &mut jonas) } else { (&mut jonas, &mut ema) };
    called.invited();
    called.send(Command::Accept);
    assert_eq!(caller.started().1, Color::White);
    assert_eq!(called.started().1, Color::Black);
}

#[test]
fn draws_takebacks_resignations_and_a_rematch() {
    let (mut ema, mut jonas) = ema_and_jonas();
    play(&mut ema, &mut jonas, "e2e4 e7e5 g1f3");
    ema.send(Command::AskTakeBack);
    jonas.expect(Event::Asked(Question::TakeBack));
    jonas.send(Command::AnswerTakeBack(true));
    let back = Event::TakenBack { count: 1, len: 2 };
    ema.expect(back.clone());
    jonas.expect(back);
    ema.send(Command::OfferDraw);
    let mv = "f1c4".parse::<UciMove>().unwrap();
    for p in [&mut ema, &mut jonas] {
        p.position = Chess::default();
        for m in ["e2e4", "e7e5"] {
            let mv = p.read(m);
            p.position.play_unchecked(mv);
        }
        assert!(mv.to_move(&p.position).is_ok());
    }
    play(&mut ema, &mut jonas, "f1c4");
    jonas.expect(Event::Asked(Question::Draw));
    jonas.send(Command::AnswerDraw(false));
    ema.expect(Event::Declined(Question::Draw));
    // Both resign at the same moment. Jonas is on move, so his resignation counts.
    ema.send(Command::Resign);
    jonas.send(Command::Resign);
    ema.expect(over(Some(Color::White), Reason::Resignation));
    ema.send(Command::AskRematch);
    jonas.expect(Event::Asked(Question::Rematch));
    jonas.send(Command::AnswerRematch(true));
    assert_eq!((ema.started().1, jonas.started().1), (Color::Black, Color::White));
    play(&mut jonas, &mut ema, "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1 f6g8");
    ema.send(Command::ClaimDraw);
    jonas.expect(over(None, Reason::Threefold));
}

#[test]
fn a_command_for_an_old_position_does_not_count() {
    let (mut ema, mut jonas) = ema_and_jonas();
    play(&mut ema, &mut jonas, "e2e4 e7e5 g1f3");
    ema.send(Command::AskTakeBack);
    jonas.expect(Event::Asked(Question::TakeBack));
    jonas.send(Command::AnswerTakeBack(true));
    std::thread::sleep(Duration::from_millis(500));
    // The app of Ema has not looked at the news yet.
    ema.send(Command::Resign);
    ema.expect(Event::TakenBack { count: 1, len: 2 });
    ema.nothing(|e| matches!(e, Event::Ended(_)));
    jonas.nothing(|e| matches!(e, Event::Ended(_)));
    ema.send(Command::Resign);
    jonas.expect(over(Some(Color::Black), Reason::Resignation));
}

#[test]
fn an_agreed_draw() {
    let (mut ema, mut jonas) = ema_and_jonas();
    play(&mut ema, &mut jonas, "e2e4");
    ema.send(Command::OfferDraw);
    jonas.expect(Event::Asked(Question::Draw));
    jonas.send(Command::AnswerDraw(true));
    ema.expect(over(None, Reason::Agreement));
}

#[test]
fn the_chat_has_its_limits() {
    let (mut ema, mut jonas) = ema_and_jonas();
    ema.send(Command::Say(Say::Text("  Hodně štěstí!\u{202e} ".into())));
    jonas.expect(Event::Said(Say::Text("Hodně štěstí!".into())));
    jonas.send(Command::Say(Say::Emoji(4)));
    ema.expect(Event::Said(Say::Emoji(4)));
    ema.send(Command::Mute(true));
    jonas.send(Command::Say(Say::Text("Hello?".into())));
    ema.nothing(|e| matches!(e, Event::Said(_)));
    ema.send(Command::Mute(false));
    for i in 0..8 {
        jonas.send(Command::Say(Say::Phrase(i)));
    }
    jonas.wait("too fast", |e| matches!(e, Event::NotSent(_, NotSent::TooFast)).then_some(()));
    ema.expect(Event::Said(Say::Phrase(2)));
    ema.nothing(|e| *e == Event::Said(Say::Phrase(7)));
}

#[test]
fn with_a_child_there_are_only_phrases() {
    let child = Profile { child: true, ..profile("Ema") };
    let (mut ema, mut jonas) = neighbours(child, profile("Jonas"));
    jonas.send(Command::Call { peer: ema.id(), terms: terms() });
    ema.invited();
    ema.send(Command::Accept);
    assert!(jonas.started().0.child, "Jonas knows why there is no free text");
    assert!(!ema.started().0.child);
    let text = Say::Text("Hi!".into());
    for p in [&mut ema, &mut jonas] {
        p.send(Command::Say(text.clone()));
        p.expect(Event::NotSent(text.clone(), NotSent::OnlyPhrases));
    }
    jonas.send(Command::Say(Say::Phrase(1)));
    ema.expect(Event::Said(Say::Phrase(1)));
}

#[test]
fn the_game_goes_on_after_a_lost_connection() {
    for broken in 0..2 {
        let (mut ema, mut jonas) = ema_and_jonas();
        play(&mut ema, &mut jonas, "e2e4 e7e5");
        let cable = |there| [&ema, &jonas][broken].send(Command::Cable(there));
        cable(false);
        ema.expect(Event::Interrupted);
        jonas.expect(Event::Interrupted);
        // Everybody can still do something on their own.
        ema.plays("g1f3");
        ema.send(Command::Say(Say::Phrase(1)));
        ema.expect(Event::NotSent(Say::Phrase(1), NotSent::NoConnection));
        jonas.nothing(|e| matches!(e, Event::Moved { .. } | Event::Resumed));
        [&ema, &jonas][broken].send(Command::Cable(true));
        ema.expect(Event::Resumed);
        jonas.expect(Event::Resumed);
        jonas.hears("g1f3");
        play(&mut jonas, &mut ema, "b8c6 f1b5");
        ema.send(Command::Say(Say::Phrase(1)));
        jonas.expect(Event::Said(Say::Phrase(1)));
    }
}

#[test]
fn who_left_during_an_interruption_does_not_come_back() {
    let (mut ema, mut jonas) = ema_and_jonas();
    jonas.send(Command::Cable(false));
    ema.expect(Event::Interrupted);
    jonas.expect(Event::Interrupted);
    jonas.send(Command::Leave);
    jonas.send(Command::Cable(true));
    ema.expect(Event::Parted(Parting::Gone));
}

#[test]
fn a_sleeping_computer_is_noticed_and_comes_back() {
    let asleep = Arc::new(AtomicBool::new(false));
    let nap = asleep.clone();
    let (mut ema, mut jonas) = {
        let mut ema = Player::new("Ema");
        // The whole network of Jonas stands still while this waits.
        let mut jonas = Player::with(profile("Jonas"), move || {
            while nap.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        ema.send(Command::Nearby(true));
        jonas.send(Command::Nearby(true));
        ema.sees(jonas.id(), |_| true);
        jonas.sees(ema.id(), |_| true);
        ema.send(Command::Call { peer: jonas.id(), terms: terms() });
        jonas.invited();
        jonas.send(Command::Accept);
        ema.started();
        jonas.started();
        (ema, jonas)
    };
    asleep.store(true, Ordering::Relaxed);
    let start = Instant::now();
    ema.plays("e2e4");
    ema.expect(Event::Interrupted);
    let noticed = start.elapsed();
    assert!(noticed < Duration::from_secs(20), "it took {noticed:?}");
    asleep.store(false, Ordering::Relaxed);
    ema.expect(Event::Resumed);
    jonas.hears("e2e4");
    play(&mut jonas, &mut ema, "e7e5 g1f3");
    // Closing the app does not wait for a sleeping computer.
    asleep.store(true, Ordering::Relaxed);
    jonas.send(Command::Say(Say::Phrase(1)));
    ema.send(Command::Say(Say::Phrase(1)));
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    drop(ema);
    assert!(start.elapsed() < Duration::from_millis(2500), "it took {:?}", start.elapsed());
    asleep.store(false, Ordering::Relaxed);
}

#[test]
fn closing_the_app_is_quick_and_polite() {
    let (mut ema, jonas) = ema_and_jonas();
    let start = Instant::now();
    drop(jonas);
    let took = start.elapsed();
    ema.expect(over(Some(Color::White), Reason::Abandoned));
    ema.expect(Event::Parted(Parting::Left));
    assert!(took < Duration::from_secs(1), "it took {took:?}");
    let start = Instant::now();
    drop(ema);
    assert!(start.elapsed() < Duration::from_secs(1));
    let start = Instant::now();
    drop(Player::new("Klára"));
    assert!(start.elapsed() < Duration::from_millis(100), "it never touched the network");
}

/// Another program on the local network that says whatever it likes.
struct Stranger {
    runtime: tokio::runtime::Runtime,
    key: SecretKey,
    port: Port,
    news: tokio::sync::mpsc::Receiver<News>,
}

impl Stranger {
    fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let key = SecretKey::generate();
        let (post, news) = tokio::sync::mpsc::channel(64);
        let port = runtime.block_on(Port::nearby(service(), &key, "0Stranger".into(), &post)).unwrap();
        Self { runtime, key, port, news }
    }

    /// Waits until both see each other. Ema often sees us first, and we cannot call her before we know where she is.
    fn meets(&mut self, ema: &mut Player) {
        ema.sees(self.key.public(), |n| n.name == "Stranger");
        let look = async { while !matches!(self.news.recv().await, Some(News::Seen(p, _)) if p == ema.id()) {} };
        self.runtime.block_on(async { tokio::time::timeout(PATIENCE, look).await }).expect("we see Ema");
    }

    fn says(&self, to: PeerId, hello: Msg) -> Result<(Opened, Msg), NoGame> {
        let pauses = [0, 1000, 1000].map(Duration::from_millis);
        self.runtime.block_on(dial(self.port.ep.clone(), Way::Nearby, to, hello, pauses.into_iter()))
    }

    fn wants(&self, to: PeerId, want: Want) -> Result<(Opened, Msg), NoGame> {
        self.says(to, Msg::Hello { v: VERSION, name: "Stranger".into(), child: false, want })
    }
}

#[test]
fn a_program_that_breaks_the_rules_is_sent_away() {
    let mut ema = Player::new("Ema");
    ema.send(Command::Nearby(true));
    let mut stranger = Stranger::new();
    stranger.meets(&mut ema);
    let call = || Want::Call { terms: (&Terms { control: None, ..terms() }).into() };
    let illegal = Msg::Move { round: 1, len: 0, uci: "e2e5".into(), thought_ms: 0, left_ms: None, offer: false };
    let too_early = Msg::Move { round: 1, len: 4, uci: "e2e4".into(), thought_ms: 0, left_ms: None, offer: false };
    for bad in [illegal, too_early, Msg::Accept, Msg::Hello { v: 1, name: String::new(), child: false, want: call() }] {
        let (mut opened, answer) = stranger.wants(ema.id(), call()).unwrap();
        assert!(matches!(answer, Msg::Welcome { .. }), "{answer:?}");
        ema.invited();
        ema.send(Command::Accept);
        ema.started();
        stranger.runtime.block_on(async {
            assert_eq!(opened.hear().await, Msg::Accept);
            opened.tell(&bad).await;
            assert_eq!(opened.hear().await, Msg::Refuse { why: Refusal::Rules }, "{bad:?}");
        });
        ema.expect(Event::Parted(Parting::Mismatch));
    }
}

#[test]
fn strangers_get_nothing_without_an_invitation() {
    let mut ema = Player::new("Ema");
    ema.send(Command::Nearby(true));
    let mut stranger = Stranger::new();
    stranger.meets(&mut ema);
    let refused = |want: Want| match stranger.wants(ema.id(), want) {
        Ok((_, Msg::Refuse { why })) => why,
        other => panic!("{:?}", other.map(|(_, m)| m)),
    };
    assert_eq!(refused(Want::Join { secret: "0123456789ABCDEF".into() }), Refusal::NotInvited);
    assert_eq!(refused(Want::Resume { meeting: "1".into() }), Refusal::Gone);
    let mut bad = crate::message::WireTerms::from(&terms());
    bad.fen = "8/8/8/8/8/8/8/8 w - - 0 1".into();
    assert_eq!(refused(Want::Call { terms: bad }), Refusal::Terms);
    // Not even a greeting.
    assert!(stranger.says(ema.id(), Msg::Bye).is_err());
    // Who is not visible is not there.
    ema.send(Command::Nearby(false));
    std::thread::sleep(Duration::from_millis(500));
    let ep = stranger.port.ep.clone();
    let call = async { tokio::time::timeout(Duration::from_secs(3), ep.connect(ema.id(), ALPN)).await };
    assert!(!matches!(stranger.runtime.block_on(call), Ok(Ok(_))));
}

#[test]
fn asking_whether_somebody_is_there_does_not_ring() {
    let (mut ema, mut jonas) = neighbours(profile("Ema"), profile("Jonas"));
    let mut stranger = Stranger::new();
    stranger.meets(&mut ema);
    let answer = |stranger: &Stranger, to| stranger.wants(to, Want::Look).map(|(_, m)| m).unwrap();
    assert_eq!(answer(&stranger, ema.id()), Msg::Here { busy: false });
    ema.nothing(|e| matches!(e, Event::Invited { .. } | Event::Friend(..)));
    // It works while somebody is being asked, and changes nothing for them.
    jonas.send(Command::Call { peer: ema.id(), terms: terms() });
    ema.invited();
    assert_eq!(answer(&stranger, ema.id()), Msg::Here { busy: true });
    ema.send(Command::Accept);
    ema.started();
    jonas.started();
    assert_eq!(answer(&stranger, ema.id()), Msg::Here { busy: true });
    play(&mut jonas, &mut ema, "e2e4 e7e5");
    ema.send(Command::Block(stranger.key.public()));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(answer(&stranger, ema.id()), Msg::Refuse { why: Refusal::Declined });
}

/// Without our relay there is no game over the internet, and nobody else is asked for help (D-061).
#[test]
fn no_other_server_helps_out() {
    let (post, _news) = tokio::sync::mpsc::channel(64);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let nowhere: iroh::RelayUrl = "https://127.0.0.1:9".parse().unwrap();
        let port = Port::internet(nowhere.clone(), &SecretKey::generate(), &profile("Ema"), &post).await.unwrap();
        assert!(!online(&port.ep, Duration::from_secs(5)).await);
        assert!(port.ep.addr().relay_urls().all(|r| *r == nowhere));
        assert!(port.ep.address_lookup().unwrap().is_empty());
    });
}

#[test]
fn a_program_with_another_protocol_is_recognised() {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let ep = runtime.block_on(async {
        let ep = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .alpns(vec![b"pawntale/99".to_vec()])
            .bind()
            .await
            .unwrap();
        ep.set_user_data_for_address_lookup(Some("0Future".parse().unwrap()));
        let mdns = MdnsAddressLookup::builder().service_name(service()).build(ep.id()).unwrap();
        ep.address_lookup().unwrap().add(mdns);
        ep
    });
    let answer = ep.clone();
    runtime.spawn(async move {
        while let Some(i) = answer.accept().await {
            let _ = i.await;
        }
    });
    let mut ema = Player::new("Ema");
    ema.send(Command::Nearby(true));
    ema.sees(ep.id(), |_| true);
    ema.send(Command::Call { peer: ep.id(), terms: terms() });
    ema.expect(Event::NoGame(NoGame::OtherVersion));
    assert_eq!(ALPN, b"pawntale/1");
}

#[test]
fn a_hidden_address_opens_no_direct_way() {
    let (post, _news) = tokio::sync::mpsc::channel(64);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        // A relay that does not exist, so that this test needs no internet.
        let nowhere: iroh::RelayUrl = "https://127.0.0.1:9".parse().unwrap();
        let sockets = async |child, hide_address| {
            let p = Profile { name: "Ema".into(), child, hide_address };
            let port = Port::internet(nowhere.clone(), &SecretKey::generate(), &p, &post).await.unwrap();
            let addresses = port.ep.addr().ip_addrs().count();
            (port.ep.bound_sockets().len(), addresses)
        };
        assert_eq!(sockets(true, false).await, (0, 0));
        assert_eq!(sockets(false, true).await, (0, 0));
        assert_ne!(sockets(false, false).await.0, 0);
    });
}

#[test]
fn calling_ourselves_is_not_possible() {
    let mut ema = Player::new("Ema");
    ema.send(Command::Call { peer: ema.id(), terms: terms() });
    ema.expect(Event::NoGame(NoGame::Yourself));
}

// Over the internet.

/// The first one invites and plays White.
fn meet_online(a: Profile, b: Profile) -> (Player, Player, String) {
    let (mut a, mut b) = (Player::with(a, || {}), Player::with(b, || {}));
    let start = Instant::now();
    a.send(Command::Invite(terms()));
    let text = a.wait("the invitation", |e| if let Event::Invitation(i) = e { Some(i.to_string()) } else { None });
    let ready = start.elapsed();
    b.send(Command::Join(parse_invitation(&text).unwrap()));
    let (by, offered, me) = b.invited();
    println!("invitation after {ready:?}, connected after {:?}: {text}", start.elapsed() - ready);
    assert_eq!((by.peer, offered, me), (a.id(), terms(), Color::Black));
    b.send(Command::Accept);
    assert_eq!((a.started().1, b.started().1), (Color::White, Color::Black));
    (a, b, text)
}

#[test]
#[ignore = "needs the internet"]
fn internet_game_with_an_invitation() {
    let (mut ema, mut jonas, text) = meet_online(profile("Ema"), profile("Jonas"));
    play(&mut ema, &mut jonas, MATE);
    jonas.expect(over(Some(Color::White), Reason::Checkmate));
    // The invitation is used up, and nobody can guess another one.
    let mut klara = Player::new("Klára");
    klara.send(Command::Join(parse_invitation(&text).unwrap()));
    klara.expect(Event::NoGame(NoGame::Busy));
    jonas.send(Command::Leave);
    ema.expect(Event::Parted(Parting::Left));
    ema.send(Command::Invite(terms()));
    ema.wait("the invitation", |e| matches!(e, Event::Invitation(_)).then_some(()));
    klara.send(Command::Join(parse_invitation(&text).unwrap()));
    klara.expect(Event::NoGame(NoGame::NotInvited));
}

#[test]
#[ignore = "needs the internet"]
fn internet_game_of_two_children_through_a_relay() {
    let child = |name| Profile { child: true, ..profile(name) };
    let (mut ema, mut jonas, _) = meet_online(child("Ema"), child("Jonas"));
    play(&mut ema, &mut jonas, MATE);
    jonas.expect(over(Some(Color::White), Reason::Checkmate));
}

#[test]
#[ignore = "needs the internet"]
fn internet_game_where_only_one_side_hides_the_address() {
    let hidden = Profile { hide_address: true, ..profile("Ema") };
    let (mut ema, mut jonas, _) = meet_online(hidden.clone(), profile("Jonas"));
    play(&mut ema, &mut jonas, "e2e4 e7e5 g1f3");
    let (mut jonas, mut ema, _) = meet_online(profile("Jonas"), hidden);
    play(&mut jonas, &mut ema, "e2e4 e7e5 g1f3");
}

#[test]
#[ignore = "needs the internet"]
fn internet_uses_our_relay() {
    let (post, _news) = tokio::sync::mpsc::channel(64);
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    runtime.block_on(async {
        let start = Instant::now();
        let port = Port::internet(relay(), &SecretKey::generate(), &profile("Ema"), &post).await.unwrap();
        assert!(online(&port.ep, NO_INTERNET).await);
        println!("connected after {:?}", start.elapsed());
        // The relay tells us how others see us, which a direct connection needs.
        tokio::time::sleep(Duration::from_secs(3)).await;
        let addr = port.ep.addr();
        assert_eq!(addr.relay_urls().collect::<Vec<_>>(), [&relay()]);
        let public = |a: &std::net::SocketAddr| match a.ip() {
            std::net::IpAddr::V4(ip) => !ip.is_private() && !ip.is_loopback() && !ip.is_link_local(),
            std::net::IpAddr::V6(_) => false,
        };
        assert!(addr.ip_addrs().any(public), "{addr:?}");
    });
}

#[test]
#[ignore = "needs the internet"]
fn internet_friends_see_whether_we_are_there() {
    let new = |name| Player::with(Profile { hide_address: name == "Klára", ..profile(name) }, || {});
    let (mut ema, mut jonas, mut klara) = (new("Ema"), new("Jonas"), new("Klára"));
    let there = |ema: &mut Player, friend: PeerId, wanted: Presence| {
        let start = Instant::now();
        ema.wait(&format!("{wanted:?}"), |e| (*e == Event::Friend(friend, wanted)).then_some(()));
        println!("{wanted:?} after {:?}", start.elapsed());
    };
    // Klára does not remember Ema.
    ema.send(Command::Known(vec![jonas.id(), klara.id()]));
    jonas.send(Command::Known(vec![ema.id(), klara.id()]));
    klara.send(Command::Known(vec![jonas.id()]));
    for p in [&ema, &jonas, &klara] {
        p.send(Command::Reachable(true));
    }
    std::thread::sleep(Duration::from_secs(2));
    ema.send(Command::Watch(vec![jonas.id()]));
    there(&mut ema, jonas.id(), Presence::Here);
    ema.send(Command::Watch(vec![klara.id()]));
    there(&mut ema, klara.id(), Presence::Away);
    jonas.nothing(|e| matches!(e, Event::Invited { .. } | Event::Friend(..)));

    jonas.send(Command::Call { peer: klara.id(), terms: terms() });
    klara.invited();
    ema.send(Command::Watch(vec![jonas.id()]));
    there(&mut ema, jonas.id(), Presence::Playing);
    let gone = jonas.id();
    drop(jonas);
    there(&mut ema, gone, Presence::Away);
}

#[test]
#[ignore = "needs the internet"]
fn internet_call_from_a_remembered_player() {
    let (mut ema, mut jonas) = (Player::new("Ema"), Player::new("Jonas"));
    ema.send(Command::Reachable(true));
    std::thread::sleep(Duration::from_secs(5));
    jonas.send(Command::Call { peer: ema.id(), terms: terms() });
    jonas.expect(Event::NoGame(NoGame::NotInvited));
    ema.send(Command::Known(vec![jonas.id()]));
    std::thread::sleep(Duration::from_millis(200));
    jonas.send(Command::Call { peer: ema.id(), terms: terms() });
    assert_eq!(ema.invited().0.name, "Jonas");
    ema.send(Command::Accept);
    jonas.started();
    // The connection breaks and comes back over the internet, too.
    ema.send(Command::Cable(false));
    jonas.expect(Event::Interrupted);
    ema.send(Command::Cable(true));
    jonas.expect(Event::Resumed);
    ema.started();
    play(&mut jonas, &mut ema, "e2e4 e7e5");
}

#[test]
#[ignore = "needs the internet"]
fn internet_call_to_somebody_who_is_not_there() {
    let mut ema = Player::new("Ema");
    let start = Instant::now();
    ema.send(Command::Call { peer: SecretKey::generate().public(), terms: terms() });
    ema.expect(Event::NoGame(NoGame::NoAnswer));
    println!("gave up after {:?}", start.elapsed());
}
