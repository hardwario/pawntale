// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Connections: opening endpoints, dialling, the greeting, and sending and receiving in the background.
use std::time::{Duration, Instant};

use iroh::{
    Endpoint, EndpointAddr, RelayMode, RelayUrl, SecretKey,
    dns::DnsResolver,
    endpoint::{
        ConnectError, ConnectingError, Connection, ConnectionError, Incoming, PortmapperConfig, QuicTransportConfig,
        RecvStream, SendStream, TransportErrorCode, presets,
    },
};
use n0_future::task::AbortOnDropHandle;
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{sleep, timeout},
};

use crate::{
    NoGame, PeerId, Presence, Profile,
    message::{ALPN, Fault, Msg, read, write},
    neighbourhood::Neighbourhood,
};

/// The only server that Pawntale uses (D-061). It belongs to HARDWARIO and is described in the folder `relay`. Everybody
/// is connected to it, so a player is found there and no other server has to know where they are.
const RELAY: &str = "https://relay.pawntale.org";
/// The pause before we ask our friends again whether they are there.
const LOOK_AGAIN: Duration = Duration::from_secs(10);
const CONNECT: Duration = Duration::from_secs(10);
/// Everybody is at the same relay, so whoever is there answers quickly.
const CONNECT_FAR: Duration = Duration::from_secs(5);
const GREETING: Duration = Duration::from_secs(10);
/// How long a connection may be silent before it counts as lost. Both sides show a sign of life every five seconds.
const SILENCE: Duration = Duration::from_secs(12);
/// How long the last words may take.
const GOODBYE: Duration = Duration::from_secs(2);
/// Nobody plays or talks this fast. (how many messages at once, how many per second)
const FLOOD: (f32, f32) = (200.0, 50.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Nearby,
    Internet,
}

/// What the background tasks report.
pub enum News {
    /// Somebody called and greeted us.
    Caller(Way, Opened, Msg),
    /// The result of our attempt with this number: the answer to our greeting.
    Dialled(u64, Result<(Opened, Msg), NoGame>),
    /// From the line with this number.
    Heard(u64, Result<Msg, Fault>),
    /// Whether the internet endpoint has reached our relay, for the invitation with this secret.
    Online(String, bool),
    /// Somebody nearby, with the sign they show.
    Seen(PeerId, String),
    Gone(PeerId),
    /// Whether a friend is there.
    Looked(PeerId, Presence),
}

pub struct Opened {
    pub conn: Connection,
    tx: SendStream,
    rx: RecvStream,
}

#[cfg(test)]
impl Opened {
    pub async fn tell(&mut self, m: &Msg) {
        write(&mut self.tx, m).await.unwrap();
    }

    pub async fn hear(&mut self) -> Msg {
        timeout(GREETING, read(&mut self.rx)).await.expect("an answer").unwrap()
    }
}

/// Allows something so many times at once, and then so many times per second.
pub struct Bucket {
    level: f32,
    most: f32,
    per_second: f32,
    at: Instant,
}

impl Bucket {
    pub fn new(most: f32, per_second: f32) -> Self {
        Self { level: most, most, per_second, at: Instant::now() }
    }

    pub fn take(&mut self) -> bool {
        self.level = (self.level + self.at.elapsed().as_secs_f32() * self.per_second).min(self.most);
        self.at = Instant::now();
        let enough = self.level >= 1.0;
        if enough {
            self.level -= 1.0;
        }
        enough
    }
}

/// One endpoint with everything that belongs to it.
pub struct Port {
    pub ep: Endpoint,
    /// Tasks that send. They have to finish before the endpoint closes, or the last words get lost.
    pub lines: JoinSet<()>,
    tasks: Vec<AbortOnDropHandle<()>>,
    /// What others see on the local network.
    sign: String,
}

pub fn relay() -> RelayUrl {
    RELAY.parse().expect("the address is valid")
}

fn transport() -> QuicTransportConfig {
    let silence = SILENCE.try_into().expect("a few seconds are possible");
    QuicTransportConfig::builder().max_idle_timeout(Some(silence)).build()
}

