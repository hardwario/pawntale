// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quiet music for concentration, made up while it plays. Slow chords of strings, a few soft notes of a piano and a large
//! room. There is no beat and no tune to follow, because both draw attention, and it never repeats. The instruments are real:
//! `assets/music` has single tones of them.
use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
};

use bevy::log::warn;

use crate::{place, sound};

pub const RATE: u32 = 44_100;
/// Loudness changes in steps of so many samples. Everything in between is a straight line.
const BLOCK: usize = 64;

/// Numbers without a pattern. Good enough for music, and always the same for the same start.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// From 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[(self.roll() * from.len() as f32) as usize % from.len()]
    }
}

/// The tones of a chord as half-tones above the key. The first one is the bass.
type Chord = &'static [i32];

/// All chords come from one major scale, and each has a list of those that may follow. None of them wants to go anywhere,
/// which is what makes the music calm.
const CHORDS: &[(Chord, &[usize])] = &[
    (&[0, 4, 7, 11, 14], &[1, 2, 2, 4]),      // I, with a major seventh and a ninth
    (&[-3, 12, 16, 19, 23], &[2, 2, 0, 3]),   // vi
    (&[-7, 9, 12, 16, 19], &[0, 0, 1, 3, 5]), // IV
    (&[2, 5, 9, 12, 16], &[2, 0, 5]),         // ii
    (&[-8, 7, 11, 14, 19], &[1, 2, 2]),       // iii
    (&[-5, 12, 14, 17, 21], &[0, 1, 2]),      // V without its leading tone
];

/// The tones that fit all of these chords.
const PENTATONIC: [i32; 5] = [0, 2, 4, 7, 9];

/// One recorded tone: which one it is, and its samples, left and right in turn.
type Tone = (i32, Arc<Vec<i16>>);

/// The tones that were recorded, as keys of a piano. Those between them are played a little faster or slower.
const STRINGS: [i32; 9] = [50, 53, 56, 59, 62, 65, 68, 71, 74];
const BASS: [i32; 4] = [33, 37, 41, 45];
const PIANO: [i32; 7] = [60, 64, 68, 72, 76, 80, 84];

/// The names of all files with instruments.
pub fn files() -> impl Iterator<Item = String> {
    let names = |instrument, notes: &'static [i32]| notes.iter().map(move |n| format!("{instrument}-{n}.ogg"));
    names("strings", &STRINGS).chain(names("bass", &BASS)).chain(names("piano", &PIANO))
}

/// The musicians. A tone of the strings goes on for ever, because its end fits to its beginning.
struct Orchestra {
    strings: Vec<Tone>,
    bass: Vec<Tone>,
    piano: Vec<Tone>,
}

impl Orchestra {
    fn new() -> Self {
        let read = |instrument, notes: &[i32]| {
            let one = |note: &i32| {
                let file = place::assets().join(format!("music/{instrument}-{note}.ogg"));
                let samples = sound::read(&file).map_err(|why| warn!("an instrument is missing: {why}")).ok()?;
                Some((*note, Arc::new(samples)))
            };
            notes.iter().filter_map(one).collect()
        };
        Self { strings: read("strings", &STRINGS), bass: read("bass", &BASS), piano: read("piano", &PIANO) }
    }
}

/// One tone while it sounds.
struct Note {
    samples: Arc<Vec<i16>>,
    /// Where it is, and how far it goes with every step. Counted in pairs of samples.
    at: f64,
    step: f64,
    /// It starts again at its end.
    held: bool,
    sides: [f32; 2],
    /// Seconds: how long it takes to come, to stay and to go.
    rise: f32,
    stay: f32,
    fall: f32,
    age: f32,
    /// A slow swell while it stays: how often, where it starts.
    swell: (f32, f32),
}

