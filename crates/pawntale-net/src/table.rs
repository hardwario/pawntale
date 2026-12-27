// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game of two players who sit at different computers. Nothing here knows about the network, so everything that
//! can cross on the way can be tested.
//!
//! Both sides keep a table. The rules make sure that both tables agree as soon as all messages have arrived:
//! - Moves are numbered. A move that is illegal, out of turn or has the wrong number ends the meeting.
//! - `round` goes up when moves are taken back and when a new game starts. Messages from an earlier round are ignored.
//! - An ending knows after how many half-moves it was sent, and whether its sender was on move. If two endings cross,
//!   the earlier one counts, and at the same moment the one from the player on move. A move that ends the game is an
//!   ending from the player on move.
use std::time::{Duration, Instant};

use pawntale_core::{
    Bonus, Ending, Game, Reason, Timing,
    game::Info,
    shakmaty::{Color, Move},
};

use crate::{
    Event, Opponent, Question, Terms,
    message::{Ask, How, Msg, State, ms},
};

/// How long after the end of their time we wait before we may say so.
const TOLERANCE: Duration = Duration::from_secs(10);
/// A move cannot take longer than we waited for it. The clocks of two computers run a little differently.
const TOO_LONG: Duration = Duration::from_millis(100);
/// The way through the network and the turning board take this long at most.
const TOO_SHORT: Duration = Duration::from_secs(3);

/// After a capture, the clock of the next player may stand still this long, so that they can watch the scene (D-057).
pub const LONGEST_SCENE: Duration = Duration::from_secs(8);

/// The other side did something that a correct program never does.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken;

/// The smaller one counts: the number of half-moves, then the player on move (false) before the other one (true).
type Rank = (usize, bool);

/// What one side has open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Open {
    offer: bool,
    /// The number of half-moves when they last offered a draw. Once for each position is enough.
    offered: Option<usize>,
    ask: Option<Ask>,
}

#[derive(Debug)]
pub struct Table {
    with: Opponent,
    terms: Terms,
    me: Color,
    number: u32,
    round: u32,
    /// Knows only the endings that the rules bring by themselves. The one that counts is in `over`.
    game: Game,
    over: Option<(Rank, Ending)>,
    /// How we ended the game, for the other side if it did not hear it.
    my_end: Option<(usize, How)>,
    mine: Open,
    theirs: Open,
    /// The number of our last question, and of the last one of theirs that we took in.
    asked: u32,
    answered: u32,
    /// A draw offer that goes out with our next move.
    offer_next: bool,
    /// When the player on move could start to think, as far as we saw it.
    since: Instant,
    /// Whether nothing disturbed the measuring since then.
    exact: bool,
    told_time: bool,
    pub send: Vec<Msg>,
    pub events: Vec<Event>,
}

fn new_game(terms: &Terms) -> Game {
    Game::new(terms.start.clone(), terms.control, Info::default())
}

impl Table {
    pub fn new(with: Opponent, terms: Terms, me: Color, now: Instant) -> Self {
        Self {
            events: vec![Event::Started { with: with.clone(), me, terms: terms.clone(), number: 1 }],
            game: new_game(&terms),
            with,
            terms,
            me,
            number: 1,
            round: 1,
            over: None,
            my_end: None,
            mine: Open::default(),
            theirs: Open::default(),
            asked: 0,
            answered: 0,
            offer_next: false,
            since: now,
            exact: true,
            told_time: false,
            send: vec![],
        }
    }

    pub fn is_over(&self) -> bool {
        self.over.is_some()
    }

    fn len(&self) -> usize {
        self.game.len()
    }

    fn my_turn(&self) -> bool {
        self.game.turn() == self.me
    }

    fn tell(&mut self, e: Event) {
        self.events.push(e);
    }

    /// Counts this ending if there is no better one. Returns whether it counts.
    fn finish(&mut self, rank: Rank, ending: Ending) -> bool {
        let better = self.over.is_none_or(|(old, _)| rank < old);
        if better {
            self.over = Some((rank, ending));
        }
        better
    }

    /// The app may have heard, or will hear, about an older ending. The last event is the one that counts.
    fn repeat_ending(&mut self) {
        if let Some((_, e)) = self.over {
            self.tell(Event::Ended(e));
        }
    }

    /// The app did something that is not possible, because the news that prevents it were still on the way.
    /// This leads it back.
    fn correct(&mut self) {
        self.tell(Event::Corrected { len: self.len() });
        self.repeat_ending();
    }

    /// The game as it was after this many half-moves.
    fn at(&self, len: usize) -> Game {
        let mut game = self.game.clone();
        game.take_back(self.len() - len);
        game
    }

    /// How many half-moves have to go so that this player is on move again.
    fn count(&self, side: Color) -> Option<usize> {
        let count = if self.game.turn() == side { 2 } else { 1 };
        (count <= self.len()).then_some(count)
    }

    fn restart_measuring(&mut self, now: Instant, exact: bool) {
        (self.since, self.exact, self.told_time) = (now, exact, false);
    }

    fn next_round(&mut self, now: Instant) {
        self.round += 1;
        (self.over, self.my_end) = (None, None);
        (self.mine, self.theirs) = (Open::default(), Open::default());
        self.offer_next = false;
        self.restart_measuring(now, false);
    }

    fn undo(&mut self, asker: Color, now: Instant) {
        let count = self.game.take_back(self.count(asker).unwrap_or(0));
        self.next_round(now);
        self.tell(Event::TakenBack { count, len: self.len() });
    }

    fn rematch(&mut self, now: Instant) {
        self.number += 1;
        self.me = !self.me;
        self.game = new_game(&self.terms);
        self.next_round(now);
        self.tell(Event::Started {
            with: self.with.clone(),
            me: self.me,
            terms: self.terms.clone(),
            number: self.number,
        });
    }

    /// The time a player's clock showed after their last move.
    fn left(&self, side: Color) -> Option<Duration> {
        self.game.clocks()[side.fold_wb(0, 1)]
    }

    /// How long the player on move may have watched a scene. We do not know it, because everybody chooses their own.
    fn scene(&self) -> Duration {
        let captured = self.game.tree.step(self.game.last()).is_some_and(|s| s.captured.is_some());
        if captured { LONGEST_SCENE } else { Duration::ZERO }
    }

    fn delay(&self) -> Duration {
        match self.terms.control.map(|c| c.bonus) {
            Some(Bonus::Delay(d)) => d,
            _ => Duration::ZERO,
        }
    }

    // What our player does.

    pub fn play(&mut self, mv: Move, thought: Duration, left: Option<Duration>, now: Instant) {
        let len = self.len();
        // If they ended the game while we were on move, our move was made at the same time and still belongs to it.
        let was_over = self.over;
        let in_time = was_over.is_none_or(|(rank, _)| rank == (len, true));
        let uci = self.game.tree.uci(mv);
        let left = self.terms.control.and(left.or(self.left(self.me)));
        let timing = Timing { at: None, thought: Some(thought), left };
        if !self.my_turn() || !in_time || self.mine.ask.is_some() || self.game.play(mv, timing).is_err() {
            return self.correct();
        }
        // A move is also an answer.
        if std::mem::take(&mut self.theirs.offer) {
            self.tell(Event::Lapsed(Question::Draw));
        }
        if self.theirs.ask == Some(Ask::TakeBack) {
            self.theirs.ask = None;
            self.tell(Event::Lapsed(Question::TakeBack));
        }
        let offer = std::mem::take(&mut self.offer_next);
        if offer {
            (self.mine.offer, self.mine.offered) = (true, Some(len + 1));
        }
        self.restart_measuring(now, true);
        self.send.push(Msg::Move {
            round: self.round,
            len,
            uci,
            thought_ms: ms(thought),
            left_ms: left.map(ms),
            offer,
        });
        if let Some(e) = self.game.ending() {
            self.finish((len, false), e);
        }
        if was_over.is_some() {
            self.repeat_ending();
        }
    }

