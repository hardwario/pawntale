// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screen during a game: the board, both players, the moves, and what can be done.
use bevy_egui::egui::{
    self, Align2, Color32, Frame, Id, Key, Margin, Order, Panel, Rect, RichText, Stroke, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};
use pawntale_core::{
    NodeId, ROOT, clock,
    game::{balance, captured_by},
    shakmaty::{Color as Side, Position, Role},
    tree::landing,
};

use super::{
    Dialog, Shared, board_area, chat,
    keys::{Act, arrows},
    look::*,
    moves, top_bar,
};
use crate::{
    access,
    board::{self, Sight},
    table::{Purpose, Seat},
    texts::fill,
};

/// Narrow and tall windows have the panel below the board (T-039).
pub fn stacked(root: &Ui) -> bool {
    let size = root.max_rect().size();
    size.x < 900.0 || size.x < size.y * 1.1
}

pub fn draw(root: &mut Ui, s: &mut Shared, icons: &Icons, sight: &Sight) {
    let t = s.t();
    let names = format!("{} – {}", s.name(Side::White), s.name(Side::Black));
    top_bar(root, s, &names, |ui, s| {
        if s.hit(brief(ui, t.turn_board, Sign::Turn), Act::Turn) {
            s.view.turn_around();
        }
        view_choice(ui, s);
    });
    let below = stacked(root);
    if below {
        let height = root.max_rect().height();
        let most = if s.settings.moves_open { (height * 0.4).max(250.0) } else { 230.0 };
        let frame = Frame::NONE.inner_margin(Margin { left: EDGE, right: EDGE, top: 4, bottom: 12 });
        Panel::bottom("side").exact_size(most).resizable(false).show_separator_line(false).frame(frame).show(
            root,
            |ui| {
                egui::ScrollArea::vertical().max_height(most).show(ui, |ui| {
                    banner(ui, s);
                    actions(ui, s);
                    chat::draw(ui, s, icons, 300.0);
                    move_panel(ui, s, icons, (most - 170.0).max(96.0));
                    follow_focus(ui);
                });
            },
        );
    } else {
        let frame = Frame::NONE.inner_margin(Margin { left: 8, right: EDGE, top: 4, bottom: 20 });
        Panel::right("side").exact_size(420.0).resizable(false).show_separator_line(false).frame(frame).show(
            root,
            |ui| {
                // The lower part keeps its place, and the list of moves gets the rest.
                Panel::bottom("actions").resizable(false).show_separator_line(false).frame(Frame::NONE).show(
                    ui,
                    |ui| {
                        banner(ui, s);
                        actions(ui, s);
                    },
                );
                let room = ui.available_height() - 60.0;
                if s.link.opponent().is_some() {
                    // The moves and the chat share the room. A closed list of moves gives it to the chat.
                    let moves = if s.settings.moves_open { (room * 0.42).max(110.0) } else { 0.0 };
                    move_panel(ui, s, icons, moves - 60.0);
                    ui.add_space(10.0);
                    let left = ui.available_height();
                    chat::draw(ui, s, icons, left);
                } else {
                    move_panel(ui, s, icons, room);
                }
            },
        );
    }
    plates_and_board(root, s, icons, sight);
}

pub fn view_choice(ui: &mut Ui, s: &mut Shared) {
    let d3 = s.view.is_3d();
    let other = s.called(Act::View).map(|_| usize::from(!d3));
    if let Some(i) = choice(ui, &[("2D", !d3), ("3D", d3)]).or(other) {
        s.view.tilt_to = i as f32;
    }
}

