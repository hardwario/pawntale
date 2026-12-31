// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything around the board, drawn with egui.
mod analysis;
mod chat;
mod dialogs;
mod editor;
mod game;
mod home;
mod invite;
pub mod keys;
mod library;
pub mod look;
pub mod maker;
mod moves;
mod scenes;
mod settings;
mod sound;
mod study;

use std::time::Duration;

use bevy::{
    ecs::system::SystemParam,
    prelude::{
        Camera, GlobalTransform, Local, MessageReader, Rect as Area, Res, ResMut, Resource, Result, Single, Time, With,
    },
    time::Real,
};
use bevy_egui::{
    EguiContexts,
    egui::{self, Align2, Id, LayerId, Panel, Rect, Sense, Ui, UiBuilder, vec2},
};
use pawntale_core::{file::Document, shakmaty::Color as Side};

use crate::{
    access,
    board::{Hand, Sight, touch},
    camera::{BoardCamera, View},
    drama::Theatre,
    files::{self, Files, Outcome},
    helper::Helper,
    link::{Link, Meeting},
    settings::{Settings, Side as Seating},
    table::{Purpose, Seat, Table},
    texts::{Texts, fill},
    wake::Waker,
};
use look::{BG, Icons, TEXT, bold};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    Home,
    /// The game on the table, while playing and afterwards.
    Game,
    Library,
    Editor,
    Settings,
    /// How captures should look, with a preview. The first question when somebody starts the game for the first time.
    Scenes,
    /// Finding somebody at another computer.
    Invite,
}

/// Small windows on top of the screen.
#[derive(Clone, PartialEq, Debug)]
pub enum Dialog {
    Options,
    /// A game against the computer. True starts from the position on the board.
    Computer(bool),
    Resign,
    /// Leaving an unfinished game for something else.
    Leave(Screen),
    /// A file with more than one game.
    Pick,
    Delete(std::path::PathBuf),
    Details,
    PlayFrom,
    /// Clock and starting position for a game with somebody else.
    Terms,
    /// Never hearing from the other player again.
    Block,
    /// All shortcuts of the keyboard.
    Keys,
    /// Music and sound effects.
    Sound,
}

#[derive(Resource, Default)]
pub struct Nav {
    pub screen: Screen,
    pub dialog: Option<Dialog>,
    /// A short message and when it disappears.
    note: Option<(String, Duration)>,
    /// Games of a file to choose from.
    choice: Vec<Document>,
    typed: String,
    search: String,
    replay: study::Player,
    include_chat: bool,
    /// A chat message that is not sent yet.
    pub message: String,
    /// An invitation that somebody has pasted.
    pub code: String,
    pub editor: editor::Editor,
    /// Shortcuts that were pressed and not used yet, with the keys held at the same time.
    pressed: Vec<(keys::Act, egui::Modifiers)>,
    /// Something had the keyboard in the last picture.
    focused: bool,
    /// The dialog in the last picture.
    shown: Option<Dialog>,
    /// Goes up when somebody wants to see the preview of the scenes from the beginning.
    pub shown_again: u32,
}

impl Nav {
    pub fn note(&mut self, text: impl Into<String>, now: Duration) {
        self.note = Some((text.into(), now + Duration::from_secs(4)));
    }
}

/// Everything the screens can see and change.
#[derive(SystemParam)]
pub struct Shared<'w> {
    pub table: ResMut<'w, Table>,
    pub settings: ResMut<'w, Settings>,
    pub view: ResMut<'w, View>,
    pub hand: ResMut<'w, Hand>,
    pub theatre: ResMut<'w, Theatre>,
    pub nav: ResMut<'w, Nav>,
    pub files: ResMut<'w, Files>,

    pub waker: Res<'w, Waker>,
    pub helper: ResMut<'w, Helper>,
    pub link: ResMut<'w, Link>,
    time: Res<'w, Time<Real>>,
}

