// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard. One table says which key does what, and both the keys and the window that explains them follow it.
use bevy_egui::egui::{
    self, Color32, Context, Event, Key, Modifiers, Response, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

use super::{Dialog, Screen, Shared, look::*};
use crate::{
    access,
    link::Meeting,
    table::Purpose,
    texts::{Texts, fill},
};

/// Everything that has a key of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Home,
    // The first screen
    GoOn,
    NextToMe,
    Nearby,
    FarAway,
    Computer,
    Clock,
    Games,
    OpenFile,
    NewStudy,
    Settings,
    Language,
    // The board
    Turn,
    View,
    First,
    Previous,
    Next,
    Last,
    Write,
    // A game
    TakeBack,
    Draw,
    Resign,
    Hint,
    Pause,
    Moves,
    Chat,
    Yes,
    No,
    Rematch,
    Look,
    // Looking at a game
    Play,
    Engine,
    Comment,
    Save,
    Frame,
    Mark,
    // Everywhere
    Music,
    Effects,
}

/// Where a key works. Also the headings in the window that explains them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Start,
    Play,
    Study,
    Editor,
    Board,
    Everywhere,
}

const PLACES: [Place; 6] = [Place::Start, Place::Play, Place::Study, Place::Editor, Place::Board, Place::Everywhere];

type Name = fn(&Texts) -> &'static str;

/// A key means one thing in each place. Digits count by their place on the keyboard, because a Czech keyboard has
/// letters there.
const TABLE: &[(Place, Key, Act, Name)] = &[
    (Place::Start, Key::C, Act::GoOn, |t| t.go_on),
    (Place::Start, Key::Num1, Act::NextToMe, |t| t.next_to_me),
    (Place::Start, Key::Num2, Act::Nearby, |t| t.nearby),
    (Place::Start, Key::Num3, Act::FarAway, |t| t.far_away),
    (Place::Start, Key::Num4, Act::Computer, |t| t.computer),
    (Place::Start, Key::K, Act::Clock, |t| t.key_clock),
    (Place::Start, Key::G, Act::Games, |t| t.my_games),
    (Place::Start, Key::O, Act::OpenFile, |t| t.open_file),
    (Place::Start, Key::E, Act::NewStudy, |t| t.new_study),
    (Place::Start, Key::S, Act::Settings, |t| t.settings),
    (Place::Start, Key::L, Act::Language, |t| t.set_language),
    (Place::Play, Key::T, Act::Write, |t| t.key_write),
    (Place::Play, Key::U, Act::TakeBack, |t| t.take_back),
    (Place::Play, Key::H, Act::Hint, |t| t.hint),
    (Place::Play, Key::P, Act::Pause, |t| t.pause),
    (Place::Play, Key::D, Act::Draw, |t| t.offer_draw),
    (Place::Play, Key::R, Act::Resign, |t| t.resign),
    (Place::Play, Key::Y, Act::Yes, |t| t.accept),
    (Place::Play, Key::N, Act::No, |t| t.decline),
    (Place::Play, Key::C, Act::Chat, |t| t.key_chat),
    (Place::Play, Key::L, Act::Moves, |t| t.key_moves),
    (Place::Play, Key::PageUp, Act::Previous, |t| t.key_previous),
    (Place::Play, Key::PageDown, Act::Next, |t| t.key_next),
    (Place::Play, Key::End, Act::Last, |t| t.back_to_game),
    (Place::Play, Key::G, Act::Rematch, |t| t.key_rematch),
    (Place::Play, Key::A, Act::Look, |t| t.key_look),
    (Place::Study, Key::Space, Act::Play, |t| t.key_play),
    (Place::Study, Key::PageUp, Act::Previous, |t| t.key_previous),
    (Place::Study, Key::PageDown, Act::Next, |t| t.key_next),
    (Place::Study, Key::Home, Act::First, |t| t.key_first),
    (Place::Study, Key::End, Act::Last, |t| t.key_last),
    (Place::Study, Key::T, Act::Write, |t| t.key_write),
    (Place::Study, Key::C, Act::Comment, |t| t.comment),
    (Place::Study, Key::A, Act::Engine, |t| t.engine),
    (Place::Study, Key::S, Act::Save, |t| t.save_own),
    (Place::Study, Key::B, Act::Frame, |t| t.key_frame),
    (Place::Study, Key::X, Act::Mark, |t| t.key_mark),
    (Place::Board, Key::F, Act::Turn, |t| t.turn_board),
    (Place::Board, Key::V, Act::View, |t| t.key_view),
    (Place::Everywhere, Key::M, Act::Home, |t| t.key_home),
    (Place::Everywhere, Key::J, Act::Music, |t| t.key_music),
    (Place::Everywhere, Key::I, Act::Effects, |t| t.key_effects),
];