/// The players above and below the board, the board itself, and what lies on it.
pub fn plates_and_board(root: &mut Ui, s: &mut Shared, icons: &Icons, sight: &Sight) {
    let near = s.view.near();

    let frame = |top, bottom| Frame::NONE.inner_margin(Margin { left: EDGE, right: EDGE, top, bottom });
    let bar =
        |id: &'static str, height: f32| Panel::top(id).exact_size(height).resizable(false).show_separator_line(false);
    bar("far", 60.0).frame(frame(2, 4)).show(root, |ui| plate(ui, s, !near, icons));
    let bar = Panel::bottom("near").exact_size(68.0).resizable(false).show_separator_line(false);
    bar.frame(frame(4, 10)).show(root, |ui| plate(ui, s, near, icons));
    let area = board_area(root, s, Some(sight));
    bars(root, s, area);
    keys(root.ctx(), s);
    promotion(root.ctx(), s, icons, sight, area);
    chat::lost(root.ctx(), s, area);
    caption(root.ctx(), s, area);
    if !s.table.live() && s.table.playing() {
        egui::Area::new("earlier".into())
            .fixed_pos(pos2(area.center().x, area.min.y + 8.0))
            .pivot(Align2::CENTER_TOP)
            .show(root.ctx(), |ui| {
                panel().stroke(Stroke::new(1.0, LINE)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(text(s.t().earlier_position));
                        if s.hit(primary(ui, s.t().back_to_game), Act::Last) {
                            let last = s.table.game.last();
                            s.table.go(last);
                        }
                    });
                });
            });
    }
}

/// The black bars of the cinema.
pub fn bars(root: &Ui, s: &Shared, area: Rect) {
    let bar = vec2(0.0, area.height() * 0.085 * s.theatre.bars());
    if bar.y > 0.0 {
        for r in [
            Rect::from_min_max(area.min, area.right_top() + bar),
            Rect::from_min_max(area.left_bottom() - bar, area.max),
        ] {
            root.painter().rect_filled(r, 0.0, Color32::BLACK);
        }
    }
}

/// The keys for the board and for the moves of the game.
fn keys(ctx: &egui::Context, s: &mut Shared) {
    if s.nav.dialog.is_some() {
        return;
    }
    let free = access::board_has_keys(ctx);
    let escape = ctx.input(|i| i.key_pressed(Key::Escape));
    if s.theatre.playing() {
        if free && (escape || ctx.input(|i| i.key_pressed(Key::Space))) {
            s.theatre.skip();
        }
        return;
    }
    if s.table.promoting.is_some() {
        return;
    }
    let study = s.table.purpose == Purpose::Study;
    if free && escape {
        board::let_go(&mut s.table, &mut s.hand);
    }
    if s.called(Act::Frame).is_some() {
        s.hand.frame(&s.table, &s.view);
        let framed = s.hand.cursor.is_some();
        let board = Id::new(access::BOARD);
        ctx.memory_mut(|m| if framed { m.request_focus(board) } else { m.surrender_focus(board) });
    }
    if let Some(with) = s.called(Act::Mark) {
        board::mark(&mut s.table, &mut s.hand, &s.view, with);
    }
    if free {
        board::look_around(ctx, &mut s.view);
    }
    if free && (!study || s.hand.cursor.is_some()) {
        let now = s.now();
        board::keys(ctx, &mut s.table, &mut s.hand, &s.view, now);
    } else if free {
        // Without the frame, the arrow keys walk through the moves.
        match arrows(ctx, false) {
            (1, _) => _ = s.table.forward(),
            (-1, _) => _ = s.table.back(),
            (_, 1) => s.table.go(ROOT),
            (_, -1) => {
                let end = end(s);
                s.table.go(end);
            }
            _ => {}
        }
    }
    if s.called(Act::Previous).is_some() {
        s.table.back();
    }
    if s.called(Act::Next).is_some() {
        s.table.forward();
    }
    if s.called(Act::First).is_some() {
        s.table.go(ROOT);
    }
    if s.called(Act::Last).is_some() {
        let end = end(s);
        s.table.go(end);
    }
}

/// The last move of the line that is on the board.
fn end(s: &Shared) -> NodeId {
    match s.table.purpose {
        Purpose::Study => s.table.tree().line(s.table.at).last().copied().unwrap_or(ROOT),
        _ => s.table.game.last(),
    }
}

