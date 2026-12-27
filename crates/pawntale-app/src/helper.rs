// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Connects the table with the computer: its moves, hints, the analysis of a position and of a whole game.
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bevy::{platform::cell::SyncCell, prelude::*, time::Real};
use pawntale_core::{
    NodeId, ROOT,
    game::balance,
    shakmaty::{Chess, Color as Side, Move, Position, san::SanPlus},
    tree::landing,
};
use pawntale_engine::{
    Answer, Clocks, Computer, Engine, Event, Hints, Judged, LEVELS, Limit, Line, Pace, Problem, Review, ReviewEvent,
    Score, Task,
};

use crate::{
    board::{Hand, Piece},
    drama::Theatre,
    place,
    settings::Settings,
    table::{Purpose, Seat, Table, index},
    ui::Nav,
    wake::Waker,
};

/// How long the engine looks at one position of an analysis. Endless would keep the computer hot for nothing.
const LOOK: Duration = Duration::from_secs(30);
/// How long it looks at each position of a whole game.
const REVIEW: Duration = Duration::from_millis(300);
/// How many continuations it compares.
const LINES: u8 = 3;

/// The opponent and what it is busy with.
struct Opponent {
    level: u8,
    path: PathBuf,
    computer: Computer,
    round: u32,
    /// It is its turn, and it knows the position.
    asked: bool,
    /// Its move and how long it thought. It waits until a scene is over.
    ready: Option<(Move, Duration)>,
}

/// Looks at one position after another.
struct Analysis {
    engine: Engine,
    path: PathBuf,
    /// The position that it looks at, and the number of that task.
    at: Option<(u32, NodeId)>,
    job: u64,
}

/// Something that works in the background. Bevy wants to know that only one system at a time can use it.
struct Slot<T>(SyncCell<Option<T>>);

impl<T> Slot<T> {
    fn new(value: Option<T>) -> Self {
        Self(SyncCell::new(value))
    }

    fn get(&mut self) -> &mut Option<T> {
        self.0.get()
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self::new(None)
    }
}

#[derive(Resource, Default)]
pub struct Helper {
    opponent: Slot<Opponent>,
    hints: Slot<(PathBuf, Hints)>,
    /// The position for which a hint was asked.
    pub hint_for: Option<(u32, NodeId)>,
    /// The position for which a hint is shown.
    hint_shown: Option<(u32, NodeId)>,

    /// The player wants to see an analysis.
    pub analysing: bool,
    analysis: Slot<Analysis>,
    pub lines: Vec<Line>,
    pub name: String,

    review: Slot<Review>,
    /// How many positions of the whole game have been looked at, and how many there are.
    pub progress: Option<(usize, usize)>,
    pub judged: BTreeMap<NodeId, Judged>,
    round: u32,
    pub problem: Option<Problem>,
}

impl Helper {
    /// Looks at every move of the game on the table.
    pub fn check_game(&mut self, table: &Table, settings: &Settings, waker: &Waker) {
        self.judged.clear();
        self.problem = None;
        let review = Review::start(engine(settings), table.tree(), REVIEW, threads(), wake(waker));
        self.progress = Some((0, review.total()));
        self.review = Slot::new(Some(review));
    }

    pub fn ask_hint(&mut self, table: &Table, settings: &Settings, waker: &Waker) {
        let path = engine(settings);
        let hints = self.hints.get();
        if hints.as_ref().is_none_or(|h| h.0 != path) {
            *hints = Some((path.clone(), Hints::new(path, wake(waker))));
        }
        let Some((_, hints)) = hints else { return };
        hints.ask(&table.tree().start(), &path_to(table, table.at));
        self.hint_for = Some((table.round, table.at));
    }
}

fn wake(waker: &Waker) -> Option<pawntale_engine::Wake> {
    let waker = waker.clone();
    Some(Box::new(move || waker.wake()))
}

pub fn engine(settings: &Settings) -> PathBuf {
    if settings.engine.is_empty() { place::stockfish() } else { PathBuf::from(&settings.engine) }
}

/// Half of the processor for the analysis, so that everything else stays smooth.
fn threads() -> u16 {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8) as u16)
}

fn path_to(table: &Table, at: NodeId) -> Vec<Move> {
    table.tree().path(at).into_iter().filter_map(|id| table.tree().step(id)).map(|s| s.mv).collect()
}

