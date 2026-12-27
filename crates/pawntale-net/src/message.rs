// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the two programs say to each other, and how it travels. `docs/PROTOCOL.md` describes it for other programs.
use std::time::Duration;

use pawntale_core::{Bonus, Game, Start, TimeControl, game::Info, shakmaty::Color};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{Say, Terms};

/// Programs with another number here do not understand each other at all.
pub const ALPN: &[u8] = b"pawntale/1";
/// Goes up when something is added that older programs can ignore. 2 brought `Look` and `Here`.
pub const VERSION: u32 = 2;

pub const MAX_FRAME: usize = 64 * 1024;
pub const MAX_NAME: usize = 40;
pub const MAX_CHAT: usize = 500;
const MAX_FEN: usize = 120;
const DAY: u64 = 24 * 3600 * 1000;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Msg {
    /// The first message, from the side that dials.
    Hello {
        v: u32,
        name: String,
        child: bool,
        want: Want,
    },
    /// The answer to it. `terms` are there only if the caller came with a written invitation.
    Welcome {
        v: u32,
        name: String,
        child: bool,
        meeting: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        terms: Option<WireTerms>,
    },
    Refuse {
        why: Refusal,
    },
    /// The answer to `Look`.
    Here {
        busy: bool,
    },
    /// The invited player wants to play.
    Accept,
    /// Everything one side knows about the game. Both send it first after a lost connection.
    Sync(State),
    /// `len` is always the number of half-moves on the board of the sender before this message.
    Move {
        round: u32,
        len: usize,
        uci: String,
        thought_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        left_ms: Option<u64>,
        #[serde(default)]
        offer: bool,
    },
    End {
        round: u32,
        len: usize,
        how: How,
    },
    OfferDraw {
        round: u32,
        len: usize,
    },
    DeclineDraw {
        round: u32,
        len: usize,
    },
    /// Each side counts its questions, so that a repeated one can be recognised.
    Ask {
        round: u32,
        len: usize,
        number: u32,
        what: Ask,
    },
    Answer {
        round: u32,
        number: u32,
        yes: bool,
    },
    Chat {
        say: Say,
    },
    /// The sender leaves for good.
    Bye,
    /// Something from a newer program.
    #[serde(other)]
    Unknown,
}

