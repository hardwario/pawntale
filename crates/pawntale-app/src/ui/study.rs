// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Looking at a game: replay, variations, comments, and saving.
use std::time::Duration;

use bevy::prelude::{Local, Query, Res, ResMut, Time};
use bevy::time::Real;
use bevy_egui::egui::{self, Button, Frame, Margin, Panel, RichText, Slider, TextEdit, Ui, vec2};
use pawntale_core::{ROOT, library::day, pgn};

use super::{Dialog, Nav, Shared, analysis, editor, game, keys::Act, look::*, moves, top_bar};
use crate::{
    board::{Piece, Sight},
    drama::Theatre,
    files::{Ask, name_for},
    settings::Captures,
    table::{Purpose, Table},
    texts::fill,
};

/// Plays the moves one after another, with the times of the real game or at a steady speed.
#[derive(Default)]
pub struct Player {
    running: bool,
    pub fast: bool,
    next: Option<Duration>,
}

impl Player {
    /// When the next move is due.
    pub fn next(&self) -> Option<Duration> {
        self.next.filter(|_| self.running)
    }
}

const STEADY: Duration = Duration::from_millis(1200);

/// Makes the next move of a replay when its time has come. A scene is always played to its end.
pub fn advance(
    time: Res<Time<Real>>,
    theatre: Res<Theatre>,
    pieces: Query<&Piece>,
    mut nav: ResMut<Nav>,
    mut table: ResMut<Table>,
    mut seen: Local<usize>,
) {
    if !nav.replay.running {
        return;
    }
    let now = time.elapsed();
    let player = &mut nav.replay;
    if table.purpose != Purpose::Study {
        player.running = false;
        return;
    }
    if *seen != table.at {
        *seen = table.at;
        player.next = None;
    }
    if theatre.busy() || pieces.iter().any(|p| p.time < 1.0) {
        player.next = None;
        return;
    }
    let Some(&following) = table.tree().node(table.at).children.first() else {
        *player = Player { fast: player.fast, ..Player::default() };
        return;
    };
    let thought = table.tree().step(following).and_then(|s| s.timing.thought);
    let wait = if player.fast { STEADY } else { thought.unwrap_or(STEADY) };
    if now >= *player.next.get_or_insert(now + wait) {
        player.next = None;
        table.go(following);
    }
}

pub fn draw(root: &mut Ui, s: &mut Shared, icons: &Icons, sight: &Sight) {
    let t = s.t();
    let title = match s.table.game.ending() {
        Some(e) => t.ending(e, |c| s.name(c)),
        None => {
            use pawntale_core::shakmaty::Color::*;
            format!("{} – {}", s.name(White), s.name(Black))
        }
    };
    top_bar(root, s, &title, |ui, s| {
        if s.hit(brief(ui, t.turn_board, Sign::Turn), Act::Turn) {
            s.view.turn_around();
        }
        // Whoever has chosen plain chess does not see any trace of the scenes.
        let replay = s.settings.replay();
        let scenes = replay.is_some() && s.table.captures.is_some_and(|c| c != Captures::Plain);
        let d3 = s.view.is_3d();
        let all = [("2D", !d3 && !scenes), ("3D", d3 && !scenes), (t.with_scenes, scenes)];
        let all = if replay.is_some() { &all[..] } else { &all[..2] };
        // The key goes through all of them.
        let next = s.called(Act::View).and_then(|_| all.iter().position(|v| v.1)).map(|i| (i + 1) % all.len());
        if let Some(i) = choice(ui, all).or(next) {
            s.view.tilt_to = if i == 0 { 0.0 } else { 1.0 };
            s.table.captures = Some(replay.filter(|_| i == 2).unwrap_or(Captures::Plain));
        }
    });
    if game::stacked(root) {
        let most = (root.max_rect().height() * 0.45).max(220.0);
        let frame = Frame::NONE.inner_margin(Margin { left: EDGE, right: EDGE, top: 4, bottom: 12 });
        let bar = Panel::bottom("side").exact_size(most).resizable(false).show_separator_line(false).frame(frame);
        bar.show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                controls(ui, s);
                move_list(ui, s, icons, (most * 0.6).max(120.0));
                analysis::draw(ui, s);
                comment(ui, s);
                share(ui, s);
                follow_focus(ui);
            });
        });
    } else {
        let frame = Frame::NONE.inner_margin(Margin { left: 8, right: EDGE, top: 4, bottom: 20 });
        let bar = Panel::right("side").exact_size(464.0).resizable(false).show_separator_line(false).frame(frame);
        bar.show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let height = (ui.available_height() - 420.0).max(200.0);
                controls(ui, s);
                move_list(ui, s, icons, height);
                analysis::draw(ui, s);
                comment(ui, s);
                share(ui, s);
                follow_focus(ui);
            });
        });
    }
    game::plates_and_board(root, s, icons, sight);
}

