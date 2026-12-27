// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prototype T-009: one board seen from above or in 3D, with egui panels in the theatre style.
//!
//!   cargo run                    play: click a piece, then a square. Drag with the right button to turn the board.
//!   cargo run -- --start "e2e4 e7e5"   start from a position
//!   cargo run -- --film <dir> "e2e4 d7d5 e4d5"   save every frame of the last move and exit
//!   cargo run -- --shots <dir> [width height]   save pictures of the main views and exit
//!   pawntale --check             check that an installed copy is complete and exit
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod drama;
mod pieces;
mod place;
mod ui;

use std::{collections::HashMap, f32::consts::PI, path::PathBuf, time::Duration};

use bevy::{
    asset::RenderAssetUsages,
    camera::{CameraOutputMode, ImageRenderTarget, RenderTarget, SubCameraView, visibility::{NoFrustumCulling, RenderLayers}},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    render::{
        RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{BlendState, Extent3d, TextureDimension, TextureFormat},
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::{PrimaryWindow, RequestRedraw},
    winit::{UpdateMode, WinitSettings},
};
use bevy_egui::{EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};
use shakmaty::{Chess, Color as Side, File, Move, Position, Rank, Role, Square, san::SanPlus, uci::UciMove};

const SYMBOL: u32 = 256;
const MINUTES: f32 = 10.0;
const TURN_SECONDS: f32 = 0.9;
/// How long the board rests after a move has finished before it turns to the other player.
const REST_BEFORE_TURN: Duration = Duration::from_millis(500);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--check") {
        let result = place::check(&drama::characters());
        match &result {
            Ok(good) => println!("OK {good}"),
            Err(bad) => println!("FAILED {bad}"),
        }
        std::process::exit(result.is_err().into());
    }
    let shots = args.iter().position(|a| a == "--shots").map(|i| {
        let side = |k: usize, usual: u32| args.get(i + k).and_then(|a| a.parse().ok()).unwrap_or(usual);
        Shots { dir: args.get(i + 1).expect("--shots needs a folder").into(), size: uvec2(side(2, 1280), side(3, 800)), step: 0, wait: 60, target: default() }
    });
    let mut app = App::new();
    let film = args.iter().position(|a| a == "--film").map(|i| Film {
        dir: args.get(i + 1).expect("--film needs a folder").into(),
        moves: args.get(i + 2).expect("--film needs moves").clone(),
        from_top: args.iter().any(|a| a == "--from-top"),
        short: args.iter().any(|a| a == "--short"),
        interrupt: args.iter().position(|a| a == "--interrupt").and_then(|i| args.get(i + 1)).cloned(),
        frame: 0,
    });
    let shots = shots.or_else(|| film.as_ref().map(|f| Shots { dir: f.dir.clone(), size: uvec2(960, 600), step: 0, wait: 0, target: default() }));
    let window = WindowPlugin {
        // Pictures are drawn off screen, so no window has to appear.
        primary_window: Some(Window { title: "Pawntale prototype".into(), resolution: (1280, 800).into(), visible: shots.is_none() && !args.iter().any(|a| a == "--hidden"), ..default() }),
        ..default()
    };
    let files = AssetPlugin { file_path: place::assets().to_string_lossy().into_owned(), ..default() };
    // Bevy asks the graphics driver for everything it offers, also for ray tracing and other experiments. Some drivers
    // offer more than they can start with, and then the app does not start at all. We need none of it.
    let graphics = RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings { disabled_features: Some(WgpuFeatures::all_experimental_mask()), ..default() })),
        ..default()
    };
    // Drawing in a second thread sometimes blocks the app for ever when it quits on macOS: the drawing thread asks
    // the main thread to close the window while the main thread waits for the drawing thread.
    app.add_plugins(DefaultPlugins.build().set(window).set(files).set(graphics).disable::<PipelinedRenderingPlugin>())
    .add_plugins((EguiPlugin::default(), drama::plugin))
    .insert_resource(ClearColor(hex("#14213A")))
    .insert_resource(GlobalAmbientLight { brightness: 480.0, ..default() })
    .init_resource::<Match>()
    .init_resource::<View>()
    .add_systems(Startup, setup)
    .add_systems(Update, (clock, mouse, sync, drama::act, auto_turn, animate, paint).chain())
    .add_systems(EguiPrimaryContextPass, ui::draw);
    match shots {
        Some(s) => {
            app.insert_resource(WinitSettings { focused_mode: UpdateMode::Continuous, unfocused_mode: UpdateMode::Continuous });
            app.insert_resource(s);
            if let Some(f) = film {
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / FILM_SPEED));
                app.insert_resource(f).add_systems(Update, shoot_film.before(clock));
            } else {
                app.add_systems(Update, take_shots.before(clock));
            }
        }
        None => {
            let start = args.iter().position(|a| a == "--start").and_then(|i| args.get(i + 1)).cloned();
            app.add_systems(Startup, move |mut game: ResMut<Match>| {
                for u in start.iter().flat_map(|s| s.split(' ')) {
                    let m = u.parse::<UciMove>().ok().and_then(|u| u.to_move(game.now()).ok()).expect("legal move");
                    game.play(m);
                }
                game.animate = false;
            });
            app.init_resource::<WinitSettings>().add_systems(Last, sleep);
        }
    }
    app.run();
}

pub fn hex(s: &str) -> Color {
    Srgba::hex(s).expect("built-in colour").into()
}

pub struct Record {
    pub side: Side,
    pub role: Role,
    pub from: Square,
    pub to: Square,
    pub san: String,
}

