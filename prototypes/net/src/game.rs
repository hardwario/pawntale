// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts that do not depend on the network: messages, framing, rules and time checks.
use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, Position, san::SanPlus, uci::UciMove};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const VERSION: u32 = 1;
const MAX_FRAME: usize = 16 * 1024;
const MAX_CHAT: usize = 500;
pub const MAX_NAME: usize = 40;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "t")]
pub enum Msg {
    Hello { v: u32, name: String },
    Move { ply: u32, uci: String, think_ms: u64 },
    Chat { text: String },
    Bye { reason: String },
}

/// Text from the other player: no control characters, limited length.
pub fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect()
}

pub async fn send<W: AsyncWrite + Unpin>(w: &mut W, m: &Msg) -> Result<()> {
    let b = serde_json::to_vec(m)?;
    ensure!(b.len() <= MAX_FRAME, "message too long");
    w.write_all(&(b.len() as u32).to_be_bytes()).await?;
    w.write_all(&b).await?;
    w.flush().await?;
    Ok(())
}

pub async fn recv<R: AsyncRead + Unpin>(r: &mut R) -> Result<Msg> {
    let mut n = [0u8; 4];
    r.read_exact(&mut n).await?;
    let n = u32::from_be_bytes(n) as usize;
    ensure!(n <= MAX_FRAME, "the other side announced a message of {n} bytes");
    let mut b = vec![0; n];
    r.read_exact(&mut b).await?;
    Ok(match serde_json::from_slice(&b).context("unreadable message")? {
        Msg::Chat { text } => Msg::Chat { text: clean(&text, MAX_CHAT) },
        Msg::Hello { v, name } => Msg::Hello { v, name: clean(&name, MAX_NAME) },
        Msg::Bye { reason } => Msg::Bye { reason: clean(&reason, MAX_CHAT) },
        m => m,
    })
}

#[derive(Default)]
pub struct Game {
    pub pos: Chess,
    pub ply: u32,
}

impl Game {
    pub fn turn(&self) -> Color {
        self.pos.turn()
    }

    /// Plays a move if the rules allow it and returns it in standard notation.
    pub fn play(&mut self, ply: u32, uci: &str) -> Result<String> {
        if ply != self.ply {
            bail!("expected move number {}, got {ply}", self.ply);
        }
        let m = UciMove::from_str(uci)
            .ok()
            .and_then(|u| u.to_move(&self.pos).ok())
            .with_context(|| format!("illegal move {}", clean(uci, 8)))?;
        let san = SanPlus::from_move(self.pos.clone(), m).to_string();
        self.pos = self.pos.clone().play(m).ok().context("illegal move")?;
        self.ply += 1;
        Ok(san)
    }
}

/// The other player measures their own time. We saw the move arrive after `seen_ms`, which is
/// their thinking time plus the network. They can neither claim more, nor much less.
pub fn plausible(claimed_ms: u64, seen_ms: u64) -> bool {
    claimed_ms <= seen_ms + 100 && seen_ms.saturating_sub(claimed_ms) <= 3000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_enforced() {
        let mut g = Game::default();
        assert_eq!(g.play(0, "e2e4").unwrap(), "e4");
        assert!(g.play(1, "e2e4").is_err(), "piece is not there");
        assert!(g.play(1, "e4e5").is_err(), "not their piece");
        assert!(g.play(0, "e7e5").is_err(), "wrong move number");
        assert!(g.play(1, "čau\u{7}").is_err(), "nonsense");
        assert_eq!(g.play(1, "e7e5").unwrap(), "e5");
    }

    #[test]
    fn time_claims() {
        assert!(plausible(5000, 5040));
        assert!(!plausible(9000, 5000), "claims more than passed");
        assert!(!plausible(1000, 60_000), "claims one second for a minute");
    }

    #[tokio::test]
    async fn framing() {
        let (mut a, mut b) = tokio::io::duplex(64 * 1024);
        send(&mut a, &Msg::Chat { text: "Dobrý tah!\u{1b}[31m".into() }).await.unwrap();
        assert_eq!(recv(&mut b).await.unwrap(), Msg::Chat { text: "Dobrý tah![31m".into() });
        a.write_all(&u32::MAX.to_be_bytes()).await.unwrap();
        assert!(recv(&mut b).await.is_err(), "huge message must be refused before reading it");
    }
}
