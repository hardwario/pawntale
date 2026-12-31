// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cinema: every capture is a little film.
//!
//! There is no blood in it and nobody is wounded (D-071): whoever is beaten flies away, turns to stone or ice, or becomes
//! light. There are seven fates. The attacker decides which one it is, and any victim can meet any of them.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{
        Indices, VertexAttributeValues,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    render::render_resource::PrimitiveTopology,
};

use super::*;
use crate::{
    costume::Stuff,
    effects::STAINED,
    pieces::{Builder, arc},
};

/// How somebody ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate {
    /// Hit so hard that only a star in the sky is left.
    Throw,
    /// The armour bursts, and there was nothing but light inside.
    Hollow,
    /// Turned to stone, and the second blow breaks the statue.
    Stone,
    /// A storm gathers, lightning strikes three times, and whoever was hit rises as light.
    Storm,
    /// Turned to ice and kicked to pieces.
    Freeze,
    /// Carried away by a whirlwind.
    Whirl,
    /// The ground opens, and a hand of stone and fire takes somebody down.
    Abyss,
}

impl Fate {
    pub const ALL: [Self; 7] =
        [Self::Throw, Self::Hollow, Self::Stone, Self::Storm, Self::Freeze, Self::Whirl, Self::Abyss];

    /// Every attacker knows two.
    fn known(attacker: Role) -> [Self; 2] {
        match attacker {
            Role::Pawn => [Self::Throw, Self::Hollow],
            Role::Knight => [Self::Hollow, Self::Stone],
            Role::Bishop => [Self::Storm, Self::Whirl],
            Role::Rook => [Self::Stone, Self::Throw],
            Role::Queen => [Self::Freeze, Self::Whirl],
            Role::King => [Self::Abyss, Self::Throw],
        }
    }

    /// The squares decide between the two, so that a replay looks the same every time.
    pub fn of(step: &Step, victim: Role) -> Self {
        let squares = usize::from(step.from) * 64 + usize::from(step.to);
        Self::known(step.role)[usize::from(dice(squares, victim as u32) > 0.5)]
    }

    pub fn story(self) -> Story {
        let story = |hit, key, gone| Story { hit, key, gone };
        match self {
            Self::Throw => story(0.95, 0.95, 2.75),
            Self::Hollow => story(0.4, 1.3, 2.85),
            Self::Stone => story(0.4, 1.6, 2.75),
            Self::Storm => story(STRIKES[0], STRIKES[2], 2.75),
            Self::Freeze => story(0.75, 1.65, 2.65),
            Self::Whirl => story(0.55, 1.75, 2.75),
            Self::Abyss => story(0.55, 1.65, 2.75),
        }
    }

    /// How far from the victim the attacker stops.
    pub fn reach(self, attacker: Role) -> f32 {
        match self {
            // A spear is longer than a sword.
            Self::Hollow if attacker == Role::Pawn => 1.35,
            Self::Throw if attacker == Role::Pawn => 1.15,
            Self::Throw | Self::Hollow | Self::Stone => 0.95,
            Self::Storm | Self::Whirl => 2.0,
            Self::Freeze => 1.7,
            Self::Abyss => 1.45,
        }
    }

    /// Where the attacker stands. Whoever wants to kick the ice has to come closer first.
    pub fn away(self, attacker: Role, h: f32) -> f32 {
        let reach = self.reach(attacker);
        if self == Self::Freeze { reach + (0.85 - reach) * smooth(0.85, 1.25, h) } else { reach }
    }
}

/// Moments of a fate, in seconds since the attacker has arrived.
pub struct Story {
    /// The first blow.
    pub hit: f32,
    /// The one that everybody remembers. Time almost stops here.
    pub key: f32,
    /// Nothing is left of the victim.
    pub gone: f32,
}

/// The times of the lightning. Not more than three flashes in a second, because more of them can hurt people.
const STRIKES: [f32; 3] = [0.8, 1.12, 1.6];
/// Slow motion: from when to when around the key moment, and how fast the time passes in it.
const SLOW: (f32, f32, f32) = (-0.04, 0.12, 0.3);

const STAB: &str = "Stab";
const SLICE: &str = "Slice";
/// A round and low one.
const SWEEP: &str = "Sweep";
const CRUSH: &str = "Crush";
const RAISE: &str = "Raise";
const SHOOT: &str = "Shoot";
const KICK: &str = "Kick";
/// When these four meet the victim, in seconds since they have begun.
const CUTS: f32 = 0.43;
const SWEEPS: f32 = 0.89;
const CRUSHES: f32 = 0.9;
const KICKS: f32 = 0.42;

/// All movements that somebody needs in the cinema, as attacker or as victim.
#[cfg(test)]
pub fn clips(role: Role) -> Vec<&'static str> {
    let own = Fate::known(role).into_iter().flat_map(|f| match (f, role) {
        (Fate::Throw, Role::King) => &[KICK][..],
        (Fate::Throw, _) => &[SWEEP],
        (Fate::Hollow, Role::Pawn) => &[STAB],
        (Fate::Stone, Role::Rook) => &[SLICE, CRUSH],
        (Fate::Hollow | Fate::Stone, _) => &[SLICE],
        (Fate::Storm | Fate::Whirl | Fate::Abyss, _) => &[RAISE],
        (Fate::Freeze, _) => &[SHOOT, KICK],
    });
    own.copied().chain(["HitA", "HitB", "Panic", "Float"]).collect()
}

/// What a body looks like right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Skin {
    #[default]
    Own,
    Ice,
    Stone,
    /// Nothing but light.
    Light,
}

/// The four looks of one material. They only differ in numbers and pictures, so the graphics card has nothing new to
/// learn. `pale` is the brightest picture that fits, because ice is brighter than most clothes. `rock` is a picture of
/// stone, and `light` the colour of whoever turns into it.
pub fn skins(
    materials: &mut Assets<StandardMaterial>,
    own: &Handle<StandardMaterial>,
    pale: Option<Handle<Image>>,
    rock: &Handle<Image>,
    light: LinearRgba,
) -> [Handle<StandardMaterial>; 4] {
    let mut made = |change: &dyn Fn(&mut StandardMaterial)| {
        let mut m = materials.get(own).cloned().unwrap_or_default();
        change(&mut m);
        materials.add(m)
    };
    let ice = made(&|m| {
        m.base_color = Color::linear_rgb(0.95, 1.5, 1.8);
        m.base_color_texture = pale.clone().or(m.base_color_texture.take());
        m.emissive = LinearRgba::rgb(0.05, 0.13, 0.19);
        (m.perceptual_roughness, m.metallic, m.reflectance) = (0.22, 0.0, 0.9);
    });
    let stone = made(&|m| {
        m.base_color = Color::WHITE;
        m.base_color_texture = Some(rock.clone());
        m.metallic_roughness_texture = None;
        m.emissive = LinearRgba::BLACK;
        (m.perceptual_roughness, m.metallic, m.reflectance) = (0.93, 0.0, 0.3);
    });
    let light = made(&|m| {
        // Folds and edges can still be seen in it.
        m.base_color = Color::linear_rgb(0.75, 0.9, 1.15);
        m.base_color_texture = pale.clone().or(m.base_color_texture.take());
        m.emissive = light * 0.1 + LinearRgba::rgb(0.13, 0.2, 0.32);
        (m.perceptual_roughness, m.metallic, m.reflectance) = (0.35, 0.0, 0.8);
    });
    [own.clone(), ice, stone, light]
}

/// Something breaks. The bodies know best where everything is, so this happens after the acting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Break {
    /// The whole body becomes splinters of ice, or lumps of stone.
    Ice,
    Stone,
    /// Only the armour flies off. In the colours of White or Black.
    Plates(Side),
}

/// Shapes that only the cinema needs.
pub struct Props {
    /// The three parts of a finger, and what it is made of.
    finger: [Handle<Mesh>; 3],
    skin: Handle<StandardMaterial>,
}

const ICE: LinearRgba = LinearRgba::rgb(0.5, 0.85, 1.0);
const FROST: LinearRgba = LinearRgba::rgb(0.85, 0.97, 1.0);
const FIRE: [LinearRgba; 2] = [LinearRgba::rgb(1.0, 0.66, 0.16), LinearRgba::rgb(1.0, 0.16, 0.015)];
const SPARK: LinearRgba = LinearRgba::rgb(0.45, 0.66, 1.0);
/// Sparks of steel on steel, and the star that is left of somebody.
const STEEL: [LinearRgba; 2] = [LinearRgba::rgb(1.0, 0.95, 0.8), LinearRgba::rgb(1.0, 0.6, 0.2)];
const STAR: [LinearRgba; 2] = [LinearRgba::rgb(1.0, 0.97, 0.8), LinearRgba::rgb(1.0, 0.78, 0.3)];
/// Dust of stone.
const DUST: LinearRgba = LinearRgba::rgb(0.42, 0.4, 0.37);

impl Props {
    pub fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        own: &Handle<StandardMaterial>,
    ) -> Self {
        let mut part = |long: f32, thick: f32, thin: f32, nail: bool| {
            let mut b = Builder::default();
            b.finish = Stuff::Leather.place();
            // Lava that has cooled down: a thick knuckle, a thin middle, and the last part ends in a point.
            let mut shape = arc(0.0, 0.0, thick, -90.0, 20.0);
            shape.extend((1..=9).map(|i| {
                let k = i as f32 / 9.0;
                let r = if nail {
                    let tip = smooth(0.3, 0.42, k);
                    let round = thick * (0.92 - 0.16 * (k * PI * 2.2).sin());
                    round + (0.62 * thick * (1.0 - k).powf(0.8) - round) * tip
                } else {
                    thick + (thin - thick) * k - 0.26 * thick * (k * PI).sin()
                };
                vec2(r, 0.05 + (long - 0.05) * k)
            }));
            b.turn(Vec3::ZERO, &shape);
            b.paint(|p, _| {
                // Like coal, with a glow in the cracks.
                let k = p.y / long;
                let crack = (p.y * 47.0 + 3.0 * (p.x * 60.0).sin() + 2.0 * (p.z * 53.0).sin()).sin();
                let coal = LinearRgba::rgb(0.035, 0.022, 0.02);
                let hot = LinearRgba::rgb(0.95, 0.13, 0.015);
                if nail && k > 0.38 {
                    LinearRgba::rgb(0.008, 0.007, 0.007)
                } else {
                    coal.mix(&hot, smooth(0.72, 1.0, crack))
                }
            });
            meshes.add(b.mesh())
        };
        let finger = [
            part(FINGER[0], 0.085, 0.078, false),
            part(FINGER[1], 0.082, 0.07, false),
            part(FINGER[2], 0.072, 0.0, true),
        ];
        let mut skin = materials.get(own).cloned().unwrap_or_default();
        skin.emissive = LinearRgba::rgb(0.012, 0.002, 0.0);
        Self { finger, skin: materials.add(skin) }
    }
}

