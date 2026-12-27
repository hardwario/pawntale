// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Control of a chess engine that speaks UCI, such as Stockfish.
//!
//! One thread talks to the engine and another one reads its answers. The handle in the app only passes messages, so
//! an engine that is slow, hangs or crashes never holds up the app.
use std::{
    collections::{BTreeMap, HashMap},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use pawntale_core::{
    Bonus, Start,
    shakmaty::{CastlingMode, Chess, Color, Move, Position, uci::UciMove},
};

use crate::{SharedWake, Wake, call};

/// What the engine should look at, and for how long.
#[derive(Clone, Debug)]
pub struct Task {
    pub start: Start,
    pub moves: Vec<Move>,
    pub limit: Limit,
    /// How many different moves to compare, 1 for just the best one.
    pub lines: u8,
    /// Plays weaker, with the rating that UCI calls `UCI_Elo`. None is full strength.
    pub strength: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Time(Duration),
    /// The engine shares out its time by itself.
    Clocks {
        left: [Duration; 2],
        bonus: Bonus,
    },
    Depth(u8),
    /// Until the next task or `stop`.
    Endless,
}

/// How good a position is, always from White's view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Score {
    /// In hundredths of a pawn.
    Pawns(i32),
    /// Checkmate in so many moves. Negative means that Black gives it.
    Mate(i32),
}

/// One of the engine's favourite continuations.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// 1 is the best one.
    pub rank: u8,
    pub depth: u8,
    pub score: Score,
    pub moves: Vec<Move>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The file is not there or cannot be started.
    Missing,
    /// It started, but it does not speak UCI.
    NotAnEngine,
    Crashed,
    /// It does not answer any more.
    Hangs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Ready {
        name: String,
    },
    Line {
        job: u64,
        line: Line,
    },
    /// The end of a job. There is no move if the game is over in this position.
    Best {
        job: u64,
        mv: Option<Move>,
    },
    /// The engine cannot be used any more. Every further task gets the same answer.
    Failed(Problem),
}

/// How long the engine may take for the things that it should do quickly.
#[derive(Clone, Copy)]
struct Patience {
    /// The first start of a new program is slow, because the system scans it.
    start: Duration,
    /// After `stop`, or after its time is up.
    answer: Duration,
}

const PATIENCE: Patience = Patience { start: Duration::from_secs(60), answer: Duration::from_secs(10) };

/// New lines are collected for this long, because engines send hundreds of them in the first moment.
const COLLECT: Duration = Duration::from_millis(80);

pub struct Engine {
    to: Sender<Message>,
    events: Receiver<Event>,
    process: Arc<Mutex<Process>>,
    last_job: u64,
    /// Answers to all other jobs are late and not shown.
    wanted: Option<u64>,
}

enum Message {
    Think(u64, Box<Task>),
    Stop,
    Heard(String),
    /// The engine has closed its output.
    Silence,
}

#[derive(Default)]
struct Process {
    child: Option<Child>,
    closed: bool,
}

