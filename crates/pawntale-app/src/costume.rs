// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Who plays which piece in dramatic mode, and what they wear.
//!
//! Four characters play six roles. So that everybody can see at once who is who, each of them wears their own chess
//! piece on the head: the ball of the pawn, the horse, the mitre with its cut, the battlements, the points of the queen
//! and the cross of the king. All of that is made here, in code. The bodies come from the files.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use pawntale_core::shakmaty::{Color as Side, Role};

use crate::pieces::{Builder, arc, carve, cone, curve, egg, horse, join, mane};

pub const ROLES: [Role; 6] = [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen, Role::King];

pub struct Costume {
    pub file: &'static str,
    /// Hats and things in hands. The files contain several, everything not named here is hidden.
    pub props: &'static [&'static str],
    /// How the body differs from the one in the file: a small pawn, a broad rook, a tall king.
    pub build: Vec3,
}

/// Both sides have the same characters. Only the colour of the clothes tells them apart (D-042).
pub fn costume(role: Role) -> Costume {
    let (file, props, build): (_, &[&str], _) = match role {
        Role::Pawn => ("rogue", &[], Vec3::splat(0.9)),
        Role::Knight => ("knight", &["Knight_Helmet", "1H_Sword", "Badge_Shield"], Vec3::ONE),
        Role::Bishop => ("mage", &[], vec3(0.98, 1.03, 0.98)),
        Role::Rook => ("barbarian", &["2H_Axe"], vec3(1.16, 1.08, 1.16)),
        Role::Queen => ("mage", &[], Vec3::splat(1.02)),
        Role::King => ("knight", &["2H_Sword"], vec3(1.1, 1.08, 1.1)),
    };
    Costume { file, props, build }
}

/// The names of all character files.
pub fn characters() -> Vec<&'static str> {
    let mut all: Vec<_> = ROLES.map(|r| costume(r).file).into();
    all.sort_unstable();
    all.dedup();
    all
}

/// What a part of a costume is made of.
#[derive(Clone, Copy)]
pub enum Stuff {
    Cloth,
    /// Every role has a colour of its own, a light one for White and a deep one for Black.
    Accent,
    Leather,
    Steel,
    DarkSteel,
    Trim,
    Fur,
    Stone,
    Hair,
    /// Pearls and things that shine by themselves. They bring their own colours.
    Gem,
    /// Swords and axes, the same on both sides.
    Blade,
}

/// How rough a material is, and how much it is a metal.
const FINISH: [[f32; 2]; 11] = [
    [0.8, 0.0],   // Cloth
    [0.6, 0.0],   // Accent
    [0.5, 0.0],   // Leather
    [0.36, 0.6],  // Steel
    [0.42, 0.55], // DarkSteel
    [0.3, 0.6],   // Trim
    [0.95, 0.0],  // Fur
    [0.85, 0.0],  // Stone
    [0.6, 0.0],   // Hair
    [0.18, 0.0],  // Gem
    [0.3, 0.6],   // Blade
];

impl Stuff {
    /// Its place in the picture of [`finishes`].
    pub fn place(self) -> [f32; 2] {
        [(self as usize as f32 + 0.5) / FINISH.len() as f32, 0.5]
    }
}

/// A small picture for the graphics card: green is how rough something is, blue how much it is a metal.
fn finish(width: usize, all: &[[f32; 2]]) -> Image {
    let data = all.iter().flat_map(|&[rough, metal]| [0, (rough * 255.0) as u8, (metal * 255.0) as u8, 255]).collect();
    let size = Extent3d { width: width as u32, height: (all.len() / width) as u32, depth_or_array_layers: 1 };
    let mut image =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::nearest();
    image
}

/// The materials of everything that is made here.
pub fn finishes() -> Image {
    finish(FINISH.len(), &FINISH)
}

/// The materials in the picture of a character, see [`clothes`]. Skin and wood are half matt.
pub fn finishes_of(role: Role) -> Image {
    let mut all = [[0.6, 0.0]; 8 * 4];
    for &(column, row, stuff) in clothes(role) {
        all[row * 8 + column] = FINISH[stuff as usize];
    }
    finish(8, &all)
}