/// How long the parts of a finger are.
const FINGER: [f32; 3] = [0.5, 0.42, 0.5];

impl Plan {
    /// A capture in the cinema. All of it has to be over before `pawntale_net::LONGEST_SCENE`.
    pub fn cinema(fate: Fate, hero: Role, distance: f32, from_top: f32) -> Self {
        let story = fate.story();
        let speed = if attack(hero).approach == Approach::March { 3.0 } else { 5.5 };
        let enter = 0.3 * from_top;
        let run = enter + 0.42;
        let strike = run + ((distance - fate.reach(hero)).max(0.0) / speed).clamp(0.15, 0.75);
        let gone = strike + story.gone;
        let home = gone + 0.2;
        Self { enter, run, strike, hit: strike + story.hit, gone, home, end: home + 0.5, pace: 1.0, fall: 1.0 }
    }

    /// The beaten king loses the crown, and then the ground opens.
    pub fn last_act(from_top: f32) -> Self {
        let enter = 0.3 * from_top + 0.25;
        let hit = enter + 1.0;
        let gone = hit + Fate::Abyss.story().gone;
        Self {
            enter,
            run: enter + 0.42,
            strike: hit - 0.35,
            hit,
            gone,
            home: gone,
            end: gone + 0.5,
            pace: 1.0,
            fall: 1.0,
        }
    }
}

/// How fast the time passes `since` seconds after the key moment.
fn pace(since: f32) -> f32 {
    let (from, to, slow) = SLOW;
    if since > from && since < to { slow } else { 1.0 }
}

impl Scene {
    /// The fate of the victim and how many seconds ago it began.
    pub(super) fn doom(&self) -> Option<(Fate, f32)> {
        let start = if self.finale { self.plan.hit } else { self.plan.strike };
        self.fate.map(|f| (f, self.time - start))
    }

    /// How fast the time passes now.
    pub(super) fn pace(&self) -> f32 {
        self.doom().map_or(1.0, |(fate, h)| pace(h - fate.story().key))
    }

    /// The camera walks slowly around the fight and comes a little closer for the key moment. The battlefield around it
    /// always stays in the picture.
    pub(super) fn film(&self, view: &mut View) {
        let Some((fate, h)) = self.doom() else { return };
        let since = h - fate.story().key;
        view.close = if since > -0.25 && since < 0.45 { 0.76 } else { 0.58 };
        view.lift = match fate {
            Fate::Storm => 0.62,
            // Everybody looks after whoever flies away.
            Fate::Throw | Fate::Whirl if since > 0.0 => 0.75,
            _ => 0.12,
        };
        view.focus_yaw = self.yaw + 0.1 * (self.time - 2.0);
    }

    /// The black bars above and below the picture, as in a cinema.
    pub(super) fn bars(&self) -> f32 {
        let (t, p) = (self.time, &self.plan);
        if self.fate.is_some() { smooth(0.1, 0.6, t) * (1.0 - smooth(p.end - 0.45, p.end - 0.05, t)) } else { 0.0 }
    }

    /// How much light a lightning throws over everything: 1 is as much as the sun.
    pub(super) fn glare(&self) -> f32 {
        let Some((Fate::Storm, h)) = self.doom() else { return 0.0 };
        let one = |(at, much): (f32, f32)| if h < at { 0.0 } else { much * (1.0 - (h - at) / 0.2).max(0.0) };
        STRIKES.into_iter().zip([0.5, 0.5, 1.1]).map(one).fold(0.0, f32::max)
    }

    /// How much darker it gets around the scene, like in a theatre: 0 is as bright as always.
    pub(super) fn gloom(&self) -> f32 {
        match self.fate {
            Some(Fate::Storm) => 0.82,
            Some(Fate::Abyss) => 0.74,
            // Light shines more in the dark.
            Some(Fate::Hollow) => 0.68,
            Some(Fate::Freeze | Fate::Whirl) => 0.6,
            Some(_) => 0.45,
            None => 0.0,
        }
    }

    pub(super) fn skin(&self) -> Skin {
        let Some((fate, h)) = self.doom() else { return Skin::Own };
        let story = fate.story();
        match fate {
            Fate::Storm if h > STRIKES[2] || STRIKES.iter().any(|s| (0.0..0.11).contains(&(h - s))) => Skin::Light,
            Fate::Hollow if h > story.key => Skin::Light,
            Fate::Freeze if h > story.hit => Skin::Ice,
            Fate::Stone if h > story.hit => Skin::Stone,
            _ => Skin::Own,
        }
    }

    /// What the attacker does after arriving. `usual` is what happens in the other scenes.
    pub(super) fn executioner(&self, usual: Act) -> Act {
        let (Some((fate, h)), false) = (self.doom(), self.finale) else { return usual };
        let story = fate.story();
        if h < 0.0 || self.time > self.plan.gone - 0.1 {
            return usual;
        }
        let (key, role) = (story.key, self.cast[0].kind.1);
        // A movement and a moment in it, or none to let it run.
        let idle = ("Idle", None);
        let after = |t: f32| if h > t { ("Victory", None) } else { idle };
        // The staff goes up, stays there until `until`, and comes down again.
        let raise = |until: f32| match h {
            h if h < 0.6 => (RAISE, Some(h * 1.72)),
            h if h < until => (RAISE, Some(1.035 + 0.05 * (h * 9.0).sin())),
            h if h < until + 0.6 => (RAISE, Some(1.035 + (h - until) * 1.5)),
            _ => after(until + 0.7),
        };
        // A blow that meets the victim at `at`.
        let blow = |clip, meets: f32, at: f32| (clip, Some((h - at + meets).max(0.0)));
        let (clip, seek) = match (fate, role) {
            (Fate::Throw, Role::King) if h < key - KICKS => idle,
            (Fate::Throw, Role::King) if h < key + 0.5 => blow(KICK, KICKS, key),
            (Fate::Throw, _) if role != Role::King && h < key + 0.85 => blow(SWEEP, SWEEPS, key),
            (Fate::Throw, _) => after(key + 1.15),
            (Fate::Hollow, Role::Pawn) => match h {
                h if h < 0.6 => (STAB, Some(0.15 + h)),
                // Back, and then forward again with all force.
                h if h < key => (STAB, Some(0.62 - 0.45 * smooth(0.6, 1.0, h) + 0.38 * smooth(key - 0.2, key, h))),
                h if h < key + 0.9 => (STAB, Some(0.55 + (h - key) * 1.1)),
                _ => after(key + 0.95),
            },
            (Fate::Stone, Role::Rook) => match h {
                h if h < key - CRUSHES => blow(SLICE, CUTS, story.hit),
                h if h < key + 0.9 => blow(CRUSH, CRUSHES, key),
                _ => after(key + 0.95),
            },
            (Fate::Hollow | Fate::Stone, _) => match h {
                h if h < (key - CUTS).min(story.hit + 0.8) => blow(SLICE, CUTS, story.hit),
                h if h < key - CUTS => idle,
                h if h < key + 0.8 => blow(SLICE, CUTS, key),
                _ => after(key + 0.95),
            },
            (Fate::Storm, _) => raise(1.8),
            (Fate::Whirl | Fate::Abyss, _) => raise(1.9),
            (Fate::Freeze, _) => match h - key + KICKS {
                _ if h < 0.85 => (SHOOT, Some(h * 0.78)),
                u if u < 0.0 => ("Walk", None),
                u if u < 0.95 => (KICK, Some(u)),
                _ => after(2.25),
            },
        };
        Act { clip, seek, speed: 1.0, ..usual }
    }

