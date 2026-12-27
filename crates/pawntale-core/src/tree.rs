// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! All moves of a game with their variations, times and notes.
use std::time::Duration;

use jiff::Timestamp;
use shakmaty::{CastlingMode, Chess, Color, File, Move, Position, Role, Square, san::SanPlus, uci::UciMove};

use crate::Start;

pub type NodeId = usize;

/// The start position, before any move.
pub const ROOT: NodeId = 0;

/// When a move was played, how long it took, and what the player's clock showed afterwards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timing {
    pub at: Option<Timestamp>,
    pub thought: Option<Duration>,
    pub left: Option<Duration>,
}

/// A move with everything needed to show it in both notations.
#[derive(Clone, Debug)]
pub struct Step {
    pub mv: Move,
    pub side: Color,
    pub role: Role,
    pub from: Square,
    /// Where the moving piece ends up. When castling, this is the square of the king.
    pub to: Square,
    pub promotion: Option<Role>,
    /// The captured piece and its square, which in en passant is not the square the pawn moves to.
    pub captured: Option<(Role, Square)>,
    /// Standard notation, such as `Nf3`.
    pub san: String,
    pub timing: Timing,
}

/// The colour of an arrow or a marked square, as other chess programs know them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Green,
    Red,
    Yellow,
    Blue,
}

/// A marked square (both ends are the same) or an arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub paint: Paint,
    pub from: Square,
    pub to: Square,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub parent: Option<NodeId>,
    /// The first one is the main continuation, the others are variations.
    pub children: Vec<NodeId>,
    /// Only the start position has none.
    pub step: Option<Step>,
    /// The position after the move.
    pub position: Chess,
    pub comment: String,
    /// Marks such as `!` (1) and `?` (2), with the numbers of the PGN standard.
    pub glyphs: Vec<u8>,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Debug)]
pub struct Tree {
    pub mode: CastlingMode,
    nodes: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IllegalMove;

impl std::fmt::Display for IllegalMove {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("illegal move")
    }
}
impl std::error::Error for IllegalMove {}

impl Default for Tree {
    fn default() -> Self {
        Self::new(Start::default())
    }
}

impl Tree {
    pub fn new(start: Start) -> Self {
        let root = Node {
            parent: None,
            children: vec![],
            step: None,
            position: start.position,
            comment: String::new(),
            glyphs: vec![],
            shapes: vec![],
        };
        Self { mode: start.mode, nodes: vec![root] }
    }

