// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small windows on top of a screen: options for a new game, questions, and details.
use std::time::Duration;

use bevy_egui::egui::{self, Id, Slider, Ui};
use pawntale_core::{Bonus, Start, TimeControl};

use super::{
    Dialog, Screen, Shared,
    keys::{self, Act},
    look::*,
    sound,
};
use crate::{
    settings::{Captures, Friend, Side},
    texts::fill,
};

pub fn draw(ctx: &egui::Context, s: &mut Shared, _icons: &Icons) {
    let new = s.nav.shown != s.nav.dialog;
    s.nav.shown = s.nav.dialog.clone();
    let Some(which) = s.nav.dialog.clone() else { return };
    let width = match which {
        Dialog::Options | Dialog::Computer(_) | Dialog::Pick | Dialog::Details | Dialog::Terms => 560.0,
        Dialog::Keys => 960.0,
        _ => 440.0,
    };
    let main = Id::new(PRIMARY);
    ctx.data_mut(|d| d.remove::<Id>(main));
    let stays = dialog(ctx, width, |ui| match &which {
        Dialog::Keys => keys::window(ui, s),
        Dialog::Sound => sound::window(ui, s),
        Dialog::Options => options(ui, s),
        Dialog::Computer(here) => computer(ui, s, *here),
        Dialog::Resign => resign(ui, s),
        Dialog::Leave(to) => leave(ui, s, *to),
        Dialog::Pick => pick(ui, s),
        Dialog::Delete(path) => delete(ui, s, path),
        Dialog::Details => details(ui, s),
        Dialog::PlayFrom => play_from(ui, s),
        Dialog::Terms => super::invite::terms_dialog(ui, s),
        Dialog::Block => block(ui, s),
        Dialog::Cinema => cinema(ui, s),
    });
    // Opened with the keyboard: the main button is ready for Enter.
    if new
        && !keys::presses(ctx).is_empty()
        && let Some(button) = ctx.data(|d| d.get_temp(main))
    {
        ctx.memory_mut(|m| m.request_focus(button));
    }
    if !stays && s.nav.dialog.as_ref() == Some(&which) {
        s.nav.dialog = None;
    }
}

fn presets() -> [Option<TimeControl>; 7] {
    [
        None,
        Some(TimeControl::minutes(3)),
        Some(TimeControl::with_increment(3, 2)),
        Some(TimeControl::minutes(5)),
        Some(TimeControl::minutes(10)),
        Some(TimeControl::with_increment(15, 10)),
        Some(TimeControl::minutes(30)),
    ]
}

/// The choice of a time limit. Used for every kind of game.
pub fn time_choice(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(strong(t.time));
    let all = presets();
    let now = s.settings.control;
    let id = ui.id().with("own time");
    let own = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(!all.contains(&now));
    let mut shown: Vec<(String, bool)> = all.iter().map(|&c| (t.control(c), !own && c == now)).collect();
    shown.push((t.own_time.to_owned(), own));
    if let Some(i) = chips(ui, &shown) {
        ui.data_mut(|d| d.insert_temp(id, i == all.len()));
        if let Some(c) = all.get(i) {
            s.settings.control = *c;
        } else if now.is_none() {
            s.settings.control = Some(TimeControl::minutes(10));
        }
    }
    let Some(mut c) = s.settings.control.filter(|_| own) else { return };
    ui.spacing_mut().slider_width = (ui.available_width() - 130.0).max(120.0);
    let mut minutes = c.base.as_secs() as f64 / 60.0;
    ui.label(small(t.minutes_each));
    // Half-minutes exist only for very fast games.
    let slider = Slider::new(&mut minutes, 0.5..=180.0).logarithmic(true).step_by(0.5).min_decimals(0).max_decimals(1);
    if ui.add(slider).changed() {
        minutes = if minutes >= 5.0 { minutes.round() } else { minutes };
        c.base = Duration::from_secs((minutes * 60.0) as u64);
    }
    ui.label(small(t.extra_time));
    let (kind, mut extra) = match c.bonus {
        Bonus::None => (0, 5),
        Bonus::Increment(d) => (1, d.as_secs()),
        Bonus::Delay(d) => (2, d.as_secs()),
    };
    let kinds = [t.bonus_none, t.bonus_increment, t.bonus_delay];
    let shown: Vec<_> = kinds.iter().enumerate().map(|(i, k)| ((*k).to_owned(), i == kind)).collect();
    let kind = chips(ui, &shown).unwrap_or(kind);
    if kind > 0 {
        ui.label(small(t.seconds));
        ui.add(Slider::new(&mut extra, 1..=60));
    }
    let extra = Duration::from_secs(extra);
    c.bonus = [Bonus::None, Bonus::Increment(extra), Bonus::Delay(extra)][kind];
    s.settings.control = Some(c);
}

