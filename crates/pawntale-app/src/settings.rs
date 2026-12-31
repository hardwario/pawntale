// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player has chosen. Kept in one readable file, `settings.json`.
use std::{fs, path::PathBuf, time::Duration};

use bevy::prelude::Resource;
use pawntale_core::{TimeControl, library::write_safely};
use serde::{Deserialize, Serialize};

use crate::{place, texts::Language};

/// How captures are shown. In the file they still have the names that older versions understand.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Captures {
    /// Plain chess: the piece just moves.
    Plain,
    /// Quick scenes: about two seconds, and the camera stays where it is.
    #[serde(rename = "Short", alias = "Quick")]
    Quick,
    /// The whole story, as in a film. There is no blood in it, so it is for everybody (D-071).
    #[default]
    #[serde(alias = "Full")]
    Cinema,
}

/// Who comes to life when a piece captures (D-075). All of them wear their own chess piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Cast {
    #[default]
    Knights,
    Samurai,
    Vikings,
    Robots,
    Legends,
}

impl Cast {
    pub const ALL: [Self; 5] = [Self::Knights, Self::Samurai, Self::Vikings, Self::Robots, Self::Legends];

    /// Where its files are, in `assets/characters`.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Knights => "knights",
            Self::Samurai => "samurai",
            Self::Vikings => "vikings",
            Self::Robots => "robots",
            Self::Legends => "legends",
        }
    }

    /// The recorded voices are of people, and nobody would believe them from a machine.
    pub fn speaks(self) -> bool {
        self != Self::Robots
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Side {
    White,
    Black,
    #[default]
    Random,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum BoardTheme {
    #[default]
    Night,
    Wood,
    Meadow,
    Contrast,
}

/// Somebody the player has played with. The next game needs no new invitation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    pub id: String,
    pub name: String,
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    /// The player's own name, and the one of whoever sits next to them.
    pub name: String,
    pub guest: String,
    /// Phrases and emoji instead of free chat, always through a relay (D-027, D-038, D-044).
    pub child: bool,
    pub control: Option<TimeControl>,
    pub side: Side,
    pub level: u8,
    pub chess960: bool,
    pub captures: Captures,
    pub cast: Cast,
    /// The question about the captures has been answered. It comes when the app starts for the first time (D-072).
    pub asked: bool,
    pub turn_board: bool,
    pub start_in_3d: bool,
    pub show_moves: bool,
    pub coordinates: bool,
    /// Moves can be planned while the other player thinks. Off, because children plan them too quickly (D-076). Up to version
    /// 1.5.0 it was on for everybody, so the old name in the file does not count any more.
    #[serde(rename = "plan_moves")]
    pub premoves: bool,
    /// Effects, and the background music. The volumes go from 0 to 1.
    pub sound: bool,
    pub sound_volume: f32,
    /// The characters shout, groan and cheer.
    pub voices: bool,
    pub music: bool,
    pub music_volume: f32,
    pub theme: BoardTheme,
    /// Marks that differ in shape and not only in colour.
    pub clear_marks: bool,
    pub calm: bool,
    /// Shortcuts that are a single letter or digit. Somebody who controls the computer by voice needs them off.
    pub letter_keys: bool,
    /// Size of texts and buttons, 1 is normal.
    pub zoom: f32,
    pub hide_address: bool,
    pub visible_nearby: bool,
    /// Connects when the app starts and not only when the player looks for others, so that friends can invite them.
    pub reachable: bool,
    pub moves_open: bool,
    pub friends: Vec<Friend>,
    pub blocked: Vec<Friend>,
    /// Another chess engine instead of the included Stockfish. Empty means the included one.
    pub engine: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::of_system(),
            name: String::new(),
            guest: String::new(),
            child: false,
            control: Some(TimeControl::minutes(10)),
            side: Side::Random,
            level: 1,
            chess960: false,
            captures: Captures::Cinema,
            cast: Cast::Knights,
            asked: false,
            turn_board: false,
            start_in_3d: false,
            show_moves: true,
            coordinates: true,
            premoves: false,
            sound: true,
            sound_volume: 0.8,
            voices: true,
            music: true,
            music_volume: 0.6,
            theme: BoardTheme::Night,
            clear_marks: false,
            calm: false,
            letter_keys: true,
            zoom: 1.0,
            hide_address: false,
            visible_nearby: true,
            reachable: false,
            moves_open: true,
            friends: vec![],
            blocked: vec![],
            engine: String::new(),
        }
    }
}

