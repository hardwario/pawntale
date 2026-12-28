// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the app without a window and lets a script use it like a person would: click, drag, type, look. The scripts
//! are in `tests/`, and they also make the pictures of the screens.
//!
//!   pawntale --stage <script> <folder for pictures>
//!
//! The commands are explained in tests/README.md.
use std::{collections::VecDeque, path::PathBuf, time::Duration};

use bevy::{
    a11y::ActionRequest,
    camera::{CameraOutputMode, ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PollType, TextureFormat},
        renderer::RenderDevice,
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::{Real, TimeUpdateStrategy},
    winit::{UpdateMode, WinitSettings},
};
use bevy_egui::{EguiContext, EguiInput, EguiInputSet, EguiOutput, PrimaryEguiContext, egui, input::EguiInputEvent};
use pawntale_core::shakmaty::{Position, Role, Square};

use crate::{
    board::Piece,
    camera::{BoardCamera, View, place},
    drama::{self, Actor, Finger, Loose, Theatre},
    files::Files,
    link::{Link, Meeting},
    opening::Opening,
    settings::Settings,
    table::Table,
};

const SCALE: f32 = 2.0;
/// Pictures with fewer dots are enough to try a package on a slow computer.
fn scale() -> f32 {
    std::env::var("PAWNTALE_SCALE").map_or(SCALE, |s| s.parse().expect("a number"))
}
/// Pictures per second while time is simulated.
const SPEED: u32 = 30;

#[derive(Resource)]
pub struct Stage {
    pub target: RenderTarget,
    folder: PathBuf,
    script: VecDeque<(usize, String)>,
    size: UVec2,
    /// How many times longer than usual to wait for something. A computer without a graphics card is slow.
    patience: f32,
    /// Whether the script begins with the command `opening`, to look at the first picture.
    pub opening: bool,
    /// Steps of the command that is being done. Every step takes one picture.
    steps: VecDeque<egui::Event>,
    wait: u32,
    /// Something to wait for, and how many pictures or seconds are left.
    until: Option<(Until, u32, Duration)>,
    film: Option<(String, u32)>,
    /// Only the board is drawn, in this part of the window.
    bare: Option<Rect>,
    failed: bool,
    pointer: egui::Pos2,
    /// The cameras rest for some pictures while the size changes.
    rest: u32,
    /// How often the tab key was pressed to find something.
    tabs: u32,
    /// The last command, which is not printed again while it waits.
    printed: String,
}

#[derive(Clone, Debug)]
enum Until {
    Still,
    Text(String),
    NoText(String),
    Moves(usize),
    At(usize),
}

/// Waits until the picture is drawn. A window that people see sets the pace, but nobody waits for pictures without one.
/// A computer without a graphics card would then collect thousands of unfinished ones until its memory is full.
fn finish(device: Res<RenderDevice>) {
    if let Err(why) = device.poll(PollType::wait_indefinitely()) {
        warn!("waiting for a picture: {why}");
    }
}

/// The interface works as always, but nobody sees it.
fn bare(stage: Res<Stage>, mut view: ResMut<View>, mut interface: Single<&mut Camera, With<PrimaryEguiContext>>) {
    if let Some(area) = stage.bare {
        view.area = area;
        interface.output_mode = CameraOutputMode::Skip;
    }
}