impl Port {
    /// For the local network only: no relay, no lookup server and no questions to the router.
    pub async fn nearby(service: &str, key: &SecretKey, sign: String, post: &mpsc::Sender<News>) -> Option<Self> {
        let ep = Endpoint::builder(presets::Minimal)
            .secret_key(key.clone())
            .alpns(vec![ALPN.to_vec()])
            .transport_config(transport())
            .relay_mode(RelayMode::Disabled)
            .portmapper_config(PortmapperConfig::Disabled)
            .bind()
            .await
            .ok()?;
        ep.set_user_data_for_address_lookup(sign.clone().try_into().ok());
        let (neighbourhood, mut sightings) = Neighbourhood::new(service, ep.id())?;
        ep.address_lookup().ok()?.add(neighbourhood);
        let news = post.clone();
        let look = tokio::spawn(async move {
            while let Some((peer, sign)) = sightings.recv().await {
                let n = sign.map_or(News::Gone(peer), |sign| News::Seen(peer, sign));
                if news.send(n).await.is_err() {
                    break;
                }
            }
        });
        Some(Self::new(ep, Way::Nearby, post, vec![look], sign))
    }

    pub async fn internet(
        relay: RelayUrl,
        key: &SecretKey,
        profile: &Profile,
        post: &mpsc::Sender<News>,
    ) -> Option<Self> {
        // The preset has no servers in it. The name servers are those of the system, and never any others.
        let mut b = Endpoint::builder(presets::Minimal)
            .secret_key(key.clone())
            .alpns(vec![ALPN.to_vec()])
            .transport_config(transport())
            .dns_resolver(DnsResolver::builder().with_system_defaults().disable_fallback().build())
            .relay_mode(RelayMode::custom([relay]));
        if profile.child || profile.hide_address {
            // Without a direct way there is no address that the other player could see.
            b = b.clear_ip_transports().portmapper_config(PortmapperConfig::Disabled);
        }
        let ep = b.bind().await.ok()?;
        Some(Self::new(ep, Way::Internet, post, vec![], String::new()))
    }

    fn new(
        ep: Endpoint,
        way: Way,
        post: &mpsc::Sender<News>,
        tasks: Vec<tokio::task::JoinHandle<()>>,
        sign: String,
    ) -> Self {
        let answer = tokio::spawn(answer(ep.clone(), way, post.clone()));
        let tasks = tasks.into_iter().chain([answer]).map(AbortOnDropHandle::new).collect();
        Self { ep, lines: JoinSet::new(), tasks, sign }
    }

    pub fn show(&mut self, sign: String) {
        if self.sign != sign {
            self.ep.set_user_data_for_address_lookup(sign.clone().try_into().ok());
            self.sign = sign;
        }
    }

    pub async fn close(mut self) {
        self.tasks.clear();
        let _ = timeout(GOODBYE, async { while self.lines.join_next().await.is_some() {} }).await;
        let _ = timeout(GOODBYE, self.ep.close()).await;
    }
}

/// Answers calls until the endpoint closes.
async fn answer(ep: Endpoint, way: Way, post: mpsc::Sender<News>) {
    let mut greetings = JoinSet::new();
    while let Some(incoming) = ep.accept().await {
        while greetings.try_join_next().is_some() {}
        // Nobody has this many friends calling at once.
        if greetings.len() >= 16 {
            incoming.refuse();
            continue;
        }
        let post = post.clone();
        greetings.spawn(async move {
            if let Ok(Some((opened, hello))) = timeout(GREETING, greet(incoming)).await {
                let _ = post.send(News::Caller(way, opened, hello)).await;
            }
        });
    }
}

async fn greet(incoming: Incoming) -> Option<(Opened, Msg)> {
    let conn = incoming.accept().ok()?.await.ok()?;
    let (tx, mut rx) = conn.accept_bi().await.ok()?;
    let hello = read(&mut rx).await.ok()?;
    Some((Opened { conn, tx, rx }, hello))
}

/// Whether the other side only knows other versions of our protocol.
fn other_version(e: &ConnectError) -> bool {
    let source = match e {
        ConnectError::Connection { source, .. } => source,
        ConnectError::Connecting { source: ConnectingError::ConnectionError { source, .. }, .. } => source,
        _ => return false,
    };
    // The number of the TLS alert "no application protocol".
    matches!(source, ConnectionError::ConnectionClosed(c) if c.error_code == TransportErrorCode::crypto(120))
}

