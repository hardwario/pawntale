// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lets the levels play against each other, to see whether each one is better than the one before.
//!
//!     PAWNTALE_ENGINE=… cargo run --release -p pawntale-engine --example compare_levels -- [games] [pairs like 5-6]
//!
//! This shows only the order of the levels, not how they feel to people.
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use pawntale_core::{
    Game, Start, Timing,
    game::Info,
    shakmaty::{Color, Position},
};
use pawntale_engine::{Answer, Computer, LEVELS, Pace};

/// Games at the same time. Each one needs up to two Stockfish processes, so there are never more than six.
const TABLES: usize = 3;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(60);
    let mut pairs: Vec<(usize, usize)> = args
        .iter()
        .skip(1)
        .filter_map(|p| p.split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
        .collect();
    if pairs.is_empty() {
        pairs = (1..10).map(|a| (a, a + 1)).collect();
    }
    let engine = PathBuf::from(std::env::var_os("PAWNTALE_ENGINE").expect("PAWNTALE_ENGINE says where Stockfish is"));
    let begin = Instant::now();
    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![[0usize; 4]; pairs.len()]);
    thread::scope(|s| {
        for _ in 0..TABLES {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(low, high)) = pairs.get(n % pairs.len()).filter(|_| n < games * pairs.len()) else {
                        return;
                    };
                    let game = n / pairs.len();
                    let better = if game.is_multiple_of(2) { Color::White } else { Color::Black };
                    let (winner, moves) = play(&engine, low, high, better, game as u64);
                    let mut r = results.lock().unwrap();
                    let r = &mut r[n % pairs.len()];
                    r[match winner {
                        Some(c) if c == better => 0,
                        None => 1,
                        _ => 2,
                    }] += 1;
                    r[3] += moves;
                }
            });
        }
    });
    println!(
        "| Levels | Games | Won, drawn, lost by the higher one | Score | Moves in a game |\n|---|---|---|---|---|"
    );
    for ((low, high), [won, drawn, lost, moves]) in pairs.iter().zip(results.into_inner().unwrap()) {
        let score = (won as f64 + drawn as f64 / 2.0) / games as f64 * 100.0;
        println!("| {high} against {low} | {games} | {won}, {drawn}, {lost} | {score:.0} % | {} |", moves / games / 2);
    }
    println!("{:.0} s", begin.elapsed().as_secs_f32());
}

fn play(engine: &PathBuf, low: usize, high: usize, better: Color, seed: u64) -> (Option<Color>, usize) {
    let pace = Pace { minimum: Duration::ZERO, thinking: Duration::from_millis(20) };
    let mut players = [Color::White, Color::Black].map(|c| {
        let level = LEVELS[if c == better { high } else { low } - 1];
        Computer::new(level, engine, seed * 2 + u64::from(c.is_white()), pace, None)
    });
    let mut game = Game::new(Start::default(), None, Info::default());
    let start = Start::default();
    let mut moves = vec![];
    while !game.is_over() && !game.claim() && moves.len() < 300 {
        let player = &mut players[game.turn().fold_wb(0, 1)];
        player.think(&start, &moves, None);
        let mv = loop {
            match player.poll().pop() {
                Some(Answer::Move { mv, .. }) => break mv,
                Some(Answer::Fallback(p)) => panic!("Stockfish does not work: {p:?}"),
                None => thread::sleep(Duration::from_micros(200)),
            }
        };
        assert!(game.position().is_legal(mv));
        game.play(mv, Timing::default()).expect("the move is legal");
        moves.push(mv);
    }
    let winner = match game.ending() {
        Some(e) => e.winner,
        // A long game is decided by a clear lead.
        None => match pawntale_core::game::balance(game.position()) {
            5.. => Some(Color::White),
            ..=-5 => Some(Color::Black),
            _ => None,
        },
    };
    (winner, moves.len())
}