/// Moves in the usual notation, with numbers.
pub fn notation(position: &Chess, moves: &[Move]) -> String {
    let mut p = position.clone();
    let mut out = String::new();
    for (i, &m) in moves.iter().enumerate() {
        let number = p.fullmoves();
        if p.turn().is_white() {
            out += &format!("{number}. ");
        } else if i == 0 {
            out += &format!("{number}… ");
        }
        out += &SanPlus::from_move_and_play_unchecked(&mut p, m).to_string();
        out.push(' ');
    }
    out.trim_end().to_owned()
}

/// Such as `+0.31` or `#4`. Plus is good for White.
pub fn score(s: Score) -> String {
    match s {
        Score::Pawns(p) => format!("{}{:.2}", if p < 0 { "−" } else { "+" }, p.abs() as f32 / 100.0),
        Score::Mate(m) => format!("{}#{}", if m < 0 { "−" } else { "" }, m.abs()),
    }
}

/// Whether the computer agrees to a draw: when it does not stand better and little can happen any more.
fn agrees(position: &Chess, me: Side) -> bool {
    let ahead = balance(position) * me.fold_wb(1, -1);
    ahead < 0 || ahead == 0 && (position.board().occupied().count() <= 10 || position.fullmoves().get() > 60)
}

/// Collects all answers and asks new questions.
pub fn help(
    time: Res<Time<Real>>,
    (settings, waker, theatre): (Res<Settings>, Res<Waker>, Res<Theatre>),
    pieces: Query<&Piece>,
    mut table: ResMut<Table>,
    mut hand: ResMut<Hand>,
    mut nav: ResMut<Nav>,
    mut helper: ResMut<Helper>,
) {
    let now = time.elapsed();
    let helper = &mut *helper;
    if helper.round != table.round {
        helper.round = table.round;
        helper.judged.clear();
        helper.lines.clear();
        helper.review = Slot::new(None);
        helper.progress = None;
        helper.problem = None;
    }
    let t = settings.language.texts();
    let quiet = !theatre.busy() && pieces.iter().all(|p| p.time >= 1.0);
    if opponent(helper.opponent.get(), &mut table, &settings, &waker, quiet, now) {
        nav.note(t.no_stockfish, now);
    }
    answer_draw(&mut table, &mut nav, t.draw_declined, now);
    show_hint(helper, &table, &mut hand);
    analyse(helper, &table, &settings, &waker);
    check(helper, &mut table);
}

/// Returns true when Stockfish is missing and a simpler player has stepped in.
fn opponent(
    slot: &mut Option<Opponent>,
    table: &mut Table,
    settings: &Settings,
    waker: &Waker,
    quiet: bool,
    now: Duration,
) -> bool {
    let level = table.seats.iter().find_map(|s| if let Seat::Computer(l) = s { Some(*l) } else { None });
    let Some(level) = level.filter(|_| table.purpose == Purpose::Play) else {
        *slot = None;
        return false;
    };
    let path = engine(settings);
    if slot.as_ref().is_none_or(|o| o.level != level || o.round != table.round || o.path != path) {
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let which = LEVELS[usize::from(level).clamp(1, LEVELS.len()) - 1];
        let computer = Computer::new(which, &path, seed, Pace::default(), wake(waker));
        *slot = Some(Opponent { level, path, computer, round: table.round, asked: false, ready: None });
    }
    let Some(o) = slot else { return false };
    if !table.playing() || table.paused || table.seat(table.game.turn()) == Seat::Here {
        if std::mem::take(&mut o.asked) {
            o.computer.stop();
        }
        o.ready = None;
        return false;
    }
    let mut replaced = false;
    if !o.asked {
        o.asked = true;
        let clocks = match (table.clock.left(Side::White, now), table.clock.left(Side::Black, now), table.game.control)
        {
            (Some(white), Some(black), Some(c)) => Some(Clocks { left: [white, black], bonus: c.bonus }),
            _ => None,
        };
        o.computer.think(&table.tree().start(), &path_to(table, table.game.last()), clocks);
    }
    for answer in o.computer.poll() {
        match answer {
            Answer::Move { mv, .. } => o.ready = Some((mv, table.clock.thought(now))),
            Answer::Fallback(_) => replaced = true,
        }
    }
    // Pieces that are still on their way do not cost the computer any time: it had finished thinking before.
    if let Some((mv, thought)) = o.ready.filter(|_| quiet) {
        o.ready = None;
        o.asked = false;
        table.receive(mv, Some(thought), now);
    }
    replaced
}

