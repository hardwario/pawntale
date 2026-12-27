// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pieces drawn in code: flat symbols for the top view and simple turned models for 3D.
use std::f32::consts::{PI, TAU};

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};
use resvg::{tiny_skia, usvg};
use shakmaty::{Color as Side, Role};

const BASE: &str = "M24 88H76V81Q76 76 71 76H29Q24 76 24 81Z";

fn outline(role: Role) -> &'static str {
    match role {
        Role::Pawn => "M50 20a14 14 0 0 1 9 25H63V51H57Q58 66 68 76H32Q42 66 43 51H37V45H41A14 14 0 0 1 50 20Z",
        Role::Rook => "M27 18H38V27H45V18H55V27H62V18H73V37L64 44V66L70 76H30L36 66V44L27 37Z",
        Role::Bishop => "M50 10a6 6 0 0 1 4 10Q70 34 67 48Q65 57 57 60L63 76H37L43 60Q35 57 33 48Q30 34 46 20A6 6 0 0 1 50 10Z",
        Role::Knight => "M33 76Q33 62 47 51Q37 53 29 59Q21 61 19 53Q19 49 25 43Q29 31 40 25L41 13L51 22Q72 25 76 49Q77 63 72 76Z",
        Role::Queen => "M20 27L34 50L37 20L50 45L63 20L66 50L80 27L70 64L72 76H28L30 64Z",
        Role::King => "M46 8H54V15H61V22H54V31Q58 27 66 28Q79 31 77 46Q75 57 68 64L70 76H30L32 64Q25 57 23 46Q21 31 34 28Q42 27 46 31V22H39V15H46Z",
    }
}

/// The symbol as RGBA pixels with premultiplied alpha. On dark panels black pieces get a light outline.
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
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g stroke-linejoin="round" stroke-linecap="round" fill="{fill}" stroke="{line}" stroke-width="{width}"><path d="{}{BASE}"/>{extra}</g></svg>"#,
        outline(role)
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).expect("built-in symbol");
    let mut map = tiny_skia::Pixmap::new(size, size).expect("size is not zero");
    let k = size as f32 / 100.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    map
}

#[derive(Default)]
struct Builder {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    idx: Vec<u32>,
}

