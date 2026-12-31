// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How everything looks: colours, fonts and the parts that all screens are made of (D-037).
use bevy_egui::egui::{
    self, Align, Align2, Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Key, Layout, Margin, Rect, Response, RichText, Sense, Stroke, TextEdit, TextureHandle, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};
use pawntale_core::shakmaty::{Color as Side, Role};

use crate::{emoji, pieces};

pub const BG: Color32 = Color32::from_rgb(0x14, 0x21, 0x3A);
pub const PANEL: Color32 = Color32::from_rgb(0x1E, 0x2F, 0x4F);
pub const RAISED: Color32 = Color32::from_rgb(0x2A, 0x3E, 0x63);
pub const LINE: Color32 = Color32::from_rgb(0x3D, 0x54, 0x83);
pub const TEXT: Color32 = Color32::from_rgb(0xF4, 0xF7, 0xFB);
pub const MUTED: Color32 = Color32::from_rgb(0xB9, 0xC7, 0xDC);
pub const GOLD: Color32 = Color32::from_rgb(0xFF, 0xC2, 0x47);
pub const NOW: Color32 = Color32::from_rgb(0xFF, 0xDC, 0x93);
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x9E, 0x9E);
pub const GREEN: Color32 = Color32::from_rgb(0x9A, 0xE0, 0xB0);

/// The free space at the sides of the window. Everything begins at the same line, on every screen.
pub const EDGE: i8 = 20;

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn head(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("head".into()))
}
pub fn plain(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn theme(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let figtree: &[u8] = include_bytes!("../../../../assets/fonts/Figtree-var.ttf");
    let bricolage: &[u8] = include_bytes!("../../../../assets/fonts/Bricolage-var.ttf");
    let fallback = f.families[&FontFamily::Proportional].clone();
    for (name, bytes, weight, family) in [
        ("figtree", figtree, 450.0, FontFamily::Proportional),
        ("figtree-bold", figtree, 700.0, FontFamily::Name("bold".into())),
        ("bricolage", bricolage, 800.0, FontFamily::Name("head".into())),
    ] {
        let mut d = FontData::from_static(bytes);
        d.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", weight)]);
        f.font_data.insert(name.into(), d.into());
        let mut list = vec![name.to_owned()];
        list.extend(fallback.iter().cloned());
        f.families.insert(family, list);
    }
    ctx.set_fonts(f);
    // A button that is held down for long is pressed all the same. Small children do that, and slow computers too.
    ctx.options_mut(|o| o.input_options.max_click_duration = f64::INFINITY);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        for f in s.text_styles.values_mut() {
            f.size = 16.0;
        }
        s.spacing.item_spacing = vec2(10.0, 10.0);
        s.spacing.button_padding = vec2(16.0, 10.0);
        s.spacing.interact_size.y = 44.0;
        s.spacing.icon_width = 24.0;
        s.spacing.icon_width_inner = 14.0;
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.extreme_bg_color = BG;
        v.text_edit_bg_color = Some(BG);
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = GOLD.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.5, GOLD);
        let w = &mut v.widgets;
        for (x, fill, line) in [
            (&mut w.inactive, RAISED, LINE),
            (&mut w.hovered, LINE, MUTED),
            (&mut w.active, LINE, GOLD),
            (&mut w.open, RAISED, LINE),
            (&mut w.noninteractive, PANEL, RAISED),
        ] {
            x.bg_fill = fill;
            x.weak_bg_fill = fill;
            x.bg_stroke = Stroke::new(1.0, line);
            x.fg_stroke = Stroke::new(1.5, TEXT);
            x.corner_radius = CornerRadius::same(10);
            x.expansion = 0.0;
        }
        w.active.bg_stroke.width = 2.0;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.slider_trailing_fill = true;
    });
}

/// The symbols of the pieces as pictures for the panels.
pub struct Icons {
    pieces: Vec<TextureHandle>,
    emoji: Vec<TextureHandle>,
}