impl Process {
    fn end(&mut self) {
        self.closed = true;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A thread that panicked cannot leave the process in a bad state, so the lock is always usable.
fn lock(process: &Mutex<Process>) -> MutexGuard<'_, Process> {
    process.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    /// Starts an engine in the background. `threads` is how many processor cores it may use: 1 is right for playing.
    pub fn start(path: impl Into<PathBuf>, threads: u16, wake: Option<Wake>) -> Self {
        Self::launch(path.into(), threads, wake.map(Arc::from), PATIENCE)
    }

    pub(crate) fn shared(path: PathBuf, threads: u16, wake: SharedWake) -> Self {
        Self::launch(path, threads, wake, PATIENCE)
    }

    fn launch(path: PathBuf, threads: u16, wake: SharedWake, patience: Patience) -> Self {
        let (to, messages) = channel();
        let (send, events) = channel();
        let process = Arc::new(Mutex::new(Process::default()));
        let (heard, shared) = (to.clone(), process.clone());
        thread::spawn(move || {
            let out = Out { send, wake };
            let problem = match open(&path, &shared, heard) {
                Ok(input) => Talk::new(input, threads, patience, &messages, &out).run().err(),
                Err(p) => Some(p),
            };
            let Some(problem) = problem else { return };
            lock(&shared).end();
            out.event(Event::Failed(problem));
            for m in messages {
                if let Message::Think(..) = m {
                    out.event(Event::Failed(problem));
                }
            }
        });
        Self { to, events, process, last_job: 0, wanted: None }
    }

    /// Gives the engine a new task and returns its number. The task before is dropped.
    pub fn think(&mut self, task: Task) -> u64 {
        self.last_job += 1;
        self.wanted = Some(self.last_job);
        let _ = self.to.send(Message::Think(self.last_job, Box::new(task)));
        self.last_job
    }

    /// Drops the current task. Nothing more is heard about it.
    pub fn stop(&mut self) {
        self.wanted = None;
        let _ = self.to.send(Message::Stop);
    }

    pub fn poll(&mut self) -> Vec<Event> {
        let wanted = self.wanted;
        let new = |e: &Event| match e {
            Event::Line { job, .. } | Event::Best { job, .. } => Some(*job) == wanted,
            _ => true,
        };
        self.events.try_iter().filter(new).collect()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        lock(&self.process).end();
    }
}

fn open(path: &Path, shared: &Mutex<Process>, heard: Sender<Message>) -> Result<ChildStdin, Problem> {
    let mut command = Command::new(path);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|_| Problem::Missing)?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let mut process = lock(shared);
    process.child = Some(child);
    if process.closed {
        // The app has lost interest while the engine was starting.
        process.end();
        return Err(Problem::Crashed);
    }
    drop(process);
    let (Some(input), Some(output)) = (input, output) else { return Err(Problem::Missing) };
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut line = Vec::new();
        // Some engines have names that are not in UTF-8, which must not end the conversation.
        while let Ok(1..) = output.read_until(b'\n', &mut line) {
            if heard.send(Message::Heard(String::from_utf8_lossy(&line).trim().to_owned())).is_err() {
                return;
            }
            line.clear();
        }
        let _ = heard.send(Message::Silence);
    });
    Ok(input)
}

struct Out {
    send: Sender<Event>,
    wake: SharedWake,
}

impl Out {
    fn event(&self, e: Event) {
        let _ = self.send.send(e);
        call(&self.wake);
    }
}

/// A setting that the engine has announced.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    /// Exactly as the engine writes it.
    name: String,
    /// Only for numbers.
    range: Option<(i64, i64)>,
}

struct Search {
    job: u64,
    /// The position that the engine looks at.
    position: Chess,
    /// When it should be ready by itself. After that we ask it to stop.
    until: Option<Instant>,
    stopping: bool,
}

struct Talk<'a> {
    input: ChildStdin,
    messages: &'a Receiver<Message>,
    out: &'a Out,
    patience: Patience,
    threads: u16,
    choices: HashMap<String, Choice>,
    /// What each setting is at the moment.
    set: HashMap<String, String>,
    search: Option<Search>,
    /// The newest task, while the engine is still busy with another one.
    next: Option<(u64, Box<Task>)>,
    start: Option<Start>,
    lines: BTreeMap<u8, Line>,
    lines_due: Option<Instant>,
    /// When the engine must have said something.
    deadline: Option<Instant>,
    heard_at: Instant,
    asked: bool,
}

impl<'a> Talk<'a> {
    fn new(input: ChildStdin, threads: u16, patience: Patience, messages: &'a Receiver<Message>, out: &'a Out) -> Self {
        Self {
            input,
            messages,
            out,
            patience,
            threads,
            choices: HashMap::new(),
            set: HashMap::new(),
            search: None,
            next: None,
            start: None,
            lines: BTreeMap::new(),
            lines_due: None,
            deadline: None,
            heard_at: Instant::now(),
            asked: false,
        }
    }

    fn say(&mut self, text: &str) -> Result<(), Problem> {
        writeln!(self.input, "{text}").and_then(|()| self.input.flush()).map_err(|_| Problem::Crashed)
    }

