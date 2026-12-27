// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dramatic captures: both pieces turn into characters, act out the capture, and the winner turns back into a piece.
use std::{collections::HashMap, f32::consts::TAU, time::Duration};

use bevy::{camera::visibility::NoFrustumCulling, gltf::Gltf, prelude::*, window::RequestRedraw, world_serialization::WorldInstanceReady};
use shakmaty::{Color as Side, Role};

use crate::{Piece, Record, View, hex, pieces, place, smooth};

/// Height of a character compared to its file. A king is about 1.5 squares high.
const SIZE: f32 = 0.6;
/// How far from the victim the attacker stops.
const REACH: f32 = 0.85;

pub fn plugin(app: &mut App) {
    app.init_resource::<Theatre>().add_systems(Startup, load).add_systems(Update, (hire, puffs));
}

struct Costume {
    file: &'static str,
    /// Hats and things in hands. The files contain several, everything not named here is hidden.
    props: &'static [&'static str],
    crown: bool,
    attack: &'static str,
    /// When the attack hits, in seconds.
    hit: f32,
}

const KINDS: [(Side, Role); 12] = {
    use {Role::*, Side::*};
    [(White, Pawn), (White, Knight), (White, Bishop), (White, Rook), (White, Queen), (White, King), (Black, Pawn), (Black, Knight), (Black, Bishop), (Black, Rook), (Black, Queen), (Black, King)]
};

const CHOP: (&str, f32) = ("1H_Melee_Attack_Chop", 0.5);
const SLICE: (&str, f32) = ("1H_Melee_Attack_Slice_Diagonal", 0.45);
const STAB: (&str, f32) = ("1H_Melee_Attack_Stab", 0.6);
const SMASH: (&str, f32) = ("2H_Melee_Attack_Chop", 0.8);
const SPIN: (&str, f32) = ("2H_Melee_Attack_Spin", 0.9);

/// Both sides have the same characters. Only the colour of the clothes tells them apart.
fn costume(role: Role) -> Costume {
    let (file, props, (attack, hit)): (_, &[&str], _) = match role {
        Role::Pawn => ("rogue", &["Knife"], STAB),
        Role::Knight => ("knight", &["Knight_Helmet", "1H_Sword", "Round_Shield"], SLICE),
        Role::Bishop => ("mage", &["Mage_Hat", "2H_Staff"], SMASH),
        Role::Rook => ("barbarian", &["Barbarian_Hat", "2H_Axe"], SPIN),
        Role::Queen => ("mage", &["1H_Wand"], CHOP),
        Role::King => ("knight", &["2H_Sword"], SMASH),
    };
    Costume { file, props, crown: matches!(role, Role::Queen | Role::King), attack, hit }
}

const FALL: &str = "Death_A";

/// What a part of the clothes is made of.
#[derive(Clone, Copy)]
enum Stuff {
    Cloth,
    Lining,
    Leather,
    Steel,
    DarkSteel,
    Trim,
    Fur,
}

/// The lightest and the darkest shade of a material.
fn shades(side: Side, stuff: Stuff) -> [[u8; 3]; 2] {
    use {Side::*, Stuff::*};
    match (side, stuff) {
        (White, Cloth) => [[0xF7, 0xF8, 0xFB], [0xB9, 0xC4, 0xD6]],
        (White, Lining) => [[0xC5, 0xD8, 0xF0], [0x7E, 0x9C, 0xC4]],
        (White, Leather) => [[0xE6, 0xD6, 0xB8], [0xA8, 0x8C, 0x62]],
        (White, Steel) => [[0xF2, 0xF6, 0xFB], [0x8C, 0x9A, 0xB0]],
        (White, DarkSteel) => [[0xC3, 0xCD, 0xDB], [0x77, 0x85, 0x9B]],
        (White, Fur) => [[0xFB, 0xF7, 0xEE], [0xC9, 0xBF, 0xAE]],
        (Black, Cloth) => [[0x3A, 0x4A, 0x78], [0x0D, 0x15, 0x30]],
        (Black, Lining) => [[0x56, 0x6A, 0xA0], [0x1E, 0x2B, 0x52]],
        (Black, Leather) => [[0x45, 0x48, 0x58], [0x15, 0x17, 0x1F]],
        (Black, Steel) => [[0x6A, 0x76, 0x94], [0x1D, 0x24, 0x39]],
        (Black, DarkSteel) => [[0x42, 0x4B, 0x63], [0x12, 0x17, 0x25]],
        (Black, Fur) => [[0x3B, 0x3A, 0x45], [0x0E, 0x0E, 0x14]],
        (_, Trim) => [[0xFF, 0xD8, 0x77], [0xD8, 0x92, 0x2B]],
    }
}

