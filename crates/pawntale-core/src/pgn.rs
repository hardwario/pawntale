// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Portable Game Notation, which every chess program can read.
//!
//! Clock times use the common commands `[%clk]` (time left) and `[%emt]` (time for the move). The moment a move was
//! played has no common command, so we write our own, `[%at]`, which other programs skip.
use std::{fmt::Write, ops::ControlFlow, time::Duration};

use jiff::{Timestamp, tz::TimeZone};
use pgn_reader::{Nag, RawComment, RawTag, Reader, Skip, Visitor};
use shakmaty::{CastlingMode, Color, Outcome, Position, Square, san::SanPlus};

use crate::{
    Bonus, Ending, Game, NodeId, ROOT, Reason, Start, TimeControl, Timing, Tree,
    game::Info,
    tree::{Paint, Shape},
};

const DELAY: &str = "PawntaleDelay";
const ENDING: &str = "PawntaleEnding";

/// What goes into the file besides the moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub times: bool,
    pub notes: bool,
}

pub const EVERYTHING: Extent = Extent { times: true, notes: true };

/// Reasons that have a name in our files, so that a game comes back exactly as it was.
const REASONS: [(Reason, &str); 13] = [
    (Reason::Checkmate, "checkmate"),
    (Reason::Stalemate, "stalemate"),
    (Reason::TooFewPieces, "too few pieces"),
    (Reason::Fivefold, "fivefold repetition"),
    (Reason::SeventyFiveMoves, "75 moves"),
    (Reason::Threefold, "threefold repetition"),
    (Reason::FiftyMoves, "50 moves"),
    (Reason::Agreement, "agreement"),
    (Reason::Resignation, "resignation"),
    (Reason::Timeout, "time"),
    (Reason::TimeoutTooFewPieces, "time, too few pieces"),
    (Reason::Abandoned, "abandoned"),
    (Reason::Unknown, "unknown"),
];

pub fn write(game: &Game, extent: Extent) -> String {
    let mut out = String::new();
    let info = &game.info;
    let or = |text: &str, other: &str| if text.trim().is_empty() { other.to_owned() } else { text.to_owned() };
    let date = match info.started {
        Some(t) if info.date.is_empty() => t.to_zoned_datetime(TimeZone::system()).strftime("%Y.%m.%d").to_string(),
        _ => or(&info.date, "????.??.??"),
    };
    let ending = game.ending();
    let result = ending.map_or("*", Ending::result);
    let mut tag = |name: &str, value: &str| {
        let value: String = value.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let _ = writeln!(out, "[{name} \"{}\"]", value.replace('\\', "\\\\").replace('"', "\\\""));
    };
    tag("Event", &or(&info.event, "?"));
    tag("Site", &or(&info.site, "?"));
    tag("Date", &date);
    tag("Round", &or(&info.round, "?"));
    tag("White", &or(&info.white, "?"));
    tag("Black", &or(&info.black, "?"));
    tag("Result", result);
    let known = |name: &str| info.more.iter().any(|(n, _)| n == name);
    if let (Some(t), false) = (info.started, known("UTCDate")) {
        let t = t.to_zoned_datetime(TimeZone::UTC);
        tag("UTCDate", &t.strftime("%Y.%m.%d").to_string());
        tag("UTCTime", &t.strftime("%H:%M:%S").to_string());
    }
    if let Some(c) = game.control {
        let base = c.base.as_secs();
        match c.bonus {
            Bonus::Increment(d) => tag("TimeControl", &format!("{base}+{}", d.as_secs())),
            Bonus::None => tag("TimeControl", &base.to_string()),
            Bonus::Delay(d) => {
                tag("TimeControl", &base.to_string());
                tag(DELAY, &d.as_secs().to_string());
            }
        }
    } else if !known("TimeControl") {
        tag("TimeControl", "-");
    }
    let start = game.tree.start();
    if start.mode == CastlingMode::Chess960 {
        tag("Variant", "Chess960");
    }
    if !start.is_standard() {
        tag("SetUp", "1");
        tag("FEN", &start.fen());
    }
    if let Some(e) = ending {
        tag(
            "Termination",
            match e.reason {
                Reason::Timeout | Reason::TimeoutTooFewPieces => "time forfeit",
                Reason::Abandoned => "abandoned",
                _ => "normal",
            },
        );
        if let Some((_, name)) = REASONS.iter().find(|(r, _)| *r == e.reason && *r != Reason::Unknown) {
            tag(ENDING, name);
        }
    }
    for (name, value) in &info.more {
        tag(name, value);
    }
    out.push('\n');

    let mut text = Text { out, column: 0 };
    let root = game.tree.node(ROOT);
    if extent.notes {
        text.comment(&notes(&root.comment, &root.shapes));
    }
    branch(&game.tree, ROOT, &mut text, extent, true);
    text.word(result);
    text.out.push_str("\n\n");
    text.out
}