    /// What the victim does from the moment the attacker has arrived.
    pub(super) fn doomed(&self, usual: Act) -> Act {
        let Some((fate, h)) = self.doom().filter(|d| d.1 >= 0.0) else { return Act { at: self.foe, ..usual } };
        let way = self.way();
        let story = fate.story();
        let (key, gone) = (story.key, story.gone);
        let shiver = |much: f32| vec3((h * 71.0).sin(), 0.0, (h * 83.0).sin()) * much;
        let facing = Quat::from_rotation_y((-way.x).atan2(-way.z));
        let there = usual.there.min(1.0 - smooth(gone - FADE, gone - 0.02, h));
        let mut act = Act { at: self.foe, turn: facing, there, clip: "Idle", seek: None, speed: 1.0, ..usual };
        (act.size, act.stretch) = (1.0, 1.0);
        // Leaning back is positive. The body turns around its feet, or around its middle while it flies.
        let (mut lean, mut turn, mut flies) = (0.0, 0.0, false);
        let struck = |act: &mut Act, clip, at: f32, most: f32| {
            if h >= at {
                (act.clip, act.seek) = (clip, Some((h - at).min(most)));
                act.stretch = wobble(h - at, 0.03);
            }
        };
        match fate {
            Fate::Throw => {
                if h > 0.35 {
                    // Sees it coming.
                    (act.clip, act.seek) = ("Panic", Some(0.3 * smooth(0.35, 0.8, h)));
                    act.at += shiver(0.008);
                }
                if h >= key {
                    let u = h - key;
                    (act.clip, act.seek) = ("Panic", Some((0.3 + u * 1.9).rem_euclid(1.6)));
                    (act.at, act.size) = self.flight(u);
                    (lean, turn, flies) = (u * 8.5, u * 2.4, true);
                }
            }
            Fate::Hollow => {
                struck(&mut act, "HitA", story.hit, 0.24);
                let cracks = smooth(story.hit, key, h) * f32::from(h < key);
                act.at += way * 0.08 * smooth(story.hit, story.hit + 0.1, h) + shiver(0.012 * cracks);
                if h > key {
                    // What was inside stands there for a moment, and then it goes up.
                    let up = smooth(key + 0.3, gone, h);
                    (act.clip, act.seek) = ("Float", None);
                    act.at.y += 1.1 * up;
                    turn = 1.8 * up;
                    act.there = act.there.min(0.8 - 0.8 * smooth(key + 0.55, gone - 0.05, h));
                }
            }
            Fate::Stone => {
                act.at += shiver(0.008 * smooth(0.1, 0.35, h) * f32::from(h < story.hit));
                if h > 0.12 {
                    // Lifts the arms, and that is how the statue stands there. It trembles once when the first crack runs
                    // through it.
                    (act.clip, act.seek) = ("Panic", Some(0.42 * smooth(0.12, story.hit, h)));
                }
                act.at += shiver(0.006 * (1.0 - ((h - CREAK) / 0.2).abs()).max(0.0));
                if h > key {
                    act.size = 0.0;
                }
            }
            Fate::Storm => {
                // Looks up at the clouds.
                lean = 0.1 * smooth(0.2, 0.6, h);
                if h > STRIKES[0] {
                    let on = h < key + 0.25;
                    act.at += shiver(if on { 0.025 } else { 0.0 });
                    (act.clip, act.seek) = ("Panic", Some(0.42 + if on { 0.05 * (h * 55.0).sin() } else { 0.0 }));
                }
                let up = smooth(key + 0.2, gone, h);
                act.at.y += 1.3 * up;
                turn = 1.4 * up;
                act.there = act.there.min(1.0 - smooth(key + 0.3, gone - 0.1, h));
            }
            Fate::Freeze => {
                let cold = smooth(0.2, 0.6, h) * f32::from(h < story.hit);
                act.at += shiver(0.014 * cold);
                (act.clip, act.seek) = ("HitB", Some(0.3 * smooth(0.2, 0.7, h)));
                if h > key {
                    act.size = 0.0;
                }
            }
            Fate::Whirl => {
                if h > 0.15 {
                    act.at += shiver(0.008);
                }
                if h > story.hit {
                    let u = h - story.hit;
                    // Faster and faster, a little off the middle.
                    let round = Quat::from_rotation_y(3.2 * u * u + 2.0 * u);
                    let up = smooth(0.0, key - story.hit, u);
                    (act.clip, act.seek) = ("Panic", Some((u * 1.4).rem_euclid(1.6)));
                    act.at += Vec3::Y * (0.95 * up + 0.05 * (h * 6.0).sin() * up) + round * Vec3::X * 0.2 * up;
                    turn = 3.2 * u * u + 2.0 * u;
                    let off = ((h - key) / 0.85).clamp(0.0, 1.0);
                    act.at += (Vec3::Y * 2.6 - self.side * 1.1 + way * 0.5) * off * off;
                    act.size = (1.0 - 0.92 * smooth(0.2, 1.0, off)) * f32::from(off < 1.0);
                }
            }
            Fate::Abyss => {
                if h > 0.6 {
                    // It is hot.
                    (act.clip, act.seek) = ("Panic", Some((h * 1.6).rem_euclid(1.6)));
                    turn = 0.3 * (h * 8.0).sin();
                    act.at += shiver(0.012);
                }
                if h > key {
                    let down = smooth(key + 0.2, SHUT, h);
                    (act.clip, act.seek) = ("HitA", Some(0.2));
                    turn = 0.0;
                    act.at.y -= 2.1 * down * down;
                    act.size = (1.0 - 0.5 * down) * f32::from(h < SHUT);
                    act.stretch = wobble(h - key, 0.04);
                }
            }
        }
        act.turn = Quat::from_axis_angle(way.cross(Vec3::Y), -lean) * facing * Quat::from_rotation_y(turn);
        if flies {
            act.at -= act.turn * Vec3::Y * MIDDLE * act.size;
        }
        act
    }

    /// Where the middle of somebody is who was thrown away `u` seconds ago, and how large.
    fn flight(&self, u: f32) -> (Vec3, f32) {
        let k = (u / FLIES).clamp(0.0, 1.0);
        // It goes away from the camera, too, so that it gets smaller by itself.
        let to = self.way() * 1.8 - self.side * 6.6 + Vec3::Y * 0.75;
        let at = self.foe + Vec3::Y * MIDDLE + to * k + Vec3::Y * 0.6 * (k * PI).sin();
        (at, (1.0 - 0.8 * smooth(0.4, 1.0, k)) * f32::from(k < 1.0))
    }

    /// What happens after the attacker has arrived, with its times.
    pub(super) fn events(&self) -> Vec<(f32, Vec3, Effect)> {
        use Effect::*;
        let Some((fate, h)) = self.doom() else { return vec![] };
        let (way, story) = (self.way(), fate.story());
        let start = self.time - h;
        let (foe, chest) = (self.foe, self.foe + Vec3::Y * CHEST);
        let (hit, key, gone) = (story.hit, story.key, story.gone);
        let front = chest - way * 0.15;
        let all = match fate {
            Fate::Throw => vec![
                (key - 0.28, foe, Swing),
                (key - 0.24, foe, Voice(0, Call::Hup)),
                (key, front, Launch),
                (key + 0.06, chest, Voice(1, Call::Oh)),
                (key + FLIES, self.flight(FLIES).0, Star),
            ],
            Fate::Hollow => vec![
                (hit - 0.26, foe, Swing),
                (hit - 0.2, foe, Voice(0, Call::Hup)),
                (hit, front, Clang),
                (hit + 0.05, chest, Voice(1, Call::Oh)),
                (key - 0.28, foe, Swing),
                (key, front, Burst),
                (gone - 0.75, foe + Vec3::Y * 0.9, Cloud),
            ],
            Fate::Stone => vec![
                (hit - 0.26, foe, Swing),
                (hit - 0.2, foe, Voice(0, Call::Hup)),
                (hit - 0.06, chest, Voice(1, Call::Oh)),
                (hit, chest, Petrify),
                (CREAK, chest, Creak),
                (key - 0.28, foe, Swing),
                (key, front, Crumble),
            ],
            Fate::Storm => vec![
                (0.0, foe, Gather),
                (0.25, foe, Voice(0, Call::Hup)),
                (STRIKES[0], foe, Strike(0)),
                (STRIKES[0] + 0.05, chest, Voice(1, Call::Oh)),
                (STRIKES[1], foe, Strike(1)),
                (STRIKES[2], foe, Strike(2)),
                (key + 0.45, foe + Vec3::Y * 0.5, Cloud),
            ],
            Fate::Freeze => vec![
                (0.05, foe, Chill),
                (0.3, chest, Voice(1, Call::Oh)),
                (hit, chest, Frozen),
                (key - 0.25, foe, Voice(0, Call::Hup)),
                (key - 0.2, foe, Swing),
                (key, chest - way * 0.1, Shatter),
            ],
            Fate::Whirl => vec![
                (0.05, foe, Whirl),
                (0.2, foe, Voice(0, Call::Hup)),
                (hit + 0.15, chest, Voice(1, Call::Oh)),
                (key, foe, Gust),
            ],
            Fate::Abyss => vec![
                (0.1, foe, Rumble),
                (hit, foe, Pit),
                (hit + 0.2, chest, Voice(1, Call::Oh)),
                (key, chest, Grab),
                (SHUT, foe, Swallow),
            ],
        };
        all.into_iter().map(|(t, at, e)| (start + t, at, e)).collect()
    }

