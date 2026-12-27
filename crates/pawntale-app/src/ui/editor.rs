// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Setting up any position by hand or from text (FEN).
use bevy_egui::egui::{self, Frame, Key, Margin, Panel, PointerButton, Ui};
use pawntale_core::{
    Start,
    file::Document,
    game::{Game, Info},
    shakmaty::{Bitboard, Board, Color as Side, Piece, Rank, Role, Setup, Square, fen::Fen},
};

use super::{
    Screen, Shared, board_area,
    game::stacked,
    keys::{Act, free, presses},
    look::*,
    top_bar, touchable,
};
use crate::{
    access,
    board::{Sight, look_around, walk},
    camera::square_at,
};

pub struct Editor {
    setup: Setup,
    /// The piece that a click puts on the board. None removes.
    tool: Option<Piece>,
    text: String,
    chess960: bool,
}

impl Default for Editor {
    fn default() -> Self {
        let setup = Setup::initial();
        Self { text: write(&setup), setup, tool: Some(Side::White.pawn()), chess960: false }
    }
}

fn write(setup: &Setup) -> String {
    Fen::try_from(setup.clone()).map(|f| f.to_string()).unwrap_or_default()
}

impl Editor {
    pub fn load(&mut self, start: &Start) {
        self.text = start.fen();
        self.chess960 = start.mode.is_chess960();
        if let Ok(fen) = self.text.parse::<Fen>() {
            self.setup = fen.into_setup();
        }
    }

    fn start(&self) -> Result<Start, Vec<pawntale_core::start::Problem>> {
        Start::from_setup(self.setup.clone(), self.chess960)
    }

    fn put(&mut self, square: Square, piece: Option<Piece>) {
        match piece {
            Some(p) => self.setup.board.set_piece_at(square, p),
            None => {
                self.setup.board.discard_piece_at(square);
            }
        }
        self.tidy();
    }

    /// Castling needs the king and the rook on their places, and a changed board has no en passant.
    fn tidy(&mut self) {
        let b = &self.setup.board;
        let ok = |rook: Square| {
            let side = if rook.rank() == Rank::First { Side::White } else { Side::Black };
            let king = b.by_piece(side.king()).first().is_some_and(|k| k.rank() == rook.rank());
            b.piece_at(rook) == Some(side.rook()) && king
        };
        self.setup.castling_rights = self.setup.castling_rights.into_iter().filter(|&r| ok(r)).collect();
        self.setup.ep_square = None;
        self.text = write(&self.setup);
    }

    pub fn board(&self) -> &Board {
        &self.setup.board
    }

    fn may_castle(&self, rook: Square) -> bool {
        let side = if rook.rank() == Rank::First { Side::White } else { Side::Black };
        let home = if side.is_white() { Square::E1 } else { Square::E8 };
        let b = &self.setup.board;
        b.piece_at(rook) == Some(side.rook()) && b.piece_at(home) == Some(side.king())
    }
}

pub fn draw(root: &mut Ui, s: &mut Shared, icons: &Icons, sight: &Sight) {
    let t = s.t();
    top_bar(root, s, t.editor, |ui, s| {
        if s.hit(brief(ui, t.turn_board, Sign::Turn), Act::Turn) {
            s.view.turn_around();
        }
        super::game::view_choice(ui, s);
    });
    if stacked(root) {
        let most = (root.max_rect().height() * 0.5).max(240.0);
        let frame = Frame::NONE.inner_margin(Margin { left: EDGE, right: EDGE, top: 4, bottom: 12 });
        let bar = Panel::bottom("side").exact_size(most).resizable(false).show_separator_line(false).frame(frame);
        bar.show(root, |ui| egui::ScrollArea::vertical().show(ui, |ui| tools(ui, s, icons)));
    } else {
        let frame = Frame::NONE.inner_margin(Margin { left: 8, right: EDGE, top: 4, bottom: 20 });
        let bar = Panel::right("side").exact_size(420.0).resizable(false).show_separator_line(false).frame(frame);
        bar.show(root, |ui| egui::ScrollArea::vertical().show(ui, |ui| tools(ui, s, icons)));
    }
    let r = board_area(root, s, None);
    let hit = touchable(root, r);
    keys(root.ctx(), s);
    let words = s.hand.cursor.map(|c| access::on_square(s.nav.editor.board(), c, t)).unwrap_or_default();
    access::describe(root, &hit, &words, t);
    let zoom = root.ctx().zoom_factor();
    let pointer = root.input(|i| {
        i.pointer.interact_pos().map(|p| {
            (p, i.pointer.button_down(PointerButton::Primary), i.pointer.button_down(PointerButton::Secondary))
        })
    });
    if let Some((p, left, right)) = pointer
        && (left || right)
        && hit.contains_pointer()
        && let Some(square) = square_at(sight.camera, sight.at, bevy::math::vec2(p.x, p.y) * zoom)
    {
        s.hand.cursor = None;
        let piece = s.nav.editor.tool.filter(|_| left);
        if s.nav.editor.setup.board.piece_at(square) != piece {
            s.nav.editor.put(square, piece);
        }
    }
}

