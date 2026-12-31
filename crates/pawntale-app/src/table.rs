// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies on the table: the game, who sits where, the clock, and what the player is about to do.
//! It knows nothing about drawing, so all of it can be tested.
use std::{path::PathBuf, time::Duration};

use crate::settings::Captures;
use bevy::prelude::Resource;
use pawntale_core::{
    Clock, Ending, Game, NodeId, ROOT, Start, Timing, Tree,
    file::{ChatLine, Document, Replay},
    game::Info,
    jiff::Timestamp,
    shakmaty::{Chess, Color, Move, Position, Role, Square},
    tree::{Shape, captured, landing},
};

/// Who makes the moves of one side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    /// Somebody at this computer.
    Here,
    Computer(u8),
    /// Somebody at another computer.
    Far,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose {
    /// Only decoration, such as the board on the first screen.
    Show,
    Play,
    /// Replaying and analysing: every move is allowed for both sides, and other moves become variations.
    Study,
}

/// How the board gets from the old position to the new one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Change {
    /// At once, for example when another game is opened.
    #[default]
    Jump,
    Forward,
    Back,
}

/// Something the player did that another computer has to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Move { mv: Move, thought: Duration, left: Option<Duration> },
    OfferDraw,
    AnswerDraw(bool),
    ClaimDraw,
    Resign,
    TimeIsUp,
    AskTakeBack,
    AnswerTakeBack(bool),
}

#[derive(Resource)]
pub struct Table {
    pub purpose: Purpose,
    pub game: Game,
    /// The position on the board. During a game it can be an earlier one, when somebody looks back.
    pub at: NodeId,
    pub seats: [Seat; 2],
    pub clock: Clock,
    pub paused: bool,
    pub selected: Option<Square>,
    /// A pawn has reached the end and the player has to choose a piece.
    pub promoting: Option<(Square, Square)>,
    pub premove: Option<(Square, Square)>,
    /// The other player asks to take a move back.
    pub asked_take_back: bool,
    /// We asked and wait for the answer.
    pub waiting_take_back: bool,
    pub chat: Vec<ChatLine>,
    pub replay: Replay,
    /// How captures are shown in this replay. None means as in the settings.
    pub captures: Option<Captures>,
    /// Where the game is saved.
    pub file: Option<PathBuf>,
    /// Something has changed since the last saving.
    pub unsaved: bool,
    /// Moves may be planned while the other side thinks.
    pub premoves: bool,
    /// Goes up with every change, so that the board knows when to update.
    pub version: u32,
    /// Goes up with every new game on the table.
    pub round: u32,
    pub change: Change,
    pub wishes: Vec<Wish>,
}

impl Default for Table {
    fn default() -> Self {
        Self::new(Game::default(), Purpose::Show, [Seat::Here; 2])
    }
}

pub fn index(side: Color) -> usize {
    side.fold_wb(0, 1)
}

impl Table {
    pub fn new(game: Game, purpose: Purpose, seats: [Seat; 2]) -> Self {
        let mut clock = Clock::new(game.control);
        clock.set(game.clocks());
        Self {
            purpose,
            at: game.last(),
            clock,
            game,
            seats,
            paused: false,
            selected: None,
            promoting: None,
            premove: None,
            asked_take_back: false,
            waiting_take_back: false,
            chat: vec![],
            replay: Replay::default(),
            captures: None,
            file: None,
            unsaved: false,
            premoves: false,
            version: 1,
            round: 1,
            change: Change::Jump,
            wishes: vec![],
        }
    }

    /// Puts another game on the table. The version goes on, so that the board notices.
    pub fn replace(&mut self, new: Table) {
        *self = Self {
            version: self.version.wrapping_add(1),
            round: self.round.wrapping_add(1),
            premoves: self.premoves,
            ..new
        };
    }

    pub fn start(
        &mut self,
        start: Start,
        control: Option<pawntale_core::TimeControl>,
        names: [String; 2],
        seats: [Seat; 2],
    ) {
        let [white, black] = names;
        let info = Info { white, black, started: Some(Timestamp::now()), ..Info::default() };
        self.replace(Self::new(Game::new(start, control, info), Purpose::Play, seats));
    }

