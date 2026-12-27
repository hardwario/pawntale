// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding somebody at another computer: nearby, or far away with an invitation.
use std::time::Duration;

use bevy_egui::egui::{self, Color32, Frame, Margin, Rect, RichText, Sense, Ui, vec2};
use pawntale_core::shakmaty::Color as Side;
use pawntale_net::{PeerId, Presence, Terms, parse_invitation};
use qrcodegen::{QrCode, QrCodeEcc};

use super::{Dialog, Shared, cover, dialogs, keys::Act, look::*, top_bar};
use crate::{
    link::{Meeting, my_name, shown},
    settings::{Captures, Side as Seating},
    texts::fill,
};

fn terms(s: &Shared) -> Terms {
    let inviter = match s.settings.side {
        Seating::White => Side::White,
        Seating::Black => Side::Black,
        Seating::Random => Side::from_white(super::chance().is_multiple_of(2)),
    };
    Terms { control: s.settings.control, inviter, start: s.chosen_start() }
}

pub fn draw(root: &mut Ui, s: &mut Shared) {
    let t = s.t();
    cover(root);
    let visible = s.settings.visible_nearby;
    top_bar(root, s, t.invite_someone, |ui, s| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let shown = if visible { my_name(&s.settings) } else { String::new() };
        ui.label(strong(shown));
        ui.label(small(if visible { t.visible_as } else { t.not_visible }));
    });
    let frame = Frame::NONE.inner_margin(Margin::symmetric(EDGE, 4));
    egui::CentralPanel::default().frame(frame).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            choices(ui, s);
            if ui.available_width() > 860.0 {
                ui.columns(2, |c| {
                    let straight = egui::Layout::top_down(egui::Align::Min);
                    c[0].with_layout(straight, |ui| nearby(ui, s));
                    c[1].with_layout(straight, |ui| {
                        far(ui, s);
                        before(ui, s);
                    });
                });
            } else {
                nearby(ui, s);
                far(ui, s);
                before(ui, s);
            }
            follow_focus(ui);
            scroll_keys(ui);
        });
    });
}

/// Name, clock, colour and captures in one bar.
fn choices(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(t.your_name));
            field(ui, &mut s.settings.name, t.player, 180.0);
            ui.add_space(12.0);
            ui.label(small(t.clock_label));
            ui.label(strong(t.control(s.settings.control)));
            if quiet(ui, t.change).clicked() {
                s.nav.dialog = Some(Dialog::Terms);
            }
            ui.add_space(12.0);
            ui.label(small(t.your_colour));
            let all = [(Seating::White, t.white), (Seating::Random, t.random), (Seating::Black, t.black)];
            if let Some(i) = choice(ui, &all.map(|(c, name)| (name, s.settings.side == c))) {
                s.settings.side = all[i].0;
            }
            ui.add_space(12.0);
            ui.label(small(t.captures));
            let all = [(Captures::Plain, t.cap_plain), (Captures::Short, t.cap_short), (Captures::Full, t.cap_full)];
            if let Some(i) = choice(ui, &all.map(|(c, name)| (name, s.settings.captures == c))) {
                s.settings.captures = all[i].0;
            }
        });
    });
}

/// One player in a list, with a button. The sign is a full circle for whoever is there and an empty one for others.
fn person(ui: &mut Ui, name: &str, sign: (Color32, bool), more: &str, button: &str, on: bool) -> bool {
    let mut hit = false;
    Frame::NONE.fill(RAISED).corner_radius(12).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
        row(
            ui,
            |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(egui::Label::new(strong(name)).truncate());
                    // Otherwise the line would be as high as a button.
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let (r, _) = ui.allocate_exact_size(vec2(9.0, 18.0), Sense::hover());
                        let (color, full) = sign;
                        if full {
                            ui.painter().circle_filled(r.center(), 4.5, color);
                        } else {
                            ui.painter().circle_stroke(r.center(), 3.5, egui::Stroke::new(1.5, color));
                        }
                        ui.label(small(more));
                    });
                });
            },
            |ui| {
                ui.add_enabled_ui(on, |ui| hit = primary(ui, button).clicked());
            },
        );
    });
    hit
}

