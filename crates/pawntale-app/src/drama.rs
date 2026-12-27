// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dramatic mode: pieces turn into characters, act out a capture or the checkmate, and turn back into pieces.
//!
//! Every role has its own attack, and every role that can be captured has its own defeat. Any attack goes with any
//! defeat: 6 + 5 animations and the finale make 31 different scenes.
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    time::Duration,
};

use bevy::{
    camera::visibility::NoFrustumCulling, gltf::Gltf, prelude::*, window::RequestRedraw,
    world_serialization::WorldInstanceReady,
};
use pawntale_core::{
    Step,
    shakmaty::{Color as Side, Role},
};

use crate::{
    board::{Piece, hex},
    camera::{View, place, smooth},
    pieces,
    settings::Captures,
    sound::{Sound, Sounds},
};

/// Height of a character compared to its file. A king is about 1.5 squares high.
const SIZE: f32 = 0.6;

pub fn plugin(app: &mut App) {
    app.init_resource::<Theatre>().add_systems(Update, (hire, props).run_if(resource_exists::<Wardrobe>));
}

struct Costume {
    file: &'static str,
    /// Hats and things in hands. The files contain several, everything not named here is hidden.
    props: &'static [&'static str],
    crown: bool,
}

const ROLES: [Role; 6] = [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen, Role::King];

/// Both sides have the same characters. Only the colour of the clothes tells them apart (D-042).
fn costume(role: Role) -> Costume {
    let (file, props): (_, &[&str]) = match role {
        Role::Pawn => ("rogue", &["Knife"]),
        Role::Knight => ("knight", &["Knight_Helmet", "1H_Sword", "Round_Shield"]),
        Role::Bishop => ("mage", &["Mage_Hat", "2H_Staff"]),
        Role::Rook => ("barbarian", &["Barbarian_Hat", "2H_Axe"]),
        Role::Queen => ("mage", &["1H_Wand"]),
        Role::King => ("knight", &["2H_Sword"]),
    };
    Costume { file, props, crown: matches!(role, Role::Queen | Role::King) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Approach {
    Run,
    /// Jumps over everything in the way.
    Leap,
    /// Walks up without any hurry.
    March,
}

struct Attack {
    approach: Approach,
    /// How far from the victim the attacker stops.
    reach: f32,
    clip: &'static str,
    /// When the attack hits, in seconds from its start.
    hit: f32,
    /// How far the victim is pushed.
    push: f32,
    /// The victim floats in the air before the hit.
    lifts: bool,
    /// Something flies from the attacker to the victim and arrives at the hit.
    bolt: bool,
}

fn attack(role: Role) -> Attack {
    let usual =
        Attack { approach: Approach::Run, reach: 0.85, clip: "", hit: 0.5, push: 0.22, lifts: false, bolt: false };
    match role {
        // Runs up and stabs.
        Role::Pawn => Attack { clip: "1H_Melee_Attack_Stab", hit: 0.6, ..usual },
        // Leaps and strikes with the sword while landing.
        Role::Knight => Attack { approach: Approach::Leap, clip: "1H_Melee_Attack_Slice_Diagonal", hit: 0.45, ..usual },
        // Stays away and throws a ball of light.
        Role::Bishop => Attack { reach: 2.0, clip: "Spellcast_Shoot", hit: 0.75, push: 0.35, bolt: true, ..usual },
        // Whirls around with the axe.
        Role::Rook => Attack { clip: "2H_Melee_Attack_Spin", hit: 0.9, push: 0.3, ..usual },
        // Lifts the victim with her wand and lets it drop.
        Role::Queen => Attack { reach: 1.3, clip: "Spellcast_Raise", hit: 1.35, push: 0.1, lifts: true, ..usual },
        // Walks up with dignity, then kicks.
        Role::King => {
            Attack { approach: Approach::March, clip: "Unarmed_Melee_Attack_Kick", hit: 0.42, push: 0.75, ..usual }
        }
    }
}

/// What happens to a victim after the hit. Times are in seconds of the full scene.
struct Defeat {
    /// From the hit until nobody is left.
    length: f32,
    clips: &'static [(f32, &'static str)],
}

fn defeat(role: Role) -> Defeat {
    match role {
        // Flies away head over heels.
        Role::Pawn => Defeat { length: 1.0, clips: &[(0.0, "Death_A")] },
        // Staggers, then falls in full armour.
        Role::Knight => Defeat { length: 1.9, clips: &[(0.0, "Hit_A"), (0.4, "Death_B")] },
        // Spins up into the air and is gone.
        Role::Bishop => Defeat { length: 1.35, clips: &[(0.0, "Hit_B"), (0.4, "Jump_Idle")] },
        // Sees stars, sways and falls like a tree.
        Role::Rook => Defeat { length: 1.9, clips: &[(0.0, "Hit_B"), (0.75, "Idle"), (1.05, "Death_A")] },
        // Sits down and vanishes in sparkles.
        Role::Queen | Role::King => Defeat { length: 1.6, clips: &[(0.0, "Hit_A"), (0.35, "Sit_Floor_Down")] },
    }
}