    pub fn open(&mut self, document: Document, file: Option<PathBuf>) {
        let mut new = Self::new(document.game, Purpose::Study, [Seat::Here; 2]);
        (new.chat, new.replay, new.file) = (document.chat, document.replay, file);
        new.captures = Some(Captures::Plain);
        self.replace(new);
    }

    pub fn document(&self, with_chat: bool) -> Document {
        Document {
            game: self.game.clone(),
            chat: if with_chat { self.chat.clone() } else { vec![] },
            replay: self.replay.clone(),
        }
    }

    pub fn tree(&self) -> &Tree {
        &self.game.tree
    }

    /// The position on the board.
    pub fn position(&self) -> &Chess {
        self.game.tree.position(self.at)
    }

    /// Whether the board shows the latest position and not an earlier one.
    pub fn live(&self) -> bool {
        self.at == self.game.last()
    }

    pub fn seat(&self, side: Color) -> Seat {
        self.seats[index(side)]
    }

    pub fn playing(&self) -> bool {
        self.purpose == Purpose::Play && !self.game.is_over()
    }

    pub fn far(&self) -> bool {
        self.purpose == Purpose::Play && self.seats.contains(&Seat::Far)
    }

    /// Two people share this computer.
    pub fn shared(&self) -> bool {
        self.seats == [Seat::Here; 2]
    }

    /// The side that a button such as "Resign" means: the own one, or the one on move if two people share the computer.
    pub fn me(&self) -> Color {
        if self.shared() {
            return self.game.turn();
        }
        if self.seat(Color::White) == Seat::Here { Color::White } else { Color::Black }
    }

    /// Whether somebody at this computer may move now.
    pub fn my_turn(&self) -> bool {
        match self.purpose {
            Purpose::Show => false,
            Purpose::Study => true,
            Purpose::Play => {
                self.playing()
                    && self.live()
                    && !self.paused
                    && !self.waiting_take_back
                    && self.seat(self.game.turn()) == Seat::Here
            }
        }
    }

    fn may_premove(&self) -> bool {
        self.premoves && self.playing() && self.live() && !self.paused && self.seat(self.game.turn()) != Seat::Here
    }

    fn touch(&mut self, change: Change) {
        self.change = change;
        self.version = self.version.wrapping_add(1);
    }

    /// The moves of the selected piece. A promotion is listed once, not once for each piece.
    pub fn targets(&self) -> Vec<Move> {
        let Some(s) = self.selected.filter(|_| self.my_turn()) else { return vec![] };
        let moves = self.position().legal_moves();
        moves.into_iter().filter(|m| m.from() == Some(s) && m.promotion().is_none_or(|r| r == Role::Queen)).collect()
    }

    /// The squares where a click makes this move. For castling this is the king's new square and the rook,
    /// for en passant also the pawn that disappears.
    pub fn hits(&self, m: Move) -> Vec<Square> {
        let mut all = vec![landing(m, self.position().turn())];
        if let Some((_, s)) = captured(m) {
            all.push(s);
        }
        if matches!(m, Move::Castle { .. }) {
            all.push(m.to());
        }
        all
    }

    /// The move from one square to another, if the rules allow it. Promotions are found as queens.
    fn find(&self, from: Square, to: Square) -> Option<Move> {
        let moves = self.position().legal_moves();
        let mine = |m: &&Move| m.from() == Some(from) && m.promotion().is_none_or(|r| r == Role::Queen);
        // In Chess960 the king's new square can also be reached by a normal move, which then counts first.
        let direct = moves.iter().filter(mine).find(|m| !matches!(m, Move::Castle { .. }) && m.to() == to);
        direct.or_else(|| moves.iter().filter(mine).find(|m| self.hits(**m).contains(&to))).copied()
    }

    /// Somebody clicked on a square, or let a dragged piece go there.
    pub fn click(&mut self, square: Square, now: Duration) {
        if self.purpose == Purpose::Show || self.promoting.is_some() {
            return;
        }
        if self.purpose == Purpose::Play && !self.live() {
            self.go(self.game.last());
            return;
        }
        let here = self.position().board().color_at(square);
        if self.my_turn() {
            if let Some(from) = self.selected
                && self.try_move(from, square, now)
            {
                return;
            }
            let own = here == Some(self.position().turn());
            self.selected = (own && self.selected != Some(square)).then_some(square);
        } else if self.may_premove() {
            let me = self.me();
            match self.selected {
                Some(from) if from != square => {
                    self.premove = Some((from, square));
                    self.selected = None;
                }
                _ => {
                    self.premove = None;
                    self.selected = (here == Some(me) && self.selected != Some(square)).then_some(square);
                }
            }
        } else {
            self.selected = None;
        }
        self.touch(self.change);
    }

