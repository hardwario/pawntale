// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The list of moves: both notations next to each other (D-020), with times and variations if there are any.
use std::time::Duration;

use bevy_egui::egui::{self, Align2, Color32, RichText, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};
use pawntale_core::{
    NodeId, ROOT, Step, Tree, pgn,
    shakmaty::{Color as Side, Role},
};

use super::look::*;

pub struct List<'a> {
    pub tree: &'a Tree,
    pub at: NodeId,
    pub icons: &'a Icons,
    /// Show how long each move took.
    pub times: bool,
    pub height: f32,
    /// What to say while there are no moves.
    pub empty: &'a str,
}

/// `!`, `?`, `!!` and so on.
pub fn glyphs(all: &[u8]) -> String {
    all.iter().filter_map(|g| pgn::glyph(*g)).collect()
}

/// `0:07`, `12:30`.
pub fn seconds(d: Duration) -> String {
    let s = d.as_secs_f32().round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn number(tree: &Tree, id: NodeId) -> (u32, Side) {
    let parent = tree.node(id).parent.unwrap_or(ROOT);
    let p = tree.position(parent);
    use pawntale_core::shakmaty::Position;
    (p.fullmoves().get(), p.turn())
}

impl List<'_> {
    /// Returns the move that somebody has clicked on.
    pub fn show(self, ui: &mut Ui) -> Option<NodeId> {
        let mut hit = None;
        let line = self.tree.main_line();
        let follow = ui.data_mut(|d| {
            let last = d.get_temp_mut_or_default::<NodeId>("moves seen".into());
            std::mem::replace(last, self.at) != self.at
        });
        egui::ScrollArea::vertical().id_salt("moves").max_height(self.height).auto_shrink([false, true]).show(
            ui,
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if line.is_empty() {
                    let frame =
                        egui::Frame::NONE.inner_margin(egui::Margin { left: 16, right: 16, top: 2, bottom: 14 });
                    frame.show(ui, |ui| ui.label(small(self.empty)));
                }
                let mut i = 0;
                while i < line.len() {
                    let (n, side) = number(self.tree, line[i]);
                    let pair =
                        if side.is_white() { [Some(line[i]), line.get(i + 1).copied()] } else { [None, Some(line[i])] };
                    i += if side.is_white() { 2 } else { 1 };
                    // A comment or a variation after White's move cuts the row in two.
                    if let [Some(w), Some(b)] = pair
                        && self.has_more(w)
                    {
                        self.row(ui, n, [Some(w), None], follow, &mut hit);
                        self.more(ui, w, &mut hit);
                        self.row(ui, n, [None, Some(b)], follow, &mut hit);
                        self.more(ui, b, &mut hit);
                    } else {
                        self.row(ui, n, pair, follow, &mut hit);
                        pair.into_iter().flatten().for_each(|id| self.more(ui, id, &mut hit));
                    }
                }
                follow_focus(ui);
            },
        );
        hit
    }

    fn has_more(&self, id: NodeId) -> bool {
        let node = self.tree.node(id);
        !node.comment.is_empty() || node.parent.is_some_and(|p| self.tree.node(p).children.len() > 1)
    }

    fn row(&self, ui: &mut Ui, n: u32, pair: [Option<NodeId>; 2], follow: bool, hit: &mut Option<NodeId>) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        ui.painter().hline(r.x_range(), r.min.y, Stroke::new(1.0, RAISED));
        ui.painter().text(pos2(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, n, bold(14.0), MUTED);
        let w = (r.width() - 44.0) / 2.0;
        for (i, id) in pair.into_iter().enumerate() {
            let x = r.min.x + 40.0 + w * i as f32;
            let place = egui::Rect::from_min_size(pos2(x, r.min.y + 2.0), vec2(w - 2.0, 28.0));
            let Some(id) = id else {
                if i == 0 {
                    ui.painter().text(
                        place.left_center() + vec2(12.0, 0.0),
                        Align2::LEFT_CENTER,
                        "…",
                        bold(15.0),
                        MUTED,
                    );
                }
                continue;
            };
            let Some(step) = self.tree.step(id) else { continue };
            let now = id == self.at;
            // The tab key passes by, because a long game would keep it busy. The moves have keys of their own.
            let cell = ui.interact(place, ui.id().with(("move", id)), Sense::CLICK);
            cell.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, now, &step.san));
            if now {
                ui.painter().rect_filled(place, 6.0, NOW);
                if follow {
                    ui.scroll_to_rect(place, None);
                }
            } else if cell.hovered() {
                ui.painter().rect_filled(place, 6.0, RAISED);
            }
            if cell.clicked() {
                *hit = Some(id);
            }
            let color = if now { BG } else { TEXT };
            let san = format!("{}{}", step.san, glyphs(&self.tree.node(id).glyphs));
            let time = self.times.then(|| step.timing.thought.map(seconds).unwrap_or_default());
            draw_move(ui, self.icons, step, &san, time, place, color);
        }
    }

    /// The comment on a move and the variations that were possible instead of it.
    fn more(&self, ui: &mut Ui, id: NodeId, hit: &mut Option<NodeId>) {
        if !self.has_more(id) {
            return;
        }
        let node = self.tree.node(id);
        egui::Frame::NONE.inner_margin(egui::Margin { left: 44, right: 8, top: 4, bottom: 8 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
            ui.spacing_mut().interact_size.y = 22.0;
            if !node.comment.is_empty() {
                ui.label(RichText::new(&node.comment).font(plain(14.5)).color(GREEN));
            }
            let parent = node.parent.unwrap_or(ROOT);
            for &other in self.tree.node(parent).children.iter().filter(|&&c| c != id) {
                ui.horizontal_wrapped(|ui| self.variation(ui, other, 0, hit));
            }
        });
    }

    fn variation(&self, ui: &mut Ui, from: NodeId, depth: usize, hit: &mut Option<NodeId>) {
        let word = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).font(plain(14.5)).color(MUTED));
        };
        word(ui, "(");
        let (mut id, mut first) = (from, true);
        while let Some(step) = self.tree.step(id) {
            let (n, side) = number(self.tree, id);
            let san = format!("{}{}", step.san, glyphs(&self.tree.node(id).glyphs));
            let label = match (side, first) {
                (Side::White, _) => format!("{n}. {san}"),
                (Side::Black, true) => format!("{n}… {san}"),
                (Side::Black, false) => san,
            };
            let now = id == self.at;
            let (fg, bg, under) = if now { (BG, NOW, NOW) } else { (TEXT, Color32::TRANSPARENT, RAISED) };
            let button = egui::Button::new(RichText::new(&label).font(plain(14.5)).color(fg))
                .corner_radius(4)
                .min_size(vec2(0.0, 22.0));
            let r = ui.scope(|ui| {
                ui.spacing_mut().button_padding = vec2(4.0, 1.0);
                ui.spacing_mut().interact_size.y = 22.0;
                coloured(ui, button, bg, under)
            });
            if r.inner.clicked() {
                *hit = Some(id);
            }
            let node = self.tree.node(id);
            first = false;
            if !node.comment.is_empty() {
                ui.label(RichText::new(&node.comment).font(plain(14.0)).color(GREEN));
                first = true;
            }
            // Variations inside variations. Very deep ones would only confuse.
            if id != from && depth < 4 {
                let parent = node.parent.unwrap_or(ROOT);
                for &other in self.tree.node(parent).children.iter().filter(|&&c| c != id) {
                    self.variation(ui, other, depth + 1, hit);
                    first = true;
                }
            }
            match node.children.first() {
                Some(&next) => id = next,
                None => break,
            }
        }
        word(ui, ")");
    }
}

