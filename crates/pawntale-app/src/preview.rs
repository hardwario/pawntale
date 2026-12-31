// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the scenes look like, next to the question about them (D-072): a short game in which every move is a capture and
//! the last one is checkmate. It is shown by the same board and the same characters as a real game, which waits on the
//! table meanwhile.
use std::time::Duration;

use bevy::{prelude::*, time::Real, window::RequestRedraw};
use pawntale_core::{Game, Start, game::Info};

use crate::{
    board::Piece,
    camera::View,
    drama::{Actor, Theatre},
    settings::{Captures, Cast, Settings},
    sound::{Sound, Sounds},
    table::{Purpose, Seat, Table},
    ui::{Nav, Screen},
};

const START: &str = "8/3b1Q2/5qR1/2N1kp2/2p1P3/3PB1r1/3K1n2/8 w - - 0 1";
const MOVES: [&str; 7] = ["exf5", "Nxd3", "Qxc4", "Rxe3", "Kxe3", "Nxc5", "Qxc5"];
/// How long everything stands still before a move.
const REST: Duration = Duration::from_millis(700);

/// Shows the board of the preview instead of the one with the game.
#[derive(Resource, Default)]
pub struct Preview(Option<Show>);

struct Show {
    table: Table,
    /// What is shown, and which press of a button has started it.
    of: (Captures, Cast, u32),
    moves: std::slice::Iter<'static, &'static str>,
    /// When the next move comes. None while a scene plays.
    next: Option<Duration>,
    /// How the board stood before.
    tilt: f32,
}

impl Preview {
    pub fn table(&self) -> Option<&Table> {
        self.0.as_ref().map(|s| &s.table)
    }

    pub fn table_mut(&mut self) -> Option<&mut Table> {
        self.0.as_mut().map(|s| &mut s.table)
    }
}

fn table(captures: Captures, version: u32) -> Table {
    let start = Start::from_fen(START, false).expect("our own position");
    let mut table = Table::new(Game::new(start, None, Info::default()), Purpose::Study, [Seat::Here; 2]);
    (table.captures, table.version) = (Some(captures), version);
    table
}

/// Plays the little game once, from the beginning whenever somebody chooses something.
pub fn play(
    time: Res<Time<Real>>,
    nav: Res<Nav>,
    settings: Res<Settings>,
    sounds: Res<Sounds>,
    mut preview: ResMut<Preview>,
    mut theatre: ResMut<Theatre>,
    mut view: ResMut<View>,
    pieces: Query<&Piece>,
    actors: Query<(Entity, &mut Actor)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let now = time.elapsed();
    let show = &mut preview.bypass_change_detection().0;
    if nav.screen != Screen::Scenes {
        if let Some(s) = show.take() {
            // The game that waits on the table has nothing to do with the last scene.
            theatre.encore = false;
            view.tilt_to = s.tilt;
        }
        return;
    }
    let of = (settings.captures, settings.cast, nav.shown_again);
    if show.as_ref().is_none_or(|s| s.of != of) {
        let (tilt, version) = show.as_ref().map_or((view.tilt_to, 1), |s| (s.tilt, s.table.version + 1));
        theatre.encore = false;
        let table = table(settings.captures, version);
        *show = Some(Show { table, of, moves: MOVES.iter(), next: Some(now + REST), tilt });
        redraw.write(RequestRedraw);
    }
    let Some(s) = show else { return };
    // Plain chess is shown as most people play it: from above.
    let tilt = f32::from(settings.captures != Captures::Plain);
    if view.tilt_to != tilt {
        view.tilt_to = tilt;
    }
    if s.moves.len() == 0 {
        return;
    }
    redraw.write(RequestRedraw);
    if theatre.busy() || pieces.iter().any(|p| p.time < 1.0) || !theatre.ready(&actors) {
        s.next = None;
    } else if now >= *s.next.get_or_insert(now + REST) {
        s.next = None;
        let done = s.moves.next().is_some_and(|m| s.table.type_move(m, now));
        debug_assert!(done, "a move of the preview is not possible");
        if settings.captures == Captures::Plain {
            sounds.play(Sound::Capture);
        }
    }
}

#[cfg(test)]
mod tests {
    use pawntale_core::shakmaty::Position;

    use super::*;

    #[test]
    fn every_move_is_a_capture_and_the_last_one_is_checkmate() {
        let mut t = table(Captures::Cinema, 1);
        let mut roles = std::collections::HashSet::new();
        for m in MOVES {
            assert!(t.type_move(m, Duration::ZERO), "{m}");
            let step = t.tree().step(t.at).unwrap();
            assert!(step.captured.is_some(), "{m}");
            roles.insert(step.role);
        }
        assert!(t.position().is_checkmate() && roles.len() >= 5);
    }
}