    /// Whether a blade or a foot leaves a trail now, and how it looks.
    pub(super) fn blade(&self) -> Option<[(&'static str, f32); 2]> {
        let (fate, h) = self.doom().filter(|_| !self.finale)?;
        let hero = self.cast[0].kind.1;
        let (hit, key) = (fate.story().hit, fate.story().key);
        let cuts: &[(f32, f32)] = match fate {
            Fate::Throw | Fate::Freeze if (key - 0.17..key + 0.1).contains(&h) => {
                let foot = [("lowerleg.r", 0.0), ("toes.r", 0.1)];
                let kicks = fate == Fate::Freeze || hero == Role::King;
                return Some(if kicks { foot } else { attack(hero).edge? });
            }
            Fate::Hollow | Fate::Stone => &[(hit - 0.15, hit + 0.08), (key - 0.15, key + 0.1)],
            _ => &[],
        };
        attack(hero).edge.filter(|_| cuts.iter().any(|c| (c.0..c.1).contains(&h)))
    }
}

/// How long somebody flies until only a star is left, and where the middle of a body is.
const FLIES: f32 = 1.15;
const MIDDLE: f32 = 0.72;
/// When the first crack runs through a statue.
const CREAK: f32 = 1.0;
/// When the ground closes again.
const SHUT: f32 = 2.35;

/// A lightning: every piece of it is bent aside a little more, and thin ones branch off.
fn lightning(sparks: &mut Sparks, from: Vec3, to: Vec3, seed: usize, wide: f32, life: f32) {
    const PARTS: usize = 11;
    let long = from.distance(to);
    let bend = |i: usize| {
        let k = i as f32 / PARTS as f32;
        let off = vec3(dice(i + seed * 31, 80) - 0.5, 0.0, dice(i + seed * 31, 81) - 0.5);
        from.lerp(to, k) + off * long * 0.24 * (k * PI).sin().max(0.12 * f32::from(i < PARTS))
    };
    let mut line = |a: Vec3, b: Vec3, wide: f32| {
        for (k, colour, solid) in [(5.0, SPARK.with_alpha(0.32), 0.1), (1.7, SPARK, 0.5), (0.8, LinearRgba::WHITE, 1.0)]
        {
            sparks.add(Bit {
                sprite: Sprite::Streak,
                at: (a + b) * 0.5,
                // A little longer, so that there are no gaps at the corners.
                lay: Lay::Line((b - a) * 0.62),
                life: life * (0.7 + 0.3 * k / 5.0),
                size: (wide * k, wide * k * 0.6),
                colour: (colour, colour),
                solid,
                fade: (0.0, 0.35),
                ..default()
            });
        }
    };
    for i in 0..PARTS {
        let (a, b) = (bend(i), bend(i + 1));
        line(a, b, wide);
        if i % 3 == 1 {
            let mut at = b;
            for j in 0..3 {
                let out = vec3(dice(i * 7 + j + seed, 82) - 0.5, -0.32, dice(i * 7 + j + seed, 83) - 0.5);
                let next = at + out * long * 0.22;
                line(at, next, wide * (0.5 - 0.12 * j as f32));
                at = next;
            }
        }
    }
}

/// Dark smoke. `shade` is how bright it is.
fn fumes(sparks: &mut Sparks, at: Vec3, count: usize, reach: f32, size: f32, high: f32, shade: f32) {
    for i in 0..count {
        let (out, k) = (round(i, count, 0.4), dice(i, 118));
        let colour = LinearRgba::rgb(shade, shade, shade * 1.1) * (0.7 + 0.6 * k);
        sparks.add(Bit {
            sprite: Sprite::Puff,
            at: at + out * 0.12 + Vec3::Y * 0.06,
            way: Way::Fly { speed: out * reach * 3.0 + Vec3::Y * high * (0.3 + 1.4 * k), drag: 3.0, fall: 0.0 },
            lay: Lay::Face(k * TAU, k - 0.5),
            life: 0.6 + 0.5 * dice(i, 119),
            size: (size * 0.6, size * (1.2 + 0.7 * k)),
            colour: (colour.with_alpha(0.8), colour.with_alpha(0.5)),
            fade: (0.06, 0.25),
            ..default()
        });
    }
}

/// One tongue of fire.
fn flame(sparks: &mut Sparks, at: Vec3, size: f32, i: usize) {
    let k = dice(i, 90);
    sparks.add(Bit {
        sprite: Sprite::Flame,
        at,
        way: Way::Fly {
            speed: vec3(dice(i, 91) - 0.5, 1.1 + 0.8 * k, dice(i, 92) - 0.5) * vec3(0.4, 0.7, 0.4),
            drag: 0.5,
            fall: 0.0,
        },
        lay: Lay::Up(1.7 + 0.5 * k),
        life: 0.36 + 0.3 * dice(i, 93),
        size: (size * (0.9 + 0.6 * k), size * 0.5),
        colour: (FIRE[0].with_alpha(0.75), FIRE[1].with_alpha(0.8)),
        solid: 0.12,
        fade: (0.12, 0.4),
        ..default()
    });
}

impl Scene {
    /// Everything that comes little by little, as in [`Scene::stream`].
    pub(super) fn flow(&self, before: f32, sparks: &mut Sparks, tip: Vec3, acts: &[Act; 2]) {
        let Some((fate, h)) = self.doom() else { return };
        let before = before - (self.time - h);
        let ticks = |from: f32, to: f32, gap: f32| -> Range<usize> {
            let n = |t: f32| ((t.min(to) - from) / gap).ceil().max(0.0) as usize;
            n(before)..n(h)
        };
        let (foe, story) = (self.foe, fate.story());
        let body = &acts[1];
        let light = glow(self.cast[0].kind.1);
        let own = glow(self.cast[1].kind.1);
        match fate {
            Fate::Throw => {
                // A tail of dust and little stars behind whoever flies.
                let from = story.key + 0.02;
                for i in ticks(from, story.key + FLIES, 0.011) {
                    let (at, size) = self.flight(from + i as f32 * 0.011 - story.key);
                    let off = vec3(dice(i, 95) - 0.5, dice(i, 96) - 0.5, dice(i, 97) - 0.5) * size;
                    let star = i % 3 == 0;
                    sparks.add(Bit {
                        sprite: if star { Sprite::Glint } else { Sprite::Puff },
                        at: at + off * 0.6,
                        way: Way::Fly { speed: off * 0.7, drag: 1.0, fall: if star { 0.5 } else { -0.1 } },
                        lay: Lay::Face(i as f32, 0.8),
                        life: 0.45 + 0.4 * dice(i, 98),
                        size: if star { (0.13 * size, 0.02) } else { (0.1 * size, 0.24 * size) },
                        colour: if star {
                            (STAR[0], STAR[1])
                        } else {
                            (LinearRgba::rgb(0.6, 0.6, 0.64).with_alpha(0.5), DUST.with_alpha(0.2))
                        },
                        solid: if star { 0.4 } else { 1.0 },
                        fade: (0.0, 0.3),
                        ..default()
                    });
                }
            }
            Fate::Hollow => {
                // Light comes out of more and more cracks, until the armour cannot hold it any more.
                for i in ticks(story.hit + 0.05, story.key, 0.016) {
                    let k = smooth(story.hit, story.key, h);
                    if dice(i, 94) > 0.25 + 0.75 * k {
                        continue;
                    }
                    let out = round(i, 7, 0.9);
                    sparks.add(Bit {
                        sprite: Sprite::Streak,
                        at: body.at + out * 0.3 + Vec3::Y * (0.25 + 1.15 * dice(i, 95)),
                        lay: Lay::Line((out + Vec3::Y * (dice(i, 96) - 0.4)) * (0.12 + 0.3 * k)),
                        life: 0.12,
                        size: (0.03 + 0.03 * k, 0.012),
                        colour: (own[0], own[1]),
                        solid: 0.2,
                        fade: (0.2, 0.4),
                        ..default()
                    });
                }
                for i in ticks(story.key, story.gone - 0.2, 0.014) {
                    sparks.add(Bit {
                        sprite: if i % 5 == 0 { Sprite::Glint } else { Sprite::Glow },
                        way: Way::Orbit {
                            centre: body.at.with_y((body.at.y - 0.1).max(0.03)),
                            radius: (0.42, 0.14),
                            phase: i as f32 * 2.4,
                            speed: 3.5,
                            rise: 2.0,
                        },
                        life: 0.8,
                        size: (if i % 5 == 0 { 0.1 } else { 0.05 }, 0.015),
                        colour: (own[0], own[1]),
                        solid: 0.35,
                        fade: (0.2, 0.55),
                        ..default()
                    });
                }
            }
            Fate::Stone => {
                // It trickles out of the cracks.
                for i in ticks(CREAK, story.key, 0.012) {
                    let out = round(i, 7, 0.8);
                    let shade = DUST * (0.7 + 0.7 * dice(i, 94));
                    let high = 0.2 + 1.2 * dice(i, 95);
                    sparks.add(Bit {
                        sprite: if i % 3 == 0 { Sprite::Puff } else { Sprite::Chip },
                        at: body.at + out * 0.24 + Vec3::Y * high,
                        way: Way::Fly { speed: out * 0.35, drag: 0.4, fall: 5.0 },
                        lay: Lay::Face(i as f32, 5.0),
                        life: 0.5 + 0.3 * high,
                        size: if i % 3 == 0 { (0.05, 0.13) } else { (0.01 + 0.012 * dice(i, 96), 0.012) },
                        colour: (shade.with_alpha(if i % 3 == 0 { 0.4 } else { 1.0 }), shade.with_alpha(0.3)),
                        fade: (0.0, 0.5),
                        ..default()
                    });
                }
            }
            Fate::Storm => {
                let sky = foe + Vec3::Y * CLOUDS;
                // It flickers inside the clouds before anything happens.
                for i in ticks(0.3, STRIKES[2], 0.3) {
                    let at = sky + round(i, 5, 0.4) * 0.8;
                    sparks.add(Bit {
                        at,
                        life: 0.16,
                        size: (0.7, 0.9),
                        colour: (SPARK.with_alpha(0.5), SPARK.with_alpha(0.3)),
                        solid: 0.0,
                        ..default()
                    });
                }
                for _ in ticks(0.0, STRIKES[2], 0.03) {
                    sparks.add(Bit {
                        at: tip,
                        life: 0.08,
                        size: (0.16, 0.24),
                        colour: (light[1].with_alpha(0.6), light[1].with_alpha(0.2)),
                        solid: 0.3,
                        ..default()
                    });
                }
                // Little ones run over the body.
                for i in ticks(STRIKES[0] + 0.05, STRIKES[2] + 0.35, 0.05) {
                    let a = body.at + round(i, 7, 0.8) * 0.34 + Vec3::Y * (0.1 + 1.3 * dice(i, 100));
                    let b = body.at + round(i + 3, 7, 0.8) * 0.34 + Vec3::Y * (0.1 + 1.3 * dice(i, 101));
                    lightning(sparks, a, b, i + 40, 0.012, 0.08);
                }
                // Whoever was hit has become light, and it goes up into the clouds.
                for i in ticks(STRIKES[2] + 0.1, story.gone, 0.008) {
                    sparks.add(Bit {
                        sprite: if i % 6 == 0 { Sprite::Glint } else { Sprite::Glow },
                        way: Way::Orbit {
                            centre: foe + Vec3::Y * (0.1 + 1.2 * dice(i, 102)),
                            radius: (0.34, 0.08),
                            phase: i as f32 * 2.4,
                            speed: 4.0,
                            rise: 1.7,
                        },
                        life: 0.6 + 0.4 * dice(i, 94),
                        size: (if i % 6 == 0 { 0.11 } else { 0.045 }, 0.012),
                        colour: (LinearRgba::rgb(0.85, 0.92, 1.0), SPARK),
                        solid: 0.35,
                        fade: (0.1, 0.5),
                        ..default()
                    });
                }
            }
            Fate::Whirl => self.whirl(&ticks, sparks, tip, light),
            Fate::Freeze => {
                let to = foe + Vec3::Y * 0.85;
                for i in ticks(0.12, story.hit, 0.005) {
                    let off = vec3(dice(i, 103) - 0.5, dice(i, 104) - 0.5, dice(i, 105) - 0.5);
                    sparks.add(Bit {
                        sprite: [Sprite::Flake, Sprite::Glow, Sprite::Puff][i % 3],
                        way: Way::Reach {
                            from: tip + off * 0.08,
                            to: to + off * vec3(0.6, 1.7, 0.6),
                            high: 0.1 * off.x,
                        },
                        lay: Lay::Face(i as f32, 5.0),
                        life: 0.3 + 0.1 * dice(i, 106),
                        size: (0.035, if i % 3 == 0 { 0.075 } else { 0.13 }),
                        colour: (FROST, ICE.with_alpha(if i % 3 == 2 { 0.25 } else { 0.9 })),
                        solid: 0.4,
                        fade: (0.0, 0.7),
                        ..default()
                    });
                }
                // Cold air flows down from the ice and over the board.
                for i in ticks(0.4, story.key, 0.05) {
                    let out = round(i, 9, 0.6);
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        at: foe + out * 0.2 + Vec3::Y * 0.1,
                        way: Way::Fly { speed: out * 0.75, drag: 1.2, fall: 0.0 },
                        lay: Lay::Face(i as f32, 0.6),
                        life: 0.8,
                        size: (0.1, 0.22),
                        colour: (FROST.with_alpha(0.3), ICE.with_alpha(0.15)),
                        fade: (0.2, 0.3),
                        ..default()
                    });
                }
            }
            Fate::Abyss => {
                let open = smooth(story.hit, story.hit + 0.3, h) * (1.0 - smooth(SHUT - 0.05, SHUT + 0.22, h));
                for i in ticks(story.hit, SHUT + 0.1, 0.009) {
                    // They burn along the edge as long as somebody is there.
                    let out = round(i, 13, if h < SHUT - 0.2 { 0.8 } else { 0.2 }) * 0.66 * open;
                    flame(sparks, foe + out + Vec3::Y * 0.01, 0.1 + 0.2 * open * dice(i, 107), i);
                }
                for i in ticks(story.hit, SHUT + 0.25, 0.022) {
                    sparks.add(Bit {
                        at: foe + round(i, 11, 0.1) * 0.6 + Vec3::Y * 0.05,
                        way: Way::Fly {
                            speed: vec3(dice(i, 109) - 0.5, 1.6 + dice(i, 110), dice(i, 111) - 0.5),
                            drag: 0.3,
                            fall: 0.0,
                        },
                        life: 0.9 + 0.5 * dice(i, 112),
                        size: (0.03, 0.012),
                        colour: (FIRE[0], FIRE[1]),
                        solid: 0.4,
                        fade: (0.0, 0.6),
                        ..default()
                    });
                }
                if open > 0.0 {
                    let flicker = 0.85 + 0.15 * (h * 23.0).sin() * (h * 37.0).cos();
                    sparks.flash(foe + Vec3::Y * 0.35, FIRE[1].mix(&FIRE[0], 0.35), 70_000.0 * open * flicker, 0.4);
                }
            }
        }
    }

    /// A pillar of wind that turns: narrow at the board and wide at the top.
    fn whirl(
        &self,
        ticks: &dyn Fn(f32, f32, f32) -> Range<usize>,
        sparks: &mut Sparks,
        tip: Vec3,
        light: [LinearRgba; 2],
    ) {
        let story = Fate::Whirl.story();
        let end = story.key + 0.55;
        for i in ticks(0.1, end, 0.0032) {
            let k = dice(i, 94);
            let (sprite, size, colour, solid) = match i % 5 {
                0 | 1 => {
                    let shade = 0.2 + 0.5 * dice(i, 95);
                    let grey = LinearRgba::rgb(shade, shade, shade * 1.1).mix(&light[1], 0.25);
                    (Sprite::Puff, (0.08, 0.27), (grey.with_alpha(0.5), grey.with_alpha(0.25)), 1.0)
                }
                2 | 3 => (Sprite::Streak, (0.014, 0.028), (light[0].with_alpha(0.7), light[1].with_alpha(0.4)), 0.3),
                _ => (Sprite::Glow, (0.05, 0.02), (light[0], light[1]), 0.5),
            };
            sparks.add(Bit {
                sprite,
                way: Way::Orbit {
                    centre: self.foe + Vec3::Y * 0.04,
                    radius: (0.16 + 0.16 * k, 0.6 + 0.6 * k),
                    phase: i as f32 * 2.4,
                    speed: 8.0 + 3.0 * k,
                    rise: 2.3 + 0.7 * dice(i, 96),
                },
                lay: if sprite == Sprite::Streak { Lay::Along(9.0) } else { Lay::Face(i as f32, 2.0) },
                life: 0.75 + 0.35 * dice(i, 97),
                size,
                colour,
                solid,
                fade: (0.12, 0.5),
                ..default()
            });
        }
        for _ in ticks(0.0, story.key, 0.03) {
            sparks.add(Bit {
                at: tip,
                life: 0.08,
                size: (0.16, 0.24),
                colour: (light[1].with_alpha(0.6), light[1].with_alpha(0.2)),
                solid: 0.3,
                ..default()
            });
        }
        // It draws the dust of the board towards itself.
        for i in ticks(0.15, story.key, 0.03) {
            let out = round(i, 11, 0.7) * 1.3;
            sparks.add(Bit {
                sprite: Sprite::Puff,
                way: Way::Reach { from: self.foe + out + Vec3::Y * 0.05, to: self.foe + out * 0.2, high: 0.12 },
                lay: Lay::Face(i as f32, 1.5),
                life: 0.45,
                size: (0.07, 0.13),
                colour: (DUST.with_alpha(0.05), DUST.with_alpha(0.4)),
                fade: (0.3, 0.7),
                ..default()
            });
        }
    }

    /// Shows what only happens in the cinema.
    pub(super) fn trick(&self, effect: Effect, at: Vec3, sparks: &mut Sparks) {
        let (way, side) = (self.way(), self.side);
        let floor = at.with_y(0.0);
        let own = glow(self.cast[1].kind.1);
        match effect {
            Effect::Launch => {
                sparks.burst(at, 0.6, STEEL);
                sparks.sparks(at, way * 0.9 + Vec3::Y * 0.6, 44, 3.2, STEEL);
                sparks.wave(floor, STEEL[1], 1.5, 0.45);
                sparks.smoke(floor, 16, 0.9, 0.2, 0.35);
                sparks.flash(at + Vec3::Y * 0.2, STEEL[1], 40_000.0, 0.3);
            }
            Effect::Star => {
                for (sprite, size, life) in
                    [(Sprite::Glint, 0.75, 0.75), (Sprite::Glint, 0.42, 0.6), (Sprite::Glow, 0.5, 0.35)]
                {
                    sparks.add(Bit {
                        sprite,
                        at,
                        lay: Lay::Face(if size < 0.45 { PI / 4.0 } else { 0.0 }, 0.6),
                        life,
                        size: (0.05, size),
                        colour: (STAR[0], STAR[1]),
                        solid: 0.2,
                        fade: (0.1, 0.35),
                        ..default()
                    });
                }
                sparks.motes(at, 16, 0.6, 0.3, STAR);
            }
            Effect::Clang => {
                sparks.burst(at, 0.4, STEEL);
                sparks.sparks(at, way * -0.4 + Vec3::Y * 0.4, 40, 2.8, STEEL);
                sparks.flash(at - way * 0.3, STEEL[1], 24_000.0, 0.25);
            }
            Effect::Burst => {
                sparks.burst(at, 0.75, own);
                sparks.sparks(at, way * 0.5, 50, 3.4, STEEL);
                sparks.wave(floor, own[1], 2.0, 0.6);
                sparks.smoke(floor, 12, 0.9, 0.16, 0.2);
                sparks.flash(at + Vec3::Y * 0.2, own[1], 70_000.0, 0.7);
            }
            Effect::Petrify => {
                // A cloud of dust, and when it is gone, there is a statue.
                for i in 0..34 {
                    let out = round(i, 34, 0.4);
                    let shade = DUST * (0.8 + 0.6 * dice(i, 114));
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        at: self.foe + out * 0.2 + Vec3::Y * 1.45 * dice(i, 115),
                        way: Way::Fly { speed: out * 1.3 + Vec3::Y * 0.2, drag: 3.2, fall: 0.2 },
                        lay: Lay::Face(i as f32, 0.7),
                        life: 0.55 + 0.4 * dice(i, 116),
                        size: (0.15, 0.32),
                        colour: (shade.with_alpha(0.75), shade.with_alpha(0.25)),
                        fade: (0.0, 0.2),
                        ..default()
                    });
                }
                sparks.burst(at, 0.35, STEEL);
                chips(sparks, at, way * 0.5, 16, DUST);
                sparks.wave(floor, DUST * 1.6, 1.3, 0.5);
            }
            Effect::Creak => chips(sparks, at + Vec3::Y * 0.2, Vec3::ZERO, 12, DUST),
            Effect::Crumble => {
                sparks.burst(at, 0.45, STEEL);
                chips(sparks, at, way * 1.2, 34, DUST);
                sparks.wave(floor, DUST * 1.6, 1.9, 0.5);
                for i in 0..30 {
                    let out = round(i, 30, 0.2);
                    let shade = DUST * (0.7 + 0.6 * dice(i, 114));
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        at: self.foe + out * 0.2 + Vec3::Y * 1.2 * dice(i, 115),
                        way: Way::Fly { speed: out * 2.4 + way * 0.6, drag: 2.8, fall: 0.5 },
                        lay: Lay::Face(i as f32, 0.6),
                        life: 0.8 + 0.5 * dice(i, 116),
                        size: (0.14, 0.4),
                        colour: (shade.with_alpha(0.6), shade.with_alpha(0.25)),
                        fade: (0.0, 0.2),
                        ..default()
                    });
                }
            }
            Effect::Whirl => sparks.wave(floor, glow(self.cast[0].kind.1)[1], 1.6, 0.7),
            Effect::Gust => {
                let light = glow(self.cast[0].kind.1);
                sparks.wave(floor, light[1], 2.0, 0.6);
                sparks.smoke(floor, 20, 1.3, 0.18, 0.3);
                sparks.motes(at + Vec3::Y, 30, 1.6, 2.2, light);
                sparks.flash(at + Vec3::Y * 1.2, light[1], 40_000.0, 0.5);
            }
            Effect::Gather => {
                for i in 0..60 {
                    let to = round(i, 60, 0.05) * 1.25 + Vec3::Y * (CLOUDS + 0.34 * dice(i, 113));
                    let shade = 0.02 + 0.075 * dice(i, 114).powi(2);
                    let colour = LinearRgba::rgb(shade, shade * 1.06, shade * 1.3);
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        way: Way::Orbit {
                            centre: floor.with_y(to.y),
                            radius: (0.6 + 2.6 * to.xz().length(), 0.06 + 0.9 * to.xz().length()),
                            phase: to.z.atan2(to.x),
                            speed: 0.55,
                            rise: 0.0,
                        },
                        lay: Lay::Face(i as f32, 0.25),
                        life: 2.45 + 0.4 * dice(i, 115),
                        size: (0.2, 0.36 + 0.14 * dice(i, 117)),
                        colour: (colour.with_alpha(0.95), colour.with_alpha(0.95)),
                        fade: (0.16, 0.72),
                        ..default()
                    });
                }
            }
            Effect::Strike(n) => {
                let last = n == 2;
                let from = floor + Vec3::Y * (CLOUDS + 0.1) + round(usize::from(n), 3, 0.6) * 0.5;
                lightning(sparks, from, floor + Vec3::Y * 1.4, usize::from(n), if last { 0.06 } else { 0.036 }, 0.3);
                if last {
                    lightning(sparks, from + side * 0.3, floor + way * 0.2, 7, 0.03, 0.26);
                    lightning(sparks, from - side * 0.3, floor - way * 0.25, 9, 0.03, 0.26);
                    sparks.wave(floor, SPARK, 1.9, 0.5);
                    // The board is burnt around the feet.
                    let soot = LinearRgba::rgb(0.012, 0.01, 0.012);
                    sparks.add(Bit {
                        sprite: Sprite::Pit,
                        at: floor.with_y(0.014),
                        lay: Lay::Flat(0.7, 0.0),
                        life: STAINED,
                        size: (0.45, 0.62),
                        colour: (soot.with_alpha(0.85), soot.with_alpha(0.85)),
                        fade: (0.0, 0.95),
                        ..default()
                    });
                }
                let at = floor + Vec3::Y * 1.1;
                sparks.sparks(at, Vec3::ZERO, if last { 40 } else { 18 }, 2.8, [LinearRgba::WHITE, SPARK]);
                sparks.add(Bit {
                    at,
                    life: 0.2,
                    size: (0.8, 1.2),
                    colour: (SPARK.with_alpha(0.7), SPARK.with_alpha(0.5)),
                    solid: 0.1,
                    ..default()
                });
                sparks.flash(at + Vec3::Y * 0.7, SPARK, if last { 130_000.0 } else { 60_000.0 }, 0.28);
            }
            Effect::Chill => {
                // Frost grows over the square.
                for (i, k) in [0.72, 0.5, 0.42].into_iter().enumerate() {
                    sparks.add(Bit {
                        sprite: [Sprite::Pit, Sprite::Flake, Sprite::Flake][i],
                        at: floor.with_y(0.014 + 0.002 * i as f32),
                        lay: Lay::Flat(0.52 * i as f32, 0.0),
                        life: 5.0,
                        size: (0.02, k * 1.15),
                        colour: (FROST.with_alpha(0.3), ICE.with_alpha(0.2)),
                        solid: 0.5,
                        fade: (0.1, 0.72),
                        ..default()
                    });
                }
            }
            Effect::Frozen => {
                sparks.burst(at, 0.42, [LinearRgba::WHITE, ICE]);
                sparks.motes(at, 24, 1.0, 0.9, [FROST, ICE]);
                sparks.wave(floor, ICE, 1.3, 0.5);
                sparks.flash(at + side * 0.6, ICE, 26_000.0, 0.5);
            }
            Effect::Shatter => {
                sparks.burst(at, 0.62, [LinearRgba::WHITE, ICE]);
                sparks.sparks(at, way * 0.8, 40, 3.4, [FROST, ICE]);
                sparks.wave(floor, FROST, 1.9, 0.5);
                for i in 0..16 {
                    let out = round(i, 16, 0.2);
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        at,
                        way: Way::Fly { speed: out * 2.6 + way * 1.6 + Vec3::Y * dice(i, 116), drag: 3.2, fall: 0.3 },
                        lay: Lay::Face(i as f32, 0.8),
                        life: 0.8,
                        size: (0.15, 0.42),
                        colour: (FROST.with_alpha(0.6), ICE.with_alpha(0.25)),
                        fade: (0.0, 0.2),
                        ..default()
                    });
                }
                sparks.flash(at + side * 0.5, ICE, 40_000.0, 0.45);
            }
            Effect::Rumble => {
                fumes(sparks, floor, 10, 0.7, 0.1, 0.3, 0.3);
            }
            Effect::Pit => {
                let black = LinearRgba::rgb(0.012, 0.004, 0.003);
                let life = 2.2;
                // Burnt stone, glowing edges, deep red, and the fire far below.
                for (i, (sprite, size, colour, solid)) in [
                    (Sprite::Pit, 1.12, black, 1.0),
                    (Sprite::Pit, 0.98, FIRE[1], 1.0),
                    (Sprite::Pit, 0.9, LinearRgba::rgb(0.2, 0.008, 0.002), 1.0),
                    (Sprite::Glow, 1.0, FIRE[1], 0.0),
                    (Sprite::Glow, 0.6, FIRE[0], 0.0),
                ]
                .into_iter()
                .enumerate()
                {
                    sparks.add(Bit {
                        sprite,
                        at: floor.with_y(0.014 + 0.0015 * i as f32),
                        lay: Lay::Flat(0.3, 0.0),
                        life,
                        size: (0.1, size),
                        colour: (colour, colour),
                        solid,
                        fade: (0.04, 0.88),
                        ..default()
                    });
                }
                fumes(sparks, floor, 16, 1.0, 0.16, 0.7, 0.05);
                sparks.wave(floor, FIRE[1], 1.7, 0.5);
                chips(sparks, floor + Vec3::Y * 0.05, Vec3::ZERO, 26, LinearRgba::rgb(0.1, 0.08, 0.08));
            }
            Effect::Grab => {
                sparks.sparks(at, Vec3::ZERO, 30, 2.6, FIRE);
                sparks.burst(at, 0.4, FIRE);
            }
            Effect::Swallow => {
                for i in 0..26 {
                    flame(sparks, floor + round(i, 26, 0.1) * 0.4, 0.34, i);
                }
                fumes(sparks, floor, 20, 0.6, 0.22, 1.7, 0.04);
                sparks.motes(floor, 26, 0.8, 2.4, FIRE);
            }
            _ => {}
        }
    }
}

