// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Names of openings. The list is made by the Lichess project and is in the public domain (CC0), see
//! <https://github.com/lichess-org/chess-openings>.
use std::{collections::HashMap, sync::OnceLock};

use shakmaty::{Chess, EnPassantMode, Position, san::SanPlus, zobrist::Zobrist64};

use crate::{NodeId, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opening {
    /// The code of the Encyclopaedia of Chess Openings, such as `C60`.
    pub eco: &'static str,
    /// The usual English name, such as `Ruy Lopez`.
    pub name: &'static str,
}

const FILES: [&str; 5] = [
    include_str!("../data/openings/a.tsv"),
    include_str!("../data/openings/b.tsv"),
    include_str!("../data/openings/c.tsv"),
    include_str!("../data/openings/d.tsv"),
    include_str!("../data/openings/e.tsv"),
];

/// No opening in the list has more half-moves.
const LONGEST: usize = 40;

fn key(p: &Chess) -> u64 {
    p.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// Openings are found by position, so another order of moves leads to the same name.
fn book() -> &'static HashMap<u64, Opening> {
    static BOOK: OnceLock<HashMap<u64, Opening>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let mut book = HashMap::new();
        for line in FILES.iter().flat_map(|f| f.lines().skip(1)) {
            let mut parts = line.split('\t');
            let (Some(eco), Some(name), Some(moves)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let mut p = Chess::default();
            for san in moves.split(' ').filter(|w| !w.ends_with('.')) {
                let mv = san.parse::<SanPlus>().ok().and_then(|s| s.san.to_move(&p).ok());
                p.play_unchecked(mv.expect("the list has only legal moves"));
            }
            book.entry(key(&p)).or_insert(Opening { eco, name });
        }
        book
    })
}

/// The most exact name for the moves until this one.
pub fn find(tree: &Tree, id: NodeId) -> Option<Opening> {
    if !tree.start().is_standard() {
        return None;
    }
    let path = tree.path(id);
    path.iter().take(LONGEST).rev().find_map(|&i| book().get(&key(tree.position(i))).copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ROOT, Timing};

    fn name(moves: &str) -> Option<&'static str> {
        let mut t = Tree::default();
        let mut at = ROOT;
        for m in moves.split(' ') {
            at = t.add(at, t.read_move(at, m).unwrap(), Timing::default()).unwrap();
        }
        find(&t, at).map(|o| o.name)
    }

    #[test]
    fn known_openings() {
        assert_eq!(name("e4 e5 Nf3 Nc6 Bb5"), Some("Ruy Lopez"));
        assert_eq!(name("Nf3 Nc6 e4 e5 Bb5"), Some("Ruy Lopez"), "in another order");
        assert_eq!(name("e4 e5 Nf3 Nc6 Bb5 h6 a4 a5"), Some("Ruy Lopez"), "the last known name stays");
        assert!(book().len() > 3500);
        let moves = |l: &str| l.split('\t').nth(2).unwrap_or("").split(' ').filter(|w| !w.ends_with('.')).count();
        assert!(FILES.iter().flat_map(|f| f.lines()).map(moves).max().unwrap() <= LONGEST);
    }
}