    /// Whether the piece on this square can be taken in the hand now.
    pub fn can_grab(&self, square: Square) -> bool {
        let side = if self.my_turn() {
            self.position().turn()
        } else if self.may_premove() {
            self.me()
        } else {
            return false;
        };
        self.promoting.is_none() && self.position().board().color_at(square) == Some(side)
    }

    /// Takes a piece in the hand. Returns false if it cannot be moved.
    pub fn grab(&mut self, square: Square) -> bool {
        if !self.can_grab(square) {
            return false;
        }
        self.selected = Some(square);
        self.touch(self.change);
        true
    }

    /// Puts the piece in the hand back, and forgets a planned move.
    pub fn let_go(&mut self) {
        if self.selected.take().is_some() | self.premove.take().is_some() {
            self.touch(self.change);
        }
    }

    fn try_move(&mut self, from: Square, to: Square, now: Duration) -> bool {
        let Some(m) = self.find(from, to) else { return false };
        if m.promotion().is_some() {
            self.promoting = Some((from, to));
            self.touch(self.change);
        } else {
            self.play(m, now);
        }
        true
    }

    /// The answer to the question which piece the pawn becomes. None puts the pawn back.
    pub fn promote(&mut self, role: Option<Role>, now: Duration) {
        let Some((from, to)) = self.promoting.take() else { return };
        let m =
            self.position().legal_moves().into_iter().find(|m| {
                m.from() == Some(from) && self.hits(*m).contains(&to) && role.is_some() && m.promotion() == role
            });
        match m {
            Some(m) => self.play(m, now),
            None => {
                self.selected = None;
                self.touch(self.change);
            }
        }
    }

    /// A move typed on the keyboard, in either notation.
    pub fn type_move(&mut self, text: &str, now: Duration) -> bool {
        let Some(m) = self.my_turn().then(|| self.tree().read_move(self.at, text)).flatten() else { return false };
        self.play(m, now);
        true
    }

    /// Makes a move for whoever is on move at this computer. In a study it becomes a variation if it is new.
    pub fn play(&mut self, m: Move, now: Duration) {
        if self.purpose == Purpose::Study {
            if let Ok(id) = self.game.tree.add(self.at, m, Timing::default()) {
                self.unsaved = true;
                self.arrive(id);
            }
            return;
        }
        let pressed = self.clock.press(now);
        if self.far() {
            self.wishes.push(Wish::Move { mv: m, thought: pressed.thought, left: pressed.left });
        }
        self.record(m, Timing { at: Some(Timestamp::now()), thought: Some(pressed.thought), left: pressed.left });
    }

    /// Makes a move that was thought out elsewhere: by the computer or by a player far away, who measured the time.
    pub fn receive(&mut self, m: Move, thought: Option<Duration>, now: Duration) -> bool {
        if !self.playing() || !self.game.position().is_legal(m) {
            return false;
        }
        let pressed = match thought {
            Some(t) => self.clock.press_with(t, now),
            None => self.clock.press(now),
        };
        self.follow(m, pressed, now);
        true
    }

    /// The same for a player far away, whose computer also tells what their clock shows. The move counts even if the
    /// game is over here, because it was on its way when that happened.
    pub fn receive_with(&mut self, m: Move, thought: Duration, left: Option<Duration>, now: Duration) -> bool {
        let old = self.game.ending();
        self.game.correct(self.game.len());
        let done = self.take_over(m, thought, left, now);
        if let Some(old) = old.filter(|_| !self.game.is_over()) {
            self.conclude(old);
        }
        done
    }

    fn take_over(&mut self, m: Move, thought: Duration, left: Option<Duration>, now: Duration) -> bool {
        if !self.playing() || !self.game.position().is_legal(m) {
            return false;
        }
        self.clock.start(self.game.turn(), now, self.game.is_empty());
        let side = self.game.turn();
        let mut pressed = self.clock.press_with(thought, now);
        if left.is_some() && pressed.left.is_some() {
            let mut both = self.clock.both(now);
            both[index(side)] = left;
            self.clock.set(both);
            pressed.left = left;
        }
        self.follow(m, pressed, now);
        true
    }

