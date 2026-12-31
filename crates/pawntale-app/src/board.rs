// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The board on the screen: squares, pieces and marks, and what happens when somebody touches them.
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
    time::Duration,
};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    window::RequestRedraw,
};
use bevy_egui::egui;
use pawntale_core::{
    shakmaty::{Board, Color as Side, Position, Role, Square},
    tree::{Paint, Shape, captured, landing},
};
use skrifa::{MetadataProvider, instance::Size, outline::DrawSettings, outline::pen::SvgPen};

use crate::{
    camera::{SUN, View, place, point_at, smooth, square_at},
    drama::{Acting, Actor, Theatre},
    pieces,
    preview::Preview,
    settings::{BoardTheme, Captures, Settings},
    table::{Change, Purpose, Table},
    ui::{Nav, Screen, keys::arrows},
};

const SYMBOL: u32 = 256;
/// How long a piece needs from one square to another.
const SLIDE_SECONDS: f32 = 0.35;
/// How long the board rests after a move has finished before it turns to the other player (D-039).
const REST_BEFORE_TURN: Duration = Duration::from_millis(500);

pub fn hex(s: &str) -> Color {
    Srgba::hex(s).expect("built-in colour").into()
}

/// Light and dark squares for each kind of mark, then the frame and the letters on it.
struct Colours {
    plain: [&'static str; 2],
    last: [&'static str; 2],
    danger: [&'static str; 2],
    premove: [&'static str; 2],
    frame: &'static str,
    letters: &'static str,
}

fn colours(theme: BoardTheme) -> Colours {
    let danger = ["#FF9E9E", "#D8606A"];
    let premove = ["#A9D4FF", "#5C9BE0"];
    match theme {
        BoardTheme::Night => Colours {
            plain: ["#DFE8F3", "#7F9EC6"],
            last: ["#FFDC93", "#E5AE3F"],
            danger,
            premove: ["#C9B8F5", "#9379DB"],
            frame: "#33496F",
            letters: "#C9D6EA",
        },
        BoardTheme::Wood => Colours {
            plain: ["#F0DCBB", "#B58560"],
            last: ["#DDE08A", "#B0A83F"],
            danger,
            premove,
            frame: "#5D3F2B",
            letters: "#EBD6B5",
        },
        BoardTheme::Meadow => Colours {
            plain: ["#EEF0D6", "#7A9E5C"],
            last: ["#FFE07A", "#D9B030"],
            danger,
            premove,
            frame: "#39512F",
            letters: "#D8E3C4",
        },
        BoardTheme::Contrast => Colours {
            plain: ["#FFFFFF", "#7C8798"],
            last: ["#FFD94A", "#E0A800"],
            danger: ["#FF8A8A", "#E0364A"],
            premove: ["#7CC4FF", "#1E7FD6"],
            frame: "#0B1220",
            letters: "#FFFFFF",
        },
    }
}

/// Two small pictures of the squares for the settings.
pub fn sample(theme: BoardTheme) -> [Color; 2] {
    colours(theme).plain.map(hex)
}

#[derive(Resource)]
pub struct Art {
    model: HashMap<Role, Handle<Mesh>>,
    solid: [Handle<StandardMaterial>; 2],
    symbol: HashMap<(bool, Role), Handle<StandardMaterial>>,
    flat: Handle<Mesh>,
    /// Light and dark squares: plain, last move, in danger, planned move.
    square: [[Handle<StandardMaterial>; 2]; 4],
    frame: Handle<StandardMaterial>,
    /// The letters that White can read, and those for Black.
    letters: [Handle<StandardMaterial>; 2],
    dot: Handle<Mesh>,
    corners: Handle<Mesh>,
    ring: Handle<Mesh>,
    mark: Handle<StandardMaterial>,
    alarm: Handle<StandardMaterial>,
    paints: [Handle<StandardMaterial>; 5],
    glow: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct Piece {
    pub side: Side,
    pub role: Role,
    pub at: Square,
    /// Where it comes from and how much of the way it has gone, 0 to 1.
    pub from: Vec3,
    pub time: f32,
}
#[derive(Component)]
pub struct Model;
#[derive(Component)]
pub struct Symbol;
#[derive(Component)]
pub struct Tile(Square);
#[derive(Component)]
pub struct Mark;
#[derive(Component)]
pub struct Letters;

/// What the pointer or the keyboard is doing on the board.
#[derive(Resource, Default)]
pub struct Hand {
    pub drag: Option<Drag>,
    /// The square chosen with the arrow keys.
    pub cursor: Option<Square>,
    /// An arrow that is being drawn.
    drawing: Option<(Square, Square, Paint)>,
    /// It is drawn with the keyboard, so the pointer does not move its end.
    by_keys: bool,
    /// Shows what the computer suggests.
    pub hint: Option<(Square, Square)>,
    /// What screen readers have been told.
    pub said: crate::access::Said,
}

pub struct Drag {
    square: Square,
    /// Where it was touched, in logical pixels.
    start: Vec2,
    pub moved: bool,
    /// It was already selected, so a click without moving puts it down again.
    again: bool,
    /// Where the piece is held, on the plane of the board.
    pub at: Vec3,
}

/// A 4 x 4 picture with the letters A to H and the digits 1 to 8.
fn alphabet(size: u32) -> Vec<u8> {
    let font = skrifa::FontRef::new(include_bytes!("../../../assets/fonts/Figtree-var.ttf")).expect("our own font");
    let place = font.axes().location([("wght", 700.0)]);
    let (outlines, letters) = (font.outline_glyphs(), font.charmap());
    let width = font.glyph_metrics(Size::new(20.0), &place);
    let mut svg = String::new();
    for (i, c) in ('A'..='H').chain('1'..='8').enumerate() {
        let Some(id) = letters.map(c) else { continue };
        let mut pen = SvgPen::new();
        if let Some(glyph) = outlines.get(id) {
            let _ = glyph.draw(DrawSettings::unhinted(Size::new(20.0), &place), &mut pen);
        }
        let x = (i % 4) as f32 * 25.0 + 12.5 - width.advance_width(id).unwrap_or(12.0) / 2.0;
        let y = (i / 4) as f32 * 25.0 + 19.5;
        svg += &format!(r##"<path transform="translate({x} {y}) scale(1 -1)" d="{pen}" fill="#fff"/>"##);
    }
    straight(&pieces::draw(&svg, size))
}

/// Pixels whose colour is not mixed with their transparency, as Bevy wants them.
fn straight(map: &resvg::tiny_skia::Pixmap) -> Vec<u8> {
    let colours = map.pixels().iter().map(|p| p.demultiply());
    colours.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect()
}

/// A flat shape on the board from triangles given as (x, z), looking up.
fn flat(triangles: &[[Vec2; 3]], uv: impl Fn(Vec2) -> Vec2) -> Mesh {
    let mut p: Vec<[f32; 3]> = vec![];
    let mut u: Vec<[f32; 2]> = vec![];
    for t in triangles {
        let [a, b, c] = *t;
        let up = (b - a).perp_dot(c - a) < 0.0;
        for v in if up { [a, b, c] } else { [a, c, b] } {
            p.push([v.x, 0.0, v.y]);
            u.push(uv(v).to_array());
        }
    }
    let count = p.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; p.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, u)
        .with_inserted_indices(Indices::U32((0..count).collect()))
}

fn rect(low: Vec2, high: Vec2) -> [[Vec2; 3]; 2] {
    [[low, vec2(high.x, low.y), high], [low, high, vec2(low.x, high.y)]]
}

/// The letters along the edge of the board as `side` reads them. They are part of the board and turn with it.
fn letters(side: Side) -> Mesh {
    let mut all = vec![];
    let mut from = vec![];
    for i in 0..8usize {
        let near = i as f32 - 3.5;
        let (letter, digit) = if side.is_white() { (i, 15 - i) } else { (7 - i, 8 + i) };
        for (at, n) in [(vec2(near, 4.2), letter), (vec2(-4.2, near), digit)] {
            all.extend(rect(at - 0.15, at + 0.15));
            from.push((at - 0.15, vec2((n % 4) as f32, (n / 4) as f32)));
        }
    }
    let uv = |v: Vec2| {
        let hit = from
            .iter()
            .find(|(at, _)| (v - *at).cmpge(Vec2::splat(-0.01)).all() && (v - *at).cmple(Vec2::splat(0.31)).all());
        hit.map_or(Vec2::ZERO, |(at, cell)| (*cell + ((v - *at) / 0.3).clamp(Vec2::ZERO, Vec2::ONE)) / 4.0)
    };
    let mesh = flat(&all, uv);
    if side.is_white() { mesh } else { mesh.rotated_by(Quat::from_rotation_y(PI)) }
}

/// An arrow between two squares, or a ring around one.
fn arrow(from: Square, to: Square) -> Mesh {
    let (a, b) = (place(from).xz(), place(to).xz());
    let way = (b - a).normalize_or_zero();
    let side = way.perp();
    let (start, neck, tip) = (a + way * 0.32, b - way * 0.34, b + way * 0.06);
    let body = [start - side * 0.09, start + side * 0.09, neck + side * 0.09, neck - side * 0.09];
    flat(
        &[[body[0], body[1], body[2]], [body[0], body[2], body[3]], [neck - side * 0.26, neck + side * 0.26, tip]],
        |_| Vec2::ZERO,
    )
}

fn ring(inner: f32, outer: f32) -> Mesh {
    const N: usize = 40;
    let at = |i: usize, r: f32| Vec2::from_angle(i as f32 / N as f32 * 2.0 * PI) * r;
    let all: Vec<_> = (0..N)
        .flat_map(|i| {
            [[at(i, inner), at(i, outer), at(i + 1, outer)], [at(i, inner), at(i + 1, outer), at(i + 1, inner)]]
        })
        .collect();
    flat(&all, |_| Vec2::ZERO)
}

/// Four corners of a square, a mark that can be told apart without its colour.
fn corners() -> Mesh {
    let all: Vec<_> = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .into_iter()
        .flat_map(|(x, y)| {
            let p = |a: f32, b: f32| vec2(x * a, y * b);
            [
                [p(0.46, 0.46), p(0.18, 0.46), p(0.18, 0.38)],
                [p(0.46, 0.46), p(0.18, 0.38), p(0.38, 0.38)],
                [p(0.46, 0.46), p(0.38, 0.38), p(0.38, 0.18)],
                [p(0.46, 0.46), p(0.38, 0.18), p(0.46, 0.18)],
            ]
        })
        .collect();
    flat(&all, |_| Vec2::ZERO)
}

/// Half the width of the board with its border, and the width of the floor.
const HALF: f32 = 4.4;
const FLOOR: f32 = 21.0;

/// The wooden body of the board with round edges, a little lower than the squares.
fn border() -> Mesh {
    const ROUND: f32 = 0.075;
    let mut side = vec![vec2(0.0, -0.01)];
    side.extend(pieces::arc(HALF - ROUND, -0.01 - ROUND, ROUND, 90.0, 0.0));
    side.extend(pieces::arc(HALF - ROUND, -0.37 + ROUND, ROUND, 0.0, -90.0));
    let lean = |k: usize| {
        let along = side[(k + 1).min(side.len() - 1)] - side[k.saturating_sub(1)];
        vec2(-along.y, along.x).normalize()
    };
    let mut b = pieces::Builder::default();
    for turn in (0..4).map(|i| Quat::from_rotation_y(i as f32 * FRAC_PI_2)) {
        for k in 1..side.len() {
            let [p, q] = [side[k - 1], side[k]];
            // The big flat parts stay flat, only the edge between them is round.
            let [n, m] = if k == 1 { [Vec2::Y; 2] } else { [lean(k - 1), lean(k)] };
            let at = |p: Vec2, end: f32| turn * vec3(p.x, p.y, p.x * end);
            let out = |n: Vec2| turn * n.extend(0.0);
            b.quad([at(q, 1.0), at(q, -1.0), at(p, 1.0), at(p, -1.0)], [out(m), out(m), out(n), out(n)]);
        }
    }
    b.mesh()
}

pub fn setup(
    mut commands: Commands,
    settings: Res<Settings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut picture = |size: u32, rgba: Vec<u8>| {
        images.add(Image::new(
            Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        ))
    };
    let mut symbol = HashMap::new();
    let see_through =
        |c: Color| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
    for side in Side::ALL {
        for role in Role::ALL {
            let rgba = straight(&pieces::symbol(role, side, SYMBOL, false));
            let m = StandardMaterial { base_color_texture: Some(picture(SYMBOL, rgba)), ..see_through(Color::WHITE) };
            symbol.insert((side.is_white(), role), materials.add(m));
        }
    }
    // A pool of warm stage light under the board, and the soft shadow of the board in it.
    let glow = (0..256 * 256)
        .flat_map(|i| {
            let at = vec2((i % 256) as f32 - 127.5, (i / 256) as f32 - 127.5);
            let light = (1.0 - at.length() / 127.5).clamp(0.0, 1.0).powf(1.3);
            let shadow = 1.0 - smooth(0.0, 1.5, at.abs().max_element() * FLOOR / 256.0 - HALF);
            [255, 205, 120, (light * (1.0 - 0.6 * shadow) * 130.0) as u8]
        })
        .collect();
    let glow =
        materials.add(StandardMaterial { base_color_texture: Some(picture(256, glow)), ..see_through(Color::NONE) });
    let abc = picture(1024, alphabet(1024));
    let letters_look = [(); 2].map(|()| {
        materials.add(StandardMaterial { base_color_texture: Some(abc.clone()), ..see_through(Color::NONE) })
    });
    // Only the pieces are polished.
    let mut paint = |c: &str, rough: f32| {
        materials.add(StandardMaterial {
            base_color: hex(c),
            perceptual_roughness: rough,
            reflectance: if rough < 0.4 { 0.5 } else { 0.3 },
            ..default()
        })
    };
    let solid = [paint("#F9F5EC", 0.3), paint("#2B3E68", 0.24)];
    let square = [(); 4].map(|()| [(); 2].map(|()| paint("#FFFFFF", 0.8)));
    let frame = paint("#33496F", 0.42);
    // The horse takes longest, so the others are made at the same time.
    let model = std::thread::scope(|all| {
        let work = Role::ALL.map(|r| (r, all.spawn(move || pieces::model(r))));
        work.map(|(r, w)| (r, w.join().expect("a piece")))
    });
    let art = Art {
        model: model.into_iter().map(|(r, m)| (r, meshes.add(m))).collect(),
        solid,
        symbol,
        flat: meshes.add(Plane3d::default().mesh().size(0.98, 0.98)),
        square,
        frame,
        letters: letters_look,
        dot: meshes.add(ring(0.0, 0.14)),
        corners: meshes.add(corners()),
        ring: meshes.add(ring(0.38, 0.46)),
        mark: materials.add(StandardMaterial { base_color: hex("#F0A92E"), unlit: true, ..default() }),
        alarm: materials.add(StandardMaterial { base_color: hex("#8E1B2C"), unlit: true, ..default() }),
        paints: ["#2FA866", "#D9434F", "#F0B429", "#3D83E8", "#FFC247"]
            .map(|c| materials.add(see_through(hex(c).with_alpha(0.82)))),
        glow,
    };
    dye(&art, settings.theme, &mut materials);
    let tile = meshes.add(Plane3d::default().mesh().size(1.0, 1.0));
    for s in Square::ALL {
        commands.spawn((
            Tile(s),
            NoFrustumCulling,
            Mesh3d(tile.clone()),
            MeshMaterial3d(art.square[0][usize::from(s.is_dark())].clone()),
            Transform::from_translation(place(s)),
        ));
    }
    commands.spawn((Mesh3d(meshes.add(border())), MeshMaterial3d(art.frame.clone()), Transform::default()));
    for (side, look) in Side::ALL.into_iter().zip(&art.letters) {
        let at = Transform::from_xyz(0.0, 0.002, 0.0);
        commands.spawn((
            Letters,
            NoFrustumCulling,
            Mesh3d(meshes.add(letters(side))),
            MeshMaterial3d(look.clone()),
            at,
        ));
    }
    let floor = meshes.add(Plane3d::default().mesh().size(FLOOR, FLOOR));
    commands.spawn((Mesh3d(floor), MeshMaterial3d(art.glow.clone()), Transform::from_xyz(0.0, -0.4, 0.0)));
    commands.spawn((
        DirectionalLight { illuminance: SUN, color: hex("#FFF8EA"), shadow_maps_enabled: true, ..default() },
        Transform::default(),
    ));
    commands.insert_resource(art);
}

fn dye(art: &Art, theme: BoardTheme, materials: &mut Assets<StandardMaterial>) {
    let c = colours(theme);
    for (pair, colour) in art.square.iter().zip([c.plain, c.last, c.danger, c.premove]) {
        for (h, colour) in pair.iter().zip(colour) {
            if let Some(mut m) = materials.get_mut(h) {
                m.base_color = hex(colour);
            }
        }
    }
    if let Some(mut m) = materials.get_mut(&art.frame) {
        m.base_color = hex(c.frame);
    }
}

/// Makes the pieces on the board match the game.
pub fn sync(
    mut commands: Commands,
    (mut table, mut preview): (ResMut<Table>, ResMut<Preview>),
    nav: Res<Nav>,
    settings: Res<Settings>,
    art: Res<Art>,
    mut done: Local<Option<(bool, u32, Board)>>,
    mut pieces: Query<(Entity, &mut Piece, &Transform)>,
    mut theatre: ResMut<Theatre>,
    mut actors: Query<(Entity, &mut Actor)>,
    mut view: ResMut<View>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let editing = nav.screen == Screen::Editor;
    let other = preview.bypass_change_detection().table_mut();
    let shown = other.is_some();
    let table = other.unwrap_or(table.bypass_change_detection());
    let board = if editing { nav.editor.board() } else { table.position().board() };
    if done.as_ref().is_some_and(|d| (d.0, d.1) == (shown, table.version) && d.2 == *board) {
        return;
    }
    let board = board.clone();
    *done = Some((shown, table.version, board.clone()));
    redraw.write(RequestRedraw);
    // Later changes, such as selecting a piece, do not move anything. They must not repeat the last movement.
    let change = std::mem::take(&mut table.change);
    let mut missing: Vec<_> = board.into_iter().collect();
    let mut spare = Vec::new();
    for (e, p, t) in &pieces {
        match missing.iter().position(|(s, q)| *s == p.at && q.color == p.side && q.role == p.role) {
            Some(i) => {
                missing.swap_remove(i);
            }
            None => spare.push((e, p.side, p.role, t.translation)),
        }
    }
    if missing.is_empty() && spare.is_empty() {
        return;
    }
    if let Some(w) = theatre.winner() {
        theatre.finish(&mut commands, &mut view, pieces.get_mut(w).ok().map(|p| p.1.into_inner()), &mut actors);
    }
    let step = table.tree().step(table.at).filter(|_| change == Change::Forward).cloned();
    let slide = change != Change::Jump && !settings.calm;
    let mut mover = None;
    for (s, q) in missing {
        // A piece that left its square moves here, so it slides instead of jumping.
        if let Some(i) = spare.iter().position(|x| x.1 == q.color && x.2 == q.role) {
            let (e, _, _, from) = spare.swap_remove(i);
            if let Ok((_, mut p, _)) = pieces.get_mut(e) {
                (p.at, p.from, p.time) = (s, from, if slide { 0.0 } else { 1.0 });
            }
            if step.as_ref().is_some_and(|m| m.to == s) {
                mover = Some(e);
            }
            continue;
        }
        let promoted = step.as_ref().is_some_and(|m| m.to == s && m.promotion.is_some());
        let mut spawned = commands.spawn((
            Piece { side: q.color, role: q.role, at: s, from: place(s), time: 1.0 },
            Transform::from_translation(place(s)),
            Visibility::default(),
        ));
        if promoted {
            mover = Some(spawned.id());
        }
        let white = q.color.is_white();
        spawned.with_children(|c| {
            c.spawn((
                Model,
                NoFrustumCulling,
                Mesh3d(art.model[&q.role].clone()),
                MeshMaterial3d(art.solid[usize::from(!white)].clone()),
                Transform::from_rotation(pieces::facing(q.role, q.color)),
            ));
            c.spawn((
                Symbol,
                NoFrustumCulling,
                Mesh3d(art.flat.clone()),
                MeshMaterial3d(art.symbol[&(white, q.role)].clone()),
                Transform::from_xyz(0.0, 0.012, 0.0),
            ));
        });
    }
    let captures = match table.captures {
        Some(c) if !settings.calm => c,
        _ => settings.captures_for(table.game.control),
    };
    theatre.encore = step.is_some() && captures != Captures::Plain && table.position().is_checkmate();
    for (e, side, role, at) in spare {
        // When several moves come at once, some pieces were captured before the last move, and it has nothing to do with
        // them.
        let last = step.as_ref().and_then(|m| m.captured.map(|(_, on)| (!m.side, on)));
        let taken = pieces.get(e).is_ok_and(|(_, p, _)| last == Some((side, p.at)));
        match (mover, &step) {
            (Some(winner), Some(m)) if captures != Captures::Plain && taken && theatre.ready(&actors) => {
                if let Ok((_, mut p, _)) = pieces.get_mut(winner) {
                    p.time = 0.0;
                }
                theatre.begin(&mut commands, &mut view, m, captures, winner, (e, role, at));
            }
            _ => commands.entity(e).despawn(),
        }
    }
}

/// Starts the finale after a checkmate, once the last move has been shown.
pub fn curtain(
    mut commands: Commands,
    (table, preview): (Res<Table>, Res<Preview>),
    settings: Res<Settings>,
    mut theatre: ResMut<Theatre>,
    mut view: ResMut<View>,
    pieces: Query<(Entity, &Piece)>,
    actors: Query<(Entity, &mut Actor)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if !theatre.encore {
        return;
    }
    redraw.write(RequestRedraw);
    if theatre.playing() || pieces.iter().any(|p| p.1.time < 1.0) {
        return;
    }
    theatre.encore = false;
    let table = preview.table().unwrap_or(&table);
    let find =
        |side, role, at| pieces.iter().find(|(_, p)| p.side == side && p.role == role && p.at == at).map(|p| p.0);
    let Some(step) = table.tree().step(table.at).filter(|_| theatre.ready(&actors)) else { return };
    let Some(king) = table.position().our(Role::King).first() else { return };
    let role = step.promotion.unwrap_or(step.role);
    if let (Some(hero), Some(loser)) = (find(step.side, role, step.to), find(!step.side, Role::King, king)) {
        let style = table.captures.unwrap_or(settings.captures);
        let hero = (hero, step.side, role, place(step.to));
        theatre.finale(&mut commands, &mut view, style, hero, (loser, place(king)));
    }
}

/// Everything the marks depend on. They are drawn again only when it changes.
#[derive(PartialEq, Clone)]
pub struct Shown {
    /// The preview has versions of its own.
    version: (bool, u32),
    cursor: Option<Square>,
    drawing: Option<(Square, Square, Paint)>,
    hint: Option<(Square, Square)>,
    looks: (bool, bool, bool),
}

/// Shows on the squares what can be done and what has just happened.
pub fn marks(
    mut commands: Commands,
    (table, preview): (Res<Table>, Res<Preview>),
    nav: Res<Nav>,
    mut shown: Local<Option<Shown>>,
    settings: Res<Settings>,
    hand: Res<Hand>,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tiles: Query<(&Tile, &mut MeshMaterial3d<StandardMaterial>)>,
    old: Query<Entity, With<Mark>>,
) {
    let editing = nav.screen == Screen::Editor;
    let table = preview.table().unwrap_or(&table);
    let now = Shown {
        version: (preview.table().is_some(), table.version),
        cursor: hand.cursor,
        drawing: hand.drawing,
        hint: hand.hint,
        looks: (settings.show_moves, settings.clear_marks, editing),
    };
    if shown.as_ref() == Some(&now) {
        return;
    }
    *shown = Some(now);
    let turn = table.position().turn();
    let targets = if settings.show_moves { table.targets() } else { vec![] };
    let danger: Vec<Square> = targets.iter().filter_map(|&m| captured(m).map(|c| c.1)).collect();
    let check = table.position().is_check().then(|| table.position().our(Role::King).first()).flatten();
    let last = table.tree().step(table.at).map(|s| (s.from, s.to));
    let either = |pair: Option<(Square, Square)>, s: Square| pair.is_some_and(|(a, b)| a == s || b == s);
    for (t, mut m) in &mut tiles {
        let look = if editing {
            0
        } else if danger.contains(&t.0) || check == Some(t.0) {
            2
        } else if either(table.premove, t.0) {
            3
        } else {
            usize::from(either(last, t.0) || table.selected == Some(t.0) || either(table.promoting, t.0))
        };
        m.set_if_neq(MeshMaterial3d(art.square[look][usize::from(t.0.is_dark())].clone()));
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    let mut put = |mesh: Handle<Mesh>, look: &Handle<StandardMaterial>, at: Vec3| {
        commands.spawn((
            Mark,
            NoFrustumCulling,
            Mesh3d(mesh),
            MeshMaterial3d(look.clone()),
            Transform::from_translation(at),
        ));
    };
    let low = Vec3::Y * 0.006;
    if let Some(s) = hand.cursor {
        put(art.corners.clone(), &art.mark, place(s) + low * 1.5);
    }
    if editing {
        return;
    }
    for s in targets.iter().map(|&m| landing(m, turn)).filter(|s| !danger.contains(s)) {
        put(art.dot.clone(), &art.mark, place(s) + low);
    }
    if settings.clear_marks {
        danger.iter().chain(&check).for_each(|&s| put(art.corners.clone(), &art.alarm, place(s) + low));
        if let Some(s) = table.selected {
            put(art.ring.clone(), &art.alarm, place(s) + low);
        }
    }
    let high = Vec3::Y * 0.02;
    let mut shape = |from: Square, to: Square, look: usize| {
        if from == to {
            put(art.ring.clone(), &art.paints[look], place(from) + high);
        } else {
            put(meshes.add(arrow(from, to)), &art.paints[look], high);
        }
    };
    if table.purpose == Purpose::Study {
        for s in &table.tree().node(table.at).shapes {
            shape(s.from, s.to, paint_index(s.paint));
        }
    }
    if let Some((from, to, paint)) = hand.drawing {
        shape(from, to, paint_index(paint));
    }
    if let Some((from, to)) = hand.hint {
        shape(from, to, 4);
    }
}

fn paint_index(p: Paint) -> usize {
    match p {
        Paint::Green => 0,
        Paint::Red => 1,
        Paint::Yellow => 2,
        Paint::Blue => 3,
    }
}

#[derive(Default, PartialEq, Debug)]
pub enum Stage {
    #[default]
    Done,
    Resting,
    Turning,
}

/// Two people at one computer: turns the board to the player on move, once the pieces have stood still for a moment.
/// In all other games the board is set right once, at the beginning.
#[derive(Default)]
pub struct Turner {
    round: u32,
    moves: usize,
    stage: Stage,
    still_since: Option<Duration>,
}

pub fn auto_turn(
    time: Res<Time>,
    table: Res<Table>,
    settings: Res<Settings>,
    pieces: Query<&Piece>,
    theatre: Res<Theatre>,
    mut view: ResMut<View>,
    mut state: Local<Turner>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let turns = table.purpose == Purpose::Play && table.shared() && settings.turn_board;
    if state.round != table.round {
        *state = Turner { round: table.round, moves: table.game.len(), ..Turner::default() };
        view.changing_sides = false;
        match table.purpose {
            Purpose::Show => {}
            Purpose::Study => view.sit(Side::White),
            Purpose::Play if table.shared() && !turns => view.sit(Side::White),
            Purpose::Play => view.sit(table.me()),
        }
        // Players sit down before the game, so there is nothing to turn when it starts.
        if table.purpose == Purpose::Play && table.game.is_empty() {
            view.arrive_side();
        }
    }
    if state.moves != table.game.len() {
        state.moves = table.game.len();
        if turns {
            (state.still_since, state.stage) = (None, Stage::Resting);
            view.changing_sides = true;
        }
    }
    if state.stage == Stage::Done {
        return;
    }
    redraw.write(RequestRedraw);
    if state.stage == Stage::Turning {
        // The last two degrees are too small to see, so the clock does not wait for them.
        if (view.yaw - view.yaw_to).abs() < 0.035 {
            state.stage = Stage::Done;
            view.changing_sides = false;
        }
    } else if theatre.playing() || pieces.iter().any(|p| p.time < 1.0) {
        state.still_since = None;
    } else if time.elapsed() - *state.still_since.get_or_insert(time.elapsed()) >= REST_BEFORE_TURN {
        state.stage = Stage::Turning;
        if turns && !table.game.is_over() {
            view.sit(table.game.turn());
        }
    }
}

/// Moves the pieces to their squares and keeps a dragged one under the pointer.
pub fn slide(
    time: Res<Time>,
    view: Res<View>,
    hand: Res<Hand>,
    mut pieces: Query<(&mut Piece, &mut Transform), Without<Acting>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let dt = time.delta_secs().min(0.05);
    let front = Quat::from_rotation_y(view.yaw + view.focus_yaw) * Vec3::Z;
    for (mut p, mut t) in &mut pieces {
        let mut to = *t;
        if let Some(d) = hand.drag.as_ref().filter(|d| d.moved && d.square == p.at) {
            to.translation = d.at + Vec3::Y * (0.03 + 0.35 * view.tilt);
            p.from = to.translation;
            p.time = 0.4;
        } else if p.time < 1.0 {
            p.time = (p.time + dt / SLIDE_SECONDS).min(1.0);
            let k = smooth(0.0, 1.0, p.time);
            let hop = if p.role == Role::Knight { 0.9 } else { 0.12 } * view.tilt;
            to.translation = p.from.lerp(place(p.at), k) + Vec3::Y * (hop * (k * PI).sin() + 0.001);
            redraw.write(RequestRedraw);
        } else {
            to.translation = place(p.at);
        }
        // Pieces between the audience and a scene duck down, so that everybody can see.
        let blocks = smooth(0.3, 0.9, (to.translation - view.focus_at).dot(front));
        to.scale = vec3(1.0, 1.0 - 0.72 * blocks * smooth(0.0, 1.0, view.focus) * view.tilt, 1.0);
        t.set_if_neq(to);
    }
}

/// Symbols fade out and models rise out of the board while it tilts.
pub fn paint(
    view: Res<View>,
    art: Res<Art>,
    settings: Res<Settings>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut models: Query<(&mut Transform, &mut Visibility), (With<Model>, Without<Symbol>)>,
    mut symbols: Query<(&mut Transform, &mut Visibility), (With<Symbol>, Without<Model>)>,
    mut edge: Query<&mut Visibility, (With<Letters>, Without<Symbol>, Without<Model>)>,
    mut last: Local<Option<(f32, f32, BoardTheme)>>,
) {
    let (flat, rise) = (1.0 - smooth(0.05, 0.45, view.tilt), smooth(0.12, 0.75, view.tilt));
    let now = (view.tilt, view.yaw, settings.theme);
    if *last != Some(now) {
        let old = last.replace(now);
        if old.is_none_or(|o| o.2 != now.2) {
            dye(&art, settings.theme, &mut materials);
        }
        if old.is_none_or(|o| o.0 != now.0) {
            for h in art.symbol.values() {
                if let Some(mut m) = materials.get_mut(h) {
                    m.base_color = Color::WHITE.with_alpha(flat);
                }
            }
            if let Some(mut m) = materials.get_mut(&art.glow) {
                m.base_color = Color::WHITE.with_alpha(smooth(0.2, 1.0, view.tilt));
            }
        }
        // Each player sees only the letters that stand upright for them.
        let colour = hex(colours(settings.theme).letters);
        for (h, facing) in art.letters.iter().zip([view.yaw.cos(), -view.yaw.cos()]) {
            if let Some(mut m) = materials.get_mut(h) {
                m.base_color = colour.with_alpha(smooth(0.05, 0.75, facing));
            }
        }
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (mut t, mut v) in &mut models {
        let scale = vec3(1.0, rise.max(0.01), 1.0);
        if t.scale != scale {
            t.scale = scale;
        }
        v.set_if_neq(show(rise > 0.01));
    }
    for (mut t, mut v) in &mut symbols {
        let turn = Quat::from_rotation_y(view.yaw);
        if t.rotation != turn {
            t.rotation = turn;
        }
        v.set_if_neq(show(flat > 0.01));
    }
    for mut v in &mut edge {
        v.set_if_neq(show(settings.coordinates));
    }
}

/// Everything needed to know what the pointer is over.
pub struct Sight<'a> {
    pub camera: &'a Camera,
    pub at: &'a GlobalTransform,
}

impl Sight<'_> {
    /// Where a square is on the screen, in the units of the interface.
    pub fn on_screen(&self, ui: &egui::Ui, s: Square) -> Option<egui::Pos2> {
        let p = self.camera.world_to_viewport(self.at, place(s)).ok()? / ui.ctx().zoom_factor();
        Some(egui::pos2(p.x, p.y))
    }
}

/// Reacts to the pointer on the board: click, drag, turning with the right button, and drawing arrows in a study.
pub fn touch(
    ui: &egui::Ui,
    area: &egui::Response,
    sight: &Sight,
    table: &mut ResMut<Table>,
    hand: &mut ResMut<Hand>,
    view: &mut View,
    theatre: &mut Theatre,
    now: Duration,
) {
    let zoom = ui.ctx().zoom_factor();
    let (at, pressed, released, right, right_up, delta, mods) = ui.input(|i| {
        (
            i.pointer.interact_pos().map(|p| vec2(p.x, p.y) * zoom),
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.button_pressed(egui::PointerButton::Secondary),
            i.pointer.button_released(egui::PointerButton::Secondary),
            i.pointer.delta(),
            i.modifiers,
        )
    });
    let Some(at) = at else { return };
    let square = square_at(sight.camera, sight.at, at);
    let over = area.contains_pointer();
    if theatre.playing() {
        if pressed && over {
            theatre.skip();
        }
        return;
    }
    if pressed && over {
        hand.cursor = None;
        hand.stop_marking();
        if let Some(s) = square {
            press(table, hand, s, at, now);
        }
    }
    let point = point_at(sight.camera, sight.at, at);
    if hand.drag.is_some()
        && let Some(point) = point
    {
        let d = hand.drag.as_mut().expect("checked above");
        if d.at != point {
            d.at = point.clamp(vec3(-4.4, 0.0, -4.4), vec3(4.4, 0.0, 4.4));
            d.moved |= d.start.distance(at) > 6.0;
        }
        ui.ctx().set_cursor_icon(if d.moved { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        if released {
            let d = hand.drag.take().expect("checked above");
            let same = square == Some(d.square);
            if d.moved && !same {
                if let Some(s) = square {
                    table.click(s, now);
                }
            } else if !d.moved && d.again {
                table.click(d.square, now);
            }
        }
    } else if over
        && let Some(s) = square
        && (table.targets().iter().any(|&m| table.hits(m).contains(&s)) || table.can_grab(s))
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // The right button draws in a study seen from above, and turns the board otherwise.
    if table.purpose == Purpose::Study && !view.is_3d() {
        let paint = paint_for(mods);
        if right && over {
            hand.stop_marking();
            hand.drawing = square.map(|s| (s, s, paint));
        }
        if let (Some((from, to, paint)), Some(s), false) = (hand.drawing, square, hand.by_keys)
            && to != s
        {
            hand.drawing = Some((from, s, paint));
        }
        if right_up && let Some((from, to, paint)) = hand.drawing.take() {
            table.draw(Shape { paint, from, to });
        }
    } else if area.dragged_by(egui::PointerButton::Secondary) && delta != egui::Vec2::ZERO {
        view.yaw_to -= delta.x * zoom * 0.008;
        view.tilt_to = (view.tilt_to - delta.y * zoom * 0.004).clamp(0.0, 1.0);
        (view.yaw, view.tilt) = (view.yaw_to, view.tilt_to);
    }
}

fn press(table: &mut Table, hand: &mut Hand, s: Square, at: Vec2, now: Duration) {
    let target = table.targets().iter().any(|&m| table.hits(m).contains(&s));
    let again = table.selected == Some(s);
    if !target && table.grab(s) {
        hand.drag = Some(Drag { square: s, start: at, moved: false, again, at: place(s) });
    } else {
        table.click(s, now);
    }
}

/// Shift is red, Alt is blue, and Ctrl (or the command key) is yellow.
fn paint_for(with: egui::Modifiers) -> Paint {
    match (with.shift, with.alt, with.command) {
        (true, _, _) => Paint::Red,
        (_, true, _) => Paint::Blue,
        (_, _, true) => Paint::Yellow,
        _ => Paint::Green,
    }
}

impl Hand {
    fn stop_marking(&mut self) {
        if self.by_keys {
            (self.drawing, self.by_keys) = (None, false);
        }
    }

    /// Shows the frame for the arrow keys, or takes it away.
    pub fn frame(&mut self, table: &Table, view: &View) {
        self.stop_marking();
        self.cursor = if self.cursor.is_some() { None } else { Some(start(table, view)) };
    }
}

/// Where the frame appears: on the piece in the hand, or on the king's pawn of whoever sits in front of the board.
fn start(table: &Table, view: &View) -> Square {
    table.selected.unwrap_or(view.near().fold_wb(Square::E2, Square::E7))
}

/// With Shift, the arrow keys turn and tilt the board, like dragging with the right button.
pub fn look_around(ctx: &egui::Context, view: &mut View) {
    let (x, y) = arrows(ctx, true);
    if (x, y) != (0, 0) {
        view.yaw_to -= 0.09 * x as f32;
        view.tilt_to = (view.tilt_to + 0.06 * y as f32).clamp(0.0, 1.0);
        (view.yaw, view.tilt) = (view.yaw_to, view.tilt_to);
    }
}

/// The arrow keys move the frame. It appears on the first square.
pub fn walk(ctx: &egui::Context, first: Square, hand: &mut Hand, view: &View) {
    let step = arrows(ctx, false);
    if step == (0, 0) {
        return;
    }
    let k = if view.near().is_white() { 1 } else { -1 };
    let go = |a: u32, d: i32| (a as i32 + d * k).clamp(0, 7) as u32;
    // The first press only shows where the frame is.
    let new = hand.cursor.map_or(first, |old| {
        Square::from_coords(
            pawntale_core::shakmaty::File::new(go(old.file().into(), step.0)),
            pawntale_core::shakmaty::Rank::new(go(old.rank().into(), step.1)),
        )
    });
    hand.cursor = Some(new);
    if hand.by_keys
        && let Some((_, to, _)) = &mut hand.drawing
    {
        *to = new;
    }
}

/// The arrow keys move a frame over the board, and enter or space does what a click would do.
pub fn keys(ctx: &egui::Context, table: &mut Table, hand: &mut Hand, view: &View, now: Duration) {
    walk(ctx, start(table, view), hand, view);
    if let Some(s) = hand.cursor
        && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space))
    {
        table.click(s, now);
    }
}

/// Marks the square with the frame, or draws an arrow: once where it starts, and once where it ends.
pub fn mark(table: &mut Table, hand: &mut Hand, view: &View, with: egui::Modifiers) {
    let Some(at) = hand.cursor else {
        hand.frame(table, view);
        return;
    };
    match hand.drawing.take().filter(|_| hand.by_keys) {
        Some((from, to, paint)) => {
            hand.by_keys = false;
            table.draw(Shape { paint, from, to });
        }
        None => {
            hand.by_keys = true;
            hand.drawing = Some((at, at, paint_for(with)));
        }
    }
}

/// Escape gives up one thing after the other: the arrow, the piece in the hand, the frame.
pub fn let_go(table: &mut Table, hand: &mut Hand) {
    if hand.by_keys {
        hand.stop_marking();
    } else if table.selected.is_some() || table.premove.is_some() {
        table.let_go();
    } else {
        hand.cursor = None;
    }
}

#[cfg(test)]
mod tests {
    use pawntale_core::{Start, TimeControl};

    use super::*;
    use crate::{
        camera::{self, BoardCamera},
        table::Seat,
    };

    #[test]
    fn letters_are_where_the_players_expect_them() {
        let ink = |p: &[u8], cell: usize| {
            let (x, y) = (cell % 4 * 64, cell / 4 * 64);
            (0..64 * 64).filter(|i| p[((y + i / 64) * 256 + x + i % 64) * 4 + 3] > 128).count()
        };
        let p = alphabet(256);
        assert!((0..16).all(|c| (100..2000).contains(&ink(&p, c))), "every cell has a letter");
        // The I-like digit 1 has the least ink of all.
        assert_eq!((0..16).min_by_key(|&c| ink(&p, c)), Some(8));
        for side in Side::ALL {
            let mesh = letters(side);
            let uv = mesh.attribute(Mesh::ATTRIBUTE_UV_0).unwrap().len();
            assert_eq!(uv, 16 * 6);
        }
    }

    fn world(moves: &str) -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<View>()
            .init_resource::<Table>()
            .init_resource::<Theatre>()
            .init_resource::<Hand>()
            .insert_resource(Settings { turn_board: true, ..default() })
            .add_message::<RequestRedraw>();
        // The same order as in the app.
        app.add_systems(Update, (auto_turn, camera::animate, slide, tick).chain());
        app.world_mut().spawn((BoardCamera, Transform::default(), Projection::default(), Camera::default()));
        app.world_mut().spawn(DirectionalLight::default());
        app.world_mut().spawn((
            Piece { side: Side::White, role: Role::Pawn, at: Square::E4, from: place(Square::E2), time: 1.0 },
            Transform::default(),
        ));
        let mut t = app.world_mut().resource_mut::<Table>();
        t.start(Start::default(), Some(TimeControl::minutes(10)), Default::default(), [Seat::Here; 2]);
        app.update();
        play(&mut app, moves);
        app
    }

    fn tick(time: Res<Time>, view: Res<View>, mut table: ResMut<Table>) {
        table.tick(time.elapsed(), view.changing_sides);
    }

    fn play(app: &mut App, moves: &str) {
        let now = app.world().resource::<Time>().elapsed();
        let mut t = app.world_mut().resource_mut::<Table>();
        for m in moves.split_whitespace() {
            let mv = t.tree().read_move(t.at, m).unwrap();
            t.play(mv, now);
        }
    }

    /// Runs the real animation in steps of 10 ms after a move. Returns when the piece stopped, when the board
    /// started to turn and when a clock started to run.
    fn watch(app: &mut App) -> (Option<u32>, Option<u32>, Option<u32>) {
        let before = app.world().resource::<View>().yaw_to;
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
            if app.world().resource::<Table>().clock.running().is_some() {
                ticking.get_or_insert(ms);
            }
        }
        (stopped, turned, ticking)
    }

    #[test]
    fn board_turns_half_a_second_after_the_move_has_finished() {
        let mut app = world("");
        assert_eq!(app.world().resource::<View>().near(), Side::White);
        play(&mut app, "e4");
        let (stopped, turned, ticking) = watch(&mut app);
        let (stopped, turned) = (stopped.expect("the piece arrives"), turned.expect("the board turns"));
        assert!((500..=520).contains(&(turned - stopped)), "stopped at {stopped} ms, turned at {turned} ms");
        assert_eq!(app.world().resource::<View>().near(), Side::Black);
        // The next clock waits until the board has turned (D-041).
        let ticking = ticking.expect("the clock runs");
        assert!((600..=900).contains(&(ticking - turned)), "turned at {turned} ms, clock at {ticking} ms");
        assert_eq!(app.world().resource::<Table>().clock.running(), Some(Side::Black));

        play(&mut app, "e5");
        assert!(watch(&mut app).1.is_some());
        assert_eq!(app.world().resource::<View>().near(), Side::White);

        // Taking a move back also shows the board to the player on move.
        app.world_mut().resource_mut::<Table>().take_back(1);
        assert!(watch(&mut app).1.is_some());
        assert_eq!(app.world().resource::<View>().near(), Side::Black);

        // Switched off, the board stays where it is and the clock starts at once.
        app.world_mut().resource_mut::<Settings>().turn_board = false;
        play(&mut app, "e5");
        let (_, turned, ticking) = watch(&mut app);
        assert_eq!((turned, ticking.map(|ms| ms <= 20)), (None, Some(true)));
    }

    #[test]
    fn against_the_computer_the_board_never_turns() {
        let mut app = world("");
        let mut t = app.world_mut().resource_mut::<Table>();
        t.start(Start::default(), None, Default::default(), [Seat::Computer(1), Seat::Here]);
        app.update();
        assert_eq!(app.world().resource::<View>().near(), Side::Black, "the player plays Black");
        play(&mut app, "e4");
        assert_eq!(watch(&mut app).1, None);
    }
}