/// How high the clouds hang.
const CLOUDS: f32 = 2.6;

/// One finger of the hand from below: which one, and which part of it.
#[derive(Component)]
pub struct Finger(usize, usize);

/// A splinter of ice, a lump of stone or a plate of armour.
struct Splinter {
    at: Vec3,
    speed: Vec3,
    axis: Vec3,
    turn: f32,
    size: Vec3,
    ink: [f32; 4],
}

/// Thousands of pieces, drawn as one shape.
#[derive(Resource)]
pub struct Rubble {
    all: Vec<Splinter>,
    what: Break,
    mesh: Handle<Mesh>,
    body: Entity,
}

impl Rubble {
    pub fn new(commands: &mut Commands, meshes: &mut Assets<Mesh>, look: Handle<StandardMaterial>) -> Self {
        let mesh = meshes.add(splinters(&[], 1.0, Break::Ice));
        let shape = (Mesh3d(mesh.clone()), MeshMaterial3d(look), NoFrustumCulling);
        let body = commands.spawn((shape, Transform::default(), Visibility::Hidden)).id();
        Self { all: vec![], what: Break::Ice, mesh, body }
    }
}

/// Where the points of a body are right now, seen from `centre`.
fn surface(mesh: &Mesh, own: &GlobalTransform, bones: Option<&[Mat4]>, centre: Vec3) -> Option<Vec<Vec3>> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let at = |i: usize| -> Option<Mat4> {
        let Some(bones) = bones else { return Some(own.to_matrix()) };
        let VertexAttributeValues::Uint16x4(who) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)? else { return None };
        let VertexAttributeValues::Float32x4(much) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)? else { return None };
        let all = who[i].iter().zip(much[i]).filter(|w| w.1 > 0.0);
        Some(all.fold(Mat4::ZERO, |sum, (&b, w)| sum + bones.get(usize::from(b)).copied().unwrap_or_default() * w))
    };
    points.iter().enumerate().map(|(i, &p)| Some(at(i)?.transform_point3(p.into()) - centre)).collect()
}

