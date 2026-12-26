//! The drawing: pan and zoom, selecting, moving, connecting.

use crate::app::{App, Mode};
use crate::theme;
use crate::ui_buttons::{button, icon_only, Icon};
use crate::ui_kit::{c, sp};
use egui::{vec2, Color32, CornerRadius, FontId, Key, PointerButton, Pos2, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use tr_core::checks::Level;
use tr_core::graph::{State, Target};
use tr_core::layout::{area_rect, pt, Pt, Rect, View, GRID};
use tr_core::model::{Area, Device, End, Id, Project};
use tr_core::project::MAX_XY;
use tr_core::scene::{draw, Anchor, Mark, Marks, Prim, Rgb, DARK};

const ZOOM: std::ops::RangeInclusive<f32> = 0.1..=3.0;

/// Below this zoom only the names are written, larger than they would be.
const NAMES_ONLY: f32 = 0.45;

/// What the pointer is doing.
#[derive(Clone, Debug, Default)]
enum Doing {
    #[default]
    Nothing,
    Pan,
    /// Where everything was when it started.
    Move {
        start: Pt,
        places: Vec<(Id, Pt)>,
    },
    Wire(End),
    Marquee(Pt),
    NewArea(Pt),
    Resize(Id),
}

pub struct Canvas {
    /// The point of the plan in the top left corner, and the scale.
    pub origin: Pt,
    pub zoom: f32,
    /// Fit the sheet into the window at the next chance.
    pub fit: bool,
    /// Show this device or cable (and select it) at the next chance.
    pub jump: Option<Id>,
    /// The next drag draws an area.
    pub area_tool: bool,
    /// A device being dragged out of the library.
    pub carried: Option<Device>,
    /// Where the canvas is on the screen.
    pub rect: egui::Rect,
    doing: Doing,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            origin: pt(0.0, 0.0),
            zoom: 1.0,
            fit: true,
            jump: None,
            area_tool: false,
            carried: None,
            rect: egui::Rect::NOTHING,
            doing: Doing::Nothing,
        }
    }
}

impl Canvas {
    pub fn to_screen(&self, p: Pt) -> Pos2 {
        self.rect.min + vec2(p.x - self.origin.x, p.y - self.origin.y) * self.zoom
    }
    pub fn to_plan(&self, p: Pos2) -> Pt {
        let d = (p - self.rect.min) / self.zoom;
        pt(self.origin.x + d.x, self.origin.y + d.y)
    }
    pub fn stop(&mut self) {
        self.doing = Doing::Nothing;
        self.area_tool = false;
        self.carried = None;
    }
    fn show(&mut self, r: Rect, largest: f32) {
        let size = self.rect.size();
        let z = (size.x / r.w.max(1.0)).min(size.y / r.h.max(1.0));
        self.zoom = z.min(largest).clamp(*ZOOM.start(), *ZOOM.end());
        self.center(r.center());
    }
    fn center(&mut self, p: Pt) {
        let size = self.rect.size() / self.zoom;
        self.origin = pt(p.x - size.x / 2.0, p.y - size.y / 2.0);
    }
    fn zoom_by(&mut self, f: f32, around: Pos2) {
        let before = self.to_plan(around);
        self.zoom = (self.zoom * f).clamp(*ZOOM.start(), *ZOOM.end());
        let after = self.to_plan(around);
        self.origin.x += before.x - after.x;
        self.origin.y += before.y - after.y;
    }
}

fn snap(v: f32) -> f32 {
    ((v / GRID).round() * GRID).clamp(-MAX_XY, MAX_XY)
}

fn rgb(k: Rgb) -> Color32 {
    Color32::from_rgb(k[0], k[1], k[2])
}

fn between(a: Pt, b: Pt) -> Rect {
    Rect {
        x: a.x.min(b.x),
        y: a.y.min(b.y),
        w: (a.x - b.x).abs(),
        h: (a.y - b.y).abs(),
    }
}