/// One move in both notations: the piece with its squares, then the standard form. In a list with times, the columns stand
/// closer together, and how long the move took comes at the end. The time is empty if nobody knows it.
pub fn draw_move(ui: &Ui, icons: &Icons, step: &Step, san: &str, time: Option<String>, r: egui::Rect, color: Color32) {
    let (x, y, p) = (r.min.x + 4.0, r.center().y, ui.painter());
    icons.paint(ui, step.side, step.role, egui::Rect::from_center_size(pos2(x + 11.0, y), vec2(23.0, 23.0)));
    // Letters have different widths, so each part has its own column and the arrows stay in line.
    let [from, arrow, to, last] = if time.is_some() { [25.0, 52.0, 60.0, 85.0] } else { [26.0, 57.0, 68.0, 100.0] };
    for (dx, align, text) in [
        (from, Align2::LEFT_CENTER, step.from.to_string().to_uppercase()),
        (arrow, Align2::CENTER_CENTER, "→".to_owned()),
        (to, Align2::LEFT_CENTER, step.to.to_string().to_uppercase()),
    ] {
        p.text(pos2(x + dx, y), align, text, plain(15.0), color);
    }
    let (start, end) = (x + last, r.max.x - 6.0);
    // Something like `exd8=Q#??` can be too long for a narrow window.
    let fitted = |size: f32| {
        let long = p.layout_no_wrap(san.to_owned(), bold(size), color);
        let room = (end - start) / long.size().x;
        if room < 1.0 { p.layout_no_wrap(san.to_owned(), bold(size * room), color) } else { long }
    };
    let put = |galley: std::sync::Arc<egui::Galley>, x: f32, y: f32| {
        p.galley(pos2(x, y - galley.size().y / 2.0), galley, color);
    };
    let Some(time) = time.filter(|t| !t.is_empty()) else { return put(fitted(15.0), start, y) };
    let quiet = if color == TEXT { MUTED } else { color };
    let clock = |size: f32| p.layout_no_wrap(time.clone(), plain(size), quiet);
    let (name, beside) = (fitted(15.0), clock(12.5));
    if name.size().x + 5.0 + beside.size().x <= end - start {
        put(name, start, y);
        let left = end - beside.size().x;
        put(beside, left, y);
    } else {
        // No room next to each other, so the time goes below.
        let below = clock(10.5);
        let left = end - below.size().x;
        put(fitted(13.0), start, y - 6.0);
        put(below, left, y + 8.0);
    }
}