    fn follow(&mut self, m: Move, pressed: pawntale_core::clock::Pressed, now: Duration) {
        self.record(m, Timing { at: Some(Timestamp::now()), thought: Some(pressed.thought), left: pressed.left });
        if let Some((from, to)) = self.premove.take()
            && let Some(mut m) = self.find(from, to).filter(|_| self.my_turn())
        {
            // There is nobody to ask, so a premove always promotes to a queen.
            if let Move::Normal { promotion: Some(p), .. } = &mut m {
                *p = Role::Queen;
            }
            self.clock.start(self.game.turn(), now, false);
            self.play(m, now);
        }
    }

    /// The other computer knows better how many moves the game has. It goes on, also if it was over here.
    pub fn correct(&mut self, len: usize) {
        let fewer = len < self.game.len();
        let was_over = self.game.is_over();
        self.game.correct(len);
        if fewer {
            self.clock.set(self.game.clocks());
            self.premove = None;
            self.at = self.game.last();
            self.selected = None;
            self.promoting = None;
            self.touch(Change::Jump);
        } else if was_over && !self.game.is_over() {
            self.touch(self.change);
        }
        self.waiting_take_back &= !fewer;
        self.unsaved = true;
    }

    fn record(&mut self, m: Move, timing: Timing) {
        let looking_back = !self.live();
        if let Ok(id) = self.game.play(m, timing) {
            self.unsaved = true;
            self.asked_take_back = false;
            self.waiting_take_back = false;
            self.arrive(id);
            if looking_back {
                self.change = Change::Jump;
            }
        }
    }

    fn arrive(&mut self, id: NodeId) {
        self.at = id;
        self.selected = None;
        self.promoting = None;
        self.touch(Change::Forward);
    }

    /// Shows another position of the game.
    pub fn go(&mut self, id: NodeId) {
        if id == self.at {
            return;
        }
        let change = if self.tree().node(id).parent == Some(self.at) {
            Change::Forward
        } else if self.tree().node(self.at).parent == Some(id) {
            Change::Back
        } else {
            Change::Jump
        };
        self.at = id;
        self.selected = None;
        self.promoting = None;
        self.touch(change);
    }

    pub fn forward(&mut self) -> bool {
        let next = self.tree().node(self.at).children.first().copied();
        next.inspect(|&n| self.go(n)).is_some()
    }

    pub fn back(&mut self) -> bool {
        let last = self.tree().node(self.at).parent;
        last.inspect(|&n| self.go(n)).is_some()
    }

    /// How many half-moves have to go so that the player who asks is on move again.
    pub fn take_back_count(&self) -> usize {
        let Purpose::Play = self.purpose else { return 0 };
        let len = self.game.len();
        if self.shared() {
            return len.min(1);
        }
        // After the end of a game somebody may have been on move already.
        let count = if self.game.turn() == self.me() { 2 } else { 1 };
        if count <= len { count } else { 0 }
    }

    /// Takes back without asking. On this computer everybody sees it.
    pub fn take_back(&mut self, count: usize) {
        if self.game.take_back(count) > 0 {
            self.clock.set(self.game.clocks());
            self.premove = None;
            self.asked_take_back = false;
            self.waiting_take_back = false;
            self.unsaved = true;
            self.at = self.game.last();
            self.selected = None;
            self.promoting = None;
            self.touch(if count == 1 { Change::Back } else { Change::Jump });
        }
    }

    pub fn ask_take_back(&mut self) {
        if self.far() {
            self.waiting_take_back = true;
            self.wishes.push(Wish::AskTakeBack);
        } else {
            self.take_back(self.take_back_count());
        }
    }

    pub fn offer_draw(&mut self) {
        let me = self.me();
        if self.game.offer() == Some(!me) {
            return self.answer_draw(true);
        }
        if self.game.claimable().is_some() {
            self.game.claim();
            self.tell(Wish::ClaimDraw);
        } else {
            self.game.offer_draw(me);
            self.tell(Wish::OfferDraw);
        }
        self.settle();
    }

