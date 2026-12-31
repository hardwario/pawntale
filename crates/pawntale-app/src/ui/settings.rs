// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! All settings in one place (principle 1 of the vision).
use bevy::prelude::Color;
use bevy_egui::egui::{self, Color32, Frame, Margin, Sense, Slider, Stroke, Ui, vec2};

use super::{Screen, Shared, cover, keys::Act, look::*, maker, sound, top_bar};
use crate::{
    board::sample,
    files::Ask,
    place,
    settings::{BoardTheme, Captures, Cast},
    texts::Language,
};

pub fn draw(root: &mut Ui, s: &mut Shared) {
    let t = s.t();
    cover(root);
    top_bar(root, s, t.settings, |_, _| {});
    let frame = Frame::NONE.inner_margin(Margin::symmetric(EDGE, 4));
    egui::CentralPanel::default().frame(frame).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let width = ui.available_width();
            let two = width > 860.0;
            if two {
                ui.columns(2, |c| {
                    // Columns stretch their texts, which leaves holes between the words.
                    let straight = egui::Layout::top_down(egui::Align::Min);
                    c[0].with_layout(straight, |ui| left(ui, s));
                    c[1].with_layout(straight, |ui| right(ui, s));
                });
            } else {
                left(ui, s);
                right(ui, s);
            }
            ui.add_space(16.0);
            follow_focus(ui);
            scroll_keys(ui);
        });
    });
}

fn left(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        ui.label(strong(t.set_captures));
        captures(ui, s, None);
        if s.settings.captures != Captures::Plain {
            ui.label(text(t.set_cast));
            cast(ui, s);
        }
        ui.label(small(t.set_captures_more));
        if s.hit(ui.button(t.show_preview), Act::Look) {
            s.go(Screen::Scenes);
        }
    });
    section(ui, |ui| {
        ui.label(strong(t.set_players));
        ui.label(small(t.your_name));
        let width = ui.available_width();
        field(ui, &mut s.settings.name, t.your_name, width);
        ui.label(small(t.set_guest));
        field(ui, &mut s.settings.guest, t.set_guest, width);
        toggle(ui, &mut s.settings.child, t.set_child);
        ui.label(small(t.set_child_more));
    });
    section(ui, |ui| {
        ui.label(strong(t.set_board));
        toggle(ui, &mut s.settings.turn_board, t.set_turn);
        toggle(ui, &mut s.settings.start_in_3d, t.set_3d);
        toggle(ui, &mut s.settings.show_moves, t.set_show_moves);
        toggle(ui, &mut s.settings.coordinates, t.set_coordinates);
        toggle(ui, &mut s.settings.premoves, t.set_premoves);
        ui.label(small(t.set_premoves_more));
        ui.label(text(t.set_colours));
        ui.horizontal_wrapped(|ui| {
            let names = [
                (BoardTheme::Night, t.theme_night),
                (BoardTheme::Wood, t.theme_wood),
                (BoardTheme::Meadow, t.theme_meadow),
                (BoardTheme::Contrast, t.theme_contrast),
            ];
            for (theme, name) in names {
                if swatch(ui, theme, name, s.settings.theme == theme).clicked() {
                    s.settings.theme = theme;
                }
            }
        });
    });
}

/// How captures are shown.
pub fn captures(ui: &mut Ui, s: &mut Shared, label: Option<&str>) {
    let t = s.t();
    let all = [(Captures::Plain, t.cap_plain), (Captures::Quick, t.cap_quick), (Captures::Cinema, t.cap_cinema)];
    let shown = all.map(|(c, name)| (name, s.settings.captures == c));
    let hit = match label {
        Some(label) => labelled_choice(ui, label, &shown),
        None => choice(ui, &shown),
    };
    if let Some(i) = hit {
        s.settings.captures = all[i].0;
    }
}

/// Who plays in the scenes.
pub fn cast(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let all = Cast::ALL.map(|c| {
        let name = match c {
            Cast::Knights => t.cast_knights,
            Cast::Samurai => t.cast_samurai,
            Cast::Vikings => t.cast_vikings,
            Cast::Robots => t.cast_robots,
            Cast::Legends => t.cast_legends,
        };
        (name.to_owned(), c == s.settings.cast)
    });
    if let Some(i) = chips(ui, &all) {
        s.settings.cast = Cast::ALL[i];
        // The one that is lit already is shown again.
        s.nav.shown_again += 1;
    }
}