impl Icons {
    pub fn load(ctx: &Context) -> Self {
        let kinds = Side::ALL.into_iter().flat_map(|s| Role::ALL.map(|r| (s, r)));
        let load = |(s, r)| {
            let m = pieces::symbol(r, s, 96, true);
            let image = egui::ColorImage::from_rgba_premultiplied([96, 96], m.data());
            ctx.load_texture(format!("{s:?}{r:?}"), image, egui::TextureOptions::LINEAR)
        };
        let emoji = (0..emoji::EMOJI.len()).map(|i| {
            let image = egui::ColorImage::from_rgba_premultiplied([128, 128], emoji::picture(i, 128).data());
            ctx.load_texture(format!("emoji {i}"), image, egui::TextureOptions::LINEAR)
        });
        Self { pieces: kinds.map(load).collect(), emoji: emoji.collect() }
    }

    /// A picture of the chat that can be sent. It grows a little under the pointer.
    pub fn emoji_button(&self, ui: &mut Ui, i: usize) -> Response {
        let (r, hit) = ui.allocate_exact_size(vec2(34.0, 40.0), Sense::click());
        hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, emoji::EMOJI[i]));
        let near = ui.ctx().animate_bool_with_time(hit.id, hit.hovered(), 0.08);
        ui.painter().rect_filled(r, 10.0, LINE.gamma_multiply(near));
        focus_ring(ui, &hit, r, 10.0);
        let size = if hit.is_pointer_button_down_on() { 24.0 } else { 26.0 + 5.0 * near };
        self.emoji(i, size).paint_at(ui, Rect::from_center_size(r.center(), vec2(size, size)));
        hit
    }

    /// A picture of the chat.
    pub fn emoji(&self, i: usize, size: f32) -> egui::Image<'_> {
        egui::Image::new((self.emoji[i].id(), vec2(size, size)))
    }

    pub fn paint(&self, ui: &Ui, side: Side, role: Role, at: Rect) {
        let i = usize::from(side.is_black()) * 6 + Role::ALL.iter().position(|r| *r == role).unwrap_or(0);
        ui.painter().image(self.pieces[i].id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    /// A button with a piece on it.
    pub fn button(&self, ui: &mut Ui, side: Side, role: Role, on: bool, name: &str) -> Response {
        let (r, hit) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
        hit.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, name));
        let fill = if on {
            GOLD
        } else if hit.hovered() {
            LINE
        } else {
            RAISED
        };
        ui.painter().rect_filled(r, 10.0, fill);
        focus_ring(ui, &hit, r, 10.0);
        self.paint(ui, side, role, r.shrink(5.0));
        hit.on_hover_text(name)
    }
}

/// Shows which part has the keyboard.
pub fn focus_ring(ui: &Ui, hit: &Response, r: Rect, radius: f32) {
    if hit.has_focus() {
        ui.painter().rect_stroke(r.expand(2.0), radius + 2.0, Stroke::new(2.0, TEXT), egui::StrokeKind::Outside);
    }
}

/// Scrolls to whatever the tab key has reached. It belongs at the end of everything that can be scrolled.
pub fn follow_focus(ui: &Ui) {
    let ctx = ui.ctx();
    let reached = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).filter(Response::gained_focus);
    if let Some(r) = reached
        && r.layer_id == ui.layer_id()
        && ui.min_rect().contains(r.rect.center())
    {
        // A bit of what comes before and after it, so that a long list goes on in both directions.
        ui.scroll_to_rect(r.rect.expand2(vec2(0.0, 24.0)), None);
    }
}