    pub fn answer_draw(&mut self, accept: bool) {
        self.game.answer_draw(accept);
        self.tell(Wish::AnswerDraw(accept));
        self.settle();
    }

    pub fn answer_take_back(&mut self, accept: bool) {
        self.asked_take_back = false;
        self.tell(Wish::AnswerTakeBack(accept));
    }

    pub fn resign(&mut self) {
        let me = self.me();
        self.game.resign(me);
        self.tell(Wish::Resign);
        self.settle();
    }

    /// The game ended for a reason that only the other computer knows.
    pub fn conclude(&mut self, ending: Ending) {
        self.game.conclude(ending);
        (self.asked_take_back, self.waiting_take_back) = (false, false);
        self.settle();
    }

    fn tell(&mut self, wish: Wish) {
        if self.far() {
            self.wishes.push(wish);
        }
    }

    fn settle(&mut self) {
        self.unsaved = true;
        self.selected = None;
        self.promoting = None;
        self.premove = None;
        self.touch(self.change);
    }

    /// Lets the right clock run. `still` means that nobody's time runs, because the board is turning or the
    /// connection is lost.
    pub fn tick(&mut self, now: Duration, still: bool) {
        if !self.playing() {
            self.clock.pause(now);
            return;
        }
        if still || self.paused {
            self.clock.pause(now);
            return;
        }
        // White looks around before the first move. That time is measured, but free.
        self.clock.start(self.game.turn(), now, self.game.is_empty());
        if let Some(side) = self.clock.flag(now) {
            match self.seat(side) {
                Seat::Far => {}
                _ => {
                    self.game.flag(side);
                    self.tell(Wish::TimeIsUp);
                    self.settle();
                }
            }
        }
    }

    /// Adds an arrow or a marked square, or removes it if it is already there.
    pub fn draw(&mut self, shape: Shape) {
        let shapes = &mut self.game.tree.node_mut(self.at).shapes;
        let old = shapes.len();
        shapes.retain(|s| (s.from, s.to, s.paint) != (shape.from, shape.to, shape.paint));
        if shapes.len() == old {
            shapes.retain(|s| (s.from, s.to) != (shape.from, shape.to));
            shapes.push(shape);
        }
        self.unsaved = true;
        self.touch(self.change);
    }

    /// What both clocks showed after a move.
    pub fn clocks_at(&self, id: NodeId) -> [Option<Duration>; 2] {
        let base = self.game.control.map(|c| c.base);
        let mut clocks = [base; 2];
        for step in self.tree().path(id).into_iter().filter_map(|i| self.tree().step(i)) {
            if step.timing.left.is_some() {
                clocks[index(step.side)] = step.timing.left;
            }
        }
        clocks
    }

    /// Makes the line on the board the main one.
    pub fn make_main(&mut self) {
        self.game.tree.promote(self.at);
        self.unsaved = true;
        self.touch(self.change);
    }

    /// Removes the move on the board and everything after it.
    pub fn cut(&mut self) {
        let Some(parent) = self.tree().node(self.at).parent else { return };
        let gone = self.at;
        self.go(parent);
        self.game.tree.remove(gone);
        self.unsaved = true;
    }

    pub fn move_number(&self) -> usize {
        if self.at == ROOT { 0 } else { self.tree().path(self.at).len() }
    }
}

#[cfg(test)]
mod tests {
    use pawntale_core::{Reason, TimeControl};

    use super::*;

    const T: Duration = Duration::ZERO;

    fn table(moves: &str, seats: [Seat; 2]) -> Table {
        let mut t = Table::default();
        t.start(Start::default(), Some(TimeControl::minutes(1)), ["Ema".into(), "Jonas".into()], seats);
        for m in moves.split_whitespace() {
            let mv = t.tree().read_move(t.at, m).unwrap_or_else(|| panic!("{m} is not possible"));
            t.clock.start(t.game.turn(), T, t.game.is_empty());
            t.play(mv, T);
        }
        t.wishes.clear();
        t
    }

    fn position(fen: &str, seats: [Seat; 2]) -> Table {
        let mut t = Table::default();
        t.start(Start::from_fen(fen, false).unwrap(), None, Default::default(), seats);
        t
    }

    const BOTH: [Seat; 2] = [Seat::Here, Seat::Here];

