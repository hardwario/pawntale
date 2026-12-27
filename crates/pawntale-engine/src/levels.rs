// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer as an opponent, in ten levels.
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use pawntale_core::{
    Bonus, Start,
    shakmaty::{Move, Position},
};

use crate::{
    Dice, SharedWake, Wake,
    beginner::{self, CAREFUL, STYLES, Style},
    call,
    uci::{Engine, Event, Limit, Problem, Task},
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Player {
    /// Our own simple player.
    Own(Style),
    /// Stockfish with a rating, or at full strength.
    Stockfish(Option<u16>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// 1 is the easiest one.
    pub number: u8,
    /// A name for the translations of the app.
    pub key: &'static str,
    player: Player,
}

impl Level {
    /// The rating that Stockfish plays with. Our own levels have none, because nobody has measured them with people.
    pub fn rating(&self) -> Option<u16> {
        match self.player {
            Player::Stockfish(rating) => rating,
            Player::Own(_) => None,
        }
    }

    pub fn needs_stockfish(&self) -> bool {
        matches!(self.player, Player::Stockfish(_))
    }
}

const fn own(number: u8, key: &'static str) -> Level {
    Level { number, key, player: Player::Own(STYLES[number as usize - 1]) }
}

const fn stockfish(number: u8, key: &'static str, rating: Option<u16>) -> Level {
    Level { number, key, player: Player::Stockfish(rating) }
}

/// The steps between the levels are measured with `examples/compare_levels.rs`. After any change here or in the styles
/// of our own player, each level should still win about three of four games against the one before.
pub const LEVELS: [Level; 10] = [
    own(1, "first-steps"),
    own(2, "beginner"),
    own(3, "learner"),
    own(4, "casual"),
    own(5, "keen"),
    stockfish(6, "club-start", Some(1320)),
    stockfish(7, "club", Some(1500)),
    stockfish(8, "strong-club", Some(1800)),
    stockfish(9, "expert", Some(2200)),
    stockfish(10, "full-strength", None),
];

/// How much time the computer takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// An answer at once feels unfriendly, so every move takes about this long.
    pub minimum: Duration,
    /// How long Stockfish thinks without a clock.
    pub thinking: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self { minimum: Duration::from_millis(600), thinking: Duration::from_millis(1000) }
    }
}

/// What both clocks show, White first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clocks {
    pub left: [Duration; 2],
    pub bonus: Bonus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Move {
        job: u64,
        mv: Move,
    },
    /// Stockfish cannot be used, so our own strongest level goes on. This comes at most once.
    Fallback(Problem),
}

/// An opponent. It does not matter from outside which program is behind it.
pub struct Computer {
    to: Sender<Order>,
    answers: Receiver<Answer>,
    last_job: u64,
    wanted: Option<u64>,
}

struct Question {
    job: u64,
    start: Start,
    moves: Vec<Move>,
    clocks: Option<Clocks>,
}

enum Order {
    Think(Box<Question>),
    Stop,
    /// Stockfish has something to say.
    Look,
    Leave,
}

impl Computer {
    /// `engine` is the path of Stockfish, which starts only if the level needs it.
    pub fn new(level: Level, engine: impl Into<PathBuf>, seed: u64, pace: Pace, wake: Option<Wake>) -> Self {
        let strongest = STYLES[STYLES.len() - 1];
        Self::with_spare(level.player, strongest, engine.into(), seed, pace, wake.map(Arc::from))
    }

    fn with_spare(player: Player, spare: Style, engine: PathBuf, seed: u64, pace: Pace, wake: SharedWake) -> Self {
        let (to, orders) = channel();
        let (send, answers) = channel();
        let back = to.clone();
        thread::spawn(move || {
            let poke: SharedWake = Some(Arc::new(move || {
                let _ = back.send(Order::Look);
            }));
            let stockfish = matches!(player, Player::Stockfish(_)).then(|| Engine::shared(engine, 1, poke));
            let desk =
                Desk { player, spare, stockfish, seed, pace, send, wake, question: None, asked: None, ready: None };
            desk.run(&orders);
        });
        Self { to, answers, last_job: 0, wanted: None }
    }

