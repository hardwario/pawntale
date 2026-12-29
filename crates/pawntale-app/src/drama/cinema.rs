// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cinema: longer and much more cruel scenes for adults.
//!
//! Nothing here is ever shown unless somebody has switched it on after reading a warning, and never in the child
//! profile (D-066). There are six fates. The attacker decides which one it is, and any victim can meet any of them.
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
    /// Three thrusts with a spear.
    Pierce,
    /// First an arm, then the legs. Whoever wears a gown loses the head instead of the legs.
    Sever,
    Behead,
    /// A storm gathers, and lightning strikes three times.
    Storm,
    /// Turned to ice and kicked to pieces.
    Freeze,
    /// The ground opens, and a hand comes out of the fire.
    Hell,
}

impl Fate {
    pub const ALL: [Self; 6] = [Self::Pierce, Self::Sever, Self::Behead, Self::Storm, Self::Freeze, Self::Hell];

    /// Every attacker knows two.
    fn known(attacker: Role) -> [Self; 2] {
        match attacker {
            Role::Pawn => [Self::Pierce, Self::Sever],
            Role::Knight => [Self::Sever, Self::Behead],
            Role::Bishop => [Self::Storm, Self::Hell],
            Role::Rook => [Self::Behead, Self::Sever],
            Role::Queen => [Self::Freeze, Self::Storm],
            Role::King => [Self::Hell, Self::Behead],
        }
    }

    /// The squares decide between the two, so that a replay looks the same every time.
    pub fn of(step: &Step, victim: Role) -> Self {
        let squares = usize::from(step.from) * 64 + usize::from(step.to);
        Self::known(step.role)[usize::from(dice(squares, victim as u32) > 0.5)]
    }

    pub fn story(self) -> Story {
        let story = |reach, hit, key, gone| Story { reach, hit, key, gone };
        match self {
            Self::Pierce => story(1.35, 0.4, 1.12, 2.65),
            Self::Sever => story(0.92, 0.35, 1.35, 2.85),
            Self::Behead => story(0.95, 0.85, 0.85, 2.65),
            Self::Storm => story(2.0, STRIKES[0], STRIKES[2], 2.75),
            Self::Freeze => story(1.7, 0.75, 1.65, 2.65),
            Self::Hell => story(1.45, 0.55, 1.65, 2.75),
        }
    }

    /// How far from the victim the attacker stands. Whoever wants to kick has to come closer first.
    pub fn away(self, h: f32) -> f32 {
        let reach = self.story().reach;
        if self == Self::Freeze { reach + (0.85 - reach) * smooth(0.85, 1.25, h) } else { reach }
    }
}

/// Moments of a fate, in seconds since the attacker has arrived.
pub struct Story {
    /// How far from the victim the attacker stops.
    pub reach: f32,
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
const RAISE: &str = "Raise";
const SHOOT: &str = "Shoot";
const KICK: &str = "Kick";
/// When [`SLICE`], [`SWEEP`] and [`KICK`] meet the victim, in seconds since they have begun.
const CUTS: f32 = 0.43;
const SWEEPS: f32 = 0.89;
const KICKS: f32 = 0.42;

/// All movements that somebody needs in the cinema, as attacker or as victim.
#[cfg(test)]
pub fn clips(role: Role) -> Vec<&'static str> {
    let own = Fate::known(role).into_iter().flat_map(|f| match f {
        Fate::Pierce => &[STAB][..],
        Fate::Sever => &[SLICE, SWEEP],
        Fate::Behead => &[RAISE, SLICE],
        Fate::Storm | Fate::Hell if role == Role::King => &[KICK],
        Fate::Storm | Fate::Hell => &[RAISE],
        Fate::Freeze => &[SHOOT, KICK],
    });
    own.copied().chain(["HitA", "HitB", "Fall", "Collapse", "Panic"]).collect()
}

/// What a body looks like right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Skin {
    #[default]
    Own,
    Ice,
    /// Burnt black, with a glow inside.
    Coal,
    /// Full of light, for the moment of a lightning.
    Light,
}

/// The four looks of one material. They only differ in numbers, so the graphics card has nothing new to learn. `pale` is
/// the brightest picture that fits, because ice is brighter than most clothes.
pub fn skins(
    materials: &mut Assets<StandardMaterial>,
    own: &Handle<StandardMaterial>,
    pale: Option<Handle<Image>>,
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
    let coal = made(&|m| {
        m.base_color = Color::linear_rgb(0.045, 0.04, 0.04);
        m.emissive = LinearRgba::rgb(0.009, 0.0016, 0.0003);
        m.metallic = 0.0;
    });
    let light = made(&|m| m.emissive = LinearRgba::rgb(0.3, 0.45, 0.85));
    [own.clone(), ice, coal, light]
}

/// What can be cut off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limb {
    Head,
    Arm,
    LeftLeg,
    RightLeg,
}

impl Limb {
    pub fn bone(self) -> &'static str {
        self.parts().0
    }

    /// The bone that carries it, the end of the name of its shape, and where the cut is, along the bone, and how wide.
    fn parts(self) -> (&'static str, &'static str, f32, f32) {
        match self {
            Self::Head => ("head", "_Head", -0.07, 0.065),
            Self::Arm => ("upperarm.r", "_ArmRight", 0.07, 0.075),
            Self::LeftLeg => ("upperleg.l", "_LegLeft", 0.05, 0.095),
            Self::RightLeg => ("upperleg.r", "_LegRight", 0.05, 0.095),
        }
    }
}

/// Something breaks off or apart. The bodies know best where everything is, so this happens after the acting.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Break {
    Cut(Limb),
    /// Everything that is left becomes splinters of ice, or ash.
    Ice,
    Ash,
}

/// Shapes that only the cinema needs.
pub struct Props {
    wound: Handle<Mesh>,
    /// The three parts of a finger, and what it is made of.
    finger: [Handle<Mesh>; 3],
    skin: Handle<StandardMaterial>,
}