/// A button that is drawn, with a name for screen readers.
pub fn tile(ui: &mut Ui, width: f32, name: &str) -> (Rect, Response) {
    let (r, hit) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    let (fill, line) = if hit.hovered() { (LINE, MUTED) } else { (RAISED, LINE) };
    ui.painter().rect(r, 10.0, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    focus_ring(ui, &hit, r, 10.0);
    (r, hit)
}

#[derive(Clone, Copy)]
pub enum Sign {
    House,
    Turn,
}

/// A button for the bar at the top. In a narrow window there is only room for a sign.
pub fn brief(ui: &mut Ui, name: &str, sign: Sign) -> Response {
    if ui.ctx().content_rect().width() >= 560.0 {
        return ui.button(text(name));
    }
    let (r, hit) = tile(ui, 44.0, name);
    let (p, c, pen) = (ui.painter(), r.center(), Stroke::new(2.0, TEXT));
    match sign {
        Sign::House => {
            p.line(vec![c + vec2(-10.0, 0.5), c + vec2(0.0, -8.5), c + vec2(10.0, 0.5)], pen);
            let walls = [(-6.5, -1.5), (-6.5, 8.0), (6.5, 8.0), (6.5, -1.5)];
            p.line(walls.map(|(x, y)| c + vec2(x, y)).to_vec(), pen);
        }
        Sign::Turn => {
            for half in [0.0, std::f32::consts::PI] {
                let at = |a: f32, far: f32| c + far * egui::Vec2::angled(half + a);
                p.line((0..=12).map(|i| at(0.2 + 0.18 * i as f32, 9.0)).collect(), pen);
                let tip = [at(2.95, 9.0), at(2.3, 12.8), at(2.3, 5.2)];
                p.add(egui::Shape::convex_polygon(tip.to_vec(), TEXT, Stroke::NONE));
            }
        }
    }
    hit.on_hover_text(small(name))
}

/// Scrolls with the keyboard, also where nothing can be reached with the tab key.
pub fn scroll_keys(ui: &Ui) {
    let ctx = ui.ctx();
    if ctx.text_edit_focused() || ctx.memory(|m| m.top_modal_layer().is_some_and(|top| top != ui.layer_id())) {
        return;
    }
    // Whatever has the keyboard may need the arrow keys itself.
    let line = if ctx.memory(|m| m.focused().is_none()) { 60.0 } else { 0.0 };
    let page = 0.85 * ui.clip_rect().height();
    let all = ui.min_rect().height();
    let keys = [
        (Key::ArrowUp, line),
        (Key::ArrowDown, -line),
        (Key::PageUp, page),
        (Key::PageDown, -page),
        (Key::Home, all),
        (Key::End, -all),
    ];
    let by: f32 = ctx.input(|i| keys.iter().map(|(k, by)| i.num_presses(*k) as f32 * by).sum());
    if by != 0.0 {
        ui.scroll_with_delta(vec2(0.0, by));
    }
}

pub fn text(t: impl Into<String>) -> RichText {
    RichText::new(t).font(plain(16.0)).color(TEXT)
}
pub fn small(t: impl Into<String>) -> RichText {
    RichText::new(t).font(plain(14.0)).color(MUTED)
}
pub fn strong(t: impl Into<String>) -> RichText {
    RichText::new(t).font(bold(17.0)).color(TEXT)
}
pub fn title(t: impl Into<String>) -> RichText {
    RichText::new(t).font(head(24.0)).color(TEXT)
}

/// A button with a colour of its own, and the one it has under the pointer. egui changes neither the colour of such
/// buttons nor their outline, so without this they would not react, and the tab key would seem to skip them.
pub fn coloured(ui: &mut Ui, button: Button, fill: Color32, under: Color32) -> Response {
    let hovered = ui.ctx().read_response(ui.next_auto_id()).is_some_and(|r| r.hovered());
    let r = ui.add(button.fill(if hovered { under } else { fill }).stroke(Stroke::NONE));
    focus_ring(ui, &r, r.rect, 10.0);
    r
}

/// The one thing on a screen that most people want to do.
pub fn primary(ui: &mut Ui, label: impl Into<String>) -> Response {
    let r = coloured(ui, Button::new(RichText::new(label).font(bold(16.0)).color(BG)), GOLD, NOW);
    // A window that was opened with the keyboard starts here.
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(PRIMARY), r.id));
    r
}

/// Where the last button of this kind is remembered.
pub const PRIMARY: &str = "primary";

/// Looks like a link: something that is possible, but does not ask for attention.
pub fn quiet(ui: &mut Ui, label: impl Into<String>) -> Response {
    coloured(ui, Button::new(RichText::new(label).font(bold(15.0)).color(GOLD)), Color32::TRANSPARENT, RAISED)
}

pub fn panel() -> Frame {
    Frame::NONE.fill(PANEL).corner_radius(14).inner_margin(16)
}

/// A panel as wide as the place it is in.
pub fn section<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = panel().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    inner.inner
}

/// Two or more choices next to each other, one of them lit.
pub fn choice(ui: &mut Ui, options: &[(&str, bool)]) -> Option<usize> {
    let (font, padding, _) = fit(ui, options, ui.available_size_before_wrap().x);
    let mut hit = None;
    Frame::NONE.fill(BG).corner_radius(12).inner_margin(4).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 36.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding = vec2(padding, 4.0);
            // Inside a row that grows from the right, the last choice has to be added first.
            let mut order: Vec<usize> = (0..options.len()).collect();
            if ui.layout().prefer_right_to_left() {
                order.reverse();
            }
            for i in order {
                let (label, on) = options[i];
                let text = RichText::new(label).font(font.clone()).color(if on { BG } else { TEXT });
                let (fill, under) = if on { (GOLD, GOLD) } else { (BG, RAISED) };
                let r = coloured(ui, Button::new(text).min_size(vec2(44.0, 36.0)), fill, under);
                r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, label));
                if r.clicked() {
                    hit = Some(i);
                }
            }
        });
    });
    hit
}

