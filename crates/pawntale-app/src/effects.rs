// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Smoke, sparks, light and everything else that flies through a scene.
//!
//! All of it is one mesh of small pictures that is made anew for every frame, so it costs one draw call however much
//! is in the air. Every picture has a colour of its own and can cover what is behind it, shine on top of it, or
//! anything in between. While nothing flies, nothing is made and nothing is drawn.
use std::f32::consts::{PI, TAU};

use bevy::{
    asset::{AssetEventSystems, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    image::{Image, ImageSampler},
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    window::RequestRedraw,
};
use pawntale_core::shakmaty::Role;

use crate::{
    camera::{BoardCamera, smooth},
    pieces,
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Sparks>()
        .add_systems(PostUpdate, weave.after(TransformSystems::Propagate).before(AssetEventSystems));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Sprite {
    /// A soft ball of light.
    Glow,
    Puff,
    Ring,
    /// A small light that is so bright that it has four rays.
    Glint,
    Streak,
    /// The magic circle of the queen, with all six pieces on it.
    Circle,
    /// The flash of a hit: many thin rays.
    Burst,
    /// A leaf of gold.
    Paper,
    Chip,
    /// Light from a lamp above.
    Beam,
    /// The way of a weapon through the air. The edge is at the top.
    Blade,
    Flame,
    /// A drop of blood in the air, and what it leaves on the board. Only the cinema has any (D-066).
    Drop,
    Splat,
    /// The ground has broken open.
    Pit,
    Flake,
}

const SPRITES: [Sprite; 16] = {
    use Sprite::*;
    [Glow, Puff, Ring, Glint, Streak, Circle, Burst, Paper, Chip, Beam, Blade, Flame, Drop, Splat, Pit, Flake]
};
/// The pictures are in a square of 5 x 5.
const GRID: usize = 5;
const CELL: usize = 128;

/// How something moves.
#[derive(Clone, Copy)]
pub enum Way {
    /// Flies off, gets slower in the air and falls.
    Fly { speed: Vec3, drag: f32, fall: f32 },
    /// Goes from one place to another, on a curve that is `high` in the middle.
    Reach { from: Vec3, to: Vec3, high: f32 },
    /// Circles around a line that goes up.
    Orbit { centre: Vec3, radius: (f32, f32), phase: f32, speed: f32, rise: f32 },
    /// Sinks like paper.
    Sink { from: Vec3, speed: Vec3 },
}

/// How something is turned.
#[derive(Clone, Copy)]
pub enum Lay {
    /// Towards the camera, turned by an angle and turning.
    Face(f32, f32),
    /// Stretched along its way, this many times.
    Along(f32),
    /// On the board, turned by an angle and turning.
    Flat(f32, f32),
    /// Turns over and over.
    Tumble(f32),
    /// Stands upright, this many times higher than wide.
    Up(f32),
    /// Stretched between two points: from its middle to one of the ends.
    Line(Vec3),
}

#[derive(Clone, Copy)]
pub struct Bit {
    pub sprite: Sprite,
    pub at: Vec3,
    pub way: Way,
    pub lay: Lay,
    pub life: f32,
    /// At the beginning and at the end.
    pub size: (f32, f32),
    pub colour: (LinearRgba, LinearRgba),
    /// 1 covers what is behind it, 0 only adds light.
    pub solid: f32,
    /// Until when it appears and from when on it disappears, as parts of its life.
    pub fade: (f32, f32),
    pub age: f32,
}

impl Default for Bit {
    fn default() -> Self {
        Self {
            sprite: Sprite::Glow,
            at: Vec3::ZERO,
            way: Way::Fly { speed: Vec3::ZERO, drag: 0.0, fall: 0.0 },
            lay: Lay::Face(0.0, 0.0),
            life: 0.5,
            size: (0.1, 0.0),
            colour: (LinearRgba::WHITE, LinearRgba::WHITE),
            solid: 1.0,
            fade: (0.0, 0.5),
            age: 0.0,
        }
    }
}

impl Bit {
    /// Lies on the board until the end of the scene.
    fn stain(&self) -> bool {
        matches!(self.sprite, Sprite::Drop | Sprite::Splat | Sprite::Pit)
    }

    fn step(&mut self, dt: f32) {
        self.age += dt;
        let k = (self.age / self.life).clamp(0.0, 1.0);
        let mut landed = false;
        match &mut self.way {
            Way::Fly { speed, drag, fall } => {
                *speed *= (-*drag * dt).exp();
                speed.y -= *fall * dt;
                self.at += *speed * dt;
                // Whatever falls lies still on the board.
                if *fall > 0.0 && self.at.y < 0.03 && speed.y < 0.0 {
                    landed = self.sprite == Sprite::Drop;
                    self.at.y = 0.03;
                    *speed = vec3(speed.x * 0.4, -speed.y * 0.3, speed.z * 0.4);
                }
            }
            Way::Reach { from, to, high } => {
                self.at = from.lerp(*to, k) + Vec3::Y * *high * (k * PI).sin();
            }
            Way::Orbit { centre, radius, phase, speed, rise } => {
                let a = Vec2::from_angle(*phase + *speed * self.age) * (radius.0 + (radius.1 - radius.0) * k);
                self.at = *centre + vec3(a.x, *rise * k, a.y);
            }
            Way::Sink { from, speed } => {
                // Air slows the paper down until it only sinks.
                let slow = (1.0 - (-2.6 * self.age).exp()) / 2.6;
                self.at = *from + *speed * slow - Vec3::Y * 0.42 * (self.age - slow);
                self.at.y = self.at.y.max(0.02);
            }
        }
        if landed {
            let turn = (self.at.x * 37.0 + self.at.z * 53.0).rem_euclid(TAU);
            // Small drops stay round.
            let large = self.size.0 > 0.017;
            *self = Self {
                sprite: if large { Sprite::Splat } else { Sprite::Drop },
                at: self.at.with_y(0.017),
                way: Way::Fly { speed: Vec3::ZERO, drag: 0.0, fall: 0.0 },
                lay: Lay::Flat(turn, 0.0),
                life: STAINED,
                size: (self.size.0 * 1.3, self.size.0 * if large { 3.6 } else { 1.8 }),
                fade: (0.0, 0.9),
                age: 0.0,
                ..*self
            };
        }
    }

    /// The colour now, ready for blending: the last number says how much of the background it covers.
    fn ink(&self) -> [f32; 4] {
        let k = (self.age / self.life).clamp(0.0, 1.0);
        let c = self.colour.0.mix(&self.colour.1, k);
        let seen = if self.fade.0 > 0.0 { smooth(0.0, self.fade.0, k) } else { 1.0 };
        let a = c.alpha * seen * (1.0 - smooth(self.fade.1, 1.0, k));
        [c.red * a, c.green * a, c.blue * a, a * self.solid]
    }
}

/// Longer than any scene, because blood does not dry in the middle of one.
pub const STAINED: f32 = 12.0;

/// The way of a weapon through the air.
struct Trail {
    /// Where the edge was: the inner end, the outer end, and how long ago.
    edge: Vec<(Vec3, Vec3, f32)>,
    colour: [LinearRgba; 2],
}

const TRAIL: f32 = 0.15;

/// Light that hits everything around for a moment.
#[derive(Clone, Copy)]
struct Flash {
    at: Vec3,
    colour: LinearRgba,
    power: f32,
    left: f32,
    life: f32,
}

#[derive(Resource, Default)]
pub struct Sparks {
    bits: Vec<Bit>,
    trail: Option<Trail>,
    flash: Option<Flash>,
    mesh: Handle<Mesh>,
    /// Pictures that still have to be drawn so that the graphics card knows how to do it.
    rehearsals: u8,
    /// How much slower than usual the time passes: 0 is as always, 1 stands still.
    pub slow: f32,
    /// How far the stains on the board are gone, from 0 to 1.
    pub dry: f32,
}

#[derive(Component)]
pub struct Sheet;
#[derive(Component)]
pub struct Lamp;

/// Even numbers that look like chance, so that a replay always looks the same.
pub fn dice(i: usize, k: u32) -> f32 {
    let x = (i as u32).wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B).wrapping_add(0x27D4_EB2F);
    let x = (x ^ x >> 15).wrapping_mul(0x2C1B_3C6D);
    let x = (x ^ x >> 12).wrapping_mul(0x297A_2D39);
    ((x ^ x >> 15) & 0xFFFF) as f32 / 65535.0
}

/// A direction along the board with a length between `low` and 1.
pub fn round(i: usize, of: usize, low: f32) -> Vec3 {
    let a = (i as f32 + 0.7 * dice(i, 1)) / of as f32 * TAU;
    vec3(a.cos(), 0.0, a.sin()) * (low + (1.0 - low) * dice(i, 2))
}

impl Sparks {
    pub fn load(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        let look = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(atlas())),
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Premultiplied,
            // In front of the light on the floor and of the symbols on the board.
            depth_bias: 60.0,
            ..default()
        });
        let mesh = meshes.add(woven(&[], None, &GlobalTransform::default(), 0.0));
        commands.spawn((
            Sheet,
            NoFrustumCulling,
            NotShadowCaster,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(look),
            Transform::default(),
            Visibility::Hidden,
        ));
        let lamp = PointLight { intensity: 0.0, range: 7.0, shadow_maps_enabled: false, ..default() };
        commands.spawn((Lamp, lamp, Transform::default(), Visibility::Hidden));
        Self { mesh, rehearsals: 3, ..default() }
    }

    pub fn add(&mut self, bit: Bit) {
        self.bits.push(bit);
    }

    /// Nothing that belongs to a scene stays on the board after it.
    pub fn wipe(&mut self) {
        (self.slow, self.dry) = (0.0, 0.0);
        self.bits.retain(|b| !b.stain());
    }

    /// A weapon cuts through the air. Its two ends are given for every picture.
    pub fn cut(&mut self, inner: Vec3, outer: Vec3, colour: [LinearRgba; 2]) {
        self.trail.get_or_insert(Trail { edge: vec![], colour }).edge.push((inner, outer, 0.0));
    }

    pub fn flash(&mut self, at: Vec3, colour: LinearRgba, power: f32, life: f32) {
        self.flash = Some(Flash { at, colour, power, left: life, life });
    }

    /// Soft smoke that rolls out along the board.
    pub fn smoke(&mut self, at: Vec3, count: usize, reach: f32, size: f32, high: f32) {
        for i in 0..count {
            let out = round(i, count, 0.45);
            let up = dice(i, 3);
            let shade = 0.42 + 0.22 * up;
            let colour = LinearRgba::rgb(shade, shade, shade * 1.06);
            self.add(Bit {
                sprite: Sprite::Puff,
                at: at + out * 0.12 + Vec3::Y * 0.08,
                way: Way::Fly { speed: out * reach * 3.4 + Vec3::Y * high * (0.3 + 1.5 * up), drag: 3.4, fall: 0.0 },
                lay: Lay::Face(up * TAU, 0.7 * (dice(i, 4) - 0.5)),
                life: 0.7 + 0.5 * dice(i, 5),
                size: (size * 0.7, size * (1.6 + 0.8 * up)),
                colour: (colour.with_alpha(0.5), colour.with_alpha(0.3)),
                fade: (0.08, 0.15),
                ..default()
            });
        }
    }

    /// A ring of light that runs along the board.
    pub fn wave(&mut self, at: Vec3, colour: LinearRgba, size: f32, life: f32) {
        self.add(Bit {
            sprite: Sprite::Ring,
            at: at.with_y(0.02),
            lay: Lay::Flat(0.0, 0.0),
            life,
            size: (size * 0.2, size),
            colour: (colour, colour),
            solid: 0.55,
            fade: (0.0, 0.2),
            ..default()
        });
    }

    /// Glowing sparks that fly off, `towards` more than to the other sides, and fall.
    pub fn sparks(&mut self, at: Vec3, towards: Vec3, count: usize, speed: f32, colour: [LinearRgba; 2]) {
        for i in 0..count {
            let up = 0.2 + 1.1 * dice(i, 6);
            let speed = (round(i, count, 0.3) + Vec3::Y * up + towards) * speed * (0.55 + 0.6 * dice(i, 7));
            self.add(Bit {
                sprite: Sprite::Streak,
                at,
                way: Way::Fly { speed, drag: 1.8, fall: 5.5 },
                lay: Lay::Along(7.0),
                life: 0.32 + 0.45 * dice(i, 8),
                size: (0.016 + 0.012 * dice(i, 11), 0.006),
                colour: (colour[0], colour[1]),
                solid: 0.8,
                fade: (0.0, 0.6),
                ..default()
            });
        }
    }

    /// Small lights that rise and go out.
    pub fn motes(&mut self, at: Vec3, count: usize, reach: f32, high: f32, colour: [LinearRgba; 2]) {
        for i in 0..count {
            let out = round(i, count, 0.2);
            let k = dice(i, 9);
            self.add(Bit {
                sprite: if i % 4 == 0 { Sprite::Glint } else { Sprite::Glow },
                at: at + out * reach * 0.3,
                way: Way::Fly { speed: out * reach * 1.6 + Vec3::Y * high * (0.5 + k), drag: 2.0, fall: -0.4 },
                life: 0.5 + 0.6 * dice(i, 10),
                size: (if i % 4 == 0 { 0.09 } else { 0.03 + 0.03 * k }, 0.0),
                colour: (colour[usize::from(i % 2 == 0)], colour[1]),
                solid: 0.4,
                fade: (0.1, 0.5),
                ..default()
            });
        }
    }

    /// Glowing dust that comes off a body and is carried up. `half` is half of the room that the body takes, and it stands
    /// at `at`.
    pub fn embers(&mut self, at: Vec3, half: Vec3, count: usize, colour: [LinearRgba; 2]) {
        for i in 0..count {
            let on = round(i, count, 0.5) * half.with_y(0.0) + Vec3::Y * half.y * 2.0 * dice(i, 12);
            let k = dice(i, 13);
            self.add(Bit {
                sprite: if i % 9 == 0 { Sprite::Glint } else { Sprite::Glow },
                at: at + on,
                way: Way::Fly {
                    speed: vec3(dice(i, 14) - 0.5, 0.25 + 0.75 * k, dice(i, 15) - 0.5) * 0.8,
                    drag: 0.9,
                    fall: -0.7,
                },
                life: 0.55 + 0.75 * dice(i, 16),
                size: (if i % 9 == 0 { 0.08 } else { 0.018 + 0.03 * k * k }, 0.004),
                colour: (colour[usize::from(i % 3 != 0)], colour[1]),
                solid: 0.4,
                fade: (0.25, 0.45),
                ..default()
            });
        }
    }

    /// The flash of a hit: thin rays with a bright middle, and a glow around them.
    pub fn burst(&mut self, at: Vec3, size: f32, colour: [LinearRgba; 2]) {
        for (sprite, k, colour, life) in [
            (Sprite::Glow, 2.6, colour[1].with_alpha(0.5), 0.3),
            (Sprite::Burst, 2.0, colour[1].mix(&colour[0], 0.4), 0.2),
            (Sprite::Glow, 0.7, colour[0], 0.16),
        ] {
            self.add(Bit {
                sprite,
                at,
                lay: Lay::Face(size * 40.0 + k, 0.0),
                life,
                size: (size * k * 0.5, size * k * 1.1),
                colour: (colour, colour),
                solid: 0.1,
                fade: (0.0, 0.2),
                ..default()
            });
        }
    }
}