impl Stage {
    pub fn from_args(args: &[String]) -> Option<Self> {
        let i = args.iter().position(|a| a == "--stage")?;
        let (script, folder) = (args.get(i + 1)?, args.get(i + 2)?);
        let text = std::fs::read_to_string(script).unwrap_or_else(|e| panic!("{script}: {e}"));
        let lines = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim().to_owned()));
        let script: VecDeque<_> = lines.filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
        Some(Self {
            target: default(),
            folder: folder.into(),
            opening: script.front().is_some_and(|(_, l)| l == "opening"),
            script,
            size: uvec2(1280, 800),
            patience: std::env::var("PAWNTALE_PATIENCE").map_or(1.0, |p| p.parse().expect("a number")),
            steps: VecDeque::new(),
            wait: 5,
            until: None,
            film: None,
            bare: None,
            failed: false,
            pointer: egui::Pos2::ZERO,
            rest: 0,
            tabs: 0,
            printed: String::new(),
        })
    }

    pub fn build(mut self, app: &mut App) {
        std::fs::create_dir_all(&self.folder).expect("the folder for pictures can be made");
        crate::place::pretend();
        let mode = UpdateMode::Continuous;
        app.insert_resource(WinitSettings { focused_mode: mode, unfocused_mode: mode });
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / SPEED));
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        self.target = canvas(&mut images, self.size);
        app.insert_resource(self)
            .add_systems(PreUpdate, active_window.after(EguiInputSet::WriteEguiEvents))
            .add_systems(PreUpdate, bare)
            .add_systems(PreUpdate, direct.after(EguiInputSet::ReadBevyMessages).before(EguiInputSet::WriteEguiEvents));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, finish.in_set(RenderSystems::Cleanup));
        }
    }

    fn click(&mut self, at: egui::Pos2, button: egui::PointerButton) {
        self.pointer = at;
        let press = |pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: default() };
        self.steps.extend([egui::Event::PointerMoved(at), press(true), press(false)]);
    }

    fn drag(&mut self, from: egui::Pos2, to: egui::Pos2, button: egui::PointerButton) {
        self.pointer = to;
        let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: default() };
        self.steps.extend([egui::Event::PointerMoved(from), press(from, true)]);
        self.steps.extend((1..=6).map(|i| egui::Event::PointerMoved(from.lerp(to, i as f32 / 6.0))));
        self.steps.push_back(press(to, false));
    }

    /// Such as `Enter`, `Shift+ArrowUp`, or `Command+S`, which is Ctrl on Windows and Linux.
    fn key(&mut self, name: &str) {
        let (with, name) = name.rsplit_once('+').unwrap_or(("", name));
        let key = egui::Key::from_name(name).unwrap_or_else(|| panic!("there is no key {name}"));
        let modifiers = match with {
            "" => egui::Modifiers::NONE,
            "Shift" => egui::Modifiers::SHIFT,
            "Alt" => egui::Modifiers::ALT,
            "Command" => egui::Modifiers::COMMAND,
            other => panic!("there is no {other} to hold"),
        };
        for pressed in [true, false] {
            self.steps.push_back(egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers });
        }
    }
}

/// Pictures are drawn off screen, because the system does not draw windows that are covered by others.
fn canvas(images: &mut Assets<Image>, size: UVec2) -> RenderTarget {
    let scale = scale();
    let size = (size.as_vec2() * scale).as_uvec2();
    let handle = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
    RenderTarget::Image(ImageRenderTarget { handle, scale_factor: scale })
}

/// The hidden window never has the keyboard, but the interface shall look as if it had.
fn active_window(mut input: Single<&mut EguiInput, With<PrimaryEguiContext>>) {
    input.focused = true;
}

/// Everything on the screen that has a name for screen readers.
fn labels(output: &EguiOutput) -> Vec<(String, egui::Rect, bool)> {
    let Some(tree) = &output.platform_output.accesskit_update else { return vec![] };
    let read = |n: &egui::accesskit::Node| {
        let b = n.bounds()?;
        let text = n.label().or(n.placeholder()).or(n.value())?.to_owned();
        let r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
        Some((text, r, n.is_disabled()))
    };
    tree.nodes.iter().filter_map(|(_, n)| read(n)).collect()
}

/// The name of whatever has the keyboard.
fn focused(output: &EguiOutput) -> Option<&str> {
    let tree = output.platform_output.accesskit_update.as_ref()?;
    let (_, node) = tree.nodes.iter().find(|(id, _)| *id == tree.focus)?;
    node.label().or(node.placeholder()).or(node.value())
}

/// Splits a line into words. Words in quotation marks can contain spaces.
fn words(line: &str) -> Vec<String> {
    // A setting can have quotation marks of its own.
    if let Some((name, value)) = line.strip_prefix("set ").and_then(|l| l.trim().split_once(' ')) {
        return ["set", name, value.trim()].map(str::to_owned).to_vec();
    }
    let mut out = vec![];
    for (i, part) in line.split('"').enumerate() {
        if i % 2 == 1 {
            out.push(part.to_owned());
        } else {
            out.extend(part.split_whitespace().map(str::to_owned));
        }
    }
    out
}