/// How wide a text is in one line.
fn wide(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), font, TEXT).size().x
}

/// The font of several choices next to each other, the space around their names, and how wide all of them are.
/// In a narrow window they move closer together.
fn fit(ui: &Ui, options: &[(&str, bool)], room: f32) -> (FontId, f32, f32) {
    let with = |(size, padding): (f32, f32)| {
        let font = bold(size);
        let one = |name: &str| (wide(ui, name, font.clone()) + 2.0 * padding).max(44.0) + 4.0;
        let all = options.iter().map(|(name, _)| one(name)).sum::<f32>() + 4.0;
        (font, padding, all)
    };
    let sizes = [(15.0, 14.0), (15.0, 9.0), (14.0, 6.0), (13.0, 4.0)];
    sizes.into_iter().map(with).find(|(.., all)| *all <= room).unwrap_or_else(|| with((13.0, 4.0)))
}

/// Begins a group in a row that wraps: after a small gap, or on the next line when it is wider than the rest of this
/// one. egui only wraps single buttons and texts, so a group would be torn apart or run over the edge.
fn begin_group(ui: &mut Ui, width: f32) {
    const GAP: f32 = 12.0;
    if ui.cursor().left() <= ui.max_rect().left() + 1.0 {
        return;
    }
    if ui.available_size_before_wrap().x < GAP + width {
        ui.end_row();
        ui.set_row_height(44.0);
    } else {
        ui.add_space(GAP);
    }
}

/// A group in a row that wraps: a small label and the choices it belongs to.
pub fn labelled_choice(ui: &mut Ui, label: &str, options: &[(&str, bool)]) -> Option<usize> {
    let (row, name) = (ui.max_rect().width(), wide(ui, label, plain(14.0)) + ui.spacing().item_spacing.x);
    let (.., buttons) = fit(ui, options, row);
    begin_group(ui, name + buttons);
    ui.label(small(label));
    if name + buttons > row {
        ui.end_row();
    }
    choice(ui, options)
}

/// A group in a row that wraps: a small label, what is set now, and a button to change it.
pub fn labelled_value(ui: &mut Ui, label: &str, value: &str, change: &str) -> Response {
    let texts = wide(ui, label, plain(14.0)) + wide(ui, value, bold(17.0)) + wide(ui, change, bold(15.0));
    begin_group(ui, texts + 2.0 * (ui.spacing().item_spacing.x + ui.spacing().button_padding.x));
    ui.label(small(label));
    ui.label(strong(value));
    quiet(ui, change)
}

/// Choices that break into several lines when there is not enough room.
pub fn chips(ui: &mut Ui, options: &[(String, bool)]) -> Option<usize> {
    let mut hit = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (i, (label, on)) in options.iter().enumerate() {
            let text = RichText::new(label).font(bold(15.0)).color(if *on { BG } else { TEXT });
            let (fill, under) = if *on { (GOLD, GOLD) } else { (RAISED, LINE) };
            let r = coloured(ui, Button::new(text), fill, under);
            r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, *on, label.as_str()));
            if r.clicked() {
                hit = Some(i);
            }
        }
    });
    hit
}

/// A switch with its label. Clicking on the label works, too.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let width = ui.available_width();
    let galley = ui.painter().layout(label.to_owned(), plain(16.0), TEXT, (width - 60.0).max(60.0));
    let size = vec2(width, galley.size().y.max(28.0) + 8.0);
    let (r, mut hit) = ui.allocate_exact_size(size, Sense::click());
    if hit.clicked() {
        *on = !*on;
        hit.mark_changed();
    }
    hit.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
    let knob = Rect::from_center_size(pos2(r.min.x + 22.0, r.center().y), vec2(44.0, 24.0));
    let p = ui.painter();
    let (fill, line) = match (*on, hit.hovered()) {
        (true, false) => (GOLD, GOLD),
        (true, true) => (NOW, NOW),
        (false, false) => (BG, LINE),
        (false, true) => (BG, MUTED),
    };
    p.rect(knob, 12.0, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    let x = if *on { knob.max.x - 12.0 } else { knob.min.x + 12.0 };
    p.circle_filled(pos2(x, knob.center().y), 8.0, if *on { BG } else { MUTED });
    p.galley(pos2(r.min.x + 58.0, r.center().y - galley.size().y / 2.0), galley, TEXT);
    focus_ring(ui, &hit, knob, 12.0);
    hit
}

