// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own simple player, for people who are still learning. Stockfish's adjustable strength starts far above them.
//!
//! It makes mistakes the way people do. Before each move it decides which replies and chances it does not notice,
//! and then it looks for a good move among the things that it did notice. Long moves and knight moves are missed
//! more often than a neighbouring pawn, and the piece that has just moved is seldom missed. So it loses pieces now
//! and then, but it never moves without a reason.
use pawntale_core::{
    Start,
    shakmaty::{
        Bitboard, Chess, Color, EnPassantMode, Move, MoveList, Position, Role, Square, attacks, zobrist::Zobrist64,
    },
};

use crate::Dice;

/// How well a level plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Half-moves looked ahead, including the own move. After that only captures are followed.
    pub depth: u8,
    /// How far captures are followed.
    pub captures: u8,
    /// The chance of not noticing a reply of the opponent.
    pub blind: f32,
    /// The chance of not noticing an own move.
    pub absent: f32,
    /// The chance of seeing a checkmate in one move.
    pub mate: f32,
    /// How unsure it is about the value of a move, in hundredths of a pawn.
    pub unsure: i32,
    /// How much it likes to capture and to give check, in hundredths of a pawn.
    pub eager: i32,
}

pub const STYLES: [Style; 5] = [
    Style { depth: 1, captures: 1, blind: 0.75, absent: 0.35, mate: 0.5, unsure: 130, eager: 60 },
    Style { depth: 1, captures: 2, blind: 0.50, absent: 0.18, mate: 1.0, unsure: 90, eager: 45 },
    Style { depth: 2, captures: 2, blind: 0.44, absent: 0.16, mate: 1.0, unsure: 85, eager: 30 },
    Style { depth: 2, captures: 3, blind: 0.25, absent: 0.08, mate: 1.0, unsure: 50, eager: 20 },
    Style { depth: 2, captures: 4, blind: 0.12, absent: 0.03, mate: 1.0, unsure: 30, eager: 10 },
];

/// As good as it can be, without mistakes on purpose. For hints when Stockfish is missing.
pub const CAREFUL: Style = Style { depth: 3, captures: 6, blind: 0.0, absent: 0.0, mate: 1.0, unsure: 0, eager: 0 };

/// For the time when only the win is left to do.
const FINISH: Style = Style { depth: 3, captures: 1, blind: 0.0, absent: 0.0, mate: 1.0, unsure: 4, eager: 0 };

const MATE: i32 = 100_000;
/// Protects slow computers from positions with very many captures.
const MOST_POSITIONS: u32 = 25_000;

/// Chooses a move. The same question with the same seed always gets the same answer. None if the game is over.
pub fn choose(start: &Start, moves: &[Move], mut style: Style, seed: u64) -> Option<Move> {
    let mut position = start.position.clone();
    let mut seen = vec![key(&position)];
    for &m in moves {
        position.play_unchecked(m);
        seen.push(key(&position));
    }
    let mut dice = Dice(seed ^ (seen.len() as u64) << 32);
    let all = position.legal_moves();
    if all.len() < 2 {
        return all.first().copied();
    }
    // Even a beginner knows what to do when the opponent has only the king left. Otherwise games would never end.
    let balance = evaluate(&position) * view(&position);
    if balance > 400 && alone(&position, !position.turn()) {
        style = FINISH;
    }
    if let Some(&m) = all.iter().find(|&&m| after(&position, m).is_checkmate())
        && dice.part() < style.mate
    {
        return Some(m);
    }

    let last = moves.last().map(|m| m.to());
    let mut search = Search { style, salt: dice.next(), last, left: MOST_POSITIONS };
    let mut best: Option<(i32, Move)> = None;
    for &m in &all {
        if search.missed(m, style.absent, last) {
            continue;
        }
        let next = after(&position, m);
        // Worse moves need no exact value, but doubt and liking can still move them up by this much.
        let floor = best.map_or(-MATE, |b| b.0 - style.unsure - 2 * style.eager);
        let mut value = -search.look(&next, m.to(), style.depth - 1, 1, -MATE, -floor);
        if value.abs() < MATE / 2 {
            let doubt = (dice.part() + dice.part() - 1.0) * style.unsure as f32;
            value += doubt as i32;
            value += if m.is_capture() { style.eager } else { 0 };
            value += if next.is_check() { style.eager } else { 0 };
        }
        // Going back to an old position leads nowhere for the side that is winning.
        if balance > 150 && (next.halfmoves() > 90 || seen.contains(&key(&next))) || next.is_stalemate() {
            value = value.min(0);
        }
        if best.is_none_or(|b| value > b.0) {
            best = Some((value, m));
        }
    }
    best.map(|b| b.1).or_else(|| all.first().copied())
}

