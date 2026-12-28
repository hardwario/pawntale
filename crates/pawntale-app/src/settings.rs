// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player has chosen. Kept in one readable file, `settings.json`.
use std::{fs, path::PathBuf, time::Duration};

use bevy::prelude::Resource;
use pawntale_core::{TimeControl, library::write_safely};
use serde::{Deserialize, Serialize};

use crate::{place, texts::Language};

/// How captures are shown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum Captures {
    /// The piece just moves.
    Plain,
    /// About two seconds, and the camera stays where it is.
    #[default]
    Short,
    /// The whole story from close by. Meant for the child profile.
    Full,
    /// Long, cruel and with blood. Nobody gets it without asking for it, and children do not get it at all (D-066).
    Cinema,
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
    /// Phrases and emoji instead of free chat, long captures, always through a relay (D-027, D-038, D-044).
    pub child: bool,
    pub control: Option<TimeControl>,
    pub side: Side,
    pub level: u8,
    pub chess960: bool,
    pub captures: Captures,
    pub turn_board: bool,
    pub start_in_3d: bool,
    pub show_moves: bool,
    pub coordinates: bool,
    pub premoves: bool,
    /// Effects, and the background music. The volumes go from 0 to 1.
    pub sound: bool,
    pub sound_volume: f32,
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
            captures: Captures::Short,
            turn_board: true,
            start_in_3d: false,
            show_moves: true,
            coordinates: true,
            premoves: true,
            sound: true,
            sound_volume: 0.8,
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
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = fs::rename(Self::file(), Self::file().with_extension("broken.json"));
            Self::default()
        })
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
        if fast || self.calm { Captures::Plain } else { self.allowed(self.captures) }
    }

    /// Children never see the cinema, whatever is written in the file.
    pub fn allowed(&self, captures: Captures) -> Captures {
        if self.child { captures.min(Captures::Full) } else { captures }
    }

    /// The scenes of a replay are always long. They are in the cinema only if that is switched on.
    pub fn replay(&self) -> Captures {
        self.allowed(self.captures).max(Captures::Full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_new_settings_files_can_be_read() {
        let s: Settings = serde_json::from_str(r#"{"name":"Ema","later":true}"#).unwrap();
        assert_eq!((s.name.as_str(), s.turn_board), ("Ema", true));
        let mut all = Settings { child: true, control: Some(TimeControl::with_delay(3, 2)), ..Settings::default() };
        all.friends.push(Friend { id: "x".into(), name: "Jonas".into() });
        assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&all).unwrap()).unwrap(), all);
    }

    #[test]
    fn fast_games_have_plain_captures() {
        let s = Settings::default();
        assert_eq!(s.captures_for(Some(TimeControl::minutes(3))), Captures::Plain);
        assert_eq!(s.captures_for(Some(TimeControl::with_increment(3, 2))), Captures::Plain);
        assert_eq!(s.captures_for(Some(TimeControl::minutes(10))), Captures::Short);
        assert_eq!(s.captures_for(None), Captures::Short);
    }

    #[test]
    fn nobody_sees_the_cinema_without_asking_for_it_and_children_never() {
        let mut s = Settings::default();
        assert_eq!((s.captures, s.replay()), (Captures::Short, Captures::Full));
        s.captures = Captures::Cinema;
        assert_eq!((s.captures_for(None), s.replay()), (Captures::Cinema, Captures::Cinema));
        assert_eq!(s.captures_for(Some(TimeControl::minutes(3))), Captures::Plain);
        // Even if somebody changes the file by hand.
        s.child = true;
        assert_eq!((s.captures_for(None), s.replay()), (Captures::Full, Captures::Full));
        assert_eq!(s.allowed(Captures::Cinema), Captures::Full);
        assert_eq!(s.allowed(Captures::Plain), Captures::Plain);
    }
}
