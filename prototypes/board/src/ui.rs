// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything around the board, drawn with egui.
use bevy::{prelude::{Camera, GlobalTransform, Local, Rect as Area, ResMut, Result, Single, With, vec3}, math::Vec2 as V2};
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Panel, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, UiBuilder, pos2, vec2};
use shakmaty::{Color as Side, Position, Role};

use crate::{BoardCamera, Match, View, drama::{Captures, Theatre}, pieces};

const BG: Color32 = Color32::from_rgb(0x14, 0x21, 0x3A);
const PANEL: Color32 = Color32::from_rgb(0x1E, 0x2F, 0x4F);
const RAISED: Color32 = Color32::from_rgb(0x2A, 0x3E, 0x63);
const LINE: Color32 = Color32::from_rgb(0x3D, 0x54, 0x83);
const TEXT: Color32 = Color32::from_rgb(0xF4, 0xF7, 0xFB);
const MUTED: Color32 = Color32::from_rgb(0xB9, 0xC7, 0xDC);
const LIGHT: Color32 = Color32::from_rgb(0xFF, 0xC2, 0x47);
const NOW: Color32 = Color32::from_rgb(0xFF, 0xDC, 0x93);

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
fn head(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("head".into()))
}

fn theme(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let figtree: &[u8] = include_bytes!("../assets/fonts/Figtree-var.ttf");
    let bricolage: &[u8] = include_bytes!("../assets/fonts/Bricolage-var.ttf");
    let fallback = f.families[&FontFamily::Proportional].clone();
    for (name, bytes, weight, family) in [
        ("figtree", figtree, 450.0, FontFamily::Proportional),
        ("figtree-bold", figtree, 700.0, FontFamily::Name("bold".into())),
        ("bricolage", bricolage, 800.0, FontFamily::Name("head".into())),
    ] {
        let mut d = egui::FontData::from_static(bytes);
        d.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", weight)]);
        f.font_data.insert(name.into(), d.into());
        let mut list = vec![name.to_owned()];
        list.extend(fallback.iter().cloned());
        f.families.insert(family, list);
    }
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        for (_, f) in s.text_styles.iter_mut() {
            f.size = 16.0;
        }
        s.spacing.item_spacing = vec2(10.0, 10.0);
        s.spacing.button_padding = vec2(16.0, 10.0);
        s.spacing.interact_size.y = 44.0;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.selection.bg_fill = LIGHT;
        v.selection.stroke = Stroke::new(1.0, BG);
        let w = &mut v.widgets;
        for (x, fill, line) in [(&mut w.inactive, RAISED, LINE), (&mut w.hovered, LINE, MUTED), (&mut w.active, LINE, LIGHT), (&mut w.open, RAISED, LINE), (&mut w.noninteractive, PANEL, RAISED)] {
            x.bg_fill = fill;
            x.weak_bg_fill = fill;
            x.bg_stroke = Stroke::new(1.0, line);
            x.fg_stroke = Stroke::new(1.5, TEXT);
            x.corner_radius = CornerRadius::same(10);
            x.expansion = 0.0;
        }
    });
}

pub struct Icons(Vec<TextureHandle>);

impl Icons {
    fn load(ctx: &egui::Context) -> Self {
        Self(Side::ALL.into_iter().flat_map(|s| Role::ALL.map(|r| (s, r))).map(|(s, r)| {
            let m = pieces::symbol(r, s, 96, true);
            ctx.load_texture(format!("{s:?}{r:?}"), egui::ColorImage::from_rgba_premultiplied([96, 96], m.data()), egui::TextureOptions::LINEAR)
        }).collect())
    }
    fn paint(&self, ui: &Ui, side: Side, role: Role, at: Rect) {
        let i = Side::ALL.iter().position(|s| *s == side).unwrap_or(0) * 6 + Role::ALL.iter().position(|r| *r == role).unwrap_or(0);
        ui.painter().image(self.0[i].id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// Two or more choices next to each other, one of them lit.
fn choice(ui: &mut Ui, options: &[(&str, bool)]) -> Option<usize> {
    let mut hit = None;
    Frame::NONE.fill(PANEL).corner_radius(12).inner_margin(4).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 36.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding.y = 4.0;
            // Inside a row that grows from the right, the last choice has to be added first.
            let mut order: Vec<usize> = (0..options.len()).collect();
            if ui.layout().prefer_right_to_left() {
                order.reverse();
            }
            for i in order {
                let (label, on) = &options[i];
                let b = egui::Button::new(RichText::new(*label).font(bold(15.0)).color(if *on { BG } else { TEXT })).fill(if *on { LIGHT } else { PANEL }).stroke(Stroke::NONE).min_size(vec2(60.0, 36.0));
                if ui.add(b).clicked() {
                    hit = Some(i);
                }
            }
        });
    });
    hit
}

