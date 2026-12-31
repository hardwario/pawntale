// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Effects and music. The effects are recordings of real things and of an orchestra (`assets/sounds`), and the music is made
//! up while it plays. Both play in a thread of their own, and the sound device is open only while something sounds, so a
//! quiet game costs no power.
use std::{
    collections::{BTreeSet, HashMap},
    io::Cursor,
    num::NonZero,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use bevy::{prelude::*, time::Real};
use lewton::inside_ogg::OggStreamReader;
use pawntale_core::{
    Step,
    shakmaty::{Position, Role, Square},
};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source, buffer::SamplesBuffer, cpal::StreamError};

use crate::{
    camera::View,
    drama::Theatre,
    music::{self, Dice, Music, RATE},
    place,
    table::{Purpose, Seat, Table},
};

/// What the characters say. It is short and soft and nobody screams, because it must not frighten anybody. They have no
/// words, so they need no translation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Call {
    /// The effort before a blow.
    Hup,
    /// The surprise of the one who loses.
    Oh,
}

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
    /// Somebody comes out of the light, or turns into light.
    Appear,
    Vanish,
    Knife,
    Sword,
    Axe,
    Kick,
    Bolt,
    /// The blow of each role.
    Hit(Role),
    Thud,
    Magic,
    Crown,
    /// Leaves of gold for the winner.
    Gold,
    /// The voice of a character.
    Voice(Call, Role),
    // Only in the cinema
    /// A star in the sky is all that is left of somebody.
    Star,
    /// Steel on steel.
    Clang,
    /// Armour flies apart and falls on the board.
    Plates,
    /// Somebody turns to stone, and the statue breaks.
    Stone,
    Crumble,
    Wind,
    Rumble,
    Thunder,
    Freeze,
    Crack,
    Shatter,
    Fire,
    /// The hand from below closes.
    Grab,
}

impl Sound {
    /// Which files it has: their name, and how many different recordings there are.
    fn files(self) -> (&'static str, usize) {
        use Sound::*;
        match self {
            Lift => ("lift", 3),
            Move => ("move", 6),
            Capture => ("capture", 4),
            Castle => ("castle", 2),
            Promote => ("promote", 1),
            Check => ("check", 1),
            Start => ("start", 1),
            Win => ("win", 1),
            Lose => ("lose", 1),
            Draw => ("draw", 1),
            Hurry => ("hurry", 2),
            Message => ("message", 1),
            Turn => ("turn", 2),
            Appear => ("appear", 3),
            Vanish => ("vanish", 2),
            Knife => ("knife", 2),
            Sword => ("sword", 3),
            Axe => ("axe", 2),
            Kick => ("kick", 2),
            Bolt => ("bolt", 2),
            Hit(Role::Pawn) => ("hit_pawn", 3),
            Hit(Role::Knight) => ("hit_knight", 3),
            Hit(Role::Bishop) => ("hit_bishop", 3),
            Hit(Role::Rook) => ("hit_rook", 3),
            Hit(Role::Queen) => ("hit_queen", 3),
            Hit(Role::King) => ("hit_king", 3),
            Thud => ("thud", 3),
            Magic => ("magic", 2),
            Crown => ("crown", 1),
            Gold => ("gold", 2),
            Voice(Call::Hup, Role::Queen) => ("woman_hup", 2),
            Voice(Call::Oh, Role::Queen) => ("woman_oh", 2),
            Voice(Call::Hup, _) => ("man_hup", 5),
            Voice(Call::Oh, _) => ("man_oh", 3),
            Star => ("star", 2),
            Clang => ("clang", 3),
            Plates => ("plates", 2),
            Stone => ("stone", 2),
            Crumble => ("crumble", 2),
            Wind => ("wind", 2),
            Rumble => ("rumble", 1),
            Thunder => ("thunder", 3),
            Freeze => ("freeze", 2),
            Crack => ("crack", 2),
            Shatter => ("shatter", 2),
            Fire => ("fire", 2),
            Grab => ("grab", 2),
        }
    }

    /// The orchestra plays, and the music has to be quiet for it.
    fn sings(self) -> bool {
        use Sound::*;
        matches!(self, Promote | Check | Start | Win | Lose | Draw)
    }

    /// Wood and steel never sound the same twice.
    fn varies(self) -> bool {
        !self.sings() && !matches!(self, Self::Message | Self::Hurry)
    }

    /// How high it is played. Young squires have high voices, and somebody who is as large as a tower has a deep one.
    fn height(self) -> f32 {
        match self {
            Self::Voice(_, Role::Pawn) => 1.12,
            Self::Voice(_, Role::Bishop) => 0.97,
            Self::Voice(_, Role::Rook) => 0.9,
            Self::Voice(_, Role::King) => 0.94,
            _ => 1.0,
        }
    }

    /// All sounds. Many voices share their recordings.
    fn all() -> impl Iterator<Item = Self> {
        let calls = [Call::Hup, Call::Oh];
        let voices = Role::ALL.into_iter().flat_map(move |role| calls.map(|call| Self::Voice(call, role)));
        ALL.into_iter().chain(voices)
    }
}