/// Breaks the victim, or only its armour.
pub fn break_up(
    mut commands: Commands,
    mut theatre: ResMut<Theatre>,
    wardrobe: Option<Res<Wardrobe>>,
    meshes: Res<Assets<Mesh>>,
    poses: Res<Assets<SkinnedMeshInverseBindposes>>,
    rubble: Option<ResMut<Rubble>>,
    mut actors: Query<(Entity, &mut Actor)>,
    children: Query<&Children>,
    shapes: Query<(&Mesh3d, Option<&SkinnedMesh>, &InheritedVisibility)>,
    places: Query<&GlobalTransform>,
) {
    let Some(s) = theatre.bypass_change_detection().scene.as_mut().filter(|s| s.breaks.is_some()) else { return };
    let (Some(wardrobe), Some(mut rubble)) = (wardrobe, rubble) else { return };
    let Some(what) = s.breaks.take() else { return };
    let Some((body, mut actor)) = actors.iter_mut().find(|(_, a)| a.kind == s.cast[1].kind) else { return };
    let mut points = vec![];
    for e in children.iter_descendants(body) {
        let Ok((mesh, skin, seen)) = shapes.get(e) else { continue };
        if !seen.get() || actor.lost.contains(&e) {
            continue;
        }
        let Some(mesh) = meshes.get(&mesh.0) else { continue };
        let bones = skin.and_then(|skin| {
            let rest = poses.get(&skin.inverse_bindposes)?;
            let one = |(b, rest): (&Entity, &Mat4)| Some(places.get(*b).ok()?.to_matrix() * *rest);
            skin.joints.iter().zip(rest.iter()).map(one).collect::<Option<Vec<_>>>()
        });
        if skin.is_some() && bones.is_none() {
            continue;
        }
        let Some(found) = places.get(e).ok().and_then(|at| surface(mesh, at, bones.as_deref(), s.foe)) else {
            continue;
        };
        points.extend(found);
        // Without the armour, there is still somebody.
        if !matches!(what, Break::Plates(_)) {
            commands.entity(e).insert(Visibility::Hidden);
            actor.lost.push(e);
        }
    }
    rubble.fill(&points, s.foe, s.way(), what);
    let skin = if what == Break::Ice { Skin::Ice } else { Skin::Own };
    let look = MeshMaterial3d(wardrobe.painted[skin as usize].clone());
    commands.entity(rubble.body).insert((look, Visibility::Visible));
}

