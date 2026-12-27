// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prototype T-012: where an installed copy keeps its files, and the check that nothing is missing.
use std::{
    env::{self, consts::EXE_SUFFIX},
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    time::Duration,
};

use shakmaty::{Chess, Position, uci::UciMove};

/// Generous, because the first start of a freshly installed program is slow: the system scans it.
const PATIENCE: Duration = Duration::from_secs(60);

fn program_folder() -> PathBuf {
    let exe = env::current_exe().expect("a running program has a file");
    exe.canonicalize().unwrap_or(exe).parent().expect("a file is in a folder").into()
}

/// The folder with the characters. Every system wants it somewhere else.
pub fn assets() -> PathBuf {
    let here = program_folder();
    let developer = ["BEVY_ASSET_ROOT", "CARGO_MANIFEST_DIR"].into_iter().filter_map(env::var_os).map(PathBuf::from);
    let installed = [
        here.join("../Resources"),    // macOS: Pawntale.app/Contents/Resources
        here.join("../lib/pawntale"), // Linux: /usr/lib/pawntale, also inside an AppImage
        here.clone(),                 // Windows: next to the program
    ];
    developer.chain(installed).map(|p| p.join("assets")).find(|p| p.is_dir()).unwrap_or_else(|| here.join("assets"))
}

/// Stockfish is a program of its own next to ours. Its name keeps it apart from a Stockfish the user has installed.
fn engine() -> PathBuf {
    env::var_os("PAWNTALE_ENGINE").map_or_else(|| program_folder().join(format!("pawntale-stockfish{EXE_SUFFIX}")), PathBuf::from)
}

struct Engine {
    child: Child,
    lines: Receiver<String>,
}

impl Engine {
    fn start() -> Result<Self, String> {
        let path = engine();
        let mut command = Command::new(&path);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|e| format!("{} does not start: {e}", path.display()))?;
        let out = BufReader::new(child.stdout.take().expect("output is piped"));
        let (send, lines) = channel();
        std::thread::spawn(move || out.lines().map_while(Result::ok).try_for_each(|l| send.send(l)));
        Ok(Self { child, lines })
    }

    /// Sends a command and waits for the line that starts with `answer`. Returns everything up to it.
    fn ask(&mut self, command: &str, answer: &str) -> Result<Vec<String>, String> {
        writeln!(self.child.stdin.as_mut().expect("input is piped"), "{command}").map_err(|e| format!("the engine closed its input: {e}"))?;
        let mut all = vec![];
        loop {
            let line = self.lines.recv_timeout(PATIENCE).map_err(|e| {
                let why = if e == RecvTimeoutError::Timeout { "does not answer" } else { "has quit" };
                format!("the engine {why} after \"{command}\". Its last words: {}", all.last().map_or("none", String::as_str))
            })?;
            let last = line.starts_with(answer);
            all.push(line);
            if last {
                return Ok(all);
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Checks an installed copy without opening a window: are all characters there, and does Stockfish answer with a legal move?
pub fn check(characters: &[&str]) -> Result<String, String> {
    let folder = assets();
    for name in characters {
        let file = folder.join(format!("characters/{name}.glb"));
        let data = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if !data.starts_with(b"glTF") || data.get(8..12) != Some(&(data.len() as u32).to_le_bytes()) {
            return Err(format!("{} is damaged", file.display()));
        }
    }
    let mut stockfish = Engine::start()?;
    let hello = stockfish.ask("uci", "uciok")?;
    let name = hello.iter().find_map(|l| l.strip_prefix("id name ")).ok_or("the engine has no name")?.to_owned();
    stockfish.ask("isready", "readyok")?;
    let moves = "e2e4 d7d5";
    let mut game = Chess::default();
    for m in moves.split(' ') {
        let m = m.parse::<UciMove>().expect("built-in move").to_move(&game).expect("built-in move is legal");
        game.play_unchecked(m);
    }
    let thinking = stockfish.ask(&format!("position startpos moves {moves}\ngo movetime 300"), "bestmove")?;
    let best = thinking.last().and_then(|l| l.split(' ').nth(1)).ok_or("the engine sent no move")?;
    best.parse::<UciMove>().ok().and_then(|m| m.to_move(&game).ok()).ok_or_else(|| format!("the engine sent an illegal move: {best}"))?;
    Ok(format!("{} {}: {} characters in {}, {name} answers {best}", env::consts::OS, env::consts::ARCH, characters.len(), folder.display()))
}
