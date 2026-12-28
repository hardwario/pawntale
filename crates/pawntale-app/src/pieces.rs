// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pieces made in code: flat symbols for the top view and solid models for 3D.
use std::f32::consts::{PI, TAU};

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};
use pawntale_core::shakmaty::{Color as Side, Role};
use resvg::{tiny_skia, usvg};

pub const BASE: &str = "M24 88H76V81Q76 76 71 76H29Q24 76 24 81Z";

pub fn outline(role: Role) -> &'static str {
    match role {
        Role::Pawn => "M50 20a14 14 0 0 1 9 25H63V51H57Q58 66 68 76H32Q42 66 43 51H37V45H41A14 14 0 0 1 50 20Z",
        Role::Rook => "M27 18H38V27H45V18H55V27H62V18H73V37L64 44V66L70 76H30L36 66V44L27 37Z",
        Role::Bishop => {
            "M50 10a6 6 0 0 1 4 10Q70 34 67 48Q65 57 57 60L63 76H37L43 60Q35 57 33 48Q30 34 46 20A6 6 0 0 1 50 10Z"
        }
        Role::Knight => {
            "M33 76Q33 62 47 51Q37 53 29 59Q21 61 19 53Q19 49 25 43Q29 31 40 25L41 13L51 22Q72 25 76 49Q77 63 72 76Z"
        }
        Role::Queen => "M20 27L34 50L37 20L50 45L63 20L66 50L80 27L70 64L72 76H28L30 64Z",
        Role::King => {
            "M46 8H54V15H61V22H54V31Q58 27 66 28Q79 31 77 46Q75 57 68 64L70 76H30L32 64Q25 57 23 46Q21 31 34 28Q42 27 46 31V22H39V15H46Z"
        }
    }
}

/// Draws a picture description (SVG, 100 x 100 units) as pixels with premultiplied alpha.
pub fn draw(svg: &str, size: u32) -> tiny_skia::Pixmap {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{svg}</svg>"#);
    let tree =
        usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).expect("built-in picture");
    let mut map = tiny_skia::Pixmap::new(size, size).expect("size is not zero");
    let k = size as f32 / 100.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    map
}