/// Where the victim is after `u` seconds: how far it was pushed (0 to 1 of the attack's push), how high it is, how much
/// it leans back and turns, and its size.
struct Pose {
    back: f32,
    up: f32,
    lean: f32,
    turn: f32,
    size: f32,
}

fn fall(role: Role, u: f32) -> Pose {
    let end = defeat(role).length;
    let still =
        Pose { back: smooth(0.0, 0.2, u), up: 0.0, lean: 0.0, turn: 0.0, size: 1.0 - smooth(end - 0.2, end, u) };
    match role {
        Role::Pawn => {
            let k = (u / end).clamp(0.0, 1.0);
            Pose { back: 1.0 + 5.0 * k, up: 1.5 * (k * PI).sin(), lean: k * TAU * 1.25, ..still }
        }
        Role::Bishop => {
            let k = smooth(0.35, end, u);
            Pose { up: 1.1 * k * k, turn: k * k * 22.0, size: 1.0 - smooth(0.75, end, u), ..still }
        }
        Role::Rook => {
            Pose { lean: 0.13 * (u * 9.0).sin() * smooth(0.1, 0.5, u) * (1.0 - smooth(0.95, 1.1, u)), ..still }
        }
        _ => still,
    }
}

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
#[rustfmt::skip]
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
        let (low, high) =
            spots.clone().fold((255f32, 0f32), |(a, b), i| (a.min(light(&data[i..])), b.max(light(&data[i..]))));
        let [bright, dark] = shades(side, stuff);
        for i in spots {
            let k = (light(&data[i..]) - low) / (high - low).max(1.0);
            for c in 0..3 {
                data[i + c] = (f32::from(dark[c]) + (f32::from(bright[c]) - f32::from(dark[c])) * k) as u8;
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct Theatre {
    scene: Option<Scene>,
    skip: bool,
    /// The game has just ended with a checkmate, and the finale follows as soon as everything stands still.
    pub encore: bool,
}

/// One character in a scene and the piece that it stands for.
struct Part {
    body: Entity,
    kind: (Side, Role),
    from: Vec3,
    to: Vec3,
}

struct Scene {
    /// First the hero, then the other one.
    cast: [Part; 2],
    finale: bool,
    /// Where the victim stands. In en passant this is not the square the winner ends on.
    foe: Vec3,
    plan: Plan,
    style: Captures,
    time: f32,
    /// How many of the effects have been shown.
    effects: usize,
}

/// Moments of a scene in seconds.
#[derive(Clone, Copy, Debug)]
struct Plan {
    enter: f32,
    run: f32,
    strike: f32,
    hit: f32,
    gone: f32,
    home: f32,
    end: f32,
    /// Speed of the attack and of the defeat compared to the files.
    pace: f32,
    fall: f32,
}

impl Plan {
    fn capture(style: Captures, distance: f32, hero: Role, victim: Role, from_top: f32) -> Self {
        let (a, d) = (attack(hero), defeat(victim));
        let way = (distance - a.reach).max(0.0);
        if style == Captures::Full {
            // From the top view the camera first needs a moment to come down.
            let enter = 0.45 * from_top;
            let run = enter + 0.55;
            let speed = if a.approach == Approach::March { 2.2 } else { 5.0 };
            let strike = run + (way / speed).clamp(0.2, 1.0);
            let hit = strike + a.hit;
            let gone = hit + d.length;
            let home = gone + 0.3;
            return Self { enter, run, strike, hit, gone, home, end: home + 0.9, pace: 1.0, fall: 1.0 };
        }
        let pace = (a.hit / 0.5).max(1.6);
        let enter = 0.25 * from_top;
        let run = enter + 0.3;
        let strike = run + (way / 9.0).clamp(0.12, 0.45);
        let hit = strike + a.hit / pace;
        let gone = hit + (d.length * 0.45).min(0.72);
        let home = gone + 0.1;
        Self { enter, run, strike, hit, gone, home, end: home + 0.3, pace, fall: d.length / (gone - hit) }
    }

    /// The checkmate: the king understands, sits down and loses the crown, the winner cheers.
    fn finale(style: Captures, from_top: f32) -> Self {
        if style == Captures::Full {
            let enter = 0.45 * from_top + 0.35;
            let hit = enter + 1.5;
            Self {
                enter,
                run: enter + 0.5,
                strike: hit - 0.4,
                hit,
                gone: hit + 3.0,
                home: hit + 3.0,
                end: hit + 3.4,
                pace: 1.0,
                fall: 1.0,
            }
        } else {
            let enter = 0.25 * from_top + 0.25;
            let hit = enter + 0.7;
            Self {
                enter,
                run: enter + 0.3,
                strike: hit - 0.2,
                hit,
                gone: hit + 1.5,
                home: hit + 1.5,
                end: hit + 1.8,
                pace: 1.4,
                fall: 1.4,
            }
        }
    }
}

/// A piece that is on stage as a character. The scene moves it, not the board.
#[derive(Component)]
pub struct Acting;

#[derive(Component)]
pub struct Actor {
    kind: (Side, Role),
    player: Option<Entity>,
    crown: Option<Entity>,
    clips: HashMap<String, AnimationNodeIndex>,
    playing: &'static str,
}

/// Small things that fly through a scene and disappear by themselves.
#[derive(Component)]
struct Prop {
    age: f32,
    life: f32,
    size: f32,
    path: Path,
}

#[derive(Clone, Copy)]
enum Path {
    /// Flies out and slows down.
    Puff(Vec3),
    Bolt {
        from: Vec3,
        to: Vec3,
    },
    /// Circles around a head.
    Star {
        centre: Vec3,
        phase: f32,
    },
    /// Sinks slowly and turns.
    Confetti {
        from: Vec3,
        speed: Vec3,
        phase: f32,
    },
    /// A crown that falls, jumps twice and lies still.
    Crown {
        from: Vec3,
        way: Vec3,
    },
}

#[derive(Resource)]
pub struct Wardrobe {
    files: HashMap<&'static str, Handle<Gltf>>,
    crown: Handle<Mesh>,
    ball: Handle<Mesh>,
    star: Handle<Mesh>,
    slip: Handle<Mesh>,
    gold: Handle<StandardMaterial>,
    cloud: Handle<StandardMaterial>,
    spark: Handle<StandardMaterial>,
    magic: Handle<StandardMaterial>,
    paper: [Handle<StandardMaterial>; 4],
}

/// The names of all character files.
pub fn characters() -> Vec<&'static str> {
    let mut all: Vec<_> = ROLES.map(|r| costume(r).file).into();
    all.sort_unstable();
    all.dedup();
    all
}

pub fn load(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let files = characters().into_iter().map(|c| (c, server.load(format!("characters/{c}.glb")))).collect();
    let mut plain = |c: &str, unlit: bool| {
        materials.add(StandardMaterial {
            base_color: hex(c),
            unlit,
            perceptual_roughness: 0.4,
            cull_mode: None,
            double_sided: true,
            ..default()
        })
    };
    commands.insert_resource(Wardrobe {
        files,
        crown: meshes.add(pieces::crown()),
        ball: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("small sphere")),
        star: meshes.add(Sphere::new(1.0).mesh().ico(0).expect("small sphere")),
        slip: meshes.add(Plane3d::default().mesh().size(1.0, 0.6)),
        gold: plain("#FFC247", false),
        cloud: plain("#EEF3FA", true),
        spark: plain("#FFC247", true),
        magic: plain("#9FD0FF", true),
        paper: ["#FFC247", "#FF8A7A", "#8CC8FF", "#A6E3A1"].map(|c| plain(c, true)),
    });
}

