// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dramatic mode: pieces turn into characters, act out a capture or the checkmate, and turn back into pieces.
//!
//! Every role has its own attack, and every role that can be captured has its own defeat. Any attack goes with any
//! defeat: 6 + 5 animations and the finale make 31 different scenes. The cinema is a cruel version of them for adults, see
//! [`cinema`].
mod cinema;

use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    ops::Range,
    time::Duration,
};

use bevy::{
    camera::visibility::NoFrustumCulling, gltf::Gltf, light::EnvironmentMapLight, prelude::*, window::RequestRedraw,
    world_serialization::WorldInstanceReady,
};
use pawntale_core::{
    Step,
    shakmaty::{Color as Side, Role},
};

use crate::{
    board::Piece,
    camera::{PLAIN, SKY, SUN, View, place, smooth},
    costume::{CROWN, ROLES, STAR, STONE, Worn, characters, costume, dye, finishes, finishes_of, glow, halve, worn},
    effects::{self, Bit, Lay, Sparks, Sprite, Way, dice, round},
    settings::Captures,
    sound::{Sound, Sounds},
};
use cinema::{Break, Limb, Marks, Props, Rubble, Skin, skins};
pub use cinema::{Fate, Finger, Loose};

/// Height of a character compared to its file. A king is about 1.5 squares high.
const SIZE: f32 = 0.6;

