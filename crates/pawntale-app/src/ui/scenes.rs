// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How captures should look, with a preview next to the choices (D-072). It is the first question of the game, and the
//! same page can be opened from the settings.
use bevy_egui::egui::{self, Frame, Margin, Panel, RichText, Ui};

use super::{Screen, Shared, board_area, game, keys::Act, look::*, settings, sound};
use crate::{board::Sight, settings::Captures, texts::Language};

pub fn draw(root: &mut Ui, s: &mut Shared) {
    let window = root.max_rect().size();
    let stacked = game::stacked(root);
    // With little room, only the chosen one explains itself, so that all three can be seen at once.
    let brief = stacked || window.y < 660.0;
    if stacked {
        let frame = Frame::NONE.fill(BG).inner_margin(Margin::symmetric(EDGE, 10));
        // The board gets the rest, but not more than it needs.
        let most = window.y * 0.62;
        let height = (window.y - window.x).clamp(most.min(450.0), most);
        let bar = Panel::bottom("scenes").exact_size(height).resizable(false).show_separator_line(false).frame(frame);
        bar.show(root, |ui| controls(ui, s, brief));
    } else {
        let width = (window.x * 0.44).clamp(380.0, 540.0);
        let side = if window.x > 1000.0 { 40 } else { EDGE };
        let frame = Frame::NONE.fill(BG).inner_margin(Margin::symmetric(side, 20));
        let bar = Panel::left("scenes").exact_size(width).resizable(false).show_separator_line(false).frame(frame);
        bar.show(root, |ui| controls(ui, s, brief));
    }
    let area = board_area(root, s, None::<&Sight>);
    game::bars(root, s, area);
}

fn controls(ui: &mut Ui, s: &mut Shared, brief: bool) {
    let t = s.t();
    let first = !s.settings.asked;
    // The button stays in its place, however small the window is.
    let foot = Panel::bottom("ready").resizable(false).show_separator_line(false);
    foot.frame(Frame::NONE.inner_margin(Margin { top: 8, ..Margin::ZERO })).show(ui, |ui| {
        ui.horizontal(|ui| {
            if s.hit(primary(ui, if first { t.start_playing } else { t.done }), Act::Yes) {
                s.settings.asked = true;
                s.go(if first { Screen::Home } else { Screen::Settings });
            }
            if first {
                ui.add(egui::Label::new(small(t.scenes_later)).wrap());
            }
        });
    });
    egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
        row(
            ui,
            |ui| {
                ui.label(RichText::new("Pawntale").font(head(30.0)).color(GOLD));
            },
            |ui| {
                sound::button(ui, s);
                let other = Language::ALL.into_iter().find(|l| *l != s.settings.language);
                if let Some(other) = other
                    && first
                    && s.hit(quiet(ui, other.name()), Act::Language)
                {
                    s.settings.language = other;
                }
            },
        );
        ui.label(RichText::new(t.scenes_question).font(head(26.0)).color(TEXT));
        ui.spacing_mut().item_spacing.y = 10.0;
        let all = [
            (Captures::Plain, t.cap_plain, t.cap_plain_more),
            (Captures::Quick, t.cap_quick, t.cap_quick_more),
            (Captures::Cinema, t.cap_cinema, t.cap_cinema_more),
        ];
        for (captures, name, more) in all {
            let on = s.settings.captures == captures;
            if option(ui, name, if on || !brief { more } else { "" }, on).clicked() {
                s.settings.captures = captures;
                // The one that is lit already is shown again.
                s.nav.shown_again += 1;
            }
        }
        if s.settings.captures != Captures::Plain {
            ui.label(strong(t.set_cast));
            settings::cast(ui, s);
            if s.settings.cast.speaks() {
                toggle(ui, &mut s.settings.voices, t.set_voices);
            }
        }
        if s.settings.captures == Captures::Cinema {
            ui.label(small(t.scenes_light));
        }
        ui.label(small(if s.settings.calm { t.scenes_calm } else { t.set_captures_more }));
        follow_focus(ui);
        scroll_keys(ui);
    });
}
