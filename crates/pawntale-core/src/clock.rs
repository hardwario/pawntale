// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The chess clock. It never asks for the time itself: the caller says what time it is, so that it can be tested
//! and so that it can stand still while the board turns.
use std::time::Duration;

use serde::{Deserialize, Serialize};
use shakmaty::Color;

/// What a player gets for each move besides the main time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bonus {
    #[default]
    None,
    /// Added after every move, also when the move took less.
    Increment(Duration),
    /// The clock waits this long before it starts to run.
    Delay(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeControl {
    pub base: Duration,
    pub bonus: Bonus,
}

impl TimeControl {
    pub fn minutes(minutes: u64) -> Self {
        Self { base: Duration::from_secs(minutes * 60), bonus: Bonus::None }
    }

    pub fn with_increment(minutes: u64, seconds: u64) -> Self {
        Self { base: Duration::from_secs(minutes * 60), bonus: Bonus::Increment(Duration::from_secs(seconds)) }
    }

    pub fn with_delay(minutes: u64, seconds: u64) -> Self {
        Self { base: Duration::from_secs(minutes * 60), bonus: Bonus::Delay(Duration::from_secs(seconds)) }
    }

    /// How long a game of 40 moves takes one player at most. Chess calls games under ten minutes fast.
    pub fn expected(&self) -> Duration {
        self.base
            + match self.bonus {
                Bonus::None => Duration::ZERO,
                Bonus::Increment(d) | Bonus::Delay(d) => d * 40,
            }
    }
}

#[derive(Clone, Copy, Debug)]
struct Running {
    side: Color,
    since: Duration,
    /// Time already spent on this move before the clock was stopped and started again.
    before: Duration,
    /// The first move of each game is free: it is measured, but costs nothing.
    free: bool,
}

#[derive(Clone, Debug)]
pub struct Clock {
    control: Option<TimeControl>,
    left: [Duration; 2],
    running: Option<Running>,
    /// The move that was interrupted, to go on with the same time.
    paused: Option<Running>,
}

/// What a finished move took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub thought: Duration,
    /// What the clock shows afterwards, with the increment. None without a time limit.
    pub left: Option<Duration>,
}

impl Clock {
    pub fn new(control: Option<TimeControl>) -> Self {
        Self { control, left: [control.map_or(Duration::ZERO, |c| c.base); 2], running: None, paused: None }
    }

    pub fn control(&self) -> Option<TimeControl> {
        self.control
    }

    /// Starts the time of one player. A clock that already runs for this player goes on.
    pub fn start(&mut self, side: Color, now: Duration, free: bool) {
        match self.running {
            Some(r) if r.side == side => {}
            _ => {
                let before = self.paused.take().filter(|p| p.side == side).map_or(Duration::ZERO, |p| p.before);
                self.running = Some(Running { side, since: now, before, free });
            }
        }
    }

    pub fn pause(&mut self, now: Duration) {
        if let Some(r) = self.running.take() {
            self.paused = Some(Running { before: r.before + now.saturating_sub(r.since), ..r });
        }
    }

    /// The player on move has already spent time on this move.
    pub fn begun(&self) -> bool {
        self.running.or(self.paused).is_some()
    }

    pub fn running(&self) -> Option<Color> {
        self.running.map(|r| r.side)
    }

    /// How long the player on move has been thinking.
    pub fn thought(&self, now: Duration) -> Duration {
        match (self.running, self.paused) {
            (Some(r), _) => r.before + now.saturating_sub(r.since),
            (None, Some(p)) => p.before,
            _ => Duration::ZERO,
        }
    }

    fn cost(&self, thought: Duration) -> Duration {
        match self.control.map(|c| c.bonus) {
            Some(Bonus::Delay(d)) => thought.saturating_sub(d),
            _ => thought,
        }
    }

    /// The time a player has left, or None without a time limit.
    pub fn left(&self, side: Color, now: Duration) -> Option<Duration> {
        self.control?;
        let used = match self.running.or(self.paused) {
            Some(r) if r.side == side && !r.free => self.cost(self.thought(now)),
            _ => Duration::ZERO,
        };
        Some(self.left[index(side)].saturating_sub(used))
    }

    /// While a delay is running, how much of it is left.
    pub fn delay_left(&self, now: Duration) -> Option<Duration> {
        let Some(Bonus::Delay(d)) = self.control.map(|c| c.bonus) else { return None };
        self.running.filter(|r| !r.free)?;
        Some(d.saturating_sub(self.thought(now))).filter(|d| !d.is_zero())
    }

    /// The player on move has moved. Nobody's time runs until the next `start`.
    pub fn press(&mut self, now: Duration) -> Pressed {
        let thought = self.thought(now);
        self.press_with(thought, now)
    }

    /// The same for a player on another computer, who measured the time there.
    pub fn press_with(&mut self, thought: Duration, now: Duration) -> Pressed {
        let Some(r) = self.running.or(self.paused) else { return Pressed { thought, left: None } };
        let _ = now;
        if !r.free {
            let cost = self.cost(thought);
            let bonus = match self.control.map(|c| c.bonus) {
                Some(Bonus::Increment(d)) => d,
                _ => Duration::ZERO,
            };
            let left = &mut self.left[index(r.side)];
            *left = left.saturating_sub(cost) + bonus;
        }
        (self.running, self.paused) = (None, None);
        Pressed { thought, left: self.control.map(|_| self.left[index(r.side)]) }
    }