/// What a caller wants.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    Call {
        terms: WireTerms,
    },
    Join {
        secret: String,
    },
    Resume {
        meeting: String,
    },
    /// Only to know whether the player is there. Nothing rings.
    Look,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    Busy,
    Declined,
    /// Nobody answered in time.
    NoAnswer,
    /// Neither a remembered player nor a valid invitation.
    NotInvited,
    /// The interrupted game is not here any more.
    Gone,
    /// The start position or the time control makes no sense.
    Terms,
    /// The other side did something that the rules do not allow.
    Rules,
    #[serde(other)]
    Unknown,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum How {
    Resign,
    /// The time of the sender is up.
    Time,
    /// The sender says that the time of the receiver is up.
    YourTime,
    /// The sender accepts the draw offer.
    Agree,
    /// Threefold repetition or 50 moves.
    ClaimDraw,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    TakeBack,
    Rematch,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct State {
    /// The first game of a meeting is 1, a rematch is 2, and so on.
    pub game: u32,
    pub round: u32,
    /// All moves in UCI notation with spaces between them.
    pub moves: String,
    /// Belongs to the last move.
    pub thought_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_ms: Option<u64>,
    /// How the sender ended the game, and after how many half-moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<(usize, How)>,
    /// The sender has offered a draw and waits.
    #[serde(default)]
    pub offer: bool,
    /// All questions of the receiver up to this number are settled for the sender.
    #[serde(default)]
    pub answered: u32,
    /// The sender has asked for something and waits: the number of the question and what it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<(u32, Ask)>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    White,
    Black,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct WireTerms {
    pub inviter: Side,
    pub fen: String,
    #[serde(default)]
    pub chess960: bool,
    /// Missing means no time limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_ms: Option<u64>,
    #[serde(default)]
    pub increment_ms: u64,
    #[serde(default)]
    pub delay_ms: u64,
}

pub fn ms(d: Duration) -> u64 {
    d.as_millis() as u64
}

impl From<&Terms> for WireTerms {
    fn from(t: &Terms) -> Self {
        let (increment_ms, delay_ms) = match t.control.map(|c| c.bonus) {
            Some(Bonus::Increment(d)) => (ms(d), 0),
            Some(Bonus::Delay(d)) => (0, ms(d)),
            _ => (0, 0),
        };
        Self {
            inviter: t.inviter.fold_wb(Side::White, Side::Black),
            fen: t.start.fen(),
            chess960: t.start.mode.is_chess960(),
            base_ms: t.control.map(|c| ms(c.base)),
            increment_ms,
            delay_ms,
        }
    }
}

impl WireTerms {
    /// None if nobody can play a game like this.
    pub fn read(&self) -> Option<Terms> {
        let bonus = match (self.increment_ms, self.delay_ms) {
            (0, 0) => Bonus::None,
            (i, 0) if i <= DAY => Bonus::Increment(Duration::from_millis(i)),
            (0, d) if d <= DAY => Bonus::Delay(Duration::from_millis(d)),
            _ => return None,
        };
        let control = match self.base_ms {
            None => None,
            Some(b) if (1..=30 * DAY).contains(&b) => Some(TimeControl { base: Duration::from_millis(b), bonus }),
            _ => return None,
        };
        if self.fen.len() > MAX_FEN {
            return None;
        }
        let start = Start::from_fen(&self.fen, self.chess960).ok()?;
        if Game::new(start.clone(), None, Info::default()).is_over() {
            return None;
        }
        let inviter = match self.inviter {
            Side::White => Color::White,
            Side::Black => Color::Black,
        };
        Some(Terms { control, inviter, start })
    }
}

/// Text from the other side: limited, without control characters and without characters that turn the direction of
/// writing around, because those could make other text on the screen look different.
pub fn clean(s: &str, max: usize) -> String {
    let bad = |c: char| {
        c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let kept: String = s.chars().map(|c| if c == '\n' { ' ' } else { c }).filter(|&c| !bad(c)).take(max).collect();
    kept.trim().to_owned()
}

impl Msg {
    fn cleaned(mut self) -> Self {
        match &mut self {
            Self::Hello { name, .. } => *name = clean(name, MAX_NAME),
            Self::Welcome { name, meeting, .. } => {
                *name = clean(name, MAX_NAME);
                *meeting = clean(meeting, MAX_NAME);
            }
            Self::Chat { say: Say::Text(text) } => *text = clean(text, MAX_CHAT),
            _ => {}
        }
        self
    }
}

/// Why nothing more can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Lost,
    /// The other side does not speak our language.
    Nonsense,
}

impl From<std::io::Error> for Fault {
    fn from(_: std::io::Error) -> Self {
        Self::Lost
    }
}

/// A message is its length in four bytes, highest first, and then JSON.
pub async fn write<W: AsyncWrite + Unpin>(w: &mut W, m: &Msg) -> Result<(), Fault> {
    let bytes = serde_json::to_vec(m).map_err(|_| Fault::Nonsense)?;
    if bytes.len() > MAX_FRAME {
        return Err(Fault::Nonsense);
    }
    w.write_all(&(bytes.len() as u32).to_be_bytes()).await?;
    w.write_all(&bytes).await?;
    Ok(w.flush().await?)
}

/// This must not be interrupted halfway, or the next message starts in the middle of this one.
pub async fn read<R: AsyncRead + Unpin>(r: &mut R) -> Result<Msg, Fault> {
    let mut len = [0; 4];
    r.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(Fault::Nonsense);
    }
    let mut bytes = vec![0; len];
    r.read_exact(&mut bytes).await?;
    serde_json::from_slice::<Msg>(&bytes).map(Msg::cleaned).map_err(|_| Fault::Nonsense)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn raw(json: &str) -> Result<Msg, Fault> {
        let mut bytes = (json.len() as u32).to_be_bytes().to_vec();
        bytes.extend(json.as_bytes());
        read(&mut &bytes[..]).await
    }

    #[tokio::test]
    async fn messages_survive_the_journey_one_after_another() {
        let all = [
            Msg::Accept,
            Msg::Move { round: 1, len: 3, uci: "g8f6".into(), thought_ms: 1200, left_ms: Some(9000), offer: true },
            Msg::End { round: 1, len: 4, how: How::ClaimDraw },
            Msg::Chat { say: Say::Text("Dobrý tah! 👍🏽".into()) },
            Msg::Chat { say: Say::Phrase(3) },
            Msg::Refuse { why: Refusal::Busy },
            Msg::Bye,
        ];
        let (mut a, mut b) = tokio::io::duplex(64 * 1024);
        for m in &all {
            write(&mut a, m).await.unwrap();
        }
        for m in all {
            assert_eq!(read(&mut b).await, Ok(m));
        }
    }

    #[tokio::test]
    async fn long_and_unreadable_messages_are_refused() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        a.write_all(&(MAX_FRAME as u32 + 1).to_be_bytes()).await.unwrap();
        assert_eq!(read(&mut b).await, Err(Fault::Nonsense), "refused before anything is read into memory");
        for bad in ["", "null", "{", r#"{"t":"move"}"#, r#"{"t":"end","round":1,"len":-1,"how":"resign"}"#] {
            assert_eq!(raw(bad).await, Err(Fault::Nonsense), "{bad}");
        }
        let mut cut = &[0, 0, 0, 9, b'{'][..];
        assert_eq!(read(&mut cut).await, Err(Fault::Lost), "the connection ended in the middle");
    }

    #[tokio::test]
    async fn a_newer_program_may_say_more() {
        assert_eq!(raw(r#"{"t":"wave","hand":"left"}"#).await, Ok(Msg::Unknown));
        assert_eq!(raw(r#"{"t":"bye","mood":"good"}"#).await, Ok(Msg::Bye));
        assert_eq!(raw(r#"{"t":"refuse","why":"asleep"}"#).await, Ok(Msg::Refuse { why: Refusal::Unknown }));
    }

    #[tokio::test]
    async fn text_is_cleaned() {
        assert_eq!(clean("  Ema\u{1b}[31m\u{202e}\n ", 40), "Ema[31m");
        assert_eq!(clean("👩‍🚀 na\nplanetě", 40), "👩‍🚀 na planetě");
        assert_eq!(clean(&"á".repeat(600), MAX_CHAT).chars().count(), MAX_CHAT);
        let long = "x".repeat(300);
        let hello =
            format!(r#"{{"t":"hello","v":1,"name":"{long}","child":false,"want":{{"resume":{{"meeting":"1"}}}}}}"#);
        let Ok(Msg::Hello { name, .. }) = raw(&hello).await else { panic!() };
        assert_eq!(name.len(), MAX_NAME);
        let chat = raw(r#"{"t":"chat","say":{"text":"a\u0007b\u202ec"}}"#).await;
        assert_eq!(chat, Ok(Msg::Chat { say: Say::Text("abc".into()) }));
    }

    #[test]
    fn terms_there_and_back() {
        let all = [
            Terms { control: None, inviter: Color::Black, start: Start::default() },
            Terms {
                control: Some(TimeControl::with_increment(5, 3)),
                inviter: Color::White,
                start: Start::chess960(17),
            },
            Terms { control: Some(TimeControl::with_delay(1, 2)), inviter: Color::White, start: Start::default() },
        ];
        for t in all {
            assert_eq!(WireTerms::from(&t).read(), Some(t));
        }
    }

    #[test]
    fn impossible_terms_are_refused() {
        let good = WireTerms::from(&Terms {
            control: Some(TimeControl::minutes(5)),
            inviter: Color::White,
            start: Start::default(),
        });
        assert!(good.read().is_some());
        for bad in [
            WireTerms { fen: "no position".into(), ..good.clone() },
            WireTerms { fen: "k7/8/8/8/8/8/8/K7 w - - 0 1".into(), ..good.clone() },
            WireTerms { base_ms: Some(0), ..good.clone() },
            WireTerms { base_ms: Some(u64::MAX), ..good.clone() },
            WireTerms { increment_ms: 1, delay_ms: 1, ..good.clone() },
            WireTerms { increment_ms: u64::MAX, ..good.clone() },
        ] {
            assert_eq!(bad.read(), None, "{bad:?}");
        }
    }
}
