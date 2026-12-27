// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Goes through a finished game with Stockfish and shows where it was decided.
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use pawntale_core::{
    NodeId, ROOT, Start, Tree,
    shakmaty::{Color, Move, Position},
};

use crate::{
    SharedWake, Wake, call,
    uci::{Engine, Event, Limit, Problem, Score, Task},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Good,
    /// `?!`
    Inaccuracy,
    /// `?`
    Mistake,
    /// `??`
    Blunder,
}

impl Verdict {
    /// The number of the sign in a PGN file, as in `Node::glyphs`.
    pub fn glyph(self) -> Option<u8> {
        match self {
            Verdict::Good => None,
            Verdict::Inaccuracy => Some(6),
            Verdict::Mistake => Some(2),
            Verdict::Blunder => Some(4),
        }
    }
}

/// What is known about one move of the game.
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    /// The move in the tree. The first one is `ROOT`, the position before the game.
    pub node: NodeId,
    /// The position after the move. None if the game is over there.
    pub score: Option<Score>,
    /// White's chances after the move, from 0 (Black wins) to 1 (White wins).
    pub chances: f32,
    /// How much of the own chances the move gave away, from 0 to 1.
    pub loss: f32,
    pub verdict: Verdict,
    /// What the engine would have played, unless the move was good.
    pub better: Option<Move>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReviewEvent {
    Judged(Judged),
    /// The whole game has been looked at.
    Done,
    /// The review ends here, because the engine cannot be used.
    Failed(Problem),
}

pub struct Review {
    events: Receiver<ReviewEvent>,
    notes: Sender<Note>,
    total: usize,
}

enum Note {
    Look,
    Leave,
}

impl Review {
    /// Looks at each position of the main line for `each`. Dropping the review stops it.
    pub fn start(engine: impl Into<PathBuf>, tree: &Tree, each: Duration, threads: u16, wake: Option<Wake>) -> Self {
        let nodes: Vec<NodeId> =
            [ROOT].into_iter().chain(tree.main_line().into_iter().filter(|&n| n != ROOT)).collect();
        let moves = nodes.iter().filter_map(|&n| tree.step(n)).map(|s| s.mv).collect();
        let (send, events) = channel();
        let (notes, inbox) = channel();
        let (path, back, total) = (engine.into(), notes.clone(), nodes.len());
        let work = Work { start: tree.start(), nodes, moves, each, send, wake: wake.map(Arc::from) };
        thread::spawn(move || {
            let poke: SharedWake = Some(Arc::new(move || {
                let _ = back.send(Note::Look);
            }));
            work.run(Engine::shared(path, threads, poke), &inbox);
        });
        Self { events, notes, total }
    }

    /// How many `Judged` events come in all, for a progress bar.
    pub fn total(&self) -> usize {
        self.total
    }

    pub fn poll(&mut self) -> Vec<ReviewEvent> {
        self.events.try_iter().collect()
    }
}

impl Drop for Review {
    fn drop(&mut self) {
        let _ = self.notes.send(Note::Leave);
    }
}

struct Work {
    start: Start,
    /// The start and then every move of the main line.
    nodes: Vec<NodeId>,
    moves: Vec<Move>,
    each: Duration,
    send: Sender<ReviewEvent>,
    wake: SharedWake,
}

/// What the engine says about one position.
#[derive(Clone, Copy)]
struct Seen {
    score: Option<Score>,
    chances: f32,
    best: Option<Move>,
}

impl Work {
    fn give(&self, event: ReviewEvent) {
        let _ = self.send.send(event);
        call(&self.wake);
    }

    fn run(self, mut engine: Engine, inbox: &Receiver<Note>) {
        let mut position = self.start.position.clone();
        let mut before: Option<Seen> = None;
        for (i, &node) in self.nodes.iter().enumerate() {
            let mover = position.turn();
            let played = i.checked_sub(1).map(|n| self.moves[n]);
            if let Some(m) = played {
                position.play_unchecked(m);
            }
            let seen = if position.legal_moves().is_empty() || position.is_insufficient_material() {
                let chances = if position.is_checkmate() { position.turn().fold_wb(0.0, 1.0) } else { 0.5 };
                Seen { score: None, chances, best: None }
            } else {
                match self.ask(&mut engine, inbox, i) {
                    Ok(seen) => seen,
                    Err(Some(problem)) => return self.give(ReviewEvent::Failed(problem)),
                    Err(None) => return,
                }
            };
            let (loss, verdict) = match (before, played) {
                // The engine's own move is good, even if a deeper look finds a problem with it.
                (Some(b), Some(m)) if b.best != Some(m) => judge(b.chances, seen.chances, mover),
                _ => (0.0, Verdict::Good),
            };
            let better = before.and_then(|b| b.best).filter(|_| verdict != Verdict::Good);
            self.give(ReviewEvent::Judged(Judged {
                node,
                score: seen.score,
                chances: seen.chances,
                loss,
                verdict,
                better,
            }));
            before = Some(seen);
        }
        self.give(ReviewEvent::Done);
    }

