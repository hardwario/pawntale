// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prototype T-011: find a player on the local network, or connect over the internet, and play.
//!
//!   net nearby --name Ema                  wait and list players on the local network
//!   net nearby --name Jonas --invite Ema   invite a player by name
//!   net host --name Ema                    create an invitation for the internet
//!   net join <invitation> --name Jonas     accept it
//!
//! Options: --auto plays a scripted game and exits, --relay-only never opens a direct connection,
//! --cheat sends an illegal move.
mod game;

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use game::{Game, MAX_NAME, Msg, VERSION, clean, plausible, recv, send};
use iroh::{
    Endpoint, EndpointAddr,
    endpoint::{Connection, RecvStream, SendStream, presets},
    endpoint_info::UserData,
};
use iroh_mdns_address_lookup::{DiscoveryEvent, MdnsAddressLookup};
use iroh_tickets::endpoint::EndpointTicket;
use n0_future::StreamExt;
use shakmaty::Color;
use tokio::{io::AsyncBufReadExt, sync::mpsc, time::timeout};

const ALPN: &[u8] = b"pawntale/prototype/1";
const SCRIPT: &str = "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5 c3b5 c6b5 c4b5 b8d7 e1c1 a8d8 d1d7 d8d7 h1d1 e7e6 b5d7 f6d7 b3b8 d7b8 d1d8";

struct Args {
    mode: String,
    ticket: Option<String>,
    name: String,
    invite: Option<String>,
    auto: bool,
    cheat: bool,
    relay_only: bool,
}

fn args() -> Result<Args> {
    let mut a = Args { mode: String::new(), ticket: None, name: "Player".into(), invite: None, auto: false, cheat: false, relay_only: false };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--name" => a.name = clean(&it.next().context("--name needs a value")?, MAX_NAME),
            "--invite" => a.invite = Some(it.next().context("--invite needs a name")?),
            "--auto" => a.auto = true,
            "--cheat" => a.cheat = true,
            "--relay-only" => a.relay_only = true,
            _ if a.mode.is_empty() => a.mode = x,
            _ if a.ticket.is_none() => a.ticket = Some(x),
            _ => bail!("unknown option {x}"),
        }
    }
    Ok(a)
}

#[tokio::main]
async fn main() -> Result<()> {
    let a = args()?;
    match a.mode.as_str() {
        "nearby" => nearby(a).await,
        "host" | "join" => internet(a).await,
        _ => bail!("use: net nearby | host | join <invitation>, see the top of main.rs"),
    }
}

/// Local network only: no relay, no lookup server, nothing leaves the network.
async fn nearby(a: Args) -> Result<()> {
    let ep = Endpoint::builder(presets::Minimal).alpns(vec![ALPN.to_vec()]).bind().await?;
    ep.set_user_data_for_address_lookup(Some(UserData::try_from(a.name.clone())?));
    let mdns = MdnsAddressLookup::builder().service_name("pawntale").build(ep.id())?;
    ep.address_lookup()?.add(mdns.clone());
    let start = Instant::now();
    println!("{} is visible on the local network", a.name);
    let mut events = mdns.subscribe().await;
    let find = async {
        while let Some(e) = events.next().await {
            match e {
                DiscoveryEvent::Discovered { endpoint_info, .. } => {
                    let name = endpoint_info.data.user_data().map(|d| clean(d.as_ref(), MAX_NAME)).unwrap_or_default();
                    println!("found {name:?} after {} ms", start.elapsed().as_millis());
                    if a.invite.as_deref() == Some(&name) {
                        return Some(endpoint_info.endpoint_id);
                    }
                }
                DiscoveryEvent::Expired { endpoint_id } => println!("{} left", endpoint_id.fmt_short()),
                _ => {}
            }
        }
        None
    };
    tokio::select! {
        id = find => {
            let conn = ep.connect(EndpointAddr::from(id.context("search ended")?), ALPN).await?;
            println!("connected after {} ms", start.elapsed().as_millis());
            play(conn, Color::White, &a).await?;
        }
        conn = accept(&ep) => play(conn?, Color::Black, &a).await?,
    }
    ep.close().await;
    Ok(())
}

async fn internet(a: Args) -> Result<()> {
    let mut b = Endpoint::builder(presets::N0).alpns(vec![ALPN.to_vec()]);
    if a.relay_only {
        b = b.clear_ip_transports();
    }
    let ep = b.bind().await?;
    let start = Instant::now();
    if a.mode == "host" {
        timeout(Duration::from_secs(20), ep.online()).await.context("no relay reachable, is there an internet connection?")?;
        println!("online after {} ms", start.elapsed().as_millis());
        println!("INVITATION {}", EndpointTicket::new(ep.addr()));
        let conn = accept(&ep).await?;
        play(conn, Color::Black, &a).await?;
    } else {
        let t: EndpointTicket = a.ticket.as_deref().context("join needs an invitation")?.trim().parse()?;
        let conn = timeout(Duration::from_secs(30), ep.connect(t.endpoint_addr().clone(), ALPN)).await.context("no answer")??;
        println!("connected after {} ms", start.elapsed().as_millis());
        play(conn, Color::White, &a).await?;
    }
    ep.close().await;
    Ok(())
}