pub(crate) fn paint(p: &egui::Painter, cv: &Canvas, prims: &[Prim]) {
    let z = cv.zoom;
    let clip = p.clip_rect().expand(20.0);
    for x in prims {
        match x {
            Prim::Box {
                rect,
                round,
                fill,
                line,
            } => {
                let r = egui::Rect::from_min_size(
                    cv.to_screen(pt(rect.x, rect.y)),
                    vec2(rect.w, rect.h) * z,
                );
                if !r.intersects(clip) {
                    continue;
                }
                let round = CornerRadius::same((round * z).round().clamp(0.0, 20.0) as u8);
                if let Some(f) = fill {
                    p.rect_filled(r, round, rgb(*f));
                }
                if let Some((w, k)) = line {
                    p.rect_stroke(
                        r,
                        round,
                        Stroke::new((w * z).max(1.0), rgb(*k)),
                        egui::StrokeKind::Middle,
                    );
                }
            }
            Prim::Line {
                points,
                width,
                color,
                dashed,
            } => {
                let pts: Vec<Pos2> = points.iter().map(|q| cv.to_screen(*q)).collect();
                let s = Stroke::new((width * z).max(1.0), rgb(*color));
                if *dashed {
                    p.extend(egui::Shape::dashed_line(&pts, s, 6.0 * z, 4.0 * z));
                } else {
                    p.add(egui::Shape::line(pts, s));
                }
            }
            Prim::Dot { at, r, fill, line } => {
                let q = cv.to_screen(*at);
                if clip.contains(q) {
                    p.circle(
                        q,
                        r * z,
                        rgb(*fill),
                        Stroke::new((1.5 * z).max(0.8), rgb(*line)),
                    );
                }
            }
            Prim::Text {
                at,
                size,
                color,
                anchor,
                text,
                ..
            } => {
                let px = size * z;
                let q = cv.to_screen(*at);
                // Too small to read anyway.
                if px < if z < NAMES_ONLY { 7.0 } else { 4.5 }
                    || q.y < clip.top()
                    || q.y > clip.bottom()
                {
                    continue;
                }
                let align = match anchor {
                    Anchor::Left => egui::Align2::LEFT_CENTER,
                    Anchor::Middle => egui::Align2::CENTER_CENTER,
                    Anchor::Right => egui::Align2::RIGHT_CENTER,
                };
                p.text(q, align, text, FontId::proportional(px), rgb(*color));
            }
        }
    }
}

