//! The Trace window: start page, top bar, the open plan with undo, saving,
//! autosave and recovery. The drawing is in `canvas.rs`, the side panels in
//! `panels.rs`, cable list and print in `pages.rs`.

use crate::canvas::Canvas;
use crate::racks::Racks;
use crate::settings::{self, Settings};
use crate::theme;
use crate::ui_buttons::{button, Icon};
use crate::ui_kit::{self, c, sp, ts, Status};
use egui::{Key, KeyboardShortcut, Modifiers, RichText, ViewportCommand};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tr_core::checks::{self, Problem};
use tr_core::document::Document;
use tr_core::graph::{self, Failure, Graph, Path as SignalPath, Target};
use tr_core::layout::View;
use tr_core::model::{Clip, Device, Id, Project};
use tr_core::rack::Kit;
use tr_core::{demo, project};

/// Unsaved changes are written to the autosave file this often.
const AUTOSAVE_EVERY: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Draw,
    Racks,
    Trace,
    Failure,
    Checks,
    Cables,
    Print,
}

impl Mode {
    pub const ALL: [Mode; 7] = [
        Mode::Draw,
        Mode::Racks,
        Mode::Trace,
        Mode::Failure,
        Mode::Checks,
        Mode::Cables,
        Mode::Print,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Mode::Draw => "Draw",
            Mode::Racks => "Racks",
            Mode::Trace => "Follow",
            Mode::Failure => "Failure",
            Mode::Checks => "Checks",
            Mode::Cables => "Cables",
            Mode::Print => "Print",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Mode::Draw => Icon::Edit,
            Mode::Racks => Icon::Grid,
            Mode::Trace => Icon::Link,
            Mode::Failure => Icon::Power,
            Mode::Checks => Icon::Check,
            Mode::Cables => Icon::List,
            Mode::Print => Icon::Print,
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Mode::Draw => "Place devices and connect them",
            Mode::Racks => "Put racks together from devices",
            Mode::Trace => "Follow a signal from its source to where it ends up",
            Mode::Failure => "Switch something off and see what is lost",
            Mode::Checks => "What looks wrong in the plan",
            Mode::Cables => "Every cable, and what to pack",
            Mode::Print => "PDF and PNG",
        }
    }
}

/// What to do once unsaved changes are dealt with.
#[derive(Clone, Debug, PartialEq)]
enum After {
    New,
    DemoStream,
    DemoConcert,
    Open(Option<PathBuf>),
    Close,
    Quit,
}

enum Modal {
    /// An autosave newer than the file exists.
    Recover {
        path: PathBuf,
        project: Box<Project>,
    },
    Unsaved(After),
    /// Throw the untitled plan of last time away?
    DiscardRecovery,
    DeleteSheet(Id),
    Message(String),
}

/// Something worked out, and what it was worked out from.
type Kept<K, V> = Option<(K, Arc<V>)>;

/// Worked out once per state of the plan.
#[derive(Default)]
struct Cache {
    view: Kept<(u64, Id), View>,
    problems: Kept<u64, Vec<Problem>>,
    path: Kept<(u64, Target), SignalPath>,
    points: Kept<(u64, Id), Vec<(Id, usize)>>,
    failure: Kept<(u64, Vec<Id>), Failure>,
}

pub struct App {
    pub doc: Option<Document>,
    pub mode: Mode,
    pub sheet: Id,
    /// Selected devices, cables and areas.
    pub selected: HashSet<Id>,
    /// What is followed.
    pub target: Option<Target>,
    /// Switched off in the failure view (never saved).
    pub off: HashSet<Id>,
    /// The check that is shown in the plan.
    pub problem: Option<usize>,
    pub canvas: Canvas,
    pub settings: Settings,
    /// The user's own devices.
    pub library: Vec<Device>,
    /// The user's own racks.
    pub kits: Vec<Kit>,
    pub racks: Racks,
    pub(crate) search: String,
    pub(crate) clip: Clip,
    pub print: crate::pages::PrintState,
    /// File dialogs (off in tests).
    pub dialogs: bool,
    cache: Cache,
    modal: Option<Modal>,
    toast: Option<(String, bool, Instant)>,
    last_autosave: Instant,
    allow_close: bool,
    window_title: String,
    /// An untitled plan that was not saved last time.
    pub untitled_recovery: Option<Project>,
    recovery_file: Option<PathBuf>,
    /// The untitled autosave on disk is the open plan's.
    untitled_saved: bool,
    /// The state of the plan last written as an autosave.
    autosaved: u64,
}

