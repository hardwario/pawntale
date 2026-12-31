// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Who plays which piece in dramatic mode, and what they look like.
//!
//! So that everybody can see at once who is who, each of the six figures wears their own chess piece on the head: the
//! ball of the pawn, the horse, the mitre with its cut, the battlements, the points of the queen and the cross of the
//! king. There are five sets of them (D-075). The files are made by `tools/characters`.
use bevy::{
    asset::RenderAssetUsages,
    gltf::{Gltf, GltfMaterial},
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use pawntale_core::shakmaty::{Color as Side, Role};

use crate::{camera::smooth, effects::dice, settings::Cast};

pub const ROLES: [Role; 6] = [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen, Role::King];

/// The names of the character files of a set, in the order of [`ROLES`].
const FILES: [&str; 6] = ["pawn", "knight", "bishop", "rook", "queen", "king"];

/// Where the files of a set are.
pub fn files(cast: Cast) -> [String; 6] {
    FILES.map(|name| format!("characters/{}/{name}.glb", cast.folder()))
}

/// How tall somebody is. All of them have about the same size in the files: a small pawn, a big rook, a tall king.
pub fn build(role: Role) -> f32 {
    match role {
        Role::Pawn => 0.93,
        Role::Rook | Role::King => 1.06,
        _ => 1.0,
    }
}

/// Where the magic is or how far the weapon reaches, as seen from the right hand. In metres, like the files.
pub fn tip(cast: Cast, role: Role) -> Vec3 {
    match role {
        Role::Pawn => vec3(0.0, 1.3, 0.0),
        Role::Knight => vec3(0.0, 0.97, 0.0),
        // The knights' bishop has a crook, and its stone is next to the staff.
        Role::Bishop if cast == Cast::Knights => vec3(0.11, 0.675, 0.0),
        Role::Bishop => vec3(0.0, 0.68, 0.0),
        Role::Rook => vec3(0.0, 0.72, 0.0),
        Role::Queen => vec3(0.0, 0.745, 0.0),
        Role::King => vec3(0.0, 1.16, 0.0),
    }
}

/// The two armies: steel, ivory and blue for White, black iron and dark red for Black (D-042).
fn colours(side: Side) -> &'static str {
    if side.is_white() { "White" } else { "Black" }
}

/// The material of a figure for one side. Its pictures are the same for everybody who plays this role.
pub fn painted(file: &Gltf, side: Side, looks: &Assets<GltfMaterial>) -> Option<StandardMaterial> {
    let look = looks.get(file.named_materials.get(colours(side))?)?;
    Some(StandardMaterial {
        base_color_texture: look.base_color_texture.clone(),
        normal_map_texture: look.normal_map_texture.clone(),
        metallic_roughness_texture: look.metallic_roughness_texture.clone(),
        occlusion_texture: look.occlusion_texture.clone(),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        // One can see into sleeves and behind capes.
        cull_mode: None,
        double_sided: true,
        // Everything whose grain is below this number is invisible, see `crumble`.
        alpha_mode: AlphaMode::Mask(0.0),
        ..default()
    })
}

/// The stone in a staff shines by itself, in the colour of its magic.
pub fn gem(role: Role) -> StandardMaterial {
    let [bright, deep] = glow(role);
    StandardMaterial {
        // It goes out in the middle of the dissolving.
        base_color: deep.with_alpha(0.5).into(),
        alpha_mode: AlphaMode::Mask(0.0),
        emissive: bright.mix(&deep, 0.6) * 2.5,
        perceptual_roughness: 0.1,
        ..default()
    }
}

/// How large the picture of the grain is.
const GRAIN: usize = 256;