/// A line for typing with a name for screen readers.
pub fn field(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let edit = TextEdit::singleline(value)
        .hint_text(RichText::new(hint).color(MUTED.gamma_multiply(0.75)))
        .font(plain(16.0))
        .text_color(TEXT)
        .char_limit(200)
        .vertical_align(Align::Center)
        .margin(Margin::symmetric(12, 10))
        .min_size(vec2(0.0, 44.0))
        .desired_width(width);
    let r = ui.add(edit);
    let now = value.clone();
    r.widget_info(|| WidgetInfo::text_edit(true, now.as_str(), now.as_str(), hint));
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(hint));
    r
}

/// The same for texts of any length, such as invitations.
pub fn long_field(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let edit = TextEdit::singleline(value)
        .hint_text(RichText::new(hint).color(MUTED.gamma_multiply(0.75)))
        .font(plain(15.0))
        .text_color(TEXT)
        .char_limit(2000)
        .vertical_align(Align::Center)
        .margin(Margin::symmetric(12, 10))
        .min_size(vec2(0.0, 44.0))
        .desired_width(width);
    let r = ui.add(edit);
    r.widget_info(|| WidgetInfo::text_edit(true, value.as_str(), value.as_str(), hint));
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(hint));
    r
}

/// The large cards of the first screen: a title and one line that explains it.
pub fn card(ui: &mut Ui, title: &str, more: &str, first: bool) -> Response {
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::click());
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
    let (fill, line, main, sub) = match (first, hit.hovered()) {
        (true, false) => (GOLD, GOLD, BG, BG),
        (true, true) => (NOW, NOW, BG, BG),
        (false, false) => (PANEL, LINE, TEXT, MUTED),
        (false, true) => (RAISED, MUTED, TEXT, MUTED),
    };
    let p = ui.painter().with_clip_rect(r);
    p.rect(r, 16.0, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    p.text(pos2(r.min.x + 22.0, r.center().y - 13.0), Align2::LEFT_CENTER, title, bold(20.0), main);
    p.text(pos2(r.min.x + 22.0, r.center().y + 14.0), Align2::LEFT_CENTER, more, plain(15.0), sub);
    focus_ring(ui, &hit, r, 16.0);
    if hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    hit
}

/// One of several possibilities, with a line or two that explain it. Its height follows the text.
pub fn option(ui: &mut Ui, name: &str, more: &str, on: bool) -> Response {
    const LEFT: f32 = 50.0;
    let width = ui.available_width();
    let lay = |ui: &Ui, text: &str, font, color| ui.painter().layout(text.to_owned(), font, color, width - LEFT - 16.0);
    let (head, body) = (lay(ui, name, bold(18.0), TEXT), lay(ui, more, plain(15.0), MUTED));
    let lines = if more.is_empty() { 0.0 } else { body.size().y };
    let (r, hit) = ui.allocate_exact_size(vec2(width, head.size().y + lines + 24.0), Sense::click());
    let all = if more.is_empty() { name.to_owned() } else { format!("{name}. {more}") };
    hit.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, all.as_str()));
    let fill = if hit.hovered() { RAISED } else { PANEL };
    let line = if on { Stroke::new(2.5, GOLD) } else { Stroke::new(1.0, LINE) };
    let p = ui.painter();
    p.rect(r, 14.0, fill, line, egui::StrokeKind::Inside);
    let knob = pos2(r.min.x + 26.0, r.min.y + 12.0 + head.size().y * 0.5);
    p.circle_stroke(knob, 9.0, Stroke::new(2.0, if on { GOLD } else { MUTED }));
    if on {
        p.circle_filled(knob, 4.5, GOLD);
    }
    let below = r.min.y + 12.0 + head.size().y;
    p.galley(pos2(r.min.x + LEFT, r.min.y + 12.0), head, TEXT);
    p.galley(pos2(r.min.x + LEFT, below), body, MUTED);
    focus_ring(ui, &hit, r, 14.0);
    if hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    hit
}