/// Puts all twelve characters behind the scenes once their files are loaded, so a capture starts without waiting.
fn hire(
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    actors: Query<(Entity, &mut Actor)>,
    theatre: Res<Theatre>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut done: Local<bool>,
) {
    // The app sleeps when nothing happens, but not before everybody has arrived. If a file is missing, nobody comes:
    // the game goes on with plain captures and must not wait for ever.
    let mut files = wardrobe.files.values();
    if !theatre.ready(&actors) && !files.any(|h| server.recursive_dependency_load_state(h).is_failed()) {
        redraw.write(RequestRedraw);
    }
    if *done || !wardrobe.files.values().all(|h| server.is_loaded_with_dependencies(h)) {
        return;
    }
    *done = true;
    for kind in Side::ALL.into_iter().flat_map(|s| ROLES.map(|r| (s, r))) {
        let Some(file) = gltfs.get(&wardrobe.files[costume(kind.1).file]) else { continue };
        let (names, clips): (Vec<_>, Vec<_>) =
            file.named_animations.iter().map(|(n, c)| (n.to_string(), c.clone())).unzip();
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        let clips = names.into_iter().zip(nodes).collect();
        let actor = Actor { kind, player: None, crown: None, clips, playing: "" };
        commands
            .spawn((
                actor,
                AnimationGraphHandle(graphs.add(graph)),
                WorldAssetRoot(file.scenes[0].clone()),
                Transform::default(),
                Visibility::Hidden,
            ))
            .observe(dress);
    }
}