impl Shared<'_> {
    pub fn now(&self) -> Duration {
        self.time.elapsed()
    }

    pub fn t(&self) -> &'static Texts {
        self.settings.language.texts()
    }

    /// The name of a player, or the colour if nobody has typed a name.
    pub fn name(&self, side: Side) -> String {
        let t = self.t();
        match self.table.game.info.name(side) {
            "" => side.fold_wb(t.white, t.black).to_owned(),
            name => name.to_owned(),
        }
    }

    /// Goes to another screen, and asks first if an unfinished game would be lost.
    pub fn go(&mut self, screen: Screen) {
        self.nav.dialog = None;
        self.nav.screen = screen;
        self.hand.cursor = None;
        if screen == Screen::Invite {
            self.link.wanted = true;
        }
        if screen == Screen::Home && !self.table.playing() {
            self.link.leave();
        }
        if screen == Screen::Library {
            self.files.refresh(&self.waker);
        }
    }

    /// Two people at this computer start a new game.
    pub fn start_local(&mut self, start: pawntale_core::Start) {
        // Without a name, the colour is shown. It is not stored, because it changes with a rematch.
        let names = [self.settings.name.trim().to_owned(), self.settings.guest.trim().to_owned()];
        let control = self.settings.control;
        self.table.start(start, control, names, [Seat::Here; 2]);
        self.begin();
    }

    pub fn start_computer(&mut self, start: pawntale_core::Start) {
        let t = self.t();

        let white = match self.settings.side {
            Seating::White => true,
            Seating::Black => false,
            Seating::Random => chance().is_multiple_of(2),
        };
        let level = self.settings.level.clamp(1, 10);
        let mut names = [self.settings.name.trim().to_owned(), fill(t.computer_name, &[&level.to_string()])];
        let mut seats = [Seat::Here, Seat::Computer(level)];
        if !white {
            names.reverse();
            seats.reverse();
        }
        let control = self.settings.control;
        self.table.start(start, control, names, seats);
        self.begin();
    }

    /// Shows the board for the game that is now on the table.
    pub fn begin(&mut self) {
        self.view.tilt_to = if self.settings.start_in_3d { 1.0 } else { self.view.tilt_to.round() };
        *self.hand = Hand::default();
        self.nav.typed.clear();
        self.go(Screen::Game);
    }

    /// The start position that the player has chosen in the options.
    pub fn chosen_start(&self) -> pawntale_core::Start {
        if self.settings.chess960 {
            pawntale_core::Start::chess960((chance() % 960) as u16)
        } else {
            pawntale_core::Start::default()
        }
    }

    pub fn open(&mut self, document: Document, file: Option<std::path::PathBuf>) {
        self.table.open(document, file);
        self.nav.replay = study::Player::default();
        *self.hand = Hand::default();
        let replay = self.table.replay.clone();
        if let Some(view) = replay.view {
            self.view.tilt_to = if view == "3d" { 1.0 } else { 0.0 };
        }
        // A replay starts at the beginning, a position to analyse has no moves anyway.
        self.table.go(pawntale_core::ROOT);
        self.go(Screen::Game);
    }

    fn receive_files(&mut self) {
        let now = self.now();
        let t = self.t();
        let Some(outcome) = self.files.poll(&self.table) else { return };
        match outcome {
            Outcome::Opened(path, Ok(games)) => {
                self.nav.note = None;
                if let [(_, Some(problem))] = &games[..] {
                    self.nav.note(fill(t.partly_read, &[problem]), now);
                }
                let own = self.files.owns(&path).then_some(path);
                let mut games = files::documents(games);
                if games.len() == 1 {
                    self.open(games.remove(0), own);
                } else {
                    self.nav.choice = games;
                    self.nav.dialog = Some(Dialog::Pick);
                }
            }
            Outcome::Opened(_, Err(e)) => {
                let text = if e == pawntale_core::file::Problem::TooNew { t.too_new } else { t.not_a_game };
                self.nav.note(text, now);
            }
            Outcome::Saved(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.nav.note(fill(t.saved_as, &[&name]), now);
            }
            Outcome::NotSaved => self.nav.note(t.not_saved, now),
            Outcome::Engine(path) => self.settings.engine = path.to_string_lossy().into_owned(),
        }
    }

    pub fn open_path(&mut self, path: &std::path::Path) {
        self.files.open(path.to_owned());
    }

    /// A file from outside: dropped on the window, or opened with a double click.
    fn bring(&mut self, path: std::path::PathBuf) {
        // It must not take anybody away from a game, least of all from one with somebody else.
        if self.table.playing() && (self.nav.screen == Screen::Game || self.table.far()) {
            let (now, text) = (self.now(), self.t().open_later);
            self.nav.note(text, now);
        } else {
            self.files.open(path);
        }
    }
}

pub fn draw(
    mut contexts: EguiContexts,
    mut s: Shared,
    camera: Single<(&Camera, &GlobalTransform), With<BoardCamera>>,
    mut dropped: MessageReader<bevy::window::FileDragAndDrop>,
    mut icons: Local<Option<Icons>>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    if icons.is_none() {
        *icons = Some(Icons::load(&ctx));
    }
    let icons = icons.as_ref().expect("loaded above");
    ctx.accesskit_node_builder(egui::accesskit_root_id(), |window| window.set_label("Pawntale"));
    if ctx.zoom_factor() != s.settings.zoom {
        ctx.set_zoom_factor(s.settings.zoom);
    }
    for event in dropped.read() {
        if let bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } = event {
            s.bring(path_buf.clone());
        }
    }
    for path in crate::opened::take() {
        s.bring(path);
    }
    s.receive_files();
    keys::read(&ctx, &mut s);

    let mut root = Ui::new(
        ctx.clone(),
        "root".into(),
        UiBuilder::new().layer_id(LayerId::background()).max_rect(ctx.content_rect()),
    );
    let sight = Sight { camera: camera.0, at: camera.1 };
    match s.nav.screen {
        Screen::Home => home::draw(&mut root, &mut s, icons),
        Screen::Game if s.table.purpose == Purpose::Study => study::draw(&mut root, &mut s, icons, &sight),
        Screen::Game => game::draw(&mut root, &mut s, icons, &sight),
        Screen::Library => library::draw(&mut root, &mut s),
        Screen::Editor => editor::draw(&mut root, &mut s, icons, &sight),
        Screen::Settings => settings::draw(&mut root, &mut s),
        Screen::Scenes => scenes::draw(&mut root, &mut s),
        Screen::Invite => invite::draw(&mut root, &mut s),
    }
    dialogs::draw(&ctx, &mut s, icons);
    invite::question(&ctx, &mut s);
    note(&ctx, &mut s);
    s.nav.pressed.clear();
    s.nav.focused = ctx.memory(|m| m.focused().is_some());
    Ok(())
}