/// Pieces in a row, close to each other.
pub fn pieces(ui: &Ui, icons: &Icons, side: Side, all: &[Role], at: egui::Pos2) -> f32 {
    let mut x = at.x;
    for &role in all {
        icons.paint(ui, side, role, egui::Rect::from_center_size(pos2(x + 9.0, at.y), vec2(21.0, 21.0)));
        x += if role == Role::Pawn { 13.0 } else { 17.0 };
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use pawntale_core::Timing;

    /// Long moves with long times and every mark: nothing in a line may run into its neighbour or over the edge.
    #[test]
    fn a_line_has_room_for_its_mark_and_its_time() {
        let ctx = egui::Context::default();
        theme(&ctx);
        let icons = Icons::load(&ctx);
        let moves =
            "e4 d5 exd5 c6 dxc6 a6 cxb7 h6 bxa8=Q g6 Qxa6 Bg7 Nf3 Bxb2 Nh4 Bxa1 Nxg6 fxg6 Bd3 Rh7 Bxg6+ Rf7 Bxf7+ Kxf7";
        for (times, width) in
            [(false, 345.0), (false, 388.0), (true, 345.0), (true, 424.0), (true, 436.0), (true, 700.0)]
        {
            for (seconds, mark) in [(7, 4), (7, 3), (754, 4), (754, 6), (59, 0)] {
                let mut tree = Tree::default();
                let mut at = ROOT;
                for san in moves.split(' ') {
                    let m = tree.read_move(at, san).expect("a possible move");
                    let timing = Timing { thought: Some(Duration::from_secs(seconds)), ..Timing::default() };
                    at = tree.add(at, m, timing).expect("a legal move");
                    tree.node_mut(at).glyphs = vec![mark];
                }
                let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 600.0));
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let list = List { tree: &tree, at, icons: &icons, times, height: 600.0, empty: "" };
                let mut list = Some(list);
                let out = ctx.run_ui(input, |ui| {
                    if let Some(list) = list.take() {
                        list.show(ui);
                    }
                });
                let mut texts = vec![];
                for shape in &out.shapes {
                    if let egui::Shape::Text(t) = &shape.shape {
                        texts.push((t.visual_bounding_rect(), t.galley.text().to_owned()));
                    }
                }
                out.drop_without_applying_deltas();
                assert!(texts.len() > 60, "{} texts", texts.len());
                for (i, (a, x)) in texts.iter().enumerate() {
                    assert!(a.max.x <= width, "{x} runs over the edge");
                    for (b, y) in &texts[i + 1..] {
                        assert!(!a.shrink(0.5).intersects(b.shrink(0.5)), "{x} runs into {y} ({width}, {seconds} s)");
                    }
                }
            }
        }
    }
}
