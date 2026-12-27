// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A game in progress: whose turn it is, what is allowed, and when and why it is over.
use std::time::Duration;

use jiff::Timestamp;
use shakmaty::{Bitboard, Board, Chess, Color, Move, Position, Role, Square};

use crate::{NodeId, ROOT, Start, Step, TimeControl, Timing, Tree, tree::IllegalMove};

/// Why a game is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Checkmate,
    Stalemate,
    /// Neither side has enough pieces left to give checkmate.
    TooFewPieces,
    /// The same position for the fifth time. This ends the game by itself.
    Fivefold,
    /// 75 moves by each side without a capture or a pawn move. This ends the game by itself.
    SeventyFiveMoves,
    /// The same position for the third time, and a player claimed the draw.
    Threefold,
    /// 50 moves by each side without a capture or a pawn move, and a player claimed the draw.
    FiftyMoves,
    Agreement,
    Resignation,
    Timeout,
    /// The time ran out, but the other side could not give checkmate any more.
    TimeoutTooFewPieces,
    /// A player left and did not come back.
    Abandoned,
    /// The file says who won, but not why.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ending {
    /// None is a draw.
    pub winner: Option<Color>,
    pub reason: Reason,
}

impl Ending {
    pub fn result(self) -> &'static str {
        match self.winner {
            Some(Color::White) => "1-0",
            Some(Color::Black) => "0-1",
            None => "1/2-1/2",
        }
    }
}

/// Who played, where and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub white: String,
    pub black: String,
    pub event: String,
    pub site: String,
    pub round: String,
    pub started: Option<Timestamp>,
    /// The date as written in a file, such as `1851.06.21` or `1851.??.??`.
    pub date: String,
    /// Everything else a file says about the game, kept as it is.
    pub more: Vec<(String, String)>,
}

impl Info {
    pub fn name(&self, side: Color) -> &str {
        side.fold_wb(&self.white, &self.black)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Illegal,
    GameOver,
}

impl From<IllegalMove> for Refused {
    fn from(_: IllegalMove) -> Self {
        Self::Illegal
    }
}

#[derive(Clone, Debug, Default)]
pub struct Game {
    pub tree: Tree,
    pub info: Info,
    pub control: Option<TimeControl>,
    ending: Option<Ending>,
    /// Who has offered a draw. It is open until the other player moves or answers.
    offer: Option<Color>,
}

/// Two positions are the same for the rules if the same moves are possible in both.
#[derive(PartialEq)]
struct Same {
    board: Board,
    turn: Color,
    castling: Bitboard,
    en_passant: Option<Square>,
}

impl Same {
    fn of(p: &Chess) -> Self {
        Self {
            board: p.board().clone(),
            turn: p.turn(),
            castling: p.castles().castling_rights(),
            en_passant: p.legal_ep_square(),
        }
    }
}

/// How often the position after this move has been on the board, on the way to it.
pub fn repetitions(tree: &Tree, id: NodeId) -> usize {
    let now = Same::of(tree.position(id));
    // Positions from before the last capture or pawn move cannot come back.
    let reach = tree.position(id).halfmoves() as usize + 1;
    std::iter::successors(Some(id), |&i| tree.node(i).parent)
        .take(reach)
        .filter(|&i| Same::of(tree.position(i)) == now)
        .count()
}

/// The end that the rules bring by themselves, without anybody asking for it.
pub fn automatic(tree: &Tree, id: NodeId) -> Option<Ending> {
    let p = tree.position(id);
    let draw = |reason| Some(Ending { winner: None, reason });
    if p.is_checkmate() {
        return Some(Ending { winner: Some(!p.turn()), reason: Reason::Checkmate });
    }
    if p.is_stalemate() {
        return draw(Reason::Stalemate);
    }
    if p.is_insufficient_material() {
        return draw(Reason::TooFewPieces);
    }
    if p.halfmoves() >= 150 {
        return draw(Reason::SeventyFiveMoves);
    }
    if repetitions(tree, id) >= 5 {
        return draw(Reason::Fivefold);
    }
    None
}

impl Game {
    pub fn new(start: Start, control: Option<TimeControl>, info: Info) -> Self {
        let mut game = Self { tree: Tree::new(start), info, control, ending: None, offer: None };
        game.ending = automatic(&game.tree, ROOT);
        game
    }

