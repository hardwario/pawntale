// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything that happens in the network's thread. The host decides, the tasks in `line` only carry messages.
use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};

use iroh::SecretKey;
use n0_future::task::AbortOnDropHandle;
use pawntale_core::shakmaty::Color;
use tokio::{sync::mpsc, task::JoinSet, time::timeout};

use crate::{
    Command, Event, Invitation, Neighbour, NoGame, NotSent, Opponent, Order, Outbox, Parting, PeerId, Presence,
    Profile, Say, Terms,
    line::{Bucket, Line, News, Opened, Port, Way, dial, online, relay, watch},
    message::{Ask, Fault, MAX_CHAT, MAX_NAME, Msg, Refusal, VERSION, Want, clean},
    table::Table,
};

/// How long somebody may think about an invitation. Until then nobody else can call.
const UNANSWERED: Duration = Duration::from_secs(120);
/// How long we try to reach our relay before we say that it does not work.
pub const NO_INTERNET: Duration = Duration::from_secs(20);
/// How long the app may have to wait for us when it closes.
const CLOSING: Duration = Duration::from_secs(2);
/// Chat messages: how many at once, and how many per second after that. We accept twice as many as we send.
const CHAT: (f32, f32) = (5.0, 1.0);

pub fn run(
    service: &'static str,
    key: SecretKey,
    profile: Profile,
    orders: mpsc::UnboundedReceiver<Order>,
    outbox: Outbox,
) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("the system can wait");
    runtime.block_on(async move {
        let (post, news) = mpsc::channel(64);
        Host::new(service, key, profile, outbox, post).work(orders, news).await;
    });
    runtime.shutdown_background();
}

struct Host {
    service: &'static str,
    key: SecretKey,
    id: PeerId,
    profile: Profile,
    outbox: Outbox,
    events: Vec<Event>,
    post: mpsc::Sender<News>,
    nearby: Option<Port>,
    internet: Option<Port>,
    closing: JoinSet<()>,
    visible: bool,
    reachable: bool,
    known: HashSet<PeerId>,
    /// The friends we ask whether they are there, and the task that does it.
    watched: Vec<PeerId>,
    watching: Option<AbortOnDropHandle<()>>,
    blocked: HashSet<PeerId>,
    neighbours: BTreeMap<PeerId, Neighbour>,
    /// An invitation that nobody has used yet.
    open: Option<(Invitation, Terms)>,
    talk: Option<Talk>,
    muted: bool,
    /// The last number given to an attempt or a line.
    number: u64,
    #[cfg(test)]
    cable: bool,
}

/// The one player we have to do with.
struct Talk {
    with: Opponent,
    way: Way,
    /// Whoever dialled first dials again if the connection is lost.
    dialler: bool,
    inviter: bool,
    /// The name of this meeting, to find it again after a lost connection.
    meeting: String,
    terms: Option<Terms>,
    stage: Stage,
    line: Option<Line>,
    dialling: Option<(u64, AbortOnDropHandle<()>)>,
    began: Instant,
    speaking: Bucket,
    hearing: Bucket,
}

enum Stage {
    Dialling,
    /// The other player is being asked.
    Ringing,
    /// Our player is being asked.
    Invited,
    Playing(Box<Table>),
}

impl Talk {
    fn new(peer: PeerId, way: Way, dialler: bool, stage: Stage) -> Self {
        Self {
            with: Opponent { peer, name: String::new(), child: false },
            way,
            dialler,
            inviter: false,
            meeting: String::new(),
            terms: None,
            stage,
            line: None,
            dialling: None,
            began: Instant::now(),
            speaking: Bucket::new(CHAT.0, CHAT.1),
            hearing: Bucket::new(CHAT.0 * 2.0, CHAT.1 * 2.0),
        }
    }
}

fn reason(why: Refusal) -> NoGame {
    match why {
        Refusal::Busy => NoGame::Busy,
        Refusal::Declined => NoGame::Declined,
        Refusal::NotInvited => NoGame::NotInvited,
        Refusal::Terms => NoGame::BadTerms,
        Refusal::NoAnswer | Refusal::Gone | Refusal::Rules | Refusal::Unknown => NoGame::NoAnswer,
    }
}