    pub fn start(&self) -> Start {
        Start { position: self.nodes[ROOT].position.clone(), mode: self.mode }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id]
    }

    pub fn position(&self, id: NodeId) -> &Chess {
        &self.nodes[id].position
    }

    /// Adds a move after `parent`. A move that is already there is not added twice.
    pub fn add(&mut self, parent: NodeId, mv: Move, timing: Timing) -> Result<NodeId, IllegalMove> {
        if let Some(&known) =
            self.nodes[parent].children.iter().find(|&&c| self.nodes[c].step.as_ref().is_some_and(|s| s.mv == mv))
        {
            return Ok(known);
        }
        let old = &self.nodes[parent].position;
        if !old.is_legal(mv) {
            return Err(IllegalMove);
        }
        let side = old.turn();
        let mut position = old.clone();
        let san = SanPlus::from_move_and_play_unchecked(&mut position, mv).to_string();
        let step = Step {
            mv,
            side,
            role: mv.role(),
            from: mv.from().ok_or(IllegalMove)?,
            to: landing(mv, side),
            promotion: mv.promotion(),
            captured: captured(mv),
            san,
            timing,
        };
        let id = self.nodes.len();
        self.nodes.push(Node {
            parent: Some(parent),
            children: vec![],
            step: Some(step),
            position,
            comment: String::new(),
            glyphs: vec![],
            shapes: vec![],
        });
        self.nodes[parent].children.push(id);
        Ok(id)
    }

    /// Finds the move that a text in UCI notation (`e2e4`) means in a position of this game.
    pub fn read_uci(&self, at: NodeId, uci: &str) -> Option<Move> {
        uci.parse::<UciMove>().ok()?.to_move(self.position(at)).ok()
    }

    pub fn uci(&self, mv: Move) -> String {
        mv.to_uci(self.mode).to_string()
    }

    /// Finds the move that a text in either notation means: `Nf3`, `nf3`, `g1f3`, `g1-f3` or `0-0`.
    pub fn read_move(&self, at: NodeId, text: &str) -> Option<Move> {
        let position = self.position(at);
        let text = text.trim().trim_end_matches(['+', '#', '!', '?']);
        let plain: String = text.chars().filter(|c| !matches!(c, '-' | '→' | '>' | ' ')).collect();
        if let Some(m) = self.read_uci(at, &plain.to_lowercase()) {
            return Some(m);
        }
        let san = |t: &str| t.parse::<SanPlus>().ok()?.san.to_move(position).ok();
        let mut upper = text.to_owned();
        if let Some(first) = upper.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        // `bxc3` can mean a pawn or a bishop. What was typed exactly counts first.
        let castle = || {
            let zero = text.replace(['0', 'o'], "O");
            zero.starts_with("O-O").then(|| san(&zero)).flatten()
        };
        // "King to c1" where the king can only get by castling.
        let king = || {
            let to = upper.strip_prefix('K')?.parse::<Square>().ok()?;
            let moves = position.legal_moves();
            moves.into_iter().find(|&m| matches!(m, Move::Castle { .. }) && landing(m, position.turn()) == to)
        };
        san(text).or_else(|| san(&upper)).or_else(castle).or_else(king)
    }

    /// The moves from the start position to this one, in order.
    pub fn path(&self, id: NodeId) -> Vec<NodeId> {
        let mut path: Vec<NodeId> =
            std::iter::successors(Some(id), |&i| self.nodes[i].parent).filter(|&i| i != ROOT).collect();
        path.reverse();
        path
    }

    /// The path to this move and then the main continuation until the end.
    pub fn line(&self, id: NodeId) -> Vec<NodeId> {
        let mut line = self.path(id);
        let mut at = id;
        while let Some(&next) = self.nodes[at].children.first() {
            line.push(next);
            at = next;
        }
        line
    }

    pub fn main_line(&self) -> Vec<NodeId> {
        self.line(ROOT)
    }

    /// The last move of the main line, or the start position.
    pub fn last(&self) -> NodeId {
        self.main_line().last().copied().unwrap_or(ROOT)
    }

    pub fn step(&self, id: NodeId) -> Option<&Step> {
        self.nodes[id].step.as_ref()
    }

    /// Cuts off a move and everything after it. Numbers of other moves stay valid.
    pub fn remove(&mut self, id: NodeId) {
        if let Some(parent) = self.nodes[id].parent {
            self.nodes[parent].children.retain(|&c| c != id);
        }
        // The last move can go completely, which keeps a game with many moves taken back small.
        if id + 1 == self.nodes.len() && id != ROOT {
            self.nodes.pop();
        }
    }

    /// Makes the variation that contains this move the main line.
    pub fn promote(&mut self, id: NodeId) {
        for id in self.path(id) {
            let parent = self.nodes[id].parent.expect("only the start has no parent");
            let children = &mut self.nodes[parent].children;
            if let Some(i) = children.iter().position(|&c| c == id) {
                children[..=i].rotate_right(1);
            }
        }
    }

    pub fn is_main(&self, id: NodeId) -> bool {
        self.path(id).into_iter().all(|i| self.nodes[self.nodes[i].parent.unwrap_or(ROOT)].children.first() == Some(&i))
    }

    /// Whether the move is still part of the game and was not removed.
    pub fn contains(&self, id: NodeId) -> bool {
        id == ROOT
            || id < self.nodes.len()
                && self
                    .path(id)
                    .into_iter()
                    .all(|i| self.nodes[self.nodes[i].parent.unwrap_or(ROOT)].children.contains(&i))
    }
}