fn after(position: &Chess, m: Move) -> Chess {
    let mut next = position.clone();
    next.play_unchecked(m);
    next
}

fn key(p: &Chess) -> u64 {
    p.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

fn view(p: &Chess) -> i32 {
    p.turn().fold_wb(1, -1)
}

struct Search {
    style: Style,
    /// Decides what is not noticed. It stays the same while thinking about one move.
    salt: u64,
    /// Where the opponent has just moved to.
    last: Option<Square>,
    left: u32,
}

impl Search {
    /// Whether a move is not noticed. The same move is missed everywhere in the search. `before` is where the last
    /// piece went: whether it can be captured there is the first thing that people look at.
    fn missed(&self, m: Move, chance: f32, before: Option<Square>) -> bool {
        let Some(from) = m.from() else { return false };
        let (df, dr) = (from.file().distance(m.to().file()), from.rank().distance(m.to().rank()));
        let hard = match m.role() {
            Role::Knight => 1.2,
            Role::Pawn => 0.6,
            _ if df.max(dr) >= 4 => 1.4,
            _ if df.max(dr) <= 1 => 0.6,
            _ => 1.0,
        };
        let fresh = if self.last == Some(from) || before == Some(m.to()) { 0.5 } else { 1.0 };
        let spot = u64::from(u32::from(from)) * 64 + u64::from(u32::from(m.to()));
        Dice(self.salt ^ spot.wrapping_mul(0xD6E8_FEB8_6659_FD93)).part() < chance * hard * fresh
    }

    /// The value for the side on move, by the usual search with two limits.
    fn look(&mut self, p: &Chess, before: Square, depth: u8, ply: u8, mut low: i32, high: i32) -> i32 {
        if p.halfmoves() >= 100 || p.is_insufficient_material() {
            return 0;
        }
        if depth == 0 {
            return self.captures(p, before, self.style.captures, ply, low, high);
        }
        let mut moves = p.legal_moves();
        if moves.is_empty() {
            return if p.is_check() { i32::from(ply) - MATE } else { 0 };
        }
        sort(&mut moves);
        let mut best = None;
        for &m in &moves {
            if ply % 2 == 1 && self.missed(m, self.style.blind, Some(before)) {
                continue;
            }
            let value = -self.look(&after(p, m), m.to(), depth - 1, ply + 1, -high, -low);
            best = best.max(Some(value));
            low = low.max(value);
            if low >= high {
                break;
            }
        }
        // It noticed no reply at all, so it judges the position as it is.
        best.unwrap_or_else(|| evaluate(p) * view(p))
    }

    /// Follows captures until the position is quiet.
    fn captures(&mut self, p: &Chess, before: Square, depth: u8, ply: u8, mut low: i32, high: i32) -> i32 {
        if p.is_check() && p.legal_moves().is_empty() {
            return i32::from(ply) - MATE;
        }
        let quiet = evaluate(p) * view(p);
        low = low.max(quiet);
        if low >= high || depth == 0 || self.left == 0 {
            return quiet;
        }
        self.left -= 1;
        let mut best = quiet;
        let mut moves = p.capture_moves();
        sort(&mut moves);
        for &m in &moves {
            if ply % 2 == 1 && self.missed(m, self.style.blind, Some(before)) {
                continue;
            }
            best = best.max(-self.captures(&after(p, m), m.to(), depth - 1, ply + 1, -high, -low));
            low = low.max(best);
            if low >= high {
                break;
            }
        }
        best
    }
}

/// The most promising moves first: big pieces captured by small ones.
fn sort(moves: &mut MoveList) {
    moves.sort_by_key(|m| {
        let gain = m.capture().map_or(0, |r| 10 * worth(r) - worth(m.role())) + m.promotion().map_or(0, worth);
        (-gain, u32::from(m.to()))
    });
}

fn worth(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight => 310,
        Role::Bishop => 325,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 0,
    }
}