/// Clouds in numbers from 0 to 1, with large and small ones in them.
fn cloud(p: Vec2, seed: u32) -> f32 {
    let layer = |n: i32| {
        let q = p * (1.7 * 2f32.powi(n));
        let (cell, k) = (q.floor(), q - q.floor());
        let k = k * k * (3.0 - 2.0 * k);
        let at = |x: f32, y: f32| dice(((cell.x + x + 64.0) + (cell.y + y + 64.0) * 256.0) as usize, seed + n as u32);
        let row = |y: f32| at(0.0, y) + (at(1.0, y) - at(0.0, y)) * k.x;
        (row(0.0) + (row(1.0) - row(0.0)) * k.y) * 0.5f32.powi(n)
    };
    (0..5).map(layer).sum::<f32>() / 1.94
}

/// Draws all pictures into one. Every number is how much of the background a point covers, and light and shade are
/// already multiplied with it.
fn atlas() -> Image {
    let side = GRID * CELL;
    let mut data = vec![0u8; side * side * 4];
    for (n, sprite) in SPRITES.into_iter().enumerate() {
        let cell = picture(sprite);
        for y in 0..CELL {
            let to = ((n / GRID * CELL + y) * side + n % GRID * CELL) * 4;
            data[to..to + CELL * 4].copy_from_slice(&cell[y * CELL * 4..(y + 1) * CELL * 4]);
        }
    }
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    // Not a picture with colours for the eye, but plain numbers.
    let format = TextureFormat::Rgba8Unorm;
    let mut image = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::linear();
    image
}

