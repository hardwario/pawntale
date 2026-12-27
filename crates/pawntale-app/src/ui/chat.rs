// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Talking with the player at the other computer.
use bevy_egui::egui::{self, Align2, Button, Frame, Key, Margin, RichText, Ui, WidgetInfo, WidgetType, vec2};
use pawntale_core::file::Speaker;
use pawntale_net::Say;

use super::{Dialog, Shared, keys::Act, look::*};
use crate::{emoji::EMOJI, texts::fill};

pub fn draw(ui: &mut Ui, s: &mut Shared, icons: &Icons, height: f32) {
    let t = s.t();
    let Some(them) = s.link.opponent().cloned() else { return };
    Frame::NONE.fill(PANEL).corner_radius(14).inner_margin(Margin { left: 16, right: 12, top: 8, bottom: 12 }).show(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let muted = s.link.muted;
            row(
                ui,
                |ui| {
                    ui.add(egui::Label::new(strong(fill(t.chat_with, &[&them.name]))).truncate());
                },
                |ui| {
                    ui.spacing_mut().button_padding.x = 8.0;
                    if quiet(ui, t.block).clicked() {
                        s.nav.dialog = Some(Dialog::Block);
                    }
                    if quiet(ui, if muted { t.unmute } else { t.mute }).clicked() {
                        s.link.mute(!muted);
                    }
                },
            );
            // Everything else has a fixed height, so the field for writing never moves away from the pointer.
            let rest = if s.link.phrases_only() { 158.0 } else { 180.0 };
            messages(ui, s, icons, (height - rest).max(60.0));
            ready_made(ui, s, icons);
            if s.link.phrases_only() {
                ui.label(small(t.phrases_only));
            } else {
                write(ui, s);
            }
        },
    );
}

fn messages(ui: &mut Ui, s: &Shared, icons: &Icons, height: f32) {
    let me = s.table.me().fold_wb(Speaker::White, Speaker::Black);
    let scroll = egui::ScrollArea::vertical().id_salt("chat").max_height(height).min_scrolled_height(height);
    scroll.auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
        for line in &s.table.chat {
            let mine = line.from == me;
            let layout = egui::Layout::top_down(if mine { egui::Align::Max } else { egui::Align::Min });
            ui.with_layout(layout, |ui| {
                if let Some(i) = EMOJI.iter().position(|e| *e == line.text) {
                    ui.add(icons.emoji(i, 40.0).alt_text(&line.text));
                    return;
                }
                let fill = if mine { LINE } else { RAISED };
                Frame::NONE.fill(fill).corner_radius(10).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() * 0.85);
                    ui.label(RichText::new(&line.text).font(plain(15.0)).color(TEXT));
                });
            });
        }
    });
}

/// Phrases that everybody sees in their own language, and pictures.
fn ready_made(ui: &mut Ui, s: &mut Shared, icons: &Icons) {
    let t = s.t();
    let mut say = None;
    let called = s.link.phrases_only() && s.called(Act::Chat).is_some();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let menu = ui.menu_button(text("Aa"), |ui| {
            for (i, phrase) in t.phrases().into_iter().enumerate() {
                if ui.button(text(phrase)).clicked() {
                    say = Some(Say::Phrase(i as u8));
                    ui.close();
                }
            }
        });
        menu.response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t.phrases));
        if called {
            menu.response.request_focus();
        }
        for i in 0..EMOJI.len() {
            if icons.emoji_button(ui, i).clicked() {
                say = Some(Say::Emoji(i as u8));
            }
        }
    });
    if let Some(say) = say {
        send(s, say);
    }
}

fn write(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    ui.horizontal(|ui| {
        let width = ui.available_width() - 86.0;
        let r = field(ui, &mut s.nav.message, t.message, width);
        if s.called(Act::Chat).is_some() {
            r.request_focus();
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let ready = !s.nav.message.trim().is_empty();
        let clicked = ui.add_enabled(ready, Button::new(text(t.send)).min_size(vec2(72.0, 44.0))).clicked();
        if ready && (enter || clicked) {
            let words = std::mem::take(&mut s.nav.message).trim().to_owned();
            send(s, Say::Text(words));
        }
        if enter {
            r.request_focus();
        }
    });
}

fn send(s: &mut Shared, say: Say) {
    let t = s.t();
    let s = &mut *s;
    s.link.say(say, &mut s.table, t);
}

/// The connection is lost: nobody's clock runs, and both programs keep trying.
pub fn lost(ctx: &egui::Context, s: &mut Shared, area: egui::Rect) {
    if !s.link.interrupted {
        return;
    }
    egui::Area::new("lost".into()).fixed_pos(area.center()).pivot(Align2::CENTER_CENTER).show(ctx, |ui| {
        panel().stroke(egui::Stroke::new(2.0, RED)).show(ui, |ui| {
            ui.set_max_width(380.0);
            ui.horizontal(|ui| {
                super::look::dots(ui, GOLD);
                ui.label(text(s.t().connection_lost));
            });
            // Nobody has to wait for ever.
            if ui.button(s.t().leave).clicked() {
                s.nav.dialog = Some(Dialog::Leave(super::Screen::Home));
            }
        });
    });
}