    /// Takes over a game from a file. Only its main line is used for playing on.
    pub fn from_parts(tree: Tree, info: Info, control: Option<TimeControl>, ending: Option<Ending>) -> Self {
        let last = tree.last();
        let ending = automatic(&tree, last).or(ending);
        Self { tree, info, control, ending, offer: None }
    }

    pub fn last(&self) -> NodeId {
        self.tree.last()
    }

    pub fn position(&self) -> &Chess {
        self.tree.position(self.last())
    }

    pub fn turn(&self) -> Color {
        self.position().turn()
    }

    pub fn moves(&self) -> Vec<&Step> {
        self.tree.main_line().into_iter().filter_map(|i| self.tree.step(i)).collect()
    }

    pub fn len(&self) -> usize {
        self.tree.main_line().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    pub fn is_over(&self) -> bool {
        self.ending.is_some()
    }

    pub fn play(&mut self, mv: Move, timing: Timing) -> Result<NodeId, Refused> {
        if self.is_over() {
            return Err(Refused::GameOver);
        }
        let side = self.turn();
        let id = self.tree.add(self.last(), mv, timing)?;
        // A move is also an answer to the other player's offer. The own offer stays open.
        if self.offer == Some(!side) {
            self.offer = None;
        }
        self.ending = automatic(&self.tree, id);
        Ok(id)
    }

    /// The draw that a player may claim now. It is the same for both: the one on move claims the position on the
    /// board, and the other one claims the move just made, as the rules allow both.
    pub fn claimable(&self) -> Option<Reason> {
        if self.is_over() {
            return None;
        }
        if repetitions(&self.tree, self.last()) >= 3 {
            Some(Reason::Threefold)
        } else {
            (self.position().halfmoves() >= 100).then_some(Reason::FiftyMoves)
        }
    }

    pub fn claim(&mut self) -> bool {
        let Some(reason) = self.claimable() else { return false };
        self.end(Ending { winner: None, reason });
        true
    }

    pub fn end(&mut self, ending: Ending) {
        if self.ending.is_none() {
            self.ending = Some(ending);
            self.offer = None;
        }
    }

    /// Another computer has the last word on how the game ended.
    pub fn conclude(&mut self, ending: Ending) {
        self.ending = Some(ending);
        self.offer = None;
    }

    pub fn offer(&self) -> Option<Color> {
        self.offer
    }

    pub fn offer_draw(&mut self, side: Color) {
        if !self.is_over() {
            // Two offers at the same time are an agreement.
            if self.offer == Some(!side) {
                self.answer_draw(true);
            } else {
                self.offer = Some(side);
            }
        }
    }

    pub fn answer_draw(&mut self, accept: bool) {
        if self.offer.take().is_some() && accept {
            self.end(Ending { winner: None, reason: Reason::Agreement });
        }
    }

    pub fn resign(&mut self, side: Color) {
        self.end(Ending { winner: Some(!side), reason: Reason::Resignation });
    }

    /// The time of a player is up. The other one wins, unless they have too few pieces to ever give checkmate.
    pub fn flag(&mut self, side: Color) {
        let too_few = self.position().has_insufficient_material(!side);
        self.end(if too_few {
            Ending { winner: None, reason: Reason::TimeoutTooFewPieces }
        } else {
            Ending { winner: Some(!side), reason: Reason::Timeout }
        });
    }

    /// Takes back the last moves. A game that is over goes on. Returns how many moves were taken back.
    pub fn take_back(&mut self, count: usize) -> usize {
        let line = self.tree.main_line();
        let count = count.min(line.len());
        for &id in line.iter().rev().take(count) {
            self.tree.remove(id);
        }
        if count > 0 {
            self.offer = None;
            self.ending = automatic(&self.tree, self.last());
        }
        count
    }

    /// Another computer knows better: the game has only so many moves, and it goes on unless the rules have ended it.
    /// A draw offer stays open if no move goes away.
    pub fn correct(&mut self, len: usize) {
        self.take_back(self.len().saturating_sub(len));
        self.ending = automatic(&self.tree, self.last());
    }

    /// What both clocks showed after the last move.
    pub fn clocks(&self) -> [Option<Duration>; 2] {
        [Color::White, Color::Black].map(|c| {
            self.moves().iter().rev().find(|s| s.side == c).and_then(|s| s.timing.left).or(self.control.map(|t| t.base))
        })
    }
}

/// The pieces a player has captured until this move, worth most first.
pub fn captured_by(tree: &Tree, id: NodeId, side: Color) -> Vec<Role> {
    let mut all: Vec<Role> = tree
        .path(id)
        .into_iter()
        .filter_map(|i| tree.step(i))
        .filter(|s| s.side == side)
        .filter_map(|s| s.captured.map(|c| c.0))
        .collect();
    all.sort_by_key(|r| std::cmp::Reverse((value(*r), *r as u32)));
    all
}

/// The usual value of a piece in pawns.
pub fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 0,
    }
}