fn picture(sprite: Sprite) -> Vec<u8> {
    let svg = match sprite {
        Sprite::Paper => r##"<rect x="10" y="26" width="80" height="48" rx="4" fill="#fff"/>"##.into(),
        Sprite::Chip => {
            r##"<path d="M16 60L30 20L66 12L88 44L74 84L34 88Z" fill="#999"/><path d="M30 20L66 12L88 44L52 50Z" fill="#fff"/>"##
                .into()
        }
        Sprite::Circle => {
            let ring = |r: f32, w: f32| format!(r##"<circle cx="50" cy="50" r="{r}" stroke-width="{w}"/>"##);
            let square = |turn: f32| {
                format!(r##"<rect x="28" y="28" width="44" height="44" stroke-width="1.3" transform="rotate({turn} 50 50)"/>"##)
            };
            let all = [Role::King, Role::Pawn, Role::Queen, Role::Knight, Role::Rook, Role::Bishop];
            let signs: String = all
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let (turn, shape) = (i * 60, pieces::outline(*r));
                    format!(
                        r##"<g transform="rotate({turn} 50 50) translate(50 12.4) scale(.115) translate(-50 -50)" fill="#fff" stroke="none"><path d="{shape}{}"/></g>"##,
                        pieces::BASE
                    )
                })
                .collect();
            let rings = [ring(47.0, 2.2), ring(43.8, 0.9), ring(31.5, 1.6), ring(14.0, 1.4)].concat();
            format!(r##"<g fill="none" stroke="#fff">{rings}{}{}{signs}</g>"##, square(0.0), square(45.0))
        }
        Sprite::Flake => {
            let arm = |i: usize| {
                let d = "M50 50V8M50 22L39 12M50 22L61 12M50 35L36 24M50 35L64 24";
                format!(r##"<path d="{d}" transform="rotate({} 50 50)"/>"##, i * 60)
            };
            let arms: String = (0..6).map(arm).collect();
            format!(r##"<g fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round">{arms}</g>"##)
        }
        _ => String::new(),
    };
    if !svg.is_empty() {
        return pieces::draw(&svg, CELL as u32).take();
    }
    let mut data = Vec::with_capacity(CELL * CELL * 4);
    for (y, x) in (0..CELL).flat_map(|y| (0..CELL).map(move |x| (y, x))) {
        let p = (vec2(x as f32, y as f32) + 0.5) / CELL as f32 * 2.0 - 1.0;
        let r = p.length();
        let (cover, shade) = match sprite {
            Sprite::Glow => ((1.0 - r).max(0.0).powi(2) * 0.55 + (-(r / 0.24).powi(2)).exp(), 1.0),
            Sprite::Ring => {
                let inside = smooth(0.35, 0.9, r) * 0.45;
                ((inside + (-((r - 0.86) / 0.05).powi(2)).exp()) * (1.0 - smooth(0.88, 0.98, r)), 1.0)
            }
            Sprite::Glint => {
                let ray = |a: f32, b: f32| {
                    let left = (1.0 - a.abs()).max(0.0);
                    left.powi(3) * (-(b / (0.012 + 0.05 * left * left)).powi(2)).exp()
                };
                (ray(p.x, p.y) + ray(p.y, p.x) + (-(r / 0.13).powi(2)).exp() + 0.25 * (1.0 - r).max(0.0).powi(3), 1.0)
            }
            Sprite::Burst => {
                let ray = |i: usize| {
                    let way = Vec2::from_angle((i as f32 + 0.8 * dice(i, 66)) / 23.0 * TAU);
                    let k = p.dot(way) / (0.35 + 0.6 * dice(i, 67).powi(2));
                    if !(0.0..1.0).contains(&k) {
                        return 0.0;
                    }
                    (1.0 - k).powi(2) * (-(p.perp_dot(way) / (0.006 + 0.022 * (1.0 - k))).powi(2)).exp()
                };
                ((0..23).map(ray).sum::<f32>() + (-(r / 0.16).powi(2)).exp(), 1.0)
            }
            Sprite::Puff => {
                // Wisps of smoke, light from above.
                let bent = p + 0.35 * vec2(cloud(p + 3.0, 68), cloud(p - 5.0, 69));
                let deep = 1.12 - r + 1.1 * (cloud(bent, 70) - 0.55);
                (
                    smooth(0.12, 0.95, deep) * (1.0 - smooth(0.8, 1.0, r)),
                    0.62 + 0.5 * cloud(bent + 9.0, 71) - 0.16 * p.y,
                )
            }
            Sprite::Streak => {
                let wide = (1.0 - p.x.abs()).max(0.0).powf(0.7);
                ((1.0 - smooth(0.1, 0.85 * wide + 0.05, p.y.abs())) * (1.0 - smooth(0.7, 1.0, p.x.abs())), 1.0)
            }
            Sprite::Beam => {
                // Narrow at the top, wide at the bottom.
                let wide = 0.16 + 0.72 * (p.y * 0.5 + 0.5);
                let side = 1.0 - smooth(0.25 * wide, wide, p.x.abs());
                (side * smooth(-1.0, -0.5, p.y) * (1.0 - smooth(0.9, 0.99, p.y)), 1.0)
            }
            Sprite::Flame => {
                // Thin at the bottom, and torn into tongues at the top.
                let k = 0.5 - 0.5 * p.y;
                let x = p.x - 0.5 * k * (cloud(vec2(0.0, 1.4 * p.y + 7.0), 72) - 0.5);
                let wide = 0.62 * (k * 4.0).min(1.0).sqrt() * (1.0 - 0.55 * k);
                let torn = cloud(vec2(2.2 * p.x + 3.0, 0.8 * p.y), 73) - 0.25 - 0.62 * k;
                let inside = (1.0 - smooth(0.1 * wide, wide, x.abs())) * smooth(-0.1, 0.22, torn);
                (inside * smooth(0.03, 0.25, k) * (1.0 - smooth(0.8, 0.95, k)), 0.6 + 0.4 * inside)
            }
            Sprite::Drop => {
                let light = (-(p.distance(vec2(-0.25, -0.3)) / 0.2).powi(2)).exp();
                (1.0 - smooth(0.62, 0.9, r), 0.62 - 0.2 * p.y + light)
            }
            Sprite::Splat => {
                // One large spot, smaller ones that grow out of it, and some that landed next to it.
                let spot = |c: Vec2, r: f32| r - p.distance(c);
                let arm = |i: usize| {
                    let a = Vec2::from_angle(i as f32 / 9.0 * TAU + 0.5 * dice(i, 60));
                    let far = 0.44 + 0.16 * dice(i, 61);
                    spot(a * far, 0.1 + 0.13 * dice(i, 62)).max(spot(a * (far + 0.24), 0.03 + 0.05 * dice(i, 63)))
                };
                let deep = (0..9).map(arm).fold(spot(Vec2::ZERO, 0.5), |a, b| -pieces::join(-a, -b, 0.12));
                // The edge is thin and lighter, and on one side the wet edge shines.
                let shine = smooth(0.0, 0.05, deep) * (1.0 - smooth(0.05, 0.12, deep)) * (-p.x - p.y).clamp(0.0, 1.0);
                (smooth(-0.015, 0.02, deep) * (1.0 - smooth(0.88, 0.96, r)), 0.6 + 0.55 * shine)
            }
            Sprite::Pit => {
                let a = p.y.atan2(p.x);
                let edge = 0.7 + 0.05 * (a * 5.0 + 1.0).sin() + 0.045 * (a * 9.0).sin() + 0.03 * (a * 17.0 + 2.0).sin();
                // Cracks run away from it.
                let crack = (0..11).map(|i| {
                    let at = (i as f32 + 0.6 * dice(i, 64)) / 11.0 * TAU - PI;
                    let off = (a - at - 0.1 * (r * 17.0 + i as f32).sin() + PI).rem_euclid(TAU) - PI;
                    let long = 0.8 + 0.16 * dice(i, 65);
                    0.07 * (1.0 - smooth(0.6, long, r)) - off.abs() * r
                });
                let inside = crack.fold(edge - r, f32::max);
                (smooth(0.0, 0.025, inside) * (1.0 - smooth(0.93, 0.98, r)), 1.0)
            }
            // From the inner end of the weapon (bottom) to its edge (top).
            _ => {
                let k = 0.5 - 0.5 * p.y;
                (k.powi(2) * (1.0 - smooth(0.95, 1.0, k)), 1.0)
            }
        };
        let (cover, shade) = (cover.clamp(0.0, 1.0), shade.clamp(0.0, 1.0));
        let lit = (cover * shade * 255.0) as u8;
        data.extend([lit, lit, lit, (cover * 255.0) as u8]);
    }
    data
}

/// Puts everything that flies into one mesh, the far things first.
fn woven(bits: &[Bit], trail: Option<&Trail>, camera: &GlobalTransform, dry: f32) -> Mesh {
    let (eye, right, up) = (camera.translation(), *camera.right(), *camera.up());
    let (mut pos, mut uv, mut ink, mut idx) = (vec![], vec![], vec![], vec![]);
    let corner = |sprite: Sprite, x: f32, y: f32| {
        // A little inside, so that no neighbour shines through.
        let (n, k) = (sprite as usize, 1.0 - 3.0 / CELL as f32);
        let at = vec2((n % GRID) as f32, (n / GRID) as f32) + 0.5 + vec2(x, y) * 0.5 * k;
        (at / GRID as f32).to_array()
    };
    let mut quad = |p: [Vec3; 4], uvs: [[f32; 2]; 4], inks: [[f32; 4]; 4]| {
        let b = pos.len() as u32;
        pos.extend(p.map(|p| p.to_array()));
        uv.extend(uvs);
        ink.extend(inks);
        idx.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]);
    };
    // What lies on the board is always behind the rest.
    let mut order: Vec<&Bit> = bits.iter().filter(|b| b.age < b.life).collect();
    let far = |b: &Bit| match b.lay {
        Lay::Flat(..) => f32::MAX,
        // Lightning shines through the clouds.
        Lay::Line(_) => 0.0,
        _ => b.at.distance_squared(eye),
    };
    order.sort_by(|a, b| far(b).total_cmp(&far(a)));
    for b in order {
        let k = (b.age / b.life).clamp(0.0, 1.0);
        // Everything grows fast and then slowly, which looks like an explosion and not like a balloon.
        let size = b.size.0 + (b.size.1 - b.size.0) * (1.0 - (1.0 - k).powi(3));
        let (mut x, mut y, mut at) = match b.lay {
            Lay::Face(turn, spin) => {
                let (s, c) = (turn + spin * b.age).sin_cos();
                (right * c + up * s, up * c - right * s, b.at)
            }
            Lay::Along(long) => {
                let speed = match b.way {
                    Way::Fly { speed, .. } => speed,
                    Way::Reach { from, to, .. } => to - from,
                    _ => right,
                };
                let x = speed.normalize_or(right);
                (x * long, x.cross(eye - b.at).normalize_or(up), b.at)
            }
            Lay::Flat(turn, spin) => {
                let q = Quat::from_rotation_y(turn + spin * b.age);
                (q * Vec3::X, q * Vec3::NEG_Z, b.at)
            }
            Lay::Tumble(phase) => {
                let q = Quat::from_euler(EulerRot::XYZ, phase + b.age * 7.0, phase * 1.7, b.age * 5.0);
                (q * Vec3::X, q * Vec3::Z, b.at)
            }
            Lay::Up(high) => {
                let x = Vec3::Y.cross(eye - b.at).normalize_or(right);
                (x, Vec3::Y * high, b.at + Vec3::Y * high * size)
            }
            Lay::Line(half) => (half / size.max(1e-4), half.cross(eye - b.at).normalize_or(up), b.at),
        };
        (x, y) = (x * size, y * size);
        // Soft things come a little closer to the camera without looking any larger, so the board does not cut them off.
        if matches!(b.sprite, Sprite::Puff | Sprite::Glow | Sprite::Glint | Sprite::Burst)
            && matches!(b.lay, Lay::Face(..))
        {
            let near = 1.0 - (size * 0.8 / at.distance(eye).max(1.0)).min(0.3);
            (at, x, y) = (eye + (at - eye) * near, x * near, y * near);
        }
        let wet = if b.stain() { 1.0 - dry } else { 1.0 };
        let ink = b.ink().map(|c| c * wet);
        quad(
            [at - x - y, at + x - y, at - x + y, at + x + y],
            [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(x, y)| corner(b.sprite, x, y)),
            [ink; 4],
        );
    }
    if let Some(t) = trail {
        let ink = |age: f32, k: f32| {
            let c = t.colour[1].mix(&t.colour[0], k);
            let a = (1.0 - age / TRAIL).clamp(0.0, 1.0).powf(0.9);
            [c.red * a, c.green * a, c.blue * a, a * 0.45]
        };
        for w in smoothed(&t.edge).windows(2) {
            let ((a0, a1, ta), (b0, b1, tb)) = (w[0], w[1]);
            let uvs = [(0.0, 1.0), (0.0, 1.0), (0.0, -1.0), (0.0, -1.0)].map(|(x, y)| corner(Sprite::Blade, x, y));
            quad([a0, b0, a1, b1], uvs, [ink(ta, 0.0), ink(tb, 0.0), ink(ta, 1.0), ink(tb, 1.0)]);
        }
    }
    if bits.is_empty() && trail.is_none_or(|t| t.edge.len() < 2) {
        // A mesh must not be empty.
        quad([Vec3::NEG_Y * 0.5; 4], [[0.0; 2]; 4], [[0.0; 4]; 4]);
    }
    let normals = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, ink)
        .with_inserted_indices(Indices::U32(idx))
}