    /// The player whose time is up.
    pub fn flag(&self, now: Duration) -> Option<Color> {
        let side = self.running?.side;
        (self.left(side, now)? == Duration::ZERO).then_some(side)
    }

    /// Sets both clocks, for example after a move was taken back or a saved game was opened. Stops the clock.
    pub fn set(&mut self, left: [Option<Duration>; 2]) {
        (self.running, self.paused) = (None, None);
        if let Some(c) = self.control {
            self.left = left.map(|l| l.unwrap_or(c.base));
        }
    }

    pub fn both(&self, now: Duration) -> [Option<Duration>; 2] {
        [Color::White, Color::Black].map(|c| self.left(c, now))
    }
}

fn index(side: Color) -> usize {
    side.fold_wb(0, 1)
}

/// `1:05:09`, `9:58`, and tenths of a second when time gets short. Rounded up, so that 0:00 means the time is up.
pub fn show(left: Duration, tenths: bool) -> String {
    let ms = left.as_millis() as u64;
    if tenths && ms < 10_000 {
        let t = ms.div_ceil(100);
        return format!("0:{:02}.{}", t / 10, t % 10);
    }
    let s = ms.div_ceil(1000);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Color::{Black, White};

    fn s(seconds: f64) -> Duration {
        Duration::from_secs_f64(seconds)
    }

    #[test]
    fn sudden_death() {
        let mut c = Clock::new(Some(TimeControl::minutes(1)));
        c.start(White, s(0.0), false);
        assert_eq!(c.left(White, s(10.0)), Some(s(50.0)));
        assert_eq!(c.press(s(20.0)), Pressed { thought: s(20.0), left: Some(s(40.0)) });
        assert_eq!(c.both(s(100.0)), [Some(s(40.0)), Some(s(60.0))], "nobody's time runs between moves");
        c.start(Black, s(100.0), false);
        assert_eq!((c.flag(s(159.9)), c.flag(s(160.0))), (None, Some(Black)));
        assert_eq!(c.left(Black, s(300.0)), Some(Duration::ZERO));
    }

    #[test]
    fn increment_and_delay() {
        let mut c = Clock::new(Some(TimeControl::with_increment(1, 5)));
        c.start(White, s(0.0), false);
        assert_eq!(c.press(s(2.0)).left, Some(s(63.0)), "a quick move gains time");
        let mut c = Clock::new(Some(TimeControl::with_delay(1, 5)));
        c.start(White, s(0.0), false);
        assert_eq!((c.left(White, s(4.0)), c.delay_left(s(4.0))), (Some(s(60.0)), Some(s(1.0))));
        assert_eq!((c.left(White, s(8.0)), c.delay_left(s(8.0))), (Some(s(57.0)), None));
        assert_eq!(c.press(s(8.0)).left, Some(s(57.0)));
        c.start(Black, s(8.0), false);
        assert_eq!(c.press(s(9.0)).left, Some(s(60.0)), "a quick move gains nothing");
    }

    #[test]
    fn increment_does_not_save_a_player_whose_time_is_up() {
        let mut c = Clock::new(Some(TimeControl { base: s(3.0), bonus: Bonus::Increment(s(2.0)) }));
        c.start(White, s(0.0), false);
        assert_eq!(c.flag(s(3.0)), Some(White));
    }

    #[test]
    fn pausing_keeps_the_thinking_time() {
        let mut c = Clock::new(Some(TimeControl::with_delay(1, 5)));
        c.start(White, s(0.0), false);
        c.pause(s(4.0));
        assert_eq!((c.running(), c.thought(s(50.0))), (None, s(4.0)));
        c.start(White, s(100.0), false);
        assert_eq!(c.press(s(104.0)), Pressed { thought: s(8.0), left: Some(s(57.0)) });
    }

    #[test]
    fn free_first_move_and_no_limit() {
        let mut c = Clock::new(Some(TimeControl::minutes(1)));
        c.start(White, s(0.0), true);
        assert_eq!((c.left(White, s(500.0)), c.flag(s(500.0))), (Some(s(60.0)), None));
        assert_eq!(c.press(s(7.0)), Pressed { thought: s(7.0), left: Some(s(60.0)) });
        let mut c = Clock::new(None);
        c.start(White, s(0.0), false);
        assert_eq!((c.left(White, s(9.0)), c.flag(s(9e6))), (None, None));
        assert_eq!(c.press(s(9.0)), Pressed { thought: s(9.0), left: None });
    }

    #[test]
    fn shown_as_text() {
        let text = [3909.0, 598.2, 9.94, 0.01, 0.0].map(|x| show(s(x), true));
        assert_eq!(text, ["1:05:09", "9:59", "0:10.0", "0:00.1", "0:00.0"]);
        assert_eq!(show(s(9.94), false), "0:10");
    }
}