/// The symbol of a piece. On dark panels black pieces get a light outline.
pub fn symbol(role: Role, side: Side, size: u32, on_panel: bool) -> tiny_skia::Pixmap {
    let (fill, line, detail) = match (side, on_panel) {
        (Side::White, _) => ("#FFFFFF", "#1B2A48", "#1B2A48"),
        (Side::Black, false) => ("#1B2A48", "#0B1424", "#F4F7FB"),
        (Side::Black, true) => ("#1B2A48", "#B9C7DC", "#F4F7FB"),
    };
    let width = if on_panel { 5.0 } else { 3.5 };
    let extra = match role {
        Role::Knight => format!(r#"<circle cx="41" cy="36" r="3.4" fill="{detail}" stroke="none"/>"#),
        Role::Bishop => format!(r#"<path d="M53 30L62 41" fill="none" stroke="{detail}" stroke-width="4"/>"#),
        _ => String::new(),
    };
    let shape = outline(role);
    draw(
        &format!(
            r#"<g stroke-linejoin="round" stroke-linecap="round" fill="{fill}" stroke="{line}" stroke-width="{width}"><path d="{shape}{BASE}"/>{extra}</g>"#
        ),
        size,
    )
}

/// Puts a shape together from simple parts.
#[derive(Default)]
pub struct Builder {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    idx: Vec<u32>,
    /// Colours, for shapes that have some. For pieces it is only the shade in their grooves.
    ink: Vec<[f32; 4]>,
    /// What each point is made of: a place in the picture that tells how polished it is, see `costume::finishes`.
    made: Vec<[f32; 2]>,
    /// The place for what is painted next.
    pub finish: [f32; 2],
    /// The outlines of everything that was turned around the middle.
    turned: Vec<[Vec2; 2]>,
}

impl Builder {
    pub fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4]) {
        let b = self.pos.len() as u32;
        self.pos.extend(p.map(|v| v.to_array()));
        self.nor.extend(n.map(|v| v.to_array()));
        self.idx.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]);
    }

    /// Turns a profile of (radius, height) points around a vertical axis, like a lathe.
    pub fn turn(&mut self, at: Vec3, profile: &[Vec2]) {
        const N: usize = 56;
        if at == Vec3::ZERO {
            self.turned.extend(profile.windows(2).map(|w| [w[0], w[1]]));
        }
        let nor: Vec<Vec2> =
            profile.windows(2).map(|w| (w[1] - w[0]).normalize_or_zero()).map(|d| vec2(d.y, -d.x)).collect();
        let smooth = |a: Option<&Vec2>, b: Vec2| match a {
            Some(a) if a.dot(b) > 0.75 => (*a + b).normalize(),
            _ => b,
        };
        for (k, w) in profile.windows(2).enumerate() {
            let n0 = smooth(k.checked_sub(1).and_then(|k| nor.get(k)), nor[k]);
            let n1 = smooth(nor.get(k + 1), nor[k]);
            for s in 0..N {
                let [a, b] = [s, s + 1].map(|s| Vec2::from_angle(s as f32 / N as f32 * TAU));
                let p = |r: Vec2, d: Vec2| at + vec3(r.x * d.x, r.y, r.x * d.y);
                let m = |n: Vec2, d: Vec2| vec3(n.x * d.x, n.y, n.x * d.y);
                self.quad([p(w[0], a), p(w[1], a), p(w[0], b), p(w[1], b)], [m(n0, a), m(n1, a), m(n0, b), m(n1, b)]);
            }
        }
    }

    pub fn ball(&mut self, at: Vec3, r: f32) {
        self.turn(at, &arc(0.0, 0.0, r, -90.0, 90.0));
    }

    pub fn block(&mut self, at: Vec3, half: Vec3, yaw: f32) {
        let q = Quat::from_rotation_y(yaw);
        let sides = [
            (Vec3::X, Vec3::Y),
            (Vec3::NEG_X, Vec3::Y),
            (Vec3::Y, Vec3::Z),
            (Vec3::NEG_Y, Vec3::Z),
            (Vec3::Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y),
        ];
        for (n, u) in sides {
            let v = u.cross(n);
            let c = |a: f32, b: f32| at + q * ((n + u * a + v * b) * half);
            self.quad([c(-1.0, -1.0), c(-1.0, 1.0), c(1.0, -1.0), c(1.0, 1.0)], [q * n; 4]);
        }
    }

    /// A curved sheet: `at` gives a point for every pair of numbers from 0 to 1.
    pub fn sheet(&mut self, across: usize, along: usize, at: impl Fn(f32, f32) -> Vec3) {
        const NEAR: f32 = 1e-3;
        let first = self.pos.len() as u32;
        for j in 0..=along {
            for i in 0..=across {
                let (u, v) = (i as f32 / across as f32, j as f32 / along as f32);
                let (du, dv) = (at(u + NEAR, v) - at(u - NEAR, v), at(u, v + NEAR) - at(u, v - NEAR));
                self.pos.push(at(u, v).to_array());
                self.nor.push(du.cross(dv).normalize_or(Vec3::Y).to_array());
            }
        }
        let row = across as u32 + 1;
        for j in 0..along as u32 {
            for a in (0..across as u32).map(|i| first + j * row + i) {
                self.idx.extend([a, a + 1, a + row, a + row, a + 1, a + row + 1]);
            }
        }
    }

    /// Adds another shape at its place.
    pub fn put(&mut self, other: Self, at: Transform) {
        let first = self.pos.len() as u32;
        self.pos.extend(other.pos.iter().map(|&p| at.transform_point(p.into()).to_array()));
        let turn = |n: [f32; 3]| (at.rotation * (Vec3::from(n) / at.scale)).normalize_or(Vec3::Y).to_array();
        self.nor.extend(other.nor.into_iter().map(turn));
        self.idx.extend(other.idx.into_iter().map(|i| i + first));
        self.ink.extend(other.ink);
        self.made.extend(other.made);
    }

    /// Colours everything that has no colour yet. The function gets a point and how high it is in this part, from 0 to 1.
    pub fn paint(&mut self, colour: impl Fn(Vec3, f32) -> LinearRgba) {
        let fresh = &self.pos[self.ink.len()..];
        let (low, high) = fresh.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        let ink = fresh.iter().map(|&p| colour(p.into(), (p[1] - low) / (high - low).max(1e-4)).to_f32_array());
        self.ink.extend(ink.collect::<Vec<_>>());
        self.made.resize(self.pos.len(), self.finish);
        self.finish = default();
    }

    /// Makes grooves and corners darker, because less light finds its way into them. `solid` tells how far a point is
    /// outside, as in [`Self::sculpt`]. Turned parts and the board below everything need no function.
    fn shade(&mut self, solid: impl Fn(Vec3) -> f32) {
        let turned = |p: Vec3| {
            let at = vec2(p.xz().length(), p.y);
            let away = |&[a, b]: &[Vec2; 2]| {
                let along = b - a;
                let t = (at - a).dot(along) / along.length_squared().max(1e-9);
                at.distance_squared(a + along * t.clamp(0.0, 1.0))
            };
            self.turned.iter().map(away).fold(9.0, f32::min).sqrt()
        };
        let mut last = (Vec3::NAN, Vec3::NAN, 0.0);
        for (p, n) in self.pos.iter().map(|&p| Vec3::from(p)).zip(self.nor.iter().map(|&n| Vec3::from(n))) {
            // Neighbours in a turned part differ only in their direction.
            if !last.0.abs_diff_eq(p, 1e-6) || !last.1.abs_diff_eq(n, 1e-6) {
                let hidden: f32 = (0..5)
                    .map(|i| (0.025 * 1.75f32.powi(i), 0.62f32.powi(i)))
                    .map(|(step, weight)| {
                        let q = p + n * step;
                        weight * (1.0 - solid(q).min(turned(q)).min(q.y).max(0.0) / step)
                    })
                    .sum();
                last = (p, n, (1.0 - 0.4 * hidden).clamp(0.4, 1.0));
            }
            self.ink.push([last.2, last.2, last.2, 1.0]);
        }
    }

    pub fn mesh(self) -> Mesh {
        let mut uv = self.made;
        uv.resize(self.pos.len(), [0.0; 2]);
        let coloured = self.ink.len() == self.pos.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(self.idx));
        if coloured { mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.ink) } else { mesh }
    }

    /// Gives a sculpted shape a surface. `shape` tells for every point how far outside it is; inside is negative.
    /// The space is cut into small cubes. Every cube on the surface gets one point, and neighbours are connected.
    pub fn sculpt(&mut self, low: Vec3, high: Vec3, cell: f32, shape: impl Fn(Vec3) -> f32) {
        let n = ((high - low) / cell).ceil().as_uvec3() + UVec3::ONE;
        let at = |x: u32, y: u32, z: u32| low + vec3(x as f32, y as f32, z as f32) * cell;
        let index = |x: u32, y: u32, z: u32| (x + n.x * (y + n.y * z)) as usize;
        let mut value = Vec::with_capacity((n.x * n.y * n.z) as usize);
        for z in 0..n.z {
            for y in 0..n.y {
                value.extend((0..n.x).map(|x| shape(at(x, y, z))));
            }
        }
        let mut point = vec![u32::MAX; value.len()];
        for z in 0..n.z - 1 {
            for y in 0..n.y - 1 {
                for x in 0..n.x - 1 {
                    let corner = |i: u32| (x + (i & 1), y + (i >> 1 & 1), z + (i >> 2));
                    let v: [f32; 8] = std::array::from_fn(|i| {
                        let (x, y, z) = corner(i as u32);
                        value[index(x, y, z)]
                    });
                    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                    for a in 0..8u32 {
                        for b in [a | 1, a | 2, a | 4] {
                            let (va, vb) = (v[a as usize], v[b as usize]);
                            if a != b && (va < 0.0) != (vb < 0.0) {
                                let ((x0, y0, z0), (x1, y1, z1)) = (corner(a), corner(b));
                                sum += at(x0, y0, z0).lerp(at(x1, y1, z1), va / (va - vb));
                                count += 1.0;
                            }
                        }
                    }
                    if count > 0.0 {
                        let p = sum / count;
                        let d = |v: Vec3| shape(p + v * cell * 0.5) - shape(p - v * cell * 0.5);
                        point[index(x, y, z)] = self.pos.len() as u32;
                        self.pos.push(p.to_array());
                        self.nor.push(vec3(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)).normalize_or(Vec3::Y).to_array());
                    }
                }
            }
        }
        for z in 1..n.z - 1 {
            for y in 1..n.y - 1 {
                for x in 1..n.x - 1 {
                    let here = value[index(x, y, z)] < 0.0;
                    let edges = [
                        (value[index(x + 1, y, z)], [(0, 1, 1), (0, 0, 1), (0, 1, 0), (0, 0, 0)]),
                        (value[index(x, y + 1, z)], [(1, 0, 1), (1, 0, 0), (0, 0, 1), (0, 0, 0)]),
                        (value[index(x, y, z + 1)], [(1, 1, 0), (0, 1, 0), (1, 0, 0), (0, 0, 0)]),
                    ];
                    for (other, around) in edges {
                        if here != (other < 0.0) {
                            let [a, b, c, d] = around.map(|(i, j, k)| point[index(x - i, y - j, z - k)]);
                            self.idx.extend(if here { [a, b, c, c, b, d] } else { [a, c, b, b, c, d] });
                        }
                    }
                }
            }
        }
    }
}