struct Text {
    out: String,
    column: usize,
}

impl Text {
    /// Adds a word and starts a new line before it gets too long. The standard asks for less than 80 characters.
    fn word(&mut self, word: &str) {
        let size = word.chars().count();
        if self.column > 0 {
            if self.column + 1 + size > 79 {
                self.out.push('\n');
                self.column = 0;
            } else {
                self.out.push(' ');
                self.column += 1;
            }
        }
        self.out.push_str(word);
        self.column += size;
    }

    /// Adds a text, but never starts a new line inside a command like `[%clk 0:05:00]`.
    fn words(&mut self, text: &str) {
        let (mut inside, mut last) = (false, ' ');
        let words = text.split(|c: char| {
            inside = (inside || (last == '[' && c == '%')) && c != ']';
            last = c;
            c.is_whitespace() && !inside
        });
        words.filter(|w| !w.is_empty()).for_each(|w| self.word(w));
    }

    fn comment(&mut self, text: &str) {
        if !text.is_empty() {
            self.words(&format!("{{{text}}}"));
        }
    }
}

fn notes(comment: &str, shapes: &[Shape]) -> String {
    let letter = |p: Paint| match p {
        Paint::Green => 'G',
        Paint::Red => 'R',
        Paint::Yellow => 'Y',
        Paint::Blue => 'B',
    };
    let list = |arrows: bool| {
        let all: Vec<String> = shapes
            .iter()
            .filter(|s| (s.from != s.to) == arrows)
            .map(|s| {
                if arrows {
                    format!("{}{}{}", letter(s.paint), s.from, s.to)
                } else {
                    format!("{}{}", letter(s.paint), s.to)
                }
            })
            .collect();
        all.join(",")
    };
    let (squares, arrows) = (list(false), list(true));
    let mut parts = vec![];
    if !squares.is_empty() {
        parts.push(format!("[%csl {squares}]"));
    }
    if !arrows.is_empty() {
        parts.push(format!("[%cal {arrows}]"));
    }
    if !comment.trim().is_empty() {
        // A closing brace would end the comment, and there is no way to write one.
        parts.push(comment.trim().replace('{', "(").replace('}', ")"));
    }
    parts.join(" ")
}

fn seconds(d: Duration) -> String {
    let tenths = (d.as_millis() + 50) / 100;
    let (s, t) = (tenths / 10, tenths % 10);
    let whole = format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    if t == 0 { whole } else { format!("{whole}.{t}") }
}

fn branch(tree: &Tree, from: NodeId, text: &mut Text, extent: Extent, mut number: bool) {
    let mut at = from;
    loop {
        let children = &tree.node(at).children;
        let Some(&main) = children.first() else { return };
        one(tree, main, text, extent, number);
        number = !tree.node(main).comment.is_empty() && extent.notes || extent.times;
        if extent.notes {
            for &other in &children[1..] {
                let mut inner = Text { out: String::new(), column: 0 };
                one(tree, other, &mut inner, extent, true);
                branch(tree, other, &mut inner, extent, extent.times);
                text.words(&format!("({})", inner.out));
                number = true;
            }
        }
        at = main;
    }
}