fn answer_draw(table: &mut Table, nav: &mut Nav, declined: &str, now: Duration) {
    let Some(by) = table.game.offer().filter(|_| table.playing()) else { return };
    if matches!(table.seats[index(!by)], Seat::Computer(_)) {
        let yes = agrees(table.game.position(), !by);
        table.answer_draw(yes);
        if !yes {
            nav.note(declined, now);
        }
    }
}

fn show_hint(helper: &mut Helper, table: &Table, hand: &mut Hand) {
    let here = Some((table.round, table.at));
    if helper.hint_for.is_some() && helper.hint_for != here {
        helper.hint_for = None;
        if let Some((_, h)) = helper.hints.get() {
            h.stop();
        }
    }
    for answer in helper.hints.get().as_mut().map(|h| h.1.poll()).unwrap_or_default() {
        if let Answer::Move { mv, .. } = answer
            && helper.hint_for.take().is_some()
            && let Some(from) = mv.from()
        {
            hand.hint = Some((from, landing(mv, table.position().turn())));
            helper.hint_shown = here;
        }
    }
    if hand.hint.is_some() && helper.hint_shown != here {
        hand.hint = None;
    }
}

fn analyse(helper: &mut Helper, table: &Table, settings: &Settings, waker: &Waker) {
    let slot = helper.analysis.get();
    if !helper.analysing || table.purpose != Purpose::Study {
        if slot.take().is_some() {
            helper.lines.clear();
        }
        return;
    }
    let path = engine(settings);
    if slot.as_ref().is_none_or(|a| a.path != path) {
        helper.problem = None;
        let engine = Engine::start(&path, threads(), wake(waker));
        *slot = Some(Analysis { engine, path, at: None, job: 0 });
    }
    let Some(a) = slot else { return };
    let here = (table.round, table.at);
    if a.at != Some(here) {
        a.at = Some(here);
        helper.lines.clear();
        a.job = a.engine.think(Task {
            start: table.tree().start(),
            moves: path_to(table, table.at),
            limit: Limit::Time(LOOK),
            lines: LINES,
            strength: None,
        });
    }
    for event in a.engine.poll() {
        match event {
            Event::Ready { name } => helper.name = name,
            Event::Line { job, line } if job == a.job => {
                let place = helper.lines.iter().position(|l| l.rank >= line.rank).unwrap_or(helper.lines.len());
                if helper.lines.get(place).is_some_and(|l| l.rank == line.rank) {
                    helper.lines[place] = line;
                } else {
                    helper.lines.insert(place, line);
                }
            }
            Event::Failed(p) => helper.problem = Some(p),
            _ => {}
        }
    }
    if helper.problem.is_some() {
        helper.analysing = false;
    }
}