/// Part of a circle around (radius, height), from one angle to another in degrees. 0 points outwards, 90 up.
pub fn arc(x: f32, y: f32, r: f32, from: f32, to: f32) -> Vec<Vec2> {
    const N: i32 = 14;
    (0..=N)
        .map(|i| (from + (to - from) * i as f32 / N as f32).to_radians())
        .map(|a| vec2((x + r * a.cos()).max(0.0), y + r * a.sin()))
        .collect()
}

/// A smooth curve through the given (radius, height) points.
pub fn curve(p: &[(f32, f32)]) -> Vec<Vec2> {
    let p: Vec<Vec2> = p.iter().map(|&(x, y)| vec2(x, y)).collect();
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (a, b, c, d) = (p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]);
        for t in (1..=8).map(|t| t as f32 / 8.0) {
            let (m0, m1) = ((c - a) * 0.5, (d - b) * 0.5);
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                b * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + c * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2),
            );
        }
    }
    out
}

/// A ring with a round edge, as found below the head of most pieces.
pub fn collar(b: &mut Builder, r: f32, y: f32, half: f32) {
    let mut p = vec![vec2(0.0, y - half)];
    p.extend(arc(r - half, y, half, -90.0, 90.0));
    p.push(vec2(0.0, y + half));
    b.turn(Vec3::ZERO, &p);
}