/// Only the king is left.
fn alone(p: &Chess, side: Color) -> bool {
    p.board().by_color(side).count() == 1
}

/// How far a square is from the middle of the board: 0 in the middle, 6 in a corner.
fn out(s: Square) -> i32 {
    let (f, r) = (u32::from(s.file()) as i32, u32::from(s.rank()) as i32);
    let from_middle = |x: i32| if x < 4 { 3 - x } else { x - 4 };
    from_middle(f) + from_middle(r)
}

/// The value of a position for White in hundredths of a pawn: the pieces and roughly where they stand.
fn evaluate(p: &Chess) -> i32 {
    let board = p.board();
    let big = board.queens().count() * 2 + board.rooks().count() + board.knights().count() + board.bishops().count();
    let end = big <= 6;
    let mut sum = 0;
    for side in Color::ALL {
        let mut own = 0;
        for s in board.by_color(side) {
            let role = board.role_at(s).unwrap_or(Role::Pawn);
            let row = side.fold_wb(u32::from(s.rank()), 7 - u32::from(s.rank())) as i32;
            let place = match role {
                Role::Pawn => {
                    let centre = row.min(4)
                        * match u32::from(s.file()) {
                            3 | 4 => 12,
                            2 | 5 => 4,
                            _ => 2,
                        };
                    centre
                        + if end {
                            row * row * 2
                        } else if row >= 5 {
                            30
                        } else {
                            0
                        }
                }
                Role::Knight => 24 - 9 * out(s),
                Role::Bishop => 12 - 4 * out(s) - if row == 0 { 12 } else { 0 },
                Role::Rook => {
                    if row == 6 {
                        20
                    } else {
                        0
                    }
                }
                Role::Queen => -out(s),
                Role::King if end => -7 * out(s),
                Role::King => {
                    if row > 0 {
                        -25 * row
                    } else {
                        5 * out(s)
                    }
                }
            };
            own += worth(role) + place;
        }
        // Against a lonely king: drive it to the edge and come closer with the own king.
        if alone(p, !side)
            && let (Some(us), Some(them)) = (board.king_of(side), board.king_of(!side))
        {
            let near = 7 - us.distance(them) as i32;
            let room = (attacks::king_attacks(them) & !guarded(p, side)).count() as i32;
            own += 25 * out(them) + 12 * near - 6 * room;
        }
        sum += side.fold_wb(own, -own);
    }
    sum
}

