// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands around the board: a dark room with stage lamps and a warm floor. Nobody sees it directly, but it shows in
//! gold, steel and polished pieces, and it gives them their shape.
use bevy::{
    asset::RenderAssetUsages,
    image::Image,
    light::EnvironmentMapLight,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
        renderer::RenderAdapterInfo,
    },
};
use wgpu_types::DeviceType;

use crate::camera::{BoardCamera, PLAIN, SKY};

/// Where a lamp hangs when White sits in front of the board, its colour, and how small it looks.
type Lamp = (Vec3, Vec3, f32);

const LAMPS: [Lamp; 6] = [
    // The big warm one hangs where the light with the shadows comes from.
    (vec3(-4.0, 9.0, 3.5), vec3(15.0, 13.6, 11.0), 45.0),
    // Cool light from behind draws a line around dark pieces.
    (vec3(6.0, 4.0, -7.0), vec3(6.0, 9.0, 14.0), 30.0),
    (vec3(-8.0, 3.0, -5.0), vec3(9.0, 6.4, 3.2), 40.0),
    // Small ones for the sparkle on gold.
    (vec3(-2.6, 6.0, -5.0), vec3(26.0, 23.0, 18.0), 320.0),
    (vec3(0.0, 6.4, -5.0), vec3(26.0, 23.0, 18.0), 320.0),
    (vec3(2.6, 6.0, -5.0), vec3(26.0, 23.0, 18.0), 320.0),
];
const CEILING: Vec3 = vec3(0.3, 0.37, 0.55);
const WALL: Vec3 = vec3(0.24, 0.28, 0.42);
const FLOOR: Vec3 = vec3(0.6, 0.4, 0.21);

/// Width of the sharpest picture. Every next one is half as wide and softer, for surfaces that are less polished.
const SIZE: u32 = 32;
const LEVELS: u32 = SIZE.ilog2() + 1;
/// How wide a matt surface looks around.
const MATT: f32 = 2.1;

/// The light from one direction. A smaller `focus` mixes it with more of its surroundings.
///
/// Lamps are round spots with soft edges. Two such spots blurred with each other are again such a spot, so nothing has
/// to be added up over the whole room.
fn seen(from: Vec3, focus: f32) -> Vec3 {
    let soft = (0.25 + focus.recip()).sqrt();
    let up = (from.y / soft).tanh();
    let room = if up > 0.0 { WALL.lerp(CEILING, up) } else { WALL.lerp(FLOOR, -up) };
    LAMPS.iter().fold(room, |sum, &(at, colour, small)| {
        let share = focus / (small + focus);
        sum + colour * share * (small * share * (from.dot(at.normalize()) - 1.0)).exp()
    })
}

/// How much a surface of this roughness spreads what it reflects.
fn focus(rough: f32) -> f32 {
    0.5 / rough.powi(4).max(1e-4)
}

/// The six sides of a cube around the board. Bevy looks at it with z turned around.
fn direction(side: u32, u: f32, v: f32) -> Vec3 {
    let (x, y, z) = match side {
        0 => (1.0, -v, -u),
        1 => (-1.0, -v, u),
        2 => (u, 1.0, v),
        3 => (u, -1.0, -v),
        4 => (u, -v, 1.0),
        _ => (-u, -v, -1.0),
    };
    vec3(x, y, -z).normalize()
}

/// Half as many digits as usual, which is what graphics cards want. Only for numbers that are neither tiny nor huge.
fn half(x: f32) -> [u8; 2] {
    ((x.clamp(1e-4, 6e4).to_bits() >> 13) as u16).wrapping_sub(112 << 10).to_le_bytes()
}

fn cube(size: u32, levels: u32, light: impl Fn(Vec3, u32) -> Vec3) -> Image {
    let mut data = vec![];
    for side in 0..6 {
        for level in 0..levels {
            let n = size >> level;
            let at = |i: u32| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            for (y, x) in (0..n).flat_map(|y| (0..n).map(move |x| (y, x))) {
                data.extend(light(direction(side, at(x), at(y)), level).extend(1.0).to_array().map(half).concat());
            }
        }
    }
    let all = Extent3d { width: size, height: size, depth_or_array_layers: 6 };
    let mut image =
        Image::new_uninit(all, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image.data = Some(data);
    image
}

/// The board has to keep the colours of its theme, so what comes from above is white and exactly as bright as [`SKY`].
fn fair() -> Vec3 {
    seen(Vec3::Y, MATT).recip()
}

pub fn hang(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<BoardCamera>>,
    card: Res<RenderAdapterInfo>,
) {
    // Without a graphics card the processor draws everything, and reflections are the most expensive part of the light.
    if card.device_type == DeviceType::Cpu {
        commands.insert_resource(GlobalAmbientLight { brightness: PLAIN, ..default() });
        return;
    }
    let fair = fair();
    commands.entity(*camera).insert(EnvironmentMapLight {
        diffuse_map: images.add(cube(8, 1, |from, _| seen(from, MATT) * fair)),
        specular_map: images
            .add(cube(SIZE, LEVELS, |from, level| seen(from, focus(level as f32 / (LEVELS - 1) as f32)) * fair)),
        intensity: SKY,
        ..default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_become_half_as_long() {
        for (x, bits) in [(1.0, 0x3C00u16), (0.5, 0x3800), (2.0, 0x4000), (65504.0f32.min(6e4), 0x7B53)] {
            assert_eq!(half(x), bits.to_le_bytes(), "{x}");
        }
    }

    #[test]
    fn the_cube_is_complete_and_the_board_keeps_its_colours() {
        let image = cube(SIZE, LEVELS, |from, _| from);
        let points: u32 = (0..LEVELS).map(|l| (SIZE >> l).pow(2) * 6).sum();
        assert_eq!(image.data.unwrap().len(), points as usize * 8);
        assert!((seen(Vec3::Y, MATT) * fair()).abs_diff_eq(Vec3::ONE, 1e-3));
        // Every side of the cube looks in its own direction.
        let sides: Vec<_> = (0..6).map(|s| direction(s, 0.0, 0.0)).collect();
        assert!(sides.iter().sum::<Vec3>().length() < 1e-5);
    }

    /// Rough surfaces see the same amount of light as polished ones, only less sharply.
    #[test]
    fn no_light_is_lost_or_added() {
        let all = |focus: f32| {
            let n = 4000;
            let sum: Vec3 = (0..n)
                .map(|i| {
                    let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
                    let turn = Vec2::from_angle(i as f32 * 2.399_963) * (1.0 - y * y).sqrt();
                    seen(vec3(turn.x, y, turn.y), focus)
                })
                .sum();
            (sum / n as f32).element_sum()
        };
        let sharp = all(focus(0.0));
        for rough in [0.3, 0.5, 0.7] {
            assert!((all(focus(rough)) / sharp - 1.0).abs() < 0.12, "{rough}: {} and {sharp}", all(focus(rough)));
        }
    }
}