    /// Waits for the engine's view of the position after so many moves. An error without a problem means that nobody
    /// is interested any more.
    fn ask(&self, engine: &mut Engine, inbox: &Receiver<Note>, moves: usize) -> Result<Seen, Option<Problem>> {
        engine.think(Task {
            start: self.start.clone(),
            moves: self.moves[..moves].to_vec(),
            limit: Limit::Time(self.each),
            lines: 1,
            strength: None,
        });
        let mut score = None;
        loop {
            let Ok(Note::Look) = inbox.recv() else { return Err(None) };
            for event in engine.poll() {
                match event {
                    Event::Line { line, .. } if line.rank == 1 => score = Some(line.score),
                    Event::Best { mv, .. } => return Ok(Seen { score, chances: score.map_or(0.5, chances), best: mv }),
                    Event::Failed(problem) => return Err(Some(problem)),
                    _ => {}
                }
            }
        }
    }
}

/// White's chances to win, from 0 to 1.
///
/// This is the formula of Lichess, which was fitted to the results of real games: `WinPercent` in
/// <https://github.com/lichess-org/scalachess>, from <https://github.com/lichess-org/lila/pull/11148>. As there, more than ten pawns and a forced checkmate
/// count the same, so that a player who still wins easily is not blamed.
pub fn chances(score: Score) -> f32 {
    let pawns = match score {
        Score::Pawns(p) => p.clamp(-1000, 1000),
        Score::Mate(m) => 1000 * m.signum(),
    };
    1.0 / (1.0 + (-0.003_682_08 * pawns as f32).exp())
}

/// Lichess uses the same limits (`Advice` in <https://github.com/lichess-org/lila>), but on a scale from -1 to 1, so
/// the numbers there are twice as big.
fn judge(before: f32, after: f32, mover: Color) -> (f32, Verdict) {
    let loss = mover.fold_wb(before - after, after - before).max(0.0);
    let verdict = match loss {
        0.15.. => Verdict::Blunder,
        0.10.. => Verdict::Mistake,
        0.05.. => Verdict::Inaccuracy,
        _ => Verdict::Good,
    };
    (loss, verdict)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use pawntale_core::Timing;

    use super::*;
    use crate::uci::tests::stockfish;

    fn tree(moves: &str) -> Tree {
        let mut t = Tree::new(Start::default());
        for m in moves.split_whitespace() {
            let mv = t.read_uci(t.last(), m).unwrap();
            t.add(t.last(), mv, Timing::default()).unwrap();
        }
        t
    }

    fn finish(mut r: Review) -> Vec<ReviewEvent> {
        let (mut all, begin) = (vec![], Instant::now());
        while begin.elapsed() < Duration::from_secs(20) {
            all.append(&mut r.poll());
            if let Some(ReviewEvent::Done | ReviewEvent::Failed(_)) = all.last() {
                return all;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("not finished: {all:?}");
    }

    #[test]
    fn chances_follow_the_score() {
        assert_eq!(chances(Score::Pawns(0)), 0.5);
        assert!((chances(Score::Pawns(100)) - 0.591).abs() < 0.001);
        assert!((chances(Score::Pawns(-100)) - 0.409).abs() < 0.001);
        assert_eq!(chances(Score::Mate(2)), chances(Score::Pawns(5000)));
        assert!(chances(Score::Mate(-9)) < 0.03);
    }

    #[test]
    fn moves_are_judged_by_the_lost_chances_of_the_player() {
        let v = |before, after, side| judge(before, after, side).1;
        assert_eq!(v(0.60, 0.57, Color::White), Verdict::Good);
        assert_eq!(v(0.60, 0.53, Color::White), Verdict::Inaccuracy);
        assert_eq!(v(0.60, 0.48, Color::White), Verdict::Mistake);
        assert_eq!(v(0.60, 0.30, Color::White), Verdict::Blunder);
        // The same change is good for Black.
        assert_eq!(judge(0.60, 0.30, Color::Black), (0.0, Verdict::Good));
        assert_eq!(v(0.30, 0.60, Color::Black), Verdict::Blunder);
        assert_eq!(Verdict::Blunder.glyph(), Some(4));
    }

    #[test]
    fn a_review_without_an_engine_says_so() {
        let r = Review::start("/no/such/engine", &tree("e2e4"), Duration::from_millis(10), 1, None);
        assert_eq!(finish(r), [ReviewEvent::Failed(Problem::Missing)]);
    }

    #[test]
    fn the_fools_mate_has_one_blunder() {
        let Some(path) = stockfish() else { return };
        let t = tree("f2f3 e7e5 g2g4 d8h4");
        let r = Review::start(path, &t, Duration::from_millis(150), 2, None);
        assert_eq!(r.total(), 5);
        let all = finish(r);
        let judged: Vec<&Judged> =
            all.iter().filter_map(|e| if let ReviewEvent::Judged(j) = e { Some(j) } else { None }).collect();
        let nodes: Vec<NodeId> = judged.iter().map(|j| j.node).collect();
        assert_eq!(nodes[1..], t.main_line().into_iter().filter(|&n| n != ROOT).collect::<Vec<_>>()[..]);
        let blunder = judged[3];
        assert_eq!((blunder.verdict, blunder.score), (Verdict::Blunder, Some(Score::Mate(-1))), "{all:?}");
        assert!(blunder.better.is_some_and(|m| t.position(judged[2].node).is_legal(m)));
        assert_eq!((judged[4].verdict, judged[4].score, judged[4].chances), (Verdict::Good, None, 0.0));
        assert_eq!((judged[0].verdict, judged[2].verdict), (Verdict::Good, Verdict::Good));
    }
}