fn right(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        ui.label(strong(t.set_language));
        let all = Language::ALL.map(|l| (l.name(), l == s.settings.language));
        if let Some(i) = choice(ui, &all) {
            s.settings.language = Language::ALL[i];
        }
    });
    sound::section(ui, s);
    section(ui, |ui| {
        ui.label(strong(t.set_access));
        toggle(ui, &mut s.settings.clear_marks, t.set_marks);
        toggle(ui, &mut s.settings.calm, t.set_calm);
        toggle(ui, &mut s.settings.letter_keys, t.set_letters);
        ui.label(text(t.set_size));
        // Changing the size while dragging would move the slider away from the pointer.
        let id = ui.id().with("zoom");
        let mut zoom = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(s.settings.zoom * 100.0);
        ui.spacing_mut().slider_width = (ui.available_width() - 90.0).min(300.0);
        let r = ui.add(Slider::new(&mut zoom, 80.0..=180.0).step_by(5.0).fixed_decimals(0).suffix(" %"));
        if r.dragged() {
            ui.data_mut(|d| d.insert_temp(id, zoom));
        } else {
            ui.data_mut(|d| d.remove::<f32>(id));
            s.settings.zoom = (zoom / 100.0).clamp(0.8, 1.8);
        }
    });
    section(ui, |ui| {
        ui.label(strong(t.set_network));
        toggle(ui, &mut s.settings.visible_nearby, t.set_visible);
        toggle(ui, &mut s.settings.reachable, t.set_reachable);
        // A child is always hidden (D-038), so there is nothing to choose.
        if !s.settings.child {
            toggle(ui, &mut s.settings.hide_address, t.set_hide);
        }
        ui.label(small(t.set_hide_more));
        let page = match s.settings.language {
            Language::English => "https://pawntale.org/privacy/",
            Language::Czech => "https://pawntale.org/cs/soukromi/",
        };
        let link = ui.link(small(t.set_privacy).color(GOLD)).on_hover_cursor(egui::CursorIcon::PointingHand);
        if link.on_hover_text(small(page)).clicked() {
            place::browse(page);
        }
        if !s.settings.blocked.is_empty() {
            ui.label(strong(t.set_blocked));
            let mut gone = None;
            for (i, b) in s.settings.blocked.iter().enumerate() {
                row(
                    ui,
                    |ui| {
                        ui.label(text(&b.name));
                    },
                    |ui| {
                        if ui.button(small(t.unblock)).clicked() {
                            gone = Some(i);
                        }
                    },
                );
            }
            if let Some(i) = gone {
                s.settings.blocked.remove(i);
            }
        }
    });
    section(ui, |ui| {
        ui.label(strong(t.set_engine));
        ui.label(small(t.set_engine_more));
        let own = s.settings.engine.is_empty();
        ui.add(egui::Label::new(text(if own { t.set_engine_own } else { &s.settings.engine })).truncate());
        ui.horizontal_wrapped(|ui| {
            if ui.button(t.choose_other).clicked() {
                let waker = s.waker.clone();
                s.files.ask(Ask::ChooseEngine, "", &waker);
            }
            if !own && ui.button(t.use_own).clicked() {
                s.settings.engine.clear();
            }
        });
    });
    section(ui, |ui| {
        ui.label(strong(t.about));
        ui.label(text(format!("Pawntale {}", env!("CARGO_PKG_VERSION"))));
        ui.label(small(t.about_more));
        ui.label(small(t.about_thanks));
        maker::draw(ui, s);
    });
}

/// A small board in the colours of a theme.
fn swatch(ui: &mut Ui, theme: BoardTheme, name: &str, on: bool) -> egui::Response {
    let label = ui.painter().layout_no_wrap(name.to_owned(), bold(14.0), TEXT);
    let width = label.size().x.max(64.0) + 20.0;
    let (r, hit) = ui.allocate_exact_size(vec2(width, 96.0), Sense::click());
    hit.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
    let p = ui.painter();
    p.rect_filled(r, 10.0, if hit.hovered() { LINE } else { RAISED });
    if on {
        p.rect_stroke(r, 10.0, Stroke::new(2.5, GOLD), egui::StrokeKind::Inside);
    }
    let colours = sample(theme).map(paint);
    for i in 0..16 {
        let (x, y) = (i % 4, i / 4);
        let at = egui::pos2(r.center().x - 24.0 + 12.0 * x as f32, r.min.y + 12.0 + 12.0 * y as f32);
        p.rect_filled(egui::Rect::from_min_size(at, vec2(12.0, 12.0)), 0.0, colours[(x + y) % 2]);
    }
    p.galley(egui::pos2(r.center().x - label.size().x / 2.0, r.max.y - 28.0), label, TEXT);
    focus_ring(ui, &hit, r, 10.0);
    hit
}

fn paint(c: Color) -> Color32 {
    let c = c.to_srgba();
    Color32::from_rgb((c.red * 255.0) as u8, (c.green * 255.0) as u8, (c.blue * 255.0) as u8)
}