pub fn draw(
    mut contexts: EguiContexts,
    mut game: ResMut<Match>,
    mut view: ResMut<View>,
    mut theatre: ResMut<Theatre>,
    camera: Single<(&Camera, &GlobalTransform), With<BoardCamera>>,
    mut icons: Local<Option<Icons>>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    if icons.is_none() {
        theme(&ctx);
        *icons = Some(Icons::load(&ctx));
        return Ok(()); // New fonts are ready in the next frame.
    }
    let icons = icons.as_ref().expect("loaded above");
    let mut root = Ui::new(ctx.clone(), "root".into(), UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    let plain = Frame::NONE; // The scene fills the window, so the stage light shines under the panels.

    Panel::top("title").resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(24, 8))).show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Pawntale").font(head(24.0)).color(LIGHT));
            ui.add_space(12.0);
            ui.label(RichText::new("Ema and Jonas").font(head(20.0)).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Turn board").clicked() {
                    view.yaw_to += std::f32::consts::PI;
                }
                let d3 = view.tilt_to > 0.5;
                if let Some(i) = choice(ui, &[("2D", !d3), ("3D", d3)]) {
                    view.tilt_to = i as f32;
                }
            });
        });
    });
    Panel::right("side").exact_size(440.0).resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin { left: 8, right: 24, top: 8, bottom: 24 })).show(&mut root, |ui| {
        moves(ui, &game, &mut view, icons);
        Frame::NONE.fill(PANEL).corner_radius(14).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if ui.add_enabled(!game.records.is_empty(), egui::Button::new("Take back")).clicked() {
                game.take_back();
            }
            if ui.button("New game").clicked() {
                game.restart();
            }
        });
        ui.scope(|ui| {
            ui.spacing_mut().icon_width = 24.0;
            ui.spacing_mut().icon_width_inner = 14.0;
            let w = &mut ui.visuals_mut().widgets;
            for x in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                x.corner_radius = CornerRadius::same(6);
                x.bg_stroke = Stroke::new(1.5, MUTED);
                x.fg_stroke = Stroke::new(2.5, LIGHT);
            }
            ui.checkbox(&mut view.auto_turn, RichText::new("Turn the board after each move").color(TEXT));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Captures").color(TEXT));
            let all = [Captures::Plain, Captures::Short, Captures::Full];
            if let Some(i) = choice(ui, &all.map(|c| (match c { Captures::Plain => "Plain", Captures::Short => "Short", Captures::Full => "Full" }, c == theatre.captures))) {
                theatre.captures = all[i];
            }
            ui.label(RichText::new("Click to skip").size(13.0).color(MUTED));
        });
        });
        if let Some(t) = result(&game) {
            ui.label(RichText::new(t).font(head(26.0)).color(LIGHT));
        }
    });
    // The player at the bottom is the one the board faces.
    let near = view.near();
    Panel::top("far").exact_size(60.0).resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(24, 4))).show(&mut root, |ui| player(ui, &game, !near, icons));
    Panel::bottom("near").exact_size(68.0).resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin { left: 24, right: 24, top: 4, bottom: 12 })).show(&mut root, |ui| player(ui, &game, near, icons));

    let r = root.available_rect_before_wrap();
    view.area = Area { min: V2::new(r.min.x, r.min.y), max: V2::new(r.max.x, r.max.y) };
    // Coordinates are written on the frame of the board and always stay upright.
    let flip = if near == Side::White { 1.0 } else { -1.0 };
    for i in 0..8 {
        let x = i as f32 - 3.5;
        for (p, t) in [(vec3(x, 0.0, 4.2 * flip), (b'A' + i) as char), (vec3(-4.2 * flip, 0.0, -x), (b'1' + i) as char)] {
            if let Ok(s) = camera.0.world_to_viewport(camera.1, p) {
                root.painter().text(Pos2::new(s.x, s.y), Align2::CENTER_CENTER, t, bold(13.0), MUTED.gamma_multiply((1.0 - 3.0 * view.focus - 3.0 * (view.yaw - view.yaw_to).abs()).max(0.0)));
            }
        }
    }
    Ok(())
}

fn result(g: &Match) -> Option<&'static str> {
    let p = g.now();
    Some(match (p.is_checkmate(), p.turn()) {
        (true, Side::Black) => "White wins by checkmate",
        (true, Side::White) => "Black wins by checkmate",
        _ if p.is_stalemate() => "Draw by stalemate",
        _ if p.is_insufficient_material() => "Draw, not enough pieces",
        _ => return None,
    })
}