fn dress(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut dyed: Local<HashMap<(&'static str, Side), Handle<StandardMaterial>>>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    mut actors: Query<&mut Actor>,
    children: Query<&Children>,
    parts: Query<(Option<&Name>, Option<&ChildOf>, Has<AnimationPlayer>, Has<Mesh3d>)>,
) {
    let Ok(mut actor) = actors.get_mut(ready.entity) else { return };
    let (side, look) = (actor.kind.0, costume(actor.kind.1));
    for e in children.iter_descendants(ready.entity) {
        let Ok((name, parent, plays, has_mesh)) = parts.get(e) else { continue };
        if plays {
            actor.player = Some(e);
            commands.entity(e).insert(AnimationTransitions::new());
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
            let crown = commands
                .spawn((
                    Mesh3d(wardrobe.crown.clone()),
                    MeshMaterial3d(wardrobe.gold.clone()),
                    Transform::from_xyz(0.0, 0.88, 0.0),
                    NoFrustumCulling,
                    ChildOf(e),
                ))
                .id();
            actor.crown = Some(crown);
        }
    }
}

impl Theatre {
    pub fn playing(&self) -> bool {
        self.scene.is_some()
    }

    /// A scene is playing or about to begin.
    pub fn busy(&self) -> bool {
        self.scene.is_some() || self.encore
    }

    /// The scene is long enough to say in words what happens.
    pub fn caption(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.style == Captures::Full && s.time > 0.3)
    }

    pub fn is_finale(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.finale)
    }

    pub fn skip(&mut self) {
        self.skip = self.scene.is_some();
    }

    pub fn ready(&self, actors: &Query<(Entity, &mut Actor)>) -> bool {
        actors.iter().filter(|(_, a)| a.player.is_some()).count() == 2 * ROLES.len()
    }

    pub fn winner(&self) -> Option<Entity> {
        self.scene.as_ref().map(|s| s.cast[0].body)
    }

    pub fn begin(
        &mut self,
        commands: &mut Commands,
        view: &mut View,
        step: &Step,
        style: Captures,
        winner: Entity,
        (loser, victim, foe): (Entity, Role, Vec3),
    ) {
        let (from, to) = (place(step.from), place(step.to));
        let plan = Plan::capture(style, from.distance(foe), step.role, victim, 1.0 - view.tilt);
        commands.entity(winner).insert(Acting);
        commands.entity(loser).remove::<Piece>();
        let way = (foe - from).normalize_or(Vec3::NEG_Z);
        view.close = if style == Captures::Full { 1.0 } else { 0.0 };
        let back = attack(step.role).reach.min(from.distance(foe)) * 0.42;
        (view.scene, view.focus_at, view.focus_yaw) = (true, foe - way * back, side_view(view.yaw_to, way));
        let hero = Part { body: winner, kind: (step.side, step.role), from, to };
        let other = Part { body: loser, kind: (!step.side, victim), from: foe, to: foe };
        self.skip = false;
        self.scene = Some(Scene { cast: [hero, other], finale: false, foe, plan, style, time: 0.0, effects: 0 });
    }

    /// The checkmate. `hero` is the piece that gave it.
    pub fn finale(
        &mut self,
        commands: &mut Commands,
        view: &mut View,
        style: Captures,
        hero: (Entity, Side, Role, Vec3),
        king: (Entity, Vec3),
    ) {
        let (body, side, role, at) = hero;
        commands.entity(body).insert(Acting);
        commands.entity(king.0).insert(Acting);
        let way = (king.1 - at).normalize_or(Vec3::NEG_Z);
        view.close = if style == Captures::Full { 1.0 } else { 0.0 };
        (view.scene, view.focus_at, view.focus_yaw) = (true, king.1, side_view(view.yaw_to, way));
        let plan = Plan::finale(style, 1.0 - view.tilt);
        let hero = Part { body, kind: (side, role), from: at, to: at };
        let king_part = Part { body: king.0, kind: (!side, Role::King), from: king.1, to: king.1 };
        self.skip = false;
        self.scene =
            Some(Scene { cast: [hero, king_part], finale: true, foe: king.1, plan, style, time: 0.0, effects: 0 });
    }

    /// Ends the scene at once, at its natural end or when somebody skips it.
    pub fn finish(
        &mut self,
        commands: &mut Commands,
        view: &mut View,
        winner: Option<&mut Piece>,
        actors: &mut Query<(Entity, &mut Actor)>,
    ) {
        let Some(s) = self.scene.take() else { return };
        view.scene = false;
        if let Some(p) = winner {
            p.time = 1.0;
        }
        for (i, part) in s.cast.iter().enumerate() {
            if i == 1 && !s.finale {
                commands.entity(part.body).despawn();
            } else {
                let at = Transform::from_translation(part.to);
                commands.entity(part.body).remove::<Acting>().insert((at, Visibility::Inherited));
            }
        }
        for (e, mut a) in actors {
            if s.cast.iter().any(|p| p.kind == a.kind) {
                a.playing = "";
                commands.entity(e).insert(Visibility::Hidden);
                if let Some(p) = a.player {
                    commands.entity(p).remove::<AnimationGraphHandle>();
                }
                if let Some(c) = a.crown {
                    commands.entity(c).insert(Visibility::Inherited);
                }
            }
        }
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

/// What a character does at one moment.
struct Act {
    at: Vec3,
    turn: Quat,
    size: f32,
    clip: &'static str,
    speed: f32,
}

const REPEATED: [&str; 7] = ["Idle", "Running_A", "Walking_A", "Jump_Idle", "Cheer", "Sit_Floor_Idle", "Unarmed_Idle"];

impl Scene {
    fn way(&self) -> Vec3 {
        (self.foe - self.cast[0].from).normalize_or(Vec3::NEG_Z)
    }

    fn capture(&self) -> [Act; 2] {
        let (t, p, way) = (self.time, &self.plan, self.way());
        let [hero, victim] = &self.cast;
        let a = attack(hero.kind.1);
        let ahead = Quat::from_rotation_y(way.x.atan2(way.z));
        let stop = self.foe - way * a.reach.min(hero.from.distance(self.foe));
        let first = p.run - p.enter;
        let enter = pop(p.enter + 0.18 * first, p.enter + 0.73 * first, t);
        let run = ((t - p.run) / (p.strike - p.run)).clamp(0.0, 1.0);
        let mut at = hero.from.lerp(stop, run).lerp(hero.to, smooth(p.gone - 0.1, p.home, t));
        if a.approach == Approach::Leap {
            at.y += 1.1 * (run * PI).sin();
        }
        let moves = hero.from.distance(stop) > 0.05;
        let clip = match t {
            t if t < p.run => "Idle",
            t if t < p.strike - 0.05 && moves => match a.approach {
                Approach::Run => "Running_A",
                Approach::Leap => "Jump_Idle",
                Approach::March => "Walking_A",
            },
            t if t < p.strike - 0.05 => "Idle",
            t if t < p.gone - 0.1 => a.clip,
            t if t < p.home => "Walking_A",
            _ => "Cheer",
        };
        let size = enter * (1.0 - smooth(p.end - 0.38, p.end - 0.22, t));
        let hero_act = Act { at, turn: ahead, size, clip, speed: p.pace };

        let u = (t - p.hit) * p.fall;
        let d = defeat(victim.kind.1);
        let pose = fall(victim.kind.1, u.max(0.0));
        let lift = if a.lifts {
            smooth(p.strike + 0.35 / p.pace, p.hit - 0.1, t) * (1.0 - smooth(p.hit, p.hit + 0.12, t))
        } else {
            0.0
        };
        let back = Quat::from_rotation_y(PI) * ahead;
        let axis = way.cross(Vec3::Y);
        let half = Vec3::Y * 0.45;
        // Leaning turns the body around its middle, so that somebody who flies away does not sink into the board.
        let lean = Quat::from_axis_angle(axis, -pose.lean);
        let middle = if victim.kind.1 == Role::Pawn { half - lean * half } else { Vec3::ZERO };
        let clip = if t < p.hit {
            if lift > 0.0 { "Jump_Idle" } else { "Idle" }
        } else {
            d.clips.iter().rev().find(|c| u >= c.0).map_or("Idle", |c| c.1)
        };
        let victim_act = Act {
            at: self.foe + way * a.push * pose.back + Vec3::Y * (pose.up + 0.95 * lift) + middle,
            turn: lean * back * Quat::from_rotation_y(pose.turn + lift * 2.5),
            size: enter * if t < p.hit { 1.0 } else { pose.size },
            clip,
            speed: p.fall,
        };
        [hero_act, victim_act]
    }

    fn finale(&self) -> [Act; 2] {
        let (t, p, way) = (self.time, &self.plan, self.way());
        let ahead = Quat::from_rotation_y(way.x.atan2(way.z));
        let first = p.run - p.enter;
        let size =
            pop(p.enter + 0.18 * first, p.enter + 0.73 * first, t) * (1.0 - smooth(p.end - 0.38, p.end - 0.22, t));
        let hero = if t < p.hit { "Idle" } else { "Cheer" };
        // The king looks around, sees that there is no way out, and sits down.
        let look = (t - p.run) / (p.strike - p.run);
        let turn = if look > 0.0 && look < 1.0 { 0.9 * (look * TAU).sin() } else { 0.0 };
        let king = match t {
            t if t < p.strike => "Unarmed_Idle",
            t if t < p.strike + 0.95 / p.pace => "Sit_Floor_Down",
            _ => "Sit_Floor_Idle",
        };
        let half = Quat::from_rotation_y(PI) * ahead;
        [
            Act { at: self.cast[0].from, turn: ahead, size, clip: hero, speed: p.pace },
            Act { at: self.foe, turn: half * Quat::from_rotation_y(turn), size, clip: king, speed: p.pace },
        ]
    }

    /// Clouds, sparks and sounds with their times, in order.
    fn effects(&self) -> Vec<(f32, Vec3, Effect)> {
        use Effect::*;
        let (p, way) = (&self.plan, self.way());
        let [hero, victim] = &self.cast;
        if self.finale {
            return vec![
                (p.enter + 0.05, hero.from, Cloud),
                (p.enter + 0.05, self.foe, Cloud),
                (p.hit - 0.15, self.foe, Crown),
                (p.hit, self.foe, Confetti),
                (p.hit + 0.8, self.foe, Confetti),
                (p.end - 0.32, hero.from, Cloud),
                (p.end - 0.32, self.foe, Cloud),
            ];
        }
        let a = attack(hero.kind.1);
        let chest = self.foe + Vec3::Y * 0.6;
        let mut all = vec![
            (p.enter + 0.05, hero.from, Cloud),
            (p.enter + 0.05, self.foe, Cloud),
            (p.strike, self.foe, Swing),
            (p.hit, chest - way * 0.2, Hit),
        ];
        if a.bolt {
            all.push((p.hit - 0.22, self.foe, Bolt));
        }
        if a.lifts {
            all.push((p.strike + 0.35 / p.pace, self.foe, Sparkle));
        }
        let last = self.foe + way * a.push;
        match victim.kind.1 {
            Role::Pawn => all.push((p.gone - 0.12, self.foe + way * a.push * 6.0, Cloud)),
            Role::Rook => {
                all.push((p.hit + 0.15 / p.fall, last, Stars));
                all.push((p.hit + 1.6 / p.fall, last + way * 0.3, Thud));
            }
            Role::Knight => all.push((p.hit + 1.1 / p.fall, last + way * 0.3, Thud)),
            Role::Bishop => all.push((p.gone - 0.25, last + Vec3::Y * 0.9, Sparkle)),
            _ => all.push((p.gone - 0.3, last + Vec3::Y * 0.3, Sparkle)),
        }
        all.push((p.gone - 0.1, last + way * 0.2, Cloud));
        all.push((p.end - 0.32, hero.to, Cloud));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Effect {
    Cloud,
    Swing,
    Hit,
    Bolt,
    Sparkle,
    Stars,
    Thud,
    Crown,
    Confetti,
}

pub fn act(
    mut commands: Commands,
    time: Res<Time>,
    wardrobe: Option<Res<Wardrobe>>,
    mut theatre: ResMut<Theatre>,
    mut view: ResMut<View>,
    sounds: Res<Sounds>,
    mut actors: Query<(Entity, &mut Actor)>,
    mut bodies: Query<(&mut Transform, &mut Visibility)>,
    mut pieces: Query<&mut Piece>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    graphs: Query<&AnimationGraphHandle, With<Actor>>,
) {
    let (Some(wardrobe), true) = (wardrobe, theatre.scene.is_some()) else { return };
    let skip = std::mem::take(&mut theatre.skip);
    let Some(s) = theatre.scene.as_mut() else { return };
    s.time += time.delta_secs().min(0.05);
    let (t, p) = (s.time, s.plan);
    if t >= p.end || (t > 0.1 && skip) {
        let winner = s.cast[0].body;
        theatre.finish(&mut commands, &mut view, pieces.get_mut(winner).ok().as_deref_mut(), &mut actors);
        return;
    }

    // The pieces shrink away, and those that are still in the game come back at the end.
    let leave = 1.0 - smooth(p.enter, p.enter + 0.15, t);
    let back = if t > p.end - 0.3 { pop(p.end - 0.3, p.end, t) } else { 0.0 };
    for (i, part) in s.cast.iter().enumerate() {
        let back = if i == 0 || s.finale { back } else { 0.0 };
        if let Ok((mut body, mut seen)) = bodies.get_mut(part.body) {
            let at = if back > 0.0 { part.to } else { part.from };
            let size = leave.max(back);
            *body = Transform::from_translation(at).with_scale(Vec3::splat(size.max(0.001)));
            seen.set_if_neq(if size > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }

    let acts = if s.finale { s.finale() } else { s.capture() };
    for (part, act) in s.cast.iter().zip(acts) {
        let Some((e, mut actor)) = actors.iter_mut().find(|(_, a)| a.kind == part.kind) else { continue };
        if let Ok((mut body, mut seen)) = bodies.get_mut(e) {
            *body =
                Transform { translation: act.at, rotation: act.turn, scale: Vec3::splat(SIZE * act.size.max(0.001)) };
            seen.set_if_neq(if act.size > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if actor.playing != act.clip
            && let Some(node) = actor.clips.get(act.clip).copied()
            && let Some((mut player, mut transitions)) = actor.player.and_then(|p| players.get_mut(p).ok())
        {
            let blend = if actor.playing.is_empty() { Duration::ZERO } else { Duration::from_millis(90) };
            // Without it, nobody moves. Otherwise all the hidden characters would be animated all the time.
            if actor.playing.is_empty()
                && let (Some(p), Ok(graph)) = (actor.player, graphs.get(e))
            {
                commands.entity(p).insert(graph.clone());
            }
            let active = transitions.play(&mut player, node, blend).set_speed(act.speed);
            if REPEATED.contains(&act.clip) {
                active.repeat();
            }
            actor.playing = act.clip;
        }
    }

    let effects = s.effects();
    while let Some(&(_, at, effect)) = effects.get(s.effects).filter(|e| t >= e.0) {
        s.effects += 1;
        if effect == Effect::Crown
            && let Some((_, a)) = actors.iter().find(|(_, a)| a.kind == s.cast[1].kind)
            && let Some(c) = a.crown
        {
            commands.entity(c).insert(Visibility::Hidden);
        }
        if matches!(effect, Effect::Hit | Effect::Thud) {
            view.shake = if effect == Effect::Hit { 1.0 } else { 0.6 };
        }
        sounds.play(match (effect, s.cast[0].kind.1) {
            (Effect::Cloud, _) => Sound::Puff,
            (Effect::Swing, Role::Pawn) => Sound::Knife,
            (Effect::Swing, Role::Knight) => Sound::Sword,
            (Effect::Swing, Role::Rook) => Sound::Axe,
            (Effect::Swing, Role::King) => Sound::Kick,
            // They raise a staff or a wand, and what follows is louder.
            (Effect::Swing, Role::Bishop | Role::Queen) => Sound::Puff,
            (Effect::Hit, _) => Sound::Hit,
            (Effect::Bolt, _) => Sound::Bolt,
            (Effect::Sparkle, _) => Sound::Magic,
            (Effect::Stars, _) => Sound::Stars,
            (Effect::Thud, _) => Sound::Thud,
            (Effect::Crown, _) => Sound::Crown,
            (Effect::Confetti, _) => Sound::Confetti,
        });
        show(&mut commands, &wardrobe, effect, at, s.cast[0].from, s.way(), p.gone - p.hit);
    }
}

/// Spreads small things evenly, without random numbers, so that a replay always looks the same.
fn show(commands: &mut Commands, w: &Wardrobe, effect: Effect, at: Vec3, from: Vec3, way: Vec3, left: f32) {
    let mut put = |mesh: &Handle<Mesh>, look: &Handle<StandardMaterial>, life: f32, size: f32, path: Path| {
        let start = Transform::from_translation(at).with_scale(Vec3::splat(0.001));
        let prop = Prop { age: 0.0, life, size, path };
        commands.spawn((prop, NoFrustumCulling, Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), start));
    };
    let out = |i: usize| {
        let (turn, up) = (i as f32 * 2.4, (i as f32 * 0.618).fract());
        (vec3(turn.cos(), 0.0, turn.sin()) * (0.5 + 0.5 * up), up)
    };
    match effect {
        Effect::Swing => {}
        Effect::Cloud | Effect::Thud => {
            for (d, up) in (0..16).map(out) {
                let flat: f32 = if effect == Effect::Thud { 0.3 } else { 1.0 };
                put(
                    &w.ball,
                    &w.cloud,
                    0.35 + 0.25 * up,
                    0.13,
                    Path::Puff(d * 1.1 / flat.max(0.6) + Vec3::Y * (0.3 + 0.9 * up) * flat),
                );
            }
        }
        Effect::Hit => {
            for (d, up) in (0..16).map(out) {
                put(&w.ball, &w.spark, 0.35 + 0.25 * up, 0.045, Path::Puff(d * 2.6 + Vec3::Y * (1.0 + 2.2 * up)));
            }
        }
        Effect::Sparkle => {
            for (d, up) in (0..22).map(out) {
                let look = if up > 0.5 { &w.spark } else { &w.magic };
                put(&w.star, look, 0.6 + 0.4 * up, 0.05, Path::Puff(d * 1.3 + Vec3::Y * (0.8 + 1.4 * up)));
            }
        }
        Effect::Bolt => {
            let hand = at - way * (2.0f32.min(from.distance(at)) - 0.35) + Vec3::Y * 0.75;
            for i in 0..6 {
                let size = 0.13 - 0.018 * i as f32;
                let from = hand - way * 0.09 * i as f32;
                put(
                    &w.ball,
                    if i % 2 == 0 { &w.magic } else { &w.cloud },
                    0.24,
                    size,
                    Path::Bolt { from, to: at + Vec3::Y * 0.6 },
                );
            }
        }
        Effect::Stars => {
            for i in 0..5 {
                let path = Path::Star { centre: at + Vec3::Y * 1.45, phase: i as f32 / 5.0 * TAU };
                put(&w.star, &w.spark, left * 0.6, 0.06, path);
            }
        }
        Effect::Confetti => {
            for i in 0..60 {
                let (d, up) = out(i);
                let path = Path::Confetti {
                    from: at + Vec3::Y * 0.5,
                    speed: d * 1.7 + Vec3::Y * (2.4 + 1.6 * up),
                    phase: i as f32,
                };
                put(&w.slip, &w.paper[i % 4], 1.9 + 0.6 * up, 0.085, path);
            }
        }
        Effect::Crown => {
            put(&w.crown, &w.gold, 3.0, SIZE, Path::Crown { from: at + Vec3::Y * 1.0, way: way.cross(Vec3::Y) })
        }
    }
}

fn props(
    mut commands: Commands,
    time: Res<Time>,
    theatre: Res<Theatre>,
    mut all: Query<(Entity, &mut Prop, &mut Transform)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut p, mut t) in &mut all {
        redraw.write(RequestRedraw);
        p.age += dt;
        // A crown must not lie on the board when the scene is over.
        if p.age >= p.life || (!theatre.playing() && matches!(p.path, Path::Crown { .. })) {
            commands.entity(e).despawn();
            continue;
        }
        let (age, k) = (p.age, p.age / p.life);
        let mut size = p.size * (1.0 - k.powi(3));
        match &mut p.path {
            Path::Puff(speed) => {
                *speed *= (-2.5 * dt).exp();
                t.translation += *speed * dt;
            }
            Path::Bolt { from, to } => t.translation = from.lerp(*to, k),
            Path::Star { centre, phase } => {
                let a = *phase + age * 5.0;
                t.translation = *centre + vec3(a.cos() * 0.34, 0.05 * (a * 2.0).sin(), a.sin() * 0.34);
                t.rotation = Quat::from_rotation_y(a * 2.0);
                size *= smooth(0.0, 0.15, k);
            }
            Path::Confetti { from, speed, phase } => {
                // Air slows the paper down until it only sinks.
                let slow = (1.0 - (-2.6 * age).exp()) / 2.6;
                t.translation = *from + *speed * slow - Vec3::Y * 0.42 * (age - slow);
                t.rotation = Quat::from_euler(EulerRot::XYZ, *phase + age * 7.0, *phase * 1.7, age * 5.0);
            }
            Path::Crown { from, way } => {
                let (at, roll) = bounce(age);
                t.translation =
                    vec3(from.x, 0.0, from.z) + *way * (0.25 + 0.45 * roll) + Vec3::Y * (from.y * at + 0.02);
                t.rotation = Quat::from_axis_angle(way.cross(Vec3::Y), (roll * TAU).min(TAU));
                size = p.size;
            }
        }
        t.scale = Vec3::splat(size.max(0.0001));
    }
}

/// Height (1 is the start) and progress of something that falls and jumps twice.
fn bounce(age: f32) -> (f32, f32) {
    let roll = smooth(0.0, 1.0, age);
    let mut t = age;
    for (half, top) in [(0.36f32, 1.0f32), (0.22, 0.32), (0.12, 0.08)] {
        // The first arc starts at its top.
        let start = if top == 1.0 { 0.0 } else { -half };
        if t < half - start {
            return ((1.0 - ((t + start) / half).powi(2)) * top, roll);
        }
        t -= half - start;
    }
    (0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VICTIMS: [Role; 5] = [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen];

    #[test]
    fn scenes_are_in_order_and_not_too_long() {
        for (hero, victim) in ROLES.into_iter().flat_map(|h| VICTIMS.map(|v| (h, v))) {
            for (style, longest, distance, from_top) in [
                (Captures::Full, 6.5, 1.0, 0.0),
                (Captures::Full, 6.9, 9.9, 1.0), // well below pawntale_net::LONGEST_SCENE
                (Captures::Short, 2.3, 1.0, 0.0),
                (Captures::Short, 2.8, 9.9, 1.0),
            ] {
                let p = Plan::capture(style, distance, hero, victim, from_top);
                assert!([p.enter, p.run, p.strike, p.hit, p.gone, p.home, p.end].is_sorted(), "{p:?}");
                assert!(p.end < longest, "{style:?} {hero:?} takes {victim:?} over {distance}: {} s", p.end);
            }
        }
        for style in [Captures::Short, Captures::Full] {
            let p = Plan::finale(style, 1.0);
            assert!([p.enter, p.run, p.strike, p.hit, p.gone, p.home, p.end].is_sorted() && p.end < 6.5, "{p:?}");
        }
    }

    #[test]
    fn camera_sees_every_fight_from_the_side() {
        for i in 0..16 {
            for j in 0..16 {
                let yaw = i as f32 * TAU / 16.0;
                let way = Quat::from_rotation_y(j as f32 * TAU / 16.0) * Vec3::X;
                let turn = side_view(yaw, way);
                let ahead = Quat::from_rotation_y(yaw + turn) * Vec3::NEG_Z;
                assert!(turn.abs() < 1.1 && ahead.dot(way).abs() < 0.48, "yaw {yaw}, way {way}, turn {turn}");
            }
        }
    }

    #[test]
    fn every_costume_and_movement_exists_in_the_files() {
        for role in ROLES {
            let look = costume(role);
            let file = format!("{}/../../assets/characters/{}.glb", env!("CARGO_MANIFEST_DIR"), look.file);
            let data = std::fs::read(file).unwrap();
            let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let text = std::str::from_utf8(&data[20..20 + size]).unwrap();
            let clips = defeat(role).clips.iter().map(|c| c.1).chain([
                attack(role).clip,
                "Sit_Floor_Down",
                "head",
                "handslot.r",
            ]);
            for name in look.props.iter().copied().chain(clips).chain(REPEATED) {
                assert!(text.contains(&format!("\"name\":\"{name}\"")), "{name} is missing in {}", look.file);
            }
        }
    }

    #[test]
    fn victims_fall_smoothly_and_disappear() {
        for role in VICTIMS {
            let end = defeat(role).length;
            let steps: Vec<Pose> = (0..=100).map(|i| fall(role, end * i as f32 / 100.0)).collect();
            assert!(steps[0].size > 0.99 && steps[100].size < 0.01, "{role:?}");
            assert!(steps.windows(2).all(|w| (w[0].up - w[1].up).abs() < 0.08 && w[1].up >= -0.001), "{role:?}");
        }
        assert_eq!(bounce(0.0).0, 1.0);
        assert!((0..200).map(|i| bounce(i as f32 / 100.0).0).all(|h| (-0.01..=1.0).contains(&h)));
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
        for role in ROLES {
            assert!(clothes(costume(role).file).iter().all(|&(column, row, _)| row > 0 || column > 2));
        }
    }
}