/// A number that nobody can guess. Good enough to throw a coin or to shuffle pieces.
fn chance() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros())
}

/// The bar at the top of every screen except the first.
fn top_bar(root: &mut Ui, s: &mut Shared, title: &str, right: impl FnOnce(&mut Ui, &mut Shared)) {
    let frame = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(look::EDGE, 8));
    Panel::top("title").resizable(false).show_separator_line(false).frame(frame).show(root, |ui| {
        // The height is fixed, because a row that grows while it is drawn puts the first button too high.
        let size = vec2(ui.available_width(), 44.0);
        ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if s.hit(look::brief(ui, s.t().home, look::Sign::House), keys::Act::Home) {
                let leaving = s.table.playing() && s.table.far();
                if leaving && s.nav.screen == Screen::Game {
                    s.nav.dialog = Some(Dialog::Leave(Screen::Home));
                } else {
                    s.go(Screen::Home);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                keys::button(ui, s);
                sound::button(ui, s);
                right(ui, s);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(6.0);
                    // A few letters of it would not help anybody.
                    if ui.available_width() >= 80.0 {
                        let title = egui::RichText::new(title).font(look::head(22.0)).color(TEXT);
                        ui.add(egui::Label::new(title).truncate());
                    }
                });
            });
        });
    });
}

/// Fills the window behind screens that do not show the board.
fn cover(root: &Ui) {
    root.painter().rect_filled(root.ctx().content_rect(), 0.0, BG);
}

/// Gives the rest of the window to the board and lets it react to the pointer.
fn board_area(root: &mut Ui, s: &mut Shared, sight: Option<&Sight>) -> Rect {
    let r = root.available_rect_before_wrap();
    let zoom = root.ctx().zoom_factor();
    let area = Area::new(r.min.x * zoom, r.min.y * zoom, r.max.x * zoom, r.max.y * zoom);
    if s.view.area != area {
        s.view.area = area;
        root.ctx().request_repaint();
    }
    if let Some(sight) = sight {
        let hit = touchable(root, r);
        let t = s.t();
        let cursor = s.hand.cursor;
        access::describe(root, &hit, s.hand.said.update(&s.table, cursor, t), t);
        let now = s.now();
        touch(root, &hit, sight, &mut s.table, &mut s.hand, &mut s.view, &mut s.theatre, now);
    }
    r
}

/// The board as something that can be clicked on and that can have the keyboard.
fn touchable(root: &Ui, r: Rect) -> egui::Response {
    let id = Id::new(access::BOARD);
    let hit = root.interact(r, id, Sense::click_and_drag());
    look::focus_ring(root, &hit, r.shrink(4.0), 12.0);
    // On the board, the arrow keys move from square to square instead of to the next button.
    let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
    root.ctx().memory_mut(|m| m.set_focus_lock_filter(id, arrows));
    hit
}

/// A message that disappears by itself. At the top it covers neither the board nor a clock.
fn note(ctx: &egui::Context, s: &mut Shared) {
    let now = s.now();
    let Some((text, until)) = &s.nav.note else { return };
    if now >= *until {
        s.nav.note = None;
        return;
    }
    egui::Area::new("note".into()).anchor(Align2::CENTER_TOP, vec2(0.0, 8.0)).order(egui::Order::Tooltip).show(
        ctx,
        |ui| {
            egui::Frame::NONE.fill(TEXT).corner_radius(12).inner_margin(egui::Margin::symmetric(18, 12)).show(
                ui,
                |ui| {
                    // The area is as wide as its content, so the text would break after every word.
                    ui.set_max_width((ctx.content_rect().width() - 80.0).min(520.0));
                    let text = egui::RichText::new(text).font(bold(15.0)).color(BG);
                    ui.label(text);
                },
            );
        },
    );
}

/// How long the app may sleep until the interface has to be drawn again.
pub fn next_change(nav: &Nav, link: &Link, now: Duration) -> Option<Duration> {
    let note = nav.note.as_ref().map(|n| n.1.saturating_sub(now));
    let replay = nav.replay.next().map(|n| n.saturating_sub(now));
    let waits = link.interrupted || matches!(link.meeting, Meeting::Preparing | Meeting::Joining | Meeting::Calling(_));
    let link = link.next_change().map(|n| n.saturating_sub(now).max(Duration::from_millis(50)));
    let waits = nav.screen == Screen::Invite || waits;
    note.into_iter().chain(replay).chain(link).chain(waits.then_some(look::STEP)).min()
}

pub use study::advance;