/// The name, the captured pieces and the clock of one player.
fn plate(ui: &mut Ui, s: &mut Shared, side: Side, icons: &Icons) {
    let t = s.t();
    let now = s.now();
    let table = &s.table;
    let turn = table.position().turn() == side && !table.game.is_over();
    let r = ui.available_rect_before_wrap();
    // In very wide windows the names stay close to the board. Otherwise they begin where the button above them does,
    // because a small step to the side looks like a mistake.
    let board = (ui.ctx().content_rect().height() - 200.0).max(400.0);
    let aside = (r.width() - 1.4 * board) / 2.0;
    let r = r.shrink2(vec2(if aside < 120.0 { 0.0 } else { aside }, 0.0));
    let taken = captured_by(table.tree(), table.at, side);
    // How many pawns' worth this side is ahead, king not counted.
    let ahead = balance(table.position()) * if side.is_white() { 1 } else { -1 };
    let label = if table.playing() && turn {
        match table.seat(side) {
            Seat::Here if table.shared() => side.fold_wb(t.to_move_white, t.to_move_black),
            Seat::Here => t.your_move,
            _ => t.thinking,
        }
    } else {
        ""
    };
    let name = s.name(side);
    // During a scene the board can reach under the names, so they stand on a plate of their own.
    // Gold means "to move" everywhere: the outline, the label and the clock (D-045).
    let name = ui.painter().layout_no_wrap(name, bold(18.0), if turn { TEXT } else { MUTED });
    let tag = ui.painter().layout_no_wrap(label.to_owned(), bold(14.0), BG);
    let clock_width = if table.game.control.is_some() { 120.0 } else { 0.0 };
    let pieces: f32 = taken.iter().map(|r| if *r == Role::Pawn { 13.0 } else { 17.0 }).sum::<f32>() + 50.0;
    let wanted = 66.0 + f32::max(name.size().x + if label.is_empty() { 0.0 } else { tag.size().x + 34.0 }, pieces);
    let width = wanted.max(256.0).min(r.width() - clock_width);
    let plate = Rect::from_min_size(pos2(r.min.x, r.center().y - 27.0), vec2(width, 54.0));
    let p = ui.painter().with_clip_rect(plate);
    p.rect_filled(plate, 12.0, if turn { RAISED } else { PANEL });
    let spoken = [name.text(), label].join(if label.is_empty() { "" } else { ", " });
    ui.interact(plate, Id::new(("plate", side.is_white())), egui::Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &spoken));
    icons.paint(
        ui,
        side,
        Role::King,
        Rect::from_min_size(pos2(plate.min.x + 8.0, r.center().y - 21.0), vec2(42.0, 42.0)),
    );
    let x = plate.min.x + 58.0;
    p.galley(pos2(x, r.center().y - 11.0 - name.size().y / 2.0), name, TEXT);
    if turn {
        p.rect_stroke(plate, 12.0, Stroke::new(2.5, GOLD), egui::StrokeKind::Inside);
        if !label.is_empty() {
            let size = tag.size() + vec2(18.0, 5.0);
            let at = Rect::from_min_size(pos2(plate.max.x - size.x - 9.0, r.center().y - 21.0), size);
            p.rect_filled(at, 7.0, GOLD);
            p.galley(at.min + vec2(9.0, 2.5), tag, BG);
        }
    }
    let end = moves::pieces(ui, icons, !side, &taken, pos2(x, r.center().y + 12.0));
    if ahead > 0 {
        let at = pos2(end + if taken.is_empty() { 0.0 } else { 10.0 }, r.center().y + 12.0);
        ui.painter().text(at, Align2::LEFT_CENTER, format!("+{ahead}"), bold(14.0), MUTED);
    }
    if table.game.control.is_none() {
        return;
    }
    // In a replay the clocks show what they showed then.
    let (left, delay) = if table.playing() {
        let running = table.clock.running() == Some(side);
        (table.clock.left(side, now), table.clock.delay_left(now).filter(|_| running))
    } else {
        (table.clocks_at(table.at)[usize::from(side.is_black())], None)
    };
    let Some(left) = left else { return };
    let short = left.as_secs() < 20 && table.playing();
    let c = Rect::from_min_size(pos2(r.max.x - 108.0, r.center().y - 22.0), vec2(108.0, 44.0));
    let (fill, color) = match (turn, short) {
        (true, true) => (RED, BG),
        (true, false) => (GOLD, BG),
        _ => (PANEL, TEXT),
    };
    ui.painter().rect_filled(c, 10.0, fill);
    let shown = clock::show(left, true);
    digits(ui, c, &shown, color);
    if let Some(d) = delay {
        let at = pos2(c.min.x - 10.0, c.center().y);
        ui.painter().text(at, Align2::RIGHT_CENTER, format!("{}", d.as_secs_f32().ceil()), bold(18.0), GOLD);
    }
    ui.interact(c, Id::new(("clock", side.is_white())), egui::Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &shown));
}

