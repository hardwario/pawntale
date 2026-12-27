// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quiet music for concentration, made up while it plays. Slow chords, a few soft piano notes and a large room. There is no
//! beat and no tune to follow, because both draw attention, and it never repeats. Nothing here is a recording.
use std::f32::consts::{PI, TAU};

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

fn pitch(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

/// One pure tone. It turns a pointer instead of asking for a sine every time, which is many times faster.
struct Partial {
    at: [f32; 2],
    turn: [f32; 2],
    left: f32,
    right: f32,
    /// What is left of it after one block.
    fade: f32,
}

impl Partial {
    /// `side` goes from -1 (left) to 1 (right).
    fn new(pitch: f32, loud: f32, side: f32, phase: f32, fade_per_second: f32) -> Self {
        let step = TAU * pitch / RATE as f32;
        let angle = (side + 1.0) * PI / 4.0;
        Self {
            at: [phase.cos(), phase.sin()],
            turn: [step.cos(), step.sin()],
            left: loud * angle.cos(),
            right: loud * angle.sin(),
            fade: (-fade_per_second * BLOCK as f32 / RATE as f32).exp(),
        }
    }
}

struct Note {
    partials: Vec<Partial>,
    /// Seconds: how long it takes to come, to stay and to go.
    rise: f32,
    stay: f32,
    fall: f32,
    age: f32,
    loud: f32,
    /// A slow swell while it stays: how often, where it starts.
    swell: (f32, f32),
}

impl Note {
    fn level(&self, age: f32) -> f32 {
        let smooth = |x: f32| (1.0 - (x.clamp(0.0, 1.0) * PI).cos()) / 2.0;
        let shape = smooth(age / self.rise) * (1.0 - smooth((age - self.rise - self.stay) / self.fall));
        shape * self.loud * (1.0 + 0.22 * (TAU * (age * self.swell.0 + self.swell.1)).sin())
    }

    fn over(&self) -> bool {
        self.age > self.rise + self.stay + self.fall
    }

    fn add_to(&mut self, out: &mut [[f32; 2]; BLOCK]) {
        let from = self.level(self.age);
        self.age += BLOCK as f32 / RATE as f32;
        let step = (self.level(self.age) - from) / BLOCK as f32;
        for p in &mut self.partials {
            let ([mut x, mut y], [c, s]) = (p.at, p.turn);
            let mut level = from;
            for o in out.iter_mut() {
                (x, y) = (x * c - y * s, x * s + y * c);
                o[0] += y * p.left * level;
                o[1] += y * p.right * level;
                level += step;
            }
            p.at = [x, y];
            p.left *= p.fade;
            p.right *= p.fade;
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
            let hz = pitch(note);
            let mut partials = vec![];
            let bright = 0.7 + 0.6 * self.life();
            for (k, loud) in [(1.0, 1.0), (2.0, 0.36), (3.0, 0.17 * bright), (4.0, 0.08 * bright), (5.0, 0.04 * bright)]
            {
                // One string carries the tone. Two weaker ones beside it are not quite in tune, which sounds warm. If all
                // were as loud as each other, the tone would pulse.
                let place = 0.5 * (i as f32 - 1.5) / 1.5;
                for (side, share) in [(0.0f32, 0.8), (-1.0, 0.24), (1.0, 0.24)] {
                    let off = 1.0 + side * self.dice.between(0.0005, 0.0019);
                    let phase = self.dice.between(0.0, TAU);
                    // High tones stick out, so they are softer.
                    let loud = loud * share * (220.0 / hz).powf(0.35);
                    partials.push(Partial::new(hz * k * off, loud, (place + 0.6 * side).clamp(-0.9, 0.9), phase, 0.0));
                }
            }
            let swell = (self.dice.between(0.05, 0.11), self.dice.roll());
            self.notes.push(Note { partials, rise, stay: length - rise, fall, age: 0.0, loud: 0.05, swell });
        }
        // The bass, soft and in the middle.
        let mut bass = tones[0] + self.key;
        while bass > 45 {
            bass -= 12;
        }
        while bass < 33 {
            bass += 12;
        }
        let partials = [(1.0, 1.0), (2.0, 0.4), (3.0, 0.1)]
            .map(|(k, loud)| Partial::new(pitch(bass) * k, loud, 0.0, self.dice.between(0.0, TAU), 0.0));
        let (partials, swell) = (partials.into(), (0.04, 0.0));
        self.bass.push(Note { partials, rise: rise * 0.8, stay: length - rise, fall, age: 0.0, loud: 0.05, swell });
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
        let hz = pitch(note);
        let touch = self.dice.between(0.55, 1.0);
        let side = self.dice.between(-0.5, 0.5);
        let mut partials = vec![];
        for (k, loud, fade) in
            [(1.0f32, 1.0, 0.55), (2.0, 0.32, 1.1), (3.0, 0.12, 1.9), (4.0, 0.05, 3.0), (6.0, 0.02, 5.0)]
        {
            // The strings of a piano are stiff, so their overtones are a little too high.
            let stiff = (1.0 + 0.0004 * k * k).sqrt();
            // Three strings for each key, never exactly alike. Two are enough here.
            for off in [0.9997, 1.0004] {
                let loud = loud * touch.powf(k.sqrt()) * (330.0 / hz).powf(0.3) * 0.5;
                partials.push(Partial::new(hz * k * stiff * off, loud, side, 0.0, fade * (hz / 440.0).sqrt()));
            }
        }
        // It starts softly, as if there was felt between the hammer and the strings.
        let (swell, loud) = ((0.0, 0.0), 0.2);
        self.notes.push(Note { partials, rise: 0.018, stay: 5.0, fall: 2.0, age: 0.0, loud, swell });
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

    /// In half-tones above C.
    pub fn key(&self) -> i32 {
        self.key.rem_euclid(12)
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
