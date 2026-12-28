// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first picture: the name of the game and who pays for it. The board, the characters and everything that the
//! graphics card has to learn are prepared behind it.
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bevy::{
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
    time::Real,
    window::RequestRedraw,
};
use bevy_egui::{
    EguiContext, EguiContexts, EguiPrimaryContextPass, PrimaryEguiContext,
    egui::{self, Color32, Context, Id, Order, Rect, RichText, Sense, Spinner, pos2, vec2},
};
use resvg::{tiny_skia, usvg};

use crate::{
    board,
    camera::BoardCamera,
    drama::{self, Actor, Theatre},
    light,
    settings::Settings,
    ui::{self, look::*, maker},
};

/// Long enough to read it, but a key or a click ends it earlier.
const LEAST: Duration = Duration::from_millis(1400);
/// The game does not wait longer than this for anything, not even on a computer without a graphics card.
const MOST: Duration = Duration::from_secs(12);
/// The characters are only waited for this long. Without them, captures are plain.
const CAST: Duration = Duration::from_secs(4);
const FADE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// Only the first picture is drawn, so that it comes as soon as possible.
    Alone,
    /// It is on the screen. In the next frame, everything else is loaded.
    Seen,
    Preparing,
    Leaving(Duration),
}

/// Exists until the first picture is gone.
#[derive(Resource)]
pub struct Opening {
    phase: Phase,
    began: Option<Duration>,
    least: Duration,
    /// Pictures in this phase in which the graphics card had nothing left to learn.
    calm: u32,
}

impl Opening {
    /// Tests do not look at it longer than necessary.
    pub fn new(test: bool) -> Self {
        Self { phase: Phase::Alone, began: None, least: if test { Duration::ZERO } else { LEAST }, calm: 0 }
    }
}

/// How many programs the graphics card still has to learn. Things that need them are not drawn before.
#[derive(Resource, Clone, Default)]
struct Lessons(Arc<AtomicUsize>);

pub fn plugin(app: &mut App) {
    let lessons = Lessons::default();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(lessons.clone()).add_systems(Render, count.in_set(RenderSystems::Cleanup));
    }
    let seen = |o: Option<Res<Opening>>| o.is_some_and(|o| o.phase == Phase::Seen);
    app.insert_resource(lessons)
        .add_systems(PostStartup, dress)
        .add_systems(PreUpdate, (board::setup, drama::load, light::hang, light).run_if(seen))
        .add_systems(
            EguiPrimaryContextPass,
            (
                hush.run_if(resource_exists::<Opening>),
                ui::draw.run_if(resource_exists::<board::Art>),
                draw.run_if(resource_exists::<Opening>),
            )
                .chain(),
        )
        .add_systems(Last, advance.run_if(resource_exists::<Opening>));
}

fn count(lessons: Res<Lessons>, cache: Res<PipelineCache>) {
    lessons.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

/// The fonts have to be there before the first picture begins.
fn dress(mut context: Single<&mut EguiContext, With<PrimaryEguiContext>>, settings: Res<Settings>) {
    let ctx = context.get_mut();
    theme(ctx);
    ctx.set_zoom_factor(settings.zoom);
}

fn light(mut opening: ResMut<Opening>, mut camera: Single<&mut Camera, With<BoardCamera>>) {
    camera.is_active = true;
    (opening.phase, opening.calm) = (Phase::Preparing, 0);
}

/// Nobody can see yet what a key or a click would do. It only ends the first picture earlier.
fn hush(mut contexts: EguiContexts, mut opening: ResMut<Opening>) -> Result {
    if matches!(opening.phase, Phase::Leaving(_)) {
        return Ok(());
    }
    let pressed = contexts.ctx_mut()?.input_mut(|i| {
        let press =
            |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { .. });
        let any = i.events.iter().any(press);
        i.events.clear();
        any
    });
    if pressed {
        opening.least = Duration::ZERO;
    }
    Ok(())
}

fn picture(ctx: &Context, height: f32) -> egui::TextureHandle {
    let id = Id::new("opening picture");
    if let Some(picture) = ctx.data(|d| d.get_temp(id)) {
        return picture;
    }
    let svg = include_str!("../../../packaging/icons/icon.svg");
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).expect("our own icon");
    let size = (height * ctx.pixels_per_point()).round() as u32;
    let k = size as f32 / tree.size().height();
    let mut map = tiny_skia::Pixmap::new(size, size).expect("not empty");
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    let image = egui::ColorImage::from_rgba_premultiplied([size as usize; 2], map.data());
    let picture = ctx.load_texture("opening", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, picture.clone()));
    picture
}

fn draw(mut contexts: EguiContexts, opening: Res<Opening>, settings: Res<Settings>, time: Res<Time<Real>>) -> Result {
    const PICTURE: f32 = 168.0;
    let ctx = contexts.ctx_mut()?.clone();
    let now = time.elapsed();
    let leaving = match opening.phase {
        Phase::Leaving(since) => Some((now - since).as_secs_f32() / FADE.as_secs_f32()),
        _ => None,
    };
    let all = ctx.content_rect();
    let area = egui::Area::new("opening".into()).order(Order::Debug).fixed_pos(all.min).interactable(leaving.is_none());
    area.show(&ctx, |ui| {
        ui.set_opacity(1.0 - leaving.unwrap_or(0.0).clamp(0.0, 1.0));
        ui.allocate_rect(all, Sense::click_and_drag());
        ui.painter().rect_filled(all, 0.0, BG);
        let middle = all.center() - vec2(0.0, all.height() * 0.06);
        let at = Rect::from_center_size(middle - vec2(0.0, PICTURE * 0.42), vec2(PICTURE, PICTURE));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(picture(&ctx, PICTURE).id(), at, whole, Color32::WHITE);
        let words = Rect::from_center_size(middle + vec2(0.0, PICTURE * 0.3), vec2(all.width(), 72.0));
        ui.put(words, egui::Label::new(RichText::new("Pawntale").font(head(56.0)).color(GOLD)));
        // Whoever has to wait longer shall see that the game is still at work.
        if opening.began.is_some_and(|b| now - b > 2 * LEAST) {
            let at = Rect::from_center_size(words.center_bottom() + vec2(0.0, 24.0), vec2(24.0, 24.0));
            ui.put(at, Spinner::new().size(24.0).color(MUTED));
        }
        maker::large(ui, &settings, all);
    });
    Ok(())
}

fn advance(
    mut commands: Commands,
    mut opening: ResMut<Opening>,
    (time, lessons, settings, theatre): (Res<Time<Real>>, Res<Lessons>, Res<Settings>, Res<Theatre>),
    actors: Query<(Entity, &mut Actor)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    redraw.write(RequestRedraw);
    let now = time.elapsed();
    let age = now - *opening.began.get_or_insert(now);
    opening.calm = if lessons.0.load(Ordering::Relaxed) == 0 { opening.calm + 1 } else { 0 };
    // The first picture of a phase does not know yet what it needs.
    let calm = opening.calm > 2;
    match opening.phase {
        Phase::Alone if calm || age > MOST / 4 => opening.phase = Phase::Seen,
        Phase::Preparing => {
            let ready = calm && (age > CAST || theatre.ready(&actors));
            if (ready && age >= opening.least) || age > MOST {
                opening.phase = Phase::Leaving(now);
                if settings.calm || opening.least.is_zero() {
                    commands.remove_resource::<Opening>();
                }
            }
        }
        Phase::Leaving(since) if now - since >= FADE => commands.remove_resource::<Opening>(),
        _ => {}
    }
}