/// Where the moving piece ends up. The rules library describes castling as "king takes rook".
pub fn landing(m: Move, side: Color) -> Square {
    match m {
        Move::Castle { king, rook } => {
            Square::from_coords(if rook.file() > king.file() { File::G } else { File::C }, side.backrank())
        }
        m => m.to(),
    }
}

/// The piece that a move captures and its square.
pub fn captured(m: Move) -> Option<(Role, Square)> {
    match m {
        Move::EnPassant { from, to } => Some((Role::Pawn, Square::from_coords(to.file(), from.rank()))),
        m => m.capture().map(|r| (r, m.to())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variations_and_promoting() {
        let mut t = Tree::default();
        let mut add = |at, m: &str| {
            let mv = t.read_move(at, m).unwrap();
            t.add(at, mv, Timing::default()).unwrap()
        };
        let e4 = add(ROOT, "e4");
        let e5 = add(e4, "e5");
        let c5 = add(e4, "c5");
        let nf3 = add(c5, "nf3");
        assert_eq!(add(e4, "e7-e5"), e5, "the same move is not added twice");
        assert_eq!(t.main_line(), [e4, e5]);
        assert!(!t.is_main(nf3));
        t.promote(nf3);
        assert_eq!(t.main_line(), [e4, c5, nf3]);
        t.remove(c5);
        assert_eq!(t.main_line(), [e4, e5]);
        assert!(!t.contains(nf3) && t.contains(e5));
    }

    #[test]
    fn typed_moves() {
        let at = |fen: &str| Tree::new(Start::from_fen(fen, false).unwrap());
        let t = at("r3k2r/pppppppp/8/8/8/2n5/PP1PPPPP/R3KB1R w KQkq - 0 1");
        let read =
            |text: &str| t.read_move(ROOT, text).map(|m| SanPlus::from_move(t.position(ROOT).clone(), m).to_string());
        assert_eq!(read("bxc3").as_deref(), Some("bxc3"), "a small b is the pawn");
        assert_eq!(read("dc3").as_deref(), None);
        assert_eq!(read("dxc3").as_deref(), Some("dxc3"));
        assert_eq!(read("B2C3").as_deref(), Some("bxc3"));
        assert_eq!(read("rg1").as_deref(), Some("Rg1"));
        assert_eq!(read("nonsense"), None);
        assert_eq!(read(""), None);
        assert_eq!(read("š"), None);
        let t = at("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        let side = |text: &str| t.read_move(ROOT, text).map(|m| landing(m, Color::White));
        for long in ["0-0-0", "o-o-o", "O-O-O", "e1c1", "Kc1"] {
            assert_eq!(side(long), Some(Square::C1), "{long}");
        }
        for short in ["0-0", "o-o", "O-O", "e1g1", "e1 → g1"] {
            assert_eq!(side(short), Some(Square::G1), "{short}");
        }
    }

    #[test]
    fn castling_and_en_passant_are_described_for_the_board() {
        let mut t = Tree::new(Start::from_fen("4k3/8/8/3pP3/8/8/8/4K2R w K d6 0 2", false).unwrap());
        let castle = t.add(ROOT, t.read_move(ROOT, "O-O").unwrap(), Timing::default()).unwrap();
        let s = t.step(castle).unwrap();
        assert_eq!((s.from, s.to, s.captured), (Square::E1, Square::G1, None));
        let ep = t.add(ROOT, t.read_move(ROOT, "exd6").unwrap(), Timing::default()).unwrap();
        assert_eq!(t.step(ep).unwrap().captured, Some((Role::Pawn, Square::D5)));
    }
}