#[derive(Resource)]
pub struct Match {
    /// Every position of the game, the last one is current.
    pub positions: Vec<Chess>,
    pub records: Vec<Record>,
    pub selected: Option<Square>,
    pub clock: [f32; 2],
    /// Goes up with every change, so that the board knows when to update.
    pub version: u32,
    /// The last change was a move and should be animated.
    pub animate: bool,
}

impl Default for Match {
    fn default() -> Self {
        Self { positions: vec![Chess::default()], records: vec![], selected: None, clock: [MINUTES * 60.0; 2], version: 1, animate: false }
    }
}

impl Match {
    pub fn now(&self) -> &Chess {
        self.positions.last().expect("there is always a position")
    }

    pub fn targets(&self) -> Vec<Move> {
        let Some(s) = self.selected else { return vec![] };
        self.now().legal_moves().into_iter().filter(|m| m.from() == Some(s) && m.promotion().is_none_or(|r| r == Role::Queen)).collect()
    }

    pub fn play(&mut self, m: Move) {
        let old = self.now().clone();
        let side = old.turn();
        let san = SanPlus::from_move(old.clone(), m).to_string();
        let Ok(new) = old.play(m) else { return };
        self.records.push(Record { side, role: m.role(), from: m.from().unwrap_or(m.to()), to: landing(m, side), san });
        self.positions.push(new);
        self.selected = None;
        self.animate = true;
        self.version += 1;
    }

    pub fn take_back(&mut self) {
        if self.records.pop().is_some() {
            self.positions.pop();
            self.selected = None;
            self.animate = false;
            self.version += 1;
        }
    }

    pub fn restart(&mut self) {
        *self = Self { version: self.version + 1, ..default() };
    }

    fn click(&mut self, sq: Square) {
        if let Some(m) = self.targets().into_iter().find(|&m| m.to() == sq || landing(m, self.now().turn()) == sq || endangered(m) == Some(sq)) {
            self.play(m);
        } else {
            let own = self.now().board().color_at(sq) == Some(self.now().turn());
            self.selected = (own && self.selected != Some(sq)).then_some(sq);
            self.version += 1;
        }
    }
}

/// Where the moving piece ends up. The library describes castling as "king takes rook".
fn landing(m: Move, side: Side) -> Square {
    match m {
        Move::Castle { king, rook } => Square::from_coords(if rook.file() > king.file() { File::G } else { File::C }, side.backrank()),
        m => m.to(),
    }
}

/// The square of the piece that the move would capture. In en passant it is not the square the pawn moves to.
fn endangered(m: Move) -> Option<Square> {
    match m {
        Move::EnPassant { from, to } => Some(Square::from_coords(to.file(), from.rank())),
        m => m.is_capture().then_some(m.to()),
    }
}

#[derive(Resource)]
pub struct View {
    /// 0 is the view from above, 1 is the 3D view.
    pub tilt: f32,
    pub tilt_to: f32,
    pub yaw: f32,
    pub yaw_to: f32,
    /// The turn in progress: from, to, and how much of its time has passed (0 to 1).
    pub turn: (f32, f32, f32),
    pub auto_turn: bool,
    /// The board is about to turn to the next player or still turning. Nobody's clock runs.
    pub changing_sides: bool,
    /// The part of the window without panels, in logical pixels.
    pub area: Rect,
    pub moves_open: bool,
    /// A capture is being acted out. The camera comes closer and always shows it in 3D.
    pub scene: bool,
    pub focus_at: Vec3,
    /// How close the camera comes in this scene: 0 stays where it is, 1 is next to the fighters.
    pub close: f32,
    /// 0 shows the whole board, 1 is the closest view of the scene.
    pub focus: f32,
    /// The camera walks this far around the board for the scene.
    pub focus_yaw: f32,
    pub shake: f32,
}

impl View {
    /// The player sitting in front of the board.
    pub fn near(&self) -> Side {
        if self.yaw_to.cos() >= 0.0 { Side::White } else { Side::Black }
    }
}

impl Default for View {
    fn default() -> Self {
        Self { tilt: 0.0, tilt_to: 0.0, yaw: 0.0, yaw_to: 0.0, turn: (0.0, 0.0, 1.0), auto_turn: true, changing_sides: false, area: Rect::default(), moves_open: true, scene: false, focus_at: Vec3::ZERO, close: 0.0, focus: 0.0, focus_yaw: 0.0, shake: 0.0 }
    }
}