fn one(tree: &Tree, id: NodeId, text: &mut Text, extent: Extent, number: bool) {
    let node = tree.node(id);
    let Some(step) = &node.step else { return };
    let before = tree.position(node.parent.unwrap_or(ROOT));
    if step.side == Color::White {
        text.word(&format!("{}.", before.fullmoves()));
    } else if number {
        text.word(&format!("{}...", before.fullmoves()));
    }
    text.word(&step.san);
    let mut parts = vec![];
    if extent.times {
        let t = step.timing;
        if let Some(left) = t.left {
            parts.push(format!("[%clk {}]", seconds(left)));
        }
        if let Some(thought) = t.thought {
            parts.push(format!("[%emt {}]", seconds(thought)));
        }
        if let Some(at) = t.at {
            parts.push(format!("[%at {at:.3}]"));
        }
    }
    if extent.notes {
        for g in &node.glyphs {
            text.word(&format!("${g}"));
        }
        parts.push(notes(&node.comment, &node.shapes));
    }
    parts.retain(|p| !p.is_empty());
    text.comment(&parts.join(" "));
}

/// A game from a file. If something in it cannot be understood, the part before it is still there.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub game: Game,
    /// The first move that is not possible, such as `23. Nf3`.
    pub problem: Option<String>,
}

/// Reads all games of a file.
pub fn read(text: &str) -> Vec<Parsed> {
    let mut reader = Reader::build(text.as_bytes())
        .set_supported_comment_length(64 * 1024)
        .set_supported_tag_line_length(4096)
        .finish();
    reader.read_games(&mut Builder).map_while(Result::ok).collect()
}

/// The usual sign for a numbered mark, if there is one.
pub fn glyph(number: u8) -> Option<&'static str> {
    Some(match number {
        1 => "!",
        2 => "?",
        3 => "!!",
        4 => "??",
        5 => "!?",
        6 => "?!",
        10 => "=",
        16 => "±",
        18 => "+-",
        19 => "-+",
        _ => return None,
    })
}

/// Older files are not in UTF-8 but in Latin-1, which the PGN standard asks for.
pub fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

struct Builder;

struct Draft {
    game: Game,
    at: NodeId,
    /// Where to go on after the end of each open variation, and whether the moves there were readable.
    open: Vec<(NodeId, bool)>,
    /// After a move that is not possible, the rest of the line cannot be understood.
    lost: bool,
    problem: Option<String>,
    /// A comment in front of the first move of a variation.
    early: Option<String>,
    fresh: bool,
    outcome: Option<Ending>,
}

impl Visitor for Builder {
    type Tags = Vec<(String, String)>;
    type Movetext = Draft;
    type Output = Parsed;

    fn begin_tags(&mut self) -> ControlFlow<Parsed, Self::Tags> {
        ControlFlow::Continue(vec![])
    }

    fn tag(&mut self, tags: &mut Self::Tags, name: &[u8], value: RawTag<'_>) -> ControlFlow<Parsed> {
        tags.push((String::from_utf8_lossy(name).into_owned(), value.decode_utf8_lossy().into_owned()));
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Self::Tags) -> ControlFlow<Parsed, Draft> {
        ControlFlow::Continue(draft(tags))
    }

    fn san(&mut self, d: &mut Draft, san: SanPlus) -> ControlFlow<Parsed> {
        if d.lost {
            return ControlFlow::Continue(());
        }
        let position = d.game.tree.position(d.at).clone();
        let added = san.san.to_move(&position).ok().and_then(|m| d.game.tree.add(d.at, m, Timing::default()).ok());
        match added {
            Some(id) => {
                d.at = id;
                d.fresh = false;
                if let Some(early) = d.early.take() {
                    add_comment(d.game.tree.node_mut(id), &early);
                }
            }
            None => {
                let dots = if position.turn().is_white() { "." } else { "..." };
                d.problem.get_or_insert(format!("{}{dots} {san}", position.fullmoves()));
                d.lost = true;
            }
        }
        ControlFlow::Continue(())
    }

    fn nag(&mut self, d: &mut Draft, nag: Nag) -> ControlFlow<Parsed> {
        if !d.lost && d.at != ROOT && !d.fresh {
            let glyphs = &mut d.game.tree.node_mut(d.at).glyphs;
            if !glyphs.contains(&nag.0) {
                glyphs.push(nag.0);
            }
        }
        ControlFlow::Continue(())
    }