    fn last(t: &Table) -> String {
        t.game.moves().last().map(|s| s.san.clone()).unwrap_or_default()
    }

    #[test]
    fn castling_works_by_clicking_the_king_target_or_the_rook() {
        for to in [Square::G1, Square::H1] {
            let mut t = table("e4 e5 Nf3 Nc6 Bc4 Bc5", BOTH);
            t.click(Square::E1, T);
            t.click(to, T);
            assert_eq!(last(&t), "O-O");
        }
    }

    #[test]
    fn en_passant_works_on_both_squares() {
        for to in [Square::D5, Square::D6] {
            let mut t = table("e4 a6 e5 d5", BOTH);
            t.click(Square::E5, T);
            t.click(to, T);
            assert_eq!(last(&t), "exd6");
        }
    }

    #[test]
    fn promotion_asks_for_the_piece() {
        for (role, san) in [(Role::Queen, "a8=Q"), (Role::Knight, "a8=N"), (Role::Rook, "a8=R"), (Role::Bishop, "a8=B")]
        {
            let mut t = position("8/P6k/8/8/8/8/8/K7 w - - 0 1", BOTH);
            t.click(Square::A7, T);
            t.click(Square::A8, T);
            assert_eq!((t.promoting, t.game.len()), (Some((Square::A7, Square::A8)), 0));
            t.click(Square::A1, T);
            assert!(t.promoting.is_some(), "the board waits for the answer");
            t.promote(Some(role), T);
            assert_eq!(last(&t), san);
        }
        let mut t = position("8/P6k/8/8/8/8/8/K7 w - - 0 1", BOTH);
        t.click(Square::A7, T);
        t.click(Square::A8, T);
        t.promote(None, T);
        assert_eq!((t.promoting, t.game.len(), t.selected), (None, 0, None));
    }

    #[test]
    fn wrong_clicks_do_nothing() {
        let mut t = table("e4", BOTH);
        t.click(Square::E4, T);
        assert_eq!(t.selected, None, "it is Black's turn");
        t.click(Square::D7, T);
        assert_eq!(t.targets().len(), 2);
        t.click(Square::C7, T);
        assert_eq!(t.selected, Some(Square::C7), "another own piece is selected instead");
        t.click(Square::C7, T);
        assert_eq!(t.selected, None);
        assert_eq!(t.game.len(), 1);
    }

    #[test]
    fn nobody_plans_a_move_without_asking_for_it() {
        let mut t = table("e4", [Seat::Here, Seat::Far]);
        assert!(!t.can_grab(Square::E4) && !t.grab(Square::E4), "pieces stay on the board while the other one thinks");
        t.click(Square::E4, T);
        t.click(Square::D5, T);
        assert_eq!((t.selected, t.premove), (None, None));
        let reply = t.tree().read_move(t.at, "d5").unwrap();
        t.receive(reply, None, T);
        assert_eq!(t.game.len(), 2, "the answer waits for the player");
        assert!(t.can_grab(Square::E4));
    }

    #[test]
    fn premove_is_played_when_it_becomes_possible() {
        let mut t = table("e4", [Seat::Here, Seat::Far]);
        t.premoves = true;
        t.click(Square::E4, T);
        t.click(Square::D5, T);
        assert_eq!((t.premove, t.game.len()), (Some((Square::E4, Square::D5)), 1));
        let reply = t.tree().read_move(t.at, "d5").unwrap();
        assert!(t.receive(reply, Some(Duration::from_secs(3)), T));
        assert_eq!((last(&t).as_str(), t.premove), ("exd5", None));
        assert!(matches!(t.wishes[..], [Wish::Move { .. }]), "the other computer hears about it");
        // Impossible premoves disappear.
        let mut t = table("e4", [Seat::Here, Seat::Far]);
        t.premoves = true;
        t.click(Square::E4, T);
        t.click(Square::D5, T);
        let reply = t.tree().read_move(t.at, "a6").unwrap();
        t.receive(reply, None, T);
        assert_eq!((t.game.len(), t.premove), (2, None));
    }

    #[test]
    fn illegal_moves_from_elsewhere_are_refused() {
        let mut t = table("e4", [Seat::Here, Seat::Far]);
        let white = Move::Normal { role: Role::Pawn, from: Square::D2, capture: None, to: Square::D4, promotion: None };
        assert!(!t.receive(white, None, T));
        assert_eq!(t.game.len(), 1);
    }