/// A time in the middle of its place. Every digit gets the same room, because a 1 is only half as wide as a 0, and the
/// whole time would jump to the side whenever one comes or goes.
fn digits(ui: &Ui, place: Rect, shown: &str, color: Color32) {
    let p = ui.painter();
    let set = |size: f32| {
        let glyph = |c: char| p.layout_no_wrap(c.to_string(), head(size), color);
        let room = ('0'..='9').map(|c| glyph(c).size().x).fold(0.0, f32::max);
        let all: Vec<_> = shown.chars().map(|c| (glyph(c), c.is_ascii_digit())).collect();
        let all: Vec<_> = all.into_iter().map(|(g, d)| (if d { room } else { g.size().x }, g)).collect();
        (all.iter().map(|g| g.0).sum::<f32>(), all)
    };
    let (mut width, mut all) = set(26.0);
    if width > place.width() - 12.0 {
        (width, all) = set(21.0);
    }
    let mut x = place.center().x - width / 2.0;
    for (room, g) in all {
        let size = g.size();
        p.galley(pos2(x + (room - size.x) / 2.0, place.center().y - size.y / 2.0), g, color);
        x += room;
    }
}

/// The four pieces a pawn can become, next to its square.
fn promotion(ctx: &egui::Context, s: &mut Shared, icons: &Icons, sight: &Sight, area: Rect) {
    let Some((from, to)) = s.table.promoting else { return };
    let t = s.t();
    let side = s.table.position().turn();
    let square =
        s.table.targets().iter().find(|m| m.from() == Some(from) && m.to() == to).map_or(to, |&m| landing(m, side));
    let ui = Ui::new(ctx.clone(), "p".into(), egui::UiBuilder::new());
    let at = sight.on_screen(&ui, square).unwrap_or(area.center());
    let at = pos2(at.x.clamp(area.min.x + 130.0, area.max.x - 130.0), at.y.clamp(area.min.y + 60.0, area.max.y - 60.0));
    let mut chosen = None;
    let window =
        egui::Area::new("promotion".into()).order(Order::Foreground).fixed_pos(at).pivot(Align2::CENTER_CENTER);
    let shown = window.show(ctx, |ui| {
        let frame = Frame::NONE.fill(PANEL).corner_radius(16).inner_margin(12).stroke(Stroke::new(2.0, GOLD));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                for role in [Role::Queen, Role::Knight, Role::Rook, Role::Bishop] {
                    if icons.button(ui, side, role, false, t.piece(role)).clicked() {
                        chosen = Some(role);
                    }
                }
            });
        });
    });
    shown.response.widget_info(|| WidgetInfo::labeled(WidgetType::Window, true, t.choose_piece));
    let key = |k| ctx.input(|i| i.key_pressed(k));
    for (k, role) in [
        (egui::Key::Q, Role::Queen),
        (egui::Key::N, Role::Knight),
        (egui::Key::R, Role::Rook),
        (egui::Key::B, Role::Bishop),
    ] {
        if key(k) {
            chosen = Some(role);
        }
    }
    let now = s.now();
    // The press that has opened this window does not close it again.
    let pass = ctx.cumulative_pass_nr();
    let opened = ctx.data_mut(|d| {
        let last = d.get_temp_mut_or_default::<Option<u64>>("promotion pass".into());
        last.replace(pass).is_some_and(|n| n + 1 >= pass)
    });
    let outside = opened && ctx.input(|i| i.pointer.primary_pressed()) && !shown.response.contains_pointer();
    if chosen.is_some() {
        s.table.promote(chosen, now);
    } else if key(egui::Key::Escape) || outside {
        s.table.promote(None, now);
    }
}