fn nearby(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        ui.label(title(t.near_title));
        ui.label(small(t.near_more));
        toggle(ui, &mut s.settings.visible_nearby, t.set_visible);
        if s.link.no_nearby {
            ui.label(text(t.no_network));
            return;
        }
        if !s.settings.visible_nearby {
            return;
        }
        let free = s.link.meeting == Meeting::None;
        for n in s.link.neighbours.clone() {
            let (sign, more, label) =
                if n.busy { (GOLD, t.playing_now, t.busy) } else { (GREEN, t.ready_to_play, t.invite) };
            if person(ui, &n.name, (sign, true), more, label, free && !n.busy) {
                let terms = terms(s);
                s.link.call(n.peer, n.name, terms);
            }
        }
        ui.horizontal(|ui| {
            dots(ui, MUTED);
            ui.label(small(t.looking));
        });
        if s.link.alone.is_some_and(|since| s.now().saturating_sub(since) > Duration::from_secs(15)) {
            let system = match std::env::consts::OS {
                "macos" => t.nobody_mac,
                "windows" => t.nobody_windows,
                _ => "",
            };
            ui.label(small(format!("{} {system}", t.nobody_here)));
        }
    });
}

fn far(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    section(ui, |ui| {
        ui.label(title(t.far_title));
        match s.link.meeting.clone() {
            Meeting::Preparing => {
                ui.horizontal(|ui| {
                    dots(ui, GOLD);
                    ui.label(text(t.creating));
                });
                if ui.button(t.cancel).clicked() {
                    s.link.cancel();
                }
            }
            Meeting::Waiting(invitation) => {
                let code = invitation.to_string();
                ui.label(small(t.far_more));
                let shown = Frame::NONE.fill(BG).corner_radius(10).inner_margin(12);
                shown
                    .show(ui, |ui| ui.add(egui::Label::new(RichText::new(&code).font(plain(14.0)).color(TEXT)).wrap()));
                ui.horizontal(|ui| {
                    if primary(ui, t.copy).clicked() {
                        ui.ctx().copy_text(code.clone());
                        let now = s.now();
                        s.nav.note(t.copied, now);
                    }
                    if ui.button(t.cancel).clicked() {
                        s.link.cancel();
                    }
                });
                ui.horizontal(|ui| {
                    picture(ui, &code);
                    ui.vertical(|ui| {
                        ui.label(small(t.scan));
                    });
                });
            }
            other => {
                let free = other == Meeting::None && s.link.ready();
                ui.label(small(t.far_more));
                ui.add_enabled_ui(free, |ui| {
                    if primary(ui, t.create_invitation).clicked() {
                        let terms = terms(s);
                        s.link.invite(terms);
                    }
                });
                ui.add_space(4.0);
                ui.label(strong(t.have_code));
                join(ui, s, free);
            }
        }
        let hidden = s.settings.hide_address || s.settings.child;
        ui.label(small(if hidden { t.relay_note } else { t.direct_note }));
    });
}

fn join(ui: &mut Ui, s: &mut Shared, free: bool) {
    let t = s.t();
    ui.horizontal(|ui| {
        let width = ui.available_width() - 120.0;
        long_field(ui, &mut s.nav.code, t.paste_code, width);
        let parsed = parse_invitation(&s.nav.code);
        ui.add_enabled_ui(free && parsed.is_ok(), |ui| {
            if primary(ui, t.join).clicked()
                && let Ok(i) = parsed
            {
                s.nav.code.clear();
                s.link.join(i);
            }
        });
    });
    if !s.nav.code.trim().is_empty() && parse_invitation(&s.nav.code).is_err() {
        ui.label(RichText::new(t.bad_code).font(plain(14.0)).color(RED));
    }
}

