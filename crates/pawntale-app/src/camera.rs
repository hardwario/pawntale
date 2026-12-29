// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the board is seen: one camera that looks straight down in the 2D view and tilts smoothly into 3D (D-018).
use std::f32::consts::PI;

use bevy::{
    camera::SubCameraView,
    light::{CascadeShadowConfig, CascadeShadowConfigBuilder, EnvironmentMapLight},
    prelude::*,
    window::RequestRedraw,
};
use pawntale_core::shakmaty::{Color as Side, File, Rank, Square};

use crate::board::Piece;

const TURN_SECONDS: f32 = 0.9;
/// How bright the light over the board is, and the light from the room around it.
pub const SUN: f32 = 2700.0;
pub const SKY: f32 = 240.0;
/// The same light over the board, when nothing is reflected.
pub const PLAIN: f32 = 480.0;

#[derive(Component)]
pub struct BoardCamera;

#[derive(Resource)]
pub struct View {
    /// 0 is the view from above, 1 is the 3D view.
    pub tilt: f32,
    pub tilt_to: f32,
    pub yaw: f32,
    pub yaw_to: f32,
    /// The turn in progress: from, to, and how much of its time has passed (0 to 1).
    turn: (f32, f32, f32),
    /// The board is about to turn to the next player or still turning. Nobody's clock runs.
    pub changing_sides: bool,
    /// The part of the window without panels, in logical pixels of the window.
    pub area: Rect,
    /// A capture is being acted out. The camera comes closer and always shows it in 3D.
    pub scene: bool,
    pub focus_at: Vec3,
    /// How close the camera comes in this scene: 0 stays where it is, 1 is next to the fighters, and more is closer and
    /// lower.
    pub close: f32,
    /// How much higher than usual the camera looks.
    pub lift: f32,
    /// 0 shows the whole board, 1 is the closest view of the scene.
    pub focus: f32,
    /// The camera walks this far around the board for the scene.
    pub focus_yaw: f32,
    pub shake: f32,
    /// No movement of the camera, for people who feel sick from it.
    pub calm: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            tilt: 0.0,
            tilt_to: 0.0,
            yaw: 0.0,
            yaw_to: 0.0,
            turn: (0.0, 0.0, 1.0),
            changing_sides: false,
            area: Rect::new(0.0, 0.0, 800.0, 800.0),
            scene: false,
            focus_at: Vec3::ZERO,
            close: 0.0,
            lift: 0.0,
            focus: 0.0,
            focus_yaw: 0.0,
            shake: 0.0,
            calm: false,
        }
    }
}

impl View {
    /// The player sitting in front of the board.
    pub fn near(&self) -> Side {
        if self.yaw_to.cos() >= 0.0 { Side::White } else { Side::Black }
    }

    /// Turns the board so that this player sits in front of it. A board left at an angle by hand is put straight.
    pub fn sit(&mut self, side: Side) {
        let half_turns = (self.yaw_to / PI).round();
        let odd = (half_turns as i32).rem_euclid(2) == 1;
        self.yaw_to = (half_turns + if odd == side.is_black() { 0.0 } else { 1.0 }) * PI;
    }

    /// Turns the board to the other side and leaves the angle as it is.
    pub fn turn_around(&mut self) {
        self.yaw_to += PI;
    }

    pub fn is_3d(&self) -> bool {
        self.tilt_to > 0.5
    }

    pub fn moving(&self) -> bool {
        self.yaw != self.yaw_to || self.tilt != self.tilt_to || self.scene || self.focus > 0.0
    }

    /// The board stands the right way round at once.
    pub fn arrive_side(&mut self) {
        self.yaw = self.yaw_to;
        self.turn = (self.yaw_to, self.yaw_to, 1.0);
    }

    /// Shows the final state at once, without any movement.
    pub fn arrive(&mut self) {
        (self.yaw, self.tilt, self.focus) = (self.yaw_to, self.tilt_to, 0.0);
    }
}