/// All sounds but the voices.
const ALL: [Sound; 43] = {
    use Sound::*;
    [
        Lift,
        Move,
        Capture,
        Castle,
        Promote,
        Check,
        Start,
        Win,
        Lose,
        Draw,
        Hurry,
        Message,
        Turn,
        Appear,
        Vanish,
        Knife,
        Sword,
        Axe,
        Kick,
        Bolt,
        Hit(Role::Pawn),
        Hit(Role::Knight),
        Hit(Role::Bishop),
        Hit(Role::Rook),
        Hit(Role::Queen),
        Hit(Role::King),
        Thud,
        Magic,
        Crown,
        Gold,
        Star,
        Clang,
        Plates,
        Stone,
        Crumble,
        Wind,
        Rumble,
        Thunder,
        Freeze,
        Crack,
        Shatter,
        Fire,
        Grab,
    ]
};

/// All files with sounds and instruments, as they are called in the folder of the assets.
pub fn files() -> impl Iterator<Item = String> {
    let takes = |(name, count)| (1..=count).map(move |n| format!("sounds/{name}-{n}.ogg"));
    let names: BTreeSet<_> = Sound::all().map(Sound::files).collect();
    names.into_iter().flat_map(takes).chain(music::files().map(|name| format!("music/{name}")))
}

/// Reads one recording: left and right in turn, [`RATE`] times in a second.
pub fn read(file: &Path) -> Result<Vec<i16>, String> {
    let why = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let data = std::fs::read(file).map_err(|e| why(&e))?;
    let mut from = OggStreamReader::new(Cursor::new(data)).map_err(|e| why(&e))?;
    if (from.ident_hdr.audio_channels, from.ident_hdr.audio_sample_rate) != (2, RATE) {
        return Err(why(&"not in stereo or at another rate"));
    }
    let mut all = vec![];
    while let Some(mut part) = from.read_dec_packet_itl().map_err(|e| why(&e))? {
        all.append(&mut part);
    }
    Ok(all)
}

/// The music stays in the background. At its usual volume, a move is about 15 dB louder.
const MUSIC: f32 = 0.25;
/// Three thunderclaps on top of each other must not be louder than the device can play.
const EFFECTS: f32 = 0.7;
/// How long the sound device stays open after the last sound.
const KEEP_OPEN: Duration = Duration::from_secs(8);
/// While music plays, how often we look whether its device is still there.
const LOOK: Duration = Duration::from_secs(2);

enum Order {
    /// How high (1 is as recorded), how far to the right (-1 to 1), how loud.
    Play(Sound, f32, f32, f32),
    /// How loud the music should be. Zero ends it.
    Music(f32),
}

#[derive(Resource)]
pub struct Sounds {
    /// From 0 to 1. Zero is off.
    effects: f32,
    /// The characters may be heard.
    voices: bool,
    music: f32,
    to: Option<Sender<Order>>,
}

impl Default for Sounds {
    /// Silent until `start`.
    fn default() -> Self {
        Self { effects: 0.0, voices: true, music: 0.0, to: None }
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
    pub fn set(&mut self, effects: f32, voices: bool, music: f32) {
        (self.effects, self.voices) = (EFFECTS * effects * effects, voices);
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
        let silent = self.effects == 0.0 || matches!(sound, Sound::Voice(..)) && !self.voices;
        if let Some(to) = self.to.as_ref().filter(|_| !silent) {
            let _ = to.send(Order::Play(sound, pitch, side, self.effects));
        }
    }
}

/// Everything that belongs to the sound device.
struct Stage {
    /// What has been read so far. A game without the cinema never needs its sounds.
    read: HashMap<(Sound, usize), Vec<i16>>,
    /// Which recording was the last one, because the same one twice sounds like a machine.
    last: HashMap<Sound, usize>,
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
    /// For how many more samples somebody else plays, and the music steps back.
    guest: AtomicU32,
}

impl Wish {
    fn new(loud: f32) -> Arc<Self> {
        Arc::new(Self { loud: AtomicU32::new(loud.to_bits()), guest: AtomicU32::new(0) })
    }
}

impl Stage {
    fn new(seed: u32) -> Self {
        Self {
            read: HashMap::new(),
            last: HashMap::new(),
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
                let (mut pitch, mut loud) = (pitch * sound.height(), loud);
                if sound.varies() {
                    pitch *= self.dice.between(0.97, 1.03);
                    loud *= self.dice.between(0.85, 1.0);
                }
                let take = self.choose(sound);
                let samples = self.read.entry((sound, take)).or_insert_with(|| {
                    let file = place::assets().join(format!("sounds/{}-{}.ogg", sound.files().0, take + 1));
                    read(&file).unwrap_or_else(|why| {
                        warn!("a sound is missing: {why}");
                        vec![]
                    })
                });
                if let Some(music) = self.music.as_ref().filter(|_| sound.sings()) {
                    music.guest.fetch_max(samples.len() as u32 / 2, Relaxed);
                }
                let loud = loud / f32::from(i16::MAX);
                let sides = [loud * (1.0 - side.max(0.0)), loud * (1.0 + side.min(0.0))];
                let samples: Vec<f32> =
                    samples.iter().zip(sides.into_iter().cycle()).map(|(s, side)| f32::from(*s) * side).collect();
                // Played faster, it sounds higher.
                let rate = NonZero::new((RATE as f32 * pitch) as u32).unwrap_or(rate());
                if let Some(device) = self.device.as_ref().filter(|_| !samples.is_empty()) {
                    device.mixer().add(SamplesBuffer::new(TWO, rate, samples));
                }
            }
            Order::Music(loud) => {
                self.wanted = loud;
                self.keep_music();
            }
        }
    }