pub fn plugin(app: &mut App) {
    app.add_plugins(effects::plugin)
        .init_resource::<Theatre>()
        .add_systems(Update, (hire, rehearse, mood, falling).run_if(resource_exists::<Wardrobe>))
        .add_systems(Update, (cinema::break_up, cinema::tumble, cinema::grasp).chain().after(act))
        .add_systems(PostUpdate, follow.after(TransformSystems::Propagate).before(effects::weave));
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
    /// What leaves a trail in the air: the two ends as a bone and a distance along it.
    edge: Option<[(&'static str, f32); 2]>,
    /// How long before the hit the trail begins.
    swing: f32,
}

const HAND: &str = "handslot.r";
/// The bones that effects follow.
const FOLLOWED: [&str; 7] = [HAND, "lowerleg.r", "toes.r", "head", "upperarm.r", "upperleg.l", "upperleg.r"];

fn attack(role: Role) -> Attack {
    let usual = Attack {
        approach: Approach::Run,
        reach: 0.85,
        clip: "",
        hit: 0.5,
        push: 0.22,
        lifts: false,
        bolt: false,
        edge: None,
        swing: 0.3,
    };
    match role {
        // Runs up and thrusts with the spear.
        Role::Pawn => Attack {
            reach: 1.15,
            clip: "1H_Melee_Attack_Stab",
            hit: 0.6,
            edge: Some([(HAND, 0.85), (HAND, 1.5)]),
            swing: 0.16,
            ..usual
        },
        // Leaps and strikes with the sword while landing.
        Role::Knight => Attack {
            approach: Approach::Leap,
            clip: "1H_Melee_Attack_Slice_Diagonal",
            hit: 0.45,
            edge: Some([(HAND, 0.3), (HAND, 1.42)]),
            swing: 0.24,
            ..usual
        },
        // Stays away and throws a ball of light.
        Role::Bishop => Attack { reach: 2.0, clip: "Spellcast_Shoot", hit: 0.75, push: 0.35, bolt: true, ..usual },
        // Whirls around with the axe.
        Role::Rook => Attack {
            reach: 0.95,
            clip: "2H_Melee_Attack_Spin",
            hit: 0.9,
            push: 0.3,
            edge: Some([(HAND, 0.45), (HAND, 1.3)]),
            swing: 0.6,
            ..usual
        },
        // Lifts the victim with her wand and lets it drop.
        Role::Queen => Attack { reach: 1.3, clip: "Spellcast_Raise", hit: 1.35, push: 0.1, lifts: true, ..usual },
        // Walks up with dignity, then kicks.
        Role::King => Attack {
            approach: Approach::March,
            clip: "Unarmed_Melee_Attack_Kick",
            hit: 0.42,
            push: 0.75,
            edge: Some([("lowerleg.r", 0.0), ("toes.r", 0.12)]),
            swing: 0.2,
            ..usual
        },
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

#[derive(Resource, Default)]
pub struct Theatre {
    scene: Option<Scene>,
    skip: bool,
    /// The game has just ended with a checkmate, and the finale follows as soon as everything stands still.
    pub encore: bool,
    /// The next scene in the cinema shows this one. Only for tests and pictures.
    pub wish: Option<Fate>,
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
    /// Everybody stands still for this long. A short stop at the hit gives it weight.
    hold: f32,
    /// Where the magic left the staff.
    muzzle: Vec3,
    /// How the victim ends in the cinema. In the other styles it just falls.
    fate: Option<Fate>,
    /// Towards the camera, along the board.
    side: Vec3,
    /// Where the camera stands when the scene begins.
    yaw: f32,
    /// What breaks in this picture.
    breaks: Vec<Break>,
    /// Bones that bleed, since when and how much.
    wounds: Vec<(&'static str, f32, f32)>,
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
        if style == Captures::Cinema {
            Self::last_act(from_top)
        } else if style == Captures::Full {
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
    cape: Option<Entity>,
    /// Where effects begin.
    bones: HashMap<&'static str, Entity>,
    clips: HashMap<String, AnimationNodeIndex>,
    playing: &'static str,
    /// Everything that can be seen of the character, and how it looks in the four skins of the cinema.
    looks: Vec<(Entity, [Handle<StandardMaterial>; 4])>,
    skin: Skin,
    /// What has been cut off, and what covers the cuts.
    lost: Vec<Entity>,
    caps: Vec<Entity>,
    /// How far the wind lifts the cape, and where the character was in the last picture.
    wind: f32,
    was: Vec3,
    /// Pictures that this character still has to be drawn in, too small to see. The graphics card learns how to draw it
    /// before the first capture and not in the middle of it.
    rehearsals: u8,
}

impl Actor {
    /// Nothing is missing, and nothing of the cinema can be seen any more.
    pub fn whole(&self) -> bool {
        self.lost.is_empty() && self.caps.is_empty() && self.skin == Skin::Own
    }
}

/// The crown of a beaten king. It falls, jumps twice and lies still.
#[derive(Component)]
struct Falling {
    age: f32,
    from: Vec3,
    way: Vec3,
}

/// Something to wear: the bone that carries it, its shape, and whether the king loses it.
type Piecework = (&'static str, Handle<Mesh>, bool);

#[derive(Resource)]
pub struct Wardrobe {
    files: HashMap<&'static str, Handle<Gltf>>,
    worn: HashMap<(Side, Role), Vec<Piecework>>,
    /// The colours are in the shapes. There is one for every skin.
    painted: [Handle<StandardMaterial>; 4],
    props: Props,
}

pub fn load(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let files = characters().into_iter().map(|c| (c, server.load(format!("characters/{c}.glb")))).collect();
    // All costumes together take a tenth of a second, so they are made at the same time.
    let sewn = std::thread::scope(|all| {
        let who = Side::ALL.into_iter().flat_map(|s| ROLES.map(|r| (s, r)));
        let work: Vec<_> = who.map(|(s, r)| ((s, r), all.spawn(move || worn(r, s)))).collect();
        work.into_iter().map(|(who, w)| (who, w.join().expect("a costume"))).collect::<Vec<_>>()
    });
    let mut hang = |all: Vec<Worn>| all.into_iter().map(|w| (w.bone, meshes.add(w.mesh), w.falls)).collect();
    let worn = sewn.into_iter().map(|(who, all)| (who, hang(all))).collect();
    let painted = materials.add(StandardMaterial {
        // The picture says how much of both a place has.
        metallic_roughness_texture: Some(images.add(finishes())),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let props = Props::new(&mut meshes, &mut materials, &painted);
    let painted = skins(&mut materials, &painted);
    let sparks = Sparks::load(&mut commands, &mut meshes, &mut images, &mut materials);
    commands.insert_resource(sparks);
    let rubble = Rubble::new(&mut commands, &mut meshes, painted[0].clone());
    commands.insert_resource(rubble);
    commands.insert_resource(Wardrobe { files, worn, painted, props });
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
        let actor = Actor {
            kind,
            player: None,
            crown: None,
            cape: None,
            bones: HashMap::new(),
            clips,
            playing: "",
            looks: vec![],
            skin: Skin::Own,
            lost: vec![],
            caps: vec![],
            wind: 0.0,
            was: Vec3::ZERO,
            rehearsals: 4,
        };
        commands
            .spawn((
                actor,
                AnimationGraphHandle(graphs.add(graph)),
                WorldAssetRoot(file.scenes[0].clone()),
                Transform::from_scale(Vec3::splat(0.0005)),
                Visibility::Visible,
            ))
            .observe(dress);
    }
}

fn rehearse(mut actors: Query<(&mut Actor, &mut Visibility)>) {
    for (mut a, mut seen) in &mut actors {
        if a.rehearsals > 0 && a.player.is_some() {
            a.rehearsals -= 1;
            // Whoever is on stage already stays there.
            if a.rehearsals == 0 && a.playing.is_empty() {
                *seen = Visibility::Hidden;
            }
        }
    }
}

fn dress(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut dyed: Local<HashMap<(Side, Role), [Handle<StandardMaterial>; 4]>>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    mut actors: Query<&mut Actor>,
    children: Query<&Children>,
    parts: Query<(Option<&Name>, Option<&ChildOf>, Has<AnimationPlayer>, Has<Mesh3d>)>,
) {
    let Ok(mut actor) = actors.get_mut(ready.entity) else { return };
    let (side, role) = actor.kind;
    let look = costume(role);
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
            let made = dyed.get(&actor.kind).cloned().or_else(|| {
                let mut material = materials.get(plain)?.clone();
                let mut picture = images.get(material.base_color_texture.as_ref()?)?.clone();
                let (width, height) = (picture.width(), picture.height());
                let data = picture.data.as_mut()?;
                dye(data, width as usize, role, side);
                *data = halve(data, width as usize);
                (picture.texture_descriptor.size.width, picture.texture_descriptor.size.height) =
                    (width / 2, height / 2);
                material.base_color_texture = Some(images.add(picture));
                material.metallic_roughness_texture = Some(images.add(finishes_of(role)));
                (material.perceptual_roughness, material.metallic) = (1.0, 1.0);
                let own = materials.add(material);
                Some(skins(&mut materials, &own))
            });
            if let Some(all) = made {
                dyed.insert(actor.kind, all.clone());
                commands.entity(e).insert(MeshMaterial3d(all[0].clone()));
                actor.looks.push((e, all));
            }
        }
        let name = name.map_or("", |n| n.as_str());
        let holder = parent.and_then(|p| parts.get(p.parent()).ok()).and_then(|p| p.0).map_or("", |n| n.as_str());
        if ["head", "handslot.l", "handslot.r"].contains(&holder) && !look.props.contains(&name) {
            commands.entity(e).insert(Visibility::Hidden);
        }
        if name.ends_with("_Cape") {
            actor.cape = Some(e);
        }
        if let Some(bone) = FOLLOWED.into_iter().find(|b| *b == name) {
            actor.bones.insert(bone, e);
        }
        for (_, mesh, falls) in wardrobe.worn[&(side, role)].iter().filter(|w| w.0 == name) {
            let shape = (Mesh3d(mesh.clone()), MeshMaterial3d(wardrobe.painted[0].clone()));
            let at = Transform::from_xyz(0.0, if *falls { CROWN } else { 0.0 }, 0.0);
            let worn = commands.spawn((shape, at, NoFrustumCulling, ChildOf(e))).id();
            actor.looks.push((worn, wardrobe.painted.clone()));
            if *falls {
                actor.crown = Some(worn);
            }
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
        self.scene.as_ref().is_some_and(|s| s.style >= Captures::Full && s.time > 0.3)
    }

    /// How far the black bars of the cinema are open, from 0 to 1.
    pub fn bars(&self) -> f32 {
        self.scene.as_ref().map_or(0.0, Scene::bars)
    }

    pub fn is_finale(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.finale)
    }

    pub fn skip(&mut self) {
        self.skip = self.scene.is_some();
    }

    pub fn ready(&self, actors: &Query<(Entity, &mut Actor)>) -> bool {
        actors.iter().filter(|(_, a)| a.player.is_some() && a.rehearsals == 0).count() == 2 * ROLES.len()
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
        let fate = (style == Captures::Cinema).then(|| self.wish.unwrap_or_else(|| Fate::of(step, victim)));
        let (far, from_top) = (from.distance(foe), 1.0 - view.tilt);
        let plan = match fate {
            Some(fate) => Plan::cinema(fate, step.role, far, from_top),
            None => Plan::capture(style, far, step.role, victim, from_top),
        };
        commands.entity(winner).insert(Acting);
        commands.entity(loser).remove::<Piece>();
        let way = (foe - from).normalize_or(Vec3::NEG_Z);
        (view.close, view.lift) = (if style >= Captures::Full { 1.0 } else { 0.0 }, 0.0);
        let back = fate.map_or(attack(step.role).reach, |f| f.story().reach * 0.8).min(far) * 0.42;
        (view.scene, view.focus_at, view.focus_yaw) = (true, foe - way * back, side_view(view.yaw_to, way));
        let hero = Part { body: winner, kind: (step.side, step.role), from, to };
        let other = Part { body: loser, kind: (!step.side, victim), from: foe, to: foe };
        self.skip = false;
        self.scene = Some(Scene {
            cast: [hero, other],
            finale: false,
            foe,
            plan,
            style,
            time: 0.0,
            effects: 0,
            hold: 0.0,
            muzzle: from,
            fate,
            side: towards(view, way),
            yaw: view.focus_yaw,
            breaks: vec![],
            wounds: vec![],
        });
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
        (view.close, view.lift) = (if style >= Captures::Full { 1.0 } else { 0.0 }, 0.0);
        (view.scene, view.focus_at, view.focus_yaw) = (true, king.1, side_view(view.yaw_to, way));
        let plan = Plan::finale(style, 1.0 - view.tilt);
        let hero = Part { body, kind: (side, role), from: at, to: at };
        let king_part = Part { body: king.0, kind: (!side, Role::King), from: king.1, to: king.1 };
        self.skip = false;
        self.scene = Some(Scene {
            cast: [hero, king_part],
            finale: true,
            foe: king.1,
            plan,
            style,
            time: 0.0,
            effects: 0,
            hold: 0.0,
            muzzle: at,
            fate: (style == Captures::Cinema).then_some(Fate::Hell),
            side: towards(view, way),
            yaw: view.focus_yaw,
            breaks: vec![],
            wounds: vec![],
        });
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
                // Everybody is whole again.
                for e in a.lost.drain(..) {
                    commands.entity(e).insert(Visibility::Inherited);
                }
                for e in a.caps.drain(..) {
                    commands.entity(e).despawn();
                }
                if std::mem::take(&mut a.skin) != Skin::Own {
                    for (e, all) in &a.looks {
                        commands.entity(*e).insert(MeshMaterial3d(all[0].clone()));
                    }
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

/// From the fight to the camera, along the board and across the way of the attacker.
fn towards(view: &View, way: Vec3) -> Vec3 {
    let across = way.cross(Vec3::Y);
    let eye = Quat::from_rotation_y(view.yaw_to + view.focus_yaw) * Vec3::Z;
    across * across.dot(eye).signum()
}

/// Grows from 0 to 1 with a small overshoot, which looks like popping up.
fn pop(a: f32, b: f32, t: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * x * x * x + 1.7 * x * x
}

/// A body that swings after a landing or a hit: 1 is its usual height. `t` is the time since then.
fn wobble(t: f32, much: f32) -> f32 {
    if t < 0.0 { 1.0 } else { 1.0 - much * (-7.0 * t).exp() * (t * 17.0).cos() }
}

/// What a character does at one moment.
struct Act {
    at: Vec3,
    turn: Quat,
    size: f32,
    /// How tall the body is compared to usual. It gets thinner when it is stretched.
    stretch: f32,
    clip: &'static str,
    /// The moment of the movement that is shown. None lets it run.
    seek: Option<f32>,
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
        let reach = self.doom().map_or(a.reach, |(fate, h)| fate.away(h));
        let stop = self.foe - way * reach.min(hero.from.distance(self.foe));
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
        let mut stretch = wobble(t - p.enter - 0.45 * first, 0.16);
        if a.approach == Approach::Leap {
            // Long in the air and short after the landing.
            stretch *= (1.0 + 0.16 * (run * TAU).sin().abs() * f32::from(run < 1.0)) * wobble(t - p.strike, 0.24);
        }
        let hero_act = Act { at, turn: ahead, size, stretch, clip, seek: None, speed: p.pace };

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
            stretch: wobble(t - p.enter - 0.45 * first, 0.16) * wobble(t - p.hit, 0.22),
            clip,
            seek: None,
            speed: p.fall,
        };
        if self.fate.is_some() {
            return [self.executioner(hero_act), self.doomed(victim_act)];
        }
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
        let stretch = wobble(t - p.enter - 0.45 * first, 0.16);
        let turn = half * Quat::from_rotation_y(turn);
        let king = Act { at: self.foe, turn, size, stretch, clip: king, seek: None, speed: p.pace };
        // In the cinema, the king has some time to sit there before the ground opens.
        let king = if self.doom().is_some_and(|d| d.1 > 0.95) { self.doomed(king) } else { king };
        [Act { at: self.cast[0].from, turn: ahead, size, stretch, clip: hero, seek: None, speed: p.pace }, king]
    }

    /// Clouds, sparks and sounds with their times, in order.
    fn effects(&self) -> Vec<(f32, Vec3, Effect)> {
        use Effect::*;
        let (p, way) = (&self.plan, self.way());
        let [hero, victim] = &self.cast;
        if self.finale {
            // In the cinema, the party begins when the king is gone.
            let party = if self.fate.is_some() { p.gone - 0.4 } else { p.hit };
            let mut all = vec![
                (p.enter + 0.05, hero.from, Enter(hero.kind.1)),
                (p.enter + 0.05, self.foe, Enter(Role::King)),
                (p.hit - 0.15, self.foe, Crown),
                (p.hit, hero.from, Spot),
                (party, self.foe, Confetti),
                (party + 0.8, hero.from, Confetti),
                (p.end - 0.32, hero.from, Cloud),
                (p.end - 0.32, self.foe, Cloud),
            ];
            all.extend(self.events());
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            return all;
        }
        let a = attack(hero.kind.1);
        let chest = self.foe + Vec3::Y * 0.6;
        let mut all =
            vec![(p.enter + 0.05, hero.from, Enter(hero.kind.1)), (p.enter + 0.05, self.foe, Enter(victim.kind.1))];
        if a.approach == Approach::Leap {
            all.push((p.run, hero.from, Dust));
            all.push((p.strike, self.foe - way * a.reach, Dust));
        }
        if self.fate.is_some() {
            all.extend(self.events());
            all.push((p.end - 0.32, hero.to, Cloud));
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            return all;
        }
        all.push((p.strike, self.foe, Swing));
        all.push((p.hit, chest - way * 0.2, Hit));
        if a.bolt {
            all.push((p.hit - FLIGHT, self.foe, Bolt));
        }
        if a.lifts {
            all.push((p.strike + 0.1 / p.pace, self.foe, Circle));
        }
        let last = self.foe + way * a.push;
        match victim.kind.1 {
            Role::Pawn => all.push((p.gone - 0.12, self.foe + way * a.push * 6.0, Cloud)),
            Role::Rook => {
                all.push((p.hit + 0.15 / p.fall, last, Stars));
                all.push((p.hit + 1.6 / p.fall, last + way * 0.3, Thud));
            }
            Role::Knight => all.push((p.hit + 1.1 / p.fall, last + way * 0.3, Thud)),
            Role::Bishop => all.push((p.gone - 0.25, last + Vec3::Y * 0.9, Vanish)),
            _ => all.push((p.gone - 0.3, last + Vec3::Y * 0.3, Petals)),
        }
        all.push((p.gone - 0.1, last + way * 0.2, Cloud));
        all.push((p.end - 0.32, hero.to, Cloud));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }

    /// The two ends of the weapon, while it leaves a trail.
    fn swinging(&self) -> Option<[(&'static str, f32); 2]> {
        if self.fate.is_some() {
            return self.blade();
        }
        let (t, p, a) = (self.time, &self.plan, attack(self.cast[0].kind.1));
        a.edge.filter(|_| !self.finale && t > p.hit - a.swing / p.pace && t < p.hit + 0.13 / p.pace)
    }

    /// How much darker it gets around the scene, like in a theatre: 0 is as bright as always.
    fn dark(&self) -> f32 {
        let (t, p) = (self.time, &self.plan);
        if self.style < Captures::Full || t > p.end - 0.45 {
            return 0.0;
        }
        if self.fate.is_some() {
            return self.gloom();
        }
        match self.cast[0].kind.1 {
            _ if self.finale => 0.55,
            // Magic shines more in the dark.
            Role::Bishop | Role::Queen => 0.6,
            _ => 0.32,
        }
    }

    /// Everything that comes little by little: dust under running feet, magic that gathers, smoke behind somebody who
    /// flies. `before` is the time of the last picture, `tip` is the end of the staff or the wand.
    fn stream(&self, before: f32, sparks: &mut Sparks, tip: Vec3, acts: &[Act; 2], marks: &Marks) {
        self.flow(before, sparks, tip, acts, marks);
        if self.finale {
            return;
        }
        let (t, p, way) = (self.time, &self.plan, self.way());
        // The numbers of all moments since the last picture, if there is one every `gap` seconds.
        let ticks = |from: f32, to: f32, gap: f32| -> Range<usize> {
            let n = |t: f32| ((t.min(to) - from) / gap).ceil().max(0.0) as usize;
            n(before)..n(t)
        };
        let (hero, victim) = (self.cast[0].kind.1, self.cast[1].kind.1);
        let (a, light) = (attack(hero), glow(hero));
        let feet = if a.approach == Approach::March { 0.24 } else { 0.1 };
        if a.approach != Approach::Leap && acts[0].clip != "Idle" {
            for _ in ticks(p.run, p.strike - 0.05, feet) {
                sparks.smoke(acts[0].at - way * 0.12, 3, 0.16, 0.12, 0.35);
            }
        }
        if a.approach == Approach::Leap {
            for i in ticks(p.run + 0.04, p.strike, 0.016) {
                let off = vec3(dice(i, 20) - 0.5, 1.1 * dice(i, 21), dice(i, 22) - 0.5) * vec3(0.5, 1.0, 0.5);
                sparks.add(Bit {
                    sprite: Sprite::Streak,
                    at: acts[0].at + off - way * 0.25,
                    way: Way::Fly { speed: -way * 0.8, drag: 0.0, fall: 0.0 },
                    lay: Lay::Along(9.0),
                    life: 0.2,
                    size: (0.03, 0.012),
                    colour: (LinearRgba::WHITE.with_alpha(0.7), light[1].with_alpha(0.4)),
                    ..default()
                });
            }
        }
        if self.fate.is_some() {
            return;
        }
        if a.bolt {
            // Light gathers in the stone of the staff.
            let (from, to) = (p.strike + 0.05, p.hit - FLIGHT);
            for i in ticks(from, to, 0.014) {
                let k = ((t - from) / (to - from)).clamp(0.0, 1.0);
                let off = vec3(dice(i, 23) - 0.5, dice(i, 24) - 0.5, dice(i, 25) - 0.5).normalize_or(Vec3::Y) * 0.62;
                sparks.add(Bit {
                    way: Way::Reach { from: tip + off, to: tip, high: 0.05 },
                    life: 0.2,
                    size: (0.035, 0.075),
                    colour: (light[1], light[0]),
                    solid: 0.6,
                    fade: (0.3, 0.95),
                    ..default()
                });
                sparks.add(Bit {
                    at: tip,
                    life: 0.07,
                    size: (0.12 + 0.24 * k, 0.16 + 0.24 * k),
                    colour: (light[1].with_alpha(0.5), light[1].with_alpha(0.3)),
                    solid: 0.3,
                    ..default()
                });
            }
            // A tail behind the ball.
            let k = ((t - to) / FLIGHT).clamp(0.0, 1.0);
            let at = self.muzzle.lerp(self.foe + Vec3::Y * 0.6, k);
            for i in ticks(to, p.hit, 0.007) {
                let off = vec3(dice(i, 26) - 0.5, dice(i, 27) - 0.5, dice(i, 28) - 0.5);
                sparks.add(Bit {
                    sprite: if i % 4 == 0 { Sprite::Star } else { Sprite::Glow },
                    at: at + off * 0.12 - way * 0.1 * dice(i, 29),
                    way: Way::Fly { speed: off * 1.3 - way * 0.6, drag: 2.0, fall: 0.8 },
                    life: 0.26 + 0.24 * dice(i, 30),
                    size: (0.13, 0.02),
                    colour: (light[0], light[1]),
                    solid: 0.6,
                    fade: (0.0, 0.3),
                    ..default()
                });
            }
        }
        if a.lifts {
            // The star of the wand shines, and light winds around the victim.
            for i in ticks(p.strike + 0.12 / p.pace, p.hit - 0.1, 0.02) {
                sparks.add(Bit {
                    at: tip,
                    life: 0.09,
                    size: (0.2, 0.3),
                    colour: (light[1].with_alpha(0.55), light[1].with_alpha(0.2)),
                    solid: 0.3,
                    ..default()
                });
                sparks.add(Bit {
                    sprite: if i % 3 == 0 { Sprite::Star } else { Sprite::Glow },
                    way: Way::Orbit {
                        centre: self.foe + Vec3::Y * 0.05,
                        radius: (0.62, 0.36),
                        phase: i as f32 * 2.1,
                        speed: 5.5,
                        rise: 1.9,
                    },
                    lay: Lay::Face(i as f32, 4.0),
                    life: 0.62,
                    size: (0.1, 0.05),
                    colour: (light[0], light[1]),
                    solid: 0.75,
                    fade: (0.15, 0.6),
                    ..default()
                });
            }
        }
        if hero == Role::Rook {
            // The axe whirls up the dust.
            for i in ticks(p.hit - a.swing / p.pace, p.hit + 0.1, 0.022) {
                let turn = Vec2::from_angle(i as f32 * 0.9) * 0.6;
                let side = vec3(-turn.y, 0.12, turn.x);
                let shade = LinearRgba::rgb(0.72, 0.68, 0.62);
                sparks.add(Bit {
                    sprite: Sprite::Puff,
                    at: acts[0].at + vec3(turn.x, 0.09, turn.y),
                    way: Way::Fly { speed: side * 2.6, drag: 3.0, fall: 0.0 },
                    lay: Lay::Face(i as f32, 1.0),
                    life: 0.42,
                    size: (0.08, 0.2),
                    colour: (shade.with_alpha(0.75), shade.with_alpha(0.5)),
                    fade: (0.05, 0.2),
                    ..default()
                });
            }
        }
        let fallen = &acts[1];
        if t < p.hit || fallen.size < 0.05 {
            return;
        }
        if hero == Role::King {
            // The kick sends everybody sliding over the board.
            for _ in ticks(p.hit, p.hit + 0.24, 0.034) {
                sparks.smoke(fallen.at.with_y(0.0), 3, 0.34, 0.13, 0.7);
            }
        }
        match victim {
            Role::Pawn => {
                for i in ticks(p.hit, p.gone - 0.1, 0.022) {
                    let shade = LinearRgba::rgb(0.8, 0.8, 0.85);
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        at: fallen.at + Vec3::Y * 0.35 + (round(i, 7, 0.0) - way) * 0.08,
                        lay: Lay::Face(i as f32, 1.0),
                        life: 0.45,
                        size: (0.16, 0.05),
                        colour: (shade.with_alpha(0.8), shade.with_alpha(0.4)),
                        fade: (0.1, 0.2),
                        ..default()
                    });
                }
            }
            Role::Bishop => {
                let own = glow(victim);
                for i in ticks(p.hit + 0.3 / p.fall, p.gone - 0.05, 0.012) {
                    sparks.add(Bit {
                        sprite: if i % 4 == 0 { Sprite::Star } else { Sprite::Glow },
                        way: Way::Orbit {
                            centre: fallen.at.with_y(0.05),
                            radius: (0.6, 0.12),
                            phase: i as f32 * 2.4,
                            speed: 11.0,
                            rise: fallen.at.y + 1.1,
                        },
                        life: 0.4,
                        size: (0.1, 0.04),
                        colour: (own[0], own[1]),
                        solid: 0.7,
                        fade: (0.1, 0.6),
                        ..default()
                    });
                }
            }
            _ => {}
        }
    }

    /// Shows one effect.
    fn show(&self, effect: Effect, at: Vec3, sparks: &mut Sparks) {
        let (p, way) = (&self.plan, self.way());
        let hero = self.cast[0].kind.1;
        let light = glow(hero);
        let floor = at.with_y(0.0);
        match effect {
            Effect::Swing | Effect::Crown => {}
            Effect::Stab
            | Effect::Cut(_)
            | Effect::Puddle
            | Effect::Gather
            | Effect::Strike(_)
            | Effect::Ash
            | Effect::Chill
            | Effect::Frozen
            | Effect::Shatter
            | Effect::Rumble
            | Effect::Pit
            | Effect::Grab
            | Effect::Swallow => self.gore(effect, at, sparks),
            Effect::Enter(role) => {
                let own = glow(role);
                sparks.smoke(at, 12, 0.42, 0.2, 0.7);
                sparks.wave(at, own[1], 0.95, 0.45);
                sparks.motes(at, 14, 0.75, 2.1, own);
            }
            Effect::Cloud => {
                sparks.smoke(at, 13, 0.4, 0.22, 0.8);
                sparks.motes(at, 6, 0.6, 1.4, [LinearRgba::WHITE, light[1]]);
            }
            Effect::Dust => {
                sparks.smoke(at, 14, 0.75, 0.15, 0.12);
                sparks.wave(at, LinearRgba::rgb(0.9, 0.9, 0.92).with_alpha(0.7), 0.8, 0.3);
            }
            Effect::Thud => {
                if self.fate.is_some() {
                    // Clouds would hide what lies there.
                    return sparks.smoke(at, 7, 1.0, 0.07, 0.05);
                }
                sparks.smoke(at, 18, 0.95, 0.2, 0.15);
                sparks.wave(at, LinearRgba::rgb(0.9, 0.88, 0.84).with_alpha(0.8), 1.1, 0.35);
                chips(sparks, at + Vec3::Y * 0.1, Vec3::ZERO, 8, LinearRgba::rgb(0.3, 0.33, 0.4));
            }
            Effect::Hit => self.hit(at, sparks),
            Effect::Bolt => {
                let to = at + Vec3::Y * 0.6;
                for (size, colour, solid) in
                    [(0.42, light[1].with_alpha(0.7), 0.35), (0.22, light[1], 0.8), (0.13, LinearRgba::WHITE, 1.0)]
                {
                    sparks.add(Bit {
                        way: Way::Reach { from: self.muzzle, to, high: 0.04 },
                        life: FLIGHT,
                        size: (size, size * 1.1),
                        colour: (colour, colour),
                        solid,
                        fade: (0.0, 0.98),
                        ..default()
                    });
                }
                sparks.burst(self.muzzle, 0.2, light);
                sparks.flash(self.muzzle, light[1], 26_000.0, 0.25);
            }
            Effect::Circle => {
                let life = (p.hit - self.time) + 0.25;
                for (size, turn, colour) in [(0.78, 1.5, light[1]), (0.8, 1.5, light[0].with_alpha(0.55))] {
                    sparks.add(Bit {
                        sprite: Sprite::Circle,
                        at: floor.with_y(0.022),
                        lay: Lay::Flat(0.0, turn),
                        life,
                        size: (0.25, size),
                        colour: (colour, colour),
                        solid: 0.7,
                        fade: (0.12, 0.85),
                        ..default()
                    });
                }
                sparks.add(Bit {
                    at: floor.with_y(0.015),
                    lay: Lay::Flat(0.0, 0.0),
                    life,
                    size: (0.3, 1.25),
                    colour: (light[1].with_alpha(0.65), light[1].with_alpha(0.65)),
                    solid: 0.3,
                    fade: (0.2, 0.8),
                    ..default()
                });
                sparks.flash(floor + Vec3::Y * 0.35, light[1], 20_000.0, life);
            }
            Effect::Vanish => {
                let own = glow(self.cast[1].kind.1);
                sparks.motes(at, 26, 1.0, 1.2, own);
                sparks.burst(at + Vec3::Y * 0.4, 0.34, own);
                sparks.flash(at, own[1], 24_000.0, 0.3);
            }
            Effect::Petals => {
                let own = glow(Role::Queen);
                sparks.motes(at, 14, 0.8, 1.3, own);
                for i in 0..34 {
                    let out = round(i, 34, 0.2);
                    let shade = own[1].mix(&own[0], dice(i, 40));
                    sparks.add(Bit {
                        sprite: Sprite::Petal,
                        at,
                        way: Way::Sink {
                            from: at + out * 0.15,
                            speed: out * 1.5 + Vec3::Y * (1.2 + 1.7 * dice(i, 41)),
                        },
                        lay: Lay::Tumble(i as f32),
                        life: 1.3 + 0.5 * dice(i, 42),
                        size: (0.075, 0.06),
                        colour: (shade, shade),
                        fade: (0.0, 0.75),
                        ..default()
                    });
                }
            }
            Effect::Stars => {
                let top = 1.62 * costume(Role::Rook).build.y;
                for i in 0..6 {
                    sparks.add(Bit {
                        sprite: Sprite::Star,
                        way: Way::Orbit {
                            centre: at + Vec3::Y * (top - 0.08 * (i % 2) as f32),
                            radius: (0.42, 0.42),
                            phase: i as f32 / 6.0 * TAU,
                            speed: 5.2,
                            rise: 0.0,
                        },
                        lay: Lay::Face(0.0, 2.5),
                        life: (p.gone - p.hit) * 0.62,
                        size: (0.11, 0.12),
                        colour: (LinearRgba::rgb(1.0, 0.72, 0.12), LinearRgba::rgb(1.0, 0.62, 0.05)),
                        fade: (0.1, 0.85),
                        ..default()
                    });
                }
            }
            Effect::Spot => {
                // Warm light from a lamp above the stage.
                let lamp = LinearRgba::rgb(1.0, 0.8, 0.46);
                for (size, bright) in [(0.55, 0.13), (0.85, 0.1)] {
                    sparks.add(Bit {
                        sprite: Sprite::Beam,
                        at: floor,
                        lay: Lay::Up(3.0),
                        life: p.end - p.hit - 0.2,
                        size: (size, size),
                        colour: (lamp.with_alpha(bright), lamp.with_alpha(bright)),
                        solid: 0.0,
                        fade: (0.12, 0.85),
                        ..default()
                    });
                }
                sparks.wave(at, light[1], 1.3, 0.6);
                sparks.motes(at, 20, 1.0, 2.6, light);
                sparks.flash(at + Vec3::Y * 2.1, lamp, 36_000.0, p.end - p.hit);
            }
            Effect::Confetti => {
                const PAPER: [(u8, u8, u8); 5] = [
                    (0xFF, 0xB8, 0x1C),
                    (0xF2, 0x4B, 0x4B),
                    (0x2F, 0x86, 0xF0),
                    (0x3D, 0xB8, 0x5C),
                    (0xA8, 0x50, 0xEA),
                ];
                for i in 0..80 {
                    let out = round(i, 80, 0.15);
                    let (r, g, b) = PAPER[i % 5];
                    let colour = Color::srgb_u8(r, g, b).to_linear();
                    let speed = out * 2.1 + Vec3::Y * (2.4 + 2.2 * dice(i, 43));
                    sparks.add(Bit {
                        sprite: Sprite::Paper,
                        at,
                        way: Way::Sink { from: at + Vec3::Y * 0.5, speed },
                        lay: Lay::Tumble(i as f32),
                        life: 1.9 + 0.8 * dice(i, 44),
                        size: (0.05, 0.05),
                        colour: (colour, colour),
                        fade: (0.0, 0.8),
                        ..default()
                    });
                }
            }
        }
        // Somebody who is beaten slides a little, and the way there is still dusty.
        if effect == Effect::Thud {
            sparks.smoke(floor - way * 0.25, 4, 0.3, 0.12, 0.2);
        }
    }

    /// The moment of the hit. Every role has a way of its own.
    fn hit(&self, at: Vec3, sparks: &mut Sparks) {
        let (way, hero) = (self.way(), self.cast[0].kind.1);
        let light = glow(hero);
        let floor = self.foe.with_y(0.0);
        match hero {
            Role::Pawn => {
                // Lines in the direction of the thrust.
                for i in 0..9 {
                    let off = vec3(dice(i, 50) - 0.5, dice(i, 51) - 0.5, dice(i, 52) - 0.5) * 0.5;
                    sparks.add(Bit {
                        sprite: Sprite::Streak,
                        at: at + off - way * 0.75,
                        way: Way::Fly { speed: way * (6.0 + 3.0 * dice(i, 53)), drag: 5.0, fall: 0.0 },
                        lay: Lay::Along(11.0),
                        life: 0.2 + 0.08 * dice(i, 54),
                        size: (0.034, 0.012),
                        colour: (light[0], light[1]),
                        ..default()
                    });
                }
                sparks.burst(at, 0.34, light);
                sparks.sparks(at, way * 1.1, 16, 2.3, light);
            }
            Role::Knight => {
                sparks.burst(at, 0.42, light);
                sparks.sparks(at, way * 0.7 + Vec3::Y * 0.3, 26, 2.9, light);
            }
            Role::Bishop => {
                sparks.burst(at, 0.5, light);
                sparks.motes(at, 34, 1.7, 1.5, light);
                sparks.sparks(at, way * 0.4, 14, 2.6, light);
                sparks.wave(floor, light[1], 1.6, 0.5);
                for (size, life) in [(0.95, 0.34), (0.6, 0.24)] {
                    let colour = light[1];
                    sparks.add(Bit {
                        sprite: Sprite::Ring,
                        at,
                        life,
                        size: (0.1, size),
                        colour: (colour, colour),
                        solid: 0.4,
                        fade: (0.0, 0.25),
                        ..default()
                    });
                }
            }
            Role::Rook => {
                sparks.burst(at, 0.5, light);
                sparks.sparks(at, way * 0.5, 18, 3.0, light);
                chips(sparks, at, way, 20, LinearRgba::rgb(0.42, 0.42, 0.46));
                sparks.smoke(floor, 14, 0.9, 0.2, 0.3);
                sparks.wave(floor, light[1], 1.7, 0.45);
            }
            Role::Queen => {
                sparks.burst(at.with_y(0.35), 0.36, light);
                sparks.wave(floor, light[1], 1.7, 0.55);
                sparks.wave(floor, light[0], 1.1, 0.4);
                sparks.smoke(floor, 14, 0.8, 0.18, 0.2);
                sparks.motes(floor, 22, 1.4, 1.8, light);
            }
            Role::King => {
                sparks.burst(at, 0.56, light);
                sparks.sparks(at, way, 14, 2.6, light);
                for i in 0..7 {
                    let out = round(i, 7, 0.8);
                    sparks.add(Bit {
                        sprite: Sprite::Star,
                        at,
                        way: Way::Fly { speed: (out + way * 0.6) * 2.2 + Vec3::Y * 2.0, drag: 1.2, fall: 6.0 },
                        lay: Lay::Face(i as f32, 6.0),
                        life: 0.7,
                        size: (0.09, 0.07),
                        colour: (light[0], light[1]),
                        fade: (0.0, 0.7),
                        ..default()
                    });
                }
                sparks.wave(floor, light[1], 1.2, 0.35);
            }
        }
        let power = if matches!(hero, Role::Bishop | Role::Queen) { 60_000.0 } else { 26_000.0 };
        sparks.flash(at + Vec3::Y * 0.25 - way * 0.3, light[1].mix(&light[0], 0.4), power, 0.32);
    }
}

/// Bits of stone that fly off and fall on the board.
fn chips(sparks: &mut Sparks, at: Vec3, towards: Vec3, count: usize, colour: LinearRgba) {
    for i in 0..count {
        let speed = (round(i, count, 0.3) + towards * 0.8) * 2.1 + Vec3::Y * (1.2 + 2.2 * dice(i, 45));
        let shade = colour * (0.7 + 0.6 * dice(i, 46));
        sparks.add(Bit {
            sprite: Sprite::Chip,
            at,
            way: Way::Fly { speed, drag: 0.6, fall: 9.0 },
            lay: Lay::Face(i as f32, 9.0 * (dice(i, 47) - 0.5)),
            life: 0.7 + 0.4 * dice(i, 48),
            size: (0.035 + 0.04 * dice(i, 49), 0.03),
            colour: (shade.with_alpha(1.0), shade.with_alpha(1.0)),
            fade: (0.0, 0.8),
            ..default()
        });
    }
}

/// How long a ball of light flies.
const FLIGHT: f32 = 0.22;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Effect {
    /// Somebody appears, in the light of their role.
    Enter(Role),
    Cloud,
    Dust,
    Swing,
    Hit,
    Bolt,
    /// The magic circle of the queen.
    Circle,
    Vanish,
    Petals,
    Stars,
    Thud,
    Crown,
    /// A spotlight on the winner.
    Spot,
    Confetti,
    // Only in the cinema
    Stab,
    Cut(Limb),
    Puddle,
    /// Clouds come together.
    Gather,
    /// One of the three lightnings.
    Strike(u8),
    Ash,
    Chill,
    Frozen,
    Shatter,
    Rumble,
    /// The ground opens.
    Pit,
    Grab,
    /// The ground closes again.
    Swallow,
}

impl Effect {
    fn sound(self, hero: Role) -> Option<Sound> {
        Some(match (self, hero) {
            (Effect::Enter(_) | Effect::Cloud, _) => Sound::Puff,
            (Effect::Swing, Role::Pawn) => Sound::Knife,
            (Effect::Swing, Role::Knight) => Sound::Sword,
            (Effect::Swing, Role::Rook) => Sound::Axe,
            (Effect::Swing, Role::King) => Sound::Kick,
            // They raise a staff or a wand, and what follows is louder.
            (Effect::Swing, Role::Bishop | Role::Queen) => Sound::Puff,
            (Effect::Hit, _) => Sound::Hit,
            (Effect::Bolt, _) => Sound::Bolt,
            (Effect::Circle | Effect::Vanish | Effect::Petals, _) => Sound::Magic,
            (Effect::Stars, _) => Sound::Stars,
            (Effect::Thud, _) => Sound::Thud,
            (Effect::Crown, _) => Sound::Crown,
            (Effect::Confetti, _) => Sound::Confetti,
            (Effect::Stab | Effect::Cut(_), _) => Sound::Chop,
            (Effect::Gather | Effect::Rumble, _) => Sound::Rumble,
            (Effect::Strike(_), _) => Sound::Thunder,
            (Effect::Chill, _) => Sound::Freeze,
            (Effect::Frozen | Effect::Shatter, _) => Sound::Shatter,
            (Effect::Pit | Effect::Swallow, _) => Sound::Fire,
            (Effect::Grab, _) => Sound::Hit,
            (Effect::Ash, _) => Sound::Puff,
            (Effect::Dust | Effect::Spot | Effect::Puddle, _) => return None,
        })
    }

    /// Everybody stands still for a moment, which gives a hit its weight.
    fn stop(self) -> f32 {
        match self {
            Self::Hit => 0.09,
            Self::Stab | Self::Cut(_) | Self::Shatter | Self::Strike(2) => 0.07,
            _ => 0.0,
        }
    }

    /// How much the picture shakes.
    fn shake(self, hero: Role) -> f32 {
        match self {
            Self::Hit if hero == Role::Rook => 1.15,
            Self::Hit | Self::Pit | Self::Shatter => 1.0,
            Self::Strike(2) => 1.35,
            Self::Strike(_) | Self::Cut(_) | Self::Grab => 0.85,
            Self::Stab => 0.7,
            Self::Thud | Self::Rumble | Self::Swallow => 0.6,
            _ => 0.0,
        }
    }
}

pub fn act(
    mut commands: Commands,
    time: Res<Time>,
    wardrobe: Option<Res<Wardrobe>>,
    mut theatre: ResMut<Theatre>,
    mut view: ResMut<View>,
    sounds: Res<Sounds>,
    sparks: Option<ResMut<Sparks>>,
    mut actors: Query<(Entity, &mut Actor)>,
    mut bodies: Query<(&mut Transform, &mut Visibility)>,
    mut pieces: Query<&mut Piece>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    graphs: Query<&AnimationGraphHandle, With<Actor>>,
    places: Query<&GlobalTransform>,
) {
    let (Some(wardrobe), Some(mut sparks), true) = (wardrobe, sparks, theatre.scene.is_some()) else { return };
    let skip = std::mem::take(&mut theatre.skip);
    let Some(s) = theatre.scene.as_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let before = s.time;
    let held = s.hold > 0.0;
    if held {
        s.hold -= dt;
    } else {
        s.time += dt * s.pace();
    }
    s.film(&mut view);
    sparks.slow = 1.0 - s.pace();
    sparks.dry = smooth(s.plan.end - 0.6, s.plan.end - 0.3, s.time);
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
    let mut tip = s.cast[0].from + Vec3::Y;
    let mut marks = Marks::new();
    for (i, (part, act)) in s.cast.iter().zip(&acts).enumerate() {
        let Some((e, mut actor)) = actors.iter_mut().find(|(_, a)| a.kind == part.kind) else { continue };
        if let Ok((mut body, mut seen)) = bodies.get_mut(e) {
            let thin = 1.0 / act.stretch.sqrt();
            let size = costume(part.kind.1).build * vec3(thin, act.stretch, thin) * SIZE * act.size.max(0.001);
            *body = Transform { translation: act.at, rotation: act.turn, scale: size };
            seen.set_if_neq(if act.size > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if i == 0
            && let Some(hand) = actor.bones.get(HAND).and_then(|b| places.get(*b).ok())
        {
            tip = hand.transform_point(match part.kind.1 {
                Role::Queen => STAR,
                Role::King => Vec3::Y * 1.6,
                _ => STONE,
            });
        }
        if i == 1 && s.fate.is_some() {
            marks = actor.bones.iter().filter_map(|(n, b)| Some((*n, *places.get(*b).ok()?))).collect();
            let skin = s.skin();
            if actor.skin != skin {
                actor.skin = skin;
                for (e, all) in &actor.looks {
                    commands.entity(*e).insert(MeshMaterial3d(all[skin as usize].clone()));
                }
            }
        }
        if dt > 0.0 && !held {
            // The wind of running and falling lifts the cape.
            let speed = if actor.playing.is_empty() { Vec3::ZERO } else { (act.at - actor.was) / dt };
            let ahead = speed.dot(act.turn * Vec3::Z).max(0.0);
            let lift = (0.17 * ahead + 0.22 * (-speed.y).max(0.0)).min(1.15);
            let flutter = 0.07 * (t * 15.0).sin() * (0.35 + lift);
            actor.was = act.at;
            actor.wind += (lift + flutter - actor.wind) * (1.0 - (-9.0 * dt).exp());
            if let Some((mut cape, _)) = actor.cape.and_then(|c| bodies.get_mut(c).ok()) {
                cape.rotation = Quat::from_rotation_x(actor.wind);
            }
        }
        let Some((mut player, mut transitions)) = actor.player.and_then(|p| players.get_mut(p).ok()) else { continue };
        if actor.playing != act.clip
            && let Some(node) = actor.clips.get(act.clip).copied()
        {
            let blend = if actor.playing.is_empty() { Duration::ZERO } else { Duration::from_millis(90) };
            // Without it, nobody moves. Otherwise all the hidden characters would be animated all the time.
            if actor.playing.is_empty()
                && let (Some(p), Ok(graph)) = (actor.player, graphs.get(e))
            {
                commands.entity(p).insert(graph.clone());
            }
            let active = transitions.play(&mut player, node, blend);
            if REPEATED.contains(&act.clip) {
                active.repeat();
            }
            actor.playing = act.clip;
        }
        let speed = if s.hold > 0.0 { 0.04 } else { act.speed * s.pace() };
        for (_, clip) in player.playing_animations_mut() {
            clip.set_speed(speed);
        }
        if let Some((at, node)) = act.seek.zip(actor.clips.get(act.clip))
            && let Some(clip) = player.animation_mut(*node)
        {
            clip.set_speed(0.0).seek_to(at);
        }
    }
    s.stream(before, &mut sparks, tip, &acts, &marks);

    let effects = s.effects();
    while let Some(&(_, at, effect)) = effects.get(s.effects).filter(|e| t >= e.0) {
        s.effects += 1;
        if effect == Effect::Crown
            && let Some((_, a)) = actors.iter().find(|(_, a)| a.kind == s.cast[1].kind)
            && let Some(c) = a.crown
        {
            commands.entity(c).insert(Visibility::Hidden);
            let shape = wardrobe.worn[&s.cast[1].kind].iter().find(|w| w.2).map(|w| w.1.clone()).unwrap_or_default();
            let way = s.way().cross(Vec3::Y);
            let from = at + Vec3::Y * 1.2;
            let place = Transform::from_translation(from).with_scale(Vec3::splat(SIZE) * costume(Role::King).build);
            let look = MeshMaterial3d(wardrobe.painted[0].clone());
            commands.spawn((Falling { age: 0.0, from, way }, NoFrustumCulling, Mesh3d(shape), look, place));
        }
        let (shake, stop) = (effect.shake(s.cast[0].kind.1), effect.stop());
        if shake > 0.0 {
            view.shake = shake;
        }
        if stop > 0.0 {
            s.hold = if s.style >= Captures::Full { stop } else { stop * 0.5 };
        }
        match effect {
            Effect::Bolt => s.muzzle = tip,
            Effect::Cut(limb) => {
                s.breaks.push(Break::Cut(limb));
                let since = s.doom().map_or(0.0, |d| d.1);
                s.wounds.push((limb.bone(), since, if limb == Limb::Head { 1.0 } else { 0.7 }));
            }
            // The head stays whole and rolls away.
            Effect::Shatter => s.breaks.extend([Break::Cut(Limb::Head), Break::Ice]),
            Effect::Ash => s.breaks.push(Break::Ash),
            _ => {}
        }
        if let Some(sound) = effect.sound(s.cast[0].kind.1) {
            sounds.play(sound);
        }
        s.show(effect, at, &mut sparks);
    }
}

/// The edge of the weapon draws a line of light through the air. By now everybody is where this picture shows them.
fn follow(
    theatre: Res<Theatre>,
    actors: Query<&Actor>,
    places: Query<&GlobalTransform>,
    sparks: Option<ResMut<Sparks>>,
) {
    let (Some(s), Some(mut sparks)) = (theatre.scene.as_ref(), sparks) else { return };
    let kind = s.cast[0].kind;
    let Some(edge) = s.swinging() else { return };
    let Some(actor) = actors.iter().find(|a| a.kind == kind) else { return };
    let [inner, outer] = edge.map(|(bone, along)| {
        let bone = actor.bones.get(bone).and_then(|b| places.get(*b).ok())?;
        Some(bone.transform_point(Vec3::Y * along))
    });
    if let (Some(inner), Some(outer)) = (inner, outer) {
        sparks.cut(inner, outer, glow(kind.1));
    }
}

/// The light goes down for a long scene and comes back at its end.
fn mood(
    time: Res<Time>,
    theatre: Res<Theatre>,
    mut sun: Single<&mut DirectionalLight>,
    mut room: Option<Single<&mut EnvironmentMapLight>>,
    mut plain: ResMut<GlobalAmbientLight>,
    mut dark: Local<f32>,
    mut lit: Local<f32>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let (to, glare) = theatre.scene.as_ref().map_or((0.0, 0.0), |s| (s.dark(), s.glare()));
    if *dark == to && *lit == glare {
        return;
    }
    *lit = glare;
    redraw.write(RequestRedraw);
    let step = (to - *dark) * (1.0 - (-time.delta_secs().min(0.05) * 5.0).exp());
    *dark = if (to - *dark).abs() < 0.004 { to } else { *dark + step };
    sun.illuminance = SUN * (1.0 - *dark + glare);
    let left = 1.0 - 0.4 * *dark;
    match &mut room {
        Some(room) => room.intensity = SKY * left,
        None => plain.brightness = PLAIN * left,
    }
}

fn falling(
    mut commands: Commands,
    time: Res<Time>,
    theatre: Res<Theatre>,
    mut all: Query<(Entity, &mut Falling, &mut Transform)>,
) {
    for (e, mut f, mut t) in &mut all {
        // A crown must not lie on the board when the scene is over.
        if !theatre.playing() {
            commands.entity(e).despawn();
            continue;
        }
        let pace = theatre.scene.as_ref().map_or(1.0, Scene::pace);
        f.age += time.delta_secs().min(0.05) * pace;
        let (high, roll) = bounce(f.age);
        t.translation =
            vec3(f.from.x, 0.0, f.from.z) + f.way * (0.25 + 0.45 * roll) + Vec3::Y * (f.from.y * high + 0.02);
        t.rotation = Quat::from_axis_angle(f.way.cross(Vec3::Y), (roll * TAU).min(TAU));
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
            let clips = defeat(role)
                .clips
                .iter()
                .map(|c| c.1)
                .chain([attack(role).clip, "Sit_Floor_Down"])
                .chain(cinema::CLIPS);
            let bones = worn(role, Side::White).into_iter().map(|w| w.bone).chain(FOLLOWED);
            let clips = clips.chain(bones);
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
}