    /// Ends the game from our side.
    fn end(&mut self, how: How, ending: Ending) {
        let was_over = self.over.is_some();
        let len = self.len();
        if self.finish((len, !self.my_turn()), ending) {
            self.my_end = Some((len, how));
            self.send.push(Msg::End { round: self.round, len, how });
        }
        if was_over {
            self.repeat_ending();
        }
    }

    fn agree(&mut self) {
        self.theirs.offer = false;
        self.end(How::Agree, Ending { winner: None, reason: Reason::Agreement });
    }

    pub fn offer_draw(&mut self) {
        if self.is_over() {
            // The app hears about it at the same time.
        } else if self.theirs.offer {
            self.agree();
            self.repeat_ending();
        } else if self.my_turn() {
            self.offer_next = true;
        } else if self.mine.offered == Some(self.len()) {
            if !self.mine.offer {
                self.tell(Event::Declined(Question::Draw));
            }
        } else {
            (self.mine.offer, self.mine.offered) = (true, Some(self.len()));
            self.send.push(Msg::OfferDraw { round: self.round, len: self.len() });
        }
    }

    pub fn answer_draw(&mut self, yes: bool) {
        if !self.theirs.offer {
            if yes {
                self.correct();
            }
        } else if yes {
            self.agree();
        } else {
            self.theirs.offer = false;
            self.send.push(Msg::DeclineDraw { round: self.round, len: self.len() });
        }
    }

    pub fn claim_draw(&mut self) {
        match self.game.claimable() {
            Some(reason) => self.end(How::ClaimDraw, Ending { winner: None, reason }),
            None => self.correct(),
        }
    }

    pub fn resign(&mut self) {
        self.end(How::Resign, Ending { winner: Some(!self.me), reason: Reason::Resignation });
    }

    /// What it means for a player that their time was up after this many half-moves.
    fn flagged(&self, len: usize, side: Color) -> Option<Ending> {
        self.terms.control?;
        // The first move of a game is free.
        let mut game = self.at(len);
        if len == 0 || game.turn() != side || game.is_over() {
            return None;
        }
        game.flag(side);
        game.ending()
    }

    pub fn time_is_up(&mut self) {
        match self.flagged(self.len(), self.me) {
            Some(e) => self.end(How::Time, e),
            None => self.correct(),
        }
    }

    /// When we may say that the other player's time is up.
    pub fn claim_time_at(&self) -> Option<Instant> {
        if self.is_over() || self.my_turn() || self.len() == 0 || self.told_time {
            return None;
        }
        Some(self.since + self.left(!self.me)? + self.delay() + self.scene() + TOLERANCE)
    }

    /// To be called when that time has come.
    pub fn remind(&mut self, now: Instant) {
        if self.claim_time_at().is_some_and(|t| t <= now) {
            self.told_time = true;
            self.tell(Event::TheirTimeIsUp);
        }
    }

    pub fn claim_time(&mut self) {
        match self.flagged(self.len(), !self.me).filter(|_| self.told_time) {
            Some(e) => {
                self.end(How::YourTime, e);
                self.repeat_ending();
            }
            None => self.correct(),
        }
    }

    /// Only one question can be open. A rematch goes before a takeback, and the player on move goes first.
    pub fn ask(&mut self, what: Ask, now: Instant) {
        if self.mine.ask == Some(what) {
            return;
        }
        let theirs = self.theirs.ask;
        let possible = self.mine.ask.is_none()
            && match what {
                Ask::Rematch => self.is_over(),
                Ask::TakeBack => {
                    self.count(self.me).is_some()
                        && match theirs {
                            None => true,
                            Some(Ask::TakeBack) => self.my_turn(),
                            Some(Ask::Rematch) => false,
                        }
                }
            };
        if !possible {
            self.tell(Event::Declined(question(what)));
            return;
        }
        if what == Ask::Rematch && theirs == Some(Ask::Rematch) {
            return self.answer(what, true, now);
        }
        if let Some(t) = self.theirs.ask.take() {
            self.tell(Event::Lapsed(question(t)));
        }
        self.asked += 1;
        self.mine.ask = Some(what);
        self.send.push(Msg::Ask { round: self.round, len: self.len(), number: self.asked, what });
    }

    pub fn answer(&mut self, what: Ask, yes: bool, now: Instant) {
        if self.theirs.ask != Some(what) {
            return;
        }
        self.theirs.ask = None;
        self.send.push(Msg::Answer { round: self.round, number: self.answered, yes });
        if yes {
            self.carry_out(what, !self.me, now);
        }
    }

    fn carry_out(&mut self, what: Ask, asker: Color, now: Instant) {
        match what {
            Ask::TakeBack => self.undo(asker, now),
            Ask::Rematch => self.rematch(now),
        }
    }

    // What the other side says.

    /// The other player left. Whoever leaves a running game loses it.
    pub fn they_left(&mut self) {
        if !self.is_over() {
            self.finish((self.len(), true), Ending { winner: Some(self.me), reason: Reason::Abandoned });
            self.repeat_ending();
        }
    }

