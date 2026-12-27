// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads a PGN or Pawntale file and writes all its games as PGN again:
//! `cargo run -p pawntale-core --example convert in.pgn out.pgn`. Used by tools/compare-pgn.py.
use std::{fs, process::exit};

use pawntale_core::{file, pgn};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = args.as_slice() else {
        eprintln!("usage: convert <in> <out>");
        exit(2);
    };
    let games = file::read(&fs::read(from).expect("the file can be read")).expect("the file contains games");
    let mut out = String::new();
    for (i, (document, problem)) in games.iter().enumerate() {
        if let Some(p) = problem {
            eprintln!("game {}: stopped at {p}", i + 1);
        }
        out += &pgn::write(&document.game, pgn::EVERYTHING);
    }
    fs::write(to, out).expect("the file can be written");
    println!("{} games", games.len());
}