pub fn place(s: Square) -> Vec3 {
    vec3(u32::from(s.file()) as f32 - 3.5, 0.0, 3.5 - u32::from(s.rank()) as f32)
}

/// The point of the board plane under a point of the window, in logical pixels.
pub fn point_at(camera: &Camera, at: &GlobalTransform, p: Vec2) -> Option<Vec3> {
    let ray = camera.viewport_to_world(at, p).ok().filter(|r| r.direction.y < 0.0)?;
    Some(ray.origin - *ray.direction * (ray.origin.y / ray.direction.y))
}

pub fn square_at(camera: &Camera, at: &GlobalTransform, p: Vec2) -> Option<Square> {
    let hit = point_at(camera, at, p)?;
    let (f, r) = ((hit.x + 4.0).floor(), (4.0 - hit.z).floor());
    ((0.0..8.0).contains(&f) && (0.0..8.0).contains(&r))
        .then(|| Square::from_coords(File::new(f as u32), Rank::new(r as u32)))
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The corners of the board and the tops of the pieces that stand there.
fn outline(tilt: f32) -> impl Iterator<Item = Vec3> {
    [(-4.6f32, -4.6f32), (-4.6, 4.6), (4.6, -4.6), (4.6, 4.6)]
        .into_iter()
        .flat_map(move |(x, z)| [vec3(x, -0.3 * tilt, z), vec3(x * 0.9, 1.3 * tilt, z * 0.9)])
}

/// How many times further away the camera has to be when somebody has left the board at an angle, so that no corner
/// is cut off. The camera moves along the line to the centre of the board, so the centre stays in place (D-043).
fn room(eye: Vec3, pitch: f32, fov: f32, aspect: f32, tilt: f32, yaw: f32) -> f32 {
    let inv = Quat::from_rotation_x(pitch);
    let ty = (fov / 2.0).tan();
    let see = |p: Vec3, k: f32| {
        let q = inv * (p - eye * k);
        vec2(q.x / (-q.z * ty * aspect), q.y / (-q.z * ty))
    };
    let mut k = 1.0f32;
    for _ in 0..8 {
        let centre = see(Vec3::ZERO, k);
        let most = outline(tilt).map(|p| {
            let d = see(Quat::from_rotation_y(-yaw) * p, k) - centre;
            (d / (Vec2::ONE - centre * d.signum())).abs().max_element()
        });
        k = (k * most.fold(0.0, f32::max)).max(1.0);
    }
    k
}

/// Where the camera has to be so that the whole board just fits into the free area, whatever the window looks like.
fn fit(pitch: f32, fov: f32, aspect: f32, tilt: f32) -> Vec3 {
    let rot = Quat::from_rotation_x(-pitch);
    let ty = (fov / 2.0).tan();
    let (mut centre, mut dist) = (Vec3::ZERO, 60.0f32);
    for _ in 0..12 {
        let inv = rot.inverse();
        let eye = centre + rot * Vec3::Z * dist;
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for p in outline(tilt) {
            let q = inv * (p - eye);
            let s = vec2(q.x / (-q.z * ty * aspect), q.y / (-q.z * ty));
            lo = lo.min(s);
            hi = hi.max(s);
        }
        let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
        centre += rot * vec3(mid.x * ty * aspect * dist, mid.y * ty * dist, 0.0);
        dist *= half.max_element();
    }
    centre + rot * Vec3::Z * dist
}

/// Shadows only for the board, seen from this far away. Bevy usually draws them four times, for landscapes that reach to
/// the horizon.
fn shadows(away: f32) -> CascadeShadowConfig {
    let (minimum_distance, maximum_distance) = ((away - 9.0).max(0.5), away + 9.0);
    CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance, maximum_distance, ..default() }.build()
}