/// The name of the opening above a list of moves.
pub fn opening(ui: &mut Ui, tree: &pawntale_core::Tree, at: pawntale_core::NodeId) {
    if let Some(o) = pawntale_core::openings::find(tree, at) {
        let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        let name = format!("{} {}", o.eco, o.name);
        hit.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &name));
        let p = ui.painter().with_clip_rect(r.shrink2(vec2(14.0, 0.0)));
        p.text(pos2(r.min.x + 16.0, r.min.y + 11.0), Align2::LEFT_CENTER, &name, plain(14.0), MUTED);
    }
}

/// One line with something on the left and buttons on the right.
pub fn row(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), left);
        });
    });
}

/// Three dots that light up in turn, slowly. A spinning circle would keep the computer busy for as long as somebody waits
/// for a friend. `ui::next_change` wakes the app for the next step.
pub fn dots(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(26.0, 16.0), Sense::hover());
    let lit = (ui.input(|i| i.time) / STEP.as_secs_f64()) as usize % 3;
    for i in 0..3 {
        let at = pos2(r.min.x + 5.0 + 8.0 * i as f32, r.center().y);
        ui.painter().circle_filled(at, 3.0, if i == lit { color } else { color.gamma_multiply(0.35) });
    }
}

/// How long one of the dots is lit.
pub const STEP: std::time::Duration = std::time::Duration::from_millis(600);

/// A question or a small form on top of everything else. Returns false when it should close.
pub fn dialog(ctx: &Context, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let frame = Frame::NONE.fill(PANEL).corner_radius(18).inner_margin(24).stroke(Stroke::new(1.0, LINE));
    let room = ctx.content_rect().size() - vec2(24.0, 24.0);
    let modal =
        egui::Modal::new("dialog".into()).frame(frame).backdrop_color(Color32::from_black_alpha(140)).show(ctx, |ui| {
            ui.set_width(width.min(room.x - 48.0));
            let height = room.y - 48.0;
            egui::ScrollArea::vertical()
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // The bar for scrolling must not lie over the content.
                    ui.set_width(ui.available_width() - 4.0);
                    add(ui);
                    follow_focus(ui);
                    scroll_keys(ui);
                });
        });
    !modal.should_close()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contrast of two colours as WCAG 2 defines it, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let [r, g, b, _] = egui::Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_can_be_read_with_weak_eyes() {
        assert_eq!(contrast(Color32::WHITE, Color32::BLACK).round(), 21.0);
        let text = [TEXT, MUTED, GOLD, NOW, RED, GREEN];
        for back in [BG, PANEL, RAISED] {
            for (i, c) in text.into_iter().enumerate() {
                assert!(contrast(c, back) >= 4.5, "text {i} on {back:?}: {}", contrast(c, back));
            }
        }
        for back in [GOLD, NOW, TEXT] {
            assert!(contrast(BG, back) >= 7.0);
        }
        // The frame around whatever has the keyboard.
        assert!(contrast(TEXT, BG) >= 3.0 && contrast(TEXT, PANEL) >= 3.0);
    }

    #[test]
    fn groups_never_run_over_the_edge() {
        let ctx = Context::default();
        theme(&ctx);
        for language in crate::texts::Language::ALL {
            let t = language.texts();
            for width in (385..1400).step_by(5) {
                let size = vec2(width as f32, 600.0);
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    ..Default::default()
                };
                let mut right = 0.0;
                let out = ctx.run_ui(input, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        field(ui, &mut String::new(), t.player, 180.0);
                        labelled_value(
                            ui,
                            t.clock_label,
                            &t.control(crate::settings::Settings::default().control),
                            t.change,
                        );
                        labelled_choice(ui, t.your_colour, &[(t.white, true), (t.random, false), (t.black, false)]);
                        let all = [t.cap_plain, t.cap_quick, t.cap_cinema].map(|name| (name, false));
                        labelled_choice(ui, t.captures, &all);
                        right = ui.min_rect().right();
                    });
                });
                out.drop_without_applying_deltas();
                assert!(right <= size.x, "{} at {width}: {right}", language.name());
            }
        }
    }
}