impl Note {
    /// The recording nearest to a note, at the right height. `side` goes from -1 (left) to 1 (right).
    fn new(from: &[Tone], note: i32, held: bool, loud: f32, side: f32) -> Option<Self> {
        let (own, samples) = from.iter().min_by_key(|(own, _)| (own - note).abs())?;
        if samples.len() < 4 {
            return None;
        }
        let angle = (side + 1.0) * PI / 4.0;
        // Both sides stay as loud as they are in the middle.
        let sides = [angle.cos(), angle.sin()].map(|s| s * loud * std::f32::consts::SQRT_2 / f32::from(i16::MAX));
        let step = 2f64.powf(f64::from(note - own) / 12.0);
        let (samples, swell) = (samples.clone(), (0.0, 0.0));
        Some(Self { samples, at: 0.0, step, held, sides, rise: 0.0, stay: 0.0, fall: 0.0, age: 0.0, swell })
    }

    fn level(&self, age: f32) -> f32 {
        let smooth = |x: f32| (1.0 - (x.clamp(0.0, 1.0) * PI).cos()) / 2.0;
        let shape = smooth(age / self.rise.max(0.001)) * (1.0 - smooth((age - self.rise - self.stay) / self.fall));
        shape * (1.0 + 0.22 * (TAU * (age * self.swell.0 + self.swell.1)).sin())
    }

    fn over(&self) -> bool {
        self.age > self.rise + self.stay + self.fall
    }

    fn add_to(&mut self, out: &mut [[f32; 2]; BLOCK]) {
        let from = self.level(self.age);
        self.age += BLOCK as f32 / RATE as f32;
        let step = (self.level(self.age) - from) / BLOCK as f32;
        let count = self.samples.len() / 2;
        let mut level = from;
        for o in out.iter_mut() {
            let (here, between) = (self.at as usize, self.at.fract() as f32);
            let next = if here + 1 < count { here + 1 } else { 0 };
            for (side, o) in o.iter_mut().enumerate() {
                let [a, b] = [here, next].map(|i| f32::from(self.samples[2 * i + side]));
                *o += (a + (b - a) * between) * self.sides[side] * level;
            }
            level += step;
            self.at += self.step;
            if self.at >= count as f64 {
                if !self.held {
                    self.age = f32::INFINITY;
                    return;
                }
                self.at -= count as f64;
            }
        }
    }
}

/// A line of past samples.
struct Line {
    past: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(length: usize) -> Self {
        Self { past: vec![0.0; length], at: 0 }
    }

    fn read(&self) -> f32 {
        self.past[self.at]
    }

    fn write(&mut self, x: f32) {
        self.past[self.at] = x;
        self.at = (self.at + 1) % self.past.len();
    }
}

/// An imaginary room. Eight echoes of different lengths feed each other until they are too many to tell apart.
pub struct Room {
    blur: [Line; 4],
    echoes: [Line; 8],
    keep: [f32; 8],
    dull: [f32; 8],
    bright: f32,
}

impl Room {
    /// `size` is 1 for a hall. The echo is gone after `seconds`. `bright` goes from 0 to 1.
    pub fn new(size: f32, seconds: f32, bright: f32) -> Self {
        let length = |n: u32| ((n as f32 * size) as usize).max(8);
        let echoes = [2473, 2767, 3217, 3557, 3907, 4127, 4639, 5051];
        Self {
            blur: [221, 337, 613, 907].map(|n| Line::new(length(n))),
            echoes: echoes.map(|n| Line::new(length(n))),
            // Down to a thousandth, whatever the length of the line is.
            keep: echoes.map(|n| 0.001f32.powf(length(n) as f32 / RATE as f32 / seconds)),
            dull: [0.0; 8],
            bright,
        }
    }