async fn dial_once(ep: &Endpoint, way: Way, to: PeerId, hello: &Msg) -> Result<(Opened, Msg), NoGame> {
    let (mut to, mut patience) = (EndpointAddr::new(to), CONNECT);
    if way == Way::Internet {
        if !online(ep, CONNECT_FAR).await {
            return Err(NoGame::NoAnswer);
        }
        (to, patience) = (to.with_relay_url(relay()), CONNECT_FAR);
    }
    let conn = match timeout(patience, ep.connect(to, ALPN)).await {
        Ok(Ok(conn)) => conn,
        Ok(Err(e)) if other_version(&e) => return Err(NoGame::OtherVersion),
        _ => return Err(NoGame::NoAnswer),
    };
    let greeting = async {
        let (mut tx, mut rx) = conn.open_bi().await.ok()?;
        write(&mut tx, hello).await.ok()?;
        let reply = read(&mut rx).await.ok()?;
        Some((tx, rx, reply))
    };
    match timeout(GREETING, greeting).await {
        Ok(Some((tx, rx, reply))) => Ok((Opened { conn, tx, rx }, reply)),
        _ => Err(NoGame::NoAnswer),
    }
}

/// Tries again after each pause until somebody answers.
pub async fn dial(
    ep: Endpoint,
    way: Way,
    to: PeerId,
    hello: Msg,
    pauses: impl Iterator<Item = Duration>,
) -> Result<(Opened, Msg), NoGame> {
    for pause in pauses {
        sleep(pause).await;
        match dial_once(&ep, way, to, &hello).await {
            Err(NoGame::NoAnswer) => {}
            result => return result,
        }
    }
    let alone = way == Way::Internet && !online(&ep, Duration::from_millis(10)).await;
    Err(if alone { NoGame::NoInternet } else { NoGame::NoAnswer })
}

/// Asks these players whether they are there, until the task is stopped.
pub async fn watch(ep: Endpoint, friends: Vec<PeerId>, hello: Msg, post: mpsc::Sender<News>) {
    ep.online().await;
    loop {
        let mut asked = JoinSet::new();
        for &friend in &friends {
            let (ep, hello) = (ep.clone(), hello.clone());
            asked.spawn(async move { (friend, look(&ep, friend, &hello).await) });
        }
        while let Some(answer) = asked.join_next().await {
            let Ok((friend, presence)) = answer else { continue };
            if post.send(News::Looked(friend, presence)).await.is_err() {
                return;
            }
        }
        sleep(LOOK_AGAIN).await;
    }
}

async fn look(ep: &Endpoint, friend: PeerId, hello: &Msg) -> Presence {
    match dial_once(ep, Way::Internet, friend, hello).await {
        Ok((opened, Msg::Here { busy })) => {
            opened.conn.close(0u32.into(), b"bye");
            if busy { Presence::Playing } else { Presence::Here }
        }
        _ => Presence::Away,
    }
}

pub async fn online(ep: &Endpoint, patience: Duration) -> bool {
    timeout(patience, ep.online()).await.is_ok()
}

/// A connection after the greeting.
pub struct Line {
    pub number: u64,
    conn: Connection,
    tx: mpsc::Sender<Msg>,
    _reader: AbortOnDropHandle<()>,
}

impl Line {
    pub fn new(number: u64, opened: Opened, post: mpsc::Sender<News>, lines: &mut JoinSet<()>) -> Self {
        let Opened { conn, tx, rx } = opened;
        let (send, queue) = mpsc::channel(64);
        lines.spawn(speak(conn.clone(), tx, queue));
        let reader = AbortOnDropHandle::new(tokio::spawn(listen(number, rx, post)));
        Self { number, conn, tx: send, _reader: reader }
    }

    /// Returns false if the other side does not take our messages any more.
    pub fn say(&self, m: Msg) -> bool {
        self.tx.try_send(m).is_ok()
    }

    /// Says a last word. It still goes out after this.
    pub fn finish(self, last: Msg) {
        self.say(last);
    }

    /// Closes at once, because the other side has said its last word.
    pub fn hang_up(self) {
        self.conn.close(0u32.into(), b"bye");
    }
}

async fn speak(conn: Connection, mut tx: SendStream, mut queue: mpsc::Receiver<Msg>) {
    while let Some(m) = queue.recv().await {
        if write(&mut tx, &m).await.is_err() {
            break;
        }
    }
    // The other side closes the connection when it has read everything.
    if tx.finish().is_ok() {
        let _ = timeout(GOODBYE, conn.closed()).await;
    }
    conn.close(0u32.into(), b"bye");
}

async fn listen(number: u64, mut rx: RecvStream, post: mpsc::Sender<News>) {
    let mut patience = Bucket::new(FLOOD.0, FLOOD.1);
    loop {
        let heard = match read(&mut rx).await {
            Ok(_) if !patience.take() => Err(Fault::Nonsense),
            heard => heard,
        };
        let over = heard.is_err();
        if post.send(News::Heard(number, heard)).await.is_err() || over {
            break;
        }
    }
}