/// What happens in a long scene, in words, and a button to skip it.
fn caption(ctx: &egui::Context, s: &mut Shared, area: Rect) {
    if !s.theatre.caption() {
        return;
    }
    let t = s.t();
    let Some(step) = s.table.tree().step(s.table.at).cloned() else { return };
    let headline = match step.captured {
        _ if s.theatre.is_finale() => t.checkmate().to_owned(),
        Some((victim, _)) => t.takes(step.role, victim),
        None => return,
    };
    let at = pos2(area.center().x, area.max.y - 6.0);
    egui::Area::new("caption".into()).fixed_pos(at).pivot(Align2::CENTER_BOTTOM).show(ctx, |ui| {
        panel().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(headline).font(head(24.0)).color(GOLD));
                let squares = format!("{} → {}", step.from, step.to).to_uppercase();
                ui.label(RichText::new(squares).font(plain(16.0)).color(TEXT));
                ui.label(RichText::new(&step.san).font(bold(16.0)).color(TEXT));
                if ui.button(t.skip).clicked() {
                    s.theatre.skip();
                }
            });
        });
    });
}

/// The heading of the list of moves, and the list if it is open.
pub fn move_panel(ui: &mut Ui, s: &mut Shared, icons: &Icons, height: f32) {
    let t = s.t();
    Frame::NONE.fill(PANEL).corner_radius(14).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::click());
        let open = s.settings.moves_open;
        hit.widget_info(|| WidgetInfo::selected(WidgetType::CollapsingHeader, true, open, t.moves));
        focus_ring(ui, &hit, r, 14.0);
        let hovered = hit.hovered();
        if s.hit(hit, Act::Moves) {
            s.settings.moves_open = !open;
        }
        let p = ui.painter();
        p.text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, t.moves, bold(17.0), TEXT);
        let (word, color) = (if open { t.hide } else { t.show }, if hovered { GOLD } else { MUTED });
        p.text(r.right_center() - vec2(16.0, 0.0), Align2::RIGHT_CENTER, word, bold(14.0), color);
        if !open {
            if let Some(step) = s.table.tree().step(s.table.at) {
                let x = r.min.x + 90.0;
                let place = Rect::from_min_max(pos2(x, r.min.y), r.max);
                moves::draw_move(ui, icons, step, &step.san, None, place, TEXT);
            }
            return;
        }
        opening(ui, s.table.tree(), s.table.at);
        let list =
            moves::List { tree: s.table.tree(), at: s.table.at, icons, times: false, height, empty: t.white_starts };
        if let Some(id) = list.show(ui) {
            s.table.go(id);
        }
    });
}

/// Questions and news that need attention, and the result at the end.
fn banner(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let gold = || panel().stroke(Stroke::new(1.5, GOLD));
    if let Some(e) = s.table.game.ending() {
        // The result waits until the finale has been played.
        if s.theatre.busy() {
            return;
        }
        gold().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t.ending(e, |c| s.name(c))).font(head(24.0)).color(GOLD));
            ui.horizontal_wrapped(|ui| {
                if s.table.far() {
                    far_rematch(ui, s);
                } else if s.hit(primary(ui, t.rematch), Act::Rematch) {
                    rematch(s);
                }
                if s.hit(ui.button(t.look_at_game), Act::Look) {
                    study_this(s);
                }
            });
        });
        return;
    }
    if s.link.their_time_is_up && primary(ui, t.claim_win).clicked() {
        s.link.claim_time();
    }
    if s.table.asked_take_back {
        let name = s.name(!s.table.me());
        gold().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(strong(fill(t.asks_take_back, &[&name])));
            ui.horizontal(|ui| {
                if s.hit(primary(ui, t.accept), Act::Yes) {
                    s.table.answer_take_back(true);
                }
                if s.hit(ui.button(t.decline), Act::No) {
                    s.table.answer_take_back(false);
                }
            });
        });
    }
    let (me, shared) = (s.table.me(), s.table.shared());
    if s.table.far() && s.table.game.offer() == Some(me) {
        ui.label(small(t.draw_offered));
    }
    if s.table.waiting_take_back {
        ui.label(small(t.waiting_take_back));
    }
    if let Some(side) = s.table.game.offer().filter(|&by| shared || by != me) {
        gold().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(strong(fill(t.offers_draw, &[&s.name(side)])));
            ui.horizontal(|ui| {
                if s.hit(primary(ui, t.accept), Act::Yes) {
                    s.table.answer_draw(true);
                }
                if s.hit(ui.button(t.decline), Act::No) {
                    s.table.answer_draw(false);
                }
            });
        });
    }
}