fn player(ui: &mut Ui, g: &Match, side: Side, icons: &Icons) {
    let i = usize::from(side.is_black());
    let turn = g.now().turn() == side && !g.now().is_game_over();
    let r = ui.available_rect_before_wrap();
    // Pieces this player has captured, worth most first.
    let start = shakmaty::Chess::default();
    let count = |b: &shakmaty::Board, role| (b.by_color(!side) & b.by_role(role)).count();
    let taken = [Role::Queen, Role::Rook, Role::Bishop, Role::Knight, Role::Pawn].map(|role| (role, count(start.board(), role).saturating_sub(count(g.now().board(), role))));
    let width = 17.0 * taken.iter().map(|t| t.1).sum::<usize>() as f32;
    // During a scene the board can reach under the names, so they stand on a plate of their own.
    // Gold means "to move" everywhere: the outline, the label and the clock.
    let plate = Rect::from_min_max(pos2(r.min.x - 10.0, r.center().y - 27.0), pos2(r.min.x + f32::max(256.0, 66.0 + width), r.center().y + 27.0));
    ui.painter().rect_filled(plate, 12.0, if turn { RAISED } else { PANEL.gamma_multiply(0.9) });
    if turn {
        ui.painter().rect_stroke(plate, 12.0, Stroke::new(2.5, LIGHT), egui::StrokeKind::Inside);
        let text = ui.painter().layout_no_wrap(format!("{side:?} to move"), bold(14.0), BG);
        let tag = Rect::from_min_size(pos2(plate.max.x - text.size().x - 28.0, r.center().y - 21.0), text.size() + vec2(18.0, 5.0));
        ui.painter().rect_filled(tag, 7.0, LIGHT);
        ui.painter().galley(tag.min + vec2(9.0, 2.5), text, BG);
    }
    icons.paint(ui, side, Role::King, Rect::from_min_size(pos2(r.min.x, r.center().y - 21.0), vec2(42.0, 42.0)));
    let p = ui.painter();
    p.text(pos2(r.min.x + 52.0, r.center().y - 11.0), Align2::LEFT_CENTER, ["Ema", "Jonas"][i], bold(18.0), if turn { TEXT } else { MUTED });
    let mut x = r.min.x + 52.0;
    for role in taken.into_iter().flat_map(|(role, n)| std::iter::repeat_n(role, n)) {
        icons.paint(ui, !side, role, Rect::from_center_size(pos2(x + 9.0, r.center().y + 12.0), vec2(21.0, 21.0)));
        x += 17.0;
    }
    let left = g.clock[i].ceil() as u32;
    let c = Rect::from_min_size(pos2(r.max.x - 104.0, r.center().y - 22.0), vec2(104.0, 44.0));
    ui.painter().rect_filled(c, 10.0, if turn { LIGHT } else { PANEL });
    ui.painter().text(c.center(), Align2::CENTER_CENTER, format!("{}:{:02}", left / 60, left % 60), head(26.0), if turn { BG } else { TEXT });
}

fn moves(ui: &mut Ui, g: &Match, view: &mut View, icons: &Icons) {
    Frame::NONE.fill(PANEL).corner_radius(14).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, "Moves"));
        if hit.clicked() {
            view.moves_open = !view.moves_open;
        }
        let p = ui.painter();
        p.text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, "Moves", bold(17.0), TEXT);
        p.text(r.right_center() - vec2(16.0, 0.0), Align2::RIGHT_CENTER, if view.moves_open { "Hide" } else { "Show" }, bold(14.0), if hit.hovered() { LIGHT } else { MUTED });
        if !view.moves_open {
            if let Some(m) = g.records.last() {
                cell(ui, m, icons, r.min.x + 110.0, r, TEXT);
            }
            return;
        }
        egui::ScrollArea::vertical().max_height(12.0 * 32.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
            if g.records.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
                ui.painter().text(r.left_top() + vec2(16.0, 10.0), Align2::LEFT_TOP, "White starts. Click a piece to see its moves.", FontId::proportional(15.0), MUTED);
            }
            for (n, pair) in g.records.chunks(2).enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                ui.painter().hline(r.x_range(), r.min.y, Stroke::new(1.0, RAISED));
                ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, n + 1, bold(14.0), MUTED);
                let w = (r.width() - 48.0) / 2.0;
                for (i, m) in pair.iter().enumerate() {
                    let x = r.min.x + 44.0 + w * i as f32;
                    let last = n * 2 + i + 1 == g.records.len();
                    if last {
                        ui.painter().rect_filled(Rect::from_min_size(pos2(x, r.min.y + 2.0), vec2(w, 28.0)), 6.0, NOW);
                    }
                    cell(ui, m, icons, x + 6.0, r, if last { BG } else { TEXT });
                }
            }
        });
    });
}

/// One move in both notations: the piece with its squares, then the standard form.
fn cell(ui: &Ui, m: &crate::Record, icons: &Icons, x: f32, r: Rect, color: Color32) {
    icons.paint(ui, m.side, m.role, Rect::from_center_size(pos2(x + 11.0, r.center().y), vec2(23.0, 23.0)));
    // Letters have different widths, so each part has its own column and the arrows stay in line.
    for (dx, align, text) in [
        (26.0, Align2::LEFT_CENTER, m.from.to_string().to_uppercase()),
        (59.0, Align2::CENTER_CENTER, "→".to_owned()),
        (71.0, Align2::LEFT_CENTER, m.to.to_string().to_uppercase()),
    ] {
        ui.painter().text(pos2(x + dx, r.center().y), align, text, FontId::proportional(15.0), color);
    }
    ui.painter().text(pos2(x + 108.0, r.center().y), Align2::LEFT_CENTER, &m.san, bold(15.0), color);
}