    fn comment(&mut self, d: &mut Draft, comment: RawComment<'_>) -> ControlFlow<Parsed> {
        let text = String::from_utf8_lossy(comment.as_bytes());
        if d.lost {
        } else if d.fresh {
            d.early = Some(text.into_owned());
        } else {
            add_comment(d.game.tree.node_mut(d.at), &text);
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, d: &mut Draft) -> ControlFlow<Parsed, Skip> {
        // After an unreadable move we do not know which position a variation belongs to.
        let Some(parent) = d.game.tree.node(d.at).parent.filter(|_| !d.lost) else {
            return ControlFlow::Continue(Skip(true));
        };
        d.open.push((d.at, d.lost));
        (d.at, d.fresh) = (parent, true);
        ControlFlow::Continue(Skip(false))
    }

    fn end_variation(&mut self, d: &mut Draft) -> ControlFlow<Parsed> {
        if let Some((at, lost)) = d.open.pop() {
            (d.at, d.lost, d.fresh, d.early) = (at, lost, false, None);
        }
        ControlFlow::Continue(())
    }

    fn outcome(&mut self, d: &mut Draft, outcome: Outcome) -> ControlFlow<Parsed> {
        d.outcome = outcome.known().map(|o| Ending { winner: o.winner(), reason: Reason::Unknown });
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, d: Draft) -> Parsed {
        let mut info = d.game.info;
        let mut take = |name: &str| {
            let i = info.more.iter().position(|(n, _)| n == name)?;
            Some(info.more.remove(i).1)
        };
        let result = take("Result").and_then(|r| r.parse::<Outcome>().ok()).and_then(Outcome::known);
        let named = take(ENDING).and_then(|n| REASONS.iter().find(|(_, name)| *name == n)).map(|(r, _)| *r);
        let termination = take("Termination");
        let ending = d.outcome.or(result.map(|o| Ending { winner: o.winner(), reason: Reason::Unknown })).map(|e| {
            let reason = named.unwrap_or(match termination.as_deref() {
                Some("time forfeit" | "Time forfeit") => Reason::Timeout,
                Some("abandoned" | "Abandoned") => Reason::Abandoned,
                _ => Reason::Unknown,
            });
            Ending { reason, ..e }
        });
        let ending = if d.problem.is_some() { None } else { ending };
        Parsed { game: Game::from_parts(d.game.tree, info, d.game.control, ending), problem: d.problem }
    }
}

fn draft(mut tags: Vec<(String, String)>) -> Draft {
    let mut take = |name: &str| {
        let i = tags.iter().position(|(n, _)| n.eq_ignore_ascii_case(name))?;
        Some(tags.remove(i).1).filter(|v| v != "?" && !v.is_empty())
    };
    let mut problem = None;
    let chess960 = take("Variant").is_some_and(|v| v.contains("960") || v.to_lowercase().contains("fischer"));
    take("SetUp");
    let start = match take("FEN") {
        Some(fen) => Start::from_fen(&fen, chess960).unwrap_or_else(|_| {
            problem = Some(fen);
            Start::default()
        }),
        None => Start::default(),
    };
    let (utc_date, utc_time) = (take("UTCDate"), take("UTCTime"));
    let started =
        utc_date.zip(utc_time).and_then(|(d, t)| format!("{}T{t}Z", d.replace('.', "-")).parse::<Timestamp>().ok());
    let mut info = Info {
        event: take("Event").unwrap_or_default(),
        site: take("Site").unwrap_or_default(),
        date: take("Date").unwrap_or_default(),
        round: take("Round").unwrap_or_default(),
        white: take("White").unwrap_or_default(),
        black: take("Black").unwrap_or_default(),
        started,
        more: vec![],
    };
    let delay = take(DELAY).and_then(|d| d.parse().ok()).map(Duration::from_secs);
    let mut control = None;
    if let Some(text) = take("TimeControl") {
        let (base, add) = text.split_once('+').unwrap_or((&text, "0"));
        match (base.parse::<u32>(), add.parse::<u32>()) {
            (Ok(base), Ok(add)) => {
                let bonus = match (delay, add) {
                    (Some(d), _) => Bonus::Delay(d),
                    (None, 0) => Bonus::None,
                    (None, s) => Bonus::Increment(Duration::from_secs(s.into())),
                };
                control = Some(TimeControl { base: Duration::from_secs(base.into()), bonus });
            }
            _ if text != "-" => info.more.push(("TimeControl".into(), text)),
            _ => {}
        }
    }
    info.more.append(&mut tags);
    let lost = problem.is_some();
    let game = Game::from_parts(Tree::new(start), info, control, None);
    Draft { game, at: ROOT, open: vec![], lost, problem, early: None, fresh: false, outcome: None }
}

fn duration(text: &str) -> Option<Duration> {
    let total = text.split(':').try_fold(0.0, |sum, part| part.parse::<f64>().ok().map(|x| sum * 60.0 + x))?;
    Duration::try_from_secs_f64(total).ok()
}

/// Splits a comment into the commands that we know and the text for people.
fn add_comment(node: &mut crate::tree::Node, text: &str) {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut rest = text.as_str();
    let mut words = String::new();
    while let Some(i) = rest.find("[%") {
        let Some(end) = rest[i..].find(']') else { break };
        let (name, value) = rest[i + 2..i + end].split_once(' ').unwrap_or((&rest[i + 2..i + end], ""));
        let value = value.trim();
        let mut known = true;
        match (name, node.step.as_mut()) {
            ("clk", Some(s)) => s.timing.left = duration(value),
            ("emt", Some(s)) => s.timing.thought = duration(value),
            ("at", Some(s)) => s.timing.at = value.parse().ok(),
            ("csl" | "cal", _) => node.shapes.extend(value.split(',').filter_map(shape)),
            ("clk" | "emt" | "at", None) => {}
            _ => known = false,
        }
        words.push_str(if known { &rest[..i] } else { &rest[..i + end + 1] });
        rest = &rest[i + end + 1..];
    }
    words.push_str(rest);
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if !words.is_empty() {
        if !node.comment.is_empty() {
            node.comment.push(' ');
        }
        node.comment.push_str(&words);
    }
}

fn shape(text: &str) -> Option<Shape> {
    let text = text.trim();
    let paint = match text.get(..1)? {
        "G" => Paint::Green,
        "R" => Paint::Red,
        "Y" => Paint::Yellow,
        "B" => Paint::Blue,
        _ => return None,
    };
    let from: Square = text.get(1..3)?.parse().ok()?;
    let to = if text.len() > 3 { text.get(3..5)?.parse().ok()? } else { from };
    Some(Shape { paint, from, to })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: &Game, b: &Game) {
        assert_eq!(a.info, b.info);
        assert_eq!((a.control, a.ending()), (b.control, b.ending()));
        fn node(a: &Tree, i: NodeId, b: &Tree, j: NodeId) {
            let (x, y) = (a.node(i), b.node(j));
            assert_eq!(x.step.as_ref().map(|s| (&s.san, s.timing)), y.step.as_ref().map(|s| (&s.san, s.timing)));
            assert_eq!(
                (&x.comment, &x.glyphs, &x.shapes, x.children.len()),
                (&y.comment, &y.glyphs, &y.shapes, y.children.len())
            );
            for (&i, &j) in x.children.iter().zip(&y.children) {
                node(a, i, b, j);
            }
        }
        node(&a.tree, ROOT, &b.tree, ROOT);
    }