impl Host {
    fn new(
        service: &'static str,
        key: SecretKey,
        mut profile: Profile,
        outbox: Outbox,
        post: mpsc::Sender<News>,
    ) -> Self {
        profile.name = clean(&profile.name, MAX_NAME);
        Self {
            service,
            id: key.public(),
            key,
            profile,
            outbox,
            events: vec![],
            post,
            nearby: None,
            internet: None,
            closing: JoinSet::new(),
            visible: false,
            reachable: false,
            known: HashSet::new(),
            watched: vec![],
            watching: None,
            blocked: HashSet::new(),
            neighbours: BTreeMap::new(),
            open: None,
            talk: None,
            muted: false,
            number: 0,
            #[cfg(test)]
            cable: true,
        }
    }

    async fn work(mut self, mut orders: mpsc::UnboundedReceiver<Order>, mut news: mpsc::Receiver<News>) {
        loop {
            let alarm = self.alarm();
            let ring = tokio::time::sleep_until(alarm.unwrap_or_else(Instant::now).into());
            tokio::select! {
                order = orders.recv() => match order {
                    Some((command, seen)) => self.obey(command, seen).await,
                    None => break,
                },
                Some(n) = news.recv() => self.hear(n),
                () = ring, if alarm.is_some() => self.ring(),
            }
            self.tidy();
            self.outbox.put(&mut self.events);
        }
        // The app is closing.
        self.leave();
        (self.visible, self.reachable, self.open) = (false, false, None);
        self.tidy();
        let _ = timeout(CLOSING, async { while self.closing.join_next().await.is_some() {} }).await;
    }

    fn tell(&mut self, e: Event) {
        self.events.push(e);
    }

    fn fail(&mut self, why: NoGame) {
        self.talk = None;
        self.tell(Event::NoGame(why));
    }

    fn part(&mut self, how: Parting) {
        self.talk = None;
        self.tell(Event::Parted(how));
    }

    fn port(&mut self, way: Way) -> Option<&mut Port> {
        match way {
            Way::Nearby => self.nearby.as_mut(),
            Way::Internet => self.internet.as_mut(),
        }
    }

    async fn open_port(&mut self, way: Way) -> bool {
        if self.port(way).is_none() {
            match way {
                Way::Nearby => self.nearby = Port::nearby(self.service, &self.key, self.sign(), &self.post).await,
                Way::Internet => self.internet = Port::internet(relay(), &self.key, &self.profile, &self.post).await,
            }
        }
        self.port(way).is_some()
    }

    /// What others see on the local network: whether we are busy (0 or 1), then the name.
    fn sign(&self) -> String {
        format!("{}{}", u8::from(self.talk.is_some()), self.profile.name)
    }

    /// Closes what nobody needs any more and keeps the sign up to date.
    fn tidy(&mut self) {
        let way = self.talk.as_ref().map(|t| t.way);
        let nearby = self.visible || way == Some(Way::Nearby);
        let internet = self.reachable || self.open.is_some() || way == Some(Way::Internet);
        let unused = [self.nearby.take_if(|_| !nearby), self.internet.take_if(|_| !internet)];
        for port in unused.into_iter().flatten() {
            self.closing.spawn(port.close());
        }
        let sign = self.sign();
        match &mut self.nearby {
            Some(port) => port.show(sign),
            None => self.neighbours.clear(),
        }
        for port in [&mut self.nearby, &mut self.internet].into_iter().flatten() {
            while port.lines.try_join_next().is_some() {}
        }
        while self.closing.try_join_next().is_some() {}
    }

    /// When something has to happen by itself.
    fn alarm(&self) -> Option<Instant> {
        let talk = self.talk.as_ref()?;
        match &talk.stage {
            Stage::Dialling => None,
            // The one who was asked says so first.
            Stage::Ringing => Some(talk.began + UNANSWERED + Duration::from_secs(10)),
            Stage::Invited => Some(talk.began + UNANSWERED),
            Stage::Playing(table) => talk.line.as_ref().and(table.claim_time_at()),
        }
    }