impl App {
    /// Colours for what the mode is about.
    fn marks(&mut self) -> Marks {
        let mut m = Marks::default();
        match self.mode {
            Mode::Trace => {
                if let Some(path) = self.path() {
                    m.dim = true;
                    for id in path.devices.iter().chain(&path.cables) {
                        m.marks.insert(*id, Mark::Lit);
                    }
                }
            }
            Mode::Failure if !self.off.is_empty() => {
                let f = self.failure();
                m.dim = false;
                for o in &f.outcomes {
                    let k = match o.state {
                        State::Dead => Mark::Dead,
                        State::Partial => Mark::Partial,
                        State::Backup => Mark::Backup,
                        State::Off | State::Fine | State::Unfed => continue,
                    };
                    m.marks.insert(o.device, k);
                }
                m.marks
                    .extend(f.dead_cables.iter().map(|c| (*c, Mark::Dead)));
                m.marks.extend(f.dark.iter().map(|d| (*d, Mark::Dark)));
                m.marks.extend(self.off.iter().map(|d| (*d, Mark::Off)));
            }
            Mode::Checks => {
                let list = self.problems();
                match self.problem.and_then(|i| list.get(i)) {
                    Some(x) => {
                        let k = if x.level == Level::Error {
                            Mark::Error
                        } else {
                            Mark::Warning
                        };
                        m.dim = true;
                        m.marks.extend(x.about.iter().map(|id| (*id, k)));
                    }
                    None => {
                        // The worst one wins: they are sorted.
                        for x in list.iter().filter(|x| x.level != Level::Note) {
                            let k = if x.level == Level::Error {
                                Mark::Error
                            } else {
                                Mark::Warning
                            };
                            if let Some(id) = x.about.first() {
                                m.marks.entry(*id).or_insert(k);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        m
    }

    pub(crate) fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("sheets")
            .frame(
                egui::Frame::NONE
                    .fill(c::BG1)
                    .inner_margin(egui::Margin::symmetric(8, 5)),
            )
            .show(ui, |ui| self.sheet_bar(ui));
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Plan"));
        let old = std::mem::replace(&mut self.canvas.rect, rect);
        if rect.width() < 10.0 || rect.height() < 10.0 {
            return;
        }
        // A side panel came or went: what is on the screen stays there.
        if old.is_finite() && old.min != rect.min && !self.canvas.fit {
            let d = (rect.min - old.min) / self.canvas.zoom;
            self.canvas.origin.x += d.x;
            self.canvas.origin.y += d.y;
        }
        let view = self.view();
        self.look_around(ui, &resp, &view);
        if !self.modal_open() {
            if self.mode == Mode::Draw {
                self.draw_input(ui, &resp, &view);
                self.keys(ui, &resp);
            } else {
                self.look_input(ui, &resp, &view);
            }
        }
        // With what the input changed.
        let view = self.view();
        let marks = self.marks();
        self.draw_canvas(ui, &resp, &view, &marks);
        self.drop_carried(ui);
    }

    fn sheet_bar(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = &self.doc else { return };
        let sheets: Vec<(Id, String)> = doc
            .project
            .sheets
            .iter()
            .map(|s| {
                (
                    s.id,
                    if s.name.trim().is_empty() {
                        "Untitled".into()
                    } else {
                        s.name.clone()
                    },
                )
            })
            .collect();
        let size = vec2(ui.available_width(), crate::ui_buttons::H_SMALL);
        ui.allocate_ui_with_layout(
            size,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let b = icon_only(Icon::Plus, "Zoom in (Cmd/Ctrl+scroll)")
                    .quiet()
                    .small();
                let mid = self.canvas.rect.center();
                if ui.add(b).clicked() {
                    self.canvas.zoom_by(1.25, mid);
                }
                ui.add_sized(
                    [40.0, 20.0],
                    egui::Label::new(theme::note(format!("{:.0} %", self.canvas.zoom * 100.0))),
                );
                let b = icon_only(Icon::Minus, "Zoom out (Cmd/Ctrl+scroll)")
                    .quiet()
                    .small();
                if ui.add(b).clicked() {
                    self.canvas.zoom_by(0.8, mid);
                }
                if ui
                    .add(button(Icon::Screen, "Fit").quiet().small())
                    .on_hover_text("Show the whole sheet (F)")
                    .clicked()
                {
                    self.canvas.fit = true;
                }
                if self.mode == Mode::Draw {
                    let b = button(Icon::Shape, "Area")
                        .small()
                        .selected(self.canvas.area_tool);
                    if ui
                        .add(b)
                        .on_hover_text("Draw a frame around devices: stage, FOH, control room")
                        .clicked()
                    {
                        self.canvas.area_tool = !self.canvas.area_tool;
                    }
                }
                let size = ui.available_size_before_wrap();
                ui.allocate_ui_with_layout(
                    size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let mut add = false;
                        egui::ScrollArea::horizontal()
                            .id_salt("sheet_tabs")
                            .show(ui, |ui| {
                                for (id, name) in sheets {
                                    let b =
                                        button(Icon::File, name).small().selected(self.sheet == id);
                                    if ui.add(b).clicked() && self.sheet != id {
                                        self.go_to_sheet(id);
                                    }
                                }
                                add = ui
                                    .add(icon_only(Icon::Plus, "New sheet").quiet().small())
                                    .clicked();
                            });
                        if let (true, Some(d)) = (add, self.doc.as_mut()) {
                            d.seal();
                            let n = d.project.sheets.len() + 1;
                            let id = d.edit("sheet:new", |p| p.add_sheet(&format!("Sheet {n}")));
                            self.go_to_sheet(id);
                        }
                    },
                );
            },
        );
        ui.add_space(sp::XS / 4.0);
    }

    pub fn go_to_sheet(&mut self, id: Id) {
        self.sheet = id;
        self.selected.clear();
        self.canvas.fit = true;
        self.canvas.stop();
    }

    /// Show a device or cable, on another sheet if it is not on this one.
    pub fn jump_to(&mut self, id: Id) {
        let Some(d) = &self.doc else { return };
        let p = &d.project;
        let device = match p.cable(id) {
            Some(c) => {
                let here = |d: Id| p.device(d).is_some_and(|d| d.place(self.sheet).is_some());
                if here(c.to.device) && !here(c.from.device) {
                    c.to.device
                } else {
                    c.from.device
                }
            }
            None => id,
        };
        if let Some(d) = p.device(device) {
            if d.place(self.sheet).is_none() {
                if let Some(s) = d.places.first().map(|q| q.sheet) {
                    self.go_to_sheet(s);
                }
            }
        }
        self.canvas.jump = Some(id);
    }

    /// Pan, zoom, fit, jump.
    fn look_around(&mut self, ui: &egui::Ui, resp: &egui::Response, view: &View) {
        if std::mem::take(&mut self.canvas.fit) {
            match view.bounds() {
                Some(b) => self.canvas.show(b.grow(30.0), 1.25),
                None => {
                    self.canvas.zoom = 1.0;
                    self.canvas.origin = pt(0.0, 0.0);
                }
            }
        }
        if let Some(id) = self.canvas.jump.take() {
            let r = view.device(id).map(|b| b.rect).or_else(|| {
                let w = view.wires.iter().find(|w| w.cable == id)?;
                let m = tr_core::scene::middle(&w.points);
                Some(between(m, m))
            });
            if let Some(r) = r {
                let seen = between(
                    self.canvas.to_plan(self.canvas.rect.min),
                    self.canvas.to_plan(self.canvas.rect.max),
                );
                if self.canvas.zoom < 0.5 {
                    self.canvas.zoom = 0.8;
                    self.canvas.center(r.center());
                } else if !seen.holds(&r) {
                    self.canvas.center(r.center());
                }
            }
        }
        if resp.contains_pointer() {
            let (scroll, zoom, at) = ui.input(|i| {
                (
                    i.smooth_scroll_delta(),
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            if zoom != 1.0 {
                self.canvas.zoom_by(zoom, at.unwrap_or(resp.rect.center()));
            } else if scroll != Vec2::ZERO {
                self.canvas.origin.x -= scroll.x / self.canvas.zoom;
                self.canvas.origin.y -= scroll.y / self.canvas.zoom;
            }
        }
        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
            self.pan(resp.drag_delta());
        }
        if !ui.ctx().text_edit_focused()
            && ui.input(|i| i.key_pressed(Key::F) && i.modifiers.is_none())
        {
            self.canvas.fit = true;
            ui.ctx().request_repaint();
        }
    }

    fn pan(&mut self, d: Vec2) {
        self.canvas.origin.x -= d.x / self.canvas.zoom;
        self.canvas.origin.y -= d.y / self.canvas.zoom;
    }

    /// How near is near, in the plan.
    fn reach(&self, px: f32) -> f32 {
        px / self.canvas.zoom
    }

    fn port_near(&self, view: &View, at: Pt) -> Option<End> {
        view.port_at(at, self.reach(9.0).clamp(6.0, 14.0))
            .map(|q| q.end)
    }

    /// Follow, failure and checks: click to choose, drag to look around.
    fn look_input(&mut self, ui: &egui::Ui, resp: &egui::Response, view: &View) {
        if resp.dragged_by(PointerButton::Primary) {
            self.pan(resp.drag_delta());
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) && !ui.ctx().text_edit_focused() {
            self.target = None;
            self.problem = None;
        }
        let Some(at) = resp.interact_pointer_pos().filter(|_| resp.clicked()) else {
            return;
        };
        let at = self.canvas.to_plan(at);
        let port = self.port_near(view, at);
        let device = view.device_at(at).map(|b| b.id);
        let wire = view.wire_at(at, self.reach(7.0)).map(|w| w.cable);
        match self.mode {
            Mode::Trace => {
                self.target = port
                    .map(Target::Port)
                    .or(device.map(Target::Device))
                    .or(wire.map(Target::Cable));
            }
            Mode::Failure => {
                if let Some(id) = device.or(wire) {
                    if !self.off.remove(&id) {
                        self.off.insert(id);
                    }
                }
            }
            _ => {
                let id = device.or(wire);
                self.problem =
                    id.and_then(|id| self.problems().iter().position(|x| x.about.contains(&id)));
            }
        }
    }

    fn draw_input(&mut self, ui: &egui::Ui, resp: &egui::Response, view: &View) {
        let (press, now, shift, space) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.modifiers.shift || i.modifiers.command,
                i.key_down(Key::Space),
            )
        });
        let sheet = self.sheet;
        if resp.clicked() {
            // Typing in a field ends with a click into the plan.
            if let Some(f) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(f));
            }
            if let Some(at) = resp.interact_pointer_pos().map(|q| self.canvas.to_plan(q)) {
                let hit = view
                    .device_at(at)
                    .map(|b| b.id)
                    .or_else(|| view.wire_at(at, self.reach(7.0)).map(|w| w.cable))
                    .or_else(|| area_head(view, at));
                match hit {
                    Some(id) if shift => {
                        if !self.selected.remove(&id) {
                            self.selected.insert(id);
                        }
                    }
                    Some(id) => self.selected = HashSet::from([id]),
                    None if !shift => self.selected.clear(),
                    None => {}
                }
            }
        }
        if let (true, Some(press)) = (resp.drag_started_by(PointerButton::Primary), press) {
            if let Some(f) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(f));
            }
            let at = self.canvas.to_plan(press);
            self.canvas.doing = if space {
                Doing::Pan
            } else if self.canvas.area_tool {
                Doing::NewArea(pt(snap(at.x), snap(at.y)))
            } else if let Some(e) = self.port_near(view, at) {
                Doing::Wire(e)
            } else if let Some(id) = view.device_at(at).map(|b| b.id) {
                self.start_move(id, at, shift)
            } else if let Some(a) = view.areas.iter().rev().find(|a| corner(a).contains(at)) {
                self.selected = HashSet::from([a.id]);
                Doing::Resize(a.id)
            } else if let Some(id) = area_head(view, at) {
                self.start_move(id, at, shift)
            } else {
                if !shift {
                    self.selected.clear();
                }
                Doing::Marquee(at)
            };
            if let Some(d) = self.doc.as_mut() {
                d.seal();
            }
        }
        let Some(at) = now.map(|q| self.canvas.to_plan(q)) else {
            return;
        };
        let doing = self.canvas.doing.clone();
        if resp.dragged_by(PointerButton::Primary) {
            // At the edge the plan moves along.
            if !matches!(doing, Doing::Nothing | Doing::Pan) {
                if let Some(q) = now {
                    let r = self.canvas.rect.shrink(12.0);
                    let out = q - r.clamp(q);
                    if out != Vec2::ZERO {
                        self.pan(-out.clamp(Vec2::splat(-30.0), Vec2::splat(30.0)) * 0.3);
                        ui.ctx().request_repaint();
                    }
                }
            }
            match &doing {
                Doing::Pan => self.pan(resp.drag_delta()),
                Doing::Move { start, places } => {
                    let (dx, dy) = (snap(at.x - start.x), snap(at.y - start.y));
                    if let Some(d) = self.doc.as_mut() {
                        d.edit("move", |p| {
                            for (id, q) in places {
                                move_to(p, sheet, *id, pt(q.x + dx, q.y + dy));
                            }
                        });
                        // Resting with the button down does not split the undo step.
                        d.hold();
                    }
                }
                Doing::Resize(id) => {
                    if let Some(d) = self.doc.as_mut() {
                        d.edit("resize", |p| {
                            if let Some(a) = p.area_mut(*id) {
                                a.w = snap(at.x - a.x).max(80.0);
                                a.h = snap(at.y - a.y).max(60.0);
                            }
                        });
                        d.hold();
                    }
                }
                _ => {}
            }
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            self.canvas.doing = Doing::Nothing;
            match doing {
                Doing::Wire(from) => self.finish_wire(view, from, at),
                Doing::Marquee(start) => {
                    let r = between(start, at);
                    self.selected.extend(
                        view.boxes
                            .iter()
                            .filter(|b| r.touches(&b.rect))
                            .map(|b| b.id),
                    );
                }
                Doing::NewArea(start) => {
                    self.canvas.area_tool = false;
                    let r = between(start, pt(snap(at.x), snap(at.y)));
                    if r.w >= 40.0 && r.h >= 40.0 {
                        self.add_area(r);
                    }
                }
                _ => {}
            }
            if let Some(d) = self.doc.as_mut() {
                d.seal();
            }
        }
    }

    pub(crate) fn add_area(&mut self, r: Rect) {
        let sheet = self.sheet;
        let Some(d) = self.doc.as_mut() else { return };
        d.seal();
        let id = d.edit("area:new", |p| {
            let id = p.alloc_id();
            p.areas.push(Area {
                id,
                sheet,
                name: "Area".into(),
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
            });
            id
        });
        self.selected = HashSet::from([id]);
    }

    fn start_move(&mut self, id: Id, at: Pt, add: bool) -> Doing {
        if !self.selected.contains(&id) {
            if !add {
                self.selected.clear();
            }
            self.selected.insert(id);
        }
        let view = self.view();
        let Some(d) = &self.doc else {
            return Doing::Nothing;
        };
        // An area takes along what is in it.
        let mut ids = self.selected.clone();
        for a in view.areas.iter().filter(|a| self.selected.contains(&a.id)) {
            let r = area_rect(a);
            ids.extend(view.boxes.iter().filter(|b| r.holds(&b.rect)).map(|b| b.id));
        }
        let places = view
            .areas
            .iter()
            .filter(|a| ids.contains(&a.id))
            .map(|a| (a.id, pt(a.x, a.y)))
            .chain(
                d.project
                    .devices
                    .iter()
                    .filter(|d| ids.contains(&d.id))
                    .filter_map(|d| {
                        let q = d.place(self.sheet)?;
                        Some((d.id, pt(q.x, q.y)))
                    }),
            )
            .collect();
        Doing::Move { start: at, places }
    }

    fn finish_wire(&mut self, view: &View, from: End, at: Pt) {
        let Some(d) = self.doc.as_mut() else { return };
        let to = match view.port_at(at, 14.0).map(|q| q.end).filter(|e| *e != from) {
            Some(e) => Some(e),
            None => match view
                .device_at(at)
                .map(|b| b.id)
                .filter(|id| *id != from.device)
            {
                Some(id) => match d.project.free_port_for(from, id) {
                    Some(e) => Some(e),
                    None => {
                        let what = d.project.port(from).map_or("", |q| q.plug.label());
                        let name = d
                            .project
                            .device(id)
                            .map_or(String::new(), |d| d.name.clone());
                        self.notify(format!("{name} has no free port for {what}"), true);
                        return;
                    }
                },
                None => None,
            },
        };
        let Some(to) = to else { return };
        d.seal();
        match d.edit("cable:new", |p| p.connect(from, to)) {
            Ok(id) => self.selected = HashSet::from([id]),
            Err(e) => self.notify(e, true),
        }
    }

    pub(crate) fn delete_selected(&mut self) {
        let sheet = self.sheet;
        let ids = std::mem::take(&mut self.selected);
        let Some(d) = self.doc.as_mut() else { return };
        d.seal();
        let whole = self.mode == Mode::Racks;
        d.edit("delete", |p| {
            if whole {
                // Not from one sheet: the device goes.
                return p.remove(&ids);
            }
            let things: HashSet<Id> = ids
                .iter()
                .copied()
                .filter(|i| p.device(*i).is_none())
                .collect();
            p.remove(&things);
            p.remove_from_sheet(sheet, &ids);
        });
        self.after_jump();
    }

    pub(crate) fn duplicate_selected(&mut self) {
        let sheet = self.sheet;
        let Some(d) = self.doc.as_mut() else { return };
        let clip = d.project.clip(sheet, &self.selected);
        if clip.devices.is_empty() {
            return;
        }
        d.seal();
        self.selected = d.edit("duplicate", |p| p.duplicate(&clip, sheet, 30.0, 30.0));
    }

    fn keys(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        // Somebody types, or a menu or a button has the keys.
        if ui.ctx().text_edit_focused() || ui.memory(|m| m.focused()).is_some_and(|f| f != resp.id)
        {
            return;
        }
        let (mut del, mut all, mut dup, mut esc, mut copy, mut cut, mut paste) = Default::default();
        let mut d = Vec2::ZERO;
        ui.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Copy => copy = true,
                    egui::Event::Cut => cut = true,
                    egui::Event::Paste(_) => paste = true,
                    _ => {}
                }
            }
            del = i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace);
            all = i.modifiers.command && i.key_pressed(Key::A);
            dup = i.modifiers.command && i.key_pressed(Key::D);
            esc = i.key_pressed(Key::Escape);
            let step = if i.modifiers.shift { 5.0 * GRID } else { GRID };
            for (k, v) in [
                (Key::ArrowLeft, vec2(-step, 0.0)),
                (Key::ArrowRight, vec2(step, 0.0)),
                (Key::ArrowUp, vec2(0.0, -step)),
                (Key::ArrowDown, vec2(0.0, step)),
            ] {
                if i.key_pressed(k) {
                    d += v;
                }
            }
        });
        let sheet = self.sheet;
        if esc {
            self.canvas.stop();
            self.selected.clear();
        }
        if all {
            self.selected = self.view().boxes.iter().map(|b| b.id).collect();
        }
        if copy || cut {
            if let Some(doc) = &self.doc {
                let clip = doc.project.clip(sheet, &self.selected);
                if !clip.devices.is_empty() {
                    // The system only sends "paste" when there is a text to paste.
                    let names: Vec<&str> = clip.devices.iter().map(|d| d.name.as_str()).collect();
                    ui.ctx().copy_text(names.join("\n"));
                    self.clip = clip;
                    if cut {
                        self.delete_selected();
                    }
                }
            }
        }
        if paste && !self.clip.devices.is_empty() {
            let clip = self.clip.clone();
            if let Some(doc) = self.doc.as_mut() {
                // Not exactly on top of the originals.
                let mut off = 0.0;
                let first = clip
                    .devices
                    .first()
                    .and_then(|d| d.places.first())
                    .copied()
                    .unwrap_or_default();
                while doc
                    .project
                    .devices
                    .iter()
                    .filter_map(|d| d.place(sheet))
                    .any(|q| q.x == first.x + off && q.y == first.y + off)
                {
                    off += 30.0;
                }
                doc.seal();
                self.selected = doc.edit("paste", |p| p.duplicate(&clip, sheet, off, off));
            }
        }
        if dup {
            self.duplicate_selected();
        }
        if del && !self.selected.is_empty() {
            self.delete_selected();
        }
        if d != Vec2::ZERO && !self.selected.is_empty() {
            if let Doing::Move { places, .. } = self.nudge_places() {
                if let Some(doc) = self.doc.as_mut() {
                    doc.edit("nudge", |p| {
                        for (id, q) in places {
                            move_to(p, sheet, id, pt(q.x + d.x, q.y + d.y));
                        }
                    });
                }
            }
        }
    }

    fn nudge_places(&mut self) -> Doing {
        match self.selected.iter().next().copied() {
            Some(id) => self.start_move(id, pt(0.0, 0.0), true),
            None => Doing::Nothing,
        }
    }

    /// Put a device from the library on the sheet; without a place, near the
    /// middle of what is seen.
    pub fn place_device(&mut self, d: &Device, at: Option<Pt>) {
        let sheet = self.sheet;
        let mut at = at.unwrap_or_else(|| {
            let m = self.canvas.to_plan(self.canvas.rect.center());
            pt(m.x - 80.0, m.y - 40.0)
        });
        at = pt(snap(at.x), snap(at.y));
        let Some(doc) = self.doc.as_mut() else { return };
        while doc
            .project
            .devices
            .iter()
            .filter_map(|d| d.place(sheet))
            .any(|q| q.x == at.x && q.y == at.y)
        {
            at = pt(at.x + 30.0, at.y + 30.0);
        }
        doc.seal();
        let (id, _) = doc.edit("device:new", |p| p.insert_device(d, sheet, at.x, at.y));
        self.selected = HashSet::from([id]);
    }

    /// A device dragged out of the library.
    fn drop_carried(&mut self, ui: &egui::Ui) {
        if self.canvas.carried.is_none() {
            return;
        }
        let (at, down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
        let Some(at) = at else { return };
        if down {
            if let Some(d) = &self.canvas.carried {
                let p = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::unique("carried"),
                ));
                let g =
                    p.layout_no_wrap(d.name.clone(), FontId::proportional(13.0), c::TEXT_STRONG);
                let r =
                    egui::Rect::from_min_size(at + vec2(-10.0, -10.0), g.size() + vec2(20.0, 12.0));
                p.rect(
                    r,
                    4.0,
                    c::BG3,
                    Stroke::new(1.5, theme::ACCENT),
                    egui::StrokeKind::Outside,
                );
                p.galley(r.min + vec2(10.0, 6.0), g, c::TEXT_STRONG);
            }
            return;
        }
        if let Some(d) = self.canvas.carried.take() {
            if self.canvas.rect.contains(at) {
                let q = self.canvas.to_plan(at);
                self.place_device(&d, Some(pt(q.x - 10.0, q.y - 10.0)));
            }
        }
    }

    fn draw_canvas(&mut self, ui: &egui::Ui, resp: &egui::Response, view: &View, marks: &Marks) {
        let cv = &self.canvas;
        let p = ui.painter_at(cv.rect);
        // The grid, coarser when far away.
        let step = if cv.zoom >= 0.7 { 20.0 } else { 100.0 };
        if cv.zoom * step >= 9.0 {
            let (a, b) = (cv.to_plan(cv.rect.min), cv.to_plan(cv.rect.max));
            let mut x = (a.x / step).ceil() * step;
            while x < b.x {
                let mut y = (a.y / step).ceil() * step;
                while y < b.y {
                    p.rect_filled(
                        egui::Rect::from_center_size(cv.to_screen(pt(x, y)), Vec2::splat(1.5)),
                        0.0,
                        c::BG3,
                    );
                    y += step;
                }
                x += step;
            }
        }
        paint(&p, cv, &draw(view, &DARK, marks));

        if cv.zoom < NAMES_ONLY {
            let name = |r: Rect, text: &str, color: Color32, middle: bool| {
                let room = r.w * cv.zoom - 4.0;
                if text.is_empty() || room < 16.0 {
                    return;
                }
                let mut job = egui::text::LayoutJob::simple_singleline(
                    text.into(),
                    FontId::proportional(10.0),
                    color,
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                let g = p.layout_job(job);
                let at = if middle {
                    cv.to_screen(r.center()) - g.size() / 2.0
                } else {
                    cv.to_screen(pt(r.x, r.y)) + vec2(3.0, 1.0)
                };
                p.galley(at, g, color);
            };
            for a in &view.areas {
                name(area_rect(a), &a.name, c::TEXT2, false);
            }
            for b in &view.boxes {
                let faint = marks.dim && !marks.marks.contains_key(&b.id);
                name(
                    b.rect,
                    &b.name,
                    if faint { c::OFF } else { c::TEXT_STRONG },
                    true,
                );
            }
        }

        if view.boxes.is_empty() && view.areas.is_empty() {
            p.text(
                cv.rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.mode == Mode::Draw {
                    "Drag a device from the library to here"
                } else {
                    "This sheet is empty"
                },
                FontId::proportional(17.0),
                c::TEXT2,
            );
        }
        if self.mode != Mode::Draw {
            if resp.hover_pos().map(|q| cv.to_plan(q)).is_some_and(|q| {
                view.device_at(q).is_some() || view.wire_at(q, self.reach(7.0)).is_some()
            }) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            return;
        }

        // Selection.
        let ring = Stroke::new(2.0, theme::ACCENT);
        let to = |r: Rect| {
            egui::Rect::from_two_pos(
                cv.to_screen(pt(r.x, r.y)),
                cv.to_screen(pt(r.right(), r.bottom())),
            )
        };
        for b in view.boxes.iter().filter(|b| self.selected.contains(&b.id)) {
            p.rect_stroke(to(b.rect).expand(3.0), 5.0, ring, egui::StrokeKind::Outside);
        }
        for a in view.areas.iter().filter(|a| self.selected.contains(&a.id)) {
            p.rect_stroke(to(area_rect(a)), 4.0, ring, egui::StrokeKind::Middle);
            p.rect_filled(to(corner(a)), 2.0, theme::ACCENT);
        }
        for w in view
            .wires
            .iter()
            .filter(|w| self.selected.contains(&w.cable))
        {
            let pts: Vec<Pos2> = w.points.iter().map(|q| cv.to_screen(*q)).collect();
            p.add(egui::Shape::line(
                pts.clone(),
                Stroke::new((6.0 * cv.zoom).max(4.0), theme::ACCENT),
            ));
            p.add(egui::Shape::line(
                pts,
                Stroke::new((2.0 * cv.zoom).max(1.5), rgb(w.signal.color())),
            ));
        }

        let Some(at) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let here = cv.to_plan(at);
        match &cv.doing {
            Doing::Wire(from) => {
                let Some(doc) = &self.doc else { return };
                let start = view
                    .boxes
                    .iter()
                    .flat_map(|b| &b.ports)
                    .find(|q| q.end == *from);
                let Some(start) = start else { return };
                let own = rgb(start.plug.signal().color());
                // Where it can go.
                let fits = fitting(&doc.project, *from);
                for q in view
                    .boxes
                    .iter()
                    .flat_map(|b| &b.ports)
                    .filter(|q| fits.get(&q.end) == Some(&true))
                {
                    p.circle_stroke(
                        cv.to_screen(q.at),
                        (8.0 * cv.zoom).max(5.0),
                        Stroke::new(1.5, own),
                    );
                }
                p.line_segment([cv.to_screen(start.at), at], Stroke::new(2.0, own));
                p.circle_filled(at, 4.0, own);
                let hit = view.port_at(here, 14.0).filter(|q| q.end != *from);
                if let Some(q) = hit {
                    let ok = fits.contains_key(&q.end);
                    let k = if ok { own } else { theme::ERROR };
                    p.circle_stroke(
                        cv.to_screen(q.at),
                        (10.0 * cv.zoom).max(7.0),
                        Stroke::new(2.5, k),
                    );
                }
            }
            Doing::Marquee(start) => {
                let r = to(between(*start, here));
                p.rect(
                    r,
                    2.0,
                    theme::ACCENT.gamma_multiply(0.12),
                    Stroke::new(1.0, theme::ACCENT),
                    egui::StrokeKind::Middle,
                );
            }
            Doing::NewArea(start) => {
                let r = to(between(*start, pt(snap(here.x), snap(here.y))));
                p.rect_stroke(r, 4.0, ring, egui::StrokeKind::Middle);
            }
            Doing::Nothing if resp.hovered() => {
                let near = view.port_at(here, self.reach(9.0).clamp(6.0, 14.0));
                if let Some(q) = near {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    let k = rgb(q.plug.signal().color());
                    p.circle_stroke(
                        cv.to_screen(q.at),
                        (8.0 * cv.zoom).max(5.0),
                        Stroke::new(2.0, k),
                    );
                    let tip = format!(
                        "{}: {}, {}",
                        q.name,
                        q.plug.label(),
                        q.dir.label().to_lowercase()
                    );
                    let g = p.layout_no_wrap(tip, FontId::proportional(12.0), c::TEXT_STRONG);
                    let r = egui::Rect::from_min_size(
                        at + vec2(14.0, 14.0),
                        g.size() + vec2(12.0, 8.0),
                    );
                    p.rect(
                        r,
                        3.0,
                        c::BG3,
                        Stroke::new(1.0, c::LINE_STRONG),
                        egui::StrokeKind::Outside,
                    );
                    p.galley(r.min + vec2(6.0, 4.0), g, c::TEXT_STRONG);
                } else if self.canvas.area_tool {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                } else if view.areas.iter().any(|a| corner(a).contains(here))
                    && view.device_at(here).is_none()
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                } else if view.device_at(here).is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
            _ => {}
        }
    }
}