/// All squares that a side attacks.
fn guarded(p: &Chess, side: Color) -> Bitboard {
    let board = p.board();
    board.by_color(side).into_iter().map(|s| board.attacks_from(s)).fold(Bitboard::EMPTY, |a, b| a | b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(fen: &str) -> Start {
        Start::from_fen(fen, false).unwrap()
    }

    /// How often out of 200 seeds a level plays one of the moves.
    fn often(level: usize, fen: &str, good: &[&str]) -> usize {
        let start = at(fen);
        (0..200)
            .filter(|&seed| {
                choose(&start, &[], STYLES[level - 1], seed)
                    .is_some_and(|m| good.contains(&m.to_uci(start.mode).to_string().as_str()))
            })
            .count()
    }

    #[test]
    fn the_same_seed_gives_the_same_game() {
        let play = |seed| {
            let start = Start::default();
            let (mut p, mut moves) = (start.position.clone(), vec![]);
            while let (true, Some(m)) = (moves.len() < 60, choose(&start, &moves, STYLES[2], seed)) {
                assert!(p.is_legal(m));
                p.play_unchecked(m);
                moves.push(m);
            }
            moves
        };
        assert_eq!(play(7), play(7));
        assert_ne!(play(7), play(8));
    }

    #[test]
    fn checkmate_in_one_is_always_taken_from_level_two_up() {
        let fen = "6k1/5ppp/8/8/8/8/q4PPP/3R2K1 w - - 0 1";
        for level in 2..=5 {
            assert_eq!(often(level, fen, &["d1d8"]), 200, "level {level}");
        }
        assert!((80..190).contains(&often(1, fen, &["d1d8"])), "the first level does not see it every time");
    }

    #[test]
    fn free_pieces_are_mostly_taken_and_better_levels_miss_less() {
        // The rook on d5 can capture an unprotected queen on d8, far away.
        let fen = "3q2k1/p4ppp/8/3R4/8/8/P4PPP/6K1 b - - 0 1";
        let taken: Vec<usize> = (1..=5).map(|l| often(l, fen, &["d8d5"])).collect();
        assert!(taken[0] >= 90 && taken[4] >= 180 && taken.is_sorted(), "{taken:?}");
    }

    #[test]
    fn low_levels_overlook_threats() {
        // The black bishop attacks the queen from far away. The rook protects it.
        let fen = "b4rk1/5ppp/8/8/4Q3/8/P4PPP/6K1 w - - 0 1";
        let saved: Vec<usize> = (1..=5)
            .map(|l| {
                let start = at(fen);
                let safe = |seed| {
                    let m = choose(&start, &[], STYLES[l - 1], seed).unwrap();
                    let next = after(&start.position, m);
                    !next.capture_moves().iter().any(|c| c.capture() == Some(Role::Queen))
                };
                (0..200).filter(|&s| safe(s)).count()
            })
            .collect();
        // Neighbours can be alike in a single position, so only every other level is compared.
        assert!(20 < saved[0] && saved[0] < saved[2] && saved[2] < saved[4] && saved[4] >= 120, "{saved:?}");
    }

    #[test]
    fn a_won_game_is_won() {
        // Against a king that runs around, a queen or two rooks must be enough on every level.
        for (level, style) in STYLES.iter().enumerate() {
            for fen in ["8/8/8/4k3/8/8/8/3QK3 w - - 0 1", "8/8/8/4k3/8/8/8/R3K2R w - - 0 1"] {
                let won = (0..12).filter(|&seed| {
                    let (start, mut moves) = (at(fen), vec![]);
                    let mut p = start.position.clone();
                    let mut dice = Dice(seed);
                    loop {
                        let legal = p.legal_moves();
                        if legal.is_empty() || p.halfmoves() >= 100 || p.is_insufficient_material() {
                            return p.is_checkmate();
                        }
                        let m = if p.turn() == Color::White {
                            choose(&start, &moves, *style, seed).unwrap()
                        } else {
                            legal[(dice.next() % legal.len() as u64) as usize]
                        };
                        p.play_unchecked(m);
                        moves.push(m);
                    }
                });
                let won = won.count();
                assert!(won >= 10, "level {} wins {won} of 12 from {fen}", level + 1);
            }
        }
    }

    #[test]
    fn finished_games_and_forced_moves() {
        assert_eq!(choose(&at("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1"), &[], STYLES[0], 1), None);
        let forced = choose(&at("7k/8/6Q1/8/8/8/8/K6R b - - 0 1"), &[], STYLES[0], 1);
        assert_eq!(forced, None, "this is checkmate");
        assert!(choose(&at("k7/8/8/8/8/8/1q6/K7 w - - 0 1"), &[], STYLES[0], 1).is_some());
    }

    #[test]
    fn it_answers_quickly_in_a_wild_position() {
        // Many captures are possible.
        let start = at("r3kb1r/pp1q1ppp/2n2n2/1B1Pp1B1/Q3P1b1/2N2N2/PPP2PPP/R3K2R w KQkq - 0 1");
        for style in [STYLES[4], CAREFUL, FINISH] {
            let begin = std::time::Instant::now();
            for seed in 0..5 {
                choose(&start, &[], style, seed);
            }
            let each = begin.elapsed() / 5;
            println!("{each:?} for a move with a depth of {}", style.depth);
            assert!(each.as_millis() < 400);
        }
    }
}