/// The foot on which every piece stands.
fn foot(b: &mut Builder, k: f32) {
    let mut p = vec![vec2(0.0, 0.0), vec2(0.36 * k, 0.0)];
    p.extend(arc(0.335 * k, 0.05, 0.045, -60.0, 90.0));
    p.extend(curve(&[(0.31 * k, 0.1), (0.29 * k, 0.125), (0.255 * k, 0.15), (0.235 * k, 0.185)]));
    b.turn(Vec3::ZERO, &p);
}

/// Joins two shapes with a soft fold of the width `k` instead of a sharp one.
pub fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn carve(a: f32, b: f32, k: f32) -> f32 {
    -join(-a, b, k)
}

/// A stick with round ends of different thickness.
pub fn cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}

pub fn egg(p: Vec3, at: Vec3, r: Vec3, turn: f32) -> f32 {
    let q = Quat::from_rotation_z(-turn) * (p - at);
    let k = (q / r).length();
    if k < 1e-4 { -r.min_element() } else { k * (k - 1.0) / (q / (r * r)).length() }
}

/// The mane of the horse: a comb along the back of the neck, with waves.
pub fn mane(p: Vec3) -> f32 {
    let flat = |x: f32, y: f32| vec3(x, y, 0.0);
    let back = [(-0.03, 0.96), (0.09, 0.93), (0.19, 0.8), (0.255, 0.62), (0.28, 0.44), (0.26, 0.3)];
    let mut mane = f32::MAX;
    for w in back.windows(2) {
        mane =
            mane.min(cone(p, flat(w[0].0 - 0.035, w[0].1 - 0.02), flat(w[1].0 - 0.035, w[1].1 - 0.02), 0.045, 0.045));
    }
    let along = (p.y - 0.62).atan2(p.x + 0.1);
    mane + 0.012 * (along * 26.0).sin()
}