/// The picture of a character is a grid of 8 x 4 cells with one material in each. These are the cells with clothes:
/// column, row, material. Skin, hair, eyes and weapons are not listed and keep their colours.
fn clothes(file: &str) -> &'static [(usize, usize, Stuff)] {
    use Stuff::*;
    match file {
        "rogue" => &[(0, 1, Lining), (1, 1, Cloth), (3, 0, Steel), (3, 2, Leather), (5, 0, Leather), (5, 2, Leather), (6, 0, Leather), (7, 1, Leather)],
        "knight" => &[(0, 1, Cloth), (1, 1, Trim), (2, 1, Steel), (3, 0, Steel), (7, 0, Steel), (4, 0, DarkSteel), (7, 1, DarkSteel), (6, 0, Leather)],
        "mage" => &[(0, 1, Cloth), (1, 1, Cloth), (7, 1, Cloth), (2, 1, Lining), (0, 2, Lining), (2, 2, Lining), (5, 0, Trim), (3, 0, Steel), (4, 0, Steel), (3, 2, Leather)],
        "barbarian" => &[(0, 1, Cloth), (1, 1, Cloth), (2, 1, Lining), (7, 0, Fur), (3, 0, Steel), (3, 2, Leather), (6, 0, Leather), (7, 1, Leather), (7, 2, Leather)],
        _ => &[],
    }
}

/// Dyes the clothes. Light and dark places stay where they were.
fn dye(data: &mut [u8], width: usize, cells: &[(usize, usize, Stuff)], side: Side) {
    let height = data.len() / 4 / width;
    let (w, h) = (width / 8, height / 4);
    let light = |p: &[u8]| 0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]);
    for &(column, row, stuff) in cells {
        let spots = (0..w * h).map(|i| ((row * h + i / w) * width + column * w + i % w) * 4);
        let (low, high) = spots.clone().fold((255f32, 0f32), |(a, b), i| (a.min(light(&data[i..])), b.max(light(&data[i..]))));
        let [bright, dark] = shades(side, stuff);
        for i in spots {
            let k = (light(&data[i..]) - low) / (high - low).max(1.0);
            for c in 0..3 {
                data[i + c] = (f32::from(dark[c]) + (f32::from(bright[c]) - f32::from(dark[c])) * k) as u8;
            }
        }
    }
}

/// How captures are shown.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Captures {
    /// The piece just moves.
    Plain,
    /// About two seconds, and the camera stays where it is.
    Short,
    /// The whole story from close by. Meant for the child profile.
    Full,
}

#[derive(Resource)]
pub struct Theatre {
    pub captures: Captures,
    scene: Option<Scene>,
}

impl Default for Theatre {
    fn default() -> Self {
        Self { captures: Captures::Short, scene: None }
    }
}

struct Scene {
    winner: Entity,
    loser: Entity,
    cast: [(Side, Role); 2],
    from: Vec3,
    /// Where the captured piece stands. In en passant this is not the square the winner ends on.
    foe: Vec3,
    to: Vec3,
    plan: Plan,
    time: f32,
    /// How many of the clouds and hits have been shown.
    effects: usize,
}

/// Moments of a scene in seconds.
struct Plan {
    enter: f32,
    run: f32,
    strike: f32,
    hit: f32,
    gone: f32,
    home: f32,
    end: f32,
    /// Speed of the movements compared to the files.
    pace: f32,
}