fn check(helper: &mut Helper, table: &mut Table) {
    let Some(review) = helper.review.get() else { return };
    let mut over = false;
    for event in review.poll() {
        match event {
            ReviewEvent::Judged(j) => {
                if let Some(p) = &mut helper.progress {
                    p.0 += 1;
                }
                // Marks that a person has set stay.
                if j.node != ROOT
                    && table.tree().contains(j.node)
                    && let Some(g) = j.verdict.glyph()
                {
                    let glyphs = &mut table.game.tree.node_mut(j.node).glyphs;
                    if !glyphs.iter().any(|g| (1..=6).contains(g)) {
                        glyphs.insert(0, g);
                        table.unsaved = true;
                    }
                }
                helper.judged.insert(j.node, j);
            }
            ReviewEvent::Done => over = true,
            ReviewEvent::Failed(p) => (over, helper.problem) = (true, Some(p)),
        }
    }
    if over {
        helper.review = Slot::new(None);
        helper.progress = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pawntale_core::{Start, TimeControl};

    fn wait(slot: &mut Option<Opponent>, table: &mut Table, until: impl Fn(&Table) -> bool) -> bool {
        let settings = Settings { engine: "/no/such/engine".into(), ..Settings::default() };
        let begin = std::time::Instant::now();
        let mut replaced = false;
        while !until(table) {
            assert!(begin.elapsed() < Duration::from_secs(10));
            table.tick(begin.elapsed(), false);
            replaced |= opponent(slot, table, &settings, &Waker::default(), true, begin.elapsed());
            std::thread::sleep(Duration::from_millis(5));
        }
        replaced
    }

    #[test]
    fn the_computer_plays_its_side_and_steps_in_for_stockfish() {
        let mut table = Table::default();
        let names = [String::new(), String::new()];
        let control = Some(TimeControl::minutes(5));
        table.start(Start::default(), control, names, [Seat::Computer(9), Seat::Here]);
        let mut slot = None;
        assert!(wait(&mut slot, &mut table, |t| t.game.len() == 1), "a simpler player steps in, and we hear about it");
        assert!(table.my_turn());
        let reply = table.position().legal_moves()[0];
        table.play(reply, Duration::from_secs(1));
        assert!(!wait(&mut slot, &mut table, |t| t.game.len() == 3), "it is said only once");
        let thought = table.game.moves()[2].timing.thought.unwrap();
        assert!(thought < Duration::from_secs(3), "{thought:?}");
    }

    #[test]
    fn a_scene_costs_the_computer_no_time() {
        let mut table = Table::default();
        let control = Some(TimeControl::minutes(5));
        table.start(Start::default(), control, Default::default(), [Seat::Here, Seat::Computer(1)]);
        table.tick(Duration::ZERO, false);
        table.play(table.tree().read_move(table.at, "e4").unwrap(), Duration::ZERO);
        let (mut slot, settings, begin) = (None, Settings::default(), std::time::Instant::now());
        while table.game.len() < 2 {
            let now = begin.elapsed();
            assert!(now < Duration::from_secs(10));
            let scene = slot.as_ref().is_none_or(|o: &Opponent| o.ready.is_none());
            table.tick(now, true);
            opponent(&mut slot, &mut table, &settings, &Waker::default(), !scene, now);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(begin.elapsed() > Duration::from_millis(100), "it takes its time like a person");
        assert_eq!(table.game.moves()[1].timing.thought, Some(Duration::ZERO));
        assert_eq!(table.game.clocks(), [control.map(|c| c.base); 2]);
    }

    #[test]
    fn taking_back_makes_it_think_again() {
        let mut table = Table::default();
        table.start(Start::default(), None, [String::new(), String::new()], [Seat::Here, Seat::Computer(1)]);
        let mut slot = None;
        for _ in 0..2 {
            let m = table.tree().read_move(table.at, "e4").unwrap();
            table.play(m, Duration::ZERO);
            wait(&mut slot, &mut table, |t| t.game.len() == 2);
            table.ask_take_back();
            assert_eq!(table.game.len(), 0);
            wait(&mut slot, &mut table, |_| true);
            let settings = Settings::default();
            opponent(&mut slot, &mut table, &settings, &Waker::default(), true, Duration::ZERO);
        }
    }

    #[test]
    fn texts_for_people() {
        let t = Table::default();
        let read = |at: &Chess, all: &[&str]| {
            let mut p = at.clone();
            let mut out = vec![];
            for s in all {
                let m = s.parse::<pawntale_core::shakmaty::san::San>().unwrap().to_move(&p).unwrap();
                p.play_unchecked(m);
                out.push(m);
            }
            out
        };
        let line = read(t.position(), &["e4", "e5", "Nf3"]);
        assert_eq!(notation(t.position(), &line), "1. e4 e5 2. Nf3");
        let mut p = t.position().clone();
        p.play_unchecked(line[0]);
        assert_eq!(notation(&p, &line[1..]), "1… e5 2. Nf3");
        assert_eq!(score(Score::Pawns(-31)), "−0.31");
        assert_eq!(score(Score::Pawns(120)), "+1.20");
        assert_eq!(score(Score::Mate(-3)), "−#3");
    }

    #[test]
    fn the_computer_takes_a_draw_only_when_it_is_not_better() {
        let at = |fen| Start::from_fen(fen, false).unwrap().position;
        assert!(!agrees(&Chess::default(), Side::Black));
        assert!(agrees(&at("4k3/8/8/8/8/8/4P3/4K2R w - - 0 1"), Side::Black));
        assert!(!agrees(&at("4k3/8/8/8/8/8/4P3/4K2R w - - 0 1"), Side::White));
        assert!(agrees(&at("4k3/4p3/8/8/8/8/4P3/4K3 w - - 0 1"), Side::White));
    }
}