const BLOOD: LinearRgba = LinearRgba::rgb(0.42, 0.006, 0.008);
const DARK_BLOOD: LinearRgba = LinearRgba::rgb(0.2, 0.002, 0.004);
const ICE: LinearRgba = LinearRgba::rgb(0.5, 0.85, 1.0);
const FROST: LinearRgba = LinearRgba::rgb(0.85, 0.97, 1.0);
const FIRE: [LinearRgba; 2] = [LinearRgba::rgb(1.0, 0.66, 0.16), LinearRgba::rgb(1.0, 0.16, 0.015)];
const SPARK: LinearRgba = LinearRgba::rgb(0.45, 0.66, 1.0);

impl Props {
    pub fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        own: &Handle<StandardMaterial>,
    ) -> Self {
        // A cut with a bone in the middle. It lies flat and is one wide.
        let mut wound = Builder::default();
        wound.finish = Stuff::Gem.place();
        wound.turn(Vec3::ZERO, &[vec2(0.0, -0.25), vec2(0.8, -0.2), vec2(1.0, 0.0), vec2(0.86, 0.14), vec2(0.3, 0.2)]);
        wound.paint(|p, _| if p.xz().length() > 0.9 { DARK_BLOOD } else { BLOOD });
        wound.turn(Vec3::ZERO, &[vec2(0.32, 0.1), vec2(0.32, 0.34), vec2(0.26, 0.4), vec2(0.0, 0.36)]);
        wound.paint(|_, _| LinearRgba::rgb(0.86, 0.8, 0.66));
        let mut part = |long: f32, thick: f32, thin: f32, nail: bool| {
            let mut b = Builder::default();
            b.finish = Stuff::Leather.place();
            // Bones under burnt skin: a thick knuckle, a thin middle, and the last part ends in a claw.
            let mut shape = arc(0.0, 0.0, thick, -90.0, 20.0);
            shape.extend((1..=9).map(|i| {
                let k = i as f32 / 9.0;
                let r = if nail {
                    let tip = smooth(0.3, 0.42, k);
                    let skin = thick * (0.92 - 0.16 * (k * PI * 2.2).sin());
                    skin + (0.62 * thick * (1.0 - k).powf(0.8) - skin) * tip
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
        Self { wound: meshes.add(wound.mesh()), finger, skin: materials.add(skin) }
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
        let strike = run + ((distance - story.reach).max(0.0) / speed).clamp(0.15, 0.75);
        let gone = strike + story.gone;
        let home = gone + 0.2;
        Self { enter, run, strike, hit: strike + story.hit, gone, home, end: home + 0.5, pace: 1.0, fall: 1.0 }
    }

    /// The beaten king loses the crown, and then the ground opens.
    pub fn last_act(from_top: f32) -> Self {
        let enter = 0.3 * from_top + 0.25;
        let hit = enter + 1.0;
        let gone = hit + Fate::Hell.story().gone;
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

/// Somebody in a gown would sink into the board without legs.
fn gown(role: Role) -> bool {
    matches!(role, Role::Bishop | Role::Queen)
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
        view.lift = if fate == Fate::Storm { 0.62 } else { 0.12 };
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

    pub(super) fn gloom(&self) -> f32 {
        match self.fate {
            Some(Fate::Storm) => 0.82,
            Some(Fate::Hell) => 0.74,
            Some(Fate::Freeze) => 0.6,
            _ => 0.5,
        }
    }

    pub(super) fn skin(&self) -> Skin {
        let Some((fate, h)) = self.doom() else { return Skin::Own };
        match fate {
            Fate::Storm if STRIKES.iter().any(|s| (0.0..0.11).contains(&(h - s))) => Skin::Light,
            Fate::Storm if h > STRIKES[2] => Skin::Coal,
            Fate::Hell if h > 1.35 => Skin::Coal,
            Fate::Freeze if h > fate.story().hit => Skin::Ice,
            _ => Skin::Own,
        }
    }

    /// What the attacker does after arriving. `usual` is what happens in the other scenes.
    pub(super) fn executioner(&self, usual: Act) -> Act {
        let (Some((fate, h)), false) = (self.doom(), self.finale) else { return usual };
        let (way, story) = (self.way(), fate.story());
        if h < 0.0 || self.time > self.plan.gone - 0.1 {
            return usual;
        }
        let (key, mut lean) = (story.key, 0.0);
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
        let (clip, seek) = match fate {
            Fate::Pierce => {
                // Back and forward again.
                let again = |from: f32, to: f32| 0.6 - 0.3 * ((h - from) / (to - from) * PI).sin();
                lean = 0.16 * smooth(key, key + 0.3, h) * (1.0 - smooth(1.65, 1.85, h));
                match h {
                    h if h < 0.45 => (STAB, Some(0.15 + h)),
                    h if h < 0.8 => (STAB, Some(again(0.45, 0.8))),
                    h if h < 1.16 => (STAB, Some(again(0.8, 1.16))),
                    h if h < 1.7 => (STAB, Some(0.62)),
                    h if h < 2.3 => (STAB, Some(0.62 + (h - 1.7) * 1.6)),
                    _ => after(2.35),
                }
            }
            Fate::Sever => match h {
                h if h < 0.6 => (SLICE, Some(h - story.hit + CUTS)),
                // A gown hides the legs, so the second one goes for the neck.
                h if gown(self.cast[1].kind.1) => match h - key + CUTS {
                    u if u < 0.0 => (SLICE, Some(h - story.hit + CUTS)),
                    u if u < 1.25 => (SLICE, Some(u)),
                    _ => after(2.25),
                },
                h if h < 2.2 => (SWEEP, Some(h - key + SWEEPS)),
                _ => after(2.25),
            },
            Fate::Behead => match h - key + CUTS {
                u if u < 0.0 => (RAISE, Some(h * 1.9)),
                u if u < 1.25 => (SLICE, Some(u)),
                _ => after(1.75),
            },
            Fate::Storm => raise(1.8),
            Fate::Hell => raise(1.85),
            Fate::Freeze => match h - key + KICKS {
                _ if h < 0.85 => (SHOOT, Some(h * 0.78)),
                u if u < 0.0 => ("Walk", None),
                u if u < 0.95 => (KICK, Some(u)),
                _ => after(2.25),
            },
        };
        let turn = Quat::from_axis_angle(way.cross(Vec3::Y), lean) * usual.turn;
        Act { turn, clip, seek, speed: 1.0, ..usual }
    }

    /// What the victim does from the moment the attacker has arrived.
    pub(super) fn doomed(&self, usual: Act) -> Act {
        let Some((fate, h)) = self.doom().filter(|d| d.1 >= 0.0) else { return Act { at: self.foe, ..usual } };
        let (way, role) = (self.way(), self.cast[1].kind.1);
        let story = fate.story();
        let (key, gone) = (story.key, story.gone);
        let shiver = |much: f32| vec3((h * 71.0).sin(), 0.0, (h * 83.0).sin()) * much;
        let facing = Quat::from_rotation_y((-way.x).atan2(-way.z));
        let there = usual.there.min(1.0 - smooth(gone - FADE, gone - 0.02, h));
        let mut act = Act { at: self.foe, turn: facing, there, clip: "Idle", seek: None, speed: 1.0, ..usual };
        (act.size, act.stretch) = (1.0, 1.0);
        // Leaning back is positive.
        let (mut lean, mut turn) = (0.0, 0.0);
        match fate {
            Fate::Pierce => {
                let hits = [story.hit, 0.77, key];
                let count = hits.iter().filter(|b| h >= **b).count();
                if let Some(last) = count.checked_sub(1).map(|i| hits[i]) {
                    (act.clip, act.seek) = ("HitA", Some((h - last).min(0.24)));
                    act.stretch = wobble(h - last, 0.03);
                }
                // The third time the spear stays in and lifts.
                let up = smooth(key, key + 0.3, h) * (1.0 - smooth(1.66, 1.8, h));
                let pushed: f32 = hits.iter().map(|b| smooth(*b, *b + 0.1, h)).sum();
                act.at += way * 0.05 * pushed + Vec3::Y * 0.2 * up + shiver(0.01 * up);
                lean = 0.16 * up;
                if h > 1.72 {
                    (act.clip, act.seek) = ("Fall", Some((h - 1.72).min(0.79)));
                }
            }
            Fate::Sever => {
                let first = story.hit;
                if h >= first {
                    (act.clip, act.seek) = ("HitB", Some((h - first).min(0.8)));
                    act.at += way * 0.08 * smooth(first, first + 0.2, h) + shiver(0.006);
                    act.stretch = wobble(h - first, 0.03);
                }
                if gown(role) {
                    self.headless(&mut act, &mut lean, h - key);
                } else if h >= key {
                    // Without legs there is only one way to go. For a moment nobody understands what has happened.
                    let u = h - key;
                    turn = 0.3 * (u * 6.0).sin() * smooth(0.35, 0.5, u) * (1.0 - smooth(0.7, 0.8, u));
                    lean = 1.45 * smooth(0.75, 1.05, u).powi(2);
                    // The hips fall to the board, and the body turns around them.
                    let hips = HIPS * build(role);
                    let up = way * lean.sin() + Vec3::Y * lean.cos();
                    act.at += (Vec3::Y * (hips * (1.0 - smooth(0.03, 0.33, u)) + 0.13 * lean.sin())) - up * hips;
                }
            }
            Fate::Behead => {
                act.at += shiver(0.01 * smooth(0.2, 0.6, h));
                self.headless(&mut act, &mut lean, h - key);
            }
            Fate::Storm => {
                // Looks up at the clouds.
                lean = 0.1 * smooth(0.2, 0.6, h);
                if h > STRIKES[0] {
                    let on = h < key + 0.25;
                    act.at += shiver(if on { 0.025 } else { 0.0 });
                    (act.clip, act.seek) = ("Panic", Some(0.42 + if on { 0.05 * (h * 55.0).sin() } else { 0.0 }));
                }
                if h > CRUMBLE {
                    act.size = 0.0;
                }
            }
            Fate::Freeze => {
                let cold = smooth(0.2, 0.6, h) * f32::from(h < story.hit);
                act.at += shiver(0.014 * cold);
                (act.clip, act.seek) = ("HitB", Some(0.3 * smooth(0.2, 0.7, h)));
                if h > key {
                    act.size = 0.0;
                }
            }
            Fate::Hell => {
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
        act
    }

    /// The body stands there for a while, sways and falls.
    fn headless(&self, act: &mut Act, lean: &mut f32, u: f32) {
        if u < 0.0 {
            return;
        }
        (act.clip, act.seek) = ("Idle", Some(0.2 + 0.3 * u));
        *lean = 0.07 * (u * 7.0).sin() * smooth(0.12, 0.4, u) * (1.0 - smooth(0.55, 0.75, u));
        if u > 0.6 {
            // The knees give way.
            (act.clip, act.seek) = ("Collapse", Some((u - 0.6) * 1.9));
        }
    }

    /// What happens after the attacker has arrived, with its times.
    pub(super) fn events(&self) -> Vec<(f32, Vec3, Effect)> {
        use Effect::*;
        let Some((fate, h)) = self.doom() else { return vec![] };
        let (way, story, role) = (self.way(), fate.story(), self.cast[1].kind.1);
        let start = self.time - h;
        let (foe, chest) = (self.foe, self.foe + Vec3::Y * CHEST);
        let (neck, hips) = (foe + Vec3::Y * NECK, foe + Vec3::Y * HIPS);
        let (key, gone) = (story.key, story.gone);
        let behind = foe + way * 0.55;
        let mut all = match fate {
            Fate::Pierce => vec![
                (0.24, foe, Swing),
                (story.hit, chest, Stab),
                (0.62, foe, Swing),
                (0.77, chest, Stab),
                (0.98, foe, Swing),
                (key, chest, Stab),
                (key + 0.25, foe, Puddle),
                (2.2, behind, Thud),
                (2.22, behind, Puddle),
            ],
            Fate::Sever => {
                let mut all = vec![
                    (0.12, foe, Swing),
                    (story.hit, chest, Cut(Limb::Arm)),
                    (0.55, foe, Puddle),
                    (key - 0.3, foe, Swing),
                ];
                if gown(role) {
                    all.extend([(key, neck, Cut(Limb::Head)), (key + 1.1, behind, Thud), (key + 1.12, behind, Puddle)]);
                } else {
                    all.extend([
                        (key, hips, Cut(Limb::LeftLeg)),
                        (key, hips, Cut(Limb::RightLeg)),
                        (key + 0.32, foe, Thud),
                        (key + 0.34, foe, Puddle),
                        (key + 1.05, foe + way * 0.3, Thud),
                    ]);
                }
                all
            }
            Fate::Behead => vec![
                (key - 0.25, foe, Swing),
                (key, neck, Cut(Limb::Head)),
                (key + 0.45, foe, Puddle),
                (key + 1.1, behind, Thud),
                (key + 1.12, behind, Puddle),
            ],
            Fate::Storm => vec![
                (0.0, foe, Gather),
                (STRIKES[0], foe, Strike(0)),
                (STRIKES[1], foe, Strike(1)),
                (STRIKES[2], foe, Strike(2)),
                (CRUMBLE, foe, Ash),
            ],
            Fate::Freeze => vec![
                (0.05, foe, Chill),
                (story.hit, chest, Frozen),
                (key - 0.2, foe, Swing),
                (key, chest - way * 0.1, Shatter),
            ],
            Fate::Hell => vec![(0.1, foe, Rumble), (story.hit, foe, Pit), (key, chest, Grab), (SHUT, foe, Swallow)],
        };
        // Splinters and ash lie there until the end, and nobody is left who could vanish.
        if !matches!(fate, Fate::Storm | Fate::Freeze | Fate::Hell) {
            all.push((gone - FADE, foe + way * 0.35, Cloud));
        }
        all.into_iter().map(|(t, at, e)| (start + t, at, e)).collect()
    }

    /// Whether a blade or a foot leaves a trail now, and how it looks.
    pub(super) fn blade(&self) -> Option<[(&'static str, f32); 2]> {
        let (fate, h) = self.doom().filter(|_| !self.finale)?;
        let hero = self.cast[0].kind.1;
        let cuts: &[(f32, f32)] = match fate {
            Fate::Pierce => &[(0.28, 0.42), (0.64, 0.8), (1.0, 1.16)],
            Fate::Sever if gown(self.cast[1].kind.1) => &[(0.2, 0.44), (1.2, 1.44)],
            Fate::Sever => &[(0.2, 0.44), (1.2, 1.5)],
            Fate::Behead => &[(0.7, 0.94)],
            Fate::Freeze => return (1.48..1.75).contains(&h).then_some([("lowerleg.r", 0.0), ("toes.r", 0.1)]),
            _ => &[],
        };
        let edge = if hero == Role::King { Some([(HAND, 0.3), (HAND, 1.16)]) } else { attack(hero).edge };
        edge.filter(|_| cuts.iter().any(|c| (c.0..c.1).contains(&h)))
    }
}

/// When whoever was hit by the lightning falls to ash.
const CRUMBLE: f32 = 2.1;
/// When the ground closes again.
const SHUT: f32 = 2.35;
/// Where the legs begin.
const HIPS: f32 = 0.69;

/// Blood that flies off, `towards` more than to the other sides.
fn spray(sparks: &mut Sparks, at: Vec3, towards: Vec3, count: usize, speed: f32, wide: f32) {
    let count = count * 5 / 2;
    for i in 0..count {
        let off = round(i, count, 0.1) * wide + Vec3::Y * wide * (dice(i, 70) - 0.3);
        let k = dice(i, 71);
        sparks.add(Bit {
            sprite: Sprite::Drop,
            at: at + off * 0.05,
            way: Way::Fly { speed: (towards * (0.35 + 0.8 * k) + off) * speed, drag: 0.5, fall: 8.0 },
            lay: Lay::Along(1.2 + 2.2 * dice(i, 72)),
            life: 3.0,
            size: (0.007 + 0.016 * dice(i, 73).powi(3), 0.007),
            colour: (BLOOD.mix(&DARK_BLOOD, k), DARK_BLOOD),
            fade: (0.0, 0.95),
            ..default()
        });
    }
}

/// A fine red mist.
fn mist(sparks: &mut Sparks, at: Vec3, towards: Vec3, count: usize) {
    for i in 0..count {
        let speed = (round(i, count, 0.2) * 0.8 + towards + Vec3::Y * 0.5 * dice(i, 74)) * 1.4;
        sparks.add(Bit {
            sprite: Sprite::Puff,
            at,
            way: Way::Fly { speed, drag: 4.0, fall: 0.6 },
            lay: Lay::Face(i as f32, 0.8),
            life: 0.45 + 0.3 * dice(i, 75),
            size: (0.08, 0.3),
            colour: (BLOOD.with_alpha(0.6), DARK_BLOOD.with_alpha(0.35)),
            fade: (0.0, 0.2),
            ..default()
        });
    }
}

fn puddle(sparks: &mut Sparks, at: Vec3, size: f32, turn: f32) {
    for (k, colour) in [(1.06, DARK_BLOOD), (1.0, BLOOD.mix(&DARK_BLOOD, 0.45))] {
        sparks.add(Bit {
            sprite: Sprite::Splat,
            at: at.with_y(0.016),
            lay: Lay::Flat(turn, 0.0),
            life: STAINED,
            size: (0.05, size * k),
            colour: (colour, colour),
            fade: (0.0, 0.95),
            ..default()
        });
    }
}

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
    pub(super) fn flow(&self, before: f32, sparks: &mut Sparks, tip: Vec3, acts: &[Act; 2], marks: &Marks) {
        let Some((fate, h)) = self.doom() else { return };
        let before = before - (self.time - h);
        let ticks = |from: f32, to: f32, gap: f32| -> Range<usize> {
            let n = |t: f32| ((t.min(to) - from) / gap).ceil().max(0.0) as usize;
            n(before)..n(h)
        };
        let (way, foe, story) = (self.way(), self.foe, fate.story());
        // The heart goes on for a while.
        for &(bone, since, much) in &self.wounds {
            let Some(at) = marks.get(bone) else { continue };
            let out = at.rotation() * Vec3::Y;
            for i in ticks(since, since + 1.4, 0.003) {
                let u = i as f32 * 0.003;
                let beat = (0.55 + 0.45 * (u * 11.0).sin()) * (1.0 - smooth(0.5, 1.4, u)) * much;
                if dice(i, 94) > 0.25 + beat {
                    continue;
                }
                let off = vec3(dice(i, 95) - 0.5, dice(i, 96) - 0.5, dice(i, 97) - 0.5);
                sparks.add(Bit {
                    sprite: Sprite::Drop,
                    at: at.translation() + out * 0.03 + off * 0.06,
                    way: Way::Fly { speed: out * (0.7 + 2.2 * beat) + off * 0.9, drag: 0.4, fall: 8.0 },
                    lay: Lay::Along(2.2),
                    life: 3.0,
                    size: (0.008 + 0.012 * dice(i, 98).powi(3), 0.008),
                    colour: (BLOOD.mix(&DARK_BLOOD, dice(i, 99)), DARK_BLOOD),
                    fade: (0.0, 0.95),
                    ..default()
                });
            }
        }
        let body = &acts[1];
        let light = glow(self.cast[0].kind.1);
        match fate {
            Fate::Pierce => {
                // It runs down the spear.
                for i in ticks(story.key + 0.05, 1.75, 0.02) {
                    spray(
                        sparks,
                        body.at + Vec3::Y * CHEST - way * 0.16,
                        -way * 0.15 - Vec3::Y * 0.2,
                        1 + i % 2,
                        1.0,
                        0.25,
                    );
                }
            }
            Fate::Sever | Fate::Behead => {}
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
                for i in ticks(STRIKES[2] + 0.1, CRUMBLE + 0.3, 0.04) {
                    let shade = LinearRgba::rgb(0.09, 0.09, 0.1);
                    sparks.add(Bit {
                        sprite: Sprite::Puff,
                        at: foe + round(i, 7, 0.1) * 0.16 + Vec3::Y * (0.3 + 1.0 * dice(i, 102)),
                        way: Way::Fly { speed: Vec3::Y * 0.9 + way * 0.15, drag: 0.6, fall: 0.0 },
                        lay: Lay::Face(i as f32, 0.7),
                        life: 0.9,
                        size: (0.09, 0.27),
                        colour: (shade.with_alpha(0.7), shade.with_alpha(0.4)),
                        fade: (0.1, 0.25),
                        ..default()
                    });
                }
            }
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
            Fate::Hell => {
                let open = smooth(story.hit, story.hit + 0.3, h) * (1.0 - smooth(SHUT - 0.05, SHUT + 0.22, h));
                for i in ticks(story.hit, SHUT + 0.1, 0.009) {
                    let out = round(i, 13, 0.25) * 0.62 * open;
                    flame(sparks, foe + out + Vec3::Y * 0.01, 0.1 + 0.2 * open * dice(i, 107), i);
                }
                // The victim burns, too.
                if h > 0.75 && body.size > 0.1 {
                    for i in ticks(0.75, SHUT - 0.05, 0.01) {
                        let on =
                            round(i, 9, 0.5) * 0.24 * body.size + Vec3::Y * (0.05 + 1.3 * dice(i, 108)) * body.size;
                        flame(sparks, body.at + on, 0.17, i + 7);
                    }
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

    /// Shows what only happens in the cinema.
    pub(super) fn gore(&self, effect: Effect, at: Vec3, sparks: &mut Sparks) {
        let (way, side) = (self.way(), self.side);
        let floor = at.with_y(0.0);
        let steel = [LinearRgba::WHITE, LinearRgba::rgb(1.0, 0.7, 0.5)];
        match effect {
            Effect::Stab => {
                sparks.burst(at - way * 0.2, 0.16, [LinearRgba::rgb(1.0, 0.85, 0.75), BLOOD]);
                // In at the front and out at the back.
                spray(sparks, at + way * 0.2, way + Vec3::Y * 0.35, 46, 2.6, 0.5);
                spray(sparks, at - way * 0.2, -way * 0.5 + Vec3::Y * 0.3, 18, 1.6, 0.5);
                mist(sparks, at + way * 0.15, way, 7);
            }
            Effect::Cut(limb) => {
                let out = match limb {
                    Limb::Head => Vec3::Y,
                    Limb::Arm => (Vec3::Y * 0.6 + way * 0.3 + side * 0.4).normalize(),
                    _ => way * 0.6 + Vec3::Y * 0.3,
                };
                sparks.burst(at, 0.3, steel);
                spray(sparks, at, out, if limb == Limb::Head { 90 } else { 56 }, 2.7, 0.75);
                mist(sparks, at, out * 0.6 + way * 0.4, 10);
            }
            Effect::Puddle => puddle(sparks, floor, 1.05, at.x + at.z),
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
                    fumes(sparks, floor, 14, 0.8, 0.13, 0.3, 0.12);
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
            Effect::Ash => {
                fumes(sparks, floor + Vec3::Y * 0.2, 16, 0.5, 0.16, 0.8, 0.06);
                sparks.motes(at + Vec3::Y * 0.4, 22, 0.8, 1.5, FIRE);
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

/// A part that has come off. It flies, bounces and comes to rest.
#[derive(Component)]
pub struct Loose {
    speed: Vec3,
    spin: Vec3,
    /// How far its middle stays above the board.
    thick: f32,
    /// Arms and legs end up lying flat. Heads roll.
    long: Option<Vec3>,
    /// Where it was cut. Frozen parts do not bleed.
    wound: Option<Vec3>,
    age: f32,
    landed: bool,
}

/// One finger of the hand from below: which one, and which part of it.
#[derive(Component)]
pub struct Finger(usize, usize);

/// A splinter of ice or a crumb of coal.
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
    mesh: Handle<Mesh>,
    body: Entity,
}

impl Rubble {
    pub fn new(commands: &mut Commands, meshes: &mut Assets<Mesh>, look: Handle<StandardMaterial>) -> Self {
        let mesh = meshes.add(splinters(&[], 1.0, true));
        let shape = (Mesh3d(mesh.clone()), MeshMaterial3d(look), NoFrustumCulling);
        let body = commands.spawn((shape, Transform::default(), Visibility::Hidden)).id();
        Self { all: vec![], mesh, body }
    }
}

/// Where the bones of the victim are.
pub type Marks = HashMap<&'static str, GlobalTransform>;

/// The shape of something as it is right now, around `centre`. A body bends with its bones, but what is cut off does not.
fn bake(mesh: &Mesh, own: &GlobalTransform, bones: Option<&[Mat4]>, centre: Vec3) -> Option<Mesh> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let at = |i: usize| -> Option<Mat4> {
        let Some(bones) = bones else { return Some(own.to_matrix()) };
        let VertexAttributeValues::Uint16x4(who) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)? else { return None };
        let VertexAttributeValues::Float32x4(much) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)? else { return None };
        let all = who[i].iter().zip(much[i]).filter(|w| w.1 > 0.0);
        Some(all.fold(Mat4::ZERO, |sum, (&b, w)| sum + bones.get(usize::from(b)).copied().unwrap_or_default() * w))
    };
    let (mut pos, mut nor) = (Vec::with_capacity(points.len()), Vec::with_capacity(points.len()));
    let grain = match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
        Some(VertexAttributeValues::Float32x4(all)) => Some(all),
        _ => None,
    };
    let mut along = vec![];
    for (i, (&p, &n)) in points.iter().zip(normals).enumerate() {
        let m = at(i)?;
        pos.push((m.transform_point3(p.into()) - centre).to_array());
        nor.push((Mat3::from_mat4(m).inverse().transpose() * Vec3::from(n)).normalize_or(Vec3::Y).to_array());
        if let Some(&[x, y, z, w]) = grain.and_then(|all| all.get(i)) {
            along.push(m.transform_vector3(vec3(x, y, z)).normalize_or(Vec3::X).extend(w).to_array());
        }
    }
    let mut made = mesh.clone();
    made.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
    made.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
    made.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    made.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    if !along.is_empty() {
        made.insert_attribute(Mesh::ATTRIBUTE_TANGENT, along);
    }
    Some(made)
}

/// Takes the victim apart.
pub fn break_up(
    mut commands: Commands,
    mut theatre: ResMut<Theatre>,
    wardrobe: Option<Res<Wardrobe>>,
    mut meshes: ResMut<Assets<Mesh>>,
    poses: Res<Assets<SkinnedMeshInverseBindposes>>,
    rubble: Option<ResMut<Rubble>>,
    mut actors: Query<(Entity, &mut Actor)>,
    children: Query<&Children>,
    tree: Query<(Option<&Name>, Option<&ChildOf>)>,
    shapes: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, Option<&SkinnedMesh>, &InheritedVisibility)>,
    places: Query<&GlobalTransform>,
) {
    let Some(s) = theatre.bypass_change_detection().scene.as_mut().filter(|s| !s.breaks.is_empty()) else { return };
    let (Some(wardrobe), Some(mut rubble)) = (wardrobe, rubble) else { return };
    let breaks = std::mem::take(&mut s.breaks);
    let Some((body, mut actor)) = actors.iter_mut().find(|(_, a)| a.kind == s.cast[1].kind) else { return };
    let (way, side) = (s.way(), s.side);
    for what in breaks {
        let limb = if let Break::Cut(limb) = what { Some(limb) } else { None };
        let mine = |e: Entity| {
            let Some(limb) = limb else { return true };
            let (bone, end, ..) = limb.parts();
            let mut at = e;
            while at != body {
                let Ok((name, parent)) = tree.get(at) else { return false };
                if name.is_some_and(|n| n.as_str() == bone || n.as_str().ends_with(end)) {
                    return true;
                }
                let Some(up) = parent else { return false };
                at = up.parent();
            }
            false
        };
        let bone = limb.and_then(|l| actor.bones.get(l.parts().0)).and_then(|b| places.get(*b).ok().copied());
        let origin = bone.map_or(s.foe, |b| b.translation());
        // Where everything is, seen from the bone.
        let (mut found, mut points) = (vec![], vec![]);
        for e in children.iter_descendants(body) {
            let Ok((mesh, look, skin, seen)) = shapes.get(e) else { continue };
            if !seen.get() || actor.lost.contains(&e) || !mine(e) {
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
            let Some(made) = places.get(e).ok().and_then(|at| bake(mesh, at, bones.as_deref(), origin)) else {
                continue;
            };
            if let Some(p) = made.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()) {
                // Only the body tells how thick something is. The stone of a staff does not count.
                points.extend(p.iter().map(|&p| (Vec3::from(p), skin.is_some())));
            }
            found.push((e, made, look.0.clone()));
        }
        for (e, ..) in &found {
            commands.entity(*e).insert(Visibility::Hidden);
            actor.lost.push(*e);
        }
        let Some(limb) = limb else {
            let ice = what == Break::Ice;
            rubble.fill(&points, origin, way, ice);
            let skin = if ice { Skin::Ice } else { Skin::Own };
            let look = MeshMaterial3d(wardrobe.painted[skin as usize].clone());
            commands.entity(rubble.body).insert((look, Visibility::Visible));
            continue;
        };
        let Some(bone) = bone else { continue };
        let flesh = points.iter().filter(|p| p.1).map(|p| p.0);
        let middle = flesh.clone().sum::<Vec3>() / flesh.clone().count().max(1) as f32;
        let (_, _, along, wide) = limb.parts();
        let out = bone.rotation() * Vec3::Y;
        let scale = bone.scale().x;
        let bleeds = s.fate != Some(Fate::Freeze);
        let head = limb == Limb::Head;
        let (speed, spin, thick) = match limb {
            Limb::Head if !bleeds => (way * 1.5 + side * 0.9 + Vec3::Y * 1.6, way * 6.0, 0.12),
            Limb::Head => (way * 0.75 + side * 0.75 + Vec3::Y * 2.6, side * -4.0 + way * 7.0, 0.12),
            Limb::Arm => (way * 0.5 + side * 0.8 + Vec3::Y * 2.2, way * 8.0 + side * 4.0, 0.06),
            Limb::LeftLeg => (side * 1.7 - way * 0.35 + Vec3::Y * 1.2, way * 6.0 + side * 3.0, 0.075),
            Limb::RightLeg => (side * 1.25 + way * 1.35 + Vec3::Y * 1.6, side * -7.0 + way * 4.0, 0.075),
        };
        let loose = Loose {
            speed,
            spin,
            thick,
            long: (!head).then(|| middle.normalize_or(Vec3::Y)),
            wound: bleeds.then_some(-middle),
            age: 0.0,
            landed: false,
        };
        let at = Transform::from_translation(origin + middle);
        let piece = commands.spawn((loose, at, Visibility::Visible)).id();
        for (_, mesh, look) in found {
            let at = Transform::from_translation(-middle);
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), at, NoFrustumCulling, ChildOf(piece)));
        }
        if bleeds {
            let look = MeshMaterial3d(wardrobe.painted[0].clone());
            let shape = (Mesh3d(wardrobe.props.wound.clone()), look, NoFrustumCulling);
            // One on what is left of the body, and one on what has come off.
            if let Some(b) = actor.bones.get(limb.parts().0).copied() {
                let at = Transform::from_xyz(0.0, along, 0.0).with_scale(vec3(wide, wide * 0.7, wide));
                let cap = commands.spawn((shape.clone(), at, ChildOf(b))).id();
                actor.caps.push(cap);
            }
            let at = Transform {
                translation: out * along * scale - middle,
                rotation: Quat::from_rotation_arc(Vec3::Y, -out),
                scale: vec3(wide, wide * 0.7, wide) * scale,
            };
            commands.spawn((shape, at, ChildOf(piece)));
        }
    }
}

impl Rubble {
    /// Breaks a shape into splinters. They begin where its surface was.
    fn fill(&mut self, points: &[(Vec3, bool)], origin: Vec3, way: Vec3, ice: bool) {
        const COUNT: usize = 2400;
        self.all.clear();
        for i in 0..COUNT.min(points.len() * 2) {
            let from = points[(dice(i, 120) * (points.len() - 1) as f32) as usize].0;
            let at = (origin + from * (0.55 + 0.45 * dice(i, 121))).max(vec3(f32::MIN, 0.01, f32::MIN));
            let out = round(i, COUNT, 0.1);
            let k = dice(i, 122);
            // A few are large and most are small.
            let size = 0.009 + 0.05 * dice(i, 123).powi(5);
            let thin = vec3(1.0, 0.5 + dice(i, 124), 0.35 + 0.5 * dice(i, 125)) * size;
            let (speed, size, ink) = if ice {
                // What was hit first flies fastest.
                let near = 1.0 - ((at.y - 0.95).abs() * 0.9).min(0.75);
                let speed = way * (0.4 + 4.4 * k * near) + out * 1.5 + Vec3::Y * (0.4 + 3.4 * dice(i, 126) * near);
                (speed, thin, ICE.mix(&LinearRgba::WHITE, 0.75 * dice(i, 127)))
            } else {
                let glows = dice(i, 127) > 0.94;
                let shade = 0.012 + 0.05 * k;
                let ink = if glows { LinearRgba::rgb(1.0, 0.24, 0.03) } else { LinearRgba::rgb(shade, shade, shade) };
                (out * 0.35 + Vec3::Y * 0.5 * k - Vec3::Y * 0.3, thin * 0.8, ink)
            };
            let axis = vec3(dice(i, 128) - 0.5, dice(i, 129) - 0.5, dice(i, 130) - 0.5).normalize_or(Vec3::X);
            self.all.push(Splinter { at, speed, axis, turn: k * TAU, size, ink: ink.to_f32_array() });
        }
    }
}

/// Every splinter is a crooked pyramid with flat sides, so that it catches the light.
fn splinters(all: &[Splinter], much: f32, ice: bool) -> Mesh {
    const CORNERS: [Vec3; 4] =
        [vec3(1.0, -0.4, -0.2), vec3(-0.6, -0.5, 0.9), vec3(-0.5, -0.3, -1.0), vec3(0.1, 1.2, 0.1)];
    const SIDES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];
    let count = all.len().max(1) * 12;
    let (mut pos, mut nor, mut ink) = (Vec::with_capacity(count), Vec::with_capacity(count), Vec::with_capacity(count));
    for s in all {
        let turn = Quat::from_axis_angle(s.axis, s.turn);
        let corner = CORNERS.map(|c| s.at + turn * (c * s.size * much));
        for [a, b, c] in SIDES.map(|side| side.map(|i| corner[i])) {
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
    let uv = vec![if ice { Stuff::Gem } else { Stuff::Stone }.place(); pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, ink)
        .with_inserted_indices(Indices::U32(idx))
}

/// Everything that has come off flies, bounces and lies there until the end of the scene.
pub fn tumble(
    mut commands: Commands,
    time: Res<Time>,
    theatre: Res<Theatre>,
    sparks: Option<ResMut<Sparks>>,
    rubble: Option<ResMut<Rubble>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut parts: Query<(Entity, &mut Loose, &mut Transform)>,
) {
    let (Some(mut sparks), Some(mut rubble)) = (sparks, rubble) else { return };
    let (sparks, rubble) = (sparks.bypass_change_detection(), rubble.bypass_change_detection());
    let Some(s) = theatre.scene.as_ref().filter(|s| s.fate.is_some()) else {
        // Nothing of it stays on the board, however the scene has ended.
        sparks.wipe();
        parts.iter().for_each(|p| commands.entity(p.0).despawn());
        if !rubble.all.is_empty() {
            rubble.all.clear();
            commands.entity(rubble.body).insert(Visibility::Hidden);
        }
        return;
    };
    let dt = time.delta_secs().min(0.05) * (1.0 - sparks.slow);
    let left = 1.0 - smooth(s.plan.end - 0.62, s.plan.end - 0.34, s.time);
    for (_, mut l, mut t) in &mut parts {
        l.age += dt;
        l.speed.y -= 8.0 * dt;
        t.translation += l.speed * dt;
        t.rotation = Quat::from_scaled_axis(l.spin * dt) * t.rotation;
        // It turns into light together with the body, and with it goes the wound, which cannot do that.
        t.scale = Vec3::splat(if s.time < s.plan.gone - 0.2 { 1.0 } else { 0.001 });
        if t.translation.y < l.thick {
            t.translation.y = l.thick;
            let down = -l.speed.y;
            if !l.landed && l.wound.is_some() {
                puddle(sparks, t.translation, 0.34, l.age * 9.0);
                spray(sparks, t.translation, Vec3::Y * 0.5, 22, 1.5, 0.8);
            }
            l.landed = true;
            let rolls = l.long.is_none();
            l.speed = vec3(l.speed.x, if down > 0.7 { down * 0.36 } else { 0.0 }, l.speed.z);
            let slows = (-dt * if rolls { 1.5 } else { 7.0 }).exp();
            l.speed *= vec3(slows, 1.0, slows);
            if rolls {
                // It rolls as far as it moves.
                l.spin = Vec3::Y.cross(l.speed) / l.thick;
            } else {
                l.spin *= (-dt * 9.0).exp();
            }
        }
        if let (true, Some(long)) = (l.landed, l.long) {
            let now = t.rotation * long;
            let flat = now.with_y(0.0).normalize_or(Vec3::X);
            let to = now.lerp(flat, 1.0 - (-dt * 14.0).exp()).normalize_or(flat);
            t.rotation = (Quat::from_rotation_arc(now, to) * t.rotation).normalize();
        }
        if let Some(wound) = l.wound.filter(|_| l.age < 1.1) {
            let at = t.transform_point(wound);
            let out = (t.rotation * wound).normalize_or(Vec3::Y);
            spray(sparks, at, out * 0.5 + l.speed * 0.25, 2, 1.1, 0.25);
        }
    }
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
    if let Err(why) = meshes.insert(&rubble.mesh, splinters(&rubble.all, left, s.fate == Some(Fate::Freeze))) {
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
    let hell =
        theatre.scene.as_ref().and_then(|s| s.doom().filter(|d| d.0 == Fate::Hell && d.1 > 0.95).map(|d| (s, d.1)));
    let (Some((s, h)), Some(wardrobe)) = (hell, wardrobe) else {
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
    let key = Fate::Hell.story().key;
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
            breaks: vec![],
            wounds: vec![],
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
            Scene { finale: true, plan: Plan::last_act(1.0), ..scene(Fate::Hell, Role::Queen, Role::King, 3.0, 1.0) };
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
                        assert!(moved < 0.12, "{fate:?}: {i} jumps {moved} at {} of {:?}", s.time, s.plan);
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
            let at = |h: f32| hand(n, h, Fate::Hell.story().key, 1.2, Vec3::Z, Vec3::X);
            assert!(at(0.95).iter().all(|p| p.0.y < 0.0), "it is hidden at first");
            assert!(at(SHUT).iter().all(|p| p.0.y < 0.0), "and at the end");
            let tip = |h: f32| at(h)[2].0 + at(h)[2].1 * Vec3::Y * FINGER[2];
            assert!(tip(1.72).xz().length() < tip(1.5).xz().length(), "finger {n} closes");
        }
    }

    #[test]
    fn splinters_start_at_the_surface_and_come_to_rest() {
        let points: Vec<_> = (0..3000).map(|i| (round(i, 3000, 0.9) * 0.3 + Vec3::Y * dice(i, 1), true)).collect();
        let mut r = Rubble { all: vec![], mesh: default(), body: Entity::PLACEHOLDER };
        for ice in [true, false] {
            r.fill(&points, Vec3::ZERO, Vec3::Z, ice);
            assert!(r.all.len() > 2000, "thousands of pieces");
            assert!(r.all.iter().all(|s| s.at.y >= 0.0 && s.at.xz().length() < 0.32 && s.size.min_element() > 0.0));
        }
        assert!(splinters(&r.all, 1.0, true).count_vertices() == r.all.len() * 12);
        assert!(splinters(&[], 1.0, true).count_vertices() == 3);
    }
}