    /// Asks for a move after these moves and returns the number of the job. A question asked before is dropped.
    /// If the game is over there, no answer comes.
    pub fn think(&mut self, start: &Start, moves: &[Move], clocks: Option<Clocks>) -> u64 {
        self.last_job += 1;
        self.wanted = Some(self.last_job);
        let question = Question { job: self.last_job, start: start.clone(), moves: moves.to_vec(), clocks };
        let _ = self.to.send(Order::Think(Box::new(question)));
        self.last_job
    }

    /// Drops the current question.
    pub fn stop(&mut self) {
        self.wanted = None;
        let _ = self.to.send(Order::Stop);
    }

    pub fn poll(&mut self) -> Vec<Answer> {
        let wanted = self.wanted;
        self.answers.try_iter().filter(|a| !matches!(a, Answer::Move { job, .. } if Some(*job) != wanted)).collect()
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = self.to.send(Order::Leave);
    }
}

/// The best move for a player who asks for help. Stockfish finds it within about a second. Without Stockfish our own
/// player answers and makes no mistakes on purpose. Stockfish starts with the first question and then stays ready.
pub struct Hints {
    engine: PathBuf,
    wake: SharedWake,
    helper: Option<Computer>,
}

impl Hints {
    pub fn new(engine: impl Into<PathBuf>, wake: Option<Wake>) -> Self {
        Self { engine: engine.into(), wake: wake.map(Arc::from), helper: None }
    }

    pub fn ask(&mut self, start: &Start, moves: &[Move]) -> u64 {
        let helper = self.helper.get_or_insert_with(|| {
            let pace = Pace { minimum: Duration::ZERO, thinking: Duration::from_millis(800) };
            Computer::with_spare(Player::Stockfish(None), CAREFUL, self.engine.clone(), 0, pace, self.wake.clone())
        });
        helper.think(start, moves, None)
    }

    pub fn stop(&mut self) {
        if let Some(h) = &mut self.helper {
            h.stop();
        }
    }

    pub fn poll(&mut self) -> Vec<Answer> {
        self.helper.as_mut().map(Computer::poll).unwrap_or_default()
    }
}

/// The side of the computer that runs in its own thread.
struct Desk {
    player: Player,
    /// Our own player that takes over without Stockfish.
    spare: Style,
    stockfish: Option<Engine>,
    seed: u64,
    pace: Pace,
    send: Sender<Answer>,
    wake: SharedWake,
    /// The question that Stockfish is thinking about, with its number there and the time of the answer.
    question: Option<Question>,
    asked: Option<(u64, Instant)>,
    /// A move that waits until enough time has passed.
    ready: Option<(Instant, Answer)>,
}