impl Plan {
    fn new(style: Captures, distance: f32, hit: f32, from_top: f32) -> Self {
        if style == Captures::Short {
            let (enter, pace) = (0.25 * from_top, 1.6);
            let run = enter + 0.3;
            let strike = run + ((distance - REACH) / 9.0).clamp(0.12, 0.45);
            let hit = strike + hit / pace;
            let gone = hit + 0.55;
            let home = gone + 0.1;
            return Self { enter, run, strike, hit, gone, home, end: home + 0.3, pace };
        }
        // From the top view the camera first needs a moment to come down.
        let enter = 0.45 * from_top;
        let run = enter + 0.55;
        let strike = run + ((distance - REACH) / 5.0).clamp(0.2, 1.0);
        let hit = strike + hit;
        let gone = hit + 1.2;
        let home = gone + 0.3;
        Self { enter, run, strike, hit, gone, home, end: home + 1.15, pace: 1.0 }
    }
}

/// The piece that wins the scene. The scene moves it, not the board.
#[derive(Component)]
pub struct Acting;

#[derive(Component)]
pub struct Actor {
    kind: (Side, Role),
    player: Option<Entity>,
    clips: HashMap<String, AnimationNodeIndex>,
    playing: &'static str,
}

#[derive(Component)]
struct Puff {
    speed: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Resource)]
pub struct Props {
    files: HashMap<&'static str, Handle<Gltf>>,
    crown: Handle<Mesh>,
    gold: Handle<StandardMaterial>,
    ball: Handle<Mesh>,
    cloud: Handle<StandardMaterial>,
    spark: Handle<StandardMaterial>,
}

/// The names of all character files.
pub fn characters() -> Vec<&'static str> {
    let mut all: Vec<_> = Role::ALL.map(|r| costume(r).file).into();
    all.sort();
    all.dedup();
    all
}

fn load(mut commands: Commands, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let files = characters().into_iter().map(|c| (c, server.load(format!("characters/{c}.glb")))).collect();
    let mut plain = |c: &str, unlit: bool| materials.add(StandardMaterial { base_color: hex(c), unlit, perceptual_roughness: 0.4, ..default() });
    commands.insert_resource(Props {
        files,
        crown: meshes.add(pieces::crown()),
        gold: plain("#FFC247", false),
        ball: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("small sphere")),
        cloud: plain("#EEF3FA", true),
        spark: plain("#FFC247", true),
    });
}

/// Puts all twelve characters behind the scenes once their files are loaded, so a capture starts without waiting.
fn hire(mut commands: Commands, props: Res<Props>, server: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, mut graphs: ResMut<Assets<AnimationGraph>>, actors: Query<(Entity, &mut Actor)>, mut redraw: MessageWriter<RequestRedraw>, mut done: Local<bool>) {
    // The app sleeps when nothing happens, but not before everybody has arrived. If a file is missing, nobody comes:
    // the game goes on with plain captures and must not wait for ever.
    if !ready(&actors) && !props.files.values().any(|h| server.recursive_dependency_load_state(h).is_failed()) {
        redraw.write(RequestRedraw);
    }
    if *done || !props.files.values().all(|h| server.is_loaded_with_dependencies(h)) {
        return;
    }
    *done = true;
    for kind in KINDS {
        let Some(file) = gltfs.get(&props.files[costume(kind.1).file]) else { continue };
        let (names, clips): (Vec<_>, Vec<_>) = file.named_animations.iter().map(|(n, c)| (n.to_string(), c.clone())).unzip();
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        let actor = Actor { kind, player: None, clips: names.into_iter().zip(nodes).collect(), playing: "" };
        commands.spawn((actor, AnimationGraphHandle(graphs.add(graph)), WorldAssetRoot(file.scenes[0].clone()), Transform::default(), Visibility::Hidden)).observe(dress);
    }
}

