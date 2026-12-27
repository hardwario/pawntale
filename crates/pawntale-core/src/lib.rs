// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game state, clocks, notation and files. This crate knows nothing about graphics or the network.
pub mod clock;
pub mod file;
pub mod game;
pub mod library;
pub mod openings;
pub mod pgn;
pub mod start;
pub mod tree;

pub use jiff;
pub use shakmaty;

pub use clock::{Bonus, Clock, TimeControl};
pub use game::{Ending, Game, Reason};
pub use start::Start;
pub use tree::{NodeId, ROOT, Step, Timing, Tree};