impl Desk {
    fn run(mut self, orders: &Receiver<Order>) {
        loop {
            let wait = self
                .ready
                .as_ref()
                .map_or(Duration::from_secs(3600), |r| r.0.saturating_duration_since(Instant::now()));
            match orders.recv_timeout(wait) {
                Ok(Order::Think(q)) => {
                    self.forget();
                    self.answer(*q);
                }
                Ok(Order::Stop) => self.forget(),
                Ok(Order::Look) => self.look(),
                Ok(Order::Leave) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some((_, answer)) = self.ready.take() {
                        self.give(answer);
                    }
                }
            }
        }
    }

    fn give(&self, answer: Answer) {
        let _ = self.send.send(answer);
        call(&self.wake);
    }

    fn forget(&mut self) {
        (self.question, self.asked, self.ready) = (None, None, None);
        if let Some(s) = &mut self.stockfish {
            s.stop();
        }
    }

    fn answer(&mut self, q: Question) {
        let begin = Instant::now();
        let mut position = q.start.position.clone();
        for &m in &q.moves {
            if !position.is_legal(m) {
                return;
            }
            position.play_unchecked(m);
        }
        let own = q.clocks.map(|c| (c.left[position.turn().fold_wb(0, 1)], c.bonus));
        let choices = position.legal_moves().len();
        let mut dice = Dice(self.seed ^ q.moves.len() as u64);
        let due = begin + minimum(self.pace.minimum, choices, own, dice.part());
        match (self.player, &mut self.stockfish) {
            (Player::Own(style), _) => {
                if let Some(mv) = beginner::choose(&q.start, &q.moves, style, self.seed) {
                    self.ready = Some((due, Answer::Move { job: q.job, mv }));
                }
            }
            (Player::Stockfish(strength), Some(engine)) => {
                let limit = match q.clocks {
                    // With a rating it hardly needs time to think. At full strength it knows best how to share it out.
                    Some(c) if strength.is_none() => Limit::Clocks { left: c.left, bonus: c.bonus },
                    _ => Limit::Time(
                        own.map_or(self.pace.thinking, |o| self.pace.thinking.min(share(o)))
                            .max(Duration::from_millis(5)),
                    ),
                };
                let task = Task { start: q.start.clone(), moves: q.moves.clone(), limit, lines: 1, strength };
                self.asked = Some((engine.think(task), due));
                self.question = Some(q);
            }
            (Player::Stockfish(_), None) => {}
        }
    }

    fn look(&mut self) {
        for event in self.stockfish.as_mut().map(Engine::poll).unwrap_or_default() {
            match event {
                Event::Best { job, mv } => {
                    // The question is answered now. If Stockfish crashes later, it must not be answered again.
                    let Some((_, due)) = self.asked.take_if(|a| a.0 == job) else { continue };
                    let Some(q) = self.question.take() else { continue };
                    // An engine without a sensible answer must not leave the player waiting.
                    let mv = mv.or_else(|| beginner::choose(&q.start, &q.moves, self.spare, self.seed));
                    self.ready = mv.map(|mv| (due, Answer::Move { job: q.job, mv }));
                }
                Event::Failed(problem) => {
                    (self.stockfish, self.asked) = (None, None);
                    self.player = Player::Own(self.spare);
                    self.give(Answer::Fallback(problem));
                    if let Some(q) = self.question.take() {
                        self.answer(q);
                    }
                    return;
                }
                _ => {}
            }
        }
    }
}

/// How much of a short clock one move may take.
fn share((left, bonus): (Duration, Bonus)) -> Duration {
    let add = match bonus {
        Bonus::None => Duration::ZERO,
        Bonus::Increment(d) | Bonus::Delay(d) => d,
    };
    left / 40 + add.min(left / 4) / 2
}

