// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first screen: who are you playing?
use bevy_egui::egui::{self, Frame, Margin, Panel, RichText, Ui};

use super::{
    Dialog, Screen, Shared, board_area, cover,
    keys::{self, Act},
    look::*,
    maker, sound,
};
use crate::{board::Sight, files::Ask};

pub fn draw(root: &mut Ui, s: &mut Shared, _icons: &Icons) {
    let t = s.t();
    let window = root.max_rect().size();
    let wide = window.x >= 860.0;
    let width = if wide { (window.x * 0.46).clamp(420.0, 560.0) } else { window.x };
    if !wide {
        // There is no room for the board, and a tiny one would show at the edge.
        cover(root);
    }
    let frame = Frame::NONE.inner_margin(Margin::symmetric(if wide { 40 } else { EDGE }, 20));
    let column = Panel::left("home").exact_size(width).resizable(false).show_separator_line(false).frame(frame);
    column.show(root, |ui| {
        let line = Panel::bottom("maker").resizable(false).show_separator_line(false).frame(Frame::NONE);
        line.show(ui, |ui| maker::draw(ui, s));
        egui::ScrollArea::vertical().show(ui, |ui| {
            row(
                ui,
                |ui| {
                    ui.label(RichText::new("Pawntale").font(head(30.0)).color(GOLD));
                },
                |ui| {
                    keys::button(ui, s);
                    sound::button(ui, s);
                },
            );
            ui.add_space(if window.y > 760.0 { 24.0 } else { 4.0 });
            ui.label(RichText::new(t.who_plays).font(head(28.0)).color(TEXT));
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            if s.table.playing() {
                let names = format!(
                    "{} – {}",
                    s.name(pawntale_core::shakmaty::Color::White),
                    s.name(pawntale_core::shakmaty::Color::Black)
                );
                if s.hit(card(ui, t.go_on, &names, true), Act::GoOn) {
                    s.go(Screen::Game);
                }
            }
            let first = !s.table.playing();
            if s.hit(card(ui, t.next_to_me, t.next_to_me_more, first), Act::NextToMe) {
                let start = s.chosen_start();
                s.start_local(start);
            }
            let near = s.hit(card(ui, t.nearby, t.nearby_more, false), Act::Nearby);
            let far = s.hit(card(ui, t.far_away, t.far_away_more, false), Act::FarAway);
            if near || far {
                s.go(Screen::Invite);
            }
            if s.hit(card(ui, t.computer, t.computer_more, false), Act::Computer) {
                s.nav.dialog = Some(Dialog::Computer(false));
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t.clock_label).font(plain(16.0)).color(MUTED));
                ui.label(RichText::new(t.control(s.settings.control)).font(bold(16.0)).color(TEXT));
                if s.hit(quiet(ui, t.change), Act::Clock) {
                    s.nav.dialog = Some(Dialog::Options);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if s.hit(ui.button(t.my_games), Act::Games) {
                    s.go(Screen::Library);
                }
                if s.hit(ui.button(t.open_file), Act::OpenFile) {
                    let waker = s.waker.clone();
                    s.files.ask(Ask::OpenGame, "", &waker);
                }
                if s.hit(ui.button(t.new_study), Act::NewStudy) {
                    s.go(Screen::Editor);
                }
                if s.hit(ui.button(t.settings), Act::Settings) {
                    s.go(Screen::Settings);
                }
                let other = crate::texts::Language::ALL.into_iter().find(|l| *l != s.settings.language);
                if let Some(other) = other
                    && s.hit(quiet(ui, other.name()), Act::Language)
                {
                    s.settings.language = other;
                }
            });
            follow_focus(ui);
            scroll_keys(ui);
        });
    });

    board_area(root, s, None::<&Sight>);
}