fn direct(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut images: ResMut<Assets<Image>>,
    (mut events, mut requests): (MessageWriter<EguiInputEvent>, MessageWriter<ActionRequest>),
    context: Single<(Entity, &mut EguiContext, &EguiOutput), With<PrimaryEguiContext>>,
    sight: Single<(Entity, &Camera, &GlobalTransform), With<BoardCamera>>,
    (mut table, mut settings, mut files, view, mut theatre, link, opening): (
        ResMut<Table>,
        ResMut<Settings>,
        ResMut<Files>,
        Res<View>,
        ResMut<Theatre>,
        Res<Link>,
        Option<Res<Opening>>,
    ),
    actors: Query<(Entity, &mut Actor)>,
    pieces: Query<(&Piece, &Transform, &Visibility)>,
    remains: Query<(), Or<(With<Loose>, With<Finger>)>>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (entity, mut ctx, output) = context.into_inner();
    ctx.get_mut().enable_accesskit();
    if opening.is_some() && !stage.opening {
        return;
    }
    if stage.rest > 0 {
        stage.rest -= 1;
        if stage.rest == 0 {
            [entity, sight.0].into_iter().for_each(|c| active(&mut commands, c, true));
        }
        return;
    }
    if let Some((name, n)) = &mut stage.film {
        *n += 1;
        let path = format!("{name}-{n:04}.png");
        let shot = Screenshot(stage.target.clone());
        let path = stage.folder.join(path);
        commands.spawn(shot).observe(save_to_disk(path));
    }
    if let Some(event) = stage.steps.pop_front() {
        // A real keyboard also writes the letter, and does so first.
        if let egui::Event::Key { key, pressed: true, modifiers, .. } = &event
            && key.symbol_or_name().len() == 1
            && !modifiers.command
        {
            let mut text = key.symbol_or_name().to_owned();
            if !modifiers.shift {
                text = text.to_lowercase();
            }
            events.write(EguiInputEvent { context: entity, event: egui::Event::Text(text) });
        }
        events.write(EguiInputEvent { context: entity, event });
        // The names on the screen are those of the picture before.
        stage.wait = stage.wait.max(2);
        return;
    }
    if stage.wait > 0 {
        stage.wait -= 1;
        return;
    }
    let all = labels(output);
    let has = |text: &str| all.iter().any(|l| l.0.contains(text));
    if let Some((until, left, end)) = stage.until.clone() {
        let done = match &until {
            Until::Still => {
                !view.moving() && !view.changing_sides && !theatre.busy() && pieces.iter().all(|p| p.0.time >= 1.0)
            }
            Until::Text(t) => has(t),
            Until::NoText(t) => !has(t),
            Until::Moves(n) => table.game.len() >= *n,
            Until::At(n) => table.move_number() == *n,
        };
        if done && left == 0 {
            stage.until = None;
            stage.wait = 3;
        } else if time.elapsed() > end {
            fail(&mut stage, &mut commands, &format!("waited too long for {until:?}"), &all);
        } else {
            stage.until = Some((until, if done { left.saturating_sub(1) } else { left }, end));
        }
        return;
    }
    if stage.failed {
        exit.write(AppExit::error());
        return;
    }
    let Some((number, line)) = stage.script.pop_front() else {
        println!("OK");
        exit.write(AppExit::Success);
        return;
    };
    if line != stage.printed {
        println!("{number}: {line}");
        stage.printed.clone_from(&line);
    }
    let mut words = words(&line);
    for w in &mut words {
        // A name after @ stands for a text of the interface, in the language that is set.
        if let Some(name) = w.strip_prefix('@') {
            let t = settings.language.texts();
            let piece = name.chars().next().and_then(Role::from_char).filter(|_| name.len() == 1).map(|r| t.piece(r));
            let text = t.by_name(name).or(piece).unwrap_or_else(|| panic!("line {number}: no text {name}"));
            // Names of players are put into the text, so only the longest part around them is the same.
            *w = text.split("{}").max_by_key(|p| p.len()).unwrap_or_default().trim().into();
        }
    }
    let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
    let zoom = ctx.get_mut().zoom_factor();
    let on_board = |name: &str| {
        let s: Square = name.parse().unwrap_or_else(|_| panic!("line {number}: {name} is not a square"));
        let p = sight.1.world_to_viewport(sight.2, place(s)).expect("the board is visible") / zoom;
        egui::pos2(p.x, p.y)
    };
    let find = |text: &str, n: usize| {
        let exact = all.iter().filter(|l| l.0 == text && !l.2);
        let any = all.iter().filter(|l| l.0.contains(text) && !l.2);
        exact.chain(any).nth(n).map(|l| l.1)
    };
    let soon = |seconds: f32| time.elapsed() + Duration::from_secs_f32(seconds * stage.patience);
    let primary = egui::PointerButton::Primary;
    match (words[0].as_str(), &args[..]) {
        ("size", [w, h]) => {
            stage.size = uvec2(w.parse().expect("a number"), h.parse().expect("a number"));
            stage.target = canvas(&mut images, stage.size);
            for camera in [entity, sight.0] {
                commands.entity(camera).insert(stage.target.clone());
                active(&mut commands, camera, false);
            }
            (stage.rest, stage.wait) = (4, 10);
        }
        ("click", [text, more @ ..]) => {
            let n = more.first().and_then(|n| n.parse().ok()).unwrap_or(0);
            match find(text, n) {
                Some(r) => {
                    let screen = egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(stage.size.x as f32, stage.size.y as f32) / zoom,
                    );
                    if screen.contains(r.center()) {
                        stage.click(r.center(), primary);
                        stage.wait = 2;
                    } else {
                        fail(&mut stage, &mut commands, &format!("\"{text}\" is outside of the window at {r:?}"), &all);
                    }
                }
                None => fail(&mut stage, &mut commands, &format!("there is no \"{text}\" to click on"), &all),
            }
        }
        // Presses it for longer than a second.
        ("hold", [text]) => match find(text, 0) {
            Some(r) => {
                stage.click(r.center(), primary);
                let up = stage.steps.pop_back().expect("a click ends with letting go");
                stage.steps.extend(std::iter::repeat_n(egui::Event::PointerMoved(r.center()), 40));
                stage.steps.push_back(up);
            }
            None => fail(&mut stage, &mut commands, &format!("there is no \"{text}\" to hold"), &all),
        },
        // As with a keyboard: the tab key goes from one thing to the next.
        ("focus", [text]) => {
            if focused(output).is_some_and(|f| f.contains(*text)) {
                stage.tabs = 0;
            } else if stage.tabs == 80 {
                fail(&mut stage, &mut commands, &format!("the tab key does not get to \"{text}\""), &all);
            } else {
                stage.tabs += 1;
                stage.key("Tab");
                stage.script.push_front((number, line));
            }
        }
        // As with a screen reader: it asks for a click without a pointer.
        ("press", [text]) => {
            let tree = output.platform_output.accesskit_update.as_ref();
            let named = |n: &egui::accesskit::Node| n.label() == Some(*text) && !n.is_disabled();
            match tree.and_then(|t| t.nodes.iter().find(|(_, n)| named(n))) {
                Some((id, _)) => {
                    requests.write(ActionRequest(egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target_tree: egui::accesskit::TreeId::ROOT,
                        target_node: *id,
                        data: None,
                    }));
                    stage.wait = 3;
                }
                None => fail(&mut stage, &mut commands, &format!("there is no \"{text}\" to press"), &all),
            }
        }
        ("scroll", [text, amount]) => match find(text, 0) {
            Some(r) => {
                let delta = egui::vec2(0.0, amount.parse().expect("a number"));
                stage.steps.push_back(egui::Event::PointerMoved(r.center()));
                let phase = egui::TouchPhase::Move;
                stage.steps.push_back(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta,
                    phase,
                    modifiers: default(),
                });
                stage.wait = 12;
            }
            None => fail(&mut stage, &mut commands, &format!("there is no \"{text}\""), &all),
        },
        ("square", names) => names.iter().for_each(|n| stage.click(on_board(n), primary)),
        ("right", [name]) => stage.click(on_board(name), egui::PointerButton::Secondary),
        ("drag", [from, to]) => stage.drag(on_board(from), on_board(to), primary),
        ("arrow", [from, to]) => stage.drag(on_board(from), on_board(to), egui::PointerButton::Secondary),
        // Holds a piece in the air, for a picture.
        ("hold", [from, to]) => {
            stage.drag(on_board(from), on_board(to), primary);
            stage.steps.pop_back();
        }
        ("release", []) => {
            let pos = stage.pointer;
            stage.steps.push_back(egui::Event::PointerButton {
                pos,
                button: primary,
                pressed: false,
                modifiers: default(),
            });
        }
        ("point", [text]) => {
            if let Some(r) = find(text, 0) {
                stage.steps.push_back(egui::Event::PointerMoved(r.center()));
            }
        }
        ("key", names) => names.iter().for_each(|n| stage.key(n)),
        ("type", [text]) => stage.steps.push_back(egui::Event::Text((*text).to_owned())),
        // Two copies of the app can only talk about an invitation through a file.
        ("save-invitation", [name]) => {
            let Meeting::Waiting(i) = &link.meeting else {
                return fail(&mut stage, &mut commands, "there is no invitation", &all);
            };
            // Under another name first, so that nobody reads half of it.
            let (part, path) = (stage.folder.join("invitation.part"), stage.folder.join(name));
            let saved = std::fs::write(&part, i.to_string()).and_then(|()| std::fs::rename(&part, path));
            saved.unwrap_or_else(|e| panic!("line {number}: {e}"));
        }
        ("paste-file", [name]) => match std::fs::read_to_string(stage.folder.join(name)) {
            Ok(text) => stage.steps.push_back(egui::Event::Paste(text)),
            Err(_) if time.elapsed() < Duration::from_secs(60) => {
                stage.script.push_front((number, line.clone()));
                stage.wait = 10;
            }
            Err(e) => fail(&mut stage, &mut commands, &e.to_string(), &all),
        },
        ("moves", moves) => {
            // Moves that were not made by hand, to get to an interesting position quickly.
            for m in moves {
                let at = table.at;
                let Some(mv) = table.tree().read_move(at, m) else {
                    return fail(&mut stage, &mut commands, &format!("{m} is not possible"), &all);
                };
                table.play(mv, time.elapsed());
            }
        }
        ("set", [name, value]) => {
            let mut all = serde_json::to_value(&*settings).expect("settings can be written");
            all[*name] = serde_json::from_str(value).unwrap_or(serde_json::Value::String((*value).to_owned()));
            *settings = serde_json::from_value(all).unwrap_or_else(|e| panic!("line {number}: {e}"));
        }
        // How the next victims end in the cinema.
        ("fate", [name]) => {
            let fate = drama::Fate::ALL.into_iter().find(|f| format!("{f:?}") == *name);
            theatre.wish = Some(fate.unwrap_or_else(|| panic!("line {number}: no such fate")));
        }
        ("drop", [path]) => {
            let path_buf = PathBuf::from(path);
            commands
                .write_message(bevy::window::FileDragAndDrop::DroppedFile { window: Entity::PLACEHOLDER, path_buf });
        }
        ("answer", [path]) => files.answer = Some(PathBuf::from(path)),
        ("wait", [n]) => stage.wait = n.parse().expect("a number"),
        ("settle", []) => stage.until = Some((Until::Still, 4, soon(20.0))),
        ("until", [text, seconds]) => {
            stage.until = Some((Until::Text((*text).to_owned()), 0, soon(seconds.parse().expect("a number"))));
        }
        ("until-gone", [text, seconds]) => {
            stage.until = Some((Until::NoText((*text).to_owned()), 0, soon(seconds.parse().expect("a number"))));
        }
        ("until-moves", [n, seconds]) => {
            let n = n.parse().expect("a number");
            stage.until = Some((Until::Moves(n), 0, soon(seconds.parse().expect("a number"))));
        }
        ("until-at", [n, seconds]) => {
            let n = n.parse().expect("a number");
            stage.until = Some((Until::At(n), 0, soon(seconds.parse().expect("a number"))));
        }
        ("expect-at", [n]) => {
            let at = table.move_number();
            if at.to_string() != *n {
                fail(&mut stage, &mut commands, &format!("the board shows the position after {at} half-moves"), &all);
            }
        }
        // A page or a folder that would have been opened outside of the app.
        ("expect-opened", [what]) => {
            let opened = crate::place::pretend().lock().expect("nobody has failed here").pop();
            if !opened.as_deref().is_some_and(|o| o.starts_with(what)) {
                fail(&mut stage, &mut commands, &format!("{opened:?} was opened last"), &all);
            }
        }
        // The whole program stands still, network included, as if the computer had fallen asleep.
        ("freeze", [seconds]) => {
            let id = std::process::id();
            let rest = format!("kill -STOP {id}; sleep {seconds}; kill -CONT {id}");
            std::process::Command::new("sh").args(["-c", &rest]).status().expect("a system with a shell");
            stage.wait = 5;
        }
        // From now on time passes as it does for people. Needed for engines and networks.
        ("real-time", []) => commands.insert_resource(TimeUpdateStrategy::Automatic),
        ("opening", []) => stage.wait = 0,
        ("actors", []) => {
            if !theatre.ready(&actors) {
                stage.script.push_front((number, line.clone()));
                stage.wait = 5;
            }
        }
        ("expect", [text]) => {
            if !has(text) {
                fail(&mut stage, &mut commands, &format!("\"{text}\" is not on the screen"), &all);
            }
        }
        ("expect-not", [text]) => {
            if has(text) {
                fail(&mut stage, &mut commands, &format!("\"{text}\" is on the screen"), &all);
            }
        }
        ("expect-moves", moves) => {
            let now: Vec<String> = table.game.moves().iter().map(|m| m.san.clone()).collect();
            if now != moves {
                fail(&mut stage, &mut commands, &format!("the moves are {now:?}"), &all);
            }
        }
        ("expect-board", []) => {
            // The pieces that are drawn must be those of the game, at rest and on their squares.
            let board = table.position().board();
            let wrong = pieces.iter().find(|(p, t, v)| {
                let fits = board.piece_at(p.at).is_some_and(|q| q.color == p.side && q.role == p.role);
                let rests = t.translation == place(p.at) && t.scale.distance(Vec3::ONE) < 0.02;
                !fits || !rests || **v == Visibility::Hidden
            });
            let count = pieces.iter().count();
            if let Some((p, t, _)) = wrong {
                fail(&mut stage, &mut commands, &format!("{:?} {:?} on {} is at {t:?}", p.side, p.role, p.at), &all);
            } else if count != board.occupied().count() {
                fail(&mut stage, &mut commands, &format!("{count} pieces are drawn"), &all);
            } else if !remains.is_empty() || actors.iter().any(|a| !a.1.whole()) {
                fail(&mut stage, &mut commands, "something of a scene is left", &all);
            }
        }
        ("expect-clicks", []) => {
            // A click near any corner or in the middle of a square must hit that square.
            let wrong = Square::ALL.into_iter().find(|&s| {
                [(0.0, 0.0), (0.45, 0.45), (-0.45, 0.45), (0.45, -0.45), (-0.45, -0.45)].into_iter().any(|(x, z)| {
                    let p = sight.1.world_to_viewport(sight.2, place(s) + vec3(x, 0.0, z)).unwrap_or(Vec2::NAN);
                    !view.area.contains(p) || crate::camera::square_at(sight.1, sight.2, p) != Some(s)
                })
            });
            if let Some(s) = wrong {
                fail(&mut stage, &mut commands, &format!("{s} cannot be clicked"), &all);
            }
        }
        ("shot", [name]) => {
            let path = stage.folder.join(format!("{name}.png"));
            commands.spawn(Screenshot(stage.target.clone())).observe(save_to_disk(path));
            stage.wait = 3;
        }
        ("bare", numbers) => {
            let n: Vec<f32> = numbers.iter().map(|n| n.parse().expect("a number")).collect();
            let [x, y, width, height] = n[..] else { panic!("line {number}: bare x y width height") };
            stage.bare = Some(Rect::new(x, y, x + width, y + height));
        }
        ("film", [name]) => stage.film = Some(((*name).to_owned(), 0)),
        ("cut", []) => {
            stage.film = None;
            stage.wait = 5;
        }
        ("labels", []) => all.iter().for_each(|l| println!("   {:?} {:?} {}", l.0, l.1, if l.2 { "off" } else { "" })),
        _ => panic!("line {number} is not a command: {line}"),
    }
}

fn active(commands: &mut Commands, camera: Entity, on: bool) {
    commands.entity(camera).queue(move |mut e: EntityWorldMut| {
        if let Some(mut c) = e.get_mut::<Camera>() {
            c.is_active = on;
        }
    });
}

fn fail(stage: &mut Stage, commands: &mut Commands, why: &str, all: &[(String, egui::Rect, bool)]) {
    println!("FAILED: {why}");
    let names: Vec<&str> = all.iter().map(|l| l.0.as_str()).filter(|l| !l.is_empty()).collect();
    println!("On the screen: {}", names.join(" | "));
    let path = stage.folder.join("failed.png");
    commands.spawn(Screenshot(stage.target.clone())).observe(save_to_disk(path));
    stage.failed = true;
    stage.until = None;
    stage.wait = 10;
}