async fn accept(ep: &Endpoint) -> Result<Connection> {
    Ok(ep.accept().await.context("endpoint closed")?.await?)
}

fn path(conn: &Connection) -> String {
    match conn.paths().iter().find(|p| p.is_selected()) {
        Some(p) => format!("{}, round trip {:.1} ms", if p.is_relay() { "through a relay" } else { "direct" }, p.rtt().as_secs_f64() * 1000.0),
        None => "unknown path".into(),
    }
}

/// White opens the stream and speaks first.
async fn play(conn: Connection, me: Color, a: &Args) -> Result<()> {
    let (mut tx, mut rx): (SendStream, RecvStream) = if me == Color::White { conn.open_bi().await? } else { conn.accept_bi_first().await? };
    send(&mut tx, &Msg::Hello { v: VERSION, name: a.name.clone() }).await?;
    let Msg::Hello { v, name: other } = timeout(Duration::from_secs(10), recv(&mut rx)).await?? else { bail!("expected a greeting") };
    ensure!(v == VERSION, "{other} uses protocol version {v}, we use {VERSION}");
    println!("playing {other}, we are {me:?}, {}", path(&conn));

    // Reading a message must not be interrupted halfway, so it has its own task.
    let (in_tx, mut inbox) = mpsc::channel(16);
    tokio::spawn(async move {
        loop {
            let m = recv(&mut rx).await;
            let stop = m.is_err();
            if in_tx.send(m).await.is_err() || stop {
                break;
            }
        }
    });

    let script: Vec<&str> = SCRIPT.split(' ').collect();
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    let (mut g, mut since, mut seen) = (Game::default(), Instant::now(), Vec::new());
    let began = Instant::now();
    loop {
        let mine = g.turn() == me;
        if a.auto && g.ply as usize == script.len() {
            println!("game finished: {} moves in {} ms, checkmate {}", g.ply, began.elapsed().as_millis(), shakmaty::Position::is_checkmate(&g.pos));
            println!("slowest arrival beyond thinking time: {} ms, {}", seen.iter().max().unwrap_or(&0), path(&conn));
            if me == Color::Black {
                send(&mut tx, &Msg::Bye { reason: "good game".into() }).await?;
                conn.closed().await;
            } else {
                while let Some(Ok(m)) = inbox.recv().await {
                    if let Msg::Bye { reason } = m {
                        println!("{other} left: {reason}");
                        break;
                    }
                }
                conn.close(0u32.into(), b"done");
            }
            return Ok(());
        }
        let own = async {
            if a.auto {
                if !mine {
                    std::future::pending::<()>().await;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
                let cheat = a.cheat && g.ply >= 4;
                return Ok(Some(if cheat { "a1a8".to_string() } else { script[g.ply as usize].to_string() }));
            }
            lines.next_line().await
        };
        tokio::select! {
            line = own => {
                let Some(line) = line? else { return Ok(()) };
                let line = line.trim();
                if let Some(text) = line.strip_prefix('/') {
                    send(&mut tx, &Msg::Chat { text: text.trim().into() }).await?;
                } else if !mine {
                    println!("it is {other}'s turn");
                } else {
                    let ply = g.ply;
                    match g.play(ply, line) {
                        Ok(san) => println!("{:>3}. {san} (you)", ply / 2 + 1),
                        Err(_) if a.cheat => println!("sending the illegal move {line}"),
                        Err(e) => { println!("{e}"); continue }
                    }
                    send(&mut tx, &Msg::Move { ply, uci: line.into(), think_ms: since.elapsed().as_millis() as u64 }).await?;
                    if a.auto && ply == 2 {
                        send(&mut tx, &Msg::Chat { text: "Hodně štěstí!".into() }).await?;
                    }
                    since = Instant::now();
                }
            }
            m = inbox.recv() => match m.context("connection lost")?? {
                Msg::Move { ply, uci, think_ms } => {
                    let waited = since.elapsed().as_millis() as u64;
                    let verdict = if mine { Err(anyhow::anyhow!("moved out of turn")) } else { g.play(ply, &uci) };
                    match verdict {
                        Ok(san) => println!("{:>3}. {san} ({other}, {think_ms} ms{})", ply / 2 + 1, if plausible(think_ms, waited) { "" } else { ", time looks wrong" }),
                        Err(e) => {
                            println!("REFUSED: {e}");
                            send(&mut tx, &Msg::Bye { reason: e.to_string() }).await?;
                            let _ = timeout(Duration::from_secs(2), conn.closed()).await;
                            return Ok(());
                        }
                    }
                    seen.push(waited.saturating_sub(think_ms));
                    since = Instant::now();
                }
                Msg::Chat { text } => println!("     {other}: {text}"),
                Msg::Bye { reason } => {
                    println!("{other} left: {reason}");
                    conn.close(0u32.into(), b"done");
                    return Ok(());
                }
                Msg::Hello { .. } => bail!("unexpected greeting"),
            }
        }
    }
}

trait AcceptFirst {
    async fn accept_bi_first(&self) -> Result<(SendStream, RecvStream)>;
}
impl AcceptFirst for Connection {
    async fn accept_bi_first(&self) -> Result<(SendStream, RecvStream)> {
        timeout(Duration::from_secs(10), self.accept_bi()).await.context("the other side did not start")?.map_err(Into::into)
    }
}
