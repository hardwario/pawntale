// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's own games: a folder with one file for each game. There is no database, so the files can be copied,
//! sorted and backed up like any others.
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use jiff::{Timestamp, tz::TimeZone};

use crate::{
    Game,
    file::{self, Document, EXTENSION},
    openings,
};

/// What the list of games shows about each of them.
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub white: String,
    pub black: String,
    pub event: String,
    /// `1-0`, `0-1`, `1/2-1/2`, or `*` for a game that is not finished.
    pub result: &'static str,
    /// Half-moves.
    pub moves: usize,
    pub opening: Option<openings::Opening>,
    /// When the game started, or as much of the date as the file says.
    pub date: String,
    pub changed: SystemTime,
}

#[derive(Clone, Debug)]
pub struct Library {
    folder: PathBuf,
}

/// Writes a file so that a crash or a full disk never leaves half a file behind.
pub fn write_safely(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".new");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

pub fn load(path: &Path) -> Result<file::Loaded, file::Problem> {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(u64::MAX);
    if size > file::MAX_BYTES {
        return Err(file::Problem::NotAGame);
    }
    file::read(&fs::read(path).map_err(|_| file::Problem::NotAGame)?)
}

/// A name for a file that every system accepts.
fn file_name(game: &Game) -> String {
    let started = game.info.started.unwrap_or_else(Timestamp::now).to_zoned_datetime(TimeZone::system());
    let clean = |s: &str| {
        let s: String = s.chars().map(|c| if c.is_alphanumeric() || " -_'".contains(c) { c } else { ' ' }).collect();
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        s.chars().take(30).collect::<String>().trim().to_owned()
    };
    let mut names = vec![clean(&game.info.white), clean(&game.info.black)];
    names.retain(|n| !n.is_empty());
    let who = if names.is_empty() { "Game".into() } else { names.join(" - ") };
    format!("{} {who}", started.strftime("%Y-%m-%d %H%M"))
}

pub fn day(game: &Game) -> String {
    match game.info.started {
        Some(t) => t.to_zoned_datetime(TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string(),
        None => game.info.date.replace(".??", "").replace('.', "-").replace("????", ""),
    }
}

impl Library {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Saves a new game under a free name, or an old one again at its place.
    pub fn save(&self, document: &Document, place: Option<&Path>) -> io::Result<PathBuf> {
        let path = place.map(Path::to_path_buf).unwrap_or_else(|| {
            let name = file_name(&document.game);
            let numbered = (2..).map(|n| format!("{name} ({n})"));
            std::iter::once(name.clone())
                .chain(numbered)
                .map(|n| self.folder.join(format!("{n}.{EXTENSION}")))
                .find(|p| !p.exists())
                .expect("there is always a free number")
        });
        write_safely(&path, &file::write(document))?;
        Ok(path)
    }

    /// All games, the latest first. Files that are not games are left out.
    pub fn list(&self) -> Vec<Entry> {
        let Ok(files) = fs::read_dir(&self.folder) else { return vec![] };
        let mut all: Vec<Entry> = files
            .filter_map(Result::ok)
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == EXTENSION))
            .filter_map(|p| entry(&p))
            .collect();
        all.sort_by(|a, b| (&b.date, b.changed).cmp(&(&a.date, a.changed)));
        all
    }

    /// Moves a game to the folder `Deleted`, so that a mistake can be undone.
    pub fn delete(&self, path: &Path) -> io::Result<()> {
        let bin = self.folder.join("Deleted");
        fs::create_dir_all(&bin)?;
        let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let mut to = bin.join(name);
        let mut n = 2;
        while to.exists() {
            to = bin.join(format!("{n} {}", name.to_string_lossy()));
            n += 1;
        }
        fs::rename(path, to)
    }
}

fn entry(path: &Path) -> Option<Entry> {
    let (document, _) = load(path).ok()?.into_iter().next()?;
    let g = &document.game;
    Some(Entry {
        path: path.into(),
        white: g.info.white.clone(),
        black: g.info.black.clone(),
        event: g.info.event.clone(),
        result: g.ending().map_or("*", |e| e.result()),
        moves: g.len(),
        opening: openings::find(&g.tree, g.last()),
        date: day(g),
        changed: fs::metadata(path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH),
    })
}

/// Letters without accents and in small case, so that "novak" finds "Novák".
pub fn plain(text: &str) -> String {
    const FROM: &str = "áäàâãåčçćďéěèêëíìîïľĺňñńóöòôõřŕšśťúůüùûýÿžźż";
    const TO: &str = "aaaaaacccdeeeeeiiiillnnnooooorrsstuuuuuyyzzz";
    text.to_lowercase()
        .chars()
        .map(|c| FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c))
        .collect()
}

impl Entry {
    /// Whether every word of the search is somewhere in the names, the date, the event, the result or the opening.
    pub fn matches(&self, search: &str) -> bool {
        let opening = self.opening.map(|o| format!("{} {}", o.eco, o.name)).unwrap_or_default();
        let all =
            plain(&format!("{} {} {} {} {} {opening}", self.white, self.black, self.event, self.result, self.date));
        plain(search).split_whitespace().all(|w| all.contains(w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Start, game::Info, pgn};

    #[test]
    fn saving_listing_searching_and_deleting() {
        let folder = std::env::temp_dir().join(format!("pawntale-library-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let library = Library::new(&folder);
        assert!(library.list().is_empty());
        let mut d =
            Document { game: pgn::read("1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 1-0").remove(0).game, ..Document::default() };
        d.game.info = Info {
            white: "Ema Nováková".into(),
            black: "a/b\\c:*?\"<>|".into(),
            started: Some("2026-12-24T17:42:10Z".parse().unwrap()),
            ..Info::default()
        };
        let first = library.save(&d, None).unwrap();
        let second = library.save(&d, None).unwrap();
        assert_ne!(first, second);
        assert_eq!(library.save(&d, Some(&second)).unwrap(), second);
        fs::write(folder.join("note.pawntale"), "hello").unwrap();
        let all = library.list();
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].moves, all[0].result, all[0].opening.unwrap().eco), (6, "1-0", "C70"));
        assert!(
            all[0].matches("novakova 2026")
                && all[0].matches("RUY")
                && all[0].matches("")
                && !all[0].matches("ema karel")
        );
        library.delete(&first).unwrap();
        library.delete(&second).unwrap();
        assert!(library.list().is_empty());
        assert_eq!(fs::read_dir(folder.join("Deleted")).unwrap().count(), 2);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn names_of_files() {
        let mut g = Game::new(Start::default(), None, Info::default());
        assert!(file_name(&g).ends_with(" Game"));
        g.info.white = "../../etc".into();
        assert!(file_name(&g).ends_with(" etc"));
        assert_eq!(plain("Říční ŽLUŤ"), "ricni zlut");
    }
}
