// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What people need who do not see the screen: the board in words, and buttons that a screen reader can press.

use std::{sync::Arc, time::Duration};

use bevy::{
    a11y::{AccessibilityRequested, ActionRequest},
    prelude::*,
    winit::accessibility::WinitActionRequestHandlers,
};
use bevy_egui::{EguiContext, PrimaryEguiContext, egui, input::EguiInputEvent};
use pawntale_core::shakmaty::{Board, Position, Square};

use crate::{table::Table, texts::Texts, wake::Waker};

/// The keyboard focus of the board.
pub const BOARD: &str = "board";

/// A screen reader cannot wake the sleeping app, so this small thread looks for its requests.
pub fn watch(
    requested: Res<AccessibilityRequested>,
    handlers: Res<WinitActionRequestHandlers>,
    waker: Res<Waker>,
    mut started: Local<bool>,
) {
    if *started || handlers.is_empty() {
        return;
    }
    *started = true;
    let (requested, waker) = (requested.clone(), waker.clone());
    let handlers: Vec<_> = handlers.values().cloned().collect();
    std::thread::spawn(move || {
        while !requested.get() {
            std::thread::sleep(Duration::from_secs(1));
        }
        waker.wake();
        // The window is gone when nobody else has the handlers.
        while handlers.iter().any(|h| Arc::strong_count(h) > 1) {
            std::thread::sleep(Duration::from_millis(50));
            if handlers.iter().any(|h| h.lock().is_ok_and(|h| !h.is_empty())) {
                // Bevy receives the request in the first picture, and the app reads it in the second.
                waker.wake();
                std::thread::sleep(Duration::from_millis(50));
                waker.wake();
            }
        }
    });
}

/// Passes on what a screen reader asks for, because `bevy_egui` only tells it what is on the screen.
pub fn listen(
    requested: Res<AccessibilityRequested>,
    mut requests: MessageReader<ActionRequest>,
    mut events: MessageWriter<EguiInputEvent>,
    context: Single<(Entity, &mut EguiContext), With<PrimaryEguiContext>>,
) {
    let (entity, mut context) = context.into_inner();
    if requested.get() {
        // The window can be ready later than the interface.
        context.get_mut().enable_accesskit();
    }
    for request in requests.read() {
        let event = egui::Event::AccessKitActionRequest(request.0.clone());
        events.write(EguiInputEvent { context: entity, event });
    }
}

/// Whether the arrow keys belong to the board: it has the focus, or nothing has it.
pub fn board_has_keys(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.has_focus(egui::Id::new(BOARD))) || !ctx.egui_wants_keyboard_input()
}

/// What was said last, and about what.
#[derive(Default)]
pub struct Said {
    at: usize,
    cursor: Option<Square>,
    selected: Option<Square>,
    words: String,
}

impl Said {
    /// The news on the board: the last move, or the square that the keyboard has moved to.
    pub fn update(&mut self, table: &Table, cursor: Option<Square>, t: &Texts) -> &str {
        let at = table.at;
        if at != self.at || self.words.is_empty() {
            self.words = last_move(table, t);
        } else if let Some(s) = cursor.or(table.selected)
            && (cursor, table.selected) != (self.cursor, self.selected)
        {
            self.words = square(table, s, t);
        }
        (self.at, self.cursor, self.selected) = (at, cursor, table.selected);
        &self.words
    }
}

fn last_move(table: &Table, t: &Texts) -> String {
    let position = table.position();
    let turn = if position.turn().is_white() { t.to_move_white } else { t.to_move_black };
    let Some(step) = table.tree().step(table.at) else { return turn.to_owned() };
    let mut words = t.piece_of(step.side, step.role);
    words += &format!(" {} {}", step.from, step.to);
    if let Some((role, _)) = step.captured {
        words += &format!(", {}", t.captures(role));
    }
    if let Some(role) = step.promotion {
        words += &format!(", {}", t.piece(role));
    }
    if position.is_checkmate() {
        return format!("{words}. {}", t.checkmate());
    }
    if position.is_check() {
        words += &format!(", {}", t.check);
    }
    format!("{words}. {turn}")
}

fn square(table: &Table, s: Square, t: &Texts) -> String {
    let mut words = on_square(table.position().board(), s, t);
    if table.selected == Some(s) {
        words += &format!(", {}", t.selected);
    } else if table.targets().iter().any(|&m| table.hits(m).contains(&s)) {
        words += &format!(", {}", t.possible_move);
    }
    words
}

/// Such as "e2, White pawn".
pub fn on_square(board: &Board, s: Square, t: &Texts) -> String {
    match board.piece_at(s) {
        Some(p) => format!("{s}, {}", t.piece_of(p.color, p.role)),
        None => format!("{s}, {}", t.empty_square),
    }
}

/// Tells screen readers about the board. Nothing of this is visible.
pub fn describe(ui: &egui::Ui, hit: &egui::Response, words: &str, t: &Texts) {
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, format!("{}. {words}", t.set_board)));
    let corner = egui::Rect::from_min_size(hit.rect.min, egui::vec2(1.0, 1.0));
    let speech = ui.interact(corner, egui::Id::new("speech"), egui::Sense::hover());
    speech.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words));
    // Changes are read aloud without moving there.
    ui.ctx().accesskit_node_builder(speech.id, |node| node.set_live(egui::accesskit::Live::Polite));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{table::Seat, texts::Language};

    #[test]
    fn the_board_speaks() {
        let now = Duration::ZERO;
        let mut table = Table::default();
        table.start(Default::default(), None, Default::default(), [Seat::Here; 2]);
        let mut said = Said::default();
        let (en, cs) = (Language::English.texts(), Language::Czech.texts());
        assert_eq!(said.update(&table, None, en), "White to move");
        assert_eq!(said.update(&table, Some(Square::E2), en), "e2, White pawn");
        table.click(Square::E2, now);
        assert_eq!(said.update(&table, Some(Square::E2), en), "e2, White pawn, selected");
        assert_eq!(said.update(&table, Some(Square::E4), en), "e4, empty, possible move");
        table.click(Square::E4, now);
        assert_eq!(said.update(&table, Some(Square::E4), en), "White pawn e2 e4. Black to move");
        for m in ["f5", "exf5", "g5"] {
            assert!(table.type_move(m, now));
        }
        assert_eq!(last_move(&table, cs), "Černý pěšec g7 g5. Na tahu bílý");
        assert!(table.type_move("Qh5#", now));
        assert_eq!(last_move(&table, en), "White queen d1 h5. Checkmate!");
        assert_eq!(last_move(&table, cs), "Bílá dáma d1 h5. Šach mat!");
        table.back();
        table.back();
        assert_eq!(last_move(&table, en), "White pawn e4 f5, takes pawn. Black to move");
        assert_eq!(square(&table, Square::A8, cs), "a8, Černá věž");
    }
}