/// The usual keys of the system for the same things. They also work with the letters switched off.
const WITH_COMMAND: &[(Key, Act)] = &[(Key::O, Act::OpenFile), (Key::Z, Act::TakeBack), (Key::S, Act::Save)];

/// Keys that belong to a place and not to a button.
const MORE: &[(Place, &[&str], Name)] = &[
    (Place::Play, &["⏴⏶⏷⏵"], |t| t.key_arrows),
    (Place::Play, &["Enter"], |t| t.key_enter),
    (Place::Play, &["Q R B N"], |t| t.key_promote),
    (Place::Study, &["⏴", "⏵"], |t| t.key_walk),
    (Place::Editor, &["K Q R B N P"], |t| t.key_tools),
    (Place::Editor, &["⏴⏶⏷⏵"], |t| t.key_arrows),
    (Place::Editor, &["Enter"], |t| t.key_put),
    (Place::Editor, &["Delete"], |t| t.key_remove),
    (Place::Board, &["Shift", "⏴⏶⏷⏵"], |t| t.key_look_around),
    (Place::Everywhere, &["Tab"], |t| t.key_tab),
    (Place::Everywhere, &["Enter"], |t| t.key_press),
    (Place::Everywhere, &["Esc"], |t| t.key_escape),
    (Place::Everywhere, &["?", "F1"], |t| t.keyboard),
];

/// Whether the key writes something. Such shortcuts can be switched off.
fn writes(key: Key) -> bool {
    key.name().chars().count() == 1
}

/// The key that was pressed, whatever the layout of the keyboard is.
fn same(wanted: Key, key: Key, physical: Option<Key>) -> bool {
    let digit = wanted.name().parse::<u8>().is_ok();
    key == wanted || (digit && physical == Some(wanted))
}

/// All presses since the last picture.
pub fn presses(ctx: &Context) -> Vec<(Key, Option<Key>, Modifiers)> {
    ctx.input(|i| {
        let press = |e: &Event| match e {
            Event::Key { key, physical_key, pressed: true, modifiers, .. } => Some((*key, *physical_key, *modifiers)),
            _ => None,
        };
        i.events.iter().filter_map(press).collect()
    })
}

/// The arrow keys as steps to the right and up, with or without shift.
pub fn arrows(ctx: &Context, shift: bool) -> (i32, i32) {
    presses(ctx).into_iter().filter(|p| p.2.shift == shift && !p.2.alt && !p.2.command).fold(
        (0, 0),
        |(x, y), p| match p.0 {
            Key::ArrowLeft => (x - 1, y),
            Key::ArrowRight => (x + 1, y),
            Key::ArrowUp => (x, y + 1),
            Key::ArrowDown => (x, y - 1),
            _ => (x, y),
        },
    )
}

fn places(s: &Shared) -> Vec<Place> {
    let mut all = match s.nav.screen {
        Screen::Home => vec![Place::Start],
        Screen::Game if s.table.purpose == Purpose::Study => vec![Place::Study, Place::Board],
        Screen::Game => vec![Place::Play, Place::Board],
        Screen::Editor => vec![Place::Editor, Place::Board],
        Screen::Library | Screen::Settings | Screen::Scenes | Screen::Invite => vec![],
    };
    all.push(Place::Everywhere);
    all
}