/// The finished game stays on the table and can be walked through.
pub fn study_this(s: &mut Shared) {
    let file = s.table.file.clone();
    let document = s.table.document(true);
    s.open(document, file);
}

/// Another game with the same player, if both want it.
fn far_rematch(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let Some(them) = s.link.opponent().cloned() else { return };
    if s.link.they_ask_rematch {
        ui.label(text(fill(t.wants_rematch, &[&them.name])));
    }
    if s.link.we_ask_rematch {
        ui.label(text(t.rematch_asked));
    } else if s.hit(primary(ui, t.rematch), Act::Rematch) {
        s.link.rematch();
    }
}

fn rematch(s: &mut Shared) {
    // The colours change, the people stay.
    let info = &s.table.game.info;
    let names = [info.black.clone(), info.white.clone()];
    let [a, b] = s.table.seats;
    let start = if s.settings.chess960 { s.chosen_start() } else { s.table.tree().start() };
    let control = s.table.game.control;
    s.table.start(start, control, names, [b, a]);
    s.begin();
}

fn actions(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    if !s.table.playing() {
        return;
    }
    section(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let count = s.table.take_back_count();
            let can = count > 0 && !s.table.waiting_take_back;
            if s.hit(ui.add_enabled(can, egui::Button::new(t.take_back)), Act::TakeBack) {
                s.table.ask_take_back();
            }
            let claim = s.table.game.claimable().is_some() && s.table.my_turn();
            let label = if claim { t.claim_draw } else { t.offer_draw };
            let can = !s.table.game.is_empty() && s.table.game.offer().is_none();
            if s.hit(ui.add_enabled(claim || can, egui::Button::new(label)), Act::Draw) {
                s.table.offer_draw();
            }
            if s.hit(ui.button(t.resign), Act::Resign) {
                s.nav.dialog = Some(Dialog::Resign);
            }
            if !s.table.far() {
                let waiting = s.helper.hint_for.is_some();
                let can = s.table.my_turn() && !waiting;
                if s.hit(ui.add_enabled(can, egui::Button::new(t.hint)), Act::Hint) {
                    let s = &mut *s;
                    s.helper.ask_hint(&s.table, &s.settings, &s.waker);
                }
            }
            if !s.table.far() && s.table.game.control.is_some() {
                let label = if s.table.paused { t.go_on_short } else { t.pause };
                if s.hit(ui.button(label), Act::Pause) {
                    s.table.paused = !s.table.paused;
                }
            }
        });
        if s.table.paused {
            ui.label(text(t.paused));
        }
        type_a_move(ui, s);
    });
}

/// Moves can also be typed (D-020: in both notations).
pub fn type_a_move(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let width = ui.available_width();
    let mut typed = std::mem::take(&mut s.nav.typed);
    let r = field(ui, &mut typed, t.type_move, width);
    if s.called(Act::Write).is_some() {
        r.request_focus();
    }
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !typed.trim().is_empty() {
        let now = s.now();
        if s.table.type_move(typed.trim(), now) {
            typed.clear();
        } else {
            s.nav.note(t.not_a_move, now);
        }
        r.request_focus();
    }
    s.nav.typed = typed;
}
