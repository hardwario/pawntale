// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The beginner player and the control of Stockfish and other UCI engines. This crate knows nothing about graphics.
//!
//! Nothing here blocks the caller. Work is done in threads, answers are collected with `poll`, and an optional
//! callback says when there is something to collect, so that the app can sleep in the meantime.
use std::sync::Arc;

pub mod beginner;
pub mod levels;
pub mod review;
pub mod uci;

pub use levels::{Answer, Clocks, Computer, Hints, LEVELS, Level, Pace};
pub use review::{Judged, Review, ReviewEvent, Verdict};
pub use uci::{Engine, Event, Limit, Line, Problem, Score, Task};

/// Called from another thread when `poll` has something new.
pub type Wake = Box<dyn Fn() + Send + Sync>;

/// The same, shared by several threads.
type SharedWake = Option<Arc<dyn Fn() + Send + Sync>>;

fn call(wake: &SharedWake) {
    if let Some(w) = wake {
        w();
    }
}

/// Small random numbers that are the same on every computer (the SplitMix64 method).
#[derive(Clone, Debug)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 up to, but not including, 1.
    fn part(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}
