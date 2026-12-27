// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's saved games and the file windows of the system.
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, channel},
    thread,
};

use bevy::{platform::cell::SyncCell, prelude::*};
use pawntale_core::{
    file::{self, Document, EXTENSION, Loaded, Problem},
    game::Game,
    library::{Entry, Library, load, write_safely},
    pgn,
};

use crate::{
    place,
    table::{Purpose, Table},
    wake::Waker,
};

/// Why a file was asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    OpenGame,
    SaveOwn { chat: bool },
    SavePgn,
    ChooseEngine,
}

pub enum Outcome {
    Opened(PathBuf, Result<Loaded, Problem>),
    Saved(PathBuf),
    NotSaved,
    Engine(PathBuf),
}

#[derive(Resource)]
pub struct Files {
    pub library: Library,
    /// The games of the library, read when somebody looks at them.
    pub games: Vec<Entry>,
    listing: Option<SyncCell<Receiver<Vec<Entry>>>>,
    pending: Option<(Ask, SyncCell<Receiver<Option<PathBuf>>>)>,
    /// For tests: the answer to the next question instead of a window of the system.
    pub answer: Option<PathBuf>,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            library: Library::new(place::data().join("Games")),
            games: vec![],
            listing: None,
            pending: None,
            answer: None,
        }
    }
}

impl Files {
    /// Reads the library in the background, because there can be thousands of games.
    pub fn refresh(&mut self, waker: &Waker) {
        let (to, from) = channel();
        let (library, waker) = (self.library.clone(), waker.clone());
        thread::spawn(move || {
            let _ = to.send(library.list());
            waker.wake();
        });
        self.listing = Some(SyncCell::new(from));
    }

    pub fn reading(&self) -> bool {
        self.listing.is_some()
    }

    /// Opens this file without a question.
    pub fn open(&mut self, path: PathBuf) {
        // The path must never be left over, or it would be the answer to a later question about where to save.
        if self.pending.is_none() {
            info!("opening {}", path.display());
            let (to, from) = channel();
            let _ = to.send(Some(path));
            self.pending = Some((Ask::OpenGame, SyncCell::new(from)));
        }
    }

    /// Opens a file window of the system. The answer comes later through `poll`.
    pub fn ask(&mut self, ask: Ask, name: &str, waker: &Waker) {
        if self.pending.is_some() {
            return;
        }
        let (to, from) = channel();
        self.pending = Some((ask, SyncCell::new(from)));
        if let Some(path) = self.answer.take() {
            let _ = to.send(Some(path));
            return;
        }
        let window = rfd::AsyncFileDialog::new();
        let games = [EXTENSION, "pgn"];
        let waker = waker.clone();
        let wait = move |job: std::pin::Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>>| {
            thread::spawn(move || {
                let _ = to.send(bevy::tasks::block_on(job).map(|f| f.path().to_owned()));
                waker.wake();
            });
        };
        match ask {
            Ask::OpenGame => wait(Box::pin(window.add_filter("Chess", &games).pick_file())),
            Ask::ChooseEngine => wait(Box::pin(window.pick_file())),
            Ask::SaveOwn { .. } => {
                let window = window.add_filter("Pawntale", &games[..1]).set_file_name(format!("{name}.{EXTENSION}"));
                wait(Box::pin(window.save_file()));
            }
            Ask::SavePgn => {
                let window = window.add_filter("PGN", &games[1..]).set_file_name(format!("{name}.pgn"));
                wait(Box::pin(window.save_file()));
            }
        }
    }