/// In which order the places of a picture disappear when somebody turns into light: a cloudy pattern that fits to itself
/// at all sides. Every number is there equally often, so that it goes at an even speed.
pub fn grain() -> Vec<u8> {
    let cloud = |x: usize, y: usize| -> f32 {
        let layer = |(n, much): (usize, f32)| {
            let cell = GRAIN / n;
            let k = |v: usize| smooth(0.0, 1.0, (v % cell) as f32 / cell as f32);
            let at = |dx: usize, dy: usize| dice((x / cell + dx) % n + ((y / cell + dy) % n) * n, n as u32);
            let (kx, ky) = (k(x), k(y));
            let row = |dy: usize| at(0, dy) + (at(1, dy) - at(0, dy)) * kx;
            much * (row(0) + (row(1) - row(0)) * ky)
        };
        [(8, 1.0), (16, 0.8), (32, 0.55), (64, 0.4), (128, 0.25)].into_iter().map(layer).sum()
    };
    let mut all: Vec<_> = (0..GRAIN * GRAIN).map(|i| (cloud(i % GRAIN, i / GRAIN), i)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut grain = vec![0; all.len()];
    for (rank, (_, i)) in all.iter().enumerate() {
        grain[*i] = (rank * 254 / all.len()) as u8;
    }
    grain
}

/// Writes the grain into a picture. Nothing else uses how transparent it is.
pub fn crumble(image: &mut Image, grain: &[u8]) {
    let width = image.width() as usize;
    if let Some(data) = image.data.as_mut().filter(|d| d.len() >= width * 4) {
        for (i, point) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            point[3] = grain[(i / width % GRAIN) * GRAIN + i % width % GRAIN];
        }
    }
}

/// Adds smaller and smaller copies to a picture, so that a figure that is far away does not flicker.
pub fn shrink(image: &mut Image) {
    let bright = image.texture_descriptor.format.is_srgb();
    let (width, height) = (image.width() as usize, image.height() as usize);
    let Some(data) = image.data.as_mut().filter(|d| d.len() == width * height * 4 && width.is_power_of_two()) else {
        return;
    };
    // Light has to be added up as light. The square is close enough to what the eye sees.
    // The fourth value is the grain, and that is not light.
    let light = |c: usize| bright && c < 3;
    let add = |c: usize, v: u8| if light(c) { u32::from(v).pow(2) } else { u32::from(v) };
    let back = |c: usize, sum: u32| {
        if light(c) { (sum as f32 / 4.0).sqrt().round() as u8 } else { ((sum + 2) / 4) as u8 }
    };
    let (mut from, mut w, mut h, mut levels) = (0, width, height, 1);
    while w > 1 && h > 1 {
        let next = data.len();
        data.reserve(w * h);
        for (y, x) in (0..h / 2).flat_map(|y| (0..w / 2).map(move |x| (y * 2, x * 2))) {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| add(c, data[from + ((y + dy) * w + x + dx) * 4 + c]);
                let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                data.push(back(c, sum));
            }
        }
        (from, w, h, levels) = (next, w / 2, h / 2, levels + 1);
    }
    image.texture_descriptor.mip_level_count = levels;
    let mut sampler = ImageSamplerDescriptor::linear();
    sampler.set_anisotropic_filter(4);
    image.sampler = ImageSampler::Descriptor(sampler);
    // The graphics card has it. Nobody else needs it.
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
}