/// Moves the camera and the light towards where they should be.
pub fn animate(
    time: Res<Time>,
    mut view: ResMut<View>,
    camera: Single<
        (&mut Transform, &mut Projection, &mut Camera, Option<&mut EnvironmentMapLight>),
        (With<BoardCamera>, Without<Piece>),
    >,
    light: Single<
        (&mut Transform, &mut CascadeShadowConfig),
        (With<DirectionalLight>, Without<BoardCamera>, Without<Piece>),
    >,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let dt = time.delta_secs().min(0.05);
    let v = view.bypass_change_detection();
    let on = f32::from(v.scene);
    let mut busy = v.scene || v.shake > 0.0;
    v.shake = (v.shake - dt * 3.0).max(0.0);
    if v.calm && !v.scene {
        v.arrive();
    }
    // The board turns like a real one: it starts slowly, gets faster and comes to rest slowly.
    if v.turn.1 != v.yaw_to {
        v.turn = (v.yaw, v.yaw_to, 0.0);
    }
    if v.yaw != v.yaw_to {
        v.turn.2 = (v.turn.2 + dt / TURN_SECONDS).min(1.0);
        let k = smooth(0.0, 1.0, v.turn.2);
        v.yaw = if v.turn.2 < 1.0 { v.turn.0 + (v.turn.1 - v.turn.0) * k } else { v.yaw_to };
        busy = true;
    }
    for (x, to) in [(&mut v.tilt, v.tilt_to.max(on)), (&mut v.focus, on * v.close)] {
        if (*x - to).abs() > 0.0005 {
            *x += (to - *x) * (1.0 - (-dt * 6.0).exp());
            busy = true;
        } else {
            *x = to;
        }
    }
    // The light comes over the left shoulder of whoever sits in front of the board.
    let sun = Quat::from_rotation_y(v.yaw) * vec3(-4.0, 9.0, 3.5);
    let (mut light, mut reach) = light.into_inner();
    light.set_if_neq(Transform::from_translation(sun).looking_at(Vec3::ZERO, Vec3::Y));
    // Looking straight down through a long lens is almost free of perspective. The lens gets wider as the board tilts.
    let k = smooth(0.0, 1.0, v.tilt);
    let near = smooth(0.0, 1.0, v.focus);
    // The fight is in the middle of the picture, also when the camera stays far away to show the battlefield.
    let aim = smooth(0.0, 0.6, v.focus);
    let (pitch, fov) = ((90.0 - 50.0 * k - 18.0 * v.focus).to_radians(), (9.0 + 23.0 * k).to_radians());
    let aspect = (v.area.width() / v.area.height().max(1.0)).max(0.1);
    let eye = fit(pitch, fov, aspect, k);
    let eye = eye * room(eye, pitch, fov, aspect, k, v.yaw_to);
    // The camera is placed for a board that is not turned and then walks around its centre. That way the centre
    // stays at the same place in the window. The size follows the angle at which the board will rest, which is the
    // same before and after an automatic turn, so it does not change while the board turns.
    // For a scene the centre moves to the action and the camera comes closer.
    let around = Quat::from_rotation_y(v.yaw + v.focus_yaw * aim);
    let rotation = around * Quat::from_rotation_x(-pitch);
    let shake = rotation * vec3((v.shake * 31.0).sin(), (v.shake * 43.0).sin(), 0.0) * 0.05 * v.shake * v.shake;
    // Hats, jumps and magic need room above the fighters.
    let middle = v.focus_at * 0.9 + Vec3::Y * (0.5 + v.lift);
    let closer = 1.0 - 0.52 * near - 0.12 * (v.focus - 1.0).max(0.0);
    let translation = middle * aim + around * eye * closer + shake;
    let (mut t, mut p, mut c, room) = camera.into_inner();
    // The lamps in the room come along, too.
    let turned = Quat::from_rotation_y(v.yaw);
    if let Some(mut room) = room.filter(|r| r.rotation != turned) {
        room.rotation = turned;
    }
    t.set_if_neq(Transform { translation, rotation, ..default() });
    let fitting = shadows(translation.length());
    if (reach.minimum_distance - fitting.minimum_distance).abs() > 0.1 {
        *reach = fitting;
    }
    if let Projection::Perspective(p) = &mut *p {
        (p.fov, p.near, p.far) = (fov, 1.0, 200.0);
    }
    if let (Some(k), Some(full)) = (c.target_scaling_factor(), c.physical_target_size()) {
        let area = (v.area.size() * k).as_uvec2();
        if area.x > 0 && area.y > 0 {
            // The picture is composed for the free area and continues in all directions to the edges of the window.
            c.sub_camera_view = Some(SubCameraView { full_size: area, offset: -v.area.min * k, size: full });
        }
    }
    if busy {
        redraw.write(RequestRedraw);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_board_left_at_an_angle_is_not_cut_off() {
        for tilt in [0.0f32, 0.3, 0.7, 1.0] {
            for aspect in [0.6, 1.0, 1.4, 2.2] {
                let (pitch, fov) = ((90.0 - 50.0 * tilt).to_radians(), (9.0 + 23.0 * tilt).to_radians());
                let eye = fit(pitch, fov, aspect, tilt);
                for yaw in (0..24).map(|i| i as f32 * PI / 12.0) {
                    let k = room(eye, pitch, fov, aspect, tilt, yaw);
                    assert!((1.0..1.8).contains(&k) && (yaw != 0.0 || k < 1.01), "{k} at {yaw}");
                    let ty = (fov / 2.0).tan();
                    for p in outline(tilt) {
                        let q = Quat::from_rotation_x(pitch) * (Quat::from_rotation_y(-yaw) * p - eye * k);
                        let at = vec2(q.x / (-q.z * ty * aspect), q.y / (-q.z * ty));
                        assert!(at.abs().max_element() < 1.02, "tilt {tilt}, aspect {aspect}, yaw {yaw}: {at}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_centre_of_the_board_stays_in_place_while_it_turns() {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<View>().add_message::<RequestRedraw>().add_systems(Update, animate);
        let camera =
            app.world_mut().spawn((BoardCamera, Transform::default(), Projection::default(), Camera::default())).id();
        app.world_mut().spawn(DirectionalLight::default());
        for (tilt, yaw) in [(0.0, 0.0), (1.0, 0.0), (0.0, 0.7), (1.0, 0.7)] {
            let mut view = app.world_mut().resource_mut::<View>();
            (view.tilt, view.tilt_to, view.area) = (tilt, tilt, Rect::new(0.0, 120.0, 840.0, 730.0));
            (view.yaw, view.yaw_to) = (yaw, yaw);
            let step = |app: &mut App| {
                app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(16));
                app.update();
                let t = app.world().get::<Transform>(camera).unwrap();
                // The centre of the board as the camera sees it, and how fast the board turns.
                (t.rotation.inverse() * -t.translation, app.world().resource::<View>().yaw)
            };
            let (centre, mut yaw) = step(&mut app);
            app.world_mut().resource_mut::<View>().turn_around();
            let mut speeds = vec![];
            for _ in 0..70 {
                let (now, turned) = step(&mut app);
                assert!(now.distance(centre) < 0.001 * centre.length(), "the centre moved from {centre} to {now}");
                speeds.push(turned - yaw);
                yaw = turned;
            }
            let top = speeds.iter().copied().fold(0.0, f32::max);
            assert!(speeds[0] < top * 0.2 && speeds.iter().all(|s| *s >= 0.0) && speeds[69] == 0.0, "{speeds:?}");
        }
    }

    #[test]
    fn players_sit_down_on_their_side() {
        for start in [0.0, 0.4, -0.7, PI, 3.0, 5.0 * PI + 0.2, -3.0 * PI] {
            for side in Side::ALL {
                let mut v = View { yaw_to: start, ..View::default() };
                v.sit(side);
                assert!(
                    v.near() == side && (v.yaw_to.cos().abs() - 1.0).abs() < 1e-4,
                    "{start} {side:?}: {}",
                    v.yaw_to
                );
                assert!((v.yaw_to - start).abs() < 1.6 * PI);
                let seat = v.yaw_to;
                v.sit(side);
                assert_eq!(v.yaw_to, seat);
            }
        }
    }
}