/// Ports a cable from `from` can go to: true when the plug fits too.
fn fitting(p: &Project, from: End) -> HashMap<End, bool> {
    use tr_core::plug::Fit;
    let mut out = HashMap::new();
    let Some(a) = p.port(from) else { return out };
    let used = p.used_ports();
    for d in &p.devices {
        for b in &d.ports {
            let e = End {
                device: d.id,
                port: b.id,
            };
            let fit = if a.dir.gives() && b.dir.takes() {
                a.plug.fits(b.plug)
            } else if b.dir.gives() && a.dir.takes() {
                b.plug.fits(a.plug)
            } else {
                continue;
            };
            out.insert(
                e,
                e != from && !matches!(fit, Fit::Wrong(_)) && !used.contains(&e),
            );
        }
    }
    out
}

fn move_to(p: &mut Project, sheet: Id, id: Id, q: Pt) {
    let (x, y) = (snap(q.x), snap(q.y));
    if let Some(at) = p.device_mut(id).and_then(|d| d.place_mut(sheet)) {
        (at.x, at.y) = (x, y);
    } else if let Some(a) = p.area_mut(id) {
        (a.x, a.y) = (x, y);
    }
}

/// The handle to resize an area.
fn corner(a: &Area) -> Rect {
    Rect {
        x: a.x + a.w - 12.0,
        y: a.y + a.h - 12.0,
        w: 14.0,
        h: 14.0,
    }
}

/// Areas are taken by their name or their edge; inside, the plan is free.
fn area_head(view: &View, at: Pt) -> Option<Id> {
    view.areas
        .iter()
        .rev()
        .find(|a| {
            let r = area_rect(a);
            r.grow(4.0).contains(at) && (at.y < a.y + 28.0 || !r.grow(-5.0).contains(at))
        })
        .map(|a| a.id)
}