    pub fn answer(&mut self, input: [f32; 2]) -> [f32; 2] {
        let mut x = (input[0] + input[1]) * 0.5;
        for line in &mut self.blur {
            let old = line.read();
            let new = x + old * 0.6;
            line.write(new);
            x = old - new * 0.6;
        }
        let mut heard = [0.0; 8];
        for (i, h) in heard.iter_mut().enumerate() {
            self.dull[i] += (self.echoes[i].read() - self.dull[i]) * self.bright;
            *h = self.dull[i] * self.keep[i];
        }
        let shared = heard.iter().sum::<f32>() * 0.25;
        for (i, line) in self.echoes.iter_mut().enumerate() {
            let own = if i % 2 == 0 { input[0] } else { input[1] };
            line.write(heard[i] - shared + x * 0.8 + own * 0.2);
        }
        let side = |k: usize| heard[k] - heard[k + 2] + heard[k + 4] - heard[k + 6];
        [side(0) * 0.35, side(1) * 0.35]
    }
}

/// The composer and the whole orchestra.
pub struct Music {
    orchestra: Orchestra,
    dice: Dice,
    notes: Vec<Note>,
    /// These stay out of the room, because deep tones make it boom.
    bass: Vec<Note>,
    room: Room,
    /// Seconds since the start.
    time: f32,
    /// Where the scale starts, as a piano key.
    key: i32,
    chord: usize,
    chords: u32,
    /// The four voices of the chord. Each moves as little as possible to the next one.
    voices: [i32; 4],
    next_chord: f32,
    next_note: f32,
    /// The last note of the piano, and how many are left in this phrase.
    last: i32,
    phrase: u32,
    air: [[f32; 2]; 2],
    out: [[f32; 2]; BLOCK],
    used: usize,
}

impl Music {
    pub fn new(seed: u32) -> Self {
        let mut dice = Dice::new(seed);
        let key = 60 + dice.pick(&[-2, 0, 2, 3, 5]);
        Self {
            orchestra: Orchestra::new(),
            next_note: dice.between(9.0, 14.0),
            dice,
            notes: vec![],
            bass: vec![],
            room: Room::new(1.0, 6.5, 0.32),
            time: 0.0,
            key: key - 12,
            chord: 0,
            chords: 0,
            voices: [52, 57, 62, 67],
            next_chord: 0.0,
            last: 76,
            phrase: 0,
            air: [[0.0; 2]; 2],
            out: [[0.0; 2]; BLOCK],
            used: BLOCK,
        }
    }

    /// Between 0 and 1: how much happens. It comes and goes over some minutes, so that no part of an hour sounds like
    /// another.
    fn life(&self) -> f32 {
        let slow = |minutes: f32, start: f32| (TAU * (self.time / 60.0 / minutes + start)).sin();
        0.5 + 0.3 * slow(4.3, 0.0) + 0.2 * slow(7.9, 0.3)
    }

    fn change_chord(&mut self) {
        if self.chords > 0 {
            self.chord = self.dice.pick(CHORDS[self.chord].1);
        }
        self.chords += 1;
        // Sometimes the whole music moves to a related key. The first chord is in both.
        if self.chords.is_multiple_of(14) {
            let up = if self.key > 50 { -5 } else { self.dice.pick(&[5, 2]) };
            self.key += up;
            self.chord = 0;
        }
        let tones = CHORDS[self.chord].0;
        let length = self.dice.between(15.0, 22.0);
        self.next_chord = self.time + length;

        // Every tone goes to the voice that has the shortest way to it.
        let (key, before) = (self.key, self.voices);
        let mut free = vec![0, 1, 2, 3];
        for tone in &tones[1..] {
            let (voice, note) = free
                .iter()
                .flat_map(|&v| (-3..=3).map(move |octave| (v, tone + key + 12 * octave)))
                .filter(|(_, note)| (50..=74).contains(note))
                .min_by_key(|&(v, note): &(usize, i32)| (before[v] - note).abs() * 8 + (note - 62).abs())
                .expect("there is always one in reach");
            free.retain(|&v| v != voice);
            self.voices[voice] = note;
        }
        let (rise, fall) = (self.dice.between(5.0, 7.5), self.dice.between(8.0, 11.0));
        for (i, note) in self.voices.into_iter().enumerate() {
            // High tones stick out, so they are softer.
            let loud = 0.2 * 2f32.powf((57 - note) as f32 / 12.0 * 0.35) * (0.85 + 0.3 * self.life());
            let place = 0.6 * (i as f32 - 1.5) / 1.5;
            let Some(mut tone) = Note::new(&self.orchestra.strings, note, true, loud, place) else { continue };
            (tone.rise, tone.stay, tone.fall) = (rise, length - rise, fall);
            tone.swell = (self.dice.between(0.05, 0.11), self.dice.roll());
            // Nobody starts at the same place, because then they would breathe together.
            tone.at = f64::from(self.dice.roll()) * (tone.samples.len() / 2 - 1) as f64;
            self.notes.push(tone);
        }
        // The bass, soft and in the middle.
        let mut bass = tones[0] + self.key;
        while bass > 45 {
            bass -= 12;
        }
        while bass < 33 {
            bass += 12;
        }
        if let Some(mut tone) = Note::new(&self.orchestra.bass, bass, true, 0.24, 0.0) {
            (tone.rise, tone.stay, tone.fall) = (rise * 0.8, length - rise, fall);
            tone.swell = (0.04, 0.0);
            self.bass.push(tone);
        }
    }