    const RICH: &str = r#"[Event "Club \"A\" evening"]
[Site "Brno"]
[Date "2026.12.24"]
[Round "3"]
[White "Ema Nováková"]
[Black "Jonas"]
[Result "1-0"]
[TimeControl "600+5"]
[WhiteElo "1523"]

{A short game.} 1. e4 {[%clk 0:09:58.4] [%emt 0:00:01.6] the best move} e5 2. Qh5 $6 {[%csl Rf7][%cal Gh5f7,Bf1c4]
Early queen} (2. Nf3 Nc6 (2... d6 {Philidor} 3. d4) 3. Bb5 $1) ( {A comment in front} 2. f4) 2... Nc6 3. Bc4 Nf6 $4 4. Qxf7# 1-0
"#;

    #[test]
    fn everything_survives_writing_and_reading() {
        let first = read(RICH);
        assert_eq!((first.len(), &first[0].problem), (1, &None));
        let g = &first[0].game;
        assert_eq!(g.info.event, "Club \"A\" evening");
        assert_eq!(g.info.more, [("WhiteElo".to_owned(), "1523".to_owned())]);
        assert_eq!(g.control, Some(TimeControl::with_increment(10, 5)));
        assert_eq!(g.ending(), Some(Ending { winner: Some(Color::White), reason: Reason::Checkmate }));
        assert_eq!(g.tree.node(ROOT).comment, "A short game.");
        let line = g.tree.main_line();
        let e4 = g.tree.node(line[0]);
        assert_eq!(e4.comment, "the best move");
        assert_eq!(e4.step.as_ref().unwrap().timing.left, Some(Duration::from_millis(598_400)));
        let qh5 = g.tree.node(line[2]);
        assert_eq!((qh5.comment.as_str(), &qh5.glyphs[..], qh5.shapes.len()), ("Early queen", &[6u8][..], 3));
        let after_e5 = g.tree.node(line[1]);
        assert_eq!(after_e5.children.len(), 3);
        assert_eq!(g.tree.node(after_e5.children[2]).comment, "A comment in front");

        let text = write(g, EVERYTHING);
        assert!(text.lines().all(|l| l.starts_with('[') || l.chars().count() < 80), "{text}");
        assert!(text.lines().all(|l| l.matches('[').count() == l.matches(']').count()), "{text}");
        let again = read(&text);
        assert_eq!(again[0].problem, None);
        same(g, &again[0].game);
        assert_eq!(write(&again[0].game, EVERYTHING), text, "writing twice gives the same text");
    }

