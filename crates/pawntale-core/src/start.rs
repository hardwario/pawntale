// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a game starts: the usual position, a Chess960 position, or any other one.
use shakmaty::{
    Bitboard, CastlingMode, Chess, Color, EnPassantMode, File, Piece, Position, PositionErrorKinds, Role, Setup,
    Square, fen::Fen,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub position: Chess,
    /// In Chess960 the king and the rooks may start on other squares, which changes how castling is written.
    pub mode: CastlingMode,
}

impl Default for Start {
    fn default() -> Self {
        Self { position: Chess::default(), mode: CastlingMode::Standard }
    }
}

/// Why a position cannot be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The text is not a position at all.
    Unreadable,
    Empty,
    MissingKing,
    TooManyKings,
    PawnOnEdge,
    /// The player who is not on move is in check.
    WrongSideInCheck,
    TooManyPieces,
    ImpossibleCheck,
}

impl Start {
    pub fn is_standard(&self) -> bool {
        self.mode == CastlingMode::Standard && self.position == Chess::default() && self.position.fullmoves().get() == 1
    }

    pub fn fen(&self) -> String {
        Fen::from_position(&self.position, EnPassantMode::Legal).to_string()
    }

    /// Reads a position in FEN. `mode` is only needed if the text itself does not make it clear.
    pub fn from_fen(text: &str, chess960: bool) -> Result<Self, Vec<Problem>> {
        let fen: Fen = text.trim().parse().map_err(|_| vec![Problem::Unreadable])?;
        Self::from_setup(fen.into_setup(), chess960)
    }

    /// Castling rights and en passant squares that make no sense are dropped, other problems are reported.
    pub fn from_setup(setup: Setup, chess960: bool) -> Result<Self, Vec<Problem>> {
        let mode = if chess960 { CastlingMode::Chess960 } else { CastlingMode::detect(&setup) };
        // Errors carry the whole position, so they are unpacked at once.
        let mut result = setup.position::<Chess>(mode);
        if let Err(e) = result {
            result = e.ignore_invalid_castling_rights();
        }
        if let Err(e) = result {
            result = e.ignore_invalid_ep_square();
        }
        let position = result.map_err(|e| problems(e.kinds()))?;
        Ok(Self { position, mode })
    }

    /// One of the 960 positions of Chess960, with the usual numbers (518 is the normal position).
    pub fn chess960(number: u16) -> Self {
        let mut n = usize::from(number % 960);
        let mut row = [None; 8];
        let mut take = |base: usize| {
            let r = n % base;
            n /= base;
            r
        };
        row[take(4) * 2 + 1] = Some(Role::Bishop);
        row[take(4) * 2] = Some(Role::Bishop);
        let put = |row: &mut [Option<Role>; 8], nth: usize, role| {
            let i = (0..8).filter(|&i| row[i].is_none()).nth(nth).expect("there are enough free squares");
            row[i] = Some(role);
        };
        put(&mut row, take(6), Role::Queen);
        // The two knights stand on two of the five squares that are left, counted from the left.
        let pairs = [(0, 1), (0, 2), (0, 3), (0, 4), (1, 2), (1, 3), (1, 4), (2, 3), (2, 4), (3, 4)];
        let (a, b) = pairs[take(10)];
        put(&mut row, a, Role::Knight);
        put(&mut row, b - 1, Role::Knight);
        for role in [Role::Rook, Role::King, Role::Rook] {
            put(&mut row, 0, role);
        }
        let mut setup = Setup::empty();
        for (i, role) in row.into_iter().enumerate() {
            let file = File::new(i as u32);
            for color in Color::ALL {
                let at = |rank| Square::from_coords(file, rank);
                let role = role.expect("every square is filled");
                setup.board.set_piece_at(at(color.backrank()), Piece { color, role });
                setup
                    .board
                    .set_piece_at(at(color.fold_wb(shakmaty::Rank::Second, shakmaty::Rank::Seventh)), color.pawn());
                if role == Role::Rook {
                    setup.castling_rights |= Bitboard::from_square(at(color.backrank()));
                }
            }
        }
        let position = setup.position(CastlingMode::Chess960).expect("every Chess960 position is legal");
        Self { position, mode: CastlingMode::Chess960 }
    }
}

fn problems(kinds: PositionErrorKinds) -> Vec<Problem> {
    use PositionErrorKinds as K;
    [
        (K::EMPTY_BOARD, Problem::Empty),
        (K::MISSING_KING, Problem::MissingKing),
        (K::TOO_MANY_KINGS, Problem::TooManyKings),
        (K::PAWNS_ON_BACKRANK, Problem::PawnOnEdge),
        (K::OPPOSITE_CHECK, Problem::WrongSideInCheck),
        (K::TOO_MUCH_MATERIAL, Problem::TooManyPieces),
        (K::IMPOSSIBLE_CHECK, Problem::ImpossibleCheck),
    ]
    .into_iter()
    .filter(|(k, _)| kinds.contains(*k))
    .map(|(_, p)| p)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chess960_numbers() {
        let row = |n| Start::chess960(n).fen().split('/').next().unwrap().to_owned();
        assert_eq!(row(518), "rnbqkbnr");
        assert_eq!(row(0), "bbqnnrkr");
        assert_eq!(row(959), "rkrnnqbb");
        let all: std::collections::HashSet<String> = (0..960).map(row).collect();
        assert_eq!(all.len(), 960);
        for r in all {
            let at = |c| r.match_indices(c).map(|(i, _)| i).collect::<Vec<_>>();
            let (rooks, bishops, king) = (at('r'), at('b'), at('k')[0]);
            assert!(rooks[0] < king && king < rooks[1] && bishops[0] % 2 != bishops[1] % 2, "{r}");
        }
    }

    #[test]
    fn positions_from_text() {
        assert!(
            Start::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", false).unwrap().is_standard()
        );
        let problem = |fen| Start::from_fen(fen, false).unwrap_err();
        assert_eq!(problem("hello"), [Problem::Unreadable]);
        assert_eq!(problem("8/8/8/8/8/8/8/4K3 w - - 0 1"), [Problem::MissingKing]);
        assert_eq!(problem("4k3/8/8/8/8/8/8/P3K3 w - - 0 1"), [Problem::PawnOnEdge]);
        assert_eq!(problem("4k3/4R3/8/8/8/8/8/4K3 w - - 0 1"), [Problem::WrongSideInCheck]);
        // Castling rights without a rook are dropped.
        assert_eq!(
            Start::from_fen("4k3/8/8/8/8/8/8/4K3 w KQkq - 0 1", false).unwrap().fen(),
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1"
        );
    }
}