impl Builder {
    fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4]) {
        let b = self.pos.len() as u32;
        self.pos.extend(p.map(|v| v.to_array()));
        self.nor.extend(n.map(|v| v.to_array()));
        self.idx.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]);
    }

    /// Turns a profile of (radius, height) points around a vertical axis, like a lathe.
    fn turn(&mut self, at: Vec3, profile: &[Vec2]) {
        const N: usize = 48;
        let nor: Vec<Vec2> = profile.windows(2).map(|w| (w[1] - w[0]).normalize_or_zero()).map(|d| vec2(d.y, -d.x)).collect();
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

    fn ball(&mut self, at: Vec3, r: f32, stretch: f32) {
        let arc: Vec<Vec2> = (0..=16).map(|i| Vec2::from_angle(-PI / 2.0 + PI * i as f32 / 16.0) * vec2(r, r * stretch)).collect();
        self.turn(at, &arc);
    }

    fn block(&mut self, at: Vec3, half: Vec3, yaw: f32) {
        let q = Quat::from_rotation_y(yaw);
        for (n, u) in [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::Z), (Vec3::Z, Vec3::Y), (Vec3::NEG_Z, Vec3::Y)] {
            let v = u.cross(n);
            let c = |a: f32, b: f32| at + q * ((n + u * a + v * b) * half);
            self.quad([c(-1.0, -1.0), c(-1.0, 1.0), c(1.0, -1.0), c(1.0, 1.0)], [q * n; 4]);
        }
    }

    /// Gives a flat outline a thickness with rounded edges. `poly` goes counter-clockwise.
    fn extrude(&mut self, poly: &[Vec2], half: f32, round: f32) {
        let n = poly.len();
        let edge: Vec<Vec2> = (0..n).map(|i| (poly[(i + 1) % n] - poly[i]).normalize_or_zero()).map(|d| vec2(d.y, -d.x)).collect();
        let soft = |i: usize, own: Vec2| {
            let (a, b) = (edge[(i + n - 1) % n], edge[i % n]);
            if a.dot(b) > 0.7 { (a + b).normalize() } else { own }
        };
        const STEPS: usize = 6;
        // From the back face around the edge to the front face: how far in, how deep, and where it looks.
        let rings: Vec<(f32, f32, Vec2)> = [-1.0f32, 1.0].into_iter().flat_map(|side| (0..=STEPS).map(move |i| (side, i))).map(|(side, i)| {
            let t = i as f32 / STEPS as f32;
            let d = Vec2::from_angle(PI / 2.0 * if side < 0.0 { t - 1.0 } else { t });
            (round * (1.0 - d.x), side * (half - round) + round * d.y, d)
        }).collect();
        for w in rings.windows(2) {
            for i in 0..n {
                let own = edge[i];
                let (j, p) = ((i + 1) % n, |k: usize, r: &(f32, f32, Vec2)| inset(poly, r.0)[k].extend(r.1));
                let m = |k: usize, r: &(f32, f32, Vec2)| (soft(k, own) * r.2.x).extend(r.2.y);
                self.quad([p(i, &w[1]), p(i, &w[0]), p(j, &w[1]), p(j, &w[0])], [m(i, &w[1]), m(i, &w[0]), m(j, &w[1]), m(j, &w[0])]);
            }
        }
        let face = inset(poly, round);
        for z in [half, -half] {
            let b = self.pos.len() as u32;
            for p in &face {
                self.pos.push([p.x, p.y, z]);
                self.nor.push([0.0, 0.0, z.signum()]);
            }
            for [i, j, k] in triangulate(&face) {
                self.idx.extend(if z < 0.0 { [b + i, b + k, b + j] } else { [b + i, b + j, b + k] });
            }
        }
    }

    fn mesh(self) -> Mesh {
        let uv = vec![[0.0f32; 2]; self.pos.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Moves every corner of a counter-clockwise polygon inwards.
fn inset(p: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = p.len();
    (0..n).map(|i| {
        let d = (p[(i + 1) % n] - p[i]).normalize_or_zero() + (p[i] - p[(i + n - 1) % n]).normalize_or_zero();
        p[i] - vec2(d.y, -d.x).normalize_or_zero() * by
    }).collect()
}

/// Cuts a simple polygon (counter-clockwise) into triangles by removing one corner at a time.
fn triangulate(p: &[Vec2]) -> Vec<[u32; 3]> {
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let turn = |a: usize, b: usize, c: usize| (p[b] - p[a]).perp_dot(p[c] - p[b]);
            turn(a, b, c) > 0.0 && left.iter().all(|&q| q == a || q == b || q == c || turn(a, b, q) < 0.0 || turn(b, c, q) < 0.0 || turn(c, a, q) < 0.0)
        });
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]].map(|x| x as u32));
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]].map(|x| x as u32));
    out
}

/// Straight lines and quadratic curves of the knight outline, as points.
fn knight_outline() -> Vec<Vec2> {
    let start = vec2(33.0, 76.0);
    let curves = [
        [33., 62., 47., 51.], [37., 53., 29., 59.], [21., 61., 19., 53.], [19., 49., 25., 43.], [29., 31., 40., 25.],
        [40.5, 19., 41., 13.], [46., 17.5, 51., 22.], [72., 25., 76., 49.], [77., 63., 72., 76.],
    ];
    let mut p = vec![start];
    for [cx, cy, x, y] in curves {
        let (a, c, b) = (*p.last().unwrap(), vec2(cx, cy), vec2(x, y));
        p.extend((1..=8).map(|i| i as f32 / 8.0).map(|t| a.lerp(c, t).lerp(c.lerp(b, t), t)));
    }
    // The picture has y pointing down, the model has it pointing up. This also makes it counter-clockwise.
    let mut p: Vec<Vec2> = p.into_iter().map(|v| vec2((v.x - 50.0) * 0.0125, (76.0 - v.y) * 0.0125 + 0.15)).collect();
    let area: f32 = (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum();
    if area < 0.0 {
        p.reverse();
    }
    p
}

/// A crown for characters.
pub fn crown() -> Mesh {
    let mut b = Builder::default();
    b.turn(Vec3::ZERO, &[(0.36, 0.0), (0.40, 0.02), (0.42, 0.18), (0.38, 0.18), (0.35, 0.02), (0.36, 0.0)].map(|(r, y)| vec2(r, y)));
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU;
        b.block(vec3(a.cos() * 0.40, 0.22, a.sin() * 0.40), vec3(0.025, 0.09, 0.075), -a);
        b.ball(vec3(a.cos() * 0.41, 0.34, a.sin() * 0.41), 0.055, 1.0);
    }
    b.mesh()
}