/// Letters choose a piece, the arrow keys a square, and Enter puts the piece there.
fn keys(ctx: &egui::Context, s: &mut Shared) {
    if free(ctx, s) {
        for (key, _, with) in presses(ctx).into_iter().filter(|p| !p.2.command && !p.2.ctrl && !p.2.alt) {
            let role = key.name().chars().next().filter(|_| key.name().len() == 1).and_then(Role::from_char);
            if let Some(role) = role {
                s.nav.editor.tool = Some(Piece { color: Side::from_white(!with.shift), role });
            }
        }
    }
    if s.nav.dialog.is_some() || !access::board_has_keys(ctx) {
        return;
    }
    look_around(ctx, &mut s.view);
    let first = s.view.near().fold_wb(Square::E2, Square::E7);
    walk(ctx, first, &mut s.hand, &s.view);
    let Some(square) = s.hand.cursor else { return };
    let key = |k| ctx.input(|i| i.key_pressed(k));
    if key(Key::Escape) {
        s.hand.cursor = None;
    } else if key(Key::Enter) || key(Key::Space) {
        let piece = s.nav.editor.tool;
        s.nav.editor.put(square, piece);
    } else if key(Key::Delete) || key(Key::Backspace) {
        s.nav.editor.put(square, None);
    }
}

fn tools(ui: &mut Ui, s: &mut Shared, icons: &Icons) {
    let t = s.t();
    let mut go = None;
    let e = &mut s.nav.editor;
    section(ui, |ui| {
        ui.label(small(t.editor_help));
        for side in Side::ALL {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for role in [Role::King, Role::Queen, Role::Rook, Role::Bishop, Role::Knight, Role::Pawn] {
                    let piece = Piece { color: side, role };
                    let name = format!("{}: {}", side.fold_wb(t.white, t.black), t.piece(role));
                    if icons.button(ui, side, role, e.tool == Some(piece), &name).clicked() {
                        e.tool = Some(piece);
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if chips(ui, &[(t.remove_piece.to_owned(), e.tool.is_none())]).is_some() {
                e.tool = None;
            }
            if ui.button(t.clear_board).clicked() {
                e.setup.board = Board::empty();
                e.tidy();
            }
            if ui.button(t.starting_position).clicked() {
                *e = Editor { tool: e.tool, ..Editor::default() };
            }
        });
    });
    section(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(text(t.turn_label));
            let white = e.setup.turn.is_white();
            if let Some(i) = choice(ui, &[(t.white, white), (t.black, !white)]) {
                e.setup.turn = Side::from_white(i == 0);
                e.tidy();
            }
        });
        let rooks = [
            (Square::H1, t.white, t.short_side),
            (Square::A1, t.white, t.long_side),
            (Square::H8, t.black, t.short_side),
            (Square::A8, t.black, t.long_side),
        ];
        if rooks.iter().any(|r| e.may_castle(r.0)) {
            ui.label(text(t.castling));
            let shown: Vec<_> = rooks.into_iter().filter(|r| e.may_castle(r.0)).collect();
            let all: Vec<(String, bool)> = shown
                .iter()
                .map(|(sq, side, long)| (format!("{side}, {long}"), e.setup.castling_rights.contains(*sq)))
                .collect();
            if let Some(i) = chips(ui, &all) {
                e.setup.castling_rights ^= Bitboard::from_square(shown[i].0);
                e.tidy();
            }
        }
        ui.label(small(t.position_text));
        let width = ui.available_width();
        if field(ui, &mut e.text, t.position_text, width).changed()
            && let Ok(fen) = e.text.trim().parse::<Fen>()
        {
            e.setup = fen.into_setup();
        }
    });
    let start = e.start();
    section(ui, |ui| {
        if let Err(problems) = &start {
            for p in problems {
                ui.label(egui::RichText::new(t.problem(*p)).font(plain(16.0)).color(RED));
            }
        }
        ui.add_enabled_ui(start.is_ok(), |ui| {
            ui.horizontal_wrapped(|ui| {
                if primary(ui, t.analyse_position).clicked() {
                    go = Some(true);
                }
                if ui.button(t.play_position).clicked() {
                    go = Some(false);
                }
            });
        });
    });
    if let (Some(analyse), Ok(start)) = (go, start) {
        let info = Info { started: Some(pawntale_core::jiff::Timestamp::now()), ..Info::default() };
        s.open(Document { game: Game::new(start, None, info), ..Document::default() }, None);
        if !analyse {
            s.nav.dialog = Some(super::Dialog::PlayFrom);
        }
    }
    follow_focus(ui);
}

/// Opens the editor with the position that is on the board now.
pub fn open(s: &mut Shared) {
    let start = Start { position: s.table.position().clone(), mode: s.table.tree().mode };
    s.nav.editor.load(&start);
    s.go(Screen::Editor);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_built_piece_by_piece() {
        let mut e = Editor::default();
        assert_eq!(e.start().unwrap().fen(), "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        e.put(Square::H1, None);
        assert!(e.text.contains(" w Qkq "), "castling needs its rook: {}", e.text);
        e.put(Square::E8, None);
        assert_eq!(e.start().unwrap_err(), [pawntale_core::start::Problem::MissingKing]);
        e.put(Square::E8, Some(Side::Black.king()));
        assert!(e.text.contains(" w Q "), "castling does not come back by itself: {}", e.text);
        e.put(Square::H1, Some(Side::White.rook()));
        assert!(e.may_castle(Square::H1) && e.start().is_ok());
    }
}