    /// Waits for a certain answer at the beginning. Tasks that come in the meantime wait too.
    fn expect(&mut self, answer: &str, mut each: impl FnMut(&mut Self, &str)) -> Result<(), Problem> {
        let until = Instant::now() + self.patience.start;
        loop {
            match self.messages.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Message::Heard(line)) if line == answer => return Ok(()),
                Ok(Message::Heard(line)) => each(self, &line),
                Ok(Message::Think(job, task)) => self.next = Some((job, task)),
                Ok(Message::Stop) => self.next = None,
                Ok(Message::Silence) | Err(_) => return Err(Problem::NotAnEngine),
            }
        }
    }

    /// Goes on until the engine fails. When the app drops its handle, the process ends and with it this loop.
    fn run(mut self) -> Result<(), Problem> {
        let mut name = String::new();
        self.say("uci").map_err(|_| Problem::NotAnEngine)?;
        self.expect("uciok", |talk, line| {
            if let Some(n) = line.strip_prefix("id name ") {
                name = n.trim().to_owned();
            } else if let Some(c) = choice(line) {
                talk.choices.insert(c.name.to_lowercase(), c);
            }
        })?;
        self.option("Threads", &self.threads.max(1).to_string())?;
        self.option("Hash", "64")?;
        // The answer still has to travel to the app, so the engine should not use its very last moment.
        self.option("Move Overhead", "100")?;
        self.say("isready")?;
        self.expect("readyok", |_, _| {})?;
        self.out.event(Event::Ready { name });
        self.begin()?;
        loop {
            let now = Instant::now();
            if self.lines_due.is_some_and(|t| t <= now) {
                self.deliver();
            }
            let wait = self.watch(now)?;
            match self.messages.recv_timeout(wait) {
                Ok(Message::Heard(line)) => self.hear(&line)?,
                Ok(Message::Think(job, task)) => {
                    self.next = Some((job, task));
                    self.begin()?;
                }
                Ok(Message::Stop) => {
                    self.next = None;
                    self.interrupt()?;
                }
                Ok(Message::Silence) => return Err(Problem::Crashed),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }

    /// Looks after an engine that says nothing, and returns how long to wait for the next message.
    fn watch(&mut self, now: Instant) -> Result<Duration, Problem> {
        let mut next = now + Duration::from_secs(3600);
        if let Some(s) = &self.search {
            if self.deadline.is_some_and(|t| t <= now) {
                return Err(Problem::Hangs);
            }
            if s.until.is_some_and(|t| t <= now) && !s.stopping {
                self.interrupt()?;
            } else if now >= self.heard_at + self.patience.answer && !self.asked && self.deadline.is_none() {
                // In a long search an engine can be quiet for a while, but it must always answer this.
                self.asked = true;
                self.say("isready")?;
                self.deadline = Some(now + self.patience.answer);
            }
        }
        if let Some(s) = &self.search {
            let quiet = (!self.asked).then_some(self.heard_at + self.patience.answer);
            let until = s.until.filter(|_| !s.stopping);
            next = [Some(next), self.deadline, until, quiet].into_iter().flatten().min().unwrap_or(next);
        }
        next = next.min(self.lines_due.unwrap_or(next));
        Ok(next.saturating_duration_since(now).max(Duration::from_millis(1)))
    }

    /// Asks the engine to end its search. It answers with a move, and only then it is free again.
    fn interrupt(&mut self) -> Result<(), Problem> {
        if let Some(s) = self.search.as_mut().filter(|s| !s.stopping) {
            s.stopping = true;
            self.deadline = Some(Instant::now() + self.patience.answer);
            self.say("stop")?;
        }
        Ok(())
    }

    fn option(&mut self, name: &str, value: &str) -> Result<(), Problem> {
        let key = name.to_lowercase();
        let Some(c) = self.choices.get(&key) else { return Ok(()) };
        let value = match (c.range, value.parse::<i64>()) {
            (Some((low, high)), Ok(v)) => v.max(low).min(high).to_string(),
            _ => value.to_owned(),
        };
        if self.set.get(&key) != Some(&value) {
            let line = format!("setoption name {} value {value}", c.name);
            self.say(&line)?;
            self.set.insert(key, value);
        }
        Ok(())
    }

    /// Starts the waiting task, if the engine is free.
    fn begin(&mut self) -> Result<(), Problem> {
        if self.search.is_some() {
            return if self.next.is_some() { self.interrupt() } else { Ok(()) };
        }
        let Some((job, task)) = self.next.take() else { return Ok(()) };
        let mut position = task.start.position.clone();
        let mut possible = true;
        for &m in &task.moves {
            possible &= position.is_legal(m);
            if !possible {
                break;
            }
            position.play_unchecked(m);
        }
        if !possible || position.legal_moves().is_empty() {
            self.out.event(Event::Best { job, mv: None });
            return Ok(());
        }
        let mode = task.start.mode;
        self.option("UCI_Chess960", if mode == CastlingMode::Chess960 { "true" } else { "false" })?;
        self.option("MultiPV", &task.lines.max(1).to_string())?;
        self.option("UCI_LimitStrength", if task.strength.is_some() { "true" } else { "false" })?;
        if let Some(elo) = task.strength {
            self.option("UCI_Elo", &elo.to_string())?;
        }
        if self.start.as_ref() != Some(&task.start) {
            self.say("ucinewgame")?;
            self.start = Some(task.start.clone());
        }
        let mut line = if task.start.is_standard() {
            "position startpos".into()
        } else {
            format!("position fen {}", task.start.fen())
        };
        if !task.moves.is_empty() {
            line += " moves";
            for m in &task.moves {
                line = format!("{line} {}", m.to_uci(mode));
            }
        }
        self.say(&line)?;
        let now = Instant::now();
        let spare = Duration::from_secs(2);
        let (go, until) = match task.limit {
            Limit::Time(t) => (format!("movetime {}", t.as_millis().max(1)), Some(now + t + spare)),
            Limit::Clocks { left: [white, black], bonus } => {
                // UCI has no delay. An increment of the same size leads to nearly the same play.
                let add = match bonus {
                    Bonus::None => Duration::ZERO,
                    Bonus::Increment(d) | Bonus::Delay(d) => d,
                }
                .as_millis();
                let ms = |d: Duration| d.as_millis().max(1);
                let own = if position.turn() == Color::White { white } else { black };
                (format!("wtime {} btime {} winc {add} binc {add}", ms(white), ms(black)), Some(now + own + spare))
            }
            Limit::Depth(d) => (format!("depth {}", d.max(1)), None),
            Limit::Endless => ("infinite".into(), None),
        };
        self.say(&format!("go {go}"))?;
        self.search = Some(Search { job, position, until, stopping: false });
        self.lines.clear();
        (self.heard_at, self.asked, self.deadline, self.lines_due) = (now, false, None, None);
        Ok(())
    }

    fn hear(&mut self, line: &str) -> Result<(), Problem> {
        self.heard_at = Instant::now();
        let Some(s) = &self.search else { return Ok(()) };
        if !s.stopping {
            (self.asked, self.deadline) = (false, None);
        }
        if let Some(rest) = line.strip_prefix("bestmove") {
            let mv = rest.split_whitespace().next().and_then(|m| read(m, &s.position));
            let (job, fallback) = (s.job, self.lines.get(&1).and_then(|l| l.moves.first().copied()));
            self.deliver();
            self.search = None;
            self.deadline = None;
            self.out.event(Event::Best { job, mv: mv.or(fallback) });
            return self.begin();
        }
        if !s.stopping
            && let Some(l) = info(line, &s.position)
        {
            self.lines.insert(l.rank, l);
            self.lines_due.get_or_insert(Instant::now() + COLLECT);
        }
        Ok(())
    }

    fn deliver(&mut self) {
        if self.lines_due.take().is_some()
            && let Some(s) = &self.search
        {
            for line in self.lines.values() {
                let _ = self.out.send.send(Event::Line { job: s.job, line: line.clone() });
            }
            call(&self.out.wake);
        }
    }
}

fn read(text: &str, position: &Chess) -> Option<Move> {
    text.parse::<UciMove>().ok()?.to_move(position).ok()
}

/// Reads a line such as `option name Hash type spin default 16 min 1 max 1024`.
fn choice(line: &str) -> Option<Choice> {
    let (name, rest) = line.strip_prefix("option name ")?.split_once(" type ")?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    let number = |key: &str| words.iter().position(|w| *w == key).and_then(|i| words.get(i + 1)?.parse::<i64>().ok());
    let range = (words.first() == Some(&"spin"))
        .then(|| (number("min").unwrap_or(i64::MIN), number("max").unwrap_or(i64::MAX)));
    Some(Choice { name: name.trim().to_owned(), range })
}

/// Reads a line such as `info depth 12 multipv 1 score cp 31 nodes 9000 pv e2e4 e7e5`.
fn info(line: &str, position: &Chess) -> Option<Line> {
    let mut words = line.strip_prefix("info ")?.split_whitespace();
    let (mut rank, mut depth, mut score, mut moves) = (1, 0, None, vec![]);
    let view = position.turn().fold_wb(1, -1);
    while let Some(w) = words.next() {
        match w {
            "depth" => depth = words.next()?.parse::<u32>().ok()?.min(255) as u8,
            "multipv" => rank = words.next()?.parse().ok()?,
            "score" => {
                let kind = words.next()?;
                let value = words.next()?.parse::<i32>().ok()?.saturating_mul(view);
                score = match kind {
                    "cp" => Some(Score::Pawns(value)),
                    "mate" => Some(Score::Mate(value)),
                    _ => None,
                };
            }
            // Not the real score yet, only that it is better or worse than this.
            "lowerbound" | "upperbound" => return None,
            "string" => return None,
            "pv" => {
                let mut p = position.clone();
                for m in words.by_ref() {
                    let Some(m) = read(m, &p) else { break };
                    p.play_unchecked(m);
                    moves.push(m);
                }
            }
            _ => {}
        }
    }
    (!moves.is_empty()).then_some(Line { rank, depth, score: score?, moves })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Stockfish for the tests that need it.
    pub fn stockfish() -> Option<PathBuf> {
        let path = std::env::var_os("PAWNTALE_ENGINE").map(PathBuf::from);
        if path.is_none() {
            println!("SKIPPED: this test needs a Stockfish program in PAWNTALE_ENGINE");
        }
        path
    }

    pub fn task(fen: &str, limit: Limit) -> Task {
        let start = if fen.is_empty() { Start::default() } else { Start::from_fen(fen, false).unwrap() };
        Task { start, moves: vec![], limit, lines: 1, strength: None }
    }

    /// Collects events until one of them fits, at most 15 seconds.
    fn until(e: &mut Engine, fits: impl Fn(&Event) -> bool) -> Vec<Event> {
        let (mut all, begin) = (vec![], Instant::now());
        while begin.elapsed() < Duration::from_secs(15) {
            for event in e.poll() {
                let done = fits(&event);
                all.push(event);
                if done {
                    return all;
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("nothing fits in {all:?}");
    }

    fn is_best(e: &Event) -> bool {
        matches!(e, Event::Best { .. })
    }

    #[test]
    fn settings_are_read_with_their_limits() {
        let c = |l| choice(l).map(|c| (c.name, c.range));
        assert_eq!(c("option name Hash type spin default 16 min 1 max 1024"), Some(("Hash".into(), Some((1, 1024)))));
        assert_eq!(
            c("option name Skill Level type spin default 20 min 0 max 20"),
            Some(("Skill Level".into(), Some((0, 20))))
        );
        assert_eq!(c("option name EvalFile type string default x"), Some(("EvalFile".into(), None)));
        assert_eq!(c("id name X"), None);
    }

    #[test]
    fn scores_are_from_whites_view() {
        let white = Chess::default();
        let l = info("info depth 5 seldepth 7 multipv 2 score cp 31 nodes 9 nps 9 time 1 pv e2e4 e7e5 zzzz", &white)
            .unwrap();
        assert_eq!((l.rank, l.depth, l.score, l.moves.len()), (2, 5, Score::Pawns(31), 2));
        let mut black = white.clone();
        black.play_unchecked(l.moves[0]);
        assert_eq!(info("info depth 1 score cp 31 pv e7e5", &black).unwrap().score, Score::Pawns(-31));
        assert_eq!(info("info depth 1 score mate -3 pv e7e5", &black).unwrap().score, Score::Mate(3));
        for useless in [
            "info string hello pv e7e5",
            "info depth 9 score cp 5 lowerbound pv e7e5",
            "info depth 3",
            "info score",
            "info depth x",
        ] {
            assert_eq!(info(useless, &black), None, "{useless}");
        }
    }

    #[test]
    fn a_missing_engine_fails_at_once_and_every_time() {
        let mut e = Engine::start("/no/such/engine", 1, None);
        until(&mut e, |e| *e == Event::Failed(Problem::Missing));
        e.think(task("", Limit::Depth(1)));
        until(&mut e, |e| *e == Event::Failed(Problem::Missing));
        e.stop();
    }

    /// Small shell scripts that behave like engines with a fault.
    #[cfg(unix)]
    mod faults {
        use super::*;

        fn start(name: &str) -> Engine {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/engines").join(name);
            // Only the silent one is given up soon. The system can take seconds to start a script for the first time.
            let wait = if name == "silent.sh" { 500 } else { 12_000 };
            let patience = Patience { start: Duration::from_millis(wait), answer: Duration::from_millis(400) };
            Engine::launch(path, 1, None, patience)
        }

        #[test]
        fn a_program_that_is_no_engine() {
            until(&mut start("silent.sh"), |e| *e == Event::Failed(Problem::NotAnEngine));
            until(&mut start("quits.sh"), |e| *e == Event::Failed(Problem::NotAnEngine));
        }

        #[test]
        fn an_engine_that_crashes_or_hangs_while_thinking() {
            for (name, problem) in [("crashes.sh", Problem::Crashed), ("hangs.sh", Problem::Hangs)] {
                for limit in [Limit::Time(Duration::from_millis(10)), Limit::Endless] {
                    let mut e = start(name);
                    e.think(task("", limit));
                    until(&mut e, |e| *e == Event::Failed(problem));
                }
            }
        }

        #[test]
        fn only_announced_settings_are_sent_and_within_their_limits() {
            let mut e = start("strict.sh");
            let mut t = task("", Limit::Depth(1));
            (t.lines, t.strength) = (9, Some(1500));
            let job = e.think(t);
            let all = until(&mut e, is_best);
            assert!(matches!(&all[0], Event::Ready { name } if name == "Strict"), "{all:?}");
            assert_eq!(
                all.last(),
                Some(&Event::Best { job, mv: "e2e4".parse::<UciMove>().unwrap().to_move(&Chess::default()).ok() })
            );
        }

        #[test]
        fn the_process_ends_with_the_handle() {
            let e = start("hangs.sh");
            let begin = Instant::now();
            let id = loop {
                if let Some(c) = &lock(&e.process).child {
                    break c.id();
                }
                assert!(begin.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(5));
            };
            let alive = || Command::new("ps").args(["-p", &id.to_string()]).output().unwrap().status.success();
            assert!(alive());
            drop(e);
            assert!(!alive());
        }
    }

    #[test]
    fn stockfish_finds_mate_and_compares_moves() {
        let Some(path) = stockfish() else { return };
        let mut e = Engine::start(path, 1, None);
        let mut t = task("7k/8/5K2/6Q1/8/8/8/8 w - - 0 1", Limit::Depth(8));
        t.lines = 3;
        let job = e.think(t);
        let all = until(&mut e, is_best);
        let lines: Vec<&Line> =
            all.iter().filter_map(|e| if let Event::Line { line, .. } = e { Some(line) } else { None }).collect();
        assert!(lines.iter().any(|l| l.rank == 3));
        let first = lines.iter().rev().find(|l| l.rank == 1).unwrap();
        assert_eq!(first.score, Score::Mate(1));
        assert_eq!(all.last(), Some(&Event::Best { job, mv: Some(first.moves[0]) }));
        // The same for Black, so the score is negative.
        e.think(task("8/8/8/8/6q1/5k2/8/7K b - - 0 1", Limit::Depth(8)));
        let all = until(&mut e, is_best);
        assert!(all.iter().any(|e| matches!(e, Event::Line { line, .. } if line.score == Score::Mate(-1))));
    }

    #[test]
    fn a_new_task_replaces_the_old_one() {
        let Some(path) = stockfish() else { return };
        let mut e = Engine::start(path, 1, None);
        for _ in 0..20 {
            e.think(task("", Limit::Endless));
            thread::sleep(Duration::from_millis(3));
        }
        let last = e.think(task("", Limit::Time(Duration::from_millis(50))));
        for event in until(&mut e, is_best) {
            assert!(!matches!(event, Event::Failed(_)));
            if let Event::Line { job, .. } | Event::Best { job, .. } = event {
                assert_eq!(job, last);
            }
        }
        e.think(task("", Limit::Endless));
        until(&mut e, |e| matches!(e, Event::Line { .. }));
        e.stop();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(e.poll(), []);
    }

    #[test]
    fn chess960_castling_clocks_and_finished_games() {
        let Some(path) = stockfish() else { return };
        let mut e = Engine::start(path, 1, None);
        let start = Start::from_fen("rk5r/pppppppp/8/8/8/8/PPPPPPPP/RK5R w HAha - 0 1", true).unwrap();
        let castle = Move::Castle { king: "b1".parse().unwrap(), rook: "h1".parse().unwrap() };
        let limit =
            Limit::Clocks { left: [Duration::from_secs(1); 2], bonus: Bonus::Delay(Duration::from_millis(100)) };
        let job = e.think(Task { start, moves: vec![castle], limit, lines: 1, strength: Some(1400) });
        assert!(matches!(until(&mut e, is_best).last(), Some(Event::Best { job: j, mv: Some(_) }) if *j == job));
        let job = e.think(task("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", Limit::Endless));
        assert_eq!(until(&mut e, is_best).last(), Some(&Event::Best { job, mv: None }));
    }
}