/// The lightest and the darkest shade of a material.
pub fn shades(role: Role, side: Side, stuff: Stuff) -> [[u8; 3]; 2] {
    use {Side::*, Stuff::*};
    match (side, stuff) {
        (White, Cloth) => [[0xF7, 0xF8, 0xFB], [0xB9, 0xC4, 0xD6]],
        (White, Leather) => [[0xE6, 0xD6, 0xB8], [0xA8, 0x8C, 0x62]],
        (White, Steel) => [[0xF2, 0xF6, 0xFB], [0x8C, 0x9A, 0xB0]],
        (White, DarkSteel) => [[0xC3, 0xCD, 0xDB], [0x77, 0x85, 0x9B]],
        (White, Fur) => [[0xFB, 0xF7, 0xEE], [0xC9, 0xBF, 0xAE]],
        (White, Stone) => [[0xEC, 0xE8, 0xDE], [0xA9, 0xA6, 0xA2]],
        (Black, Cloth) => [[0x3A, 0x4A, 0x78], [0x0D, 0x15, 0x30]],
        (Black, Leather) => [[0x45, 0x48, 0x58], [0x15, 0x17, 0x1F]],
        (Black, Steel) => [[0x6A, 0x76, 0x94], [0x1D, 0x24, 0x39]],
        (Black, DarkSteel) => [[0x42, 0x4B, 0x63], [0x12, 0x17, 0x25]],
        (Black, Fur) => [[0x3B, 0x3A, 0x45], [0x0E, 0x0E, 0x14]],
        (Black, Stone) => [[0x5F, 0x68, 0x84], [0x26, 0x2D, 0x45]],
        (_, Blade) => [[0xFA, 0xFC, 0xFF], [0xA4, 0xB2, 0xC4]],
        (_, Gem) => [[0xFF, 0xFF, 0xFF], [0xC0, 0xB8, 0xBC]],
        (_, Trim) => [[0xFF, 0xD8, 0x77], [0xD8, 0x92, 0x2B]],
        (_, Hair) => match (role, side) {
            // An old man, a chestnut and a dark queen, and a king with a beard as brown as his hair.
            (Role::Bishop, _) => [[0xFA, 0xFA, 0xF7], [0xB4, 0xB8, 0xC2]],
            (Role::Queen, White) => [[0xB9, 0x6E, 0x42], [0x6A, 0x33, 0x1E]],
            (Role::Queen, Black) => [[0x4A, 0x2A, 0x3C], [0x16, 0x0B, 0x14]],
            _ => [[0xA8, 0x6A, 0x3C], [0x5E, 0x33, 0x1C]],
        },
        (_, Accent) => match (role, side) {
            (Role::Pawn, White) => [[0x93, 0xCF, 0x82], [0x4B, 0x95, 0x55]],
            (Role::Pawn, Black) => [[0x4E, 0xA0, 0x5C], [0x1C, 0x55, 0x38]],
            (Role::Knight, White) => [[0xF4, 0x76, 0x6C], [0xBE, 0x37, 0x42]],
            (Role::Knight, Black) => [[0xDC, 0x46, 0x4E], [0x7A, 0x1A, 0x2E]],
            (Role::Bishop, White) => [[0x72, 0xDA, 0xD4], [0x2A, 0x94, 0xA2]],
            (Role::Bishop, Black) => [[0x32, 0xB0, 0xB6], [0x0E, 0x54, 0x64]],
            (Role::Rook, White) => [[0xF6, 0xAC, 0x5E], [0xC0, 0x66, 0x28]],
            (Role::Rook, Black) => [[0xDC, 0x84, 0x36], [0x76, 0x38, 0x14]],
            (Role::Queen, White) => [[0xF8, 0x9E, 0xC4], [0xCB, 0x4A, 0x88]],
            (Role::Queen, Black) => [[0xDE, 0x50, 0x98], [0x74, 0x18, 0x52]],
            (Role::King, White) => [[0xAC, 0x8E, 0xEE], [0x66, 0x44, 0xB8]],
            (Role::King, Black) => [[0x86, 0x5A, 0xDE], [0x3A, 0x1D, 0x7C]],
        },
    }
}

/// The picture of a character is a grid of 8 x 4 cells with one material in each. These are the cells with clothes
/// and blades: column, row, material. Skin, eyes and wood are not listed and keep their colours.
#[rustfmt::skip]
pub fn clothes(role: Role) -> &'static [(usize, usize, Stuff)] {
    use Stuff::*;
    match role {
        Role::Pawn => &[(0, 1, Cloth), (1, 1, Accent), (3, 0, Steel), (3, 2, Leather), (5, 0, Leather), (5, 2, Leather), (6, 0, Leather), (7, 1, Leather)],
        Role::Knight => &[(3, 1, Blade), (0, 1, Accent), (1, 1, Trim), (2, 1, Steel), (3, 0, Steel), (7, 0, Steel), (4, 0, DarkSteel), (7, 1, DarkSteel), (6, 0, Leather)],
        Role::King => &[(3, 1, Blade), (1, 0, Hair), (0, 1, Accent), (1, 1, Trim), (2, 1, Trim), (3, 0, Steel), (7, 0, Trim), (4, 0, DarkSteel), (7, 1, DarkSteel), (6, 0, Leather)],
        Role::Bishop | Role::Queen => &[(1, 0, Hair), (0, 1, Cloth), (1, 1, Cloth), (7, 1, Cloth), (2, 1, Accent), (0, 2, Accent), (2, 2, Accent), (5, 0, Trim), (3, 0, Steel), (4, 0, Steel), (3, 2, Leather)],
        Role::Rook => &[(3, 1, Blade), (0, 1, Cloth), (1, 1, Cloth), (2, 1, Accent), (7, 0, Fur), (3, 0, Steel), (3, 2, Leather), (6, 0, Leather), (7, 1, Leather), (7, 2, Leather)],
    }
}

/// Dyes the clothes. Light and dark places stay where they were.
pub fn dye(data: &mut [u8], width: usize, role: Role, side: Side) {
    let height = data.len() / 4 / width;
    let (w, h) = (width / 8, height / 4);
    let light = |p: &[u8]| 0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]);
    for &(column, row, stuff) in clothes(role) {
        let spots = (0..w * h).map(|i| ((row * h + i / w) * width + column * w + i % w) * 4);
        let (low, high) =
            spots.clone().fold((255f32, 0f32), |(a, b), i| (a.min(light(&data[i..])), b.max(light(&data[i..]))));
        let [bright, dark] = shades(role, side, stuff);
        for i in spots {
            let k = (light(&data[i..]) - low) / (high - low).max(1.0);
            for c in 0..3 {
                data[i + c] = (f32::from(dark[c]) + (f32::from(bright[c]) - f32::from(dark[c])) * k) as u8;
            }
        }
    }
}

