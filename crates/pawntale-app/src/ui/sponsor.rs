// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Who pays for the game. If the folder `assets/sponsor` is missing, nothing of this is shown (see NOTICE.md).
use bevy_egui::egui::{
    self, Align, ColorImage, Context, Id, Layout, Rect, Sense, TextureHandle, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use resvg::{tiny_skia, usvg};

use super::{Shared, look::*};
use crate::{place, settings::Settings, texts::Language};

/// The brand guidelines of HARDWARIO ask for at least 120 pixels in width, and for free space of half the height.
const HEIGHT: f32 = 30.0;
const SPACE: f32 = HEIGHT / 2.0;

fn site(language: Language) -> &'static str {
    match language {
        Language::English => "https://www.hardwario.com/",
        Language::Czech => "https://www.hardwario.com/cs/",
    }
}

/// The logo in exactly the size in which it is shown.
fn render(height: u32) -> Option<ColorImage> {
    let svg = std::fs::read_to_string(place::assets().join("sponsor/hardwario-logo-white.svg")).ok()?;
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let k = height as f32 / tree.size().height();
    let mut map = tiny_skia::Pixmap::new((tree.size().width() * k).ceil() as u32, height)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    Some(ColorImage::from_rgba_premultiplied([map.width() as usize, map.height() as usize], map.data()))
}

fn logo(ctx: &Context, height: f32) -> Option<TextureHandle> {
    let height = (height * ctx.pixels_per_point()).round() as u32;
    let id = Id::new(("sponsor", height));
    if let Some(logo) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
        return logo;
    }
    let logo = render(height).map(|i| ctx.load_texture("sponsor", i, egui::TextureOptions::LINEAR));
    ctx.data_mut(|d| d.insert_temp(id, logo.clone()));
    logo
}

/// "Sponsored by" and the logo, which leads to the website.
pub fn draw(ui: &mut Ui, s: &Shared) {
    let Some(logo) = logo(ui.ctx(), HEIGHT) else { return };
    let t = s.t();
    let size = logo.size_vec2() * (HEIGHT / logo.size_vec2().y) + vec2(2.0 * SPACE, 2.0 * SPACE);
    // As high as the logo from the start, so that the words are in its middle.
    let row = vec2(ui.available_width(), size.y);
    ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(small(t.sponsored_by));
        let (r, hit) = ui.allocate_exact_size(size, Sense::click());
        hit.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, "HARDWARIO"));
        // The logo itself never changes its colours. The hand and the address show that it is a link.
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(logo.id(), r.shrink(SPACE), all, egui::Color32::WHITE);
        focus_ring(ui, &hit, r.shrink(5.0), 8.0);
        let site = site(s.settings.language);
        let hit = hit.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(small(site));
        if hit.clicked() {
            place::browse(site);
        }
    });
}

/// The same on the first picture of the game: in the middle, larger, and not a link.
pub fn large(ui: &mut Ui, settings: &Settings, all: Rect) {
    const HEIGHT: f32 = 40.0;
    let Some(logo) = logo(ui.ctx(), HEIGHT) else { return };
    let words = settings.language.texts().sponsored_by;
    let size = logo.size_vec2() * (HEIGHT / logo.size_vec2().y);
    let at = Rect::from_center_size(all.center_bottom() - vec2(0.0, 40.0 + HEIGHT), size);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(logo.id(), at, whole, egui::Color32::WHITE);
    let line = Rect::from_center_size(at.center_top() - vec2(0.0, HEIGHT / 2.0 + 14.0), vec2(all.width(), 24.0));
    ui.put(line, egui::Label::new(small(words)));
    ui.interact(at, Id::new("large sponsor"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, "HARDWARIO"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_is_sharp_and_large_enough() {
        for k in [1.0, 1.5, 2.0] {
            let logo = render((HEIGHT * k) as u32).expect("the logo is there");
            assert!(logo.size[0] as f32 >= 120.0 * k, "{:?}", logo.size);
            // Only white, as the guidelines want it on dark grounds.
            assert!(logo.pixels.iter().all(|p| p.r() == p.a() && p.g() == p.a() && p.b() == p.a()));
            assert!(logo.pixels.iter().any(|p| p.a() == 255));
        }
    }
}