impl Rubble {
    /// Breaks a shape into pieces. They begin where its surface was.
    fn fill(&mut self, points: &[Vec3], origin: Vec3, way: Vec3, what: Break) {
        self.all.clear();
        self.what = what;
        let count = match what {
            Break::Ice => 2400,
            Break::Stone => 1500,
            Break::Plates(_) => 420,
        };
        for i in 0..count.min(points.len() * 2) {
            let from = points[(dice(i, 120) * (points.len() - 1) as f32) as usize];
            let deep = if matches!(what, Break::Plates(_)) { 1.0 } else { 0.55 + 0.45 * dice(i, 121) };
            let at = (origin + from * vec3(deep, 1.0, deep)).max(vec3(f32::MIN, 0.01, f32::MIN));
            let out = round(i, count, 0.1);
            let (k, up) = (dice(i, 122), dice(i, 126));
            // What was hit first flies fastest.
            let near = 1.0 - ((at.y - 0.95).abs() * 0.9).min(0.75);
            let thin = vec3(1.0, 0.5 + dice(i, 124), 0.35 + 0.5 * dice(i, 125));
            let (speed, size, ink) = match what {
                Break::Ice => {
                    let speed = way * (0.4 + 4.4 * k * near) + out * 1.5 + Vec3::Y * (0.4 + 3.4 * up * near);
                    // A few are large and most are small.
                    let size = thin * (0.009 + 0.05 * dice(i, 123).powi(5));
                    (speed, size, ICE.mix(&LinearRgba::WHITE, 0.75 * dice(i, 127)))
                }
                Break::Stone => {
                    // Most of it just falls down.
                    let speed = way * (0.1 + 2.6 * k * k * near) + out * 0.8 + Vec3::Y * (1.5 * up * near - 0.2);
                    let size = thin.max(Vec3::splat(0.6)) * (0.013 + 0.075 * dice(i, 123).powi(4));
                    let shade = 0.2 + 0.24 * dice(i, 127);
                    (speed, size, LinearRgba::rgb(shade, shade * 0.97, shade * 0.92))
                }
                Break::Plates(side) => {
                    let speed = out * 2.5 + way * (0.3 + 1.6 * k) + Vec3::Y * (0.8 + 2.8 * up);
                    // Large plates, and many small ones between them.
                    let large = if i % 4 == 0 { 0.055 + 0.05 * dice(i, 123) } else { 0.018 + 0.02 * dice(i, 123) };
                    let gold = LinearRgba::rgb(0.95, 0.6, 0.2);
                    let steel = side.fold_wb(LinearRgba::rgb(0.72, 0.74, 0.8), LinearRgba::rgb(0.13, 0.14, 0.18));
                    let ink = if dice(i, 127) > 0.72 { gold } else { steel };
                    (speed, vec3(1.0, 0.9, 0.7 + 0.5 * dice(i, 125)) * large, ink)
                }
            };
            let axis = vec3(dice(i, 128) - 0.5, dice(i, 129) - 0.5, dice(i, 130) - 0.5).normalize_or(Vec3::X);
            self.all.push(Splinter { at, speed, axis, turn: k * TAU, size, ink: ink.to_f32_array() });
        }
    }
}

/// Splinters are crooked pyramids with flat sides, so that they catch the light. Plates are bent like a shield.
fn splinters(all: &[Splinter], much: f32, what: Break) -> Mesh {
    const CORNERS: [Vec3; 8] = [
        vec3(1.0, -0.4, -0.2),
        vec3(-0.6, -0.5, 0.9),
        vec3(-0.5, -0.3, -1.0),
        vec3(0.1, 1.2, 0.1),
        Vec3::ZERO,
        Vec3::ZERO,
        Vec3::ZERO,
        Vec3::ZERO,
    ];
    const SIDES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];
    const BENT: [Vec3; 8] = [
        vec3(-1.0, 0.0, -0.8),
        vec3(-1.0, 0.0, 0.8),
        vec3(-0.4, 0.34, -1.0),
        vec3(-0.4, 0.34, 1.0),
        vec3(0.4, 0.34, -1.0),
        vec3(0.4, 0.34, 1.0),
        vec3(1.0, 0.0, -0.8),
        vec3(1.0, 0.0, 0.8),
    ];
    const FACES: [[usize; 3]; 6] = [[0, 1, 2], [2, 1, 3], [2, 3, 4], [4, 3, 5], [4, 5, 6], [6, 5, 7]];
    let plates = matches!(what, Break::Plates(_));
    let (corners, sides) = if plates { (BENT, &FACES[..]) } else { (CORNERS, &SIDES[..]) };
    let count = all.len().max(1) * sides.len() * 3;
    let (mut pos, mut nor, mut ink) = (Vec::with_capacity(count), Vec::with_capacity(count), Vec::with_capacity(count));
    for s in all {
        let turn = Quat::from_axis_angle(s.axis, s.turn);
        let corner = corners.map(|c| s.at + turn * (c * s.size * much));
        for [a, b, c] in sides.iter().map(|side| side.map(|i| corner[i])) {
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y).to_array();
            pos.extend([a, b, c].map(|p| p.to_array()));
            nor.extend([n; 3]);
            ink.extend([s.ink; 3]);
        }
    }
    if pos.is_empty() {
        // A mesh must not be empty.
        (pos, nor, ink) = (vec![[0.0, -0.5, 0.0]; 3], vec![[0.0, 1.0, 0.0]; 3], vec![[0.0; 4]; 3]);
    }
    let idx = (0..pos.len() as u32).collect();
    let stuff = match what {
        Break::Ice => Stuff::Gem,
        Break::Stone => Stuff::Stone,
        Break::Plates(_) => Stuff::Steel,
    };
    let uv = vec![stuff.place(); pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, ink)
        .with_inserted_indices(Indices::U32(idx))
}

/// Whatever has broken off flies, bounces and lies there until the end of the scene.
pub fn tumble(
    mut commands: Commands,
    time: Res<Time>,
    theatre: Res<Theatre>,
    sparks: Option<ResMut<Sparks>>,
    rubble: Option<ResMut<Rubble>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Some(mut sparks), Some(mut rubble)) = (sparks, rubble) else { return };
    let (sparks, rubble) = (sparks.bypass_change_detection(), rubble.bypass_change_detection());
    let Some(s) = theatre.scene.as_ref().filter(|s| s.fate.is_some()) else {
        // Nothing of it stays on the board, however the scene has ended.
        sparks.wipe();
        if !rubble.all.is_empty() {
            rubble.all.clear();
            commands.entity(rubble.body).insert(Visibility::Hidden);
        }
        return;
    };
    let dt = time.delta_secs().min(0.05) * (1.0 - sparks.slow);
    let left = 1.0 - smooth(s.plan.end - 0.62, s.plan.end - 0.34, s.time);
    if rubble.all.is_empty() {
        return;
    }
    for s in &mut rubble.all {
        s.speed.y -= 8.5 * dt;
        s.at += s.speed * dt;
        let low = s.size.y * 0.5;
        if s.at.y < low && s.speed.y < 0.0 {
            s.at.y = low;
            s.speed *= vec3(0.55, -0.24, 0.55);
        }
        // Whatever lies on the board has stopped.
        let fast = s.speed.length();
        s.turn += dt * fast.min(3.0) * 6.0 * f32::from(fast > 0.25);
    }
    if let Err(why) = meshes.insert(&rubble.mesh, splinters(&rubble.all, left, rubble.what)) {
        warn_once!("splinters cannot be drawn: {why}");
    }
}