/// Half the width and height. The pictures of the characters are only soft gradients and lose nothing by it.
pub fn halve(data: &[u8], width: usize) -> Vec<u8> {
    let height = data.len() / 4 / width;
    let mut small = Vec::with_capacity(data.len() / 4);
    for (y, x) in (0..height / 2).flat_map(|y| (0..width / 2).map(move |x| (y * 2, x * 2))) {
        small.extend((0..4).map(|c| {
            let at = |dx: usize, dy: usize| u32::from(data[((y + dy) * width + x + dx) * 4 + c]);
            ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
        }));
    }
    small
}

/// Something that a character wears or holds. It moves with one bone.
pub struct Worn {
    pub bone: &'static str,
    pub mesh: Mesh,
    /// The king loses it at the checkmate.
    pub falls: bool,
}

/// A painter for one role and side.
#[derive(Clone, Copy)]
struct Paint(Role, Side);

impl Paint {
    /// A shade between the darkest (0) and the lightest (1).
    fn mix(self, stuff: Stuff, k: f32) -> LinearRgba {
        let [bright, dark] = shades(self.0, self.1, stuff).map(|[r, g, b]| Color::srgb_u8(r, g, b).to_linear());
        dark.mix(&bright, k.clamp(0.0, 1.0))
    }

    /// Light at the top and dark at the bottom, like the clothes in the files.
    fn on(self, b: &mut Builder, stuff: Stuff) {
        b.finish = stuff.place();
        b.paint(|_, k| self.mix(stuff, k));
    }
}

pub fn worn(role: Role, side: Side) -> Vec<Worn> {
    let paint = Paint(role, side);
    let part = |bone, b: Builder| Worn { bone, mesh: b.mesh(), falls: false };
    match role {
        Role::Pawn => {
            vec![part("head", kettle_hat(paint)), part("handslot.r", spear(paint)), part("handslot.l", buckler(paint))]
        }
        Role::Knight => vec![part("head", crest(paint)), part("handslot.l", emblem(paint))],
        Role::Bishop => {
            let mut head = mitre(paint);
            head.put(beard(paint, 0.62), Transform::default());
            vec![part("head", head), part("handslot.r", crozier(paint)), part("hips", robe(paint, false))]
        }
        Role::Rook => {
            vec![part("head", tower(paint)), part("upperarm.l", shoulder(paint)), part("upperarm.r", shoulder(paint))]
        }
        Role::Queen => vec![
            part("head", coronet(paint)),
            part("chest", ruff(paint)),
            part("hips", robe(paint, true)),
            part("handslot.r", sceptre(paint)),
        ],
        Role::King => vec![
            Worn { falls: true, ..part("head", crown(paint)) },
            part("head", beard(paint, 0.3)),
            part("chest", ermine(paint)),
        ],
    }
}

/// The helmet of a foot soldier, with the ball of the pawn on top.
fn kettle_hat(paint: Paint) -> Builder {
    let mut b = Builder::default();
    let brim = [vec2(0.5, 0.53), vec2(0.68, 0.47), vec2(0.77, 0.445), vec2(0.785, 0.465), vec2(0.77, 0.49)];
    b.turn(Vec3::ZERO, &brim);
    let bowl =
        [(0.77, 0.49), (0.67, 0.545), (0.605, 0.6), (0.6, 0.7), (0.54, 0.87), (0.4, 1.01), (0.2, 1.085), (0.0, 1.1)];
    b.turn(Vec3::ZERO, &curve(&bowl));
    paint.on(&mut b, Stuff::Steel);
    ring(&mut b, 0.61, 0.62, 0.045);
    paint.on(&mut b, Stuff::Accent);
    for i in 0..10 {
        let a = Vec2::from_angle((i as f32 + 0.5) / 10.0 * TAU) * 0.65;
        bead(&mut b, vec3(a.x, 0.62, a.y), 0.03);
    }
    ring(&mut b, 0.13, 1.1, 0.045);
    paint.on(&mut b, Stuff::Trim);
    b.ball(vec3(0.0, 1.28, 0.0), 0.17);
    paint.on(&mut b, Stuff::Cloth);
    b
}

/// A ring with a round edge around the vertical axis.
fn ring(b: &mut Builder, r: f32, y: f32, thick: f32) {
    b.turn(Vec3::ZERO, &arc(r, y, thick, -180.0, 180.0));
}

/// A pearl or a rivet. It is so small that it needs only a tenth of the points of a big ball.
fn bead(b: &mut Builder, at: Vec3, r: f32) {
    let mut one = Builder::default();
    one.sheet(20, 12, |u, v| {
        let (turn, up) = (Vec2::from_angle(-u * TAU), v * PI);
        (turn * up.sin().max(1e-3)).extend(-up.cos()).xzy()
    });
    b.put(one, Transform::from_translation(at).with_scale(Vec3::splat(r)));
}

