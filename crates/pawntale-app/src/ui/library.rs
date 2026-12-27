// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's own games.
use bevy_egui::egui::{self, Align2, Frame, Margin, Panel, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::{Dialog, Shared, cover, look::*, top_bar};
use crate::{files::Ask, place};

pub fn draw(root: &mut Ui, s: &mut Shared) {
    let t = s.t();
    cover(root);
    top_bar(root, s, t.my_games, |ui, s| {
        if ui.button(text(t.show_folder)).clicked() {
            place::show(s.files.library.folder());
        }
        if ui.button(text(t.open_file)).clicked() {
            let waker = s.waker.clone();
            s.files.ask(Ask::OpenGame, "", &waker);
        }
    });
    let frame = Frame::NONE.inner_margin(Margin::symmetric(EDGE, 8));
    Panel::top("search").resizable(false).show_separator_line(false).frame(frame).show(root, |ui| {
        let width = ui.available_width().min(520.0);
        field(ui, &mut s.nav.search, t.search, width);
    });
    egui::CentralPanel::default().frame(frame).show(root, |ui| {
        let found: Vec<usize> = (0..s.files.games.len()).filter(|&i| s.files.games[i].matches(&s.nav.search)).collect();
        if found.is_empty() {
            if !s.files.reading() {
                ui.label(text(if s.files.games.is_empty() { t.no_games } else { t.nothing_found }));
            }
            return;
        }
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 64.0, found.len(), |ui, rows| {
            for i in rows {
                game(ui, s, found[i]);
            }
            follow_focus(ui);
            scroll_keys(ui);
        });
    });
}

fn game(ui: &mut Ui, s: &mut Shared, i: usize) {
    let t = s.t();
    let g = s.files.games[i].clone();
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 64.0), Sense::click());
    let or = |name: &str, usual: &str| if name.is_empty() { usual.to_owned() } else { name.to_owned() };
    let names = format!("{} – {}", or(&g.white, t.white), or(&g.black, t.black));
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &names));
    let p = ui.painter().with_clip_rect(r);
    p.rect(r, 12.0, if hit.hovered() { RAISED } else { PANEL }, Stroke::NONE, egui::StrokeKind::Inside);
    focus_ring(ui, &hit, r, 12.0);
    p.text(pos2(r.min.x + 16.0, r.min.y + 21.0), Align2::LEFT_CENTER, &names, bold(17.0), TEXT);
    let opening = g.opening.map(|o| o.name).unwrap_or_default();
    let result = if g.result == "*" { t.playing_on } else { g.result };
    let more = [g.date.replace('.', "-"), result.replace("1/2", "½"), opening.to_owned(), g.event.clone()];
    let more: Vec<String> = more.into_iter().filter(|m| !m.is_empty()).collect();
    p.text(pos2(r.min.x + 16.0, r.min.y + 44.0), Align2::LEFT_CENTER, more.join("  ·  "), plain(14.0), MUTED);
    let bin = egui::Rect::from_min_size(pos2(r.max.x - 100.0, r.center().y - 20.0), vec2(90.0, 40.0));
    let delete = |ui: &mut Ui| coloured(ui, egui::Button::new(small(t.delete)), RAISED, LINE);
    let delete = ui.put(bin, delete);
    if delete.clicked() {
        s.nav.dialog = Some(Dialog::Delete(g.path));
    } else if hit.clicked() {
        s.open_path(&g.path);
    }
}