    pub fn receive(&mut self, msg: Msg, now: Instant) -> Result<(), Broken> {
        let round = match msg {
            Msg::Move { round, .. }
            | Msg::End { round, .. }
            | Msg::OfferDraw { round, .. }
            | Msg::DeclineDraw { round, .. }
            | Msg::Ask { round, .. }
            | Msg::Answer { round, .. } => round,
            Msg::Sync(state) => return self.merge(state, now),
            // Greetings have no place here.
            _ => return Err(Broken),
        };
        // They sent this before they knew that the game goes on from another position.
        if round < self.round {
            return Ok(());
        }
        if round > self.round {
            return Err(Broken);
        }
        match msg {
            Msg::Move { len, uci, thought_ms, left_ms, offer, .. } => {
                let thought = Duration::from_millis(thought_ms);
                self.their_move(len, &uci, thought, left_ms.map(Duration::from_millis), offer, now)
            }
            Msg::End { len, how, .. } => self.their_end(len, how, now),
            Msg::OfferDraw { len, .. } => self.their_offer(len),
            Msg::DeclineDraw { len, .. } => {
                if self.mine.offer && len == self.len() {
                    self.mine.offer = false;
                    self.tell(Event::Declined(Question::Draw));
                }
                Ok(())
            }
            Msg::Ask { len, number, what, .. } => self.their_ask(len, number, what, now),
            Msg::Answer { number, yes, .. } => {
                let Some(what) = self.mine.ask.filter(|_| number == self.asked) else {
                    // A repeated "no" does no harm.
                    return if yes { Err(Broken) } else { Ok(()) };
                };
                self.mine.ask = None;
                if yes {
                    self.carry_out(what, self.me, now);
                } else {
                    self.tell(Event::Declined(question(what)));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn their_move(
        &mut self,
        len: usize,
        uci: &str,
        thought: Duration,
        left: Option<Duration>,
        offer: bool,
        now: Instant,
    ) -> Result<(), Broken> {
        // If we ended the game while they were on move, their move was made at the same time and still belongs to it.
        let in_time = self.over.is_none_or(|(rank, _)| rank == (len, true));
        if len != self.len() || self.my_turn() || !in_time || self.theirs.ask == Some(Ask::TakeBack) {
            return Err(Broken);
        }
        if self.terms.control.is_some() != left.is_some() {
            return Err(Broken);
        }
        let mv = self.game.tree.read_uci(self.game.last(), uci).ok_or(Broken)?;
        let doubtful = self.exact && self.doubtful(thought, left, now);
        self.game.play(mv, Timing { at: None, thought: Some(thought), left }).map_err(|_| Broken)?;
        if std::mem::take(&mut self.mine.offer) {
            self.tell(Event::Declined(Question::Draw));
        }
        if self.mine.ask == Some(Ask::TakeBack) {
            self.mine.ask = None;
            self.tell(Event::Declined(Question::TakeBack));
        }
        self.restart_measuring(now, true);
        self.tell(Event::Moved { mv, thought, left, doubtful });
        if let Some(e) = self.game.ending() {
            self.finish((len, false), e);
        }
        self.repeat_ending();
        if offer && !self.is_over() {
            self.theirs.offered = Some(self.len());
            self.theirs.offer = true;
            self.tell(Event::Asked(Question::Draw));
        }
        Ok(())
    }

    fn doubtful(&self, thought: Duration, left: Option<Duration>, now: Instant) -> bool {
        // Before the first move everybody still looks around, and it costs nothing.
        if self.len() == 0 {
            return left != self.left(!self.me);
        }
        let seen = now.saturating_duration_since(self.since);
        if thought > seen + TOO_LONG || seen.saturating_sub(thought) > TOO_SHORT + self.scene() {
            return true;
        }
        let (Some(before), Some(left), Some(control)) = (self.left(!self.me), left, self.terms.control) else {
            return false;
        };
        let bonus = if let Bonus::Increment(d) = control.bonus { d } else { Duration::ZERO };
        let expected = before.saturating_sub(thought.saturating_sub(self.delay())) + bonus;
        // Times travel in whole milliseconds.
        left > expected + Duration::from_millis(10)
    }

    fn their_end(&mut self, len: usize, how: How, now: Instant) -> Result<(), Broken> {
        // They may not have seen our last move, but nothing more can be missing.
        let missing = self.len().checked_sub(len).ok_or(Broken)?;
        let they_were_on_move = missing == 0 && !self.my_turn();
        if missing > 1 || missing == 1 && self.my_turn() {
            return Err(Broken);
        }
        let game = self.at(len);
        let rank = (len, !they_were_on_move);
        if game.is_over() || self.over.is_some_and(|(old, _)| old <= rank) {
            return Ok(());
        }
        let draw = |reason| Ending { winner: None, reason };
        let ending = match how {
            How::Resign => Ending { winner: Some(self.me), reason: Reason::Resignation },
            How::Time if they_were_on_move => self.flagged(len, !self.me).ok_or(Broken)?,
            How::YourTime if !they_were_on_move => {
                // They have to wait longer than our time lasts. If our move is on its way, we cannot check it.
                let allowed = self.left(self.me).ok_or(Broken)? + self.delay();
                if missing == 0 && self.exact && now.saturating_duration_since(self.since) < allowed {
                    return Err(Broken);
                }
                self.flagged(len, self.me).ok_or(Broken)?
            }
            How::Agree if they_were_on_move && self.mine.offer => draw(Reason::Agreement),
            How::ClaimDraw => draw(game.claimable().ok_or(Broken)?),
            _ => return Err(Broken),
        };
        self.finish(rank, ending);
        self.tell(Event::Ended(ending));
        Ok(())
    }

    fn their_offer(&mut self, len: usize) -> Result<(), Broken> {
        if len < self.len() || self.is_over() {
            // A move means "no".
            return Ok(());
        }
        if self.theirs.offered == Some(len) {
            // They did not hear our answer.
            if !self.theirs.offer {
                self.send.push(Msg::DeclineDraw { round: self.round, len });
            }
            return Ok(());
        }
        if len > self.len() || !self.my_turn() {
            return Err(Broken);
        }
        (self.theirs.offer, self.theirs.offered) = (true, Some(len));
        if std::mem::take(&mut self.offer_next) {
            // Both want it.
            self.agree();
            self.repeat_ending();
        } else {
            self.tell(Event::Asked(Question::Draw));
        }
        Ok(())
    }

    fn their_ask(&mut self, len: usize, number: u32, what: Ask, now: Instant) -> Result<(), Broken> {
        // We know this question already.
        if number <= self.answered {
            return Ok(());
        }
        match what {
            Ask::TakeBack => {
                if len < self.len() || self.mine.ask == Some(Ask::Rematch) {
                    return Ok(());
                }
                if len > self.len() || self.count(!self.me).is_none() {
                    return Err(Broken);
                }
                if self.mine.ask == Some(Ask::TakeBack) && self.my_turn() {
                    return Ok(());
                }
            }
            Ask::Rematch if !self.is_over() => return Err(Broken),
            Ask::Rematch if self.mine.ask == Some(Ask::Rematch) => {
                // Both want it, and both know.
                self.rematch(now);
                return Ok(());
            }
            Ask::Rematch => {}
        }
        if let Some(m) = self.mine.ask.take() {
            self.tell(Event::Declined(question(m)));
        }
        (self.theirs.ask, self.answered) = (Some(what), number);
        self.tell(Event::Asked(question(what)));
        Ok(())
    }

    // After a lost connection.

    pub fn state(&self) -> Msg {
        let moves = self.game.moves();
        let timing = moves.last().map(|s| s.timing).unwrap_or_default();
        Msg::Sync(State {
            game: self.number,
            round: self.round,
            moves: moves.iter().map(|s| self.game.tree.uci(s.mv)).collect::<Vec<_>>().join(" "),
            thought_ms: timing.thought.map_or(0, ms),
            left_ms: timing.left.map(ms),
            end: self.my_end,
            offer: self.mine.offer,
            answered: self.answered - u32::from(self.theirs.ask.is_some()),
            ask: self.mine.ask.map(|what| (self.asked, what)),
        })
    }

    /// Nobody knows how long the connection was really lost, so times are not checked until the next move.
    pub fn resumed(&mut self, now: Instant) {
        self.restart_measuring(now, false);
    }

    /// Catches up with everything that got lost. What we know already changes nothing.
    fn merge(&mut self, theirs: State, now: Instant) -> Result<(), Broken> {
        if (theirs.game, theirs.round) < (self.number, self.round) {
            // They learn it from our state.
            return Ok(());
        }
        if theirs.round != self.round {
            let what = if theirs.game == self.number { Ask::TakeBack } else { Ask::Rematch };
            let next = theirs.round == self.round + 1 && theirs.game <= self.number + 1;
            if !next || self.mine.ask != Some(what) {
                return Err(Broken);
            }
            // They said yes.
            self.mine.ask = None;
            self.carry_out(what, self.me, now);
        }
        if theirs.game != self.number {
            return Err(Broken);
        }
        if self.asked <= theirs.answered
            && let Some(what) = self.mine.ask.take()
        {
            self.tell(Event::Declined(question(what)));
        }
        let theirs_moves: Vec<&str> = theirs.moves.split_whitespace().collect();
        let ours: Vec<String> = self.game.moves().iter().map(|s| self.game.tree.uci(s.mv)).collect();
        let len = theirs_moves.len();
        let same = theirs_moves.iter().zip(&ours).all(|(a, b)| a == b);
        if !same || len.abs_diff(ours.len()) > 1 || len < ours.len() && self.my_turn() {
            return Err(Broken);
        }
        let round = self.round;
        if len > ours.len() {
            let (uci, len) = (theirs_moves[len - 1].to_owned(), len - 1);
            let (thought_ms, left_ms) = (theirs.thought_ms, theirs.left_ms);
            self.receive(Msg::Move { round, len, uci, thought_ms, left_ms, offer: theirs.offer }, now)?;
        } else if theirs.offer {
            self.receive(Msg::OfferDraw { round, len }, now)?;
        }
        if let Some((len, how)) = theirs.end {
            self.receive(Msg::End { round, len, how }, now)?;
        }
        if let Some((number, what)) = theirs.ask {
            self.receive(Msg::Ask { round, len, number, what }, now)?;
        }
        Ok(())
    }
}

fn question(what: Ask) -> Question {
    match what {
        Ask::TakeBack => Question::TakeBack,
        Ask::Rematch => Question::Rematch,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use pawntale_core::{Start, TimeControl, shakmaty::Position};

    use super::*;

    const MATE: &str = "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5 c3b5 c6b5 c4b5 b8d7 e1c1 a8d8 d1d7 d8d7 h1d1 e7e6 b5d7 f6d7 b3b8 d7b8 d1d8";
    const S: Duration = Duration::from_secs(1);

    /// Two tables and everything that is on the way between them. White sits at `t[0]`.
    struct Pair {
        t: [Table; 2],
        /// Messages on the way to each table.
        mail: [VecDeque<Msg>; 2],
        now: Instant,
        connected: bool,
    }

    impl Pair {
        fn new(control: Option<TimeControl>) -> Self {
            Self::from(control, "")
        }

        fn from(control: Option<TimeControl>, fen: &str) -> Self {
            let start = if fen.is_empty() { Start::default() } else { Start::from_fen(fen, false).unwrap() };
            let terms = Terms { control, inviter: Color::White, start };
            let now = Instant::now();
            let t = [Color::White, Color::Black].map(|me| {
                let with =
                    Opponent { peer: iroh::SecretKey::from_bytes(&[1; 32]).public(), name: "Ema".into(), child: false };
                let mut t = Table::new(with, terms.clone(), me, now);
                t.events.clear();
                t
            });
            Self { t, mail: Default::default(), now, connected: true }
        }

        /// Puts what a table wants to say on the way. Without a connection it gets lost.
        fn post(&mut self, i: usize) {
            let new = std::mem::take(&mut self.t[i].send);
            if self.connected {
                self.mail[1 - i].extend(new);
            }
        }

        fn deliver(&mut self, i: usize) -> Result<(), Broken> {
            if let Some(m) = self.mail[i].pop_front() {
                self.t[i].receive(m, self.now)?;
                self.post(i);
            }
            Ok(())
        }

        fn settle(&mut self) {
            while self.mail.iter().any(|m| !m.is_empty()) {
                for i in 0..2 {
                    self.deliver(i).unwrap();
                }
            }
        }

        fn act(&mut self, i: usize, f: impl FnOnce(&mut Table, Instant)) {
            f(&mut self.t[i], self.now);
            self.post(i);
        }

        /// Makes a move without delivering it.
        fn start_move(&mut self, uci: &str) {
            let i = self.t[0].game.turn().fold_wb(0, 1);
            // If the last move is still on the way, the other table does not know yet that it is its turn.
            let i = if self.t[i].my_turn() { i } else { 1 - i };
            self.act(i, |t, now| {
                let mv = t.game.tree.read_uci(t.game.last(), uci).unwrap_or_else(|| panic!("{uci} is not possible"));
                let (thought, left) = (now - t.since, t.left(t.me));
                t.play(mv, thought, left, now);
            });
        }

        fn play(&mut self, moves: &str) {
            for m in moves.split_whitespace() {
                self.start_move(m);
                self.settle();
            }
        }

        fn events(&mut self, i: usize) -> Vec<Event> {
            std::mem::take(&mut self.t[i].events)
        }

        fn forget_events(&mut self) {
            self.events(0);
            self.events(1);
        }

        /// Both tables agree. Returns how the game ended and how many half-moves it has.
        fn result(&mut self) -> (Option<Ending>, usize) {
            self.settle();
            let [a, b] = &self.t;
            let list = |t: &Table| t.game.moves().iter().map(|s| t.game.tree.uci(s.mv)).collect::<Vec<_>>();
            assert_eq!(list(a), list(b));
            assert_eq!((a.number, a.round, a.me), (b.number, b.round, !b.me));
            assert_eq!(a.over.map(|o| o.1), b.over.map(|o| o.1));
            assert_eq!((a.mine.ask, b.mine.ask), (b.theirs.ask, a.theirs.ask));
            (a.over.map(|o| o.1), a.len())
        }

        fn cut(&mut self) {
            self.connected = false;
            self.mail.iter_mut().for_each(VecDeque::clear);
        }

        fn mend(&mut self) {
            self.connected = true;
            for i in 0..2 {
                let state = self.t[i].state();
                self.t[i].resumed(self.now);
                self.mail[1 - i].push_back(state);
            }
        }
    }

    fn won(winner: Color, reason: Reason) -> Option<Ending> {
        Some(Ending { winner: Some(winner), reason })
    }

    fn draw(reason: Reason) -> Option<Ending> {
        Some(Ending { winner: None, reason })
    }

    fn has(events: &[Event], e: &Event) -> bool {
        events.contains(e)
    }

    #[test]
    fn a_whole_game_to_checkmate() {
        let mut p = Pair::new(None);
        p.play(MATE);
        assert_eq!(p.result(), (won(Color::White, Reason::Checkmate), 33));
        assert_eq!(p.events(1).last(), Some(&Event::Ended(won(Color::White, Reason::Checkmate).unwrap())));
        assert!(p.events(0).iter().all(|e| matches!(e, Event::Moved { .. })), "White knows about the own checkmate");
    }

    #[test]
    fn wrong_moves_are_refused() {
        let msg = |round, len, uci: &str| Msg::Move {
            round,
            len,
            uci: uci.into(),
            thought_ms: 0,
            left_ms: None,
            offer: false,
        };
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5");
        let now = p.now;
        for (bad, why) in [
            (msg(1, 2, "e4e5"), "illegal"),
            (msg(1, 2, "e5e4"), "not their piece"),
            (msg(1, 1, "g1f3"), "an old number"),
            (msg(1, 3, "g1f3"), "a number from the future"),
            (msg(2, 2, "g1f3"), "a round from the future"),
            (msg(1, 2, "čau\u{7}"), "nonsense"),
        ] {
            assert_eq!(p.t[1].receive(bad, now), Err(Broken), "{why}");
        }
        assert_eq!(p.t[1].len(), 2);
        assert_eq!(p.t[1].receive(msg(1, 2, "g1f3"), now), Ok(()));
        assert_eq!(p.t[1].receive(msg(1, 3, "b8c6"), now), Err(Broken), "out of turn");
        let with_time =
            Msg::Move { round: 1, len: 3, uci: "b8c6".into(), thought_ms: 0, left_ms: Some(5), offer: false };
        p.t[0].game = p.t[1].game.clone();
        assert_eq!(p.t[0].receive(with_time, now), Err(Broken), "a clock in a game without a time limit");
    }

    #[test]
    fn our_own_impossible_move_is_corrected() {
        let mut p = Pair::new(None);
        p.play("e2e4");
        let mv = p.t[0].game.tree.start().position.legal_moves()[0];
        p.act(0, |t, now| t.play(mv, S, None, now));
        assert_eq!(p.events(0), [Event::Corrected { len: 1 }]);
        assert_eq!(p.result(), (None, 1));
    }

    #[test]
    fn draw_offers() {
        // On the other player's turn the offer goes out at once.
        let mut p = Pair::new(None);
        p.play("e2e4");
        p.act(0, |t, _| t.offer_draw());
        p.settle();
        assert_eq!(p.events(1).last(), Some(&Event::Asked(Question::Draw)));
        p.act(1, |t, _| t.answer_draw(false));
        p.settle();
        assert_eq!(p.events(0), [Event::Declined(Question::Draw)]);
        // Asking again in the same position changes nothing.
        p.act(0, |t, _| t.offer_draw());
        p.settle();
        assert_eq!((p.events(0), p.events(1)), (vec![Event::Declined(Question::Draw)], vec![]));
        // On the own turn it travels with the move.
        p.act(1, |t, _| t.offer_draw());
        p.settle();
        assert_eq!(p.events(0), []);
        p.play("e7e5");
        assert_eq!(p.events(0).last(), Some(&Event::Asked(Question::Draw)));
        p.act(0, |t, _| t.answer_draw(true));
        assert_eq!(p.result(), (draw(Reason::Agreement), 2));
        assert_eq!(p.events(1), [Event::Ended(draw(Reason::Agreement).unwrap())]);
    }

    #[test]
    fn a_move_answers_a_draw_offer_with_no() {
        let mut p = Pair::new(None);
        p.play("e2e4");
        p.act(0, |t, _| t.offer_draw());
        p.start_move("e7e5");
        p.settle();
        assert!(has(&p.events(0), &Event::Declined(Question::Draw)));
        // The offer reached Black after the move, so it is not shown any more.
        assert!(!has(&p.events(1), &Event::Asked(Question::Draw)));
        assert_eq!(p.result(), (None, 2));
        p.play("g1f3");
        p.act(0, |t, _| t.offer_draw());
        p.settle();
        p.play("b8c6");
        assert!(has(&p.events(1), &Event::Lapsed(Question::Draw)));
        p.act(1, |t, _| t.answer_draw(true));
        assert_eq!(p.result(), (None, 4), "too late to accept");
        assert_eq!(p.events(1), [Event::Corrected { len: 4 }], "the app is told");
    }

    #[test]
    fn two_offers_are_an_agreement() {
        // White will offer with the next move, but Black asks first.
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5");
        p.forget_events();
        p.act(0, |t, _| t.offer_draw());
        p.act(1, |t, _| t.offer_draw());
        assert_eq!(p.result(), (draw(Reason::Agreement), 2));
        let ended = Event::Ended(draw(Reason::Agreement).unwrap());
        assert_eq!((p.events(0), p.events(1)), (vec![ended.clone()], vec![ended]));
    }

    #[test]
    fn endings_that_cross() {
        use Reason::*;
        // Both resign at the same time after White's move. Black is on move, so Black's counts.
        let mut p = Pair::new(None);
        p.play("e2e4");
        p.act(0, |t, _| t.resign());
        p.act(1, |t, _| t.resign());
        assert_eq!(p.result(), (won(Color::White, Resignation), 1));
        assert_eq!(p.events(0).last(), Some(&Event::Ended(won(Color::White, Resignation).unwrap())));

        // Black accepts a draw while White, who offered it, resigns.
        let mut p = Pair::new(None);
        p.play("e2e4");
        p.act(0, |t, _| t.offer_draw());
        p.settle();
        p.act(1, |t, _| t.answer_draw(true));
        p.act(0, |t, _| t.resign());
        assert_eq!(p.result(), (draw(Agreement), 1));

        // White moves and resigns at once, while Black resigns. Black was first.
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5");
        p.act(1, |t, _| t.resign());
        p.start_move("g1f3");
        p.act(0, |t, _| t.resign());
        assert_eq!(p.result(), (won(Color::White, Resignation), 3));

        // The time of White is up while Black resigns.
        let mut p = Pair::new(Some(TimeControl::minutes(1)));
        p.play("e2e4 e7e5");
        p.act(1, |t, _| t.resign());
        p.act(0, |t, _| t.time_is_up());
        assert_eq!(p.result(), (won(Color::Black, Timeout), 2));
    }

    #[test]
    fn a_move_crosses_with_an_ending() {
        // White resigns while Black gives checkmate.
        let mut p = Pair::new(None);
        p.play("f2f3 e7e5 g2g4");
        p.forget_events();
        p.act(0, |t, _| t.resign());
        p.start_move("d8h4");
        let mate = won(Color::Black, Reason::Checkmate);
        assert_eq!(p.result(), (mate, 4));
        assert_eq!(p.events(0).last(), Some(&Event::Ended(mate.unwrap())));

        // An ordinary move still belongs to the game, but the resignation counts.
        let mut p = Pair::new(None);
        p.play("f2f3 e7e5 g2g4");
        p.forget_events();
        p.act(0, |t, _| t.resign());
        p.start_move("a7a6");
        let resigned = won(Color::Black, Reason::Resignation);
        assert_eq!(p.result(), (resigned, 4));
        let events = p.events(0);
        assert!(matches!(events[..], [Event::Moved { .. }, Event::Ended(e)] if Some(e) == resigned), "{events:?}");
        assert_eq!(p.events(1).last(), Some(&Event::Ended(resigned.unwrap())));

        // The network already knows that White resigned, but the app of Black does not and gives checkmate.
        let mut p = Pair::new(None);
        p.play("f2f3 e7e5 g2g4");
        p.act(0, |t, _| t.resign());
        p.settle();
        p.start_move("d8h4");
        assert_eq!(p.result(), (mate, 4));
        assert_eq!(p.events(1).last(), Some(&Event::Ended(mate.unwrap())), "the last event is the truth");
    }

    #[test]
    fn claiming_a_draw() {
        let mut p = Pair::new(None);
        p.play("g1f3 g8f6 f3g1 f6g8");
        p.act(0, |t, _| t.claim_draw());
        assert_eq!(p.result(), (None, 4), "it is only the second time");
        p.play("g1f3 g8f6 f3g1");
        p.act(0, |t, _| t.claim_draw());
        assert_eq!(p.result(), (None, 7));
        p.play("f6g8");
        // Both may claim. Black claims while White moves on: the move is part of the game, the claim counts.
        p.forget_events();
        p.act(1, |t, _| t.claim_draw());
        p.start_move("e2e4");
        assert_eq!(p.result(), (draw(Reason::Threefold), 9));
        assert_eq!(p.events(0), [Event::Ended(draw(Reason::Threefold).unwrap())]);

        // A resignation of the player on move counts more than a claim that crosses it.
        let mut p = Pair::new(None);
        p.play("g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1 f6g8");
        p.act(1, |t, _| t.claim_draw());
        p.act(0, |t, _| t.resign());
        assert_eq!(p.result(), (won(Color::Black, Reason::Resignation), 8));

        let mut p = Pair::from(None, "4k3/8/8/8/8/8/8/R3K3 w - - 98 80");
        p.play("a1a2 e8d8");
        p.act(0, |t, _| t.claim_draw());
        assert_eq!(p.result(), (draw(Reason::FiftyMoves), 2));
    }

    #[test]
    fn wrong_endings_are_refused() {
        let mut p = Pair::new(Some(TimeControl::minutes(1)));
        p.play("e2e4 e7e5");
        let now = p.now;
        let end = |len, how| Msg::End { round: 1, len, how };
        for (bad, why) in [
            (end(2, How::ClaimDraw), "the position is new"),
            (end(2, How::Agree), "nobody offered a draw"),
            (end(2, How::YourTime), "White is on move, not Black"),
            (end(3, How::Resign), "from the future"),
            (end(0, How::Resign), "too old"),
        ] {
            assert_eq!(p.t[1].receive(bad, now), Err(Broken), "{why}");
        }
        assert_eq!(p.t[0].receive(end(2, How::Time), now), Err(Broken), "Black is not on move");
        assert_eq!(p.t[0].receive(end(1, How::Resign), now), Err(Broken), "Black forgot the own move");
        assert_eq!(p.t[0].receive(end(2, How::YourTime), now), Err(Broken), "White has a minute left");
        assert!(!p.t[0].is_over() && !p.t[1].is_over());
    }

    #[test]
    fn takebacks() {
        // White asks while Black is thinking: only White's move goes away.
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5 g1f3");
        p.forget_events();
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        assert_eq!(p.events(1), [Event::Asked(Question::TakeBack)]);
        p.act(1, |t, now| t.answer(Ask::TakeBack, true, now));
        assert_eq!(p.result(), (None, 2));
        assert_eq!(p.events(0), [Event::TakenBack { count: 1, len: 2 }]);
        assert_eq!(p.events(1), [Event::TakenBack { count: 1, len: 2 }]);
        // White asks on the own turn: Black's answer goes away too.
        p.play("f1c4 b8c6");
        p.forget_events();
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        p.act(1, |t, now| t.answer(Ask::TakeBack, true, now));
        assert_eq!(p.result(), (None, 2));
        assert_eq!(p.events(0), [Event::TakenBack { count: 2, len: 2 }]);
        // "No" lets White go on.
        p.play("g1f3 b8c6");
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        p.act(1, |t, now| t.answer(Ask::TakeBack, false, now));
        p.settle();
        assert!(has(&p.events(0), &Event::Declined(Question::TakeBack)));
        p.play("f1b5");
        assert_eq!(p.result(), (None, 5));
    }

    #[test]
    fn nothing_to_take_back() {
        let mut p = Pair::new(None);
        for i in 0..2 {
            p.act(i, |t, now| t.ask(Ask::TakeBack, now));
            assert_eq!(p.events(i), [Event::Declined(Question::TakeBack)]);
        }
        p.play("e2e4");
        p.forget_events();
        p.act(1, |t, now| t.ask(Ask::TakeBack, now));
        assert_eq!(p.events(1), [Event::Declined(Question::TakeBack)], "Black has not moved yet");
    }

    #[test]
    fn a_move_crosses_with_a_takeback() {
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5 g1f3");
        p.forget_events();
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.start_move("b8c6");
        assert_eq!(p.result(), (None, 4), "the move means no");
        assert!(matches!(p.events(0)[..], [Event::Declined(Question::TakeBack), Event::Moved { .. }]));
        assert_eq!(p.events(1), []);
        // Whoever asks waits for the answer.
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.start_move("f1b5");
        assert!(has(&p.events(0), &Event::Corrected { len: 4 }));
        assert_eq!(p.result(), (None, 4));
    }

    #[test]
    fn two_takeback_requests_cross() {
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5 g1f3");
        p.forget_events();
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.act(1, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        // Black is on move, so Black's question counts.
        assert_eq!(p.events(0), [Event::Declined(Question::TakeBack), Event::Asked(Question::TakeBack)]);
        assert_eq!(p.events(1), []);
        p.act(0, |t, now| t.answer(Ask::TakeBack, true, now));
        assert_eq!(p.result(), (None, 1));
    }

    #[test]
    fn a_takeback_crosses_with_an_ending() {
        // White asks, loses patience and resigns, while Black agrees to the takeback. The game goes on.
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5 g1f3");
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        p.forget_events();
        p.act(0, |t, _| t.resign());
        p.act(1, |t, now| t.answer(Ask::TakeBack, true, now));
        assert_eq!(p.result(), (None, 2));
        assert_eq!(p.events(0), [Event::TakenBack { count: 1, len: 2 }]);
        // After the end a takeback opens the game again.
        let mut p = Pair::new(None);
        p.play("f2f3 e7e5 g2g4 d8h4");
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        p.act(1, |t, now| t.answer(Ask::TakeBack, true, now));
        assert_eq!(p.result(), (None, 2));
        p.play("g1h3");
        assert_eq!(p.result(), (None, 3));
    }

    #[test]
    fn rematches_swap_the_colours() {
        let mut p = Pair::new(None);
        p.play("e2e4");
        p.forget_events();
        p.act(0, |t, now| t.ask(Ask::Rematch, now));
        assert_eq!(p.events(0), [Event::Declined(Question::Rematch)], "the game is not over");
        p.act(0, |t, _| t.resign());
        p.act(0, |t, now| t.ask(Ask::Rematch, now));
        p.settle();
        assert_eq!(p.events(1).last(), Some(&Event::Asked(Question::Rematch)));
        p.act(1, |t, now| t.answer(Ask::Rematch, true, now));
        assert_eq!(p.result(), (None, 0));
        assert!(matches!(p.events(0)[..], [Event::Started { me: Color::Black, number: 2, .. }]));
        assert_eq!((p.t[1].me, p.t[1].my_turn()), (Color::White, true));
        // Both ask at the same time.
        p.act(1, |t, _| t.resign());
        p.act(1, |t, now| t.ask(Ask::Rematch, now));
        p.act(0, |t, _| t.resign());
        p.act(0, |t, now| t.ask(Ask::Rematch, now));
        assert_eq!(p.result(), (None, 0));
        assert_eq!((p.t[0].number, p.t[0].me), (3, Color::White));
        // One wants a takeback, the other one a rematch: the rematch is asked first.
        p.play("e2e4 e7e5");
        p.act(0, |t, _| t.resign());
        p.settle();
        p.forget_events();
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.act(1, |t, now| t.ask(Ask::Rematch, now));
        p.settle();
        assert_eq!(p.events(0), [Event::Declined(Question::TakeBack), Event::Asked(Question::Rematch)]);
        assert_eq!(p.events(1), []);
        p.act(0, |t, now| t.answer(Ask::Rematch, false, now));
        p.settle();
        assert_eq!(p.events(1), [Event::Declined(Question::Rematch)]);
    }

    #[test]
    fn time_is_measured_by_the_player_and_checked_by_the_other() {
        let left = |s| Some(Duration::from_secs(s));
        let check = |thought: u64, waited: u64, left: Option<Duration>| {
            let mut p = Pair::new(Some(TimeControl::with_increment(1, 2)));
            p.play("e2e4 e7e5");
            p.now += Duration::from_secs(waited);
            p.events(1);
            p.act(0, |t, now| {
                let mv = t.game.tree.read_uci(t.game.last(), "g1f3").unwrap();
                t.play(mv, Duration::from_secs(thought), left, now);
            });
            p.settle();
            let [Event::Moved { thought: t, left: l, doubtful, .. }] = p.events(1)[..] else { panic!() };
            assert_eq!((t, l), (Duration::from_secs(thought), left), "it is passed on as it came");
            doubtful
        };
        assert!(!check(20, 20, left(42)));
        assert!(!check(20, 22, left(42)), "the network and the board take their time");
        assert!(check(5, 20, left(57)), "20 seconds passed, not 5");
        assert!(check(25, 20, left(37)), "more than passed");
        assert!(check(20, 20, left(55)), "the clock does not fit the time");
    }

    #[test]
    fn time_stands_still_while_a_player_watches_a_capture() {
        let after = |moves: &str, reply: &str, scene: u32| {
            let mut p = Pair::new(Some(TimeControl::minutes(1)));
            p.play(moves);
            let claim = p.t[1].claim_time_at().unwrap() - p.now;
            p.now += S * (5 + scene);
            p.events(1);
            p.act(0, |t, now| {
                let mv = t.game.tree.read_uci(t.game.last(), reply).unwrap();
                t.play(mv, S * 5, Some(S * 55), now);
            });
            p.settle();
            let [Event::Moved { doubtful, .. }] = p.events(1)[..] else { panic!() };
            (doubtful, claim)
        };
        assert_eq!(after("e2e4 d7d5 b1c3 d5e4", "c3e4", 7), (false, S * 78));
        assert_eq!(after("e2e4 d7d5 b1c3 d5e4", "c3e4", 12), (true, S * 78), "no scene is that long");
        assert_eq!(after("e2e4 d7d5 b1c3 d5d4", "c3d5", 7), (true, S * 70), "there was nothing to watch");
    }

    #[test]
    fn a_time_claim_needs_patience() {
        let mut p = Pair::new(Some(TimeControl::with_delay(1, 5)));
        p.play("e2e4");
        assert_eq!(p.t[1].claim_time_at(), None, "Black is on move");
        p.play("e7e5");
        let at = p.t[1].claim_time_at().unwrap();
        assert_eq!(at - p.now, 75 * S);
        p.forget_events();
        p.now = at - S;
        p.t[1].remind(at - S);
        p.act(1, |t, _| t.claim_time());
        assert_eq!(p.result(), (None, 2));
        assert_eq!(p.events(1), [Event::Corrected { len: 2 }]);
        p.now = at;
        p.t[1].remind(at);
        assert_eq!(p.events(1), [Event::TheirTimeIsUp]);
        assert_eq!(p.t[1].claim_time_at(), None, "one reminder is enough");
        // White moves at the last moment. The claim counts, because White had time enough.
        p.act(1, |t, _| t.claim_time());
        p.start_move("g1f3");
        assert_eq!(p.result(), (won(Color::Black, Reason::Timeout), 3));
        let mut p = Pair::new(Some(TimeControl::minutes(1)));
        p.t[1].remind(p.now + 1000 * S);
        assert_eq!(p.events(1), [], "the first move is free");
    }

    #[test]
    fn a_lost_connection_loses_nothing() {
        // A move, an offer, an answer and a question that never arrived.
        let mut p = Pair::new(Some(TimeControl::minutes(5)));
        p.play("e2e4 e7e5");
        p.cut();
        p.act(0, |t, _| t.offer_draw());
        p.start_move("g1f3");
        p.forget_events();
        p.mend();
        assert_eq!(p.result(), (None, 3));
        assert!(matches!(p.events(1)[..], [Event::Moved { doubtful: false, .. }, Event::Asked(Question::Draw)]));
        assert_eq!(p.events(0), [], "White knew all of it");
        p.cut();
        p.act(1, |t, _| t.answer_draw(true));
        p.mend();
        assert_eq!(p.result(), (draw(Reason::Agreement), 3));
        p.cut();
        p.act(0, |t, now| t.ask(Ask::Rematch, now));
        p.mend();
        p.settle();
        p.cut();
        p.act(1, |t, now| t.answer(Ask::Rematch, true, now));
        p.start_move("d2d4");
        p.mend();
        assert_eq!(p.result(), (None, 1));
        assert_eq!(p.t[0].number, 2);
        p.mend();
        p.forget_events();
        p.settle();
        assert_eq!((p.events(0), p.events(1)), (vec![], vec![]), "hearing it twice changes nothing");
    }

    #[test]
    fn a_takeback_during_an_interruption() {
        let mut p = Pair::new(None);
        p.play("e2e4 e7e5 g1f3");
        p.act(0, |t, now| t.ask(Ask::TakeBack, now));
        p.settle();
        p.cut();
        p.act(1, |t, now| t.answer(Ask::TakeBack, true, now));
        assert_eq!((p.t[0].len(), p.t[1].len()), (3, 2));
        p.mend();
        assert_eq!(p.result(), (None, 2), "the higher round counts, although its list is shorter");
    }

    #[test]
    fn another_history_is_refused() {
        let state = |game, round, moves: &str| {
            Msg::Sync(State {
                game,
                round,
                moves: moves.into(),
                thought_ms: 0,
                left_ms: None,
                end: None,
                offer: false,
                answered: 0,
                ask: None,
            })
        };
        for (bad, why) in [
            (state(1, 1, "e2e4 c7c5"), "another move"),
            (state(1, 1, ""), "two moves less"),
            (state(1, 1, "e2e4"), "their own move is missing"),
            (state(1, 1, "e2e4 e7e5 g1f3 b8c6"), "our move is made up"),
            (state(1, 2, "e2e4"), "a takeback that nobody allowed"),
            (state(2, 2, ""), "a rematch that nobody wanted"),
        ] {
            let mut p = Pair::new(None);
            p.play("e2e4 e7e5");
            // Black is the one who tells it to White.
            let i = usize::from(why == "our move is made up");
            assert_eq!(p.t[i].receive(bad, p.now), Err(Broken), "{why}");
            assert_eq!(p.t[i].len(), 2);
        }
    }

    #[test]
    fn who_leaves_a_running_game_loses_it() {
        let mut p = Pair::new(None);
        p.play("e2e4");
        p.events(1);
        p.t[1].they_left();
        assert_eq!(p.events(1), [Event::Ended(won(Color::Black, Reason::Abandoned).unwrap())]);
        p.t[1].they_left();
        assert_eq!(p.events(1), []);
    }

    /// A small random number generator, so that every run is the same.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % sides
        }
    }

    /// What the app knows. It hears about events later than the table and follows them as their description says.
    struct App {
        game: Game,
        me: Color,
        asked: Option<Question>,
        waiting: bool,
        news: VecDeque<Event>,
    }

    impl App {
        /// Takes the ending away or puts another one there.
        fn with_ending(&mut self, ending: Option<Ending>) {
            let tree = std::mem::take(&mut self.game.tree);
            self.game = Game::from_parts(tree, Info::default(), self.game.control, ending);
        }

        fn go_back(&mut self, len: usize) {
            let too_many = self.game.len().checked_sub(len).expect("the app cannot know less");
            self.game.take_back(too_many);
            self.with_ending(None);
        }

        fn hear(&mut self, e: Event) {
            match e {
                Event::Started { me, terms, .. } => {
                    (self.game, self.me) = (new_game(&terms), me);
                    (self.asked, self.waiting) = (None, false);
                }
                Event::Moved { mv, .. } => {
                    let ending = self.game.ending();
                    self.with_ending(None);
                    self.game.play(mv, Timing::default()).expect("the app can follow");
                    if self.game.ending().is_none() {
                        self.with_ending(ending);
                    }
                }
                Event::TakenBack { len, .. } => {
                    self.go_back(len);
                    (self.asked, self.waiting) = (None, false);
                }
                Event::Corrected { len } => self.go_back(len),
                Event::Ended(e) => self.with_ending(Some(e)),
                Event::Asked(Question::Draw) if self.game.offer() == Some(self.me) => {}
                Event::Asked(Question::Draw) => self.game.offer_draw(!self.me),
                Event::Asked(q) => self.asked = Some(q),
                Event::Lapsed(Question::Draw) if self.game.offer() == Some(!self.me) => self.game.answer_draw(false),
                Event::Lapsed(q) if self.asked == Some(q) => self.asked = None,
                Event::Declined(Question::TakeBack) => self.waiting = false,
                _ => {}
            }
        }

        /// Does something that the app allows in its own view of the game.
        fn act(&mut self, dice: &mut Dice, t: &mut Table, now: Instant) {
            let mine = self.game.turn() == self.me;
            match dice.roll(24) {
                0..=13 if mine && !self.game.is_over() && !self.waiting => {
                    let moves = self.game.position().legal_moves();
                    // Knights and rooks go back and forth, which leads to repetitions.
                    let calm: Vec<_> = moves.iter().filter(|m| !m.is_zeroing()).copied().collect();
                    let choice = if calm.is_empty() || dice.roll(4) == 0 { &moves[..] } else { &calm[..] };
                    let mv = choice[dice.roll(choice.len().min(3))];
                    let left = self.game.clocks()[self.me.fold_wb(0, 1)];
                    self.game.play(mv, Timing { at: None, thought: Some(Duration::ZERO), left }).unwrap();
                    if self.asked == Some(Question::TakeBack) {
                        self.asked = None;
                    }
                    t.play(mv, Duration::ZERO, left, now);
                }
                14 if !self.game.is_over() && self.game.offer() != Some(!self.me) => {
                    self.game.offer_draw(self.me);
                    t.offer_draw();
                }
                15 | 16 if self.game.offer() == Some(!self.me) => {
                    let yes = dice.roll(2) == 0;
                    self.game.answer_draw(yes);
                    t.answer_draw(yes);
                }
                17 if self.game.claimable().is_some() => {
                    self.game.claim();
                    t.claim_draw();
                }
                18 if !self.game.is_over() && dice.roll(3) == 0 => {
                    self.game.resign(self.me);
                    t.resign();
                }
                19 if mine && !self.game.is_over() && !self.game.is_empty() && dice.roll(4) == 0 => {
                    self.game.flag(self.me);
                    t.time_is_up();
                }
                20 if !self.waiting => {
                    self.waiting = true;
                    t.ask(Ask::TakeBack, now);
                }
                21 | 22 => match self.asked.take() {
                    Some(Question::TakeBack) => t.answer(Ask::TakeBack, dice.roll(2) == 0, now),
                    Some(Question::Rematch) => t.answer(Ask::Rematch, dice.roll(2) == 0, now),
                    _ => {}
                },
                23 if self.game.is_over() => t.ask(Ask::Rematch, now),
                _ => {}
            }
        }
    }

    #[test]
    fn both_players_always_end_up_with_the_same_game() {
        let mut seen = std::collections::BTreeMap::<String, usize>::new();
        let mut nobody = Pair::new(None).t.into_iter().next().unwrap();
        for seed in 1..=10_000 {
            let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
            // Every third game starts shortly before the 50-move rule.
            let fen = if seed % 3 == 0 { "2k5/7r/8/8/8/8/R7/2K5 w - - 97 60" } else { "" };
            let mut p = Pair::from(Some(TimeControl::minutes(1)), fen);
            let mut apps = [Color::White, Color::Black].map(|me| App {
                game: new_game(&p.t[0].terms),
                me,
                asked: None,
                waiting: false,
                news: VecDeque::new(),
            });
            for _ in 0..150 {
                let i = dice.roll(2);
                match dice.roll(12) {
                    0..=3 => {
                        // Whatever is meant for an old position does not reach the table.
                        let old = |e: &Event| matches!(e, Event::Started { .. } | Event::TakenBack { .. });
                        let late = apps[i].news.iter().chain(&p.t[i].events).any(old);

                        apps[i].act(&mut dice, if late { &mut nobody } else { &mut p.t[i] }, p.now);
                        p.post(i);
                    }
                    4..=6 => p.deliver(i).unwrap_or_else(|_| panic!("seed {seed}: an honest message was refused")),
                    7..=9 => {
                        let new = p.events(i);
                        apps[i].news.extend(new);
                        for _ in 0..dice.roll(4) {
                            let Some(e) = apps[i].news.pop_front() else { break };
                            apps[i].hear(e);
                        }
                    }
                    10 if dice.roll(6) == 0 => {
                        if p.connected {
                            p.cut()
                        } else {
                            p.mend()
                        }
                    }
                    11 if p.connected && p.mail.iter().all(VecDeque::is_empty) && dice.roll(10) == 0 => {
                        p.now += 100 * S;
                        p.t[i].remind(p.now);
                        if has(&p.t[i].events, &Event::TheirTimeIsUp) {
                            p.act(i, |t, _| t.claim_time());
                        }
                    }
                    _ => {}
                }
            }
            if !p.connected {
                p.mend();
            }
            let (ending, len) = p.result();
            for (i, app) in apps.iter_mut().enumerate() {
                app.news.extend(p.events(i));
                while let Some(e) = app.news.pop_front() {
                    app.hear(e);
                }
                assert_eq!((app.game.ending(), app.game.len()), (ending, len), "seed {seed}, app {i}");
                assert_eq!((app.me, app.game.position()), (p.t[i].me, p.t[i].game.position()), "seed {seed}, app {i}");
                assert_eq!(app.waiting, p.t[i].mine.ask == Some(Ask::TakeBack), "seed {seed}, app {i} waits");
            }
            *seen.entry(format!("{:?}", ending.map(|e| e.reason))).or_default() += 1;
            *seen.entry(format!("game {}", p.t[0].number)).or_default() += 1;
        }
        // The dice reached everything that matters.
        for wanted in ["None", "Some(Resignation)", "Some(Agreement)", "Some(FiftyMoves)", "Some(Timeout)", "game 3"] {
            assert!(seen.contains_key(wanted), "{wanted} never happened: {seen:?}");
        }
    }
}