fn before(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    if s.settings.friends.is_empty() {
        return;
    }
    section(ui, |ui| {
        ui.label(strong(t.played_before));
        let free = s.link.meeting == Meeting::None && s.link.ready();
        for f in shown(&s.settings).to_vec() {
            let Ok(peer) = f.id.parse::<PeerId>() else { continue };
            // Somebody who does not answer may still be reached a moment later.
            let (sign, more, label) = match s.link.presence(peer) {
                Some(Presence::Here) => ((GREEN, true), t.online, t.invite),
                Some(Presence::Playing) => ((GOLD, true), t.playing_now, t.busy),
                Some(Presence::Away) => ((MUTED, false), t.not_online, t.invite),
                None => ((MUTED, false), "…", t.invite),
            };
            let busy = label == t.busy;
            if person(ui, &f.name, sign, more, label, free && !busy) {
                let terms = terms(s);
                s.link.call(peer, f.name, terms);
            }
        }
        toggle(ui, &mut s.settings.reachable, t.set_reachable);
    });
}

/// The invitation as a picture for a camera.
fn picture(ui: &mut Ui, code: &str) {
    let Ok(qr) = QrCode::encode_text(code, QrCodeEcc::Low) else { return };
    // Four free squares around it belong to the picture, otherwise cameras do not find it.
    let n = qr.size() + 8;
    let unit = (190.0 / n as f32).max(3.0);
    let (r, _) = ui.allocate_exact_size(vec2(unit * n as f32, unit * n as f32), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 6.0, Color32::WHITE);
    for y in 0..qr.size() {
        let mut x = 0;
        while x < qr.size() {
            let mut end = x;
            while end < qr.size() && qr.get_module(end, y) {
                end += 1;
            }
            if end > x {
                let from = r.min + vec2((x + 4) as f32, (y + 4) as f32) * unit;
                p.rect_filled(Rect::from_min_max(from, from + vec2((end - x) as f32, 1.0) * unit), 0.0, Color32::BLACK);
            }
            x = end + 1;
        }
    }
}

/// Windows on top of everything: somebody invites us, or we wait for an answer.
pub fn question(ctx: &egui::Context, s: &mut Shared) {
    let t = s.t();
    match s.link.meeting.clone() {
        Meeting::Invited { by, terms, me } => {
            let stays = dialog(ctx, 460.0, |ui| {
                ui.label(title(fill(t.invites_you, &[&by.name])));
                ui.label(text(t.control(terms.control)));
                ui.label(text(me.fold_wb(t.you_play_white, t.you_play_black)));
                if terms.start.mode.is_chess960() {
                    ui.label(text(t.chess960));
                }
                ui.horizontal(|ui| {
                    if s.hit(primary(ui, t.accept), Act::Yes) {
                        s.link.answer(true);
                    }
                    if s.hit(ui.button(t.decline), Act::No) {
                        s.link.answer(false);
                    }
                });
            });
            // A click next to the window is not an answer.
            let _ = stays;
        }
        Meeting::Calling(name) => waiting(ctx, s, &fill(t.calling, &[&name])),
        Meeting::Joining => waiting(ctx, s, t.creating),
        _ => {}
    }
}

fn waiting(ctx: &egui::Context, s: &mut Shared, what: &str) {
    let t = s.t();
    dialog(ctx, 420.0, |ui| {
        ui.horizontal(|ui| {
            dots(ui, GOLD);
            ui.label(title(what));
        });
        if ui.button(t.cancel).clicked() {
            s.link.cancel();
        }
    });
}

/// The choice of the clock and of the starting position for games with others.
pub fn terms_dialog(ui: &mut Ui, s: &mut Shared) {
    dialogs::time_choice(ui, s);
    dialogs::position_choice(ui, s);
    ui.add_space(6.0);
    if primary(ui, s.t().done).clicked() {
        s.nav.dialog = None;
    }
}