#[derive(Resource)]
struct Art {
    model: HashMap<Role, Handle<Mesh>>,
    solid: [Handle<StandardMaterial>; 2],
    symbol: HashMap<(bool, Role), Handle<StandardMaterial>>,
    flat: Handle<Mesh>,
    /// Light and dark, first plain, then for the last move and the selected piece, then for a piece in danger.
    square: [Handle<StandardMaterial>; 6],
    dot: Handle<Mesh>,
    mark: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Piece {
    side: Side,
    role: Role,
    at: Square,
    from: Vec3,
    time: f32,
}
#[derive(Component)]
struct Model;
#[derive(Component)]
struct Symbol;
#[derive(Component)]
struct Tile(Square);
#[derive(Component)]
struct Mark;
#[derive(Component)]
pub struct BoardCamera;

pub fn place(s: Square) -> Vec3 {
    vec3(u32::from(s.file()) as f32 - 3.5, 0.0, 3.5 - u32::from(s.rank()) as f32)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut egui: ResMut<EguiGlobalSettings>,
    shots: Option<ResMut<Shots>>,
) {
    // Pictures are drawn off screen, because the system does not draw windows that are covered by others.
    let screen = shots.map(|mut s| {
        let handle = images.add(Image::new_target_texture(s.size.x * 2, s.size.y * 2, TextureFormat::Rgba8UnormSrgb, None));
        s.target = RenderTarget::Image(ImageRenderTarget { handle, scale_factor: 2.0 });
        s.target.clone()
    }).unwrap_or_default();
    let mut picture = |size: u32, rgba: Vec<u8>| {
        images.add(Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, rgba, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD))
    };
    let mut symbol = HashMap::new();
    for side in Side::ALL {
        for role in Role::ALL {
            let map = pieces::symbol(role, side, SYMBOL, false);
            let rgba = map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
            let m = StandardMaterial { base_color_texture: Some(picture(SYMBOL, rgba)), unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
            symbol.insert((side.is_white(), role), materials.add(m));
        }
    }
    // A pool of warm stage light under the board.
    let glow = (0..256 * 256).flat_map(|i| {
        let d = vec2((i % 256) as f32 - 127.5, (i / 256) as f32 - 127.5).length() / 127.5;
        [255, 205, 120, ((1.0 - d).clamp(0.0, 1.0).powf(1.3) * 130.0) as u8]
    }).collect();
    let glow = materials.add(StandardMaterial { base_color_texture: Some(picture(256, glow)), base_color: Color::NONE, unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    let mut paint = |c: &str, rough: f32| materials.add(StandardMaterial { base_color: hex(c), perceptual_roughness: rough, reflectance: 0.3, ..default() });
    let art = Art {
        model: Role::ALL.into_iter().map(|r| (r, meshes.add(pieces::model(r)))).collect(),
        solid: [paint("#F4F1EA", 0.45), paint("#2B3E68", 0.4)],
        symbol,
        flat: meshes.add(Plane3d::default().mesh().size(0.98, 0.98)),
        square: [paint("#DFE8F3", 0.8), paint("#7F9EC6", 0.8), paint("#FFDC93", 0.8), paint("#E5AE3F", 0.8), paint("#FF9E9E", 0.8), paint("#D8606A", 0.8)],
        dot: meshes.add(Circle::new(0.14).mesh().build().rotated_by(Quat::from_rotation_x(-PI / 2.0))),
        mark: materials.add(StandardMaterial { base_color: hex("#F0A92E"), unlit: true, ..default() }),
        glow,
    };
    let tile = meshes.add(Plane3d::default().mesh().size(1.0, 1.0));
    for s in Square::ALL {
        commands.spawn((Tile(s), NoFrustumCulling, Mesh3d(tile.clone()), MeshMaterial3d(art.square[usize::from(s.is_dark())].clone()), Transform::from_translation(place(s))));
    }
    let frame = materials.add(StandardMaterial { base_color: hex("#33496F"), perceptual_roughness: 0.7, ..default() });
    commands.spawn((Mesh3d(meshes.add(Cuboid::new(8.8, 0.36, 8.8))), MeshMaterial3d(frame), Transform::from_xyz(0.0, -0.19, 0.0)));
    commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(21.0, 21.0))), MeshMaterial3d(art.glow.clone()), Transform::from_xyz(0.0, -0.4, 0.0)));
    commands.spawn((
        DirectionalLight { illuminance: 2700.0, color: hex("#FFF8EA"), shadow_maps_enabled: true, ..default() },
        Transform::default(),
    ));
    commands.spawn((BoardCamera, screen.clone(), Camera3d::default(), Tonemapping::None, DebandDither::Disabled, Projection::Perspective(default()), Transform::default()));

    egui.auto_create_primary_context = false;
    commands.spawn((
        PrimaryEguiContext,
        screen,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
    commands.insert_resource(art);
}

/// Draws only when something happens or when the time on the running clock changes, to save power.
fn sleep(game: Res<Match>, view: Res<View>, mut settings: ResMut<WinitSettings>) {
    let runs = !view.changing_sides && !game.records.is_empty() && !game.now().is_game_over();
    let left = game.clock[usize::from(game.now().turn().is_black())];
    // The clock shows whole seconds, rounded up, so the next change is as far away as the part after the point.
    let wait = if runs && left > 0.0 { Duration::from_secs_f32(left.fract() + 0.004) } else { Duration::from_secs(10) };
    // Every change of this setting makes Bevy draw at once, so small differences are left alone.
    let now = match settings.focused_mode {
        UpdateMode::Reactive { wait, .. } => wait,
        UpdateMode::Continuous => Duration::ZERO,
    };
    if now.abs_diff(wait) > Duration::from_millis(20) {
        let mode = UpdateMode::reactive_low_power(wait);
        (settings.focused_mode, settings.unfocused_mode) = (mode, mode);
    }
}

fn clock(time: Res<Time>, view: Res<View>, mut game: ResMut<Match>) {
    if view.changing_sides || game.records.is_empty() || game.now().is_game_over() {
        return;
    }
    let i = usize::from(game.now().turn().is_black());
    let left = &mut game.bypass_change_detection().clock[i];
    *left = (*left - time.delta_secs()).max(0.0);
}

fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<BoardCamera>>,
    mut game: ResMut<Match>,
    mut view: ResMut<View>,
) {
    let Some(p) = window.cursor_position().filter(|p| view.area.contains(*p)) else { return };
    if buttons.pressed(MouseButton::Right) && motion.delta != Vec2::ZERO {
        view.yaw_to -= motion.delta.x * 0.008;
        view.tilt_to = (view.tilt_to - motion.delta.y * 0.004).clamp(0.0, 1.0);
        view.yaw = view.yaw_to;
        view.tilt = view.tilt_to;
    }
    if buttons.just_pressed(MouseButton::Left)
        && let Some(square) = square_at(camera.0, camera.1, p)
    {
        game.click(square);
    }
}