/// A window on top asks something, so only the answer counts.
fn asked(s: &Shared) -> bool {
    s.nav.dialog.is_some() || matches!(s.link.meeting, Meeting::Invited { .. } | Meeting::Calling(_) | Meeting::Joining)
}

/// Finds out which shortcuts were pressed. The screens ask for them with `hit` and `called`.
pub fn read(ctx: &Context, s: &mut Shared) {
    s.nav.pressed.clear();
    if s.table.promoting.is_some() && s.nav.screen == Screen::Game {
        return; // Letters choose the piece now.
    }
    let (letters, typing) = (s.settings.letter_keys, ctx.text_edit_focused());
    let places = places(s);
    for (key, physical, with) in presses(ctx) {
        let plain = !with.command && !with.ctrl && !with.alt;
        if key == Key::F1 || (key == Key::Questionmark && letters && !typing && !with.command) {
            match s.nav.dialog {
                Some(Dialog::Keys) => s.nav.dialog = None,
                None if !asked(s) => s.nav.dialog = Some(Dialog::Keys),
                _ => {}
            }
        } else if with.command {
            let found = WITH_COMMAND.iter().find(|c| c.0 == key).map(|c| c.1);
            // In a field, "undo" means the text.
            let found = found.filter(|&a| !asked(s) && !(typing && a == Act::TakeBack));
            let here = |a: &Act| TABLE.iter().any(|r| r.2 == *a && places.contains(&r.0));
            s.nav.pressed.extend(found.filter(here).map(|a| (a, with)));
        } else if typing || (writes(key) && !letters) {
        } else if asked(s) {
            let answer = [(Key::Y, Act::Yes), (Key::N, Act::No)].into_iter().find(|a| plain && a.0 == key);
            s.nav.pressed.extend(answer.map(|a| (a.1, with)));
        } else if key == Key::Escape {
            // Leaves a screen, unless the same press has just let go of something on it.
            let calm = !s.nav.focused && s.link.meeting == Meeting::None;
            if calm && matches!(s.nav.screen, Screen::Library | Screen::Settings | Screen::Invite) {
                s.nav.pressed.push((Act::Home, with));
            }
        } else if key == Key::Space && (!access::board_has_keys(ctx) || s.theatre.playing()) {
            // It presses the button that has the keyboard, or skips the scene.
        } else {
            let found = TABLE.iter().filter(|r| places.contains(&r.0) && same(r.1, key, physical));
            // Marks have colours, which Shift and Alt choose.
            let found = found.filter(|r| plain || (r.2 == Act::Mark && !with.command));
            s.nav.pressed.extend(found.map(|r| (r.2, with)));
        }
    }
}

/// Whether a letter can be used by the screen itself.
pub fn free(ctx: &Context, s: &Shared) -> bool {
    s.settings.letter_keys && !ctx.text_edit_focused() && !asked(s)
}

fn cap(key: Key, t: &Texts) -> String {
    match key {
        Key::Space => t.key_space.into(),
        Key::PageUp => "Page Up".into(),
        Key::PageDown => "Page Down".into(),
        _ => key.symbol_or_name().into(),
    }
}

fn with_command(act: Act) -> Option<String> {
    let sign = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
    WITH_COMMAND.iter().find(|c| c.1 == act).map(|c| format!("{sign}{}", c.0.name()))
}

impl Shared<'_> {
    /// Whether this button was clicked, or its key was pressed. The key appears when the pointer rests on the button.
    pub fn hit(&mut self, button: Response, act: Act) -> bool {
        let clicked = button.clicked() || (button.enabled() && self.called(act).is_some());
        let row = TABLE.iter().find(|r| r.2 == act && (self.settings.letter_keys || !writes(r.1)));
        if let Some(row) = row {
            let t = self.t();
            button.on_hover_text(small(fill(t.key_tip, &[&cap(row.1, t)])));
        }
        clicked
    }

    /// Whether the key of something was pressed that has no button. Returns the keys that were held with it.
    pub fn called(&mut self, act: Act) -> Option<Modifiers> {
        let i = self.nav.pressed.iter().position(|p| p.0 == act)?;
        Some(self.nav.pressed.swap_remove(i).1)
    }
}

