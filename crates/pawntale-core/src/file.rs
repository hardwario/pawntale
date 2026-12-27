// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pawntale's own file format: one JSON file with the complete game as PGN inside, plus what PGN cannot hold.
//! It is described in docs/FILE-FORMAT.md.
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{Game, pgn};

pub const EXTENSION: &str = "pawntale";
const VERSION: u32 = 1;
/// Far more than any game needs. Protects against files that only pretend to be games.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    White,
    Black,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatLine {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Timestamp>,
    pub from: Speaker,
    pub text: String,
}

/// How the game should be shown. Every part is optional, and names that we do not know are ignored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Replay {
    /// `real`, or seconds for each move such as `1.5`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
    /// `2d` or `3d`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// `plain`, `short` or `full`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub captures: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Raw {
    format: String,
    version: u32,
    pgn: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    chat: Vec<ChatLine>,
    #[serde(default)]
    replay: Replay,
}

/// A game with everything around it.
#[derive(Clone, Debug, Default)]
pub struct Document {
    pub game: Game,
    pub chat: Vec<ChatLine>,
    pub replay: Replay,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Neither PGN nor our format.
    NotAGame,
    /// Written by a newer Pawntale.
    TooNew,
}

pub fn write(document: &Document) -> String {
    let raw = Raw {
        format: EXTENSION.into(),
        version: VERSION,
        pgn: pgn::write(&document.game, pgn::EVERYTHING),
        chat: document.chat.clone(),
        replay: document.replay.clone(),
    };
    serde_json::to_string_pretty(&raw).expect("texts and numbers can always be written")
}

/// The games of a file and, for each, the first move that could not be read.
pub type Loaded = Vec<(Document, Option<String>)>;

/// Reads our format or PGN, whatever the file is. A PGN file can hold many games.
pub fn read(bytes: &[u8]) -> Result<Loaded, Problem> {
    let text = pgn::decode(bytes);
    if text.trim_start().starts_with('{') && text.contains("\"format\"") {
        #[derive(Deserialize)]
        struct Head {
            format: String,
            version: u32,
        }
        let head: Head = serde_json::from_str(&text).map_err(|_| Problem::NotAGame)?;
        if head.format != EXTENSION {
            return Err(Problem::NotAGame);
        }
        if head.version > VERSION {
            return Err(Problem::TooNew);
        }
        let raw: Raw = serde_json::from_str(&text).map_err(|_| Problem::NotAGame)?;
        let first = pgn::read(&raw.pgn).into_iter().next().ok_or(Problem::NotAGame)?;
        return Ok(vec![(Document { game: first.game, chat: raw.chat, replay: raw.replay }, first.problem)]);
    }
    let games: Loaded = pgn::read(&text)
        .into_iter()
        .filter(|p| !p.game.is_empty() || p.game.info != Default::default() || !p.game.tree.start().is_standard())
        .map(|p| (Document { game: p.game, ..Document::default() }, p.problem))
        .collect();
    if games.is_empty() { Err(Problem::NotAGame) } else { Ok(games) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_and_settings_come_back() {
        let game = pgn::read("[White \"Ema\"]\n\n1. e4 {[%clk 0:05:00]} e5 {ok}  *").remove(0).game;
        let d = Document {
            game,
            chat: vec![ChatLine {
                at: Some("2026-12-24T18:00:00Z".parse().unwrap()),
                from: Speaker::Black,
                text: "Čau \"ahoj\"\n🙂".into(),
            }],
            replay: Replay { view: Some("3d".into()), ..Replay::default() },
        };
        let text = write(&d);
        let (back, problem) = read(text.as_bytes()).unwrap().remove(0);
        assert_eq!((back.chat, back.replay, problem), (d.chat.clone(), d.replay.clone(), None));
        assert_eq!(pgn::write(&back.game, pgn::EVERYTHING), pgn::write(&d.game, pgn::EVERYTHING));
    }

    #[test]
    fn other_files() {
        assert_eq!(read(b"1. e4 e5 *\n\n1. d4 *").unwrap().len(), 2);
        assert_eq!(read(b"").unwrap_err(), Problem::NotAGame);
        assert_eq!(read(b"\x00\x01\x02\xFF").unwrap_err(), Problem::NotAGame);
        assert_eq!(read(br#"{"format":"pawntale","version":9,"new":1}"#).unwrap_err(), Problem::TooNew);
        assert_eq!(read(br#"{"format":"other","version":1}"#).unwrap_err(), Problem::NotAGame);
        assert_eq!(read(br#"{"format":"pawntale","version":1}"#).unwrap_err(), Problem::NotAGame);
        // Parts added by a later version of the same format do no harm.
        assert!(read(br#"{"format":"pawntale","version":1,"pgn":"1. e4 *","later":{"a":1}}"#).is_ok());
    }
}