/// The square under a point of the window, in logical pixels.
fn square_at(camera: &Camera, at: &GlobalTransform, p: Vec2) -> Option<Square> {
    let ray = camera.viewport_to_world(at, p).ok().filter(|r| r.direction.y < 0.0)?;
    let hit = ray.origin - *ray.direction * (ray.origin.y / ray.direction.y);
    let (f, r) = ((hit.x + 4.0).floor(), (4.0 - hit.z).floor());
    ((0.0..8.0).contains(&f) && (0.0..8.0).contains(&r)).then(|| Square::from_coords(File::new(f as u32), Rank::new(r as u32)))
}

/// Makes the pieces and marks on the board match the game.
fn sync(
    mut commands: Commands,
    game: Res<Match>,
    art: Res<Art>,
    mut done: Local<u32>,
    mut pieces: Query<(Entity, &mut Piece, &Transform)>,
    mut tiles: Query<(&Tile, &mut MeshMaterial3d<StandardMaterial>)>,
    marks: Query<Entity, With<Mark>>,
    mut theatre: ResMut<drama::Theatre>,
    mut actors: Query<(Entity, &mut drama::Actor)>,
    mut view: ResMut<View>,
) {
    if *done == game.version {
        return;
    }
    *done = game.version;
    if let Some(w) = theatre.winner() {
        theatre.finish(&mut commands, &mut view, pieces.get_mut(w).ok().map(|p| p.1.into_inner()), &mut actors);
    }
    let board = game.now().board().clone();
    let mut missing: Vec<(Square, shakmaty::Piece)> = board.clone().into_iter().collect();
    let mut spare = Vec::new();
    let mut mover = None;
    for (e, p, t) in &pieces {
        let same = missing.iter().position(|(s, q)| *s == p.at && q.color == p.side && q.role == p.role);
        match same {
            Some(i) => { missing.swap_remove(i); }
            None => spare.push((e, p.side, p.role, t.translation)),
        }
    }
    for (s, q) in missing {
        // A piece that left its square moves here, so it slides instead of jumping.
        if let Some(i) = spare.iter().position(|x| game.animate && x.1 == q.color && x.2 == q.role) {
            let (e, _, _, from) = spare.swap_remove(i);
            if let Ok((_, mut p, _)) = pieces.get_mut(e) {
                (p.at, p.from, p.time) = (s, from, 0.0);
            }
            mover = Some(e);
            continue;
        }
        let white = q.color.is_white();
        // Knights look towards the other side, slightly turned to stay recognisable.
        let face = if white { -0.5 } else { PI - 0.5 };
        let promoted = game.animate && game.records.last().is_some_and(|r| r.to == s && r.role == Role::Pawn);
        let mut spawned = commands.spawn((Piece { side: q.color, role: q.role, at: s, from: place(s), time: 1.0 }, Transform::from_translation(place(s)), Visibility::default()));
        if promoted {
            mover = Some(spawned.id());
        }
        spawned.with_children(|c| {
            c.spawn((Model, NoFrustumCulling, Mesh3d(art.model[&q.role].clone()), MeshMaterial3d(art.solid[usize::from(!white)].clone()), Transform::from_rotation(Quat::from_rotation_y(face))));
            c.spawn((Symbol, NoFrustumCulling, Mesh3d(art.flat.clone()), MeshMaterial3d(art.symbol[&(white, q.role)].clone()), Transform::from_xyz(0.0, 0.012, 0.0)));
        });
    }
    for (e, side, role, at) in spare {
        // The piece that is left over on the other side was captured.
        match (mover, game.records.last()) {
            (Some(winner), Some(r)) if game.animate && theatre.captures != drama::Captures::Plain && side != r.side && drama::ready(&actors) => {
                if let Ok((_, mut p, _)) = pieces.get_mut(winner) {
                    p.time = 0.0;
                }
                theatre.begin(&mut commands, &mut view, r, winner, (e, role, at));
            }
            _ => commands.entity(e).despawn(),
        }
    }
    let targets = game.targets();
    let danger: Vec<Square> = targets.iter().filter_map(|&m| endangered(m)).collect();
    for (t, mut m) in &mut tiles {
        let last = game.records.last().is_some_and(|r| r.from == t.0 || r.to == t.0) || game.selected == Some(t.0);
        let look = if danger.contains(&t.0) { 2 } else { usize::from(last) };
        m.0 = art.square[usize::from(t.0.is_dark()) + 2 * look].clone();
    }
    for e in &marks {
        commands.entity(e).despawn();
    }
    for s in targets.into_iter().map(|m| landing(m, game.now().turn())).filter(|s| !danger.contains(s)) {
        commands.spawn((Mark, Mesh3d(art.dot.clone()), MeshMaterial3d(art.mark.clone()), Transform::from_translation(place(s) + Vec3::Y * 0.006)));
    }
}

/// Turns the board to the player on move, once the pieces have stood still for a moment.
fn auto_turn(
    time: Res<Time>,
    game: Res<Match>,
    pieces: Query<&Piece>,
    theatre: Res<drama::Theatre>,
    mut view: ResMut<View>,
    mut moves_seen: Local<usize>,
    mut stage: Local<Stage>,
    mut still_since: Local<Option<Duration>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if *moves_seen != game.records.len() {
        *moves_seen = game.records.len();
        *still_since = None;
        *stage = Stage::Resting;
        view.changing_sides = view.auto_turn;
    }
    if *stage == Stage::Done {
        return;
    }
    redraw.write(RequestRedraw);
    if *stage == Stage::Turning {
        // The last two degrees are too small to see, so the clock does not wait for them.
        if (view.yaw - view.yaw_to).abs() < 0.035 {
            *stage = Stage::Done;
            view.changing_sides = false;
        }
    } else if theatre.playing() || pieces.iter().any(|p| p.time < 1.0) {
        *still_since = None;
    } else if time.elapsed() - *still_since.get_or_insert(time.elapsed()) >= REST_BEFORE_TURN {
        *stage = Stage::Turning;
        if view.auto_turn && view.near() != game.now().turn() {
            view.yaw_to += PI;
        }
    }
}