    pub fn poll(&mut self, table: &Table) -> Option<Outcome> {
        if let Some(from) = &mut self.listing
            && let Ok(games) = from.get().try_recv()
        {
            self.games = games;
            self.listing = None;
        }
        let (ask, answer) = match &mut self.pending {
            Some((ask, from)) => match from.get().try_recv() {
                Ok(path) => (*ask, path),
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(_) => (*ask, None),
            },
            None => return None,
        };
        self.pending = None;
        let path = answer?;
        Some(match ask {
            Ask::OpenGame => open(&path),
            Ask::ChooseEngine => Outcome::Engine(path),
            Ask::SaveOwn { chat } => save(&with_ending(path, EXTENSION), &file::write(&table.document(chat))),
            Ask::SavePgn => save(&with_ending(path, "pgn"), &pgn::write(&table.game, pgn::EVERYTHING)),
        })
    }

    /// Keeps the game on the table in the library, so that nothing is lost, whatever happens.
    pub fn keep(&mut self, table: &mut Table) {
        if !table.unsaved || (table.purpose == Purpose::Play && table.game.is_empty()) {
            return;
        }
        // Studies are saved only if they are games from the library or somebody has changed them.
        let table = &mut *table;
        table.unsaved = false;
        match self.library.save(&table.document(true), table.file.as_deref()) {
            Ok(path) => table.file = Some(path),
            Err(e) => warn!("the game was not saved: {e}"),
        }
    }

    pub fn delete(&mut self, path: &Path, waker: &Waker) {
        if let Err(e) = self.library.delete(path) {
            warn!("the game was not deleted: {e}");
        }
        self.refresh(waker);
    }

    /// Files that belong to the library may be changed by us. All others are only read.
    pub fn owns(&self, path: &Path) -> bool {
        path.parent() == Some(self.library.folder())
    }
}

pub fn open(path: &Path) -> Outcome {
    Outcome::Opened(path.to_owned(), load(path))
}

fn save(path: &Path, text: &str) -> Outcome {
    match write_safely(path, text) {
        Ok(()) => Outcome::Saved(path.to_owned()),
        Err(e) => {
            warn!("the file was not saved: {e}");
            Outcome::NotSaved
        }
    }
}

/// Some systems leave out the ending of a file name if the user does not type it.
fn with_ending(path: PathBuf, ending: &str) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(ending);
    name.into()
}

/// A good name for the file of a game.
pub fn name_for(game: &Game) -> String {
    let day = pawntale_core::library::day(game);
    let names: Vec<_> = [&game.info.white, &game.info.black].into_iter().filter(|n| !n.trim().is_empty()).collect();
    let names = match names[..] {
        [] => "Pawntale".to_owned(),
        [one] => one.clone(),
        _ => format!("{} - {}", game.info.white, game.info.black),
    };
    format!("{names} {day}")
        .chars()
        .map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .into()
}

/// Opening the first game of a file, or the list of games to choose from.
pub fn documents(loaded: Loaded) -> Vec<Document> {
    loaded.into_iter().map(|l| l.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_file_never_becomes_the_place_to_save() {
        let mut files = Files::default();
        files.open("a.pgn".into());
        files.open("b.pgn".into()); // while the first one is still being opened
        assert_eq!(files.answer, None);
        let table = Table::default();
        assert!(matches!(files.poll(&table), Some(Outcome::Opened(p, Err(_))) if p == Path::new("a.pgn")));
        assert!(files.poll(&table).is_none());
    }

    #[test]
    fn file_names() {
        assert_eq!(with_ending("a/b".into(), "pgn"), PathBuf::from("a/b.pgn"));
        assert_eq!(with_ending("a/b.PGN".into(), "pgn"), PathBuf::from("a/b.PGN"));
        assert_eq!(with_ending("a/Ema 1.5".into(), "pgn"), PathBuf::from("a/Ema 1.5.pgn"));

        let mut game = Table::default().game.clone();
        let day = pawntale_core::library::day(&game);
        assert_eq!(name_for(&game), format!("Pawntale {day}").trim());
        game.info.black = "Ema".into();
        assert_eq!(name_for(&game), format!("Ema {day}").trim());
        game.info.white = "A/B".into();
        assert_eq!(name_for(&game), format!("A_B - Ema {day}").trim());
    }
}
