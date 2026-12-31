// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Pawntale window: board, interface, effects and sound.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments, clippy::type_complexity, reason = "a system of Bevy gets everything as arguments")]

mod access;
mod board;
mod camera;
mod costume;
mod drama;
mod effects;
mod emoji;
mod files;
mod helper;
mod light;
mod link;
mod music;
mod opened;
mod opening;
mod pieces;
mod place;
mod preview;
mod settings;
mod sound;
mod stage;
mod table;
mod texts;
mod ui;
mod wake;

use std::{path::PathBuf, time::Duration};

use bevy::{
    app::{TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy},
    asset::AssetEventSystems,
    camera::{CameraOutputMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    render::{
        RenderApp, RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::BlendState,
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
    },
    time::{Real, TimeSystems, TimeUpdateStrategy},
    window::PrimaryWindow,
    winit::{EventLoopProxyWrapper, UpdateMode, WinitSettings},
};
use bevy_egui::{EguiGlobalSettings, EguiInputSet, EguiPlugin, EguiPostUpdateSet, PrimaryEguiContext};

use board::Hand;
use camera::{BoardCamera, View};
use drama::Theatre;
use files::Files;
use helper::Helper;
use link::Link;
use preview::Preview;
use settings::{Cast, Settings};
use sound::Sounds;
use table::{Purpose, Table};
use ui::Nav;
use wake::Waker;

/// The night blue behind everything (D-037).
const NIGHT: Color = Color::srgb_u8(0x14, 0x21, 0x3A);

/// What the program was started with.
#[derive(Resource)]
enum First {
    Nothing,
    /// For example by a double click.
    File(PathBuf),
    /// `--play` starts a game for two at once, and makes the moves that follow.
    Play(Vec<String>),
    /// `--nearby` looks for players at once.
    Nearby,
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("Pawntale {}", env!("CARGO_PKG_VERSION"));
        return AppExit::Success;
    }
    if args.iter().any(|a| a == "--check") {
        return match place::check(&Cast::ALL.map(costume::files).concat(), sound::files()) {
            Ok(words) => {
                println!("{words}");
                AppExit::Success
            }
            Err(why) => {
                eprintln!("This copy of Pawntale is not complete: {why}");
                AppExit::error()
            }
        };
    }
    let stage = stage::Stage::from_args(&args);
    let first = match args.iter().position(|a| a == "--play") {
        _ if stage.is_some() => First::Nothing,
        Some(i) => First::Play(args[i + 1..].to_vec()),
        None if args.iter().any(|a| a == "--nearby") => First::Nearby,
        None => args.iter().find(|a| !a.starts_with('-')).map_or(First::Nothing, |f| First::File(f.into())),
    };
    let window = WindowPlugin {
        primary_window: Some(Window {
            title: "Pawntale".into(),
            name: Some("pawntale".into()),
            resolution: (1280, 800).into(),
            resize_constraints: WindowResizeConstraints { min_width: 420.0, min_height: 560.0, ..default() },
            visible: stage.is_none(),
            ..default()
        }),
        ..default()
    };
    // Bevy asks the graphics driver for everything it offers, also for experiments such as ray
    // tracing. Some drivers offer more than they can start with, and then the app does not start.
    let graphics = RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            disabled_features: Some(WgpuFeatures::all_experimental_mask()),
            ..default()
        })),
        ..default()
    };
    let assets = AssetPlugin { file_path: place::assets().to_string_lossy().into_owned(), ..default() };
    let compute = TaskPoolThreadAssignmentPolicy { max_threads: 2, ..TaskPoolOptions::default().compute };
    let threads = TaskPoolPlugin { task_pool_options: TaskPoolOptions { compute, ..default() } };
    let mut app = App::new();
    // Drawing in a second thread sometimes blocks the app for ever when it quits on macOS.
    let plugins = DefaultPlugins.build().disable::<PipelinedRenderingPlugin>();
    app.add_plugins(plugins.set(window).set(graphics).set(assets).set(threads))
        .add_plugins((EguiPlugin::default(), drama::plugin, opening::plugin))
        .insert_resource(opening::Opening::new(stage.as_ref().is_some_and(|s| !s.opening)))
        .insert_resource(ClearColor(NIGHT))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(Settings::load())
        .insert_resource(first)
        .init_resource::<Table>()
        .init_resource::<View>()
        .init_resource::<Hand>()
        .init_resource::<Nav>()
        .init_resource::<Files>()
        .init_resource::<Waker>()
        .init_resource::<Helper>()
        .init_resource::<Link>()
        .init_resource::<Preview>()
        .add_systems(Startup, (cameras, begin))
        .add_systems(
            Update,
            (
                follow_settings,
                link::connect,
                helper::help,
                ui::advance,
                preview::play,
                board::sync,
                board::curtain,
                drama::act,
                board::marks,
                board::auto_turn,
                // After a move, a scene or the turning board has to come first.
                clock,
                camera::animate,
                board::slide,
                board::paint,
                sound::noises,
                keep,
            )
                .chain()
                .run_if(resource_exists::<board::Art>),
        )
        .add_systems(
            PreUpdate,
            access::listen.after(EguiInputSet::ReadBevyMessages).before(EguiInputSet::WriteEguiEvents),
        )
        .add_systems(Last, link::tell)
        // Otherwise a letter that is shown for the first time is missing in its first picture, and the app may sleep
        // for a second after that.
        .configure_sets(PostUpdate, EguiPostUpdateSet::PostProcessOutput.before(AssetEventSystems));
    match stage {
        // Pictures and tests are made without a window and without sound.
        Some(stage) => {
            app.init_resource::<Sounds>();
            stage.build(&mut app);
        }
        None => {
            opened::listen();
            app.insert_resource(Sounds::start())
                .init_resource::<WinitSettings>()
                .add_systems(First, right_now.before(TimeSystems))
                .add_systems(Last, (access::watch, (sleep, pace).chain().after(link::tell)));
        }
    }
    one_after_the_other(&mut app);
    app.run()
}

