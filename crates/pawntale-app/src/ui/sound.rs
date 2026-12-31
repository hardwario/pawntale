// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Music and sound effects: a button on every screen, the window behind it, and the same switches in the settings.
use bevy_egui::egui::{Slider, Stroke, Ui, WidgetInfo, vec2};

use super::{
    Dialog, Shared,
    keys::Act,
    look::{GOLD, MUTED, TEXT, row, small, strong, text, tile, title, toggle},
};

/// A small note. It is gold while there is music, and crossed out when everything is silent.
pub fn button(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let now = s.now();
    if s.called(Act::Music).is_some() {
        s.settings.music = !s.settings.music;
        s.nav.note(if s.settings.music { t.music_is_on } else { t.music_is_off }, now);
    }
    if s.called(Act::Effects).is_some() {
        s.settings.sound = !s.settings.sound;
        s.nav.note(if s.settings.sound { t.effects_are_on } else { t.effects_are_off }, now);
    }
    let (r, hit) = tile(ui, 44.0, t.set_sound);
    let (p, c) = (ui.painter(), r.center());
    let color = match (s.settings.music, s.settings.sound) {
        (true, _) => GOLD,
        (false, true) => TEXT,
        (false, false) => MUTED,
    };
    let pen = Stroke::new(2.0, color);
    for x in [-6.0, 6.0] {
        p.circle_filled(c + vec2(x - 2.4, 7.0), 3.4, color);
        p.line_segment([c + vec2(x, 7.0), c + vec2(x, -8.0)], pen);
    }
    p.line_segment([c + vec2(-6.9, -8.0), c + vec2(6.9, -8.0)], Stroke::new(4.0, color));
    if !s.settings.music && !s.settings.sound {
        p.line_segment([c + vec2(-11.0, -11.0), c + vec2(11.0, 11.0)], Stroke::new(2.4, TEXT));
    }
    if hit.on_hover_text(small(t.set_sound)).clicked() {
        s.nav.dialog = Some(Dialog::Sound);
    }
}

/// Both switches, each with its volume.
pub fn switches(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    let width = (ui.available_width() - 90.0).min(300.0);
    let set = &mut *s.settings;
    for (on, volume, name, how_loud, more) in [
        (&mut set.music, &mut set.music_volume, t.set_music, t.music_volume, Some(t.set_music_more)),
        (&mut set.sound, &mut set.sound_volume, t.set_effects, t.effects_volume, None),
    ] {
        toggle(ui, on, name);
        if let Some(more) = more {
            ui.label(small(more));
        }
        if *on {
            ui.spacing_mut().slider_width = width;
            let mut percent = *volume * 100.0;
            let slider = Slider::new(&mut percent, 10.0..=100.0).step_by(5.0).fixed_decimals(0).suffix(" %");
            let r = ui.add(slider);
            r.widget_info(|| WidgetInfo::slider(true, f64::from(percent), how_loud));
            if r.changed() {
                *volume = percent / 100.0;
            }
        }
        ui.add_space(6.0);
    }
    if s.settings.sound {
        toggle(ui, &mut s.settings.voices, t.set_voices);
    }
}

pub fn window(ui: &mut Ui, s: &mut Shared) {
    let t = s.t();
    row(
        ui,
        |ui| {
            ui.label(title(t.set_sound));
        },
        |ui| {
            if ui.button(text(t.close)).clicked() {
                s.nav.dialog = None;
            }
        },
    );
    switches(ui, s);
}

pub fn section(ui: &mut Ui, s: &mut Shared) {
    super::look::section(ui, |ui| {
        ui.label(strong(s.t().set_sound));
        switches(ui, s);
    });
}