/// Things in a hand point along y.
fn spear(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.turn(Vec3::ZERO, &[vec2(0.0, -0.62), vec2(0.036, -0.6), vec2(0.036, 1.02), vec2(0.0, 1.03)]);
    b.paint(|_, k| LinearRgba::rgb(0.24, 0.1, 0.04).mix(&LinearRgba::rgb(0.42, 0.2, 0.09), k));
    b.turn(Vec3::ZERO, &curve(&[(0.045, 0.78), (0.1, 0.8), (0.085, 0.9), (0.04, 1.0)]));
    paint.on(&mut b, Stuff::Accent);
    ring(&mut b, 0.04, 1.02, 0.03);
    paint.on(&mut b, Stuff::Trim);
    b.sculpt(vec3(-0.16, 0.98, -0.07), vec3(0.16, 1.56, 0.07), 0.018, |p| {
        let half = 0.115 * (1.0 - ((p.y - 1.17) / if p.y > 1.17 { 0.35 } else { 0.17 }).abs()).max(0.0);
        (p.x.abs() * 0.95 + p.z.abs() * 2.6 - half).max((p.y - 1.25).abs() - 0.28) * 0.6
    });
    paint.on(&mut b, Stuff::Steel);
    b
}

/// Shields look along z.
fn buckler(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.turn(Vec3::ZERO, &[vec2(0.0, -0.03), vec2(0.4, -0.03), vec2(0.41, 0.03)]);
    paint.on(&mut b, Stuff::Leather);
    for quarter in 0..4 {
        b.sheet(12, 6, |u, v| {
            let a = Vec2::from_angle(-(quarter as f32 + u) * FRAC_PI_2) * 0.4 * (1.0 - v);
            vec3(a.x, 0.02 + 0.1 * (1.0 - (1.0 - v).powi(2)), a.y)
        });
        let stuff = if quarter % 2 == 0 { Stuff::Accent } else { Stuff::Cloth };
        b.paint(|_, _| paint.mix(stuff, 0.75));
    }
    ring(&mut b, 0.4, 0.01, 0.05);
    b.ball(vec3(0.0, 0.1, 0.0), 0.1);
    paint.on(&mut b, Stuff::Trim);
    let mut all = Builder::default();
    all.put(b, Transform::from_xyz(0.0, 0.02, 0.2).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    all
}

/// A small horse on the helmet, as knights had it at tournaments, and a plume that flows from its mane.
fn crest(paint: Paint) -> Builder {
    let mut small = Builder::default();
    small.sculpt(vec3(-0.42, 0.1, -0.27), vec3(0.36, 1.1, 0.27), 0.024, horse);
    let k = 0.8;
    small.paint(
        |p, up| {
            if mane(p) < 0.012 { paint.mix(Stuff::Accent, up) } else { paint.mix(Stuff::Cloth, 0.25 + up) }
        },
    );
    let mut b = Builder::default();
    let look = Transform::from_xyz(0.0, 0.98, 0.04).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    b.put(small, look.with_scale(Vec3::splat(k)));
    let way = [
        (vec3(0.0, 1.3, -0.16), 0.07),
        (vec3(0.0, 1.32, -0.5), 0.15),
        (vec3(0.0, 1.08, -0.82), 0.19),
        (vec3(0.0, 0.7, -0.94), 0.15),
        (vec3(0.0, 0.36, -0.86), 0.02),
    ];
    b.sculpt(vec3(-0.32, 0.25, -1.25), vec3(0.32, 1.6, 0.0), 0.036, |p| {
        let q = p * vec3(1.7, 1.0, 1.0);
        let all = way.windows(2).map(|w| cone(q, w[0].0, w[1].0, w[0].1, w[1].1));
        let turn = (p.y - 0.8).atan2(-p.z);
        all.fold(f32::MAX, |a, d| join(a, d, 0.08)) + 0.018 * (turn * 24.0 + p.x.abs() * 14.0).sin()
    });
    paint.on(&mut b, Stuff::Accent);
    ring(&mut b, 0.2, 1.03, 0.05);
    paint.on(&mut b, Stuff::Trim);
    b
}

/// The same horse in gold on the shield.
fn emblem(paint: Paint) -> Builder {
    let mut small = Builder::default();
    small.sculpt(vec3(-0.42, 0.1, -0.27), vec3(0.36, 1.1, 0.27), 0.032, horse);
    paint.on(&mut small, Stuff::Trim);
    let mut b = Builder::default();
    b.put(small, Transform::from_xyz(0.02, -0.33, 0.25).with_scale(vec3(0.6, 0.6, 0.24)));
    b
}

/// The head of the bishop as a hat, with the cut that makes everybody recognise the piece.
fn mitre(paint: Paint) -> Builder {
    // It goes in at the front and down, so that it can be seen from both sides: that is where the camera is in a fight.
    let cut = |p: Vec3| {
        let (q, inwards) = (vec2(p.z, p.y) - vec2(0.42, 1.36), vec2(-0.7, -0.714));
        (q.perp_dot(inwards).abs() - 0.045).max(q.dot(inwards) - 0.52)
    };
    let mut b = Builder::default();
    b.sculpt(vec3(-0.7, 0.4, -0.7), vec3(0.7, 1.86, 0.7), 0.022, |p| {
        let k = ((p.y - 0.85) / 0.85).clamp(-1.0, 1.0);
        let head = egg(p, vec3(0.0, 0.82, 0.0), vec3(0.62 - 0.07 * k, 0.88, 0.6 - 0.07 * k), 0.0);
        carve(head, cut(p), 0.05).max(0.47 - p.y)
    });
    // The colour changes over a few points. With a sharp limit, the edge would have teeth.
    b.paint(|p, up| {
        let outside = ((cut(p) - 0.004) / 0.04).clamp(0.0, 1.0);
        paint.mix(Stuff::Accent, 0.2).mix(&paint.mix(Stuff::Cloth, 0.1 + up), outside)
    });
    ring(&mut b, 0.625, 0.7, 0.028);
    paint.on(&mut b, Stuff::Accent);
    ring(&mut b, 0.57, 0.5, 0.07);
    b.ball(vec3(0.0, 1.76, 0.0), 0.13);
    paint.on(&mut b, Stuff::Trim);
    b.block(vec3(0.0, 0.53, 0.63), Vec3::splat(0.075), 0.785);
    // Two ribbons hang down at the back.
    for x in [-0.24, 0.24] {
        b.sheet(1, 8, |u, v| {
            vec3(x + (u - 0.5) * (0.17 + 0.05 * v), 0.5 - 0.72 * v, -0.62 - 0.2 * (v * PI * 0.7).sin())
        });
    }
    paint.on(&mut b, Stuff::Accent);
    b
}

fn beard(paint: Paint, long: f32) -> Builder {
    let mut b = Builder::default();
    b.sculpt(vec3(-0.5, -0.2 - long, 0.05), vec3(0.5, 0.3, 0.85), 0.027, |p| {
        let q = p.with_x(p.x.abs());
        // Along the jaw, down from the chin, and a moustache.
        let mut d = cone(q, vec3(0.4, 0.14, 0.3), vec3(0.1, -0.02, 0.43), 0.06, 0.13);
        d = join(d, cone(q, vec3(0.06, 0.0, 0.45), vec3(0.0, 0.02 - long, 0.5), 0.17, 0.03), 0.1);
        d += 0.012 * (q.x * 62.0 + p.y * 9.0).sin();
        join(d, cone(q, vec3(0.03, 0.12, 0.54), vec3(0.26, 0.04, 0.47), 0.055, 0.016), 0.02)
    });
    paint.on(&mut b, Stuff::Hair);
    b
}

/// A golden staff that ends in a curl around a shining stone.
pub const STONE: Vec3 = vec3(0.2, 1.28, 0.0);

fn crozier(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.turn(Vec3::ZERO, &[vec2(0.0, -0.92), vec2(0.04, -0.9), vec2(0.036, 1.0), vec2(0.0, 1.0)]);
    paint.on(&mut b, Stuff::Cloth);
    for y in [-0.5, 0.36, 0.93] {
        ring(&mut b, 0.045, y, 0.035);
    }
    let curl: Vec<_> = (0..=18)
        .map(|i| i as f32 / 18.0)
        .map(|k| STONE.xy() + Vec2::from_angle(PI - k * 4.6) * (0.245 - 0.07 * k))
        .chain([])
        .collect();
    b.sculpt(vec3(-0.14, 0.9, -0.08), vec3(0.56, 1.62, 0.08), 0.018, |p| {
        let stem = cone(p, vec3(0.0, 0.92, 0.0), curl[0].extend(0.0), 0.04, 0.045);
        let round = curl.windows(2).enumerate().map(|(i, w)| {
            let r = 0.045 - 0.0012 * i as f32;
            cone(p, w[0].extend(0.0), w[1].extend(0.0), r, r)
        });
        round.fold(stem, f32::min)
    });
    paint.on(&mut b, Stuff::Trim);
    b.ball(STONE, 0.1);
    let shine = glow(paint.0)[0];
    b.finish = Stuff::Gem.place();
    b.paint(|_, k| shine.mix(&LinearRgba::WHITE, 0.5 * k));
    b
}

/// The top of the rook as a helmet: walls of stone with battlements and a window for archers, on a rim of fur.
fn tower(paint: Paint) -> Builder {
    const ROW: f32 = 0.155;
    // How far a point of the wall is from the nearest joint between two stones.
    let joint = |p: Vec3| {
        let row = ((p.y - 0.45) / ROW).floor();
        let along = (p.z.atan2(p.x) / TAU + 0.5 + 0.5 * row.rem_euclid(2.0) / 11.0) * 11.0;
        let side = (along - along.round()).abs() / 11.0 * TAU * 0.62;
        let up = (p.y - 0.45) - ((p.y - 0.45) / ROW).round() * ROW;
        side.min(up.abs())
    };
    let mut b = Builder::default();
    b.sculpt(vec3(-0.8, 0.38, -0.8), vec3(0.8, 1.42, 0.8), 0.027, |p| {
        let r = p.xz().length();
        // The wall gets wider under the battlements.
        let wide = 0.6 + 0.1 * ((p.y - 0.93) / 0.1).clamp(0.0, 1.0);
        let mut d = (r - wide).max(0.42 - p.y).max(p.y - 1.33);
        d = carve(d, (r - 0.53).max(1.08 - p.y), 0.02);
        let tooth = (p.z.atan2(p.x) / TAU * 7.0).rem_euclid(1.0) - 0.5;
        d = carve(d, ((tooth.abs() - 0.19) * TAU / 7.0 * 0.66).max(1.14 - p.y), 0.02);
        let window = (p.x.abs() - 0.045).max((p.y - 0.76).abs() - 0.1).max(0.4 - p.z);
        d = carve(d, window, 0.02);
        d + 0.016 * (1.0 - (joint(p) / 0.022).min(1.0))
    });
    b.paint(|p, up| {
        let dark = p.x.abs() < 0.07 && (p.y - 0.76).abs() < 0.12 && p.z > 0.0 && p.xz().length() < 0.585;
        let shade = if joint(p) < 0.02 { 0.0 } else { 0.35 + 0.65 * up };
        if dark { LinearRgba::rgb(0.01, 0.01, 0.02) } else { paint.mix(Stuff::Stone, shade) }
    });
    b.sculpt(vec3(-0.76, 0.28, -0.76), vec3(0.76, 0.56, 0.76), 0.036, |p| {
        let turn = p.z.atan2(p.x);
        let wave = 0.018 * (turn * 23.0).sin() + 0.014 * (turn * 37.0 + p.y * 30.0).sin();
        vec2(p.xz().length() - 0.59, (p.y - 0.42) * 1.15).length() - 0.095 - wave
    });
    paint.on(&mut b, Stuff::Fur);
    b.ball(vec3(0.0, 0.52, 0.66), 0.08);
    paint.on(&mut b, Stuff::Accent);
    b
}

/// A stone on the shoulder.
fn shoulder(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.sculpt(vec3(-0.34, -0.2, -0.34), vec3(0.34, 0.32, 0.34), 0.03, |p| {
        egg(p, vec3(0.0, 0.03, 0.0), vec3(0.245, 0.2, 0.245), 0.0)
    });
    paint.on(&mut b, Stuff::Stone);
    ring(&mut b, 0.21, 0.13, 0.035);
    paint.on(&mut b, Stuff::Accent);
    b
}

/// A band with points, open at the top and thin like metal.
fn points(b: &mut Builder, (low, r0): (f32, f32), (high, r1): (f32, f32), count: usize) {
    for inside in [0.0, 0.03] {
        b.sheet(count * 8, 4, |u, v| {
            let tip = 1.0 - 2.0 * ((u * count as f32).rem_euclid(1.0) - 0.5).abs();
            let up = v * (0.42 + 0.58 * tip.clamp(0.0, 1.0).powf(1.5));
            let a = Vec2::from_angle(-u * TAU) * (r0 + (r1 - r0) * up * up - inside);
            vec3(a.x, low + (high - low) * up, a.y)
        });
    }
}

/// The points of the queen, with a pearl on each.
fn coronet(paint: Paint) -> Builder {
    const POINTS: usize = 9;
    let mut b = Builder::default();
    points(&mut b, (0.72, 0.47), (1.2, 0.66), POINTS);
    ring(&mut b, 0.475, 0.74, 0.04);
    paint.on(&mut b, Stuff::Trim);
    let on = |i: usize, r: f32, y: f32| {
        let a = Vec2::from_angle(-(i as f32 + 0.5) / POINTS as f32 * TAU) * r;
        vec3(a.x, y, a.y)
    };
    for i in 0..POINTS {
        bead(&mut b, on(i, 0.66, 1.24), 0.06);
    }
    paint.on(&mut b, Stuff::Gem);
    for i in 0..POINTS {
        bead(&mut b, on(i, 0.505, 0.88), 0.04);
    }
    b.turn(Vec3::ZERO, &arc(0.0, 0.74, 0.43, 0.0, 90.0));
    paint.on(&mut b, Stuff::Accent);
    b
}

/// A high collar like a fan behind the head.
fn ruff(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.sheet(40, 6, |u, v| {
        let turn = (u - 0.5) * 3.7 - FRAC_PI_2;
        let side = (u - 0.5).abs() * 2.0;
        let wave = 0.03 * v * (u * 60.0).cos();
        let r = 0.33 + 0.5 * v.powf(1.4) + wave;
        vec3(turn.cos() * r, 0.2 + (0.72 - 0.42 * side * side) * v + wave, turn.sin() * r)
    });
    b.paint(|p, _| {
        let k = ((p.xz().length() - 0.33) / 0.5).clamp(0.0, 1.0);
        if k > 0.86 { paint.mix(Stuff::Trim, 0.8) } else { paint.mix(Stuff::Accent, 1.0 - 0.7 * k) }
    });
    b.turn(Vec3::ZERO, &arc(0.36, 0.24, 0.06, -180.0, 180.0));
    paint.on(&mut b, Stuff::Cloth);
    bead(&mut b, vec3(0.0, 0.2, 0.43), 0.06);
    paint.on(&mut b, Stuff::Trim);
    b
}

/// A gown down to the floor. The one of the queen is wide and open in front, the one of the bishop is narrow.
fn robe(paint: Paint, wide: bool) -> Builder {
    let hem = if wide { 0.74 } else { 0.5 };
    let round = move |u: f32, v: f32, more: f32| {
        let folds = 0.035 * v * (u * TAU * 11.0).cos();
        let r = 0.37 + (hem - 0.37) * v.powf(1.3) + folds + more;
        let a = Vec2::from_angle(-u * TAU) * r;
        vec3(a.x, 0.13 - 0.47 * v, a.y)
    };
    let mut b = Builder::default();
    b.sheet(110, 8, |u, v| round(u, v, 0.0));
    b.paint(|p, k| if k < 0.13 { paint.mix(Stuff::Trim, 0.7) } else { paint.mix(Stuff::Cloth, 0.2 + k - p.y * 0.3) });
    if wide {
        // The upper skirt leaves a gap in front. Turning by -90 degrees points to the front.
        b.sheet(90, 8, |u, v| round(0.75 + 0.075 + 0.05 * v + u * (0.85 - 0.1 * v), v * 0.93, 0.035));
        b.paint(|_, k| if k < 0.1 { paint.mix(Stuff::Trim, 1.0) } else { paint.mix(Stuff::Accent, k) });
    }
    b
}

/// The star at the end of the queen's wand.
pub const STAR: Vec3 = vec3(0.0, 0.86, 0.0);

fn sceptre(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.turn(Vec3::ZERO, &[vec2(0.0, -0.26), vec2(0.03, -0.24), vec2(0.022, 0.72), vec2(0.0, 0.72)]);
    paint.on(&mut b, Stuff::Cloth);
    bead(&mut b, vec3(0.0, -0.27, 0.0), 0.05);
    ring(&mut b, 0.03, 0.68, 0.026);
    b.sculpt(vec3(-0.24, 0.62, -0.08), vec3(0.24, 1.1, 0.08), 0.018, |p| {
        // A star is a slice of a fifth, repeated.
        let q = p - STAR;
        let slice = TAU / 5.0;
        let a = (q.x.atan2(q.y) + slice * 0.5).rem_euclid(slice) - slice * 0.5;
        let r = q.xy().length();
        let (x, y) = (r * a.sin().abs(), r * a.cos());
        let edge = (y - 0.2) * 0.44 + x * 0.9;
        (edge + q.z.abs() * 1.3) * 0.7
    });
    paint.on(&mut b, Stuff::Trim);
    b
}

/// How high the crown of the king sits on the head.
pub const CROWN: f32 = 0.72;

/// The crown of the king, with arches, a cross like the one on the piece, and velvet inside.
fn crown(paint: Paint) -> Builder {
    const POINTS: usize = 8;
    let mut b = Builder::default();
    points(&mut b, (0.74, 0.5), (1.12, 0.56), POINTS);
    ring(&mut b, 0.51, 0.77, 0.05);
    b.sculpt(vec3(-0.6, 0.94, -0.6), vec3(0.6, 1.78, 0.6), 0.03, |p| {
        let bow = |side: f32, off: f32| {
            let q = vec2(side / 0.5, (p.y - 0.95) / 0.36);
            vec2((q.length() - 1.0) * 0.42, off).length() - 0.036
        };
        let d = bow(p.x, p.z).min(bow(p.z, p.x)).max(0.95 - p.y);
        let q = p - vec3(0.0, 1.55, 0.0);
        let bar = |a: f32, l: f32, long: f32| (a.abs() - 0.035 - 0.35 * l * l / long).max(l.abs() - long);
        let cross = bar(q.x, q.y, 0.18).min(bar(q.y - 0.02, q.x, 0.14)).max(q.z.abs() - 0.04);
        d.min(cross).min(p.distance(vec3(0.0, 1.34, 0.0)) - 0.075)
    });
    paint.on(&mut b, Stuff::Trim);
    b.turn(Vec3::ZERO, &arc(0.0, 0.8, 0.45, 0.0, 90.0));
    for i in 0..POINTS {
        let a = Vec2::from_angle(-(i as f32 + 0.5) / POINTS as f32 * TAU) * 0.54;
        bead(&mut b, vec3(a.x, 0.9, a.y), 0.045);
    }
    paint.on(&mut b, Stuff::Accent);
    for i in 0..POINTS {
        let a = Vec2::from_angle(-(i as f32 + 0.5) / POINTS as f32 * TAU) * 0.56;
        bead(&mut b, vec3(a.x, 1.15, a.y), 0.05);
    }
    paint.on(&mut b, Stuff::Trim);
    // Its foot is at zero, because it has to lie on the board, too.
    let mut low = Builder::default();
    low.put(b, Transform::from_xyz(0.0, -CROWN, 0.0));
    low
}

/// White fur with black tails around the shoulders. It is the same on both sides.
fn ermine(paint: Paint) -> Builder {
    let mut b = Builder::default();
    b.sculpt(vec3(-0.68, -0.12, -0.62), vec3(0.68, 0.44, 0.62), 0.032, |p| {
        let turn = p.z.atan2(p.x);
        let wave = 0.012 * (turn * 21.0 + p.y * 16.0).sin() + 0.009 * (turn * 34.0 - p.y * 27.0).sin();
        let r = (p.xz() * vec2(0.92, 1.05)).length();
        vec2(r - 0.42 - 0.2 * (0.2 - p.y).max(0.0), (p.y - 0.16) * 0.62).length() - 0.115 - wave
    });
    b.paint(|p, k| {
        let turn = p.z.atan2(p.x) / TAU * 12.0;
        let row = if p.y > 0.14 { 0.0 } else { 0.5 };
        let along = (turn + row).rem_euclid(1.0) - 0.5;
        let up = p.y - if p.y > 0.14 { 0.24 } else { 0.05 };
        let tail = vec2(along * 0.26, up).length() < 0.034;
        let white = LinearRgba::rgb(0.52, 0.5, 0.48).mix(&LinearRgba::rgb(0.96, 0.95, 0.92), 0.3 + 0.7 * k);
        if tail { LinearRgba::rgb(0.012, 0.012, 0.02) } else { white }
    });
    b.ball(vec3(0.0, 0.1, 0.52), 0.075);
    paint.on(&mut b, Stuff::Trim);
    b
}

/// The light of a role: magic, sparks and the trail of a weapon. First bright, then deep.
pub fn glow(role: Role) -> [LinearRgba; 2] {
    let of = |a: (u8, u8, u8), b: (u8, u8, u8)| [a, b].map(|(r, g, b)| Color::srgb_u8(r, g, b).to_linear());
    match role {
        Role::Pawn => of((0xD6, 0xFF, 0xB0), (0x4F, 0xC2, 0x5A)),
        Role::Knight => of((0xFF, 0xE3, 0xD6), (0xF0, 0x4A, 0x4A)),
        Role::Bishop => of((0xB4, 0xFF, 0xF6), (0x12, 0xB4, 0xC8)),
        Role::Rook => of((0xFF, 0xE2, 0x9A), (0xF2, 0x7A, 0x1E)),
        Role::Queen => of((0xFF, 0xD0, 0xEA), (0xF0, 0x3C, 0x96)),
        Role::King => of((0xFF, 0xF0, 0xA8), (0xF5, 0xA6, 0x1C)),
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    #[test]
    fn dyeing_changes_only_clothes() {
        let plain: Vec<u8> = (0..64 * 64).flat_map(|i| [(i % 251) as u8, (i / 64 * 4) as u8, 90, 255]).collect();
        for (role, side) in ROLES.into_iter().flat_map(|r| Side::ALL.map(|s| (r, s))) {
            let mut data = plain.clone();
            dye(&mut data, 64, role, side);
            for i in 0..64 * 64 {
                let cell = (i % 64 / 8, i / 64 / 16);
                let listed = clothes(role).iter().any(|c| (c.0, c.1) == cell);
                assert!(listed || data[i * 4..][..4] == plain[i * 4..][..4], "{role:?} {side:?} pixel {i}");
            }
            // The skin is in the first cell of every picture, and the eyes are in the third.
            assert!(clothes(role).iter().all(|&(column, row, _)| row > 0 || ![0, 2].contains(&column)));
            assert_eq!(halve(&data, 64).len(), 32 * 32 * 4);
        }
    }

    /// Light clothes are White and dark ones are Black, also for people who see no colours.
    #[test]
    fn sides_differ_in_brightness() {
        let light = |c: [u8; 3]| 0.3 * f32::from(c[0]) + 0.59 * f32::from(c[1]) + 0.11 * f32::from(c[2]);
        for (role, stuff) in ROLES.into_iter().flat_map(|r| [Stuff::Cloth, Stuff::Steel, Stuff::Stone].map(|s| (r, s)))
        {
            let [white, black] = [Side::White, Side::Black].map(|s| shades(role, s, stuff).map(light));
            assert!(white[1] > black[0] + 30.0, "{role:?}: {white:?} and {black:?}");
        }
    }

    /// Metal is where the list of clothes says so, and nowhere else.
    #[test]
    fn only_metal_shines_like_metal() {
        let metal = |image: Image, i: usize| image.data.unwrap()[i * 4 + 2] > 100;
        for (i, stuff) in [(0, Stuff::Cloth), (3, Stuff::Steel), (5, Stuff::Trim), (10, Stuff::Blade)] {
            assert_eq!((stuff.place()[0] * FINISH.len() as f32) as usize, i);
            assert_eq!(metal(finishes(), i), i > 0);
        }
        for role in ROLES {
            assert!(!metal(finishes_of(role), 0), "{role:?} has a face of metal");
            for &(column, row, stuff) in clothes(role) {
                let is = matches!(stuff, Stuff::Steel | Stuff::DarkSteel | Stuff::Trim | Stuff::Blade);
                assert_eq!(metal(finishes_of(role), row * 8 + column), is, "{role:?} {column} {row}");
            }
        }
    }

    #[test]
    fn everybody_wears_something_that_fits() {
        for (role, side) in ROLES.into_iter().flat_map(|r| Side::ALL.map(|s| (r, s))) {
            let all = worn(role, side);
            assert!(all.iter().any(|w| w.bone == "head"), "{role:?} has no hat");
            assert_eq!(all.iter().filter(|w| w.falls).count(), usize::from(role == Role::King));
            for w in all {
                let Some(VertexAttributeValues::Float32x3(p)) = w.mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                    panic!()
                };
                let Some(VertexAttributeValues::Float32x4(c)) = w.mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
                    panic!("{role:?}: something on {} has no colour", w.bone)
                };
                assert_eq!(p.len(), c.len());
                assert!((100..60_000).contains(&p.len()), "{role:?} {}: {} points", w.bone, p.len());
                let far = p.iter().map(|p| Vec3::from(*p).length()).fold(0.0, f32::max);
                assert!(far < 2.0, "{role:?}: something on {} is {far} away", w.bone);
            }
        }
    }
}