    #[test]
    fn our_own_game_comes_back_exactly() {
        for (control, end) in [
            (None, Ending { winner: None, reason: Reason::Agreement }),
            (Some(TimeControl::with_delay(5, 3)), Ending { winner: Some(Color::Black), reason: Reason::Resignation }),
            (Some(TimeControl::minutes(3)), Ending { winner: Some(Color::Black), reason: Reason::Timeout }),
        ] {
            let info = Info {
                white: "Žofie".into(),
                black: "Děda \\ \"Karel\"".into(),
                started: Some("2026-12-24T17:42:10Z".parse().unwrap()),
                ..Info::default()
            };
            let mut g = Game::new(Start::chess960(17), control, info);
            for i in 0..30u64 {
                let moves = g.position().legal_moves();
                let mv = moves[(i as usize * 7) % moves.len()];
                let at = Timestamp::from_millisecond(1_798_000_000_123 + i as i64 * 1000).unwrap();
                let left = control.map(|c| c.base - Duration::from_millis(1300 * i));
                g.play(mv, Timing { at: Some(at), thought: Some(Duration::from_millis(700)), left }).unwrap();
            }
            g.end(end);
            let back = &read(&write(&g, EVERYTHING))[0];
            assert_eq!(back.problem, None);
            assert_eq!(back.game.tree.mode, CastlingMode::Chess960);
            // The date in the file is written for people, so it is not empty any more.
            let mut expected = g.clone();
            expected.info.date = back.game.info.date.clone();
            same(&expected, &back.game);
        }
    }

    #[test]
    fn without_times_and_notes_only_the_moves_are_written() {
        let g = &read(RICH)[0].game;
        let text = write(g, Extent { times: false, notes: false });
        assert!(text.ends_with("\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0\n\n"), "{text}");
    }

    #[test]
    fn broken_files_keep_the_readable_part() {
        let g = read("1. e4 e5 2. Ke3 Nf6 3. d4 *\n\n[White \"B\"]\n\n1. d4 (1. e4 Zz9 (1. c4)) d5 1/2-1/2\n");
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].game.len(), g[0].problem.as_deref()), (2, Some("2. Ke3")));
        assert_eq!((g[1].game.len(), g[1].game.ending().map(|e| e.result())), (2, Some("1/2-1/2")));
        assert_eq!(read("").len(), 0);
        let bad = read("[FEN \"rubbish\"]\n\n1. e4 *");
        assert_eq!((bad[0].game.len(), bad[0].problem.as_deref()), (0, Some("rubbish")));
        read("(((((( ) 1. {{{ $$$ ((( [[[");
    }

    #[test]
    fn black_to_move_first_and_old_encoding() {
        let g = &read("[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/4p3/K7 b - - 0 40\"]\n\n40... e1=Q+ 41. Kb2 *")[0].game;
        assert_eq!(g.len(), 2);
        assert!(write(g, EVERYTHING).contains("40... e1=Q+ 41. Kb2 *"));
        assert_eq!(decode(b"[White \"Tart\xE9n\"]"), "[White \"Tartén\"]");
        assert_eq!(decode("\u{feff}[White \"Šárka\"]".as_bytes()), "[White \"Šárka\"]");
    }
}