pub fn position_choice(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(strong(t.start_position));
    let shuffled = s.settings.chess960;
    if let Some(i) = choice(ui, &[(t.usual, !shuffled), (t.chess960, shuffled)]) {
        s.settings.chess960 = i == 1;
    }
    if shuffled {
        ui.label(small(t.chess960_more));
    }
}

fn options(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(title(t.game_options));
    ui.label(strong(t.names));
    let width = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        let half = ((width - 120.0) / 2.0).max(140.0);
        field(ui, &mut s.settings.name, t.white, half);
        field(ui, &mut s.settings.guest, t.black, half);
        if ui.button(t.swap).clicked() {
            let s = &mut *s.settings;
            std::mem::swap(&mut s.name, &mut s.guest);
        }
    });
    time_choice(ui, s);
    position_choice(ui, s);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if primary(ui, t.start_game).clicked() {
            let start = s.chosen_start();
            s.start_local(start);
        }
        if ui.button(t.done).clicked() {
            s.nav.dialog = None;
        }
    });
}

fn colour_choice(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(strong(t.your_colour));
    let all = [(Side::White, t.white), (Side::Random, t.random), (Side::Black, t.black)];
    if let Some(i) = choice(ui, &all.map(|(c, name)| (name, s.settings.side == c))) {
        s.settings.side = all[i].0;
    }
}

fn computer(ui: &mut Ui, s: &mut Shared, here: bool) {
    let t = s.t();
    ui.label(title(t.computer));
    let level = &mut s.settings.level;
    *level = (*level).clamp(1, 10);
    ui.horizontal(|ui| {
        ui.label(strong(format!("{} {level}", t.level)));
        ui.label(strong(t.level_name(*level)).color(GOLD));
    });
    ui.spacing_mut().slider_width = ui.available_width() - 4.0;
    ui.add(Slider::new(level, 1..=10).show_value(false));
    ui.label(small(match level {
        1..=5 => t.level_own,
        10 => t.level_stockfish,
        _ => t.level_stockfish_limited,
    }));
    colour_choice(ui, s);
    egui::CollapsingHeader::new(strong(format!("{}  {}", t.clock_label, t.control(s.settings.control))))
        .id_salt("clock")
        .show(ui, |ui| {
            time_choice(ui, s);
            if !here {
                position_choice(ui, s);
            }
        });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if primary(ui, t.start_game).clicked() {
            let start = if here { on_board(s) } else { s.chosen_start() };
            s.start_computer(start);
        }
        if ui.button(t.cancel).clicked() {
            s.nav.dialog = None;
        }
    });
}

fn on_board(s: &Shared) -> Start {
    Start { position: s.table.position().clone(), mode: s.table.tree().mode }
}

/// A question with two answers. Returns true for yes.
fn question(ui: &mut Ui, s: &mut Shared, what: &str, more: &str, yes: &str, no: &str) -> bool {
    ui.label(title(what));
    if !more.is_empty() {
        ui.label(text(more));
    }
    ui.add_space(6.0);
    let mut sure = false;
    ui.horizontal_wrapped(|ui| {
        if s.hit(primary(ui, yes), Act::Yes) {
            sure = true;
            s.nav.dialog = None;
        }
        if s.hit(ui.button(no), Act::No) {
            s.nav.dialog = None;
        }
    });
    sure
}