impl Settings {
    fn file() -> PathBuf {
        place::data().join("settings.json")
    }

    /// Settings that cannot be read are put aside, never overwritten.
    pub fn load() -> Self {
        let Ok(text) = fs::read_to_string(Self::file()) else { return Self::default() };
        serde_json::from_str(&text).map(Self::renewed).unwrap_or_else(|_| {
            let _ = fs::rename(Self::file(), Self::file().with_extension("broken.json"));
            Self::default()
        })
    }

    /// Before version 1.4, short scenes and a board that turns were what everybody got without choosing it. The question
    /// about the captures begins with what is offered now, and only plain captures were a choice for sure.
    fn renewed(mut self) -> Self {
        if !self.asked {
            self.turn_board = false;
            if self.captures == Captures::Quick {
                self.captures = Captures::Cinema;
            }
        }
        self
    }

    pub fn save(&self) {
        let text = serde_json::to_string_pretty(self).expect("settings can always be written");
        if let Err(e) = write_safely(&Self::file(), &text) {
            bevy::log::warn!("settings were not saved: {e}");
        }
    }

    /// Fast games show plain captures, whatever is set, because there is no time to watch (D-028).
    pub fn captures_for(&self, control: Option<TimeControl>) -> Captures {
        let fast = control.is_some_and(|c| c.expected() < Duration::from_secs(5 * 60));
        if fast || self.calm { Captures::Plain } else { self.captures }
    }

    /// How the scenes of a replay look. Whoever has chosen plain chess has none.
    pub fn replay(&self) -> Option<Captures> {
        (self.captures != Captures::Plain).then_some(self.captures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_new_settings_files_can_be_read() {
        let s: Settings = serde_json::from_str(r#"{"name":"Ema","later":true}"#).unwrap();
        assert_eq!((s.name.as_str(), s.turn_board), ("Ema", false));
        let mut all = Settings { child: true, control: Some(TimeControl::with_delay(3, 2)), ..Settings::default() };
        all.friends.push(Friend { id: "x".into(), name: "Jonas".into() });
        assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&all).unwrap()).unwrap(), all);
    }

    #[test]
    fn fast_games_have_plain_captures() {
        let s = Settings::default();
        assert_eq!(s.captures_for(Some(TimeControl::minutes(3))), Captures::Plain);
        assert_eq!(s.captures_for(Some(TimeControl::with_increment(3, 2))), Captures::Plain);
        assert_eq!(s.captures_for(Some(TimeControl::minutes(10))), Captures::Cinema);
        assert_eq!(s.captures_for(None), Captures::Cinema);
        let calm = Settings { calm: true, ..Settings::default() };
        assert_eq!(calm.captures_for(None), Captures::Plain);
    }

    #[test]
    fn plain_chess_stays_plain_everywhere() {
        let s = Settings { captures: Captures::Plain, ..Settings::default() };
        assert_eq!((s.captures_for(None), s.replay()), (Captures::Plain, None));
        let s = Settings { captures: Captures::Quick, child: true, ..Settings::default() };
        assert_eq!((s.captures_for(None), s.replay()), (Captures::Quick, Some(Captures::Quick)));
    }

    #[test]
    fn settings_of_older_versions_are_renewed_once() {
        let read = |text: &str| serde_json::from_str::<Settings>(text).unwrap().renewed();
        for (old, new) in [("Plain", Captures::Plain), ("Short", Captures::Cinema), ("Full", Captures::Cinema)] {
            let s = read(&format!(r#"{{"captures":"{old}","turn_board":true}}"#));
            assert_eq!((s.captures, s.turn_board, s.asked), (new, false, false), "{old}");
        }
        // Planned moves were on for everybody until 1.5.0, and now somebody has to switch them on.
        assert!(!read(r#"{"premoves":true,"asked":true}"#).premoves);
        assert!(read(r#"{"plan_moves":true,"asked":true}"#).premoves);
        // What somebody has chosen since then stays, and an older version can still read it.
        let cast = Cast::Vikings;
        let own = Settings { captures: Captures::Quick, cast, turn_board: true, asked: true, ..Settings::default() };
        let text = serde_json::to_string(&own).unwrap();
        assert!(text.contains(r#""captures":"Short""#));
        assert_eq!(read(&text), own);
    }
}