/// The least time for a move, a little different each time. A move without a choice is quicker.
fn minimum(usual: Duration, choices: usize, clock: Option<(Duration, Bonus)>, part: f32) -> Duration {
    let time = usual.mul_f32(if choices < 2 { 0.5 } else { 0.7 + 0.7 * part });
    clock.map_or(time, |c| time.min(share(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uci::tests::stockfish as program;

    fn wait(c: &mut Computer) -> Vec<Answer> {
        let (mut all, begin) = (vec![], Instant::now());
        while begin.elapsed() < Duration::from_secs(15) {
            all.append(&mut c.poll());
            if let Some(Answer::Move { .. }) = all.last() {
                return all;
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("no answer, only {all:?}");
    }

    #[test]
    fn levels_are_in_order() {
        for (i, l) in LEVELS.iter().enumerate() {
            assert_eq!((l.number as usize, l.needs_stockfish()), (i + 1, i >= 5));
        }
        let ratings: Vec<u16> = LEVELS.iter().filter_map(Level::rating).collect();
        assert!(ratings.is_sorted() && ratings[0] == 1320);
    }

    #[test]
    fn our_own_player_answers_after_a_natural_moment() {
        let mut c = Computer::new(LEVELS[0], "/no/such/engine", 3, Pace::default(), None);
        let begin = Instant::now();
        let job = c.think(&Start::default(), &[], None);
        let all = wait(&mut c);
        assert!(matches!(all[..], [Answer::Move { job: j, .. }] if j == job), "{all:?}");
        let took = begin.elapsed().as_millis();
        assert!((400..1000).contains(&took), "{took} ms");
        // With a short clock it hurries.
        let begin = Instant::now();
        c.think(&Start::default(), &[], Some(Clocks { left: [Duration::from_secs(4); 2], bonus: Bonus::None }));
        wait(&mut c);
        assert!(begin.elapsed() < Duration::from_millis(250));
    }

    #[test]
    fn a_dropped_question_gets_no_answer() {
        let pace = Pace { minimum: Duration::from_millis(60), ..Pace::default() };
        let mut c = Computer::new(LEVELS[1], "/no/such/engine", 3, pace, None);
        c.think(&Start::default(), &[], None);
        c.stop();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(c.poll(), []);
        c.think(&Start::default(), &[], None);
        let second = c.think(&Start::default(), &[], None);
        assert!(matches!(wait(&mut c)[..], [Answer::Move { job, .. }] if job == second));
        thread::sleep(Duration::from_millis(200));
        assert_eq!(c.poll(), []);
    }

    #[test]
    fn without_stockfish_our_own_player_takes_over() {
        let pace = Pace { minimum: Duration::ZERO, ..Pace::default() };
        let mut c = Computer::new(LEVELS[8], "/no/such/engine", 3, pace, None);
        c.think(&Start::default(), &[], None);
        assert!(matches!(wait(&mut c)[..], [Answer::Fallback(Problem::Missing), Answer::Move { .. }]));
        c.think(&Start::default(), &[], None);
        assert!(matches!(wait(&mut c)[..], [Answer::Move { .. }]), "it is said only once");
        let mut h = Hints::new("/no/such/engine", None);
        assert_eq!(h.poll(), []);
        h.ask(&Start::default(), &[]);
        assert!(matches!(wait(h.helper.as_mut().unwrap())[..], [Answer::Fallback(_), Answer::Move { .. }]));
    }

    #[cfg(unix)]
    #[test]
    fn a_crash_after_the_answer_does_not_answer_twice() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/engines/once.sh");
        let pace = Pace { minimum: Duration::ZERO, ..Pace::default() };
        let mut c = Computer::new(LEVELS[6], path, 3, pace, None);
        c.think(&Start::default(), &[], None);
        let (mut all, begin) = (wait(&mut c), Instant::now());
        while !all.iter().any(|a| matches!(a, Answer::Fallback(_))) && begin.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(5));
            all.append(&mut c.poll());
        }
        // Long enough for a second answer, which our own player would give at once.
        thread::sleep(Duration::from_millis(200));
        all.append(&mut c.poll());
        let moves = all.iter().filter(|a| matches!(a, Answer::Move { .. })).count();
        assert_eq!((moves, all.len()), (1, 2), "{all:?}");
        let job = c.think(&Start::default(), &[], None);
        assert!(matches!(wait(&mut c)[..], [Answer::Move { job: j, .. }] if j == job));
    }

    #[test]
    fn stockfish_levels_and_hints_answer_and_wake_the_app() {
        use std::sync::atomic::{AtomicU32, Ordering};
        let Some(path) = program() else { return };
        let calls = Arc::new(AtomicU32::new(0));
        let count = calls.clone();
        let wake = Box::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let pace = Pace { minimum: Duration::ZERO, thinking: Duration::from_millis(50) };
        let mut c = Computer::new(LEVELS[6], &path, 3, pace, Some(wake));
        c.think(&Start::default(), &[], None);
        wait(&mut c);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(calls.load(Ordering::Relaxed), 1, "one call for one answer");

        let mate = Start::from_fen("7k/8/5K2/6Q1/8/8/8/8 w - - 0 1", false).unwrap();
        let mut h = Hints::new(path, None);
        h.ask(&mate, &[]);
        let Some(Answer::Move { mv, .. }) = wait(h.helper.as_mut().unwrap()).pop() else { panic!() };
        assert_eq!(mv.to(), "g7".parse().unwrap());
    }
}