    fn ring(&mut self) {
        match self.talk.as_mut().map(|t| &mut t.stage) {
            Some(Stage::Playing(table)) => {
                table.remind(Instant::now());
                self.flush();
            }
            Some(Stage::Invited) => {
                self.last_word(Msg::Refuse { why: Refusal::NoAnswer });
                self.fail(NoGame::Withdrawn);
            }
            Some(Stage::Ringing) => {
                self.last_word(Msg::Bye);
                self.fail(NoGame::NoAnswer);
            }
            _ => {}
        }
    }

    // Commands.

    async fn obey(&mut self, command: Command, seen: u64) {
        let late = seen < self.outbox.turning_point;
        match command {
            Command::Nearby(yes) => {
                self.visible = yes && self.open_port(Way::Nearby).await;
                if self.visible {
                    // During a game with a neighbour we kept looking.
                    self.tell_neighbours();
                } else if yes {
                    self.tell(Event::NoNearby);
                }
            }
            Command::Reachable(yes) => {
                self.reachable = yes && self.open_port(Way::Internet).await;
            }
            Command::Known(peers) => self.known = peers.into_iter().collect(),
            Command::Watch(friends) => {
                self.watched = friends;
                let port = self.internet.as_ref().filter(|_| !self.watched.is_empty());
                self.watching = port.map(|Port { ep, .. }| {
                    let task = watch(ep.clone(), self.watched.clone(), self.hello(Want::Look), self.post.clone());
                    AbortOnDropHandle::new(tokio::spawn(task))
                });
            }
            Command::Block(peer) => {
                self.blocked.insert(peer);
                if self.talk.as_ref().is_some_and(|t| t.with.peer == peer) {
                    self.leave();
                }
                if self.neighbours.remove(&peer).is_some() {
                    self.tell_neighbours();
                }
            }
            Command::Unblock(peer) => {
                self.blocked.remove(&peer);
            }
            Command::Invite(terms) => self.invite(terms).await,
            Command::Join(invitation) => {
                let want = Want::Join { secret: invitation.secret() };
                self.call(invitation.peer, Way::Internet, want, None).await;
            }
            Command::Call { peer, terms } => {
                let way = if self.neighbours.contains_key(&peer) { Way::Nearby } else { Way::Internet };
                self.call(peer, way, Want::Call { terms: (&terms).into() }, Some(terms)).await;
            }
            Command::Cancel => {
                self.open = None;
                if !self.playing() {
                    self.leave();
                }
            }
            Command::Accept => {
                if let Some(talk) = self.talk.as_ref().filter(|t| matches!(t.stage, Stage::Invited)) {
                    if let Some(line) = &talk.line {
                        line.say(Msg::Accept);
                    }
                    self.begin();
                }
            }
            Command::Decline => {
                if self.talk.as_ref().is_some_and(|t| matches!(t.stage, Stage::Invited)) {
                    self.leave();
                }
            }
            Command::Leave => self.leave(),
            #[cfg(test)]
            Command::Cable(there) => self.plug(there),
            Command::Mute(yes) => self.muted = yes,
            Command::Say(say) => self.speak(say),
            // The app thinks of a position that is not there any more. The events on the way to it say so.
            _ if late => {}
            Command::Move { mv, thought, left } => self.table(|t, now| t.play(mv, thought, left, now)),
            Command::OfferDraw => self.table(|t, _| t.offer_draw()),
            Command::AnswerDraw(yes) => self.table(|t, _| t.answer_draw(yes)),
            Command::ClaimDraw => self.table(|t, _| t.claim_draw()),
            Command::Resign => self.table(|t, _| t.resign()),
            Command::TimeIsUp => self.table(|t, _| t.time_is_up()),
            Command::ClaimTime => self.table(|t, _| t.claim_time()),
            Command::AskTakeBack => self.table(|t, now| t.ask(Ask::TakeBack, now)),
            Command::AnswerTakeBack(yes) => self.table(|t, now| t.answer(Ask::TakeBack, yes, now)),
            Command::AskRematch => self.table(|t, now| t.ask(Ask::Rematch, now)),
            Command::AnswerRematch(yes) => self.table(|t, now| t.answer(Ask::Rematch, yes, now)),
        }
    }