    /// A soft piano. Now and then two to four notes in a row, then a long pause.
    fn play_note(&mut self) {
        let life = self.life();
        if self.phrase == 0 {
            self.phrase = 1 + (self.dice.roll() * (1.0 + 3.0 * life)) as u32;
        }
        self.phrase -= 1;
        let wait =
            if self.phrase > 0 { self.dice.between(0.55, 1.6) } else { self.dice.between(4.5, 12.0 - 5.0 * life) };
        self.next_note = self.time + wait;

        let near = |n: &i32| (n - self.last).abs() <= 7 && *n != self.last;
        let all = (0..5).flat_map(|octave| PENTATONIC.map(|p| p + self.key + 12 * octave));
        let choices: Vec<i32> = all.filter(|n| (60..=86).contains(n)).filter(near).collect();
        let note = if choices.is_empty() { self.key + 24 } else { self.dice.pick(&choices) };
        self.last = note;
        let touch = self.dice.between(0.55, 1.0);
        let side = self.dice.between(-0.5, 0.5);
        if let Some(mut tone) = Note::new(&self.orchestra.piano, note, false, 0.27 * touch, side) {
            (tone.stay, tone.fall) = (7.0, 1.0);
            self.notes.push(tone);
        }
    }

    fn compose(&mut self) {
        if self.time >= self.next_chord {
            self.change_chord();
        }
        if self.time >= self.next_note {
            self.play_note();
        }
        self.out = [[0.0; 2]; BLOCK];
        let mut deep = self.out;
        for (notes, out) in [(&mut self.notes, &mut self.out), (&mut self.bass, &mut deep)] {
            notes.retain_mut(|n| {
                n.add_to(out);
                !n.over()
            });
        }
        // Something like a far wind, hardly there. Without it, the pauses are too empty.
        let wind = 0.010 * (1.0 + 0.6 * (TAU * self.time / 23.0).sin());
        for (o, deep) in self.out.iter_mut().zip(deep) {
            for (o, [low, soft]) in o.iter_mut().zip(&mut self.air) {
                *low += (self.dice.between(-1.0, 1.0) - *low) * 0.06;
                *soft += (*low - *soft) * 0.06;
                *o += *soft * wind * 6.0;
            }
            let echo = self.room.answer(*o);
            // Never too loud, whatever comes together.
            *o = [0, 1].map(|side| (o[side] * 0.55 + echo[side] + deep[side]).tanh());
        }
        self.time += BLOCK as f32 / RATE as f32;
        self.used = 0;
    }

    pub fn has_begun(&self) -> bool {
        self.time > 1.0
    }

    /// The next moment, left and right.
    pub fn next(&mut self) -> [f32; 2] {
        if self.used == BLOCK {
            self.compose();
        }
        self.used += 1;
        self.out[self.used - 1]
    }
}