/// How many pawns White is ahead. Negative means that Black is ahead.
pub fn balance(position: &Chess) -> i32 {
    position.board().clone().into_iter().map(|(_, p)| value(p.role) * p.color.fold_wb(1, -1)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(game: &mut Game, moves: &str) {
        for m in moves.split_whitespace() {
            let mv = game.tree.read_move(game.last(), m).unwrap_or_else(|| panic!("{m} is not possible"));
            game.play(mv, Timing::default()).unwrap_or_else(|e| panic!("{m}: {e:?}"));
        }
    }

    fn game(fen: &str, moves: &str) -> Game {
        let mut g = Game::new(
            if fen.is_empty() { Start::default() } else { Start::from_fen(fen, false).unwrap() },
            None,
            Info::default(),
        );
        play(&mut g, moves);
        g
    }

    fn end(winner: Option<Color>, reason: Reason) -> Option<Ending> {
        Some(Ending { winner, reason })
    }

    #[test]
    fn checkmate_and_stalemate() {
        let g = game("", "f3 e5 g4 Qh4");
        assert_eq!(g.ending(), end(Some(Color::Black), Reason::Checkmate));
        let mut g = game("7k/5Q2/8/8/8/8/8/K7 w - - 0 1", "Qf8");
        assert_eq!(g.ending(), None);
        g = game("7k/8/8/6Q1/8/8/8/K7 w - - 0 1", "Qg6");
        assert_eq!(g.ending(), end(None, Reason::Stalemate));
        let any = g.tree.read_move(ROOT, "Qg6").unwrap();
        assert_eq!(g.play(any, Timing::default()), Err(Refused::GameOver));
    }

    #[test]
    fn too_few_pieces() {
        assert_eq!(game("8/8/8/8/8/5k2/6p1/7K w - - 0 1", "Kg1").ending(), None);
        assert_eq!(game("8/8/8/8/8/6k1/6p1/6K1 b - - 0 1", "").ending(), None);
        assert_eq!(game("8/8/8/8/8/8/k5p1/7K w - - 0 1", "Kxg2").ending(), end(None, Reason::TooFewPieces));
        assert_eq!(game("8/8/8/8/8/8/k5pB/7K w - - 0 1", "Kxg2").ending(), end(None, Reason::TooFewPieces));
    }

    #[test]
    fn threefold_must_be_claimed_and_fivefold_ends_the_game() {
        let round = "Nf3 Nf6 Ng1 Ng8 ";
        let mut g = game("", round);
        assert_eq!((repetitions(&g.tree, g.last()), g.claimable()), (2, None));
        play(&mut g, round);
        assert_eq!((g.ending(), g.claimable()), (None, Some(Reason::Threefold)));
        let mut claimed = g.clone();
        assert!(claimed.claim());
        assert_eq!(claimed.ending(), end(None, Reason::Threefold));
        play(&mut g, round);
        assert_eq!(g.ending(), None);
        play(&mut g, round);
        assert_eq!(g.ending(), end(None, Reason::Fivefold));
    }

    #[test]
    fn repetition_looks_at_castling_and_en_passant() {
        // The rook goes away and comes back, but castling is no longer possible.
        let mut g = game("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "Rg1 Kd8 Rh1 Ke8");
        assert_eq!(repetitions(&g.tree, g.last()), 1);
        play(&mut g, "Rg1 Kd8 Rh1 Ke8");
        assert_eq!((repetitions(&g.tree, g.last()), g.claimable()), (2, None));
        // Right after a double step the pawn can be captured en passant. Later it cannot.
        let mut g = game("4k3/3p4/8/4P3/8/8/8/4K3 b - - 0 1", "d5 Ke2 Ke7 Ke1 Ke8");
        assert_eq!(repetitions(&g.tree, g.last()), 1);
        play(&mut g, "Ke2 Ke7 Ke1 Ke8");
        assert_eq!(repetitions(&g.tree, g.last()), 2);
        // If nothing can capture en passant, the position counts as the same.
        let g = game("4k3/3p4/8/7P/8/8/8/4K3 b - - 0 1", "d5 Ke2 Ke7 Ke1 Ke8");
        assert_eq!(repetitions(&g.tree, g.last()), 2);
    }

    #[test]
    fn fifty_and_seventy_five_moves() {
        let g = game("4k3/8/8/8/8/8/8/R3K3 w - - 98 80", "Ra2");
        assert_eq!((g.ending(), g.claimable()), (None, None));
        let mut g = game("4k3/8/8/8/8/8/8/R3K3 w - - 98 80", "Ra2 Kd8");
        assert_eq!(g.claimable(), Some(Reason::FiftyMoves));
        assert!(g.claim());
        assert_eq!(game("4k3/8/8/8/8/8/8/R3K3 w - - 149 80", "Ra2").ending(), end(None, Reason::SeventyFiveMoves));
        // Checkmate with the last move counts more.
        let g = game("k7/8/1K6/8/8/8/8/7R w - - 149 80", "Rh8");
        assert_eq!(g.ending(), end(Some(Color::White), Reason::Checkmate));
        // A capture starts the count again.
        assert_eq!(game("4k3/8/8/8/8/8/r7/R3K3 w - - 149 80", "Rxa2").ending(), None);
    }

    #[test]
    fn draw_offers() {
        let mut g = game("", "e4");
        g.offer_draw(Color::White);
        assert_eq!(g.offer(), Some(Color::White));
        play(&mut g, "e5");
        assert_eq!(g.offer(), None, "the other player moved instead of answering");
        g.offer_draw(Color::White);
        play(&mut g, "Nf3");
        assert_eq!(g.offer(), Some(Color::White), "the own move does not take the offer back");
        g.answer_draw(false);
        assert_eq!((g.offer(), g.ending()), (None, None));
        g.offer_draw(Color::White);
        g.offer_draw(Color::Black);
        assert_eq!(g.ending(), end(None, Reason::Agreement));
    }

    #[test]
    fn time_and_resignation() {
        let mut g = game("", "e4");
        g.flag(Color::Black);
        assert_eq!(g.ending(), end(Some(Color::White), Reason::Timeout));
        g.resign(Color::White);
        assert_eq!(g.ending(), end(Some(Color::White), Reason::Timeout), "a finished game stays as it is");
        let mut g = game("4k2q/8/8/8/8/8/8/4K3 w - - 0 1", "Kd1");
        g.flag(Color::Black);
        assert_eq!(g.ending(), end(None, Reason::TimeoutTooFewPieces));
    }

    #[test]
    fn taking_back() {
        let mut g = game("", "f3 e5 g4 Qh4");
        assert_eq!(g.take_back(1), 1);
        assert_eq!((g.ending(), g.turn(), g.len()), (None, Color::Black, 3));
        play(&mut g, "Nc6");
        assert_eq!(g.take_back(99), 4);
        assert_eq!((g.take_back(1), g.is_empty()), (0, true));
    }

    #[test]
    fn captures_and_balance() {
        let g = game("", "e4 d5 exd5 Qxd5 Nc3 Qxg2 Bxg2");
        assert_eq!(captured_by(&g.tree, g.last(), Color::White), [Role::Queen, Role::Pawn]);
        assert_eq!(captured_by(&g.tree, g.last(), Color::Black), [Role::Pawn, Role::Pawn]);
        assert_eq!(balance(g.position()), 8);
    }

    #[test]
    fn a_whole_chess960_game_with_castling() {
        // King on B1, rook on A1: castling to the short side of the board jumps over nothing.
        let mut g = Game::new(
            Start::from_fen("rk5r/pppppppp/8/8/8/8/PPPPPPPP/RK5R w HAha - 0 1", true).unwrap(),
            None,
            Info::default(),
        );
        play(&mut g, "O-O-O O-O");
        let m = g.moves();
        assert_eq!((m[0].from, m[0].to), (Square::B1, Square::C1));
        assert_eq!((m[1].from, m[1].to), (Square::B8, Square::G8));
        assert_eq!(g.position().board().piece_at(Square::D1).map(|p| p.role), Some(Role::Rook));
    }
}