/// The horse, looking towards negative x. Both halves are the same, so only one is described.
pub fn horse(p: Vec3) -> f32 {
    let p = p.with_z(p.z.abs());
    let flat = |x: f32, y: f32| vec3(x, y, 0.0);
    // Neck and chest: thick at the bottom, curved backwards like a drawn bow.
    let mut d = cone(p, flat(0.02, 0.2), flat(0.105, 0.42), 0.205, 0.175);
    d = join(d, cone(p, flat(0.105, 0.42), flat(0.075, 0.68), 0.175, 0.135), 0.1);
    d = join(d, cone(p, flat(0.075, 0.68), flat(-0.01, 0.85), 0.135, 0.105), 0.08);
    d = join(d, egg(p, flat(-0.09, 0.32), vec3(0.13, 0.17, 0.125), 0.3), 0.1);
    // Head: from the forehead down to the nose.
    d = join(d, cone(p, flat(-0.04, 0.83), flat(-0.27, 0.62), 0.11, 0.072), 0.06);
    d = join(d, egg(p, vec3(-0.08, 0.72, 0.045), vec3(0.115, 0.105, 0.075), 0.7), 0.05);
    d = join(d, egg(p, flat(-0.305, 0.595), vec3(0.075, 0.066, 0.068), 0.75), 0.04);
    // Mouth, nostril, eye socket and the line of the cheek.
    d = carve(d, cone(p, vec3(-0.36, 0.545, 0.1), vec3(-0.235, 0.585, 0.1), 0.045, 0.03), 0.025);
    d = carve(d, egg(p, vec3(-0.335, 0.625, 0.068), vec3(0.022, 0.014, 0.022), 0.9), 0.015);
    d = carve(d, egg(p, vec3(-0.115, 0.8, 0.118), vec3(0.045, 0.032, 0.04), 0.7), 0.03);
    d = join(d, egg(p, vec3(-0.118, 0.795, 0.088), vec3(0.027, 0.027, 0.02), 0.0), 0.006);
    // Ears.
    d = join(d, cone(p, vec3(0.0, 0.9, 0.06), vec3(-0.025, 1.04, 0.078), 0.042, 0.008), 0.03);
    d = carve(d, cone(p, vec3(-0.04, 0.93, 0.075), vec3(-0.05, 1.01, 0.085), 0.018, 0.006), 0.015);
    d = join(d, mane(p), 0.025);
    // Everything ends inside the foot.
    d.max(0.12 - p.y)
}

/// The head of the bishop with its cut.
fn mitre(p: Vec3) -> f32 {
    let k = ((p.y - 0.83) / 0.24).clamp(-1.0, 1.0);
    let head = egg(p, vec3(0.0, 0.83, 0.0), vec3(0.158 - 0.03 * k, 0.225, 0.158 - 0.03 * k), 0.0);
    let tilt = Quat::from_rotation_z(0.6) * (p - vec3(-0.12, 0.93, 0.0));
    let cut = (tilt.x.abs() - 0.017).max(-0.115 - tilt.y);
    carve(join(head, p.distance(vec3(0.0, 1.085, 0.0)) - 0.045, 0.03), cut, 0.012)
}