#[derive(Default, PartialEq)]
enum Stage {
    #[default]
    Done,
    Resting,
    Turning,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The corners of the board and the tops of the pieces that stand there.
fn outline(tilt: f32) -> Vec<Vec3> {
    [-4.6f32, 4.6].iter().flat_map(|&x| [-4.6f32, 4.6].map(|z| [vec3(x, -0.3 * tilt, z), vec3(x * 0.9, 1.3 * tilt, z * 0.9)])).flatten().collect()
}

/// How many times further away the camera has to be when somebody has left the board at an angle, so that no corner
/// is cut off. The camera moves along the line to the centre of the board, so the centre stays in place.
fn room(eye: Vec3, pitch: f32, fov: f32, aspect: f32, tilt: f32, yaw: f32) -> f32 {
    let inv = Quat::from_rotation_x(pitch);
    let ty = (fov / 2.0).tan();
    let see = |p: Vec3, k: f32| {
        let q = inv * (p - eye * k);
        vec2(q.x / (-q.z * ty * aspect), q.y / (-q.z * ty))
    };
    let mut k = 1.0f32;
    for _ in 0..8 {
        let centre = see(Vec3::ZERO, k);
        let most = outline(tilt).into_iter().map(|p| {
            let d = see(Quat::from_rotation_y(-yaw) * p, k) - centre;
            (d / (Vec2::ONE - centre * d.signum())).abs().max_element()
        });
        k = (k * most.fold(0.0, f32::max)).max(1.0);
    }
    k
}

/// Where the camera has to be so that the whole board just fits into the free area, whatever the window looks like.
fn fit(pitch: f32, fov: f32, aspect: f32, tilt: f32) -> Vec3 {
    let rot = Quat::from_rotation_x(-pitch);
    let ty = (fov / 2.0).tan();
    let points = outline(tilt);
    let (mut centre, mut dist) = (Vec3::ZERO, 60.0f32);
    for _ in 0..12 {
        let inv = rot.inverse();
        let eye = centre + rot * Vec3::Z * dist;
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for p in &points {
            let q = inv * (*p - eye);
            let s = vec2(q.x / (-q.z * ty * aspect), q.y / (-q.z * ty));
            lo = lo.min(s);
            hi = hi.max(s);
        }
        let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
        centre += rot * vec3(mid.x * ty * aspect * dist, mid.y * ty * dist, 0.0);
        dist *= half.max_element();
    }
    centre + rot * Vec3::Z * dist
}

fn animate(
    time: Res<Time>,
    mut view: ResMut<View>,
    camera: Single<(&mut Transform, &mut Projection), (With<BoardCamera>, Without<Piece>)>,
    mut light: Single<&mut Transform, (With<DirectionalLight>, Without<BoardCamera>, Without<Piece>)>,
    mut pieces: Query<(&mut Piece, &mut Transform), (Without<BoardCamera>, Without<DirectionalLight>, Without<drama::Acting>)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut busy = false;
    let v = view.bypass_change_detection();
    let on = f32::from(v.scene);
    busy |= v.scene || v.shake > 0.0;
    v.shake = (v.shake - dt * 3.0).max(0.0);
    // The board turns like a real one: it starts slowly, gets faster and comes to rest slowly.
    if v.turn.1 != v.yaw_to {
        v.turn = (v.yaw, v.yaw_to, 0.0);
    }
    if v.yaw != v.yaw_to {
        v.turn.2 = (v.turn.2 + dt / TURN_SECONDS).min(1.0);
        v.yaw = if v.turn.2 < 1.0 { v.turn.0 + (v.turn.1 - v.turn.0) * smooth(0.0, 1.0, v.turn.2) } else { v.yaw_to };
        busy = true;
    }
    for (x, to) in [(&mut v.tilt, v.tilt_to.max(on)), (&mut v.focus, on * v.close)] {
        if (*x - to).abs() > 0.0005 {
            *x += (to - *x) * (1.0 - (-dt * 6.0).exp());
            busy = true;
        } else {
            *x = to;
        }
    }
    for (mut p, mut t) in &mut pieces {
        if p.time < 1.0 {
            p.time = (p.time + dt / 0.35).min(1.0);
            let k = smooth(0.0, 1.0, p.time);
            let hop = if p.role == Role::Knight { 0.9 } else { 0.12 } * v.tilt;
            t.translation = p.from.lerp(place(p.at), k) + Vec3::Y * (hop * (k * PI).sin() + 0.001);
            busy = true;
        } else {
            t.translation = place(p.at);
        }
        // Pieces between the audience and the scene duck down, so that everybody can see.
        let front = Quat::from_rotation_y(v.yaw + v.focus_yaw) * Vec3::Z;
        let blocks = smooth(0.3, 0.9, (t.translation - v.focus_at).dot(front));
        t.scale = vec3(1.0, 1.0 - 0.72 * blocks * smooth(0.0, 1.0, v.focus) * v.tilt, 1.0);
    }
    // The light comes over the left shoulder of whoever sits in front of the board.
    **light = Transform::from_translation(Quat::from_rotation_y(v.yaw) * vec3(-4.0, 9.0, 3.5)).looking_at(Vec3::ZERO, Vec3::Y);
    // Looking straight down through a long lens is almost free of perspective. The lens gets wider as the board tilts.
    let k = smooth(0.0, 1.0, v.tilt);
    let near = smooth(0.0, 1.0, v.focus);
    let (pitch, fov) = ((90.0 - 50.0 * k - 14.0 * v.focus).to_radians(), (9.0 + 23.0 * k).to_radians());
    let aspect = (v.area.width() / v.area.height().max(1.0)).max(0.1);
    let eye = fit(pitch, fov, aspect, k);
    let eye = eye * room(eye, pitch, fov, aspect, k, v.yaw_to);
    // The camera is placed for a board that is not turned and then walks around its centre. That way the centre
    // stays at the same place in the window. The size follows the angle at which the board will rest, which is the
    // same before and after an automatic turn, so it does not change while the board turns.
    // For a scene the centre moves to the action and the camera comes closer.
    let around = Quat::from_rotation_y(v.yaw + v.focus_yaw * near);
    let rot = around * Quat::from_rotation_x(-pitch);
    let (mut t, mut p) = camera.into_inner();
    let shake = rot * vec3((v.shake * 31.0).sin(), (v.shake * 43.0).sin(), 0.0) * 0.05 * v.shake * v.shake;
    *t = Transform { translation: v.focus_at * 0.9 * near + around * eye * (1.0 - 0.54 * near) + shake, rotation: rot, ..default() };
    if let Projection::Perspective(p) = &mut *p {
        (p.fov, p.near, p.far) = (fov, 1.0, 200.0);
    }
    if busy {
        redraw.write(RequestRedraw);
    }
}

/// Symbols fade out and models rise out of the board while it tilts.
fn paint(
    view: Res<View>,
    art: Res<Art>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut models: Query<(&mut Transform, &mut Visibility), (With<Model>, Without<Symbol>)>,
    mut symbols: Query<(&mut Transform, &mut Visibility), (With<Symbol>, Without<Model>)>,
    mut camera: Single<&mut Camera, With<BoardCamera>>,
    mut last: Local<Option<f32>>,
) {
    let (flat, rise) = (1.0 - smooth(0.05, 0.45, view.tilt), smooth(0.12, 0.75, view.tilt));
    if *last != Some(view.tilt) {
        *last = Some(view.tilt);
        for h in art.symbol.values() {
            if let Some(mut m) = materials.get_mut(h) {
                m.base_color = Color::WHITE.with_alpha(flat);
            }
        }
        if let Some(mut m) = materials.get_mut(&art.glow) {
            m.base_color = Color::WHITE.with_alpha(smooth(0.2, 1.0, view.tilt));
        }
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (mut t, mut v) in &mut models {
        t.scale = vec3(1.0, rise.max(0.01), 1.0);
        v.set_if_neq(show(rise > 0.01));
    }
    for (mut t, mut v) in &mut symbols {
        t.rotation = Quat::from_rotation_y(view.yaw);
        v.set_if_neq(show(flat > 0.01));
    }
    let (Some(k), Some(full)) = (camera.target_scaling_factor(), camera.physical_target_size()) else { return };
    let area = (view.area.size() * k).as_uvec2();
    if area.x > 0 && area.y > 0 {
        // The picture is composed for the free area and continues in all directions to the edges of the window.
        camera.sub_camera_view = Some(SubCameraView { full_size: area, offset: -view.area.min * k, size: full });
    }
}

#[derive(Resource)]
struct Shots {
    dir: PathBuf,
    size: UVec2,
    step: usize,
    wait: u32,
    /// The cameras and the screenshot must use exactly the same target, or the picture stays black.
    target: RenderTarget,
}

/// Pictures per second of a film.
const FILM_SPEED: u32 = 30;

#[derive(Resource)]
struct Film {
    dir: PathBuf,
    moves: String,
    from_top: bool,
    short: bool,
    /// Disturbs the scene in the middle: `space` skips it, `back` takes the move back, `select` picks another piece.
    interrupt: Option<String>,
    frame: u32,
}

/// Films the last of the given moves, one picture for each step of time.
fn shoot_film(mut commands: Commands, mut film: ResMut<Film>, shots: Res<Shots>, mut game: ResMut<Match>, mut view: ResMut<View>, mut theatre: ResMut<drama::Theatre>, actors: Query<(Entity, &mut drama::Actor)>, mut still: Local<u32>, bodies: Query<(&Piece, &Transform, &Visibility)>, stage: Query<&Visibility, With<drama::Actor>>, mut keys: ResMut<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if film.frame == 0 && !drama::ready(&actors) {
        return;
    }
    film.frame += 1;
    let moves: Vec<&str> = film.moves.split(' ').collect();
    let mut play = |u: &str| {
        let m = u.parse::<UciMove>().ok().and_then(|u| u.to_move(game.now()).ok()).expect("legal move");
        game.play(m);
    };
    match film.frame {
        1 => {
            moves[..moves.len() - 1].iter().for_each(|u| play(u));
            game.animate = false;
            theatre.captures = if film.short { drama::Captures::Short } else { drama::Captures::Full };
            let up = if film.from_top { 0.0 } else { 1.0 };
            (view.tilt, view.tilt_to) = (up, up);
            view.yaw_to = if game.now().turn().is_white() { 0.0 } else { PI };
            view.yaw = view.yaw_to;
        }
        40 => play(moves[moves.len() - 1]),
        80 => match film.interrupt.as_deref() {
            Some("space") => keys.press(KeyCode::Space),
            Some("back") => game.take_back(),
            Some("select") => {
                let own = game.now().board().by_color(game.now().turn()).into_iter().next().expect("a piece is left");
                game.click(own);
            }
            _ => {}
        },
        82 if film.interrupt.is_some() => assert!(!theatre.playing(), "the scene goes on"),
        _ => {}
    }
    if film.frame > 36 {
        // The last pictures need a few steps to be saved.
        if *still < 12 {
            commands.spawn(Screenshot(shots.target.clone())).observe(save_to_disk(film.dir.join(format!("{:04}.png", film.frame - 36))));
        }
        // Ends when the board has turned to the other player and rested for a moment.
        let quiet = film.frame > 45 && !theatre.playing() && !view.changing_sides;
        *still = if quiet { *still + 1 } else { 0 };
        if *still > 25 {
            // After every scene the board must look as if nothing had happened, and all actors must have left.
            let board = game.now().board();
            assert_eq!(bodies.iter().count(), board.occupied().count());
            for (p, t, v) in &bodies {
                assert!(board.piece_at(p.at).is_some_and(|q| q.color == p.side && q.role == p.role), "wrong piece on {}", p.at);
                assert!(t.translation == place(p.at) && t.scale.distance(Vec3::ONE) < 0.02 && *v == Visibility::Inherited, "{} at {:?}", p.at, t);
            }
            assert!(stage.iter().all(|v| *v == Visibility::Hidden));
            info!("ending checked");
            exit.write(AppExit::Success);
        }
    }
}

/// Plays a known game and saves pictures of the views we want to judge.
fn take_shots(mut commands: Commands, mut s: ResMut<Shots>, mut game: ResMut<Match>, mut view: ResMut<View>, camera: Single<(&Camera, &GlobalTransform), With<BoardCamera>>, mut exit: MessageWriter<AppExit>) {
    if view.changing_sides || view.yaw != view.yaw_to {
        return;
    }
    if s.wait > 0 {
        s.wait -= 1;
        return;
    }
    s.wait = 25;
    let step = s.step;
    s.step += 1;
    let tilt = |v: &mut View, t: f32| (v.tilt, v.tilt_to) = (t, t);
    if step % 2 == 1 {
        // A click near any corner or in the middle of a square must hit that square, in every view.
        for s in Square::ALL {
            for d in [vec2(0.0, 0.0), vec2(0.45, 0.45), vec2(-0.45, 0.45), vec2(0.45, -0.45), vec2(-0.45, -0.45)] {
                let p = camera.0.world_to_viewport(camera.1, place(s) + vec3(d.x, 0.0, d.y)).expect("the board is visible");
                assert!(view.area.contains(p) && square_at(camera.0, camera.1, p) == Some(s), "{s} at {p}");
            }
        }
        info!("clicks checked in view {}", step / 2 + 1);
        let name = ["1-top", "2-tilting", "3-3d", "4-black-side", "5-selected", "6-panel-closed", "7-dark-danger"][step / 2];
        commands.spawn(Screenshot(s.target.clone())).observe(save_to_disk(s.dir.join(format!("{name}.png"))));
        return;
    }
    match step / 2 {
        0 => {
            for u in "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5 c3b5".split(' ') {
                let m = u.parse::<UciMove>().ok().and_then(|u| u.to_move(game.now()).ok()).expect("known game");
                game.play(m);
            }
            game.animate = false;
        }
        1 => {
            // As if somebody had turned it with the mouse.
            (view.yaw, view.yaw_to) = (0.6, 0.6);
            tilt(&mut view, 0.38);
        }
        2 => {
            (view.yaw, view.yaw_to) = (0.0, 0.0);
            tilt(&mut view, 1.0);
        }
        3 => (view.yaw, view.yaw_to) = (PI, PI),
        4 => {
            tilt(&mut view, 0.0);
            game.click(Square::F6);
        }
        5 => {
            tilt(&mut view, 1.0);
            view.moves_open = false;
        }
        6 => {
            tilt(&mut view, 0.0);
            game.take_back();
            game.click(Square::G5);
        }
        _ => { exit.write(AppExit::Success); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(moves: &str) -> Match {
        let mut g = Match::default();
        for u in moves.split(' ') {
            let m = u.parse::<UciMove>().unwrap().to_move(g.now()).unwrap();
            g.play(m);
        }
        g
    }

    #[test]
    fn castling_works_by_clicking_the_king_target_or_the_rook() {
        for to in [Square::G1, Square::H1] {
            let mut g = game("e2e4 e7e5 g1f3 b8c6 f1c4 f8c5");
            g.click(Square::E1);
            g.click(to);
            let r = g.records.last().unwrap();
            assert_eq!((r.san.as_str(), r.from, r.to), ("O-O", Square::E1, Square::G1));
        }
    }

    #[test]
    fn en_passant_marks_the_pawn_in_danger_and_both_squares_work() {
        for click in [Square::D5, Square::D6] {
            let mut g = game("e2e4 a7a6 e4e5 d7d5");
            g.click(Square::E5);
            assert_eq!(g.targets().into_iter().filter_map(endangered).collect::<Vec<_>>(), [Square::D5]);
            g.click(click);
            assert_eq!((g.records.last().unwrap().san.as_str(), g.now().board().piece_at(Square::D5)), ("exd6", None));
        }
    }

    #[test]
    fn take_back_and_wrong_clicks() {
        let mut g = game("e2e4");
        g.click(Square::E4);
        assert_eq!(g.selected, None, "it is Black's turn");
        g.click(Square::D7);
        assert_eq!(g.targets().len(), 2);
        g.click(Square::D5);
        assert_eq!(g.records.len(), 2);
        g.take_back();
        g.take_back();
        g.take_back();
        assert_eq!((g.records.len(), g.positions.len()), (0, 1));
    }

    /// Runs the real animation in steps of 10 ms. Returns when the piece stopped, when the board started to turn
    /// and when a clock started to run.
    fn play_and_watch(app: &mut App, moves: &str) -> (Option<u32>, Option<u32>, Option<u32>) {
        let before = app.world().resource::<View>().yaw_to;
        *app.world_mut().resource_mut::<Match>() = game(moves);
        app.world_mut().query::<&mut Piece>().single_mut(app.world_mut()).unwrap().time = 0.0;
        let (mut stopped, mut turned, mut ticking) = (None, None, None);
        for ms in (10..=3000).step_by(10) {
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(10));
            app.update();
            if app.world_mut().query::<&Piece>().single(app.world()).unwrap().time >= 1.0 {
                stopped.get_or_insert(ms);
            }
            if app.world().resource::<View>().yaw_to != before {
                turned.get_or_insert(ms);
            }
            if app.world().resource::<Match>().clock != [MINUTES * 60.0; 2] {
                ticking.get_or_insert(ms);
            }
        }
        (stopped, turned, ticking)
    }

    #[test]
    fn a_board_left_at_an_angle_is_not_cut_off() {
        for tilt in [0.0f32, 0.3, 0.7, 1.0] {
            for aspect in [0.6, 1.0, 1.4, 2.2] {
                let (pitch, fov) = ((90.0 - 50.0 * tilt).to_radians(), (9.0 + 23.0 * tilt).to_radians());
                let eye = fit(pitch, fov, aspect, tilt);
                for yaw in (0..24).map(|i| i as f32 * PI / 12.0) {
                    let k = room(eye, pitch, fov, aspect, tilt, yaw);
                    assert!((1.0..1.8).contains(&k) && (yaw != 0.0 || k < 1.01), "{k} at {yaw}");
                    let ty = (fov / 2.0).tan();
                    for p in outline(tilt) {
                        let q = Quat::from_rotation_x(pitch) * (Quat::from_rotation_y(-yaw) * p - eye * k);
                        let at = vec2(q.x / (-q.z * ty * aspect), q.y / (-q.z * ty));
                        assert!(at.abs().max_element() < 1.02, "tilt {tilt}, aspect {aspect}, yaw {yaw}: {at}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_centre_of_the_board_stays_in_place_while_it_turns() {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<View>().add_message::<RequestRedraw>().add_systems(Update, animate);
        let camera = app.world_mut().spawn((BoardCamera, Transform::default(), Projection::default())).id();
        app.world_mut().spawn(DirectionalLight::default());
        for (tilt, yaw) in [(0.0, 0.0), (1.0, 0.0), (0.0, 0.7), (1.0, 0.7)] {
            let mut view = app.world_mut().resource_mut::<View>();
            (view.tilt, view.tilt_to, view.area) = (tilt, tilt, Rect::new(0.0, 120.0, 840.0, 730.0));
            (view.yaw, view.yaw_to) = (yaw, yaw);
            let step = |app: &mut App| {
                app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(16));
                app.update();
                let t = app.world().get::<Transform>(camera).unwrap();
                // The centre of the board as the camera sees it, and how fast the board turns.
                (t.rotation.inverse() * -t.translation, app.world().resource::<View>().yaw)
            };
            let (centre, mut yaw) = step(&mut app);
            app.world_mut().resource_mut::<View>().yaw_to += PI;
            let mut speeds = vec![];
            for _ in 0..70 {
                let (now, turned) = step(&mut app);
                assert!(now.distance(centre) < 0.001 * centre.length(), "the centre moved from {centre} to {now}");
                speeds.push(turned - yaw);
                yaw = turned;
            }
            let top = speeds.iter().copied().fold(0.0, f32::max);
            assert!(speeds[0] < top * 0.2 && speeds.iter().all(|s| *s >= 0.0) && speeds[69] == 0.0, "{speeds:?}");
        }
    }

    #[test]
    fn board_turns_half_a_second_after_the_move_has_finished() {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<View>().init_resource::<Match>().init_resource::<drama::Theatre>().add_message::<RequestRedraw>();
        // The same round as in the app, starting right after the click: there the clock comes before the click.
        app.add_systems(Update, (auto_turn, animate, clock).chain());
        app.world_mut().spawn((BoardCamera, Transform::default(), Projection::default()));
        app.world_mut().spawn(DirectionalLight::default());
        app.world_mut().spawn((Piece { side: Side::White, role: Role::Pawn, at: Square::E4, from: place(Square::E2), time: 1.0 }, Transform::default()));

        let (stopped, turned, ticking) = play_and_watch(&mut app, "e2e4");
        let (stopped, turned, ticking) = (stopped.expect("the piece arrives"), turned.expect("the board turns"), ticking.expect("the clock runs"));
        assert!((500..=520).contains(&(turned - stopped)), "stopped at {stopped} ms, turned at {turned} ms");
        assert_eq!(app.world().resource::<View>().near(), Side::Black);
        // The next clock waits until the board has turned, and only the clock of the player on move runs.
        assert!((600..=900).contains(&(ticking - turned)), "turned at {turned} ms, clock at {ticking} ms");
        let [white, black] = app.world().resource::<Match>().clock;
        assert!(white == MINUTES * 60.0 && black < MINUTES * 60.0);

        // The next move turns it back to White.
        assert!(play_and_watch(&mut app, "e2e4 e7e5").1.is_some());
        assert_eq!(app.world().resource::<View>().near(), Side::White);

        // Taking a move back also shows the board to the player on move.
        assert!(play_and_watch(&mut app, "e2e4").1.is_some());
        assert_eq!(app.world().resource::<View>().near(), Side::Black);

        // Switched off, the board stays where it is.
        app.world_mut().resource_mut::<View>().auto_turn = false;
        let (_, turned, ticking) = play_and_watch(&mut app, "e2e4 e7e5");
        assert_eq!((turned, ticking.map(|ms| ms <= 20)), (None, Some(true)), "without turning the clock starts at once");
    }
}