/// A weapon moves far between two pictures. Points in between make its way round.
fn smoothed(edge: &[(Vec3, Vec3, f32)]) -> Vec<(Vec3, Vec3, f32)> {
    let mut all = Vec::with_capacity(edge.len() * 6);
    let bend = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32| {
        let (m0, m1) = ((c - a) * 0.5, (d - b) * 0.5);
        let (t2, t3) = (t * t, t * t * t);
        b * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + c * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2)
    };
    for i in 0..edge.len().saturating_sub(1) {
        let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(edge.len() - 1)].map(|i| edge[i]);
        for t in (0..6).map(|t| t as f32 / 6.0) {
            all.push((bend(a.0, b.0, c.0, d.0, t), bend(a.1, b.1, c.1, d.1, t), b.2 + (c.2 - b.2) * t));
        }
    }
    all.extend(edge.last());
    all
}

pub fn weave(
    time: Res<Time>,
    mut sparks: ResMut<Sparks>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Single<&GlobalTransform, With<BoardCamera>>,
    mut sheet: Query<&mut Visibility, (With<Sheet>, Without<Lamp>)>,
    mut lamp: Query<(&mut PointLight, &mut Transform, &mut Visibility), With<Lamp>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let (Ok(mut seen), Ok((mut light, mut at, mut lit))) = (sheet.single_mut(), lamp.single_mut()) else { return };
    let s = sparks.bypass_change_detection();
    if s.bits.is_empty() && s.trail.is_none() && s.flash.is_none() && s.rehearsals == 0 {
        seen.set_if_neq(Visibility::Hidden);
        lit.set_if_neq(Visibility::Hidden);
        return;
    }
    redraw.write(RequestRedraw);
    s.rehearsals = s.rehearsals.saturating_sub(1);
    let dt = time.delta_secs().min(0.05) * (1.0 - s.slow);
    s.bits.retain_mut(|b| {
        b.step(dt);
        b.age < b.life
    });
    if let Some(t) = &mut s.trail {
        t.edge.iter_mut().for_each(|e| e.2 += dt);
        t.edge.retain(|e| e.2 < TRAIL);
        if t.edge.is_empty() {
            s.trail = None;
        }
    }
    if let Some(f) = &mut s.flash {
        f.left -= dt;
        let k = (f.left / f.life).clamp(0.0, 1.0);
        light.color = f.colour.into();
        light.intensity = f.power * k * k;
        at.translation = f.at;
        if f.left <= 0.0 {
            s.flash = None;
        }
    }
    lit.set_if_neq(if s.flash.is_some() { Visibility::Visible } else { Visibility::Hidden });
    seen.set_if_neq(Visibility::Visible);
    let mesh = woven(&s.bits, s.trail.as_ref(), *camera, s.dry);
    if let Err(why) = meshes.insert(&s.mesh, mesh) {
        warn_once!("effects cannot be drawn: {why}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sprite_has_a_picture_that_ends_before_the_next_one() {
        for (n, sprite) in SPRITES.into_iter().enumerate() {
            assert_eq!(sprite as usize, n);
            let data = picture(sprite);
            let cover = |x: usize, y: usize| data[(y * CELL + x) * 4 + 3];
            let most = (0..CELL * CELL).map(|i| cover(i % CELL, i / CELL)).max();
            assert!(most > Some(200), "{sprite:?} is hardly visible: {most:?}");
            // Light and shade are multiplied with the cover, so they can never be larger.
            assert!(data.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "{sprite:?}");
            if sprite != Sprite::Blade {
                let edge = (0..CELL).flat_map(|i| [(i, 0), (i, CELL - 1), (0, i), (CELL - 1, i)]);
                assert!(edge.into_iter().all(|(x, y)| cover(x, y) < 12), "{sprite:?} touches the edge");
            }
        }
    }

    #[test]
    fn everything_goes_out_and_stays_above_the_board() {
        let ways = [
            Way::Fly { speed: vec3(1.0, 2.0, 0.0), drag: 1.0, fall: 6.0 },
            Way::Reach { from: Vec3::Y, to: Vec3::X, high: 0.3 },
            Way::Orbit { centre: Vec3::ZERO, radius: (0.5, 0.1), phase: 0.0, speed: 9.0, rise: 1.0 },
            Way::Sink { from: Vec3::Y, speed: Vec3::Y },
        ];
        for way in ways {
            let mut bit = Bit { way, at: Vec3::Y, life: 3.0, ..default() };
            for _ in 0..200 {
                bit.step(1.0 / 60.0);
                assert!(bit.at.is_finite() && bit.at.y >= -0.001, "{}", bit.at);
            }
            assert!(bit.age > bit.life && bit.ink().iter().all(|c| *c < 0.001));
        }
    }

    #[test]
    fn chance_is_even_and_always_the_same() {
        let all: Vec<f32> = (0..1000).map(|i| dice(i, 5)).collect();
        assert!((all.iter().sum::<f32>() / 1000.0 - 0.5).abs() < 0.05);
        assert!(all.iter().all(|x| (0.0..=1.0).contains(x)) && all[17] == dice(17, 5));
        let middle = (0..24).map(|i| round(i, 24, 0.5)).sum::<Vec3>() / 24.0;
        assert!(middle.length() < 0.15, "sparks fly to all sides: {middle}");
    }

    #[test]
    fn the_way_of_a_weapon_passes_through_its_points() {
        let edge: Vec<_> = (0..5).map(|i| (Vec3::X * i as f32, Vec3::Y * i as f32, 0.1)).collect();
        let all = smoothed(&edge);
        assert_eq!(all.len(), 4 * 6 + 1);
        assert!(edge.iter().all(|e| all.iter().any(|a| a.0.distance(e.0) < 1e-4)));
        assert!(smoothed(&[]).is_empty());
    }
}