fn resign(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    if question(ui, s, t.resign_sure, "", t.resign, t.cancel) {
        s.table.resign();
    }
}

/// The warning before the cinema. Its main button is the one that changes nothing, so that nobody gets there by accident.
fn cinema(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(title(t.cinema_title));
    ui.label(strong(t.cinema_warning).color(GOLD));
    ui.label(text(t.cinema_more));
    ui.label(small(t.cinema_light));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if s.hit(ui.button(t.cinema_on), Act::Yes) {
            s.settings.captures = s.settings.allowed(Captures::Cinema);
            s.nav.dialog = None;
        }
        if s.hit(primary(ui, t.cancel), Act::No) {
            s.nav.dialog = None;
        }
    });
}

fn leave(ui: &mut Ui, s: &mut Shared, to: Screen) {
    let t = s.t();
    let more = if s.table.far() { t.leave_loses } else { t.leave_saved };
    if question(ui, s, t.leave_sure, more, t.leave, t.stay) {
        s.table.resign();
        s.table.wishes.clear();
        s.link.leave();
        s.go(to);
    }
}

fn block(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let Some(them) = s.link.opponent().cloned() else {
        s.nav.dialog = None;
        return;
    };
    if question(ui, s, t.block, &fill(t.block_sure, &[&them.name]), t.block, t.cancel) {
        let friend = Friend { id: them.peer.to_string(), name: them.name };
        s.settings.friends.retain(|f| f.id != friend.id);
        s.settings.blocked.push(friend);
    }
}

fn delete(ui: &mut Ui, s: &mut Shared, path: &std::path::Path) {
    let t = s.t();
    if question(ui, s, t.delete_sure, t.delete_more, t.delete, t.cancel) {
        // The game on the table must not write its file again.
        if s.table.file.as_deref() == Some(path) {
            s.table.file = None;
            s.table.unsaved = false;
        }
        let waker = s.waker.clone();
        s.files.delete(path, &waker);
    }
}

/// A PGN file can hold many games.
fn pick(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(title(t.choose_game));
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(420.0).show_rows(ui, 44.0, s.nav.choice.len(), |ui, rows| {
        for i in rows {
            let g = &s.nav.choice[i].game;
            let or = |n: &str| if n.is_empty() { "?".to_owned() } else { n.to_owned() };
            let label = format!(
                "{}. {} – {}  {}",
                i + 1,
                or(&g.info.white),
                or(&g.info.black),
                g.ending().map_or("*", |e| e.result())
            );
            let b = egui::Button::new(text(label)).truncate().min_size(egui::vec2(ui.available_width(), 40.0));
            if ui.add(b).clicked() {
                chosen = Some(i);
            }
        }
        follow_focus(ui);
    });
    if let Some(i) = chosen {
        let mut all = std::mem::take(&mut s.nav.choice);
        s.open(all.swap_remove(i), None);
    } else if ui.button(t.cancel).clicked() {
        s.nav.dialog = None;
    }
}

fn details(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(title(t.game_details));
    let width = ui.available_width();
    let info = &mut s.table.game.info;
    let mut changed = false;
    for (name, value) in [
        (t.white, &mut info.white),
        (t.black, &mut info.black),
        (t.event, &mut info.event),
        (t.place, &mut info.site),
        (t.round, &mut info.round),
        (t.date, &mut info.date),
    ] {
        ui.label(small(name));
        changed |= field(ui, value, name, width).changed();
    }
    s.table.unsaved |= changed;
    if primary(ui, t.done).clicked() {
        s.nav.dialog = None;
    }
}

/// Going on from the position on the board, as a new game.
fn play_from(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.label(title(t.who_plays));
    if card(ui, t.next_to_me, t.next_to_me_more, true).clicked() {
        let start = on_board(s);
        s.start_local(start);
    }
    if card(ui, t.computer, t.computer_more, false).clicked() {
        s.nav.dialog = Some(Dialog::Computer(true));
    }
    time_choice(ui, s);
}