/// The hand comes out of the fire, closes around the victim and takes it down.
pub fn grasp(
    mut commands: Commands,
    theatre: Res<Theatre>,
    wardrobe: Option<Res<Wardrobe>>,
    mut fingers: Query<(Entity, &Finger, &mut Transform)>,
) {
    let abyss =
        theatre.scene.as_ref().and_then(|s| s.doom().filter(|d| d.0 == Fate::Abyss && d.1 > 0.95).map(|d| (s, d.1)));
    let (Some((s, h)), Some(wardrobe)) = (abyss, wardrobe) else {
        fingers.iter().for_each(|f| commands.entity(f.0).despawn());
        return;
    };
    if fingers.is_empty() {
        for (n, part) in (0..5).flat_map(|n| (0..3).map(move |p| (n, p))) {
            let look = (Mesh3d(wardrobe.props.finger[part].clone()), MeshMaterial3d(wardrobe.props.skin.clone()));
            commands.spawn((Finger(n, part), look, Transform::from_xyz(0.0, -9.0, 0.0), NoFrustumCulling));
        }
        return;
    }
    let key = Fate::Abyss.story().key;
    // It is as large as the victim needs it.
    let tall = if s.cast[1].kind.1 == Role::Pawn { 1.2 } else { 1.3 };
    let joints = |n: usize| hand(n, h, key, tall, s.way(), s.side);
    for (_, f, mut t) in &mut fingers {
        let (at, turn, size) = joints(f.0)[f.1];
        // What is under the board would hang out below its edge.
        let top = at.y.max((at + turn * Vec3::Y * FINGER[f.1] * size).y);
        let size = if top < -0.05 { 0.0 } else { size };
        *t = Transform { translation: s.foe + at, rotation: turn, scale: Vec3::splat(size) };
    }
}

/// Where the three parts of a finger are, `h` seconds after the beginning, seen from the middle of the hole.
fn hand(n: usize, h: f32, key: f32, tall: f32, way: Vec3, side: Vec3) -> [(Vec3, Quat, f32); 3] {
    // Four of them come up behind the victim, and the thumb is in front.
    let angle = [-1.05, -0.36, 0.34, 1.02, 2.75][n];
    let away = -side * f32::cos(angle) + way * f32::sin(angle);
    let late = 0.03 * n as f32;
    let up = smooth(1.0 + late, 1.42 + late, h);
    let shut = smooth(key - 0.12, key + 0.04, h);
    let down = smooth(key + 0.2, SHUT, h);
    let size = (1.0 - 0.45 * down) * [0.92, 1.05, 1.08, 0.96, 0.95][n] * tall;
    // While it waits, it moves a little.
    let play = 0.08 * (h * 7.0 + n as f32 * 1.7).sin() * (1.0 - shut);
    let axis = Vec3::Y.cross(-away).normalize_or(Vec3::X);
    let mut at = away * 0.52 * (1.0 - 0.45 * down) + Vec3::Y * (-1.6 * (1.0 - up) * tall - 2.0 * down * down - 0.12);
    let mut bend = -0.34 + 0.32 * shut + play;
    let mut all = [(Vec3::ZERO, Quat::IDENTITY, size); 3];
    for (i, part) in all.iter_mut().enumerate() {
        let turn = Quat::from_axis_angle(axis, bend);
        *part = (at, turn, size);
        at += turn * Vec3::Y * FINGER[i] * size;
        bend += [0.28 + 0.12 * shut, 0.3 + 0.35 * shut][i.min(1)] + play;
    }
    all
}

#[cfg(test)]
mod tests {
    use pawntale_core::shakmaty::{Move, Square};

    use super::*;

    const VICTIMS: [Role; 5] = [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen];

    fn scene(fate: Fate, hero: Role, victim: Role, distance: f32, from_top: f32) -> Scene {
        let from = Vec3::Z * distance;
        Scene {
            cast: [
                Part { body: Entity::PLACEHOLDER, kind: (Side::White, hero), from, to: Vec3::ZERO },
                Part { body: Entity::PLACEHOLDER, kind: (Side::Black, victim), from: Vec3::ZERO, to: Vec3::ZERO },
            ],
            finale: false,
            foe: Vec3::ZERO,
            plan: Plan::cinema(fate, hero, distance, from_top),
            style: Captures::Cinema,
            time: 0.0,
            effects: 0,
            hold: 0.0,
            muzzle: Vec3::ZERO,
            fate: Some(fate),
            side: Vec3::X,
            yaw: 0.0,
            breaks: None,
        }
    }

    fn all() -> impl Iterator<Item = (Fate, Role, Role)> {
        let who = ROLES.into_iter().flat_map(|h| VICTIMS.map(|v| (h, v)));
        who.flat_map(|(h, v)| Fate::known(h).map(|f| (f, h, v)))
    }

    /// How long a scene really takes, with its slow motion and all stops.
    fn length(s: &mut Scene) -> f32 {
        let (dt, mut real) = (1.0 / 120.0, 0.0);
        while s.time < s.plan.end {
            s.time += dt * s.pace();
            real += dt;
        }
        let stops = s.effects().iter().filter(|e| e.2.stop() > 0.0).count() as f32;
        real + stops * 0.09
    }

    #[test]
    fn no_scene_takes_longer_than_the_clocks_wait() {
        let longest = pawntale_net::LONGEST_SCENE.as_secs_f32();
        for (fate, hero, victim) in all() {
            for (distance, from_top) in [(1.0, 0.0), (9.9, 1.0)] {
                let mut s = scene(fate, hero, victim, distance, from_top);
                let p = s.plan;
                assert!([p.enter, p.run, p.strike, p.hit, p.gone, p.home, p.end].is_sorted(), "{p:?}");
                let real = length(&mut s);
                // Long enough to be a story, and short enough to go on with the game.
                assert!(real < longest - 1.5 && real > 4.0, "{fate:?} by {hero:?} over {distance}: {real} s");
            }
        }
        let mut last =
            Scene { finale: true, plan: Plan::last_act(1.0), ..scene(Fate::Abyss, Role::Queen, Role::King, 3.0, 1.0) };
        assert!(length(&mut last) < longest - 0.1);
    }

    #[test]
    fn everybody_moves_without_jumps_and_nobody_is_left() {
        for (fate, hero, victim) in all() {
            let mut s = scene(fate, hero, victim, 3.0, 0.0);
            let mut last: Option<[Act; 2]> = None;
            while s.time < s.plan.gone {
                let now = s.capture();
                for (i, act) in now.iter().enumerate() {
                    assert!(act.at.is_finite() && act.turn.is_normalized() && act.stretch > 0.5, "{fate:?} {victim:?}");
                    if let Some(old) = &last {
                        let moved = old[i].at.distance(act.at);
                        // Whoever flies away is fast.
                        let most = if fate == Fate::Throw && i == 1 { 0.2 } else { 0.12 };
                        assert!(moved < most, "{fate:?}: {i} jumps {moved} at {} of {:?}", s.time, s.plan);
                    }
                }
                last = Some(now);
                s.time += 1.0 / 120.0;
            }
            let [_, gone] = last.unwrap();
            assert!(gone.size.min(gone.there) < 0.05, "{fate:?} leaves {victim:?} behind");
        }
    }

    #[test]
    fn everybody_says_one_thing_at_most() {
        for (fate, hero, victim) in all() {
            let s = scene(fate, hero, victim, 3.0, 0.0);
            let said = s.effects().into_iter().filter_map(|e| match e.2 {
                Effect::Voice(who, call) => Some((who, call)),
                _ => None,
            });
            let said: Vec<_> = said.collect();
            assert!(said.iter().all(|s| matches!(s, (0, Call::Hup) | (1, Call::Oh))), "{fate:?}: {said:?}");
            assert!((0..2).all(|who| said.iter().filter(|s| s.0 == who).count() <= 1), "{fate:?}: {said:?}");
        }
    }

    #[test]
    fn lightning_flashes_at_most_three_times_a_second() {
        for (i, a) in STRIKES.iter().enumerate() {
            let near = STRIKES[i..].iter().filter(|b| **b - a < 1.0).count();
            assert!(near <= 3);
        }
    }

    #[test]
    fn a_step_always_has_the_same_fate_and_everybody_knows_two() {
        let mut seen = std::collections::HashSet::new();
        for (role, from, to) in ROLES.into_iter().flat_map(|r| (0..64).map(move |i| (r, i, (i + 9) % 64))) {
            let [from, to] = [from, to].map(Square::new);
            let mv = Move::Normal { role, from, to, capture: Some(Role::Rook), promotion: None };
            let captured = Some((Role::Rook, to));
            let (side, san, timing) = (Side::White, String::new(), default());
            let step = Step { mv, side, role, from, to, promotion: None, captured, san, timing };
            let fate = Fate::of(&step, Role::Rook);
            assert_eq!(fate, Fate::of(&step, Role::Rook));
            seen.insert((role, format!("{fate:?}")));
        }
        assert_eq!(seen.len(), 12);
        assert!(Fate::ALL.iter().all(|f| seen.iter().any(|s| s.1 == format!("{f:?}"))), "all of them happen");
    }

    #[test]
    fn the_hand_closes_around_the_victim_and_disappears() {
        for n in 0..5 {
            let at = |h: f32| hand(n, h, Fate::Abyss.story().key, 1.2, Vec3::Z, Vec3::X);
            assert!(at(0.95).iter().all(|p| p.0.y < 0.0), "it is hidden at first");
            assert!(at(SHUT).iter().all(|p| p.0.y < 0.0), "and at the end");
            let tip = |h: f32| at(h)[2].0 + at(h)[2].1 * Vec3::Y * FINGER[2];
            assert!(tip(1.72).xz().length() < tip(1.5).xz().length(), "finger {n} closes");
        }
    }

    #[test]
    fn pieces_start_at_the_surface_and_come_to_rest() {
        let points: Vec<_> = (0..3000).map(|i| round(i, 3000, 0.9) * 0.3 + Vec3::Y * dice(i, 1)).collect();
        let mut r = Rubble { all: vec![], what: Break::Ice, mesh: default(), body: Entity::PLACEHOLDER };
        for (what, least, corners) in
            [(Break::Ice, 2000, 12), (Break::Stone, 1200, 12), (Break::Plates(Side::White), 400, 18)]
        {
            r.fill(&points, Vec3::ZERO, Vec3::Z, what);
            assert!(r.all.len() > least, "{what:?} has only {} pieces", r.all.len());
            assert!(r.all.iter().all(|s| s.at.y >= 0.0 && s.at.xz().length() < 0.32 && s.size.min_element() > 0.0));
            assert_eq!(splinters(&r.all, 1.0, what).count_vertices(), r.all.len() * corners);
        }
        assert_eq!(splinters(&[], 1.0, Break::Ice).count_vertices(), 3);
    }
}