/// A picture of stone, for whoever turns into a statue.
pub fn rock(grain: &[u8]) -> Image {
    let at = |x: usize, y: usize| f32::from(grain[(y % GRAIN) * GRAIN + x % GRAIN]) / 254.0;
    let data = (0..GRAIN * GRAIN).flat_map(|i| {
        let (x, y) = (i % GRAIN, i / GRAIN);
        // Soft spots, small dots, and dark veins where the cloud has its middle.
        let (soft, fine) = (at(x, y), at(x * 3, y * 3));
        let vein = 1.0 - 0.4 * (1.0 - ((soft - 0.5).abs() / 0.018)).max(0.0);
        let shade = (0.5 + 0.16 * soft + 0.12 * fine) * vein * 255.0;
        [shade, shade * 0.985, shade * 0.95, 255.0].map(|c| c as u8)
    });
    let size = Extent3d { width: GRAIN as u32, height: GRAIN as u32, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut image = Image::new(size, TextureDimension::D2, data.collect(), format, RenderAssetUsages::all());
    shrink(&mut image);
    image
}

/// What the few shapes are made of that come from code: splinters, plates and fingers.
#[derive(Clone, Copy)]
pub enum Stuff {
    Leather,
    Stone,
    /// Everything that is smooth.
    Gem,
    /// Plates of armour.
    Steel,
}

/// How rough a material is, and how much it is a metal.
const FINISH: [[f32; 2]; 4] = [[0.5, 0.0], [0.85, 0.0], [0.18, 0.0], [0.3, 1.0]];

impl Stuff {
    /// Its place in the picture of [`finishes`].
    pub fn place(self) -> [f32; 2] {
        [(self as usize as f32 + 0.5) / FINISH.len() as f32, 0.5]
    }
}

/// A small picture for the graphics card: green is how rough something is, blue how much it is a metal.
pub fn finishes() -> Image {
    let data =
        FINISH.iter().flat_map(|&[rough, metal]| [0, (rough * 255.0) as u8, (metal * 255.0) as u8, 255]).collect();
    let size = Extent3d { width: FINISH.len() as u32, height: 1, depth_or_array_layers: 1 };
    let mut image =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::nearest();
    image
}

/// The light of a role: magic, sparks and the trail of a weapon. First bright, then deep.
pub fn glow(role: Role) -> [LinearRgba; 2] {
    let of = |a: (u8, u8, u8), b: (u8, u8, u8)| [a, b].map(|(r, g, b)| Color::srgb_u8(r, g, b).to_linear());
    match role {
        Role::Pawn => of((0xFF, 0xF4, 0xDC), (0xE8, 0xB0, 0x5A)),
        Role::Knight => of((0xEC, 0xEE, 0xFF), (0x78, 0x8C, 0xFF)),
        Role::Bishop => of((0xB4, 0xFF, 0xF6), (0x12, 0xB4, 0xC8)),
        Role::Rook => of((0xFF, 0xE2, 0x9A), (0xF2, 0x7A, 0x1E)),
        Role::Queen => of((0xF2, 0xDC, 0xFF), (0xA8, 0x4C, 0xF0)),
        Role::King => of((0xFF, 0xF0, 0xA8), (0xF5, 0xA6, 0x1C)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_in_the_order_of_the_roles() {
        for (i, (role, file)) in ROLES.into_iter().zip(FILES).enumerate() {
            assert_eq!((role as usize - 1, format!("{role:?}").to_lowercase().as_str()), (i, file));
        }
    }

    #[test]
    fn small_copies_of_a_picture_keep_its_light() {
        let size = Extent3d { width: 8, height: 8, depth_or_array_layers: 1 };
        for format in [TextureFormat::Rgba8Unorm, TextureFormat::Rgba8UnormSrgb] {
            let data = (0..64).flat_map(|i| [if i % 2 == 0 { 0 } else { 200 }, 90, 90, 255]).collect();
            let mut image = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::default());
            shrink(&mut image);
            let data = image.data.as_ref().unwrap();
            assert_eq!((image.texture_descriptor.mip_level_count, data.len()), (4, (64 + 16 + 4 + 1) * 4));
            // Black and grey stripes look like something between them from afar, and that is brighter as light.
            let last = &data[data.len() - 4..];
            assert_eq!(last, [if format.is_srgb() { 141 } else { 100 }, 90, 90, 255]);
        }
    }

    #[test]
    fn somebody_dissolves_evenly() {
        let grain = grain();
        for k in [32u8, 100, 200] {
            let gone = grain.iter().filter(|g| **g < k).count() as f32 / grain.len() as f32;
            assert!((gone - f32::from(k) / 254.0).abs() < 0.01, "{gone} at {k}");
        }
        // Without any jumps at the seams.
        let far = |a: usize, b: usize| (i32::from(grain[a]) - i32::from(grain[b])).abs();
        assert!((0..GRAIN).all(|i| far(i * GRAIN, i * GRAIN + GRAIN - 1) < 90 && far(i, i + (GRAIN - 1) * GRAIN) < 90));
        let size = Extent3d { width: 4, height: 1, depth_or_array_layers: 1 };
        let format = TextureFormat::Rgba8UnormSrgb;
        let mut image = Image::new(size, TextureDimension::D2, vec![7; 16], format, RenderAssetUsages::default());
        crumble(&mut image, &grain);
        assert_eq!(image.data.unwrap()[..8], [7, 7, 7, grain[0], 7, 7, 7, grain[1]]);
    }

    #[test]
    fn stuff_finds_its_place() {
        for (i, stuff) in [Stuff::Leather, Stuff::Stone, Stuff::Gem, Stuff::Steel].into_iter().enumerate() {
            assert_eq!((stuff.place()[0] * FINISH.len() as f32) as usize, i);
        }
        // Only the steel is a metal.
        assert!(FINISH.iter().enumerate().all(|(i, f)| (f[1] > 0.0) == (i == Stuff::Steel as usize)));
    }
}
