// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where things are on this computer: our own files, the player's files, and Stockfish.
use std::{
    env::{self, consts::EXE_SUFFIX},
    ffi::OsStr,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use pawntale_engine::{Engine, Event, Limit, Task};

fn program_folder() -> PathBuf {
    let exe = env::current_exe().expect("a running program has a file");
    exe.canonicalize().unwrap_or(exe).parent().expect("a file is in a folder").into()
}

/// The folder with the characters. Every system wants it somewhere else.
pub fn assets() -> PathBuf {
    let here = program_folder();
    let places = [
        env::var_os("PAWNTALE_ASSETS").map(PathBuf::from),
        env::var_os("CARGO_MANIFEST_DIR").map(|d| PathBuf::from(d).join("../../assets")),
        Some(here.join("../Resources/assets")), // macOS: Pawntale.app/Contents/Resources
        Some(here.join("../lib/pawntale/assets")), // Linux: /usr/lib/pawntale, also inside an AppImage
        Some(here.join("assets")),              // Windows: next to the program
    ];
    places.into_iter().flatten().find(|p| p.is_dir()).unwrap_or_else(|| here.join("assets"))
}

/// Stockfish is a program of its own next to ours. Its name keeps it apart from a Stockfish the user has installed.
pub fn stockfish() -> PathBuf {
    env::var_os("PAWNTALE_ENGINE")
        .map_or_else(|| program_folder().join(format!("pawntale-stockfish{EXE_SUFFIX}")), PathBuf::from)
}

/// The folder with settings and games.
pub fn data() -> PathBuf {
    let var = |name: &str| env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(folder) = var("PAWNTALE_DATA") {
        return folder;
    }
    let home = || var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_else(env::temp_dir);
    if cfg!(windows) {
        var("APPDATA").unwrap_or_else(home).join("Pawntale")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Pawntale")
    } else {
        var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")).join("pawntale")
    }
}

/// Shows a folder in the file manager of the system.
pub fn show(folder: &std::path::Path) {
    let _ = std::fs::create_dir_all(folder);
    open(folder.as_os_str(), "explorer", &[]);
}

/// Opens a page in the browser of the system.
pub fn browse(page: &str) {
    open(page.as_ref(), "rundll32", &["url.dll,FileProtocolHandler"]);
}

fn open(what: &OsStr, windows: &str, first: &[&str]) {
    if let Some(list) = OPENED.get() {
        list.lock().expect("no test has failed here").push(what.to_string_lossy().into_owned());
        return;
    }
    let (program, first) = if cfg!(windows) {
        (windows, first)
    } else {
        (if cfg!(target_os = "macos") { "open" } else { "xdg-open" }, [].as_slice())
    };
    let _ = std::process::Command::new(program).args(first).arg(what).spawn();
}

/// What would have been opened. During tests nothing is, because that would disturb whoever sits at the computer.
static OPENED: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

pub fn pretend() -> &'static Mutex<Vec<String>> {
    OPENED.get_or_init(Mutex::default)
}

/// Whether this is a test.
pub fn pretends() -> bool {
    OPENED.get().is_some()
}

/// Whether an installed copy is complete: all characters and sounds are there, and Stockfish answers with a legal move. It opens no
/// window, so it also works where there is no screen.
pub fn check(characters: &[&str], mut sounds: impl Iterator<Item = String>) -> Result<String, String> {
    let folder = assets();
    let silent = |name: &String| !std::fs::read(folder.join(name)).is_ok_and(|d| d.starts_with(b"OggS"));
    if let Some(name) = sounds.find(silent) {
        return Err(format!("the sound {name} is missing or damaged"));
    }
    for name in characters {
        let file = folder.join(format!("characters/{name}.glb"));
        let data = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if !data.starts_with(b"glTF") || data.get(8..12) != Some(&(data.len() as u32).to_le_bytes()) {
            return Err(format!("{} is damaged", file.display()));
        }
    }
    let mut engine = Engine::start(stockfish(), 1, None);
    let limit = Limit::Time(Duration::from_millis(300));
    engine.think(Task { start: pawntale_core::Start::default(), moves: vec![], limit, lines: 1, strength: None });
    let mut name = String::new();
    // Generous, because the first start of a freshly installed program is slow: the system scans it.
    let end = Instant::now() + Duration::from_secs(90);
    while Instant::now() < end {
        for event in engine.poll() {
            match event {
                Event::Ready { name: n } => name = n,
                Event::Best { mv, .. } => {
                    let (os, cpu, count) = (env::consts::OS, env::consts::ARCH, characters.len());
                    let folder = folder.display();
                    return Ok(format!("{os} {cpu}: {count} characters in {folder}, {name} answers {mv:?}"));
                }
                Event::Line { .. } => {}
                other => return Err(format!("{}: {other:?}", stockfish().display())),
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("{} does not answer", stockfish().display()))
}