pub fn model(role: Role) -> Mesh {
    let mut b = Builder::default();
    foot(
        &mut b,
        match role {
            Role::Pawn => 0.84,
            Role::Rook => 0.98,
            Role::King | Role::Queen => 1.06,
            _ => 0.95,
        },
    );
    let stem = |b: &mut Builder, p: &[(f32, f32)]| b.turn(Vec3::ZERO, &curve(p));
    match role {
        Role::Pawn => {
            stem(&mut b, &[(0.21, 0.17), (0.155, 0.25), (0.115, 0.36), (0.095, 0.48), (0.1, 0.54)]);
            collar(&mut b, 0.175, 0.53, 0.028);
            b.ball(vec3(0.0, 0.69, 0.0), 0.158);
        }
        Role::Rook => {
            stem(&mut b, &[(0.245, 0.17), (0.21, 0.27), (0.188, 0.42), (0.185, 0.56), (0.205, 0.64)]);
            collar(&mut b, 0.245, 0.635, 0.025);
            let ring =
                [(0.0, 0.65), (0.245, 0.65), (0.26, 0.68), (0.265, 0.79), (0.185, 0.79), (0.185, 0.73), (0.0, 0.73)];
            b.turn(Vec3::ZERO, &ring.map(|(r, y)| vec2(r, y)));
            battlements(&mut b);
        }
        Role::Knight => {
            collar(&mut b, 0.245, 0.185, 0.022);
            b.sculpt(vec3(-0.42, 0.1, -0.27), vec3(0.36, 1.1, 0.27), 0.0125, horse);
        }
        Role::Bishop => {
            stem(&mut b, &[(0.235, 0.17), (0.17, 0.27), (0.115, 0.42), (0.095, 0.56), (0.105, 0.64)]);
            collar(&mut b, 0.185, 0.6, 0.026);
            collar(&mut b, 0.14, 0.65, 0.02);
            b.sculpt(vec3(-0.2, 0.58, -0.2), vec3(0.2, 1.16, 0.2), 0.011, mitre);
        }
        Role::Queen => {
            stem(&mut b, &[(0.255, 0.17), (0.18, 0.29), (0.125, 0.47), (0.105, 0.66), (0.115, 0.76)]);
            collar(&mut b, 0.2, 0.735, 0.028);
            collar(&mut b, 0.155, 0.79, 0.02);
            stem(&mut b, &[(0.115, 0.79), (0.13, 0.88), (0.17, 1.0), (0.235, 1.1)]);
            b.turn(Vec3::ZERO, &[vec2(0.235, 1.1), vec2(0.23, 1.125), vec2(0.2, 1.125), vec2(0.17, 1.07)]);
            b.turn(Vec3::ZERO, &arc(0.0, 0.99, 0.19, 25.0, 90.0));
            for i in 0..9 {
                let a = i as f32 / 9.0 * TAU;
                b.ball(vec3(a.cos() * 0.215, 1.14, a.sin() * 0.215), 0.042);
            }
            b.ball(vec3(0.0, 1.22, 0.0), 0.055);
        }
        Role::King => {
            stem(&mut b, &[(0.255, 0.17), (0.19, 0.29), (0.135, 0.48), (0.115, 0.7), (0.125, 0.81)]);
            collar(&mut b, 0.21, 0.785, 0.03);
            collar(&mut b, 0.165, 0.845, 0.022);
            stem(&mut b, &[(0.125, 0.85), (0.15, 0.95), (0.19, 1.07), (0.225, 1.15)]);
            b.turn(Vec3::ZERO, &curve(&[(0.225, 1.15), (0.215, 1.18), (0.14, 1.225), (0.0, 1.25)]));
            // The cross gets wider towards its ends.
            b.sculpt(vec3(-0.14, 1.2, -0.06), vec3(0.14, 1.53, 0.06), 0.009, |p| {
                let q = p - vec3(0.0, 1.375, 0.0);
                let arm = |a: f32, l: f32| (a.abs() - 0.021 - 0.16 * l.abs().powi(2) * 4.0).max(l.abs() - 0.108);
                let up = (q.x.abs() - 0.021 - 0.9 * (q.y.abs() - 0.03).max(0.0).powi(2) * 4.0).max(q.y.abs() - 0.135);
                join(up, arm(q.y, q.x), 0.012).max(q.z.abs() - 0.026) - 0.006
            });
        }
    }
    match role {
        Role::Knight => b.shade(horse),
        Role::Bishop => b.shade(mitre),
        _ => b.shade(|_| f32::MAX),
    }
    b.mesh()
}