pub fn model(role: Role) -> Mesh {
    let v = |p: &[(f32, f32)]| p.iter().map(|&(r, y)| vec2(r, y)).collect::<Vec<_>>();
    let mut b = Builder::default();
    let k = match role { Role::Pawn => 0.86, Role::King | Role::Queen => 1.06, _ => 1.0 };
    b.turn(Vec3::ZERO, &v(&[(0.36, 0.0), (0.37, 0.03), (0.37, 0.09), (0.35, 0.12), (0.29, 0.14), (0.28, 0.17), (0.0, 0.2)]).iter().map(|p| *p * vec2(k, 1.0)).collect::<Vec<_>>());
    match role {
        Role::Pawn => {
            b.turn(Vec3::ZERO, &v(&[(0.24, 0.15), (0.18, 0.21), (0.13, 0.30), (0.105, 0.42), (0.11, 0.47), (0.19, 0.49), (0.19, 0.53), (0.1, 0.56)]));
            b.ball(vec3(0.0, 0.68, 0.0), 0.165, 1.0);
        }
        Role::Rook => {
            b.turn(Vec3::ZERO, &v(&[(0.29, 0.15), (0.23, 0.24), (0.205, 0.40), (0.205, 0.58), (0.22, 0.63), (0.29, 0.66), (0.29, 0.78), (0.2, 0.78), (0.2, 0.74), (0.0, 0.74)]));
            for i in 0..6 {
                let a = i as f32 / 6.0 * TAU;
                b.block(vec3(a.cos() * 0.24, 0.83, a.sin() * 0.24), vec3(0.05, 0.065, 0.075), -a);
            }
        }
        Role::Knight => {
            b.extrude(&knight_outline(), 0.16, 0.06);
            for z in [-0.15, 0.15] {
                b.ball(vec3(-0.12, 0.65, z), 0.035, 1.0);
            }
        }
        Role::Bishop => {
            b.turn(Vec3::ZERO, &v(&[(0.27, 0.15), (0.19, 0.24), (0.125, 0.40), (0.11, 0.56), (0.2, 0.60), (0.2, 0.64), (0.12, 0.67)]));
            b.ball(vec3(0.0, 0.84, 0.0), 0.165, 1.35);
            b.ball(vec3(0.0, 1.09, 0.0), 0.05, 1.0);
        }
        Role::Queen => {
            b.turn(Vec3::ZERO, &v(&[(0.29, 0.15), (0.2, 0.26), (0.135, 0.46), (0.125, 0.68), (0.22, 0.72), (0.22, 0.76), (0.14, 0.80), (0.18, 0.95), (0.27, 1.12), (0.23, 1.12), (0.12, 1.04), (0.0, 1.06)]));
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                b.ball(vec3(a.cos() * 0.25, 1.14, a.sin() * 0.25), 0.047, 1.0);
            }
            b.ball(vec3(0.0, 1.12, 0.0), 0.075, 1.0);
        }
        Role::King => {
            b.turn(Vec3::ZERO, &v(&[(0.29, 0.15), (0.21, 0.26), (0.145, 0.46), (0.135, 0.72), (0.23, 0.76), (0.23, 0.80), (0.15, 0.84), (0.19, 0.98), (0.25, 1.14), (0.22, 1.18), (0.1, 1.23), (0.0, 1.24)]));
            b.block(vec3(0.0, 1.35, 0.0), vec3(0.035, 0.13, 0.035), 0.0);
            b.block(vec3(0.0, 1.37, 0.0), vec3(0.1, 0.035, 0.034), 0.0);
        }
    }
    b.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knight_is_cut_into_triangles_without_gaps() {
        for p in [knight_outline(), inset(&knight_outline(), 0.06)] {
        let whole: f32 = (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() / 2.0;
        let parts: f32 = triangulate(&p).iter().map(|t| { let [a, b, c] = t.map(|i| p[i as usize]); (b - a).perp_dot(c - a) / 2.0 }).sum();
        assert!(whole > 0.0 && (whole - parts).abs() < 1e-4, "{whole} {parts}");
        }
    }

    #[test]
    fn symbols_are_visible_and_not_cut_off() {
        for role in Role::ALL {
            let m = symbol(role, Side::White, 100, true);
            let edge = (0..100).any(|i| [(i, 0), (i, 99), (0, i), (99, i)].iter().any(|&(x, y)| m.pixel(x, y).unwrap().alpha() > 0));
            assert!(!edge && m.pixel(50, 82).unwrap().alpha() == 255, "{role:?}");
        }
    }
}