fn dress(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    props: Res<Props>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut dyed: Local<HashMap<(&'static str, Side), Handle<StandardMaterial>>>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    mut actors: Query<(&mut Actor, &AnimationGraphHandle)>,
    children: Query<&Children>,
    parts: Query<(Option<&Name>, Option<&ChildOf>, Has<AnimationPlayer>, Has<Mesh3d>)>,
) {
    let Ok((mut actor, graph)) = actors.get_mut(ready.entity) else { return };
    let (side, look) = (actor.kind.0, costume(actor.kind.1));
    for e in children.iter_descendants(ready.entity) {
        let Ok((name, parent, plays, has_mesh)) = parts.get(e) else { continue };
        if plays {
            actor.player = Some(e);
            commands.entity(e).insert((graph.clone(), AnimationTransitions::new()));
        }
        if has_mesh {
            commands.entity(e).insert(NoFrustumCulling);
        }
        if let Ok(MeshMaterial3d(plain)) = looks.get(e) {
            let made = dyed.get(&(look.file, side)).cloned().or_else(|| {
                let mut material = materials.get(plain)?.clone();
                let mut picture = images.get(material.base_color_texture.as_ref()?)?.clone();
                let width = picture.width() as usize;
                dye(picture.data.as_mut()?, width, clothes(look.file), side);
                material.base_color_texture = Some(images.add(picture));
                Some(materials.add(material))
            });
            if let Some(m) = made {
                dyed.insert((look.file, side), m.clone());
                commands.entity(e).insert(MeshMaterial3d(m));
            }
        }
        let name = name.map_or("", |n| n.as_str());
        let holder = parent.and_then(|p| parts.get(p.parent()).ok()).and_then(|p| p.0).map_or("", |n| n.as_str());
        if ["head", "handslot.l", "handslot.r"].contains(&holder) && !look.props.contains(&name) {
            commands.entity(e).insert(Visibility::Hidden);
        }
        if name == "head" && look.crown {
            commands.entity(e).with_child((Mesh3d(props.crown.clone()), MeshMaterial3d(props.gold.clone()), Transform::from_xyz(0.0, 0.88, 0.0), NoFrustumCulling));
        }
    }
}

impl Theatre {
    pub fn playing(&self) -> bool {
        self.scene.is_some()
    }

    pub fn begin(&mut self, commands: &mut Commands, view: &mut View, record: &Record, winner: Entity, (loser, victim, foe): (Entity, Role, Vec3)) {
        let (from, to) = (place(record.from), place(record.to));
        let plan = Plan::new(self.captures, from.distance(foe), costume(record.role).hit, 1.0 - view.tilt);
        commands.entity(winner).insert(Acting);
        commands.entity(loser).remove::<Piece>();
        let way = (foe - from).normalize_or(Vec3::NEG_Z);
        view.close = if self.captures == Captures::Full { 1.0 } else { 0.0 };
        (view.scene, view.focus_at, view.focus_yaw) = (true, foe - way * 0.35, side_view(view.yaw_to, way));
        self.scene = Some(Scene { winner, loser, cast: [(record.side, record.role), (!record.side, victim)], from, foe, to, plan, time: 0.0, effects: 0 });
    }

    /// Ends the scene at once, at its natural end or when somebody skips it.
    pub fn finish(&mut self, commands: &mut Commands, view: &mut View, winner: Option<&mut Piece>, actors: &mut Query<(Entity, &mut Actor)>) {
        let Some(s) = self.scene.take() else { return };
        view.scene = false;
        if let Some(p) = winner {
            p.time = 1.0;
        }
        commands.entity(s.winner).remove::<Acting>().insert((Transform::from_translation(s.to), Visibility::Inherited));
        commands.entity(s.loser).despawn();
        for (e, mut a) in actors {
            if s.cast.contains(&a.kind) {
                a.playing = "";
                commands.entity(e).insert(Visibility::Hidden);
            }
        }
    }

    pub fn winner(&self) -> Option<Entity> {
        self.scene.as_ref().map(|s| s.winner)
    }
}

/// How far the camera has to walk around the board to see both fighters from the side instead of from behind.
fn side_view(yaw: f32, way: Vec3) -> f32 {
    let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    let angle = ahead.cross(way).y.atan2(ahead.dot(way));
    let (near, far) = (62f32.to_radians(), 118f32.to_radians());
    angle - angle.abs().clamp(near, far).copysign(angle)
}

/// Grows from 0 to 1 with a small overshoot, which looks like popping up.
fn pop(a: f32, b: f32, t: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * x * x * x + 1.7 * x * x
}

pub fn ready(actors: &Query<(Entity, &mut Actor)>) -> bool {
    actors.iter().filter(|(_, a)| a.player.is_some()).count() == KINDS.len()
}

pub fn act(
    mut commands: Commands,
    time: Res<Time>,
    props: Res<Props>,
    mut theatre: ResMut<Theatre>,
    mut view: ResMut<View>,
    mut actors: Query<(Entity, &mut Actor)>,
    mut bodies: Query<(&mut Transform, &mut Visibility)>,
    mut pieces: Query<&mut Piece>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
) {
    let Some(s) = theatre.scene.as_mut() else { return };
    s.time += time.delta_secs().min(0.05);
    let (t, p) = (s.time, &s.plan);
    if t >= p.end || (t > 0.1 && (buttons.just_pressed(MouseButton::Left) || keys.any_just_pressed([KeyCode::Space, KeyCode::Escape]))) {
        let winner = s.winner;
        theatre.finish(&mut commands, &mut view, pieces.get_mut(winner).ok().as_deref_mut(), &mut actors);
        return;
    }
    let way = (s.foe - s.from).normalize_or(Vec3::NEG_Z);
    let stop = s.foe - way * REACH.min(s.from.distance(s.foe));
    let ahead = Quat::from_rotation_y(way.x.atan2(way.z));

    // The pieces shrink away, and the winner comes back at the end.
    let leave = 1.0 - smooth(p.enter, p.enter + 0.15, t);
    let back = if t > p.end - 0.3 { pop(p.end - 0.3, p.end, t) } else { 0.0 };
    for (e, at, size) in [(s.winner, if back > 0.0 { s.to } else { s.from }, leave.max(back)), (s.loser, s.foe, leave)] {
        if let Ok((mut body, mut seen)) = bodies.get_mut(e) {
            *body = Transform::from_translation(at).with_scale(Vec3::splat(size.max(0.001)));
            seen.set_if_neq(if size > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }

    let first = p.run - p.enter;
    let enter = pop(p.enter + 0.18 * first, p.enter + 0.73 * first, t);
    let run = ((t - p.run) / (p.strike - p.run)).clamp(0.0, 1.0);
    let mut hero = s.from.lerp(stop, run).lerp(s.to, smooth(p.gone - 0.1, p.home, t));
    if s.cast[0].1 == Role::Knight {
        // Knights jump over whatever stands in the way.
        hero.y += 1.1 * (run * TAU / 2.0).sin();
    }
    let look = costume(s.cast[0].1);
    let hero_clip = match t {
        t if t < p.run => "Idle",
        t if t < p.strike - 0.05 => "Running_A",
        t if t < p.gone - 0.1 => look.attack,
        t if t < p.home => "Walking_A",
        _ => "Cheer",
    };
    let hero_size = enter * (1.0 - smooth(p.end - 0.38, p.end - 0.22, t));
    let pushed = s.foe + way * 0.22 * smooth(p.hit, p.hit + 0.2, t);
    let victim_clip = if t < p.hit { "Idle" } else { FALL };
    let victim_size = enter * (1.0 - smooth(p.gone - 0.2, p.gone, t));

    for (kind, at, facing, size, clip) in [(s.cast[0], hero, ahead, hero_size, hero_clip), (s.cast[1], pushed, ahead * Quat::from_rotation_y(TAU / 2.0), victim_size, victim_clip)] {
        let Some((e, mut actor)) = actors.iter_mut().find(|(_, a)| a.kind == kind) else { continue };
        if let Ok((mut body, mut seen)) = bodies.get_mut(e) {
            *body = Transform { translation: at, rotation: facing, scale: Vec3::splat(SIZE * size.max(0.001)) };
            seen.set_if_neq(if size > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if actor.playing != clip
            && let Some(node) = actor.clips.get(clip).copied()
            && let Some((mut player, mut transitions)) = actor.player.and_then(|p| players.get_mut(p).ok())
        {
            let blend = if actor.playing.is_empty() { Duration::ZERO } else { Duration::from_millis(90) };
            let active = transitions.play(&mut player, node, blend).set_speed(p.pace);
            if ["Idle", "Running_A", "Walking_A"].contains(&clip) {
                active.repeat();
            }
            actor.playing = clip;
        }
    }

    let effects = [
        (p.enter + 0.05, s.from, &props.cloud),
        (p.enter + 0.05, s.foe, &props.cloud),
        (p.hit, s.foe + Vec3::Y * 0.6 - way * 0.2, &props.spark),
        (p.gone - 0.15, s.foe + way * 0.3, &props.cloud),
        (p.end - 0.32, s.to, &props.cloud),
    ];
    while let Some((_, at, look)) = effects.get(s.effects).filter(|e| t >= e.0) {
        s.effects += 1;
        let hit = std::ptr::eq(*look, &props.spark);
        if hit {
            view.shake = 1.0;
        }
        for i in 0..16 {
            // Spread evenly, without random numbers, so that a replay always looks the same.
            let (turn, up) = (i as f32 * 2.4, (i as f32 * 0.618).fract());
            let out = vec3(turn.cos(), 0.0, turn.sin()) * (0.5 + 0.5 * up);
            let (speed, size) = if hit { (out * 2.6 + Vec3::Y * (1.0 + 2.2 * up), 0.045) } else { (out * 1.1 + Vec3::Y * (0.3 + 0.9 * up), 0.13) };
            commands.spawn((Puff { speed, age: 0.0, life: 0.35 + 0.25 * up, size }, Mesh3d(props.ball.clone()), MeshMaterial3d((*look).clone()), Transform::from_translation(*at + Vec3::Y * 0.1).with_scale(Vec3::splat(size))));
        }
    }
}

fn puffs(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Puff, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut p, mut t) in &mut all {
        p.age += dt;
        p.speed *= (-2.5 * dt).exp();
        t.translation += p.speed * dt;
        t.scale = Vec3::splat(p.size * (1.0 - (p.age / p.life).powi(3)).max(0.0));
        if p.age >= p.life {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_in_order_and_not_too_long() {
        for (side, role) in KINDS {
            for (style, longest, distance, from_top) in [(Captures::Full, 6.0, 1.0, 0.0), (Captures::Full, 6.0, 2.24, 1.0), (Captures::Full, 6.0, 9.9, 1.0), (Captures::Short, 2.0, 1.0, 0.0), (Captures::Short, 2.3, 9.9, 0.0), (Captures::Short, 2.55, 9.9, 1.0)] {
                let p = Plan::new(style, distance, costume(role).hit, from_top);
                assert!([p.enter, p.run, p.strike, p.hit, p.gone, p.home, p.end].is_sorted());
                assert!(p.end < longest, "{style:?} {side:?} {role:?} over {distance}: {} s", p.end);
            }
        }
    }

    #[test]
    fn camera_sees_every_fight_from_the_side() {
        for (yaw, way) in (0..16).flat_map(|i| (0..16).map(move |j| (i as f32 * TAU / 16.0, Quat::from_rotation_y(j as f32 * TAU / 16.0) * Vec3::X))) {
            let turn = side_view(yaw, way);
            let ahead = Quat::from_rotation_y(yaw + turn) * Vec3::NEG_Z;
            assert!(turn.abs() < 1.1 && ahead.dot(way).abs() < 0.48, "yaw {yaw}, way {way}, turn {turn}");
        }
    }

    #[test]
    fn every_costume_exists_in_the_files() {
        for role in Role::ALL {
            let look = costume(role);
            let data = std::fs::read(format!("{}/assets/characters/{}.glb", env!("CARGO_MANIFEST_DIR"), look.file)).unwrap();
            let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let text = std::str::from_utf8(&data[20..20 + size]).unwrap();
            for name in look.props.iter().copied().chain(["Idle", "Running_A", "Walking_A", "Cheer", look.attack, FALL, "head", "handslot.r"]) {
                assert!(text.contains(&format!("\"name\":\"{name}\"")), "{name} is missing in {}", look.file);
            }
        }
    }

    #[test]
    fn dyeing_changes_only_clothes() {
        let plain: Vec<u8> = (0..64 * 64).flat_map(|i| [(i % 251) as u8, (i / 64 * 4) as u8, 90, 255]).collect();
        for side in Side::ALL {
            let mut data = plain.clone();
            dye(&mut data, 64, &[(1, 1, Stuff::Cloth)], side);
            for i in 0..64 * 64 {
                let inside = i % 64 / 8 == 1 && i / 64 / 16 == 1;
                assert_eq!(data[i * 4..][..4] != plain[i * 4..][..4], inside, "{side:?} pixel {i}");
            }
        }
        // Skin, hair and eyes are in the first cells of every picture.
        for role in Role::ALL {
            assert!(clothes(costume(role).file).iter().all(|&(column, row, _)| row > 0 || column > 2));
        }
    }
}