fn controls(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        let line = s.table.tree().line(s.table.at);
        let at = s.table.move_number();
        let when = s.table.game.info.started.map_or_else(
            || day(&s.table.game).replace('.', "-"),
            |w| w.to_zoned_datetime(pawntale_core::jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string(),
        );
        row(
            ui,
            |ui| {
                let counted = fill(t.move_of, &[&at.div_ceil(2).to_string(), &line.len().div_ceil(2).to_string()]);
                ui.label(strong(counted));
            },
            |ui| {
                let fast = s.nav.replay.fast;
                if !line.is_empty()
                    && let Some(i) = choice(ui, &[(t.real_time, !fast), (t.fast, fast)])
                {
                    s.nav.replay.fast = i == 1;
                    s.nav.replay.next = None;
                }
            },
        );
        if !line.is_empty() {
            let mut to = at;
            ui.spacing_mut().slider_width = ui.available_width() - 4.0;
            let slider = Slider::new(&mut to, 0..=line.len()).show_value(false);
            if ui.add(slider).changed() {
                let id = to.checked_sub(1).and_then(|i| line.get(i)).copied().unwrap_or(ROOT);
                s.table.go(id);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 12.0;
            let mut step = |label: &str, sign: &str, on: bool| {
                let r =
                    ui.add_enabled(on, Button::new(RichText::new(sign).font(bold(18.0))).min_size(vec2(44.0, 44.0)));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, label));
                r.clicked()
            };
            if step(t.first, "⏮", at > 0) {
                s.table.go(ROOT);
            }
            if step(t.previous, "◀", at > 0) {
                s.table.back();
            }
            if step(t.next, "▶", at < line.len()) {
                s.table.forward();
            }
            if step(t.last, "⏭", at < line.len()) {
                let last = line.last().copied().unwrap_or(ROOT);
                s.table.go(last);
            }
            if !line.is_empty() {
                let running = s.nav.replay.running;
                if s.hit(primary(ui, if running { t.stop } else { t.play }), Act::Play) {
                    if !running && at == line.len() {
                        s.table.go(ROOT);
                    }
                    s.nav.replay.running = !running;
                    s.nav.replay.next = None;
                }
            }
            let date = when.split(' ').next().unwrap_or_default().to_owned();
            ui.label(small(date)).on_hover_text(when);
        });
    });
}

fn move_list(ui: &mut Ui, s: &mut Shared, icons: &Icons, height: f32) {
    let t = s.t();
    Frame::NONE.fill(PANEL).corner_radius(14).inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 6 }).show(
        ui,
        |ui| {
            opening(ui, s.table.tree(), s.table.at);
            let times = s
                .table
                .tree()
                .main_line()
                .iter()
                .any(|&id| s.table.tree().step(id).is_some_and(|m| m.timing.thought.is_some()));
            let list =
                moves::List { tree: s.table.tree(), at: s.table.at, icons, times, height, empty: t.white_starts };
            if let Some(id) = list.show(ui) {
                s.nav.replay.running = false;
                s.table.go(id);
            }
        },
    );
}

/// Marks such as `!` and `?`, the comment, and what can be done with the line.
fn comment(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        let at = s.table.at;
        if at != ROOT {
            ui.horizontal_wrapped(|ui| {
                let now = s.table.tree().node(at).glyphs.clone();
                let signs = [1u8, 2, 3, 4, 5, 6];
                let shown = signs.map(|g| (pgn::glyph(g).unwrap_or_default(), now.contains(&g)));
                if let Some(i) = choice(ui, &shown) {
                    let node = s.table.game.tree.node_mut(at);
                    let old = node.glyphs.contains(&signs[i]);
                    node.glyphs.retain(|g| !signs.contains(g));
                    if !old {
                        node.glyphs.insert(0, signs[i]);
                    }
                    s.table.unsaved = true;
                }
            });
        }
        let called = s.called(Act::Comment).is_some();
        let node = s.table.game.tree.node_mut(at);
        let mut value = node.comment.clone();
        let edit = TextEdit::multiline(&mut value)
            .hint_text(RichText::new(t.comment).color(MUTED.gamma_multiply(0.75)))
            .desired_rows(2)
            .margin(Margin::symmetric(12, 10))
            .text_color(TEXT)
            .font(plain(16.0))
            .desired_width(ui.available_width());
        let r = ui.add(edit);
        r.widget_info(|| egui::WidgetInfo::text_edit(true, value.as_str(), value.as_str(), t.comment));
        if called {
            r.request_focus();
        }
        if r.changed() {
            node.comment = value;
            s.table.unsaved = true;
        }
        game::type_a_move(ui, s);
        if at != ROOT {
            ui.horizontal_wrapped(|ui| {
                if !s.table.tree().is_main(at) && ui.button(t.make_main).clicked() {
                    s.table.make_main();
                }
                if ui.button(t.delete_line).clicked() {
                    s.table.cut();
                }
            });
        }
        if !s.view.is_3d() {
            ui.label(small(t.draw_help));
        }
    });
}

fn share(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        ui.label(strong(t.save_and_share));
        let waker = s.waker.clone();
        let now = s.now();
        ui.horizontal_wrapped(|ui| {
            let name = name_for(&s.table.game);
            if s.hit(primary(ui, t.save_own), Act::Save) {
                let view = if s.view.is_3d() { "3d" } else { "2d" };
                s.table.replay.view = Some(view.into());
                s.files.ask(Ask::SaveOwn { chat: s.nav.include_chat }, &name, &waker);
            }
            if ui.button(t.export_pgn).clicked() {
                s.files.ask(Ask::SavePgn, &name, &waker);
            }
            if ui.button(t.copy_pgn).clicked() {
                ui.ctx().copy_text(pgn::write(&s.table.game, pgn::EVERYTHING));
                s.nav.note(t.copied, now);
            }
            if ui.button(t.copy_fen).clicked() {
                let start = pawntale_core::Start { position: s.table.position().clone(), mode: s.table.tree().mode };
                ui.ctx().copy_text(start.fen());
                s.nav.note(t.copied, now);
            }
            if ui.button(t.game_details).clicked() {
                s.nav.dialog = Some(Dialog::Details);
            }
            if ui.button(t.play_from_here).clicked() {
                s.nav.dialog = Some(Dialog::PlayFrom);
            }
            if ui.button(t.edit_position).clicked() {
                editor::open(s);
            }
        });
        if !s.table.chat.is_empty() {
            toggle(ui, &mut s.nav.include_chat, t.include_chat);
        }
    });
}