/// Opens the window with all shortcuts. It is on every screen, always in the same corner.
pub fn button(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let wide = ui.ctx().content_rect().width() >= 1000.0;
    let words = ui.painter().layout_no_wrap(if wide { t.keys } else { "" }.to_owned(), plain(16.0), TEXT);
    let width = if wide { words.size().x + 70.0 } else { 52.0 };
    let (r, hit) = tile(ui, width, t.keyboard);
    let p = ui.painter();
    // A small keyboard.
    let at = egui::Rect::from_center_size(pos2(r.min.x + 26.0, r.center().y), vec2(26.0, 17.0));
    p.rect_stroke(at, 3.0, Stroke::new(1.6, GOLD), egui::StrokeKind::Inside);
    for (y, from, count) in [(4.6, 4.6, 5), (8.6, 6.6, 4)] {
        for i in 0..count {
            p.circle_filled(at.min + vec2(from + 4.2 * i as f32, y), 1.1, GOLD);
        }
    }
    p.hline(at.min.x + 8.0..=at.max.x - 8.0, at.max.y - 4.6, Stroke::new(1.8, GOLD));
    p.galley(pos2(at.max.x + 11.0, r.center().y - words.size().y / 2.0), words, TEXT);
    if hit.on_hover_text(small(fill(t.key_tip, &["?"]))).clicked() {
        s.nav.dialog = Some(Dialog::Keys);
    }
}

/// The lines of one place: keys, and what they do.
fn lines(place: Place, t: &'static Texts, letters: bool) -> Vec<(Vec<String>, &'static str)> {
    let more = MORE.iter().filter(|m| m.0 == place && (letters || !m.1.iter().any(|k| k.contains(' '))));
    let more = more.map(|m| {
        let keys = m.1.iter().filter(|k| letters || **k != "?");
        (keys.map(|k| (*k).to_owned()).collect(), m.2(t))
    });
    let table = TABLE.iter().filter(|r| r.0 == place).filter_map(|r| {
        let own = (letters || !writes(r.1)).then(|| cap(r.1, t));
        let keys: Vec<_> = own.into_iter().chain(with_command(r.2)).collect();
        (!keys.is_empty()).then(|| (keys, r.3(t)))
    });
    // The board comes first in a game, and the keys for everything last.
    if place == Place::Board { table.chain(more).collect() } else { more.chain(table).collect() }
}

fn heading(place: Place, t: &Texts) -> &'static str {
    match place {
        Place::Start => t.keys_start,
        Place::Play => t.keys_play,
        Place::Study => t.keys_study,
        Place::Editor => t.editor,
        Place::Board => t.set_board,
        Place::Everywhere => t.keys_everywhere,
    }
}

/// The window with all shortcuts. Those of the screen behind it come first.
pub fn window(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let letters = s.settings.letter_keys;
    row(
        ui,
        |ui| {
            ui.label(title(t.keyboard));
        },
        |ui| {
            if ui.button(t.close).clicked() {
                s.nav.dialog = None;
            }
        },
    );
    ui.label(small(t.keys_more));
    let here = places(s);
    let rest = PLACES.into_iter().filter(|p| !here.contains(p));
    let groups = here.iter().copied().chain(rest).map(|p| (heading(p, t), lines(p, t, letters)));
    let groups: Vec<_> = groups.filter(|g| !g.1.is_empty()).collect();
    if ui.available_width() < 640.0 {
        groups.iter().for_each(|g| group(ui, g.0, &g.1));
        return;
    }
    ui.columns(2, |c| {
        for (name, lines) in &groups {
            // Always into the shorter column, so that both are about equally long.
            let shorter = usize::from(c[0].min_rect().height() > c[1].min_rect().height());
            group(&mut c[shorter], name, lines);
        }
    });
}