    #[test]
    fn looking_back_during_a_game() {
        let mut t = table("e4 e5 Nf3", BOTH);
        t.back();
        assert!(!t.live() && !t.my_turn());
        assert_eq!(t.change, Change::Back);
        t.click(Square::D7, T);
        assert!(t.live(), "a click returns to the game");
        let mut t = table("e4 e5", [Seat::Here, Seat::Far]);
        t.play(t.tree().read_move(t.at, "Nf3").unwrap(), T);
        t.back();
        let reply = t.tree().read_move(t.game.last(), "Nc6").unwrap();
        t.receive(reply, None, T);
        assert!(t.live() && t.change == Change::Jump, "a new move brings the board back to the game");
    }

    #[test]
    fn taking_back_returns_the_move_to_whoever_asked() {
        let computer = [Seat::Here, Seat::Computer(1)];
        assert_eq!(table("", BOTH).take_back_count(), 0);
        assert_eq!(table("e4", BOTH).take_back_count(), 1);
        assert_eq!(table("e4", computer).take_back_count(), 1);
        assert_eq!(table("e4 e5", computer).take_back_count(), 2);
        assert_eq!(table("e4", [Seat::Computer(1), Seat::Here]).take_back_count(), 0, "Black has not moved yet");
        let mut t = table("e4 e5", computer);
        t.ask_take_back();
        assert!(t.game.is_empty() && t.my_turn());
        let mut far = table("e4 e5", [Seat::Here, Seat::Far]);
        far.ask_take_back();
        assert_eq!((far.game.len(), far.wishes.as_slice()), (2, &[Wish::AskTakeBack][..]));
        assert!(!far.my_turn(), "nobody moves until the answer comes");
    }

    #[test]
    fn clocks_follow_the_game() {
        let s = Duration::from_secs;
        let mut t = table("", BOTH);
        t.tick(s(0), false);
        t.play(t.tree().read_move(ROOT, "e4").unwrap(), s(20));
        assert_eq!(t.game.clocks(), [Some(s(60)); 2], "the first move is free");
        t.tick(s(20), true);
        t.tick(s(25), false);
        t.play(t.tree().read_move(t.at, "e5").unwrap(), s(30));
        assert_eq!(t.game.clocks(), [Some(s(60)), Some(s(55))], "time does not run while the board turns");
        t.tick(s(30), false);
        t.tick(s(89), false);
        assert!(!t.game.is_over());
        t.tick(s(90), false);
        assert_eq!(t.game.ending(), Some(Ending { winner: Some(Color::Black), reason: Reason::Timeout }));
        t.take_back(1);
        assert!(!t.game.is_over());
        assert_eq!(t.clock.both(s(100)), [Some(s(60)); 2]);
    }

    #[test]
    fn draws_and_resignation() {
        let mut t = table("Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1 Ng8", BOTH);
        t.offer_draw();
        assert_eq!(
            t.game.ending().map(|e| e.reason),
            Some(Reason::Threefold),
            "a draw that can be claimed needs no offer"
        );
        let mut t = table("e4", [Seat::Far, Seat::Here]);
        t.offer_draw();
        assert_eq!((t.game.offer(), t.wishes.as_slice()), (Some(Color::Black), &[Wish::OfferDraw][..]));
        t.resign();
        assert_eq!(t.game.ending().map(|e| e.winner), Some(Some(Color::White)));
        t.click(Square::E7, T);
        assert_eq!(t.selected, None);
    }

    #[test]
    fn study_makes_variations() {
        let mut t = table("e4 e5 Nf3", BOTH);
        t.purpose = Purpose::Study;
        t.go(ROOT);
        assert!(t.type_move("d4", T) && t.type_move("Nf6", T));
        assert_eq!(t.tree().node(ROOT).children.len(), 2);
        assert_eq!((t.game.len(), t.move_number()), (3, 2), "the main line stays");
        assert!(!t.type_move("Nf3xe9", T));
        while t.back() {}
        assert_eq!(t.at, ROOT);
        assert!(t.forward());
        assert_eq!(t.tree().step(t.at).unwrap().san, "e4");
    }
}
