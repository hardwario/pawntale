// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Effects and music, all made in code. They play in a thread of their own, and the sound device is open only while
//! something sounds, so a quiet game costs no power.
use std::{
    collections::HashMap,
    f32::consts::TAU,
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use bevy::{prelude::*, time::Real};
use pawntale_core::{
    Step,
    shakmaty::{Position, Role, Square},
};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source, buffer::SamplesBuffer, cpal::StreamError};

use crate::{
    camera::View,
    drama::Theatre,
    music::{Dice, Music, RATE, Room},
    table::{Purpose, Seat, Table},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sound {
    /// A piece is picked up, or put back where it was.
    Lift,
    Move,
    Capture,
    /// King and rook, one after the other.
    Castle,
    Promote,
    Check,
    /// A game begins.
    Start,
    Win,
    Lose,
    Draw,
    /// Little time is left.
    Hurry,
    /// A message, an invitation or an offer.
    Message,
    /// The board turns around.
    Turn,
    // The scenes
    Puff,
    Knife,
    Sword,
    Axe,
    Kick,
    Bolt,
    Hit,
    Thud,
    Magic,
    Stars,
    Crown,
    Confetti,
    // Only in the cinema
    Chop,
    Rumble,
    Thunder,
    Freeze,
    Shatter,
    Fire,
}

impl Sound {
    /// Bells and chimes have a pitch, so they follow the key of the music.
    fn sings(self) -> bool {
        use Sound::*;
        matches!(self, Promote | Check | Start | Win | Lose | Draw | Message | Magic | Stars | Confetti)
    }

    /// Wood never sounds the same twice.
    fn varies(self) -> bool {
        use Sound::*;
        matches!(self, Lift | Move | Capture | Castle | Knife | Sword | Axe | Kick | Hit | Thud | Puff | Chop | Thunder)
    }
}

/// The music stays in the background. At its usual volume, a move is about 15 dB louder.
const MUSIC: f32 = 0.25;
/// How long the sound device stays open after the last sound.
const KEEP_OPEN: Duration = Duration::from_secs(8);
/// While music plays, how often we look whether its device is still there.
const LOOK: Duration = Duration::from_secs(2);

enum Order {
    /// How high (1 is normal), how far to the right (-1 to 1), how loud.
    Play(Sound, f32, f32, f32),
    /// How loud the music should be. Zero ends it.
    Music(f32),
}

#[derive(Resource)]
pub struct Sounds {
    /// From 0 to 1. Zero is off.
    effects: f32,
    music: f32,
    to: Option<Sender<Order>>,
}

impl Default for Sounds {
    /// Silent until `start`.
    fn default() -> Self {
        Self { effects: 0.0, music: 0.0, to: None }
    }
}

impl Sounds {
    pub fn start() -> Self {
        let (to, from) = channel();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_nanos());
        let work = move || {
            let mut stage = Stage::new(seed);
            loop {
                let order = match stage.patience() {
                    None => from.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    Some(wait) => from.recv_timeout(wait),
                };
                match order {
                    Ok(order) => stage.obey(order),
                    Err(RecvTimeoutError::Timeout) => stage.rest(),
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        };
        let started = thread::Builder::new().name("sound".into()).spawn(work);
        Self { to: started.is_ok().then_some(to), ..Self::default() }
    }

    /// Takes over what the settings say. The ear hears loudness in steps of a factor, so the numbers are squared.
    pub fn set(&mut self, effects: f32, music: f32) {
        self.effects = effects * effects;
        let music = MUSIC * music * music;
        if (self.music - music).abs() > 0.0005 {
            self.music = music;
            if let Some(to) = &self.to {
                let _ = to.send(Order::Music(music));
            }
        }
    }

    pub fn play(&self, sound: Sound) {
        self.play_at(sound, 1.0, 0.0);
    }

    /// `side` goes from -1 (left) to 1 (right).
    pub fn play_at(&self, sound: Sound, pitch: f32, side: f32) {
        if let Some(to) = self.to.as_ref().filter(|_| self.effects > 0.0) {
            let _ = to.send(Order::Play(sound, pitch, side, self.effects));
        }
    }
}

/// Everything that belongs to the sound device.
struct Stage {
    made: HashMap<Sound, Vec<f32>>,
    dice: Dice,
    device: Option<MixerDeviceSink>,
    /// The device has gone, for example because somebody pulled the headphones out.
    broken: Arc<AtomicBool>,
    wanted: f32,
    music: Option<Arc<Wish>>,
}

/// What the music should do. It looks here while it plays.
struct Wish {
    loud: AtomicU32,
    /// In which key it is, in half-tones above C.
    key: AtomicI32,
}

impl Stage {
    fn new(seed: u32) -> Self {
        Self {
            made: HashMap::new(),
            dice: Dice::new(seed),
            device: None,
            broken: Arc::default(),
            wanted: 0.0,
            music: None,
        }
    }

    /// How long to wait for the next order. None is forever.
    fn patience(&self) -> Option<Duration> {
        match (self.wanted > 0.0, &self.device) {
            (true, _) => Some(LOOK),
            (false, Some(_)) => Some(KEEP_OPEN),
            (false, None) => None,
        }
    }

    fn open(&mut self) {
        if self.broken.swap(false, Relaxed) {
            (self.device, self.music) = (None, None);
        }
        if self.device.is_none() {
            let broken = self.broken.clone();
            let failed = move |e: StreamError| {
                // A gap in the sound is no reason to start again.
                if !matches!(e, StreamError::BufferUnderrun) {
                    broken.store(true, Relaxed);
                }
            };
            // A computer without a sound device is no reason to complain.
            let usual = DeviceSinkBuilder::from_default_device();
            let usual = usual.and_then(|d| d.with_error_callback(failed).open_sink_or_fallback());
            self.device = usual.or_else(|_| DeviceSinkBuilder::open_default_sink()).ok();
            if let Some(device) = &mut self.device {
                device.log_on_drop(false);
            }
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Play(sound, pitch, side, loud) => {
                self.open();
                let key = self.music.as_ref().filter(|_| self.wanted > 0.0).map_or(0, |m| m.key.load(Relaxed));
                let mut pitch = pitch * if sound.sings() { in_key(key) } else { 1.0 };
                let mut loud = loud;
                if sound.varies() {
                    pitch *= self.dice.between(0.96, 1.04);
                    loud *= self.dice.between(0.85, 1.0);
                }
                let samples = self.made.entry(sound).or_insert_with(|| make(sound));
                let sides = [loud * (1.0 - side.max(0.0)), loud * (1.0 + side.min(0.0))];
                let samples: Vec<f32> =
                    samples.iter().zip(sides.into_iter().cycle()).map(|(s, side)| s * side).collect();
                // Played faster, it sounds higher.
                let rate = NonZero::new((RATE as f32 * pitch) as u32).unwrap_or(rate());
                if let Some(device) = &self.device {
                    device.mixer().add(SamplesBuffer::new(TWO, rate, samples));
                }
            }
            Order::Music(loud) => {
                self.wanted = loud;
                self.keep_music();
            }
        }
    }

    /// Starts the music if there should be some, and tells it how loud to be.
    fn keep_music(&mut self) {
        // Music that has faded away is gone. Only we still hold its wish then.
        self.music.take_if(|m| Arc::strong_count(m) == 1);
        if self.wanted > 0.0 {
            self.open();
            if let (None, Some(device)) = (&self.music, &self.device) {
                let wish = Arc::new(Wish { loud: AtomicU32::new(0), key: AtomicI32::new(0) });
                let seed = (self.dice.roll() * 1e9) as u32;
                device.mixer().add(Playing::new(Music::new(seed), wish.clone()));
                self.music = Some(wish);
            }
        }
        if let Some(m) = &self.music {
            m.loud.store(self.wanted.to_bits(), Relaxed);
        }
    }

    /// Nothing was asked for in a while.
    fn rest(&mut self) {
        if self.wanted > 0.0 {
            self.keep_music();
        } else {
            (self.device, self.music) = (None, None);
        }
    }
}

const TWO: NonZero<u16> = NonZero::new(2).expect("not zero");

fn rate() -> NonZero<u32> {
    NonZero::new(RATE).expect("not zero")
}

/// The effects are written in C. This brings them to the key of the music, up or down, whichever is closer.
fn in_key(key: i32) -> f32 {
    2f32.powf((key + 6).rem_euclid(12) as f32 / 12.0 - 0.5)
}

/// Music on its way to the loudspeakers.
struct Playing {
    music: Music,
    wish: Arc<Wish>,
    loud: f32,
    wanted: f32,
    right: Option<f32>,
    count: u32,
}

impl Playing {
    fn new(music: Music, wish: Arc<Wish>) -> Self {
        Self { music, wish, loud: 0.0, wanted: 0.0, right: None, count: 0 }
    }
}

impl Iterator for Playing {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        if self.count == 0 {
            self.wanted = f32::from_bits(self.wish.loud.load(Relaxed));
            self.wish.key.store(self.music.key(), Relaxed);
            if self.wanted == 0.0 && self.loud < 0.0001 && self.music.has_begun() {
                // From now on every time, because the change of the sample rate does not notice a single end.
                return None;
            }
            self.count = 256;
        }
        self.count -= 1;
        // It comes within two seconds and goes within one.
        let seconds = if self.wanted > self.loud { 0.7 } else { 0.3 };
        self.loud += (self.wanted - self.loud) / (seconds * RATE as f32);
        let [left, right] = self.music.next();
        self.right = Some(right * self.loud);
        Some(left * self.loud)
    }
}

impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        TWO
    }

    fn sample_rate(&self) -> NonZero<u32> {
        rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// What was there when we last looked, to hear the difference.
#[derive(Default, Clone, Copy)]
pub struct Before {
    round: u32,
    at: usize,
    over: bool,
    held: bool,
    turning: bool,
}

/// Sounds for moves, for the board, and for the start and the end of a game.
pub fn noises(
    time: Res<Time<Real>>,
    table: Res<Table>,
    view: Res<View>,
    sounds: Res<Sounds>,
    theatre: Res<Theatre>,
    mut last: Local<Before>,
    mut warned: Local<u64>,
) {
    let now = Before {
        round: table.round,
        at: table.at,
        over: table.game.is_over() && !theatre.busy(),
        held: table.selected.is_some() || table.premove.is_some() || table.promoting.is_some(),
        turning: (view.yaw_to - view.yaw).abs() > 1.0,
    };
    let before = std::mem::replace(&mut *last, now);
    if before.round != now.round || table.purpose == Purpose::Show {
        *warned = 0;
        if table.purpose == Purpose::Play && table.live() && !now.over {
            sounds.play(Sound::Start);
        }
        return;
    }
    // Sounds come from the side of the board where something happens.
    let side = |s: Square| (f32::from(u8::from(s.file())) - 3.5) / 3.5 * 0.45 * view.yaw.cos();
    if before.at != now.at {
        let next = |_: &&Step| table.tree().node(now.at).parent == Some(before.at);
        if let Some(step) = table.tree().step(now.at).filter(next) {
            let sound = match () {
                () if step.promotion.is_some() => Sound::Promote,
                () if table.tree().position(now.at).is_check() => Sound::Check,
                () if step.captured.is_some() && !theatre.playing() => Sound::Capture,
                () if step.mv.is_castle() => Sound::Castle,
                () => Sound::Move,
            };
            // Large pieces are heavy.
            let pitch = match step.role {
                Role::Pawn => 1.12,
                Role::Knight | Role::Bishop => 1.03,
                Role::Rook => 0.97,
                Role::Queen => 0.92,
                Role::King => 0.88,
            };
            let pitch = if matches!(sound, Sound::Move | Sound::Capture) { pitch } else { 1.0 };
            sounds.play_at(sound, pitch, side(step.to));
        }
    } else if before.held != now.held {
        sounds.play_at(Sound::Lift, if now.held { 1.0 } else { 0.85 }, table.selected.map_or(0.0, side));
    }
    if now.turning && !before.turning && !view.calm {
        sounds.play(Sound::Turn);
    }
    if now.over && !before.over && table.purpose == Purpose::Play {
        let winner = table.game.ending().and_then(|e| e.winner);
        sounds.play(match winner {
            None => Sound::Draw,
            Some(side) if table.seat(side) == Seat::Here => Sound::Win,
            Some(_) => Sound::Lose,
        });
    }
    // The last ten seconds of somebody at this computer tick.
    let left = table.clock.running().filter(|&s| table.seat(s) == Seat::Here);
    if let Some(left) = left.and_then(|s| table.clock.left(s, time.elapsed())) {
        let s = left.as_secs();
        if s < 10 && *warned != s + 1 && !left.is_zero() {
            *warned = s + 1;
            sounds.play(Sound::Hurry);
        }
    }
}

/// Adds sounds on top of each other.
struct Mix(Vec<f32>);

const BELL: &[(f32, f32)] = &[(1.0, 1.0), (2.0, 0.35), (3.01, 0.15)];
/// Softer than a bell: a wooden bar with a tube below it.
const BAR: &[(f32, f32)] = &[(1.0, 1.0), (3.93, 0.16), (9.2, 0.03)];
const METAL: &[(f32, f32)] = &[(1.0, 0.7), (1.58, 0.5), (2.24, 0.4), (2.92, 0.3), (4.1, 0.2)];
/// How a wooden board sounds when a piece touches it: pitch, loudness, and how fast that part is gone.
const BOARD: [(f32, f32, f32); 6] = [
    (172.0, 0.9, 40.0),
    (291.0, 0.7, 52.0),
    (463.0, 0.5, 66.0),
    (828.0, 0.36, 100.0),
    (1410.0, 0.24, 150.0),
    (2260.0, 0.12, 230.0),
];

impl Mix {
    fn new(seconds: f32) -> Self {
        Self(vec![0.0; (seconds * RATE as f32) as usize])
    }

    fn add(&mut self, from: f32, voice: impl Fn(f32) -> f32) {
        let start = (from * RATE as f32) as usize;
        for (i, s) in self.0.iter_mut().skip(start).enumerate() {
            *s += voice(i as f32 / RATE as f32);
        }
    }

    /// A tone that starts at once and fades away. `parts` are its overtones: how many times higher, how loud.
    fn tone(&mut self, from: f32, pitch: f32, fade: f32, loud: f32, parts: &[(f32, f32)]) {
        self.add(from, |t| {
            let start = (t * 400.0).min(1.0);
            parts.iter().map(|&(k, v)| v * (-t * fade * k.sqrt()).exp() * (TAU * pitch * k * t).sin()).sum::<f32>()
                * loud
                * start
        });
    }

    /// A piece with felt below it is put on the board. A large one has a small `pitch`.
    fn wood(&mut self, from: f32, pitch: f32, loud: f32) {
        self.add(from, |t| {
            let parts = BOARD.iter().map(|&(hz, v, fade)| v * (-t * fade).exp() * (TAU * hz * pitch * t).sin());
            parts.sum::<f32>() * loud * (t * 1500.0).min(1.0)
        });
        self.noise(from, loud * 0.45, |t| (0.3, (-t * 300.0).exp()));
    }

    /// Two pieces touch each other.
    fn clack(&mut self, from: f32, loud: f32) {
        for (hz, v, fade) in [(1180.0, 0.6, 95.0), (1930.0, 0.45, 120.0), (3150.0, 0.25, 170.0)] {
            self.tone(from, hz, fade, v * loud, &[(1.0, 1.0)]);
        }
        self.noise(from, loud * 0.4, |t| (0.5, (-t * 420.0).exp()));
    }

    /// Hiss. The function tells how bright it is (0 to 1) and how loud after `t` seconds.
    fn noise(&mut self, from: f32, loud: f32, shape: impl Fn(f32) -> (f32, f32)) {
        let start = (from * RATE as f32) as usize;
        let (mut dice, mut low) = (Dice::new(0x2545_F491), 0.0);
        for (i, s) in self.0.iter_mut().skip(start).enumerate() {
            let (bright, volume) = shape(i as f32 / RATE as f32);
            low += (dice.between(-1.0, 1.0) - low) * bright;
            *s += low * volume * loud;
        }
    }

    /// A deep blow, `hz` low.
    fn blow(&mut self, from: f32, hz: f32, fade: f32, loud: f32) {
        self.add(from, |t| {
            (TAU * (hz * t + 5.0 * (1.0 - (-t * 28.0).exp()) * hz / 60.0)).sin() * (-t * fade).exp() * loud
        });
    }

    /// Puts the sound into a room, left and right one after the other. Never too loud, and without a click at the end.
    fn done(mut self, room: Option<(f32, f32)>) -> Vec<f32> {
        let (seconds, share) = room.unwrap_or((0.4, 0.16));
        let tail = (seconds * 0.8 * RATE as f32) as usize;
        self.0.extend(std::iter::repeat_n(0.0, tail));
        let n = self.0.len();
        let mut room = Room::new(0.32, seconds, 0.5);
        let both = self.0.iter().enumerate().flat_map(|(i, s)| {
            let end = ((n - i) as f32 / 900.0).min(1.0);
            room.answer([*s, *s]).map(|echo| ((s + echo * share) * 0.55).tanh() * end)
        });
        both.collect()
    }
}

fn hill(t: f32, length: f32) -> f32 {
    (t / length * TAU / 2.0).sin().max(0.0) * f32::from(t < length)
}

// The tones of the chimes.
const G3: f32 = 196.0;
const C4: f32 = 261.6;
const E4: f32 = 329.6;
const G4: f32 = 392.0;
const A4: f32 = 440.0;
const C5: f32 = 523.3;
const D5: f32 = 587.3;
const E5: f32 = 659.3;
const G5: f32 = 784.0;
const A5: f32 = 880.0;
const C6: f32 = 1046.5;
const D6: f32 = 1174.7;
const E6: f32 = 1318.5;
const G6: f32 = 1568.0;

/// Left and right, one after the other.
fn make(sound: Sound) -> Vec<f32> {
    let mut m;
    let mut room = None;
    match sound {
        Sound::Lift => {
            m = Mix::new(0.12);
            m.wood(0.0, 1.35, 0.16);
            m.noise(0.0, 0.10, |t| (0.18, hill(t, 0.07)));
        }
        Sound::Move => {
            m = Mix::new(0.25);
            m.wood(0.0, 1.0, 0.75);
            // It settles.
            m.wood(0.052, 1.12, 0.16);
        }
        Sound::Capture => {
            m = Mix::new(0.4);
            m.clack(0.0, 0.7);
            m.wood(0.075, 0.9, 0.95);
            m.wood(0.135, 1.1, 0.18);
        }
        Sound::Castle => {
            m = Mix::new(0.5);
            m.wood(0.0, 0.88, 0.75);
            m.noise(0.05, 0.16, |t| (0.12, hill(t, 0.15)));
            m.wood(0.2, 0.96, 0.8);
        }
        Sound::Promote => {
            m = Mix::new(1.5);
            m.wood(0.0, 0.9, 0.7);
            for (i, hz) in [C5, E5, G5, C6, E6].into_iter().enumerate() {
                m.tone(0.08 + i as f32 * 0.075, hz, 4.5, 0.2, BELL);
            }
            room = Some((1.6, 0.5));
        }
        Sound::Check => {
            m = Mix::new(0.8);
            m.wood(0.0, 1.0, 0.7);
            m.tone(0.05, G5, 7.0, 0.26, BELL);
            m.tone(0.05, D6, 8.0, 0.15, BELL);
            room = Some((1.0, 0.35));
        }
        Sound::Start => {
            m = Mix::new(1.2);
            m.tone(0.0, G4, 4.0, 0.3, BAR);
            m.tone(0.17, C5, 3.5, 0.32, BAR);
            room = Some((1.4, 0.5));
        }
        Sound::Win => {
            m = Mix::new(2.4);
            m.tone(0.0, C4, 1.8, 0.3, BELL);
            for (i, hz) in [G4, C5, E5, G5, C6].into_iter().enumerate() {
                m.tone(i as f32 * 0.12, hz, 2.6, 0.27, BELL);
            }
            m.tone(0.62, E6, 3.2, 0.12, BELL);
            room = Some((2.2, 0.6));
        }
        // Kind, not mocking. Children lose too.
        Sound::Lose => {
            m = Mix::new(2.2);
            for (i, hz) in [A4, G4, E4, C4].into_iter().enumerate() {
                m.tone(i as f32 * 0.22, hz, 2.6, 0.3, BAR);
            }
            m.tone(0.66, G3, 1.8, 0.22, BAR);
            room = Some((2.0, 0.6));
        }
        Sound::Draw => {
            m = Mix::new(1.9);
            m.tone(0.0, G4, 2.8, 0.3, BAR);
            m.tone(0.24, D5, 2.8, 0.26, BAR);
            m.tone(0.48, G4, 2.4, 0.3, BAR);
            room = Some((1.8, 0.6));
        }
        Sound::Hurry => {
            m = Mix::new(0.12);
            m.clack(0.0, 0.32);
        }
        Sound::Message => {
            m = Mix::new(0.6);
            m.tone(0.0, E5, 10.0, 0.32, BAR);
            m.tone(0.1, A5, 8.0, 0.32, BAR);
            room = Some((0.8, 0.35));
        }
        Sound::Turn => {
            m = Mix::new(0.95);
            m.noise(0.0, 0.7, |t| (0.02 + 0.05 * hill(t, 0.9), hill(t, 0.9)));
        }
        Sound::Puff => {
            m = Mix::new(0.4);
            m.noise(0.0, 1.0, |t| (0.12, (t * 60.0).min(1.0) * (-t * 13.0).exp()));
            m.blow(0.0, 90.0, 24.0, 0.2);
        }
        Sound::Knife => {
            m = Mix::new(0.2);
            m.noise(0.0, 1.0, |t| (0.2 + 0.5 * hill(t, 0.15), hill(t, 0.15)));
        }
        Sound::Sword => {
            m = Mix::new(0.9);
            m.noise(0.0, 1.1, |t| (0.10 + 0.4 * hill(t, 0.24), hill(t, 0.24)));
            m.tone(0.1, 1870.0, 7.0, 0.10, METAL);
            m.tone(0.1, 1893.0, 7.5, 0.08, METAL);
        }
        Sound::Axe => {
            m = Mix::new(0.65);
            // Around twice.
            for (at, loud) in [(0.0, 0.9), (0.27, 1.4)] {
                m.noise(at, loud, |t| (0.04 + 0.13 * hill(t, 0.3), hill(t, 0.3)));
            }
        }
        Sound::Kick => {
            m = Mix::new(0.3);
            m.noise(0.0, 1.0, |t| (0.06 + 0.1 * hill(t, 0.2), hill(t, 0.2)));
        }
        Sound::Bolt => {
            m = Mix::new(0.5);
            m.add(0.0, |t| 0.3 * hill(t, 0.36) * (TAU * (300.0 * t + 1500.0 * t * t)).sin());
            m.noise(0.0, 0.8, |t| (0.15 + 0.4 * hill(t, 0.36), hill(t, 0.36)));
            room = Some((0.9, 0.4));
        }
        Sound::Hit => {
            m = Mix::new(0.45);
            m.blow(0.0, 66.0, 13.0, 1.0);
            m.noise(0.0, 1.2, |t| (0.35, (-t * 32.0).exp()));
            m.wood(0.0, 0.7, 0.8);
        }
        Sound::Thud => {
            m = Mix::new(0.5);
            m.blow(0.0, 52.0, 11.0, 1.0);
            m.tone(0.0, 510.0, 22.0, 0.16, METAL);
            m.tone(0.11, 640.0, 26.0, 0.09, METAL);
        }
        Sound::Magic => {
            m = Mix::new(1.0);
            for (i, hz) in [C6, D6, E6, G6, C6 * 2.0, D6 * 2.0, E6 * 2.0].into_iter().enumerate() {
                m.tone(i as f32 * 0.05, hz, 7.0, 0.13, BELL);
            }
            room = Some((1.5, 0.6));
        }
        // Birds around the head.
        Sound::Stars => {
            m = Mix::new(1.1);
            for (i, hz) in [E6, G6, D6, G6, E6, G6].into_iter().enumerate() {
                m.tone(i as f32 * 0.14, hz, 13.0, 0.12, BAR);
            }
            room = Some((0.9, 0.4));
        }
        Sound::Crown => {
            m = Mix::new(1.3);
            for (at, loud) in [(0.36, 0.4), (0.8, 0.28), (1.04, 0.16), (1.16, 0.09)] {
                m.tone(at, 1250.0, 8.0, loud, METAL);
                m.wood(at, 1.3, loud * 0.5);
            }
        }
        Sound::Confetti => {
            m = Mix::new(1.0);
            m.noise(0.0, 1.0, |t| (0.4, (-t * 40.0).exp()));
            m.blow(0.0, 160.0, 30.0, 0.5);
            for (i, hz) in [G6, C6 * 2.0, E6 * 2.0, D6 * 2.0, G6 * 2.0].into_iter().enumerate() {
                m.tone(0.06 + i as f32 * 0.06, hz, 14.0, 0.07, BELL);
            }
            room = Some((1.2, 0.5));
        }
        // An edge, something heavy, and something wet.
        Sound::Chop => {
            m = Mix::new(0.5);
            m.noise(0.0, 0.9, |t| (0.7, (-t * 90.0).exp()));
            m.blow(0.004, 88.0, 18.0, 0.9);
            m.noise(0.02, 1.1, |t| (0.1 + 0.12 * (t * 60.0).sin().abs(), hill(t, 0.16)));
            m.noise(0.16, 0.5, |t| (0.12, hill(t, 0.2) * (0.5 + 0.5 * (t * 130.0).sin())));
        }
        Sound::Rumble => {
            m = Mix::new(1.9);
            m.noise(0.0, 5.0, |t| (0.012, hill(t, 1.9) * (0.7 + 0.3 * (t * 21.0).sin() * (t * 8.0).cos())));
            m.add(0.0, |t| 0.3 * hill(t, 1.9) * (TAU * 38.0 * t + 2.0 * (t * 9.0).sin()).sin());
            room = Some((1.6, 0.4));
        }
        Sound::Thunder => {
            m = Mix::new(2.2);
            // It cracks a few times, and then it rolls away.
            for (at, loud) in [(0.0, 1.3), (0.035, 0.8), (0.09, 0.9), (0.17, 0.5)] {
                m.noise(at, loud, |t| (0.75, (-t * 55.0).exp()));
            }
            m.blow(0.0, 46.0, 5.0, 0.9);
            m.noise(0.05, 5.0, |t| (0.02, (-t * 2.1).exp() * (0.6 + 0.4 * (t * 17.0).sin() * (t * 5.0).cos())));
            room = Some((2.4, 0.5));
        }
        // Ice that grows: small cracks, more and more of them and higher and higher.
        Sound::Freeze => {
            m = Mix::new(1.2);
            let mut dice = Dice::new(0x1CE);
            for i in 0..44 {
                let k = (i as f32 / 44.0).sqrt();
                m.tone(k, 1500.0 + 3600.0 * k * dice.between(0.6, 1.0), 45.0, 0.05 + 0.05 * k, METAL);
            }
            m.noise(0.0, 0.35, |t| (0.3 + 0.4 * t, hill(t, 1.2)));
            room = Some((1.2, 0.5));
        }
        Sound::Shatter => {
            m = Mix::new(1.5);
            m.noise(0.0, 1.0, |t| (0.85, (-t * 26.0).exp()));
            m.blow(0.0, 120.0, 26.0, 0.6);
            let mut dice = Dice::new(0x61A55);
            for i in 0..60 {
                let k = i as f32 / 60.0;
                let at = k * k * 1.1 + dice.between(0.0, 0.03);
                m.tone(at, dice.between(1900.0, 6200.0), dice.between(18.0, 42.0), 0.13 * (1.0 - 0.75 * k), METAL);
            }
            room = Some((1.3, 0.45));
        }
        Sound::Fire => {
            m = Mix::new(2.0);
            m.noise(0.0, 1.7, |t| (0.06 + 0.06 * (-t * 3.0).exp(), (t * 9.0).min(1.0) * (-t * 1.6).exp()));
            m.blow(0.0, 55.0, 6.0, 0.5);
            let mut dice = Dice::new(0xF12E);
            for _ in 0..34 {
                let (at, loud) = (dice.between(0.05, 1.7), dice.between(0.1, 0.4));
                m.noise(at, loud, |t| (0.8, (-t * 260.0).exp()));
            }
        }
    }
    // As loud as they seem to the ear, measured: a swing is quieter than the hit that follows, and nothing startles.
    let loud = match sound {
        Sound::Knife | Sound::Sword | Sound::Bolt => 0.5,
        Sound::Axe | Sound::Win => 0.6,
        Sound::Crown | Sound::Start | Sound::Lose | Sound::Draw => 0.72,
        Sound::Check | Sound::Promote | Sound::Message | Sound::Kick => 0.8,
        Sound::Stars => 1.6,
        _ => 1.0,
    };
    m.0.iter_mut().for_each(|s| *s *= loud);
    m.done(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Sound; 31] = {
        use Sound::*;
        [
            Lift, Move, Capture, Castle, Promote, Check, Start, Win, Lose, Draw, Hurry, Message, Turn, Puff, Knife,
            Sword, Axe, Kick, Bolt, Hit, Thud, Magic, Stars, Crown, Confetti, Chop, Rumble, Thunder, Freeze, Shatter,
            Fire,
        ]
    };

    #[test]
    fn all_sounds_are_audible_and_never_too_loud() {
        for s in ALL {
            let samples = make(s);
            let top = samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!((0.05..0.95).contains(&top), "{s:?} has a volume of {top}");
            assert!(samples.len().is_multiple_of(2) && samples.iter().all(|x| x.is_finite()), "{s:?}");
            assert!(samples.last().unwrap().abs() < 0.01, "{s:?} ends with a click");
        }
    }

    #[test]
    fn everything_on_the_board_has_its_own_sound() {
        let (to, orders) = channel();
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<Table>()
            .init_resource::<View>()
            .init_resource::<Theatre>()
            .insert_resource(Sounds { effects: 1.0, music: 0.0, to: Some(to) })
            .add_systems(Update, noises);
        let heard = |app: &mut App| {
            app.update();
            let all = orders.try_iter().filter_map(|o| match o {
                Order::Play(sound, _, side, _) => Some((sound, side)),
                Order::Music(_) => None,
            });
            all.collect::<Vec<_>>()
        };
        let only = |heard: Vec<(Sound, f32)>| heard.into_iter().map(|h| h.0).collect::<Vec<_>>();
        let start = |app: &mut App, fen: &str, seats| {
            let start = pawntale_core::Start::from_fen(fen, false).expect("a position");
            app.world_mut().resource_mut::<Table>().start(start, None, Default::default(), seats);
        };
        let play = |app: &mut App, san: &str| {
            let mut t = app.world_mut().resource_mut::<Table>();
            let mv = t.tree().read_move(t.at, san).expect("a move");
            t.play(mv, Duration::ZERO);
        };
        assert_eq!(heard(&mut app), [], "the board on the first screen is silent");
        start(&mut app, "r3k2r/1P5p/8/8/8/8/P6P/R3K2R w KQkq - 0 1", [Seat::Here; 2]);
        assert_eq!(only(heard(&mut app)), [Sound::Start]);
        assert!(app.world_mut().resource_mut::<Table>().grab(Square::A2));
        assert!(matches!(heard(&mut app)[..], [(Sound::Lift, side)] if side < 0.0), "it is on the left");
        play(&mut app, "a4");
        assert_eq!(only(heard(&mut app)), [Sound::Move]);
        app.world_mut().resource_mut::<View>().yaw = std::f32::consts::PI;
        app.world_mut().resource_mut::<View>().yaw_to = std::f32::consts::PI;
        play(&mut app, "h5");
        assert!(matches!(heard(&mut app)[..], [(Sound::Move, side)] if side < 0.0), "Black sees it on the left");
        for (san, sound) in
            [("O-O", Sound::Castle), ("Rxa4", Sound::Capture), ("b8=N", Sound::Promote), ("Rg4+", Sound::Check)]
        {
            play(&mut app, san);
            assert_eq!(only(heard(&mut app)), [sound], "{san}");
        }
        app.world_mut().resource_mut::<View>().yaw_to = 0.0;
        assert_eq!(only(heard(&mut app)), [Sound::Turn]);
        assert_eq!(heard(&mut app), [], "nothing new");
        let mate = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
        for (seats, sound) in [
            ([Seat::Here, Seat::Far], Sound::Win),
            ([Seat::Far, Seat::Here], Sound::Lose),
            ([Seat::Here; 2], Sound::Win),
        ] {
            start(&mut app, mate, seats);
            heard(&mut app);
            play(&mut app, "Ra8#");
            let mut all = only(heard(&mut app));
            all.extend(only(heard(&mut app)));
            assert!(all.contains(&sound) && all.contains(&Sound::Check), "{all:?} instead of {sound:?}");
        }
        start(&mut app, "k7/8/8/8/8/8/8/2Q4K w - - 0 1", [Seat::Here; 2]);
        heard(&mut app);
        play(&mut app, "Qc7");
        assert!(only(heard(&mut app)).contains(&Sound::Draw), "stalemate");
    }

    #[test]
    fn chimes_follow_the_key_of_the_music() {
        assert_eq!(in_key(0), 1.0);
        for (key, wanted) in [(2, 2), (5, 5), (10, -2), (7, -5)] {
            assert!((in_key(key) - 2f32.powf(wanted as f32 / 12.0)).abs() < 1e-5, "{key}");
        }
    }

    #[test]
    fn music_is_quiet_even_and_never_ends_by_itself() {
        let wish = Arc::new(Wish { loud: AtomicU32::new(1f32.to_bits()), key: AtomicI32::new(0) });
        let mut playing = Playing::new(Music::new(5), wish.clone());
        let second = 2 * RATE as usize;
        playing.by_ref().take(20 * second).for_each(drop);
        for part in 0..6 {
            let samples: Vec<f32> = playing.by_ref().take(10 * second).collect();
            assert_eq!(samples.len(), 10 * second);
            let top = samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            let mean = (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
            assert!(top < 0.6 && (0.02..0.15).contains(&mean), "part {part}: {top}, {mean}");
        }
        // Switched off, it fades away and then stops.
        wish.loud.store(0f32.to_bits(), Relaxed);
        let rest = playing.by_ref().count() as f32 / second as f32;
        assert!((0.5..6.0).contains(&rest), "it went on for {rest} seconds");
        assert!((0..1000).all(|_| playing.next().is_none()), "it came back");
    }

    /// Needs a sound device, which the computers of GitHub do not have. It is almost silent.
    #[test]
    #[ignore = "needs a sound device"]
    fn the_device_is_open_only_while_something_sounds() {
        let wait = |seconds| thread::sleep(Duration::from_secs(seconds));
        let mut stage = Stage::new(1);
        assert_eq!(stage.patience(), None);
        stage.obey(Order::Music(0.004));
        stage.obey(Order::Play(Sound::Move, 1.0, 0.3, 0.004));
        wait(12);
        let music = Arc::downgrade(stage.music.as_ref().expect("music"));
        assert!(stage.device.is_some() && music.strong_count() == 2, "it plays");
        // Off and on again before it has faded away: it goes on.
        stage.obey(Order::Music(0.0));
        stage.obey(Order::Music(0.004));
        wait(1);
        assert_eq!(music.strong_count(), 2);
        stage.obey(Order::Music(0.0));
        assert_eq!(stage.patience(), Some(KEEP_OPEN));
        wait(4);
        assert_eq!(music.strong_count(), 1, "it has faded away");
        stage.rest();
        assert!(stage.device.is_none() && stage.patience().is_none());
        // Somebody pulls the headphones out while music plays.
        stage.obey(Order::Music(0.004));
        let first = Arc::downgrade(stage.music.as_ref().expect("music"));
        stage.broken.store(true, Relaxed);
        stage.rest();
        wait(1);
        assert!(first.upgrade().is_none() && stage.music.is_some_and(|m| Arc::strong_count(&m) == 2));
    }

    /// Writes everything into files for listening:
    /// `cargo test -p pawntale-app -- --ignored files_for_listening`, then look into target/sounds.
    #[test]
    #[ignore = "only makes files"]
    fn files_for_listening() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/sounds");
        std::fs::create_dir_all(&folder).unwrap();
        for s in ALL {
            let samples = make(s);
            let source = SamplesBuffer::new(TWO, rate(), samples);
            std::fs::write(folder.join(format!("{s:?}.wav").to_lowercase()), wav(source)).unwrap();
        }
        let wish = Arc::new(Wish { loud: AtomicU32::new(1f32.to_bits()), key: AtomicI32::new(0) });
        let music = Playing::new(Music::new(1), wish).take(2 * RATE as usize * 180);
        std::fs::write(folder.join("music.wav"), wav(music)).unwrap();
    }

    fn wav(samples: impl Iterator<Item = f32>) -> Vec<u8> {
        let data: Vec<u8> = samples.flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect();
        let size = data.len() as u32;
        let numbers = |n: &[u32]| n.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
        // 16 bytes about the format, no compression, two sides, 16 bits.
        let format = [16, 1 | 2 << 16, RATE, RATE * 4, 4 | 16 << 16];
        [b"RIFF", &numbers(&[36 + size])[..], b"WAVEfmt ", &numbers(&format), b"data", &numbers(&[size]), &data]
            .concat()
    }
}