fn group(ui: &mut Ui, name: &str, lines: &[(Vec<String>, &str)]) {
    ui.add_space(8.0);
    ui.label(strong(name).color(GOLD));
    ui.spacing_mut().item_spacing.y = 2.0;
    for (keys, what) in lines {
        let left = 148.0;
        let width = ui.available_width();
        let words = ui.painter().layout((*what).to_owned(), plain(15.0), TEXT, (width - left).max(80.0));
        let (r, hit) = ui.allocate_exact_size(vec2(width, words.size().y.max(24.0) + 6.0), Sense::hover());
        hit.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}: {what}", keys.join(", "))));
        let mut x = r.min.x;
        for key in keys {
            let word = ui.painter().layout_no_wrap(key.clone(), bold(13.0), TEXT);
            let size = vec2((word.size().x + 14.0).max(26.0), 24.0);
            let at = egui::Rect::from_min_size(pos2(x, r.center().y - 12.0), size);
            ui.painter().rect(at, 6.0, BG, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
            ui.painter().galley(at.center() - word.size() / 2.0, word, Color32::WHITE);
            x = at.max.x + 5.0;
        }
        let from = r.min.x + left;
        ui.painter().galley(pos2(from, r.center().y - words.size().y / 2.0), words, TEXT);
        debug_assert!(x <= from + 1.0, "the keys of \"{what}\" are too wide");
    }
    ui.spacing_mut().item_spacing.y = 10.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::Language;

    #[test]
    fn every_key_means_one_thing_in_each_place() {
        let together = |a: Place, b: Place| a == b || a == Place::Everywhere || b == Place::Everywhere;
        let board = |a: Place, b: Place| a == Place::Board && matches!(b, Place::Play | Place::Study | Place::Editor);
        for (i, a) in TABLE.iter().enumerate() {
            for b in &TABLE[i + 1..] {
                let meet = together(a.0, b.0) || board(a.0, b.0) || board(b.0, a.0);
                assert!(!meet || a.1 != b.1, "{:?} and {:?} have the same key", a.2, b.2);
            }
        }
        // The editor uses these letters for pieces.
        for key in [Key::K, Key::Q, Key::R, Key::B, Key::N, Key::P] {
            let taken = |p| matches!(p, Place::Editor | Place::Board | Place::Everywhere);
            assert!(TABLE.iter().all(|r| r.1 != key || !taken(r.0)), "{key:?}");
        }
    }

    #[test]
    fn everything_is_explained_in_every_language() {
        for t in Language::ALL.map(Language::texts) {
            for p in PLACES {
                assert!(!heading(p, t).is_empty());
                let all = lines(p, t, true);
                assert!(all.iter().all(|l| !l.0.is_empty() && !l.1.is_empty()), "{p:?}");
                // One key is not explained twice.
                let mut keys: Vec<_> = all.iter().map(|l| l.0.join("+")).collect();
                keys.sort();
                keys.dedup();
                assert_eq!(keys.len(), all.len(), "{p:?}");
            }
            // Without letters, the keys of the system stay.
            assert!(lines(Place::Study, t, false).iter().any(|l| l.1 == t.save_own));
            assert!(!lines(Place::Play, t, false).iter().any(|l| l.1 == t.resign));
        }
    }

    #[test]
    fn digits_work_on_a_czech_keyboard() {
        // There, the first key of the row writes a plus and the second one an "ě".
        assert!(same(Key::Num1, Key::Plus, Some(Key::Num1)));
        assert!(same(Key::Num2, Key::Num2, Some(Key::Num2)));
        assert!(!same(Key::Num1, Key::Plus, Some(Key::Equals)));
        // Y and Z have changed places there, and what counts is the letter on the key.
        assert!(same(Key::Y, Key::Y, Some(Key::Z)) && !same(Key::Y, Key::Z, Some(Key::Y)));
    }
}