    fn playing(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| matches!(t.stage, Stage::Playing(_)))
    }

    /// Does something at the table, if there is one.
    fn table(&mut self, f: impl FnOnce(&mut Table, Instant)) {
        if let Some(Talk { stage: Stage::Playing(table), .. }) = &mut self.talk {
            f(table, Instant::now());
            self.flush();
        }
    }

    /// Passes on what the table has to say. Without a connection its messages can go: the other side gets
    /// everything at once when it comes back.
    fn flush(&mut self) {
        let Some(Talk { stage: Stage::Playing(table), line, .. }) = &mut self.talk else { return };
        self.events.append(&mut table.events);
        let mut fine = true;
        for m in table.send.drain(..) {
            fine &= line.as_ref().is_none_or(|l| l.say(m));
        }
        if !fine {
            self.lost();
        }
    }

    async fn invite(&mut self, terms: Terms) {
        if self.talk.is_some() {
            return self.tell(Event::NoGame(NoGame::Busy));
        }
        if !self.open_port(Way::Internet).await {
            return self.tell(Event::NoGame(NoGame::NoInternet));
        }
        let invitation = Invitation::new(self.id);
        self.open = Some((invitation, terms));
        let (post, secret) = (self.post.clone(), invitation.secret());
        if let Some(Port { ep, .. }) = &self.internet {
            let ep = ep.clone();
            tokio::spawn(async move {
                let there = online(&ep, NO_INTERNET).await;
                let _ = post.send(News::Online(secret, there)).await;
            });
        }
    }

    async fn call(&mut self, peer: PeerId, way: Way, want: Want, terms: Option<Terms>) {
        if peer == self.id {
            return self.tell(Event::NoGame(NoGame::Yourself));
        }
        if self.talk.is_some() {
            return self.tell(Event::NoGame(NoGame::Busy));
        }
        if !self.open_port(way).await {
            return self.tell(Event::NoGame(if way == Way::Internet { NoGame::NoInternet } else { NoGame::NoAnswer }));
        }
        let mut talk = Talk::new(peer, way, true, Stage::Dialling);
        (talk.inviter, talk.terms) = (terms.is_some(), terms);
        self.talk = Some(talk);
        self.dial(want, [0, 1000, 2000].into_iter());
    }

    fn hello(&self, want: Want) -> Msg {
        Msg::Hello { v: VERSION, name: self.profile.name.clone(), child: self.profile.child, want }
    }

    /// Dials in the background, with these pauses (in milliseconds) before each attempt.
    fn dial(&mut self, want: Want, pauses: impl Iterator<Item = u64> + Send + 'static) {
        self.number += 1;
        let (number, post) = (self.number, self.post.clone());
        let hello = self.hello(want);
        let Some((peer, way)) = self.talk.as_ref().map(|t| (t.with.peer, t.way)) else { return };
        let Some(ep) = self.port(way).map(|p| p.ep.clone()) else { return };
        let task = tokio::spawn(async move {
            let result = dial(ep, way, peer, hello, pauses.map(Duration::from_millis)).await;
            let _ = post.send(News::Dialled(number, result)).await;
        });
        if let Some(talk) = &mut self.talk {
            talk.dialling = Some((number, AbortOnDropHandle::new(task)));
        }
    }

    fn redial(&mut self) {
        #[cfg(test)]
        if !self.cable {
            return;
        }
        if let Some(meeting) = self.talk.as_ref().filter(|t| t.dialler).map(|t| t.meeting.clone()) {
            let pauses = [500, 1000, 2000, 4000, 8000].into_iter().chain(std::iter::repeat(15_000));
            self.dial(Want::Resume { meeting }, pauses);
        }
    }

    /// Says something last and closes the line.
    fn last_word(&mut self, m: Msg) {
        if let Some(line) = self.talk.as_mut().and_then(|t| t.line.take()) {
            line.finish(m);
        }
    }

    /// Ends whatever there is with the other player.
    fn leave(&mut self) {
        let invited = self.talk.as_ref().is_some_and(|t| matches!(t.stage, Stage::Invited));
        self.last_word(if invited { Msg::Refuse { why: Refusal::Declined } } else { Msg::Bye });
        self.talk = None;
    }

    fn speak(&mut self, say: Say) {
        let say = match say {
            Say::Text(t) => Say::Text(clean(&t, MAX_CHAT)),
            other => other,
        };
        if say == Say::Text(String::new()) {
            return;
        }
        let Some(talk) = self.talk.as_mut().filter(|t| t.line.is_some() && matches!(t.stage, Stage::Playing(_))) else {
            return self.tell(Event::NotSent(say, NotSent::NoConnection));
        };
        if matches!(say, Say::Text(_)) && (self.profile.child || talk.with.child) {
            return self.tell(Event::NotSent(say, NotSent::OnlyPhrases));
        }
        if !talk.speaking.take() {
            return self.tell(Event::NotSent(say, NotSent::TooFast));
        }
        if let Some(line) = &talk.line
            && !line.say(Msg::Chat { say })
        {
            self.lost();
        }
    }

    // News from the tasks.

    fn hear(&mut self, news: News) {
        match news {
            News::Seen(peer, sign) => {
                if !self.blocked.contains(&peer) {
                    let mut chars = sign.chars();
                    let busy = chars.next() == Some('1');
                    let name = clean(chars.as_str(), MAX_NAME);
                    self.neighbours.insert(peer, Neighbour { peer, name, busy });
                    self.tell_neighbours();
                }
            }
            News::Gone(peer) => {
                if self.neighbours.remove(&peer).is_some() {
                    self.tell_neighbours();
                }
            }
            News::Looked(friend, presence) => self.friend(friend, presence),
            News::Online(secret, there) => {
                if let Some((invitation, _)) = self.open_with(&secret) {
                    if there {
                        self.tell(Event::Invitation(invitation));
                    } else {
                        self.open = None;
                        self.tell(Event::NoGame(NoGame::NoInternet));
                    }
                }
            }
            #[cfg(test)]
            News::Caller(..) if !self.cable => {}
            News::Caller(way, opened, hello) => self.caller(way, opened, hello),
            News::Dialled(number, result) => {
                if self.talk.as_ref().and_then(|t| t.dialling.as_ref()).is_some_and(|d| d.0 == number) {
                    self.dialled(result);
                }
            }
            News::Heard(number, result) => {
                if self.talk.as_ref().and_then(|t| t.line.as_ref()).is_some_and(|l| l.number == number) {
                    self.heard(result);
                }
            }
        }
    }

    /// The open invitation, if it has this secret.
    fn open_with(&self, secret: &str) -> Option<(Invitation, Terms)> {
        self.open.clone().filter(|(i, _)| i.secret() == secret)
    }

    fn friend(&mut self, friend: PeerId, presence: Presence) {
        if self.watched.contains(&friend) {
            self.tell(Event::Friend(friend, presence));
        }
    }

    fn tell_neighbours(&mut self) {
        if self.visible {
            let mut all: Vec<_> = self.neighbours.values().cloned().collect();
            all.sort_by_key(|n| n.name.to_lowercase());
            self.tell(Event::Nearby(all));
        }
    }

    fn line(&mut self, way: Way, opened: Opened) -> Option<Line> {
        self.number += 1;
        let (number, post) = (self.number, self.post.clone());
        Some(Line::new(number, opened, post, &mut self.port(way)?.lines))
    }

    /// Somebody calls. Decides whether we listen to them.
    fn caller(&mut self, way: Way, opened: Opened, hello: Msg) {
        let Msg::Hello { name, child, want, .. } = hello else { return };
        let peer = opened.conn.remote_id();
        let Some(line) = self.line(way, opened) else { return };
        let welcome = |host: &Self, meeting: &str, terms: Option<&Terms>| Msg::Welcome {
            v: VERSION,
            name: host.profile.name.clone(),
            child: host.profile.child,
            meeting: meeting.to_owned(),
            terms: terms.map(Into::into),
        };
        let refuse = |line: Line, why| line.finish(Msg::Refuse { why });

        if let Want::Resume { meeting } = &want {
            let same = self.talk.as_ref().is_some_and(|t| {
                !t.dialler && t.with.peer == peer && t.meeting == *meeting && matches!(t.stage, Stage::Playing(_))
            });
            if !same {
                return refuse(line, Refusal::Gone);
            }
            line.say(welcome(self, meeting, None));
            return self.resume(line);
        }
        if self.blocked.contains(&peer) {
            return refuse(line, Refusal::Declined);
        }
        let allowed = match way {
            Way::Nearby => self.visible,
            Way::Internet => self.known.contains(&peer),
        };
        if want == Want::Look {
            if !allowed {
                return refuse(line, Refusal::NotInvited);
            }
            line.finish(Msg::Here { busy: self.talk.is_some() });
            // Whoever asks is there, too.
            return self.friend(peer, Presence::Here);
        }
        // Two players who call each other at the same moment: one of the calls goes on.
        let crossing = self.talk.as_ref().is_some_and(|t| {
            t.with.peer == peer && t.inviter && t.dialler && matches!(t.stage, Stage::Dialling | Stage::Ringing)
        });
        if crossing && matches!(want, Want::Call { .. }) && peer < self.id {
            self.talk = None;
        }
        if self.talk.is_some() {
            return refuse(line, Refusal::Busy);
        }
        let mut talk = Talk::new(peer, way, false, Stage::Invited);
        (talk.with.name, talk.with.child) = (name, child);
        talk.meeting = format!("{:016x}", getrandom::u64().expect("the system has random numbers"));
        match want {
            Want::Call { terms } => {
                if !allowed {
                    return refuse(line, Refusal::NotInvited);
                }
                let Some(terms) = terms.read() else { return refuse(line, Refusal::Terms) };
                line.say(welcome(self, &talk.meeting, None));
                self.tell(Event::Invited { by: talk.with.clone(), me: !terms.inviter, terms: terms.clone() });
                talk.terms = Some(terms);
            }
            Want::Join { secret } => {
                let Some((_, terms)) = self.open_with(&secret) else {
                    return refuse(line, Refusal::NotInvited);
                };
                // It works once, whatever comes of it.
                self.open = None;
                line.say(welcome(self, &talk.meeting, Some(&terms)));
                self.tell(Event::Ringing(talk.with.clone()));
                (talk.stage, talk.inviter, talk.terms) = (Stage::Ringing, true, Some(terms));
            }
            Want::Resume { .. } | Want::Look => return,
        }
        talk.line = Some(line);
        self.talk = Some(talk);
        self.muted = false;
    }

    fn dialled(&mut self, result: Result<(Opened, Msg), NoGame>) {
        let Some(talk) = &mut self.talk else { return };
        let (way, playing) = (talk.way, matches!(talk.stage, Stage::Playing(_)));
        talk.dialling = None;

        match result {
            Ok((opened, Msg::Welcome { name, child, meeting, terms, .. })) => {
                let Some(line) = self.line(way, opened) else { return };
                if playing {
                    return self.resume(line);
                }
                let Some(talk) = &mut self.talk else { return };
                (talk.with.name, talk.with.child, talk.meeting) = (name, child, meeting);
                (talk.line, talk.began) = (Some(line), Instant::now());
                self.muted = false;
                if talk.inviter {
                    talk.stage = Stage::Ringing;
                    let with = talk.with.clone();
                    return self.tell(Event::Ringing(with));
                }
                talk.stage = Stage::Invited;
                talk.terms = terms.and_then(|t| t.read());
                if let Some(terms) = talk.terms.clone() {
                    let by = talk.with.clone();
                    self.tell(Event::Invited { by, me: !terms.inviter, terms });
                } else {
                    self.last_word(Msg::Refuse { why: Refusal::Terms });
                    self.fail(NoGame::BadTerms);
                }
            }
            Ok((_, Msg::Refuse { .. })) if playing => self.part(Parting::Gone),
            Ok((_, Msg::Refuse { why })) => self.fail(reason(why)),
            _ if playing => self.redial(),
            Ok(_) => self.fail(NoGame::OtherVersion),
            Err(why) => self.fail(why),
        }
    }

    fn begin(&mut self) {
        let Some(talk) = &mut self.talk else { return };
        let Some(terms) = talk.terms.clone() else { return };
        let me: Color = if talk.inviter { terms.inviter } else { !terms.inviter };
        talk.stage = Stage::Playing(Box::new(Table::new(talk.with.clone(), terms, me, Instant::now())));
        self.open = None;
        self.flush();
    }

    fn lost(&mut self) {
        let Some(talk) = &mut self.talk else { return };
        talk.line = None;
        match talk.stage {
            Stage::Dialling => {}
            Stage::Ringing => self.fail(NoGame::NoAnswer),
            Stage::Invited => self.fail(NoGame::Withdrawn),
            Stage::Playing(_) => {
                self.tell(Event::Interrupted);
                self.redial();
            }
        }
    }

    fn resume(&mut self, line: Line) {
        let Some(Talk { stage: Stage::Playing(table), line: old, .. }) = &mut self.talk else { return };
        table.resumed(Instant::now());
        line.say(table.state());
        // The other side can notice a lost connection before we do.
        if old.replace(line).is_none() {
            self.tell(Event::Resumed);
        }
    }

    fn heard(&mut self, result: Result<Msg, Fault>) {
        let Some(talk) = &mut self.talk else { return };
        let msg = match result {
            Ok(Msg::Unknown) => return,
            Ok(msg) => msg,
            Err(Fault::Lost) => return self.lost(),
            Err(Fault::Nonsense) => return self.mismatch(),
        };
        // After a last word from the other side the line can close.
        if matches!(msg, Msg::Bye | Msg::Refuse { .. })
            && let Some(line) = talk.line.take()
        {
            line.hang_up();
        }
        match (&mut talk.stage, msg) {
            (Stage::Ringing, Msg::Accept) => self.begin(),
            (Stage::Ringing, Msg::Refuse { why }) => self.fail(reason(why)),
            (Stage::Ringing, Msg::Bye) => self.fail(NoGame::Declined),
            (Stage::Invited, Msg::Bye | Msg::Refuse { .. }) => self.fail(NoGame::Withdrawn),
            (Stage::Playing(table), Msg::Bye) => {
                table.they_left();
                self.flush();
                self.part(Parting::Left);
            }
            (Stage::Playing(_), Msg::Refuse { .. }) => self.part(Parting::Mismatch),
            (Stage::Playing(_), Msg::Chat { say }) => {
                let text = matches!(say, Say::Text(_));
                let allowed = !(text && (self.profile.child || talk.with.child)) && say != Say::Text(String::new());
                if talk.hearing.take() && allowed && !self.muted {
                    self.tell(Event::Said(say));
                }
            }
            (Stage::Playing(table), msg) => {
                let fine = table.receive(msg, Instant::now()).is_ok();
                self.flush();
                if !fine {
                    self.mismatch();
                }
            }
            _ => self.mismatch(),
        }
    }

    /// The other program does something that we cannot follow. There is no way to go on with this game.
    fn mismatch(&mut self) {
        let playing = self.playing();
        self.last_word(Msg::Refuse { why: Refusal::Rules });
        if playing { self.part(Parting::Mismatch) } else { self.fail(NoGame::NoAnswer) }
    }

    #[cfg(test)]
    fn plug(&mut self, there: bool) {
        self.cable = there;
        if there && self.talk.as_ref().is_some_and(|t| t.line.is_none()) {
            self.redial();
        }
        if !there && let Some(line) = self.talk.as_mut().and_then(|t| t.line.take()) {
            line.hang_up();
            self.lost();
        }
    }
}