impl App {
    pub fn new(ctx: &egui::Context, open: Option<PathBuf>) -> Self {
        theme::apply(ctx);
        settings::set_untitled_aside();
        let recovery = settings::set_aside()
            .into_iter()
            .find_map(|p| project::load(&p).ok().map(|x| (p, x)));
        let (recovery_file, untitled_recovery) = recovery.unzip();
        let mut app = App {
            doc: None,
            mode: Mode::Draw,
            sheet: 1,
            selected: HashSet::new(),
            target: None,
            off: HashSet::new(),
            problem: None,
            canvas: Canvas::default(),
            settings: Settings::load(),
            library: settings::load_library(),
            kits: settings::load_racks(),
            racks: Racks::default(),
            search: String::new(),
            clip: Clip::default(),
            print: Default::default(),
            dialogs: true,
            cache: Cache::default(),
            modal: None,
            toast: None,
            last_autosave: Instant::now(),
            allow_close: false,
            window_title: String::new(),
            untitled_recovery,
            recovery_file,
            untitled_saved: false,
            autosaved: 0,
        };
        if let Some(p) = open {
            app.open_path(&p);
        }
        app
    }

    // ------------------------------------------------------------------
    // Worked out from the plan

    pub fn view(&mut self) -> Arc<View> {
        let Some(d) = &self.doc else {
            return Arc::default();
        };
        let key = (d.generation, self.sheet);
        match &self.cache.view {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let v = Arc::new(View::new(&d.project, self.sheet));
                self.cache.view = Some((key, v.clone()));
                v
            }
        }
    }

    pub fn problems(&mut self) -> Arc<Vec<Problem>> {
        let Some(d) = &self.doc else {
            return Arc::default();
        };
        match &self.cache.problems {
            Some((k, v)) if *k == d.generation => v.clone(),
            _ => {
                let v = Arc::new(checks::check(&d.project));
                self.cache.problems = Some((d.generation, v.clone()));
                v
            }
        }
    }

    pub fn path(&mut self) -> Option<Arc<SignalPath>> {
        let (d, t) = (self.doc.as_ref()?, self.target?);
        let key = (d.generation, t);
        Some(match &self.cache.path {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let g = Graph::new(&d.project, &HashSet::new());
                let v = Arc::new(g.trace(&d.project, t));
                self.cache.path = Some((key, v.clone()));
                v
            }
        })
    }

    /// What has no spare on the way to `device`.
    pub fn single_points(&mut self, device: Id) -> Arc<Vec<(Id, usize)>> {
        let Some(d) = &self.doc else {
            return Arc::default();
        };
        let key = (d.generation, device);
        match &self.cache.points {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let v = Arc::new(graph::single_points(&d.project, device));
                self.cache.points = Some((key, v.clone()));
                v
            }
        }
    }

    pub fn failure(&mut self) -> Arc<Failure> {
        let Some(d) = &self.doc else {
            return Arc::default();
        };
        let mut off: Vec<Id> = self.off.iter().copied().collect();
        off.sort_unstable();
        let key = (d.generation, off);
        match &self.cache.failure {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let v = Arc::new(graph::fail(&d.project, &self.off));
                self.cache.failure = Some((key, v.clone()));
                v
            }
        }
    }

    // ------------------------------------------------------------------
    // Plan files

    pub fn new_project(&mut self) {
        self.request(After::New);
    }
    pub fn open_demo_stream(&mut self) {
        self.request(After::DemoStream);
    }
    pub fn open_demo_concert(&mut self) {
        self.request(After::DemoConcert);
    }
    /// Open a plan (asks first when there are unsaved changes).
    pub fn open(&mut self, path: Option<PathBuf>) {
        self.request(After::Open(path));
    }
    pub fn close_project(&mut self) {
        self.request(After::Close);
    }

    fn request(&mut self, after: After) {
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            self.modal = Some(Modal::Unsaved(after));
        } else {
            self.run(after);
        }
    }

    /// Go on: the changes are saved, or the person does not want them.
    fn run(&mut self, after: After) {
        match after {
            After::New => self.set_doc(Document::new(Project::default())),
            After::DemoStream => self.set_doc(Document::new(demo::stream())),
            After::DemoConcert => self.set_doc(Document::new(demo::concert())),
            After::Open(Some(path)) => self.open_path(&path),
            After::Open(None) => {
                if let Some(path) = self.pick_open() {
                    self.open_path(&path);
                }
            }
            After::Close => self.forget_current(),
            After::Quit => {
                self.forget_current();
                self.allow_close = true;
            }
        }
    }

    /// Close the open plan; its autosave goes with it.
    fn forget_current(&mut self) {
        if let Some(d) = self.doc.take() {
            if let (Some(p), true) = (&d.path, d.dirty) {
                let _ = std::fs::remove_file(project::autosave_path(p));
            }
            if d.path.is_none() {
                self.discard_untitled_autosave();
            }
        }
    }

    pub fn set_doc(&mut self, doc: Document) {
        self.forget_current();
        self.sheet = doc.project.sheets.first().map_or(1, |s| s.id);
        self.doc = Some(doc);
        // Ids repeat from plan to plan: nothing kept per id may stay.
        self.mode = Mode::Draw;
        self.selected.clear();
        self.target = None;
        self.off.clear();
        self.problem = None;
        self.cache = Cache::default();
        self.canvas = Canvas::default();
        self.racks = Racks::default();
        self.print = Default::default();
        self.last_autosave = Instant::now();
    }

    /// Open `path` directly (no unsaved-changes question).
    pub fn open_path(&mut self, path: &Path) {
        match Document::open(path) {
            Ok(doc) => {
                self.settings.remember(path);
                self.set_doc(doc);
                if let Some(p) = project::recoverable(path) {
                    if self.doc.as_ref().is_some_and(|d| d.project != p) {
                        self.modal = Some(Modal::Recover {
                            path: path.to_path_buf(),
                            project: Box::new(p),
                        });
                    }
                }
            }
            Err(e) => {
                let mut text = format!("Could not open the plan.\n\n{e}");
                if let Some(b) = project::newest_backup(path) {
                    text.push_str(&format!(
                        "\n\nThe newest backup that can be opened is\n{}",
                        b.display()
                    ));
                }
                self.modal = Some(Modal::Message(text));
            }
        }
    }

    /// Continue the untitled plan that was not saved.
    pub fn recover_untitled(&mut self) {
        if let Some(p) = self.untitled_recovery.take() {
            let mut doc = Document::new(p);
            doc.dirty = true;
            self.set_doc(doc);
            // It is this plan's autosave now.
            if self.write_autosave().is_ok() {
                if let Some(f) = self.recovery_file.take() {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
    }

    /// Save; asks for a file when the plan has none yet. True when saved.
    pub fn save(&mut self) -> bool {
        if self.doc.as_ref().is_some_and(|d| d.path.is_some()) {
            self.save_to(None)
        } else {
            self.save_as()
        }
    }

    pub fn save_as(&mut self) -> bool {
        match self.pick_save(project::EXTENSION, "Trace plan") {
            Some(p) => self.save_to(Some(&project::with_extension(&p))),
            None => false,
        }
    }

    /// Save to `path` (or the current file).
    pub fn save_to(&mut self, path: Option<&Path>) -> bool {
        let Some(doc) = self.doc.as_mut() else {
            return false;
        };
        let was_untitled = doc.path.is_none();
        match doc.save(path) {
            Ok(saved) => {
                self.settings.remember(&saved);
                if was_untitled {
                    self.discard_untitled_autosave();
                }
                self.notify(format!("Saved {}", saved.display()), false);
                true
            }
            Err(e) => {
                self.modal = Some(Modal::Message(format!("Could not save.\n\n{e}")));
                false
            }
        }
    }

    fn discard_untitled_autosave(&mut self) {
        if std::mem::take(&mut self.untitled_saved) {
            if let Some(p) = settings::untitled_autosave() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    fn autosave(&mut self) {
        let Some(doc) = self.doc.as_ref() else { return };
        if !doc.dirty
            || doc.generation == self.autosaved
            || self.last_autosave.elapsed() < AUTOSAVE_EVERY
        {
            return;
        }
        self.last_autosave = Instant::now();
        if let Err(e) = self.write_autosave() {
            self.notify(format!("Autosave failed: {e}"), true);
        }
    }

    fn write_autosave(&mut self) -> Result<(), project::FileError> {
        let Some(doc) = self.doc.as_ref() else {
            return Ok(());
        };
        match &doc.path {
            Some(p) => project::autosave(&doc.project, p)?,
            None => {
                if let Some(p) = settings::untitled_autosave() {
                    let text = project::to_string(&doc.project)?;
                    project::atomic_write(&p, text.as_bytes())?;
                    self.untitled_saved = true;
                }
            }
        }
        self.autosaved = doc.generation;
        Ok(())
    }

    /// The program ends. Unsaved changes that nobody was asked about (the
    /// system shuts down, Cmd+Q) are there again next time.
    pub fn on_exit(&mut self) {
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            let _ = self.write_autosave();
        }
    }

    pub fn undo(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.undo();
        }
        self.after_jump();
    }

    pub fn redo(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.redo();
        }
        self.after_jump();
    }

    /// The plan is another one now: nothing may point to what is gone.
    pub(crate) fn after_jump(&mut self) {
        let Some(d) = &self.doc else { return };
        let p = &d.project;
        if p.sheet(self.sheet).is_none() {
            self.sheet = p.sheets.first().map_or(1, |s| s.id);
        }
        let there = |id: &Id| {
            p.device(*id).is_some() || p.cable(*id).is_some() || p.areas.iter().any(|a| a.id == *id)
        };
        self.selected.retain(there);
        self.off.retain(there);
        self.racks.current = self.racks.current.filter(|r| p.rack(*r).is_some());
        self.racks.held = self.racks.held.take().filter(|x| p.device(x.id).is_some());
        if let Some(t) = self.target {
            let ok = match t {
                Target::Device(d) => p.device(d).is_some(),
                Target::Port(e) => p.port(e).is_some(),
                Target::Cable(c) => p.cable(c).is_some(),
            };
            if !ok {
                self.target = None;
            }
        }
    }

    pub fn notify(&mut self, text: String, error: bool) {
        self.toast = Some((text, error, Instant::now()));
    }

    fn pick_open(&self) -> Option<PathBuf> {
        if !self.dialogs {
            return None;
        }
        let mut d = rfd::FileDialog::new()
            .set_title("Open plan")
            .add_filter("Trace plan", &[project::EXTENSION]);
        if let Some(dir) = &self.settings.last_dir {
            d = d.set_directory(dir);
        }
        d.pick_file()
    }

    pub(crate) fn pick_save(&self, extension: &str, what: &str) -> Option<PathBuf> {
        if !self.dialogs {
            return None;
        }
        let name = self.doc.as_ref().map_or("Untitled".into(), |d| d.title());
        // No folders by accident ("AC/DC").
        let name = name.replace(['/', '\\', ':'], "-");
        let mut d = rfd::FileDialog::new()
            .set_title("Save")
            .add_filter(what, &[extension])
            .set_file_name(format!("{name}.{extension}"));
        if let Some(dir) = &self.settings.last_dir {
            d = d.set_directory(dir);
        }
        d.save_file()
    }

    /// Write an export and say so.
    pub(crate) fn export(&mut self, path: &Path, data: Result<Vec<u8>, String>) {
        let done = data.and_then(|d| project::atomic_write(path, &d).map_err(|e| e.to_string()));
        match done {
            Ok(()) => self.notify(format!("Saved {}", path.display()), false),
            Err(e) => self.modal = Some(Modal::Message(format!("Could not export.\n\n{e}"))),
        }
    }

    // ------------------------------------------------------------------
    // Frame

    /// Everything that is not drawing: shortcuts, autosave, title, closing.
    pub fn logic(&mut self, ctx: &egui::Context) {
        let cmd = |key| KeyboardShortcut::new(Modifiers::COMMAND, key);
        let cmd_shift = |key| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, key);
        if self.modal.is_none() {
            let (save_as, save, open, new) = ctx.input_mut(|i| {
                (
                    i.consume_shortcut(&cmd_shift(Key::S)),
                    i.consume_shortcut(&cmd(Key::S)),
                    i.consume_shortcut(&cmd(Key::O)),
                    i.consume_shortcut(&cmd(Key::N)),
                )
            });
            if save_as && self.doc.is_some() {
                self.save_as();
            } else if save && self.doc.is_some() {
                self.save();
            }
            if open {
                self.open(None);
            }
            if new {
                self.new_project();
            }
            // Undo / redo, unless a text field handles them itself.
            if !ctx.text_edit_focused() {
                let (redo, undo) = ctx.input_mut(|i| {
                    (
                        i.consume_shortcut(&cmd_shift(Key::Z)) || i.consume_shortcut(&cmd(Key::Y)),
                        i.consume_shortcut(&cmd(Key::Z)),
                    )
                });
                if redo {
                    self.redo();
                } else if undo {
                    self.undo();
                }
            }
        }
        // Files dropped on the window or handed over by the system.
        let mut files = crate::open_files::take();
        files.extend(ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect::<Vec<_>>()
        }));
        if let Some(p) = files
            .into_iter()
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some(project::EXTENSION))
        {
            if self.modal.is_none() {
                self.open(Some(p));
            }
        }
        self.autosave();

        let title = match &self.doc {
            Some(d) => format!("{}{} - Trace", d.title(), if d.dirty { " *" } else { "" }),
            None => "Trace".to_string(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }

        // Closing the window with unsaved changes asks first.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.doc.as_ref().is_some_and(|d| d.dirty)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.modal.is_none() {
                self.modal = Some(Modal::Unsaved(After::Quit));
            }
        }
        if self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            ctx.request_repaint_after(AUTOSAVE_EVERY);
        }
    }

    pub fn ui_root(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.doc.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme::BG))
                .show(ui, |ui| self.start_page(ui));
        } else {
            let side = |fill| {
                egui::Frame::NONE
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(10, 6))
            };
            egui::Panel::top("top_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(theme::PANEL)
                        .inner_margin(egui::Margin::symmetric(12, 7)),
                )
                .show(ui, |ui| self.top_bar(ui));
            match self.mode {
                Mode::Cables | Mode::Print => {
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::NONE
                                .fill(theme::BG)
                                .inner_margin(egui::Margin::symmetric(18, 14)),
                        )
                        .show(ui, |ui| {
                            if self.mode == Mode::Cables {
                                self.cables_page(ui);
                            } else {
                                self.print_page(ui);
                            }
                        });
                }
                mode => {
                    if matches!(mode, Mode::Draw | Mode::Racks) {
                        egui::Panel::left("library")
                            .resizable(false)
                            .exact_size(236.0)
                            .frame(side(theme::PANEL))
                            .show(ui, |ui| self.library_panel(ui));
                    }
                    egui::Panel::right("side")
                        .resizable(false)
                        .exact_size(312.0)
                        .frame(side(theme::PANEL))
                        .show(ui, |ui| self.side_panel(ui));
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(theme::BG))
                        .show(ui, |ui| {
                            if mode == Mode::Racks {
                                self.racks_ui(ui);
                            } else {
                                self.canvas_ui(ui);
                            }
                        });
                }
            }
        }
        self.modals(&ctx);
        self.draw_toast(&ctx);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let (title, dirty, can_undo, can_redo) = match &self.doc {
            Some(d) => (d.title(), d.dirty, d.can_undo(), d.can_redo()),
            None => return,
        };
        let bad = self
            .problems()
            .iter()
            .filter(|x| x.level != checks::Level::Note)
            .count();
        let size = egui::vec2(ui.available_width(), crate::ui_buttons::H);
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(size, right, |ui| {
            // Narrow windows: the modes keep their words, these two have
            // icons everybody knows.
            let narrow = ui.available_width() < 1120.0;
            let save = if narrow {
                crate::ui_buttons::icon_only(Icon::Save, "Save")
            } else {
                button(Icon::Save, "Save")
            };
            // The colour comes with the changes.
            let save = if dirty { save } else { save.quiet() };
            if ui.add(save).on_hover_text("Save (Cmd/Ctrl+S)").clicked() {
                self.save();
            }
            ui.add_space(sp::XS);
            let redo = crate::ui_buttons::icon_only(Icon::Redo, "Redo (Cmd/Ctrl+Shift+Z)").quiet();
            if ui.add_enabled(can_redo, redo).clicked() {
                self.redo();
            }
            let undo = crate::ui_buttons::icon_only(Icon::Undo, "Undo (Cmd/Ctrl+Z)").quiet();
            if ui.add_enabled(can_undo, undo).clicked() {
                self.undo();
            }
            ui.add_space(sp::S);
            // Added from the right, so backwards.
            for m in Mode::ALL.into_iter().rev() {
                let name = match m {
                    Mode::Checks if bad > 0 => format!("Checks ({bad})"),
                    m => m.label().into(),
                };
                let b = button(m.icon(), name).selected(self.mode == m);
                if ui.add(b).on_hover_text(m.hint()).clicked() {
                    self.set_mode(m);
                }
            }
            let size = ui.available_size_before_wrap();
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(size, left, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(26.0), egui::Sense::hover());
                mark(ui.painter(), rect);
                let file = if narrow {
                    crate::ui_buttons::icon_only(Icon::Folder, "File")
                } else {
                    button(Icon::Folder, "File")
                };
                let file = ui.add(file.quiet());
                egui::Popup::menu(&file).show(|ui| self.file_menu(ui));
                ui.add_space(sp::XS);
                ui.scope(|ui| {
                    // "unsaved" next to it; without room for that the colour of
                    // Save says it.
                    let word = if dirty && !narrow { 76.0 } else { 4.0 };
                    ui.set_max_width((ui.available_width() - word).max(30.0));
                    ui.add(egui::Label::new(ui_kit::strong(title)).truncate());
                });
                if dirty && !narrow {
                    ui_kit::status(ui, Status::Warn, "unsaved", ts::META);
                }
            });
        });
    }

    pub fn set_mode(&mut self, m: Mode) {
        if self.mode == m {
            return;
        }
        // What is selected is what one wants to follow.
        if m == Mode::Trace {
            if let (Some(d), 1) = (&self.doc, self.selected.len()) {
                if let Some(&id) = self.selected.iter().next() {
                    if d.project.device(id).is_some() {
                        self.target = Some(Target::Device(id));
                    } else if d.project.cable(id).is_some() {
                        self.target = Some(Target::Cable(id));
                    }
                }
            }
        }
        // A device in a rack, and only that.
        if m == Mode::Racks {
            let p = self.doc.as_ref().map(|d| &d.project);
            let at = |id: &Id| p?.device(*id)?.mount.map(|m| m.rack);
            let first = p.and_then(|p| p.racks.first()).map(|r| r.id);
            match (self.selected.len(), self.selected.iter().find_map(at)) {
                (1, Some(rack)) => self.racks.current = Some(rack),
                _ => {
                    self.racks.current = self.racks.current.or(first);
                    self.selected.clear();
                }
            }
        }
        // Drawers and panels are not in the drawing.
        if self.mode == Mode::Racks {
            if let Some(d) = &self.doc {
                let seen = |id: &Id| d.project.device(*id).is_some_and(|d| !d.places.is_empty());
                self.selected.retain(seen);
            }
        }
        self.mode = m;
        self.problem = None;
        self.racks.held = None;
        self.canvas.stop();
    }

    /// The File menu: like the other suite apps.
    fn file_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(220.0);
        if ui.button("Start screen").clicked() {
            ui.close();
            self.close_project();
        }
        ui.separator();
        let item = |ui: &mut egui::Ui, text: &str, keys: &str| {
            let hit = ui
                .add(egui::Button::new(text).shortcut_text(keys))
                .clicked();
            if hit {
                ui.close();
            }
            hit
        };
        if item(ui, "New plan", "Cmd/Ctrl+N") {
            self.new_project();
        }
        if item(ui, "Open…", "Cmd/Ctrl+O") {
            self.open(None);
        }
        ui.separator();
        if item(ui, "Save", "Cmd/Ctrl+S") {
            self.save();
        }
        if item(ui, "Save as…", "Cmd/Ctrl+Shift+S") {
            self.save_as();
        }
    }

    // ------------------------------------------------------------------
    // Dialogs

    fn modals(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        let mut keep = true;
        let mut then: Option<After> = None;
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(18));
        let dialog = egui::Modal::new(egui::Id::unique("app_modal")).frame(frame);
        dialog.show(ctx, |ui| {
            ui.set_width(440.0);
            match &modal {
                Modal::Unsaved(after) => {
                    dialog_title(ui, Icon::Save, "Unsaved changes");
                    let name = self.doc.as_ref().map(|d| d.title()).unwrap_or_default();
                    ui.label(format!("Save the changes to \"{name}\" first?"));
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Save, "Save").primary()).clicked() {
                            keep = false;
                            if self.save() {
                                then = Some(after.clone());
                            }
                        }
                        if ui.add(button(Icon::Close, "Cancel").quiet()).clicked() {
                            keep = false;
                        }
                        if ui.add(button(Icon::Trash, "Don't save").danger()).clicked() {
                            keep = false;
                            then = Some(after.clone());
                        }
                    });
                }
                Modal::Recover { path, project } => {
                    dialog_title(ui, Icon::Refresh, "Recover unsaved changes?");
                    ui.label(format!(
                        "Trace was not closed properly. There are newer, unsaved changes to {}.",
                        path.display()
                    ));
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Refresh, "Recover").primary()).clicked() {
                            keep = false;
                            if let Some(d) = self.doc.as_mut() {
                                let p = (**project).clone();
                                d.edit("recover", |x| *x = p);
                            }
                            self.after_jump();
                        }
                        let b = button(Icon::File, "Keep the saved file").quiet();
                        if ui.add(b).clicked() {
                            keep = false;
                            let _ = std::fs::remove_file(project::autosave_path(path));
                        }
                    });
                }
                Modal::DiscardRecovery => {
                    dialog_title(ui, Icon::Trash, "Discard the unsaved plan?");
                    ui.label("The untitled plan from last time is deleted. This cannot be undone.");
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Trash, "Discard").danger()).clicked() {
                            keep = false;
                            self.untitled_recovery = None;
                            if let Some(f) = self.recovery_file.take() {
                                let _ = std::fs::remove_file(f);
                            }
                        }
                        if ui.add(button(Icon::Close, "Cancel").quiet()).clicked() {
                            keep = false;
                        }
                    });
                }
                Modal::DeleteSheet(id) => {
                    dialog_title(ui, Icon::Trash, "Delete this sheet?");
                    ui.label("Devices that are on no other sheet are deleted with it. Undo brings them back.");
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Trash, "Delete sheet").danger()).clicked() {
                            keep = false;
                            if let Some(d) = self.doc.as_mut() {
                                d.seal();
                                d.edit("sheet:delete", |p| p.remove_sheet(*id));
                            }
                            self.after_jump();
                        }
                        if ui.add(button(Icon::Close, "Cancel").quiet()).clicked() {
                            keep = false;
                        }
                    });
                }
                Modal::Message(text) => {
                    egui::ScrollArea::vertical()
                        .max_height((ctx.content_rect().height() - 160.0).max(120.0))
                        .show(ui, |ui| ui.label(text));
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Check, "OK").primary()).clicked() {
                            keep = false;
                        }
                    });
                }
            }
        });
        if keep && self.modal.is_none() {
            self.modal = Some(modal);
        }
        if let Some(after) = then {
            self.run(after);
        }
    }

    pub(crate) fn ask_discard_recovery(&mut self) {
        self.modal = Some(Modal::DiscardRecovery);
    }
    pub(crate) fn ask_delete_sheet(&mut self, id: Id) {
        self.modal = Some(Modal::DeleteSheet(id));
    }
    /// Whether a dialog is open.
    pub fn modal_open(&self) -> bool {
        self.modal.is_some()
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((text, error, since)) = &self.toast else {
            return;
        };
        let ttl = if *error { 8.0 } else { 3.0 };
        if since.elapsed().as_secs_f32() > ttl {
            self.toast = None;
            return;
        }
        let (fill, line, icon, ink) = if *error {
            (
                c::dim(theme::ERROR),
                theme::ERROR,
                Icon::Warning,
                theme::ERROR,
            )
        } else {
            (theme::CARD, theme::LINE, Icon::Check, theme::ACCENT)
        };
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -18.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, line))
                    .corner_radius(crate::ui_kit::r::M)
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(640.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui
                                .allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
                            crate::ui_buttons::paint(ui.painter(), r, icon, ink);
                            ui.add(egui::Label::new(ui_kit::strong(text.clone())).wrap());
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn dialog_title(ui: &mut egui::Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(20.0), egui::Sense::hover());
        crate::ui_buttons::paint(ui.painter(), r.shrink(1.5), icon, theme::ACCENT);
        ui.label(RichText::new(text).size(ts::TITLE).color(c::TEXT_STRONG));
    });
    ui.add_space(sp::XS);
}

fn dialog_buttons(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(sp::M);
    ui.horizontal(add);
}

/// Trace's mark: a path from one point to two others, one of them lit.
pub fn mark(p: &egui::Painter, rect: egui::Rect) {
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) * rect.width();
    let w = rect.width();
    let line = |to: egui::Pos2, color| {
        let pts = vec![
            at(0.2, 0.5),
            at(0.5, 0.5),
            egui::pos2(at(0.5, 0.5).x, to.y),
            to,
        ];
        p.add(egui::Shape::line(pts, egui::Stroke::new(w * 0.085, color)));
    };
    line(at(0.8, 0.8), c::OFF);
    line(at(0.8, 0.2), theme::BRAND);
    for (x, y, k) in [
        (0.8, 0.8, c::OFF),
        (0.2, 0.5, theme::BRAND),
        (0.8, 0.2, theme::BRAND),
    ] {
        p.circle_filled(at(x, y), w * 0.13, k);
    }
}