/// Bevy gives every little task to one of many threads, which pays off in large worlds. A chess board is so small that
/// handing out the work takes longer than doing it: in one thread, a picture needs half as much processor time.
fn one_after_the_other(app: &mut App) {
    let set = |world: &mut World| {
        for (_, schedule) in world.resource_mut::<Schedules>().iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
    };
    set(app.world_mut());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        set(render.world_mut());
    }
}

fn cameras(mut commands: Commands, mut egui: ResMut<EguiGlobalSettings>, stage: Option<Res<stage::Stage>>) {
    let target = stage.map(|s| s.target.clone()).unwrap_or_default();
    commands.spawn((
        BoardCamera,
        target.clone(),
        Camera3d::default(),
        // Not before the first picture is on the screen.
        Camera { is_active: false, ..default() },
        Tonemapping::None,
        DebandDither::Disabled,
        Projection::Perspective(default()),
        Transform::default(),
    ));
    // The interface has a camera of its own that draws on top of the board.
    egui.auto_create_primary_context = false;
    commands.spawn((
        PrimaryEguiContext,
        target,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

fn begin(
    mut waker: ResMut<Waker>,
    proxy: Option<Res<EventLoopProxyWrapper>>,
    first: Res<First>,
    mut table: ResMut<Table>,
    mut nav: ResMut<Nav>,
    mut link: ResMut<Link>,
    time: Res<Time<Real>>,
    mut files: ResMut<Files>,
    settings: Res<Settings>,
    mut view: ResMut<View>,
) {
    if let Some(proxy) = proxy {
        *waker = Waker::new(&proxy);
        opened::wake_with(&waker);
    }
    if settings.start_in_3d {
        (view.tilt, view.tilt_to) = (1.0, 1.0);
    }
    match &*first {
        // The first question of the game. Whoever comes with a file or an invitation gets it the next time.
        First::Nothing if !settings.asked => nav.screen = ui::Screen::Scenes,
        First::Nothing => {}
        First::File(path) => {
            files.open(path.clone());
        }
        First::Nearby => {
            nav.screen = ui::Screen::Invite;
            link.wanted = true;
        }
        First::Play(moves) => {
            let names = [settings.name.trim().to_owned(), settings.guest.trim().to_owned()];
            table.start(default(), settings.control, names, [table::Seat::Here; 2]);
            nav.screen = ui::Screen::Game;
            for m in moves {
                if !table.type_move(m, time.elapsed()) {
                    warn!("{m} is not possible here");
                }
            }
        }
    }
}

/// Passes on what the settings say, and saves them when they have changed.
fn follow_settings(
    settings: Res<Settings>,
    mut table: ResMut<Table>,
    mut view: ResMut<View>,
    mut sounds: ResMut<Sounds>,
    theatre: Res<Theatre>,
    window: Query<&Window, With<PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut saved: Local<Option<Settings>>,
) {
    if table.premoves != settings.premoves {
        table.premoves = settings.premoves;
        // A move that is planned already goes, too.
        if !table.premoves {
            table.let_go();
        }
    }
    if view.calm != settings.calm {
        view.calm = settings.calm;
    }
    // The music steps back for a scene, and it stops while somebody does something else.
    let here = window.single().is_ok_and(|w| w.focused);
    let music = if settings.music && here { settings.music_volume } else { 0.0 };
    let music = if theatre.playing() { music * 0.6 } else { music };
    let effects = if settings.sound { settings.sound_volume } else { 0.0 };
    sounds.bypass_change_detection().set(effects, settings.voices && settings.cast.speaks(), music);
    let Some(last) = saved.as_mut() else {
        *saved = Some(settings.clone());
        return;
    };
    if settings.is_changed() && !buttons.pressed(MouseButton::Left) && *last != *settings {
        settings.save();
        *last = settings.clone();
    }
}

/// Bevy takes the time at the end of the last picture. After a sleep, that would be the time when the app fell asleep, and
/// the seconds of the clocks would be of different length.
fn right_now(mut strategy: ResMut<TimeUpdateStrategy>) {
    *strategy = TimeUpdateStrategy::ManualInstant(std::time::Instant::now());
}

fn clock(
    time: Res<Time<Real>>,
    view: Res<View>,
    link: Res<Link>,
    theatre: Res<Theatre>,
    preview: Res<Preview>,
    mut table: ResMut<Table>,
    mut watching: Local<Option<Duration>>,
) {
    if table.purpose != Purpose::Play {
        return;
    }
    let (now, table) = (time.elapsed(), table.bypass_change_detection());
    let still = view.changing_sides || link.interrupted;
    // The time begins after the scene of the last move (D-057). Whoever watches one again later does so in their own time.
    if theatre.busy() && preview.table().is_none() && !table.clock.begun() && table.at == table.game.last() {
        // A window that shows nothing would hold the scene, but not the clock.
        let end = *watching.get_or_insert(now) + pawntale_net::LONGEST_SCENE;
        if now < end {
            return table.tick(now, true);
        }
        table.tick(end, still);
    }
    *watching = None;
    table.tick(now, still);
}

/// Saves the game after every move.
fn keep(mut table: ResMut<Table>, mut files: ResMut<Files>, theatre: Res<Theatre>) {
    // Writing a file can take a moment, which would be visible in the middle of a scene.
    if table.unsaved && !theatre.playing() {
        files.keep(&mut table);
    }
}

/// Normally the screen sets the pace. macOS does not hold a window back that is covered by others, and then every
/// animation would draw as fast as the computer can.
fn pace(mut last: Local<Option<std::time::Instant>>) {
    const SHORTEST: Duration = Duration::from_millis(8);
    if let Some(rest) = last.and_then(|l| SHORTEST.checked_sub(l.elapsed())) {
        std::thread::sleep(rest);
    }
    *last = Some(std::time::Instant::now());
}

/// Draws only when something happens or when the shown time changes, to save power.
fn sleep(
    time: Res<Time<Real>>,
    table: Res<Table>,
    nav: Res<Nav>,
    link: Res<Link>,

    mut settings: ResMut<WinitSettings>,
) {
    let now = time.elapsed();
    let ticking = table.clock.running().filter(|_| table.playing()).and_then(|side| table.clock.left(side, now));
    let mut wait = Duration::from_secs(30);
    if let Some(left) = ticking.filter(|l| !l.is_zero()) {
        // Whole seconds are rounded up, so the next change is as far away as the part after the point.
        let tenths = left < Duration::from_secs(10);
        let part = if tenths { left.subsec_millis() % 100 } else { left.subsec_millis() };
        wait = Duration::from_millis(u64::from(part) + 12);
        if let Some(delay) = table.clock.delay_left(now).filter(|d| !d.is_zero()) {
            wait = Duration::from_millis(u64::from(delay.subsec_millis()) + 12);
        }
    }
    wait = ui::next_change(&nav, &link, now).map_or(wait, |n| wait.min(n + Duration::from_millis(4)));

    // Every change of this setting makes Bevy draw at once, so small differences are left alone.
    let old = match settings.focused_mode {
        UpdateMode::Reactive { wait, .. } => wait,
        UpdateMode::Continuous => Duration::ZERO,
    };
    if old.abs_diff(wait) > Duration::from_millis(20) {
        let mode = UpdateMode::reactive_low_power(wait);
        (settings.focused_mode, settings.unfocused_mode) = (mode, mode);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use pawntale_core::{Start, TimeControl};

    use super::*;

    #[test]
    fn the_clock_waits_for_the_scene_of_the_last_move() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<View>()
            .init_resource::<Link>()
            .init_resource::<Theatre>()
            .init_resource::<Preview>()
            .init_resource::<Table>()
            .add_systems(Update, clock);
        let wait = |app: &mut App, seconds: u64, scene: bool| {
            app.world_mut().resource_mut::<Theatre>().encore = scene;
            app.update();
            app.world_mut().resource_mut::<Time<Real>>().update_with_duration(Duration::from_secs(seconds));
            app.update();
            let now = app.world().resource::<Time<Real>>().elapsed();
            app.world().resource::<Table>().clock.both(now).map(|t| t.unwrap().as_secs())
        };
        let play = |app: &mut App, m: &str| {
            let now = app.world().resource::<Time<Real>>().elapsed();
            assert!(app.world_mut().resource_mut::<Table>().type_move(m, now));
        };
        app.world_mut().resource_mut::<Table>().start(
            Start::default(),
            Some(TimeControl::minutes(1)),
            Default::default(),
            [table::Seat::Here; 2],
        );
        assert_eq!(wait(&mut app, 3, false), [60, 60], "the first move is free");
        play(&mut app, "e4");
        assert_eq!(wait(&mut app, 5, true), [60, 60], "Black watches a scene");
        assert_eq!(wait(&mut app, 4, false), [60, 56]);
        assert_eq!(wait(&mut app, 4, true), [60, 52], "watching it again costs time");
        play(&mut app, "d5");
        assert_eq!(wait(&mut app, 30, true), [38, 52], "a covered window does not stop the clock for ever");
        assert_eq!(wait(&mut app, 2, true), [36, 52]);
    }

    #[test]
    fn the_time_is_right_after_a_sleep() {
        let (end_of_picture, receiver) = bevy::time::create_time_channels();
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(receiver)
            .add_systems(First, right_now.before(TimeSystems));
        let mut picture = || {
            app.update();
            end_of_picture.0.try_send(Instant::now()).expect("the time was read");
            app.world().resource::<Time<Real>>().elapsed()
        };
        let asleep = picture();
        std::thread::sleep(Duration::from_millis(60));
        assert!(picture() - asleep >= Duration::from_millis(60), "the clocks stood still while the app slept");
    }
}
