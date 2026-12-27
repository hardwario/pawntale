// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the computer thinks about a position and about the whole game.
use bevy_egui::egui::{
    self, Align2, Color32, ProgressBar, Rect, RichText, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use pawntale_core::{ROOT, shakmaty::Color as Side};
use pawntale_engine::{Judged, Verdict, review::chances};

use super::{Shared, keys::Act, look::*};
use crate::{
    helper::{notation, score},
    texts::fill,
};

pub fn draw(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        let on = toggle(ui, &mut s.helper.analysing, t.engine);
        if s.called(Act::Engine).is_some() {
            s.helper.analysing = !s.helper.analysing;
            on.scroll_to_me(None);
        }
        if s.helper.problem.is_some() {
            ui.label(text(t.engine_missing));
        }
        if s.helper.analysing {
            lines(ui, s);
        }
        if s.table.tree().main_line().is_empty() {
            return;
        }
        if let Some((done, all)) = s.helper.progress {
            let words = fill(t.reviewing, &[&done.to_string(), &all.to_string()]);
            ui.add(ProgressBar::new(done as f32 / all.max(1) as f32).text(small(words).color(TEXT)).fill(LINE));
        } else if s.helper.judged.is_empty() && ui.button(t.review).clicked() {
            let s = &mut *s;
            s.helper.check_game(&s.table, &s.settings, &s.waker);
        }
        if !s.helper.judged.is_empty() {
            result(ui, s);
        }
    });
}

/// The best continuations. A click plays the first move.
fn lines(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let position = s.table.position().clone();
    let best = s.helper.lines.first().cloned();
    let width = ui.available_width();
    // White's part of the bar grows with White's chances.
    let (bar, _) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
    let part = best.as_ref().map_or(0.5, |l| chances(l.score));
    let part = ui.ctx().animate_value_with_time(ui.id().with("bar"), part, 0.3);
    ui.painter().rect_filled(bar, 5.0, BG);
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(width * part, 14.0)), 5.0, TEXT);
    ui.painter().rect_stroke(bar, 5.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    // Room for all lines from the beginning, so that nothing jumps.
    let mut play = None;
    for i in 0..3 {
        let (r, hit) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
        let Some(l) = s.helper.lines.get(i) else { continue };
        let words = notation(&position, &l.moves[..l.moves.len().min(10)]);
        let value = score(l.score);
        hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{value} {words}")));
        if hit.hovered() {
            ui.painter().rect_filled(r, 6.0, RAISED);
        }
        focus_ring(ui, &hit, r, 6.0);
        ui.painter().text(r.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, value, bold(15.0), TEXT);
        let p = ui.painter().with_clip_rect(r);
        p.text(r.left_center() + vec2(72.0, 0.0), Align2::LEFT_CENTER, words, plain(15.0), MUTED);
        if hit.clicked() {
            play = l.moves.first().copied();
        }
    }
    let depth = best.map(|l| fill(t.depth, &[&l.depth.to_string()])).unwrap_or_default();
    ui.label(small(format!("{}   {depth}", s.helper.name)));
    if let Some(m) = play {
        let now = s.now();
        s.table.play(m, now);
    }
}

fn color(v: Verdict) -> Color32 {
    match v {
        Verdict::Good => MUTED,
        Verdict::Inaccuracy => NOW,
        Verdict::Mistake => Color32::from_rgb(0xFF, 0xA0, 0x5C),
        Verdict::Blunder => RED,
    }
}

/// A curve of the chances during the game, the mistakes of both players, and a better move for the one on the board.
fn result(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let line: Vec<Judged> =
        [ROOT].into_iter().chain(s.table.tree().main_line()).filter_map(|n| s.helper.judged.get(&n).cloned()).collect();
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::CLICK | Sense::DRAG);
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, t.review));
    let p = ui.painter();
    p.rect_filled(r, 6.0, BG);
    let all = s.table.tree().main_line().len().max(1);
    let x = |i: usize| r.min.x + r.width() * i as f32 / all as f32;
    let y = |c: f32| r.max.y - 3.0 - (r.height() - 6.0) * c;
    // One mesh, because separate shapes would show thin lines where they meet.
    let mut area = egui::Mesh::default();
    for (i, j) in line.iter().enumerate() {
        area.colored_vertex(pos2(x(i), y(j.chances)), TEXT.gamma_multiply(0.85));
        area.colored_vertex(pos2(x(i), r.max.y), TEXT.gamma_multiply(0.85));
        if i > 0 {
            let n = 2 * i as u32;
            area.add_triangle(n - 2, n - 1, n);
            area.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(area);
    p.hline(r.x_range(), r.center().y, Stroke::new(1.0, MUTED.gamma_multiply(0.6)));
    for (i, j) in line.iter().enumerate().filter(|(_, j)| j.verdict > Verdict::Inaccuracy) {
        p.circle(pos2(x(i), y(j.chances)), 4.5, color(j.verdict), Stroke::new(1.5, BG));
    }
    let at = s.table.at;
    if let Some(i) = line.iter().position(|j| j.node == at) {
        p.vline(x(i), r.y_range(), Stroke::new(2.0, GOLD));
    }
    if let Some(at) = hit.interact_pointer_pos().filter(|_| hit.is_pointer_button_down_on() || hit.clicked()) {
        let i = ((at.x - r.min.x) / r.width() * all as f32).round().max(0.0) as usize;
        if let Some(j) = line.get(i.min(line.len().saturating_sub(1))) {
            let node = j.node;
            s.table.go(node);
        }
    }
    if let Some(j) = s.helper.judged.get(&at)
        && let Some(better) = j.better
        && let Some(parent) = s.table.tree().node(at).parent
    {
        let words = fill(t.better, &[&notation(s.table.tree().position(parent), &[better])]);
        ui.label(RichText::new(words).font(bold(16.0)).color(NOW));
    }
    let count = |side: Side, v: Verdict| {
        line.iter().filter(|j| j.verdict == v && s.table.tree().step(j.node).is_some_and(|m| m.side == side)).count()
    };
    egui::Grid::new("mistakes").num_columns(4).spacing(vec2(18.0, 4.0)).show(ui, |ui| {
        ui.label("");
        for (name, v) in
            [(t.inaccuracies, Verdict::Inaccuracy), (t.mistakes, Verdict::Mistake), (t.blunders, Verdict::Blunder)]
        {
            ui.label(small(name).color(color(v)));
        }
        ui.end_row();
        for side in Side::ALL {
            let name: String = s.name(side).chars().take(16).collect();
            ui.label(small(name).color(TEXT));
            for v in [Verdict::Inaccuracy, Verdict::Mistake, Verdict::Blunder] {
                ui.label(strong(count(side, v).to_string()));
            }
            ui.end_row();
        }
    });
}