    /// One of the recordings of a sound, but not the last one again.
    fn choose(&mut self, sound: Sound) -> usize {
        let count = sound.files().1;
        let mut take = (self.dice.roll() * count as f32) as usize % count;
        if self.last.get(&sound) == Some(&take) {
            take = (take + 1) % count;
        }
        self.last.insert(sound, take);
        take
    }

    /// Starts the music if there should be some, and tells it how loud to be.
    fn keep_music(&mut self) {
        // Music that has faded away is gone. Only we still hold its wish then.
        self.music.take_if(|m| Arc::strong_count(m) == 1);
        if self.wanted > 0.0 {
            self.open();
            if let (None, Some(device)) = (&self.music, &self.device) {
                let wish = Wish::new(0.0);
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
            if self.wanted == 0.0 && self.loud < 0.0001 && self.music.has_begun() {
                // From now on every time, because the change of the sample rate does not notice a single end.
                return None;
            }
            self.count = 256;
            let guest = self.wish.guest.load(Relaxed);
            if guest > 0 {
                self.wanted *= 0.15;
                self.wish.guest.store(guest.saturating_sub(self.count), Relaxed);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_recordings_are_there_audible_and_never_too_loud() {
        let folder = place::assets();
        for name in files() {
            let samples = read(&folder.join(&name)).unwrap();
            let top = samples.iter().map(|s| (f32::from(*s) / 32768.0).abs()).fold(0.0, f32::max);
            assert!((0.04..0.99).contains(&top), "{name} has a volume of {top}");
            let seconds = samples.len() as f32 / 2.0 / RATE as f32;
            assert!(samples.len().is_multiple_of(2) && (0.1..8.0).contains(&seconds), "{name}: {seconds} s");
            let quiet = |s: &[i16]| s.iter().all(|s| s.unsigned_abs() < 700);
            let held = ["music/strings", "music/bass"].iter().any(|n| name.starts_with(n));
            let [first, last] = [0, samples.len() - 2].map(|i| i32::from(samples[i]));
            let ends_well = if held { (first - last).abs() < 4000 } else { quiet(&samples[samples.len() - 8..]) };
            assert!(ends_well, "{name} ends with a click");
        }
        let count = |folder: &str| {
            let names = std::fs::read_dir(place::assets().join(folder)).unwrap().map(|f| f.unwrap().file_name());
            names.filter(|n| n.to_string_lossy().ends_with(".ogg")).count()
        };
        assert_eq!(count("sounds") + count("music"), files().count(), "nobody plays the others");
    }

    #[test]
    fn no_recording_is_played_twice_in_a_row() {
        let mut stage = Stage::new(3);
        for sound in Sound::all() {
            let count = sound.files().1;
            let takes: Vec<_> = (0..60).map(|_| stage.choose(sound)).collect();
            assert!(count == 1 || takes.windows(2).all(|t| t[0] != t[1]), "{sound:?}: {takes:?}");
            assert!((0..count).all(|t| takes.contains(&t)), "{sound:?} never plays some of them");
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
            .insert_resource(Sounds { effects: 1.0, voices: true, music: 0.0, to: Some(to) })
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
    fn music_is_quiet_even_and_never_ends_by_itself() {
        let wish = Wish::new(1.0);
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
        // It steps back for the orchestra and returns.
        let loud = |p: &mut Playing| {
            let part: Vec<f32> = p.by_ref().take(3 * second).collect();
            (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
        };
        let before = loud(&mut playing);
        wish.guest.store(5 * RATE, Relaxed);
        playing.by_ref().take(2 * second).for_each(drop);
        assert!(loud(&mut playing) < before * 0.5);
        playing.by_ref().take(3 * second).for_each(drop);
        assert!(loud(&mut playing) > before * 0.4 && wish.guest.load(Relaxed) == 0);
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

    /// Writes three minutes of music into a file for listening:
    /// `cargo test -p pawntale-app -- --ignored a_file_for_listening`, then look into target/sounds.
    #[test]
    #[ignore = "only makes a file"]
    fn a_file_for_listening() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/sounds");
        std::fs::create_dir_all(&folder).unwrap();
        let music = Playing::new(Music::new(1), Wish::new(1.0)).take(2 * RATE as usize * 180);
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