/// The teeth on top of the rook: parts of a ring.
fn battlements(b: &mut Builder) {
    const TEETH: usize = 6;
    const STEPS: usize = 6;
    let (inner, outer, low, high) = (0.185, 0.265, 0.785, 0.87);
    for t in 0..TEETH {
        let from = t as f32 / TEETH as f32 * TAU;
        let width = TAU / TEETH as f32 * 0.62;
        let dir = |i: usize| Vec2::from_angle(from + width * i as f32 / STEPS as f32);
        let at = |d: Vec2, r: f32, y: f32| vec3(d.x * r, y, d.y * r);
        for i in 0..STEPS {
            let (c, d) = (dir(i), dir(i + 1));
            let (nc, nd) = (at(c, 1.0, 0.0), at(d, 1.0, 0.0));
            b.quad([at(c, outer, low), at(c, outer, high), at(d, outer, low), at(d, outer, high)], [nc, nc, nd, nd]);
            b.quad(
                [at(d, inner, low), at(d, inner, high), at(c, inner, low), at(c, inner, high)],
                [-nd, -nd, -nc, -nc],
            );
            b.quad([at(c, outer, high), at(c, inner, high), at(d, outer, high), at(d, inner, high)], [Vec3::Y; 4]);
        }
        for (d, s) in [(dir(0), 1.0), (dir(STEPS), -1.0)] {
            let n = vec3(d.y, 0.0, -d.x) * s;
            let mut p = [at(d, inner, low), at(d, inner, high), at(d, outer, low), at(d, outer, high)];
            if s < 0.0 {
                p.swap(0, 2);
                p.swap(1, 3);
            }
            b.quad(p, [n; 4]);
        }
    }
}

/// How far the horse is turned away from the other side, so that its shape stays easy to recognise.
pub const HORSE_TURN: f32 = 0.5;

/// The direction in which a model looks.
pub fn facing(role: Role, side: Side) -> Quat {
    let turn = if role == Role::Knight { HORSE_TURN } else { 0.0 };
    Quat::from_rotation_y(if side.is_white() { -turn } else { PI - turn })
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    #[test]
    fn symbols_are_visible_and_not_cut_off() {
        for role in Role::ALL {
            let m = symbol(role, Side::White, 100, true);
            let edge = (0..100)
                .any(|i| [(i, 0), (i, 99), (0, i), (99, i)].iter().any(|&(x, y)| m.pixel(x, y).unwrap().alpha() > 0));
            assert!(!edge && m.pixel(50, 82).unwrap().alpha() == 255, "{role:?}");
        }
    }

    #[test]
    fn only_grooves_are_darker() {
        for role in Role::ALL {
            let mesh = model(role);
            let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
            assert_eq!(p.len(), c.len());
            assert!(c.iter().all(|c| (0.4..=1.0).contains(&c[0]) && c[0] == c[1] && c[1] == c[2] && c[3] == 1.0));
            // Nothing is above the highest point, so nothing takes light away from it. The distances of the bishop's
            // egg are a little too short.
            let top = (0..p.len()).max_by(|&a, &b| p[a][1].total_cmp(&p[b][1])).unwrap();
            assert!(c[top][0] > 0.85, "{role:?}: the top has {}", c[top][0]);
            assert!(c.iter().any(|c| c[0] < 0.75), "{role:?} has no grooves");
        }
    }

    /// Every triangle has to look the same way as its normals, or it would be invisible from outside.
    #[test]
    fn surfaces_look_outwards() {
        for role in Role::ALL {
            let mesh = model(role);
            let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
            let Some(Indices::U32(i)) = mesh.indices() else { panic!() };
            let (mut wrong, mut all) = (0.0, 0.0);
            for t in i.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(p[t[k] as usize]));
                let normal: Vec3 = [0, 1, 2].iter().map(|k| Vec3::from(n[t[*k] as usize])).sum();
                let face = (b - a).cross(c - a);
                all += face.length();
                if face.dot(normal) < 0.0 {
                    wrong += face.length();
                }
            }
            assert!(wrong < all * 0.005, "{role:?}: {:.1} % of the surface looks inwards", wrong / all * 100.0);
            let wide = p.iter().map(|p| vec2(p[0], p[2]).length()).fold(0.0, f32::max);
            assert!(wide < 0.45, "{role:?} does not fit into its square: {wide}");
        }
    }
}
