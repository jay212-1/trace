//! Racks: put together from the front, devices dragged in from the library,
//! from the plan or from one slot to another.

use crate::app::{App, Mode};
use crate::canvas::{paint, Canvas};
use crate::panels::{device_color, entry, line_edit, notes_edit, signal_color};
use crate::theme::{self, field, group, note};
use crate::ui_buttons::{button, icon_only, Icon, H_SMALL};
use crate::ui_kit::{self, c, sp};
use egui::{pos2, vec2, FontId, Key, Pos2, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashSet;
use tr_core::model::{Device, Id, Mount};
use tr_core::rack::{self, Kit, MAX_UNITS};
use tr_core::scene::DARK;

/// Space between racks.
const GAP: f32 = 36.0;
const ZOOM: std::ops::RangeInclusive<f32> = 0.5..=2.0;

/// A device on its way to a slot.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub id: Id,
    /// Where it is held, from its upper left corner, in the drawing.
    pub grab: Vec2,
}

/// The state of the page.
pub struct Racks {
    /// The rack in hand.
    pub current: Option<Id>,
    pub zoom: f32,
    pub(crate) held: Option<Held>,
    /// Where the racks were drawn (for the pointer and the tests).
    pub shown: Vec<(Id, Pos2)>,
}

impl Default for Racks {
    fn default() -> Self {
        Racks {
            current: None,
            zoom: 1.0,
            held: None,
            shown: Vec::new(),
        }
    }
}

/// Height and width in words.
pub(crate) fn size_label(units: u8, width: u8) -> String {
    match (units, width) {
        (0, _) => String::new(),
        (u, 2) => format!("{u} U, 1/3"),
        (u, 3) => format!("{u} U, 1/2"),
        (u, _) => format!("{u} U"),
    }
}

/// Held in the middle of its top line.
fn middle(d: &Device) -> Vec2 {
    let share = f32::from(d.columns()) / f32::from(tr_core::model::RACK_COLUMNS);
    vec2(rack::WIDE * share / 2.0, rack::UNIT / 2.0)
}

impl App {
    pub(crate) fn hold_for_rack(&mut self, id: Id) {
        if let Some(d) = self.doc.as_ref().and_then(|d| d.project.device(id)) {
            let grab = middle(d);
            self.racks.held = Some(Held { id, grab });
        }
    }

    pub fn new_rack(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        doc.seal();
        let id = doc.edit("rack:new", |p| {
            let name = p.free_rack_name("Rack");
            p.add_rack(&name, 12)
        });
        self.racks.current = Some(id);
        self.selected.clear();
    }

    /// Show a rack.
    pub(crate) fn open_rack(&mut self, id: Id) {
        self.set_mode(Mode::Racks);
        self.racks.current = Some(id);
    }

    /// Put something from the library into the plan and into a rack: where it
    /// was dropped, or the highest free place of the rack in hand.
    pub(crate) fn add_to_rack(&mut self, d: &Device, at: Option<Mount>) {
        let none = self.doc.as_ref().is_none_or(|x| x.project.racks.is_empty());
        if at.is_none() && none {
            self.new_rack();
        }
        let sheet = self.sheet;
        let Some(doc) = self.doc.as_mut() else { return };
        let p = &doc.project;
        let size = (d.units.max(1), d.columns());
        let first = p.racks.first().map(|r| r.id);
        let Some(rack) = at.map(|m| m.rack).or(self.racks.current).or(first) else {
            return;
        };
        let spot = match at {
            Some(m) => Some(m).filter(|m| p.fits_at(*m, size, 0)),
            None => p.free_spot(rack, size, 0),
        };
        let Some(spot) = spot else {
            let name = p.rack(rack).map_or("", |r| r.name.as_str());
            let text = if at.is_some() {
                "There is something in the way".into()
            } else {
                format!("No room left in {name} for {}", d.name)
            };
            return self.notify(text, true);
        };
        doc.seal();
        let id = doc.edit("rack:add", |p| {
            let (x, y) = p.free_place(sheet, d);
            let (id, _) = p.insert_device(d, sheet, x, y);
            if d.is_part() {
                if let Some(x) = p.device_mut(id) {
                    x.places.clear();
                }
            }
            p.mount(id, spot);
            id
        });
        self.racks.current = Some(rack);
        self.selected = HashSet::from([id]);
    }

    /// A device of the plan into the highest free place of the rack in hand.
    pub(crate) fn mount_selected(&mut self, id: Id) {
        if self.doc.as_ref().is_none_or(|d| d.project.racks.is_empty()) {
            self.new_rack();
        }
        let Some(doc) = self.doc.as_mut() else { return };
        let first = doc.project.racks.first().map(|r| r.id);
        let Some(rack) = self.racks.current.or(first) else {
            return;
        };
        let Some(d) = doc.project.device(id) else {
            return;
        };
        let size = (d.units.max(1), d.columns());
        match doc.project.free_spot(rack, size, id) {
            Some(at) => {
                doc.seal();
                doc.edit("rack:mount", |p| p.mount(id, at));
                self.racks.current = Some(rack);
                self.selected = HashSet::from([id]);
            }
            None => self.notify("No room left in this rack".into(), true),
        }
    }

    pub(crate) fn take_out(&mut self) {
        let ids = std::mem::take(&mut self.selected);
        if let Some(doc) = self.doc.as_mut() {
            doc.seal();
            doc.edit("rack:out", |p| p.unmount(&ids));
        }
        self.after_jump();
    }

    /// Put a kept rack with all its devices into the plan.
    pub fn insert_kit(&mut self, k: &Kit) {
        let sheet = self.sheet;
        let at = self.view().bounds();
        let (x, y) = at.map_or((40.0, 80.0), |b| (b.right() + 80.0, b.y + 40.0));
        let Some(doc) = self.doc.as_mut() else { return };
        doc.seal();
        let snap = |v: f32| (v / 20.0).round() * 20.0;
        let (rack, made) = doc.edit("rack:kit", |p| p.insert_kit(k, sheet, snap(x), snap(y)));
        self.racks.current = Some(rack);
        self.canvas.fit = true;
        self.selected = if self.mode == Mode::Draw {
            // Drawers are not in the drawing.
            let seen = |id: &Id| {
                doc.project
                    .device(*id)
                    .is_some_and(|d| !d.places.is_empty())
            };
            made.into_iter().filter(seen).collect()
        } else {
            HashSet::new()
        };
    }

    fn keep_rack(&mut self, id: Id) {
        let Some(k) = self.doc.as_ref().and_then(|d| d.project.kit(id)) else {
            return;
        };
        let name = k.rack.name.clone();
        match self.kits.iter_mut().find(|x| x.rack.name == name) {
            Some(x) => *x = k,
            None => self.kits.push(k),
        }
        self.kits.sort_by_key(|k| k.rack.name.to_lowercase());
        if self.store_kits() {
            self.notify(format!("{name} is in your racks, for every plan"), false);
        }
    }

    pub(crate) fn store_kits(&mut self) -> bool {
        match crate::settings::save_racks(&self.kits) {
            Ok(()) => true,
            Err(e) => {
                self.notify(format!("Could not save your racks: {e}"), true);
                false
            }
        }
    }

    // ------------------------------------------------------------------
    // The page

    pub(crate) fn racks_ui(&mut self, ui: &mut Ui) {
        egui::Panel::top("rack_bar")
            .frame(
                egui::Frame::NONE
                    .fill(c::BG1)
                    .inner_margin(egui::Margin::symmetric(8, 5)),
            )
            .show(ui, |ui| {
                let size = vec2(ui.available_width(), H_SMALL);
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.allocate_ui_with_layout(size, right, |ui| {
                    let step = [(Icon::Plus, "Larger", 1.25), (Icon::Minus, "Smaller", 0.8)];
                    for (icon, name, f) in step {
                        if ui.add(icon_only(icon, name).quiet().small()).clicked() {
                            let z = self.racks.zoom * f;
                            self.racks.zoom = z.clamp(*ZOOM.start(), *ZOOM.end());
                        }
                    }
                    let left = egui::Layout::left_to_right(egui::Align::Center);
                    ui.allocate_ui_with_layout(ui.available_size_before_wrap(), left, |ui| {
                        if ui.add(button(Icon::Plus, "New rack").small()).clicked() {
                            self.new_rack();
                        }
                        let hint = "Drag devices into a rack, or click them in the library";
                        ui.add(egui::Label::new(note(hint)).truncate());
                    });
                });
            });
        if self
            .doc
            .as_ref()
            .is_some_and(|d| d.project.racks.is_empty())
        {
            ui.add_space(sp::L);
            ui_kit::empty(ui, "No rack yet. \"New rack\" makes an empty one.");
        }
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| self.draw_racks(ui));
        self.drop_into_rack(ui);
        self.rack_keys(ui);
    }

    fn draw_racks(&mut self, ui: &mut Ui) {
        let Some(doc) = self.doc.as_ref() else { return };
        let p = &doc.project;
        let z = self.racks.zoom;
        // Side by side, in rows.
        let width = ui.available_width();
        let mut places = Vec::new();
        let (mut x, mut y, mut row, mut right) = (GAP, GAP / 2.0, 0.0f32, 0.0f32);
        for r in &p.racks {
            let (w, h) = rack::outline(r);
            let (w, h) = (w * z, h * z);
            if x > GAP && x + w > width {
                (x, y, row) = (GAP, y + row + GAP, 0.0);
            }
            places.push((vec2(x, y), vec2(w, h)));
            x += w + GAP;
            row = row.max(h);
            right = right.max(x);
        }
        let (all, back) = ui.allocate_exact_size(vec2(right, y + row + GAP), Sense::click());
        let mut picked: Option<(Id, Option<Id>)> = None;
        let mut held = None;
        self.racks.shown.clear();
        for (r, (at, size)) in p.racks.iter().zip(places) {
            let rect = egui::Rect::from_min_size(all.min + at, size);
            self.racks.shown.push((r.id, rect.min));
            let resp = ui.interact(rect, ui.scope_id().with(("rack", r.id)), Sense::click());
            let name = format!("Rack {}", r.name);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            if resp.clicked() {
                picked = Some((r.id, None));
            }
            let mut cv = Canvas::default();
            (cv.rect, cv.zoom) = (rect, z);
            paint(ui.painter(), &cv, &rack::draw(p, r, &DARK));
            if self.racks.current == Some(r.id) && self.selected.is_empty() {
                let s = Stroke::new(1.5, theme::ACCENT);
                ui.painter()
                    .rect_stroke(rect.expand(6.0), 5.0, s, StrokeKind::Outside);
            }
            for d in p.mounted(r.id) {
                let Some(s) = rack::slot_of(r, d) else {
                    continue;
                };
                let s =
                    egui::Rect::from_min_size(rect.min + vec2(s.x, s.y) * z, vec2(s.w, s.h) * z);
                let resp = ui.interact(
                    s,
                    ui.scope_id().with(("slot", d.id)),
                    Sense::click_and_drag(),
                );
                let name = format!("{} in {}", d.name, r.name);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if resp.clicked() {
                    picked = Some((r.id, Some(d.id)));
                }
                if resp.drag_started() {
                    let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(s.min);
                    held = Some(Held {
                        id: d.id,
                        grab: (from - s.min) / z,
                    });
                }
                let line = if self.selected.contains(&d.id) {
                    Stroke::new(2.0, theme::ACCENT)
                } else if resp.hovered() {
                    Stroke::new(1.0, c::TEXT2)
                } else {
                    continue;
                };
                ui.painter()
                    .rect_stroke(s.shrink(1.0), 2.0, line, StrokeKind::Inside);
            }
        }
        if back.clicked() && picked.is_none() {
            self.selected.clear();
        }
        if held.is_some() {
            self.racks.held = held;
        }
        if let Some((rack, device)) = picked {
            self.racks.current = Some(rack);
            self.selected = device.into_iter().collect();
        }
    }

    /// What is being dragged, from the library or from the plan.
    fn drop_into_rack(&mut self, ui: &Ui) {
        let Some(doc) = self.doc.as_ref() else { return };
        let p = &doc.project;
        let (d, id, grab) = match (&self.canvas.carried, &self.racks.held) {
            (Some(d), _) => (d.clone(), 0, middle(d)),
            (None, Some(h)) => match p.device(h.id) {
                Some(d) => (d.clone(), h.id, h.grab),
                None => return,
            },
            _ => return,
        };
        let (at, down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
        let Some(at) = at else { return };
        let z = self.racks.zoom;
        let size = (d.units.max(1), d.columns());
        let inside = ui.clip_rect().contains(at);
        let target = self
            .racks
            .shown
            .iter()
            .filter(|_| inside)
            .find_map(|(id, min)| {
                let r = p.rack(*id)?;
                let (w, h) = rack::outline(r);
                let q = (at - *min) / z;
                // The pointer decides which rack, the corner which slot.
                if !(0.0..=w).contains(&q.x) || !(0.0..=h).contains(&q.y) {
                    return None;
                }
                let corner = q - grab;
                let m = rack::place_at(r, corner.x.clamp(0.0, w), corner.y.clamp(0.0, h), size)?;
                Some((r, *min, m))
            });
        let fits = target.is_some_and(|(_, _, m)| p.fits_at(m, size, id));
        if down {
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("held"));
            let q = ui.ctx().layer_painter(layer);
            let (r, color) = match target {
                Some((r, min, m)) => {
                    let s = rack::slot(r, m, size);
                    let s = egui::Rect::from_min_size(min + vec2(s.x, s.y) * z, vec2(s.w, s.h) * z);
                    (s, if fits { theme::OK } else { theme::ERROR })
                }
                None => {
                    let w = rack::WIDE * f32::from(size.1) / 6.0;
                    let s = vec2(w, rack::UNIT * f32::from(size.0)) * z;
                    (egui::Rect::from_min_size(at - grab * z, s), theme::ACCENT)
                }
            };
            q.rect(r, 2.0, c::BG3, Stroke::new(2.0, color), StrokeKind::Inside);
            let g = q.layout_no_wrap(d.name.clone(), FontId::proportional(13.0), c::TEXT_STRONG);
            q.with_clip_rect(r.shrink(4.0)).galley(
                pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0),
                g,
                c::TEXT_STRONG,
            );
            return;
        }
        let mount = target.map(|(_, _, m)| m);
        let new = self.canvas.carried.take().is_some();
        self.racks.held = None;
        let Some(m) = mount else { return };
        if new {
            return self.add_to_rack(&d, Some(m));
        }
        if !fits {
            return self.notify("There is something in the way".into(), true);
        }
        if d.mount != Some(m) {
            if let Some(doc) = self.doc.as_mut() {
                doc.seal();
                doc.edit("rack:move", |p| p.mount(id, m));
            }
        }
        self.racks.current = Some(m.rack);
        self.selected = HashSet::from([id]);
    }

    fn rack_keys(&mut self, ui: &Ui) {
        if self.modal_open()
            || ui.ctx().text_edit_focused()
            || self.racks.held.is_some()
            || self.canvas.carried.is_some()
        {
            return;
        }
        let (del, esc, up, down) = ui.input(|i| {
            (
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
            )
        });
        if esc {
            self.selected.clear();
        }
        if del && !self.selected.is_empty() {
            return self.take_out();
        }
        // One slot up or down, over what is in between.
        let one = self.selected.iter().next().copied();
        if let (Some(id), true, Some(doc)) = (one, up != down, self.doc.as_mut()) {
            let p = &doc.project;
            let Some((d, m)) = p.device(id).and_then(|d| Some((d, d.mount?))) else {
                return;
            };
            let size = (d.units.max(1), d.columns());
            let spots: Vec<u8> = if up {
                (m.unit.saturating_add(1)..=MAX_UNITS).collect()
            } else {
                (1..m.unit).rev().collect()
            };
            let next = spots
                .into_iter()
                .map(|unit| Mount { unit, ..m })
                .find(|m| p.fits_at(*m, size, id));
            if let Some(m) = next {
                doc.edit(&format!("rack:nudge:{id}"), |p| p.mount(id, m));
            }
        }
    }

    // ------------------------------------------------------------------
    // The side panels

    /// Devices of the plan that could go into a rack.
    pub(crate) fn unmounted(&mut self, ui: &mut Ui, hit: &dyn Fn(&[&str]) -> bool) {
        let Some(doc) = self.doc.as_ref() else { return };
        let list: Vec<&Device> = doc
            .project
            .devices
            .iter()
            .filter(|d| d.units > 0 && d.mount.is_none() && hit(&[&d.name, &d.model]))
            .collect();
        if list.is_empty() {
            return;
        }
        let (mut put, mut hold) = (None, None);
        group(ui, "In the plan, not in a rack");
        for d in list {
            let size = size_label(d.units, d.width);
            let r = entry(ui, device_color(d), &d.name, &size, false);
            if r.clicked() {
                put = Some(d.id);
            } else if r.drag_started() {
                hold = Some(d.id);
            }
        }
        if let Some(id) = put {
            self.mount_selected(id);
        }
        if let Some(id) = hold {
            self.hold_for_rack(id);
        }
    }

    pub(crate) fn rack_panel(&mut self, ui: &mut Ui) {
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(r) = self.racks.current.and_then(|id| doc.project.rack(id)) else {
            group(ui, "Racks");
            ui.label(note(
                "A rack is put together from devices. What goes into a rack is also in the plan, \
                 with its cables. Click a rack or a device to see more about it.",
            ));
            return;
        };
        let id = r.id;
        let mut r = r.clone();
        let mut key = "";
        group(ui, "Rack");
        if line_edit(ui, "Name", &mut r.name, "") {
            key = "name";
        }
        let least = doc.project.least_units(id);
        ui.horizontal(|ui| {
            let l = field(ui, "Height");
            let v = egui::DragValue::new(&mut r.units)
                .range(least..=MAX_UNITS)
                .speed(0.1)
                .suffix(" U");
            if ui.add(v).labelled_by(l.id).changed() {
                key = "units";
            }
        });
        if notes_edit(ui, &mut r.notes) {
            key = "notes";
        }
        if !key.is_empty() {
            doc.edit(&format!("rack:{id}:{key}"), |p| {
                if let Some(x) = p.rack_mut(id) {
                    *x = r.clone();
                }
            });
        }

        let p = &doc.project;
        let inside = p.mounted(id);
        // Two halves side by side take one unit.
        let taken: HashSet<u8> = inside
            .iter()
            .filter_map(|d| {
                d.mount
                    .map(|m| m.unit..m.unit.saturating_add(d.units.max(1)))
            })
            .flatten()
            .collect();
        group(ui, "Inside");
        ui.label(note(format!("{} of {} units in use", taken.len(), r.units)));
        let mut pick = None;
        for d in &inside {
            let unit = d.mount.map_or(0, |m| m.unit);
            let right = format!("unit {unit}");
            if entry(ui, device_color(d), &d.name, &right, false).clicked() {
                pick = Some(d.id);
            }
        }
        let mut jump = None;
        let out = p.leaving(id);
        if !out.is_empty() {
            group(ui, "Cables to the outside");
            for x in out {
                let own = |e: &tr_core::model::End| inside.iter().any(|d| d.id == e.device);
                let (a, b) = if own(&x.from) {
                    (x.from, x.to)
                } else {
                    (x.to, x.from)
                };
                let text = format!("{} > {}", p.end_label(a), p.end_label(b));
                let color = p
                    .port(a)
                    .map_or(c::TEXT2, |q| signal_color(q.plug.signal()));
                if entry(ui, color, &text, "", false).clicked() {
                    jump = Some(x.id);
                }
            }
        }
        ui.add_space(sp::M);
        let (mut keep, mut twice, mut del) = (false, false, false);
        ui.horizontal(|ui| {
            keep = ui
                .add_enabled(
                    !inside.is_empty(),
                    button(Icon::Save, "Keep in my racks").small(),
                )
                .on_hover_text("With its devices and the cables between them, for every plan")
                .clicked();
        });
        ui.horizontal(|ui| {
            twice = ui
                .add(button(Icon::Duplicate, "Duplicate").quiet().small())
                .clicked();
            del = ui
                .add(theme::remove("Delete rack"))
                .on_hover_text("Its devices stay in the plan")
                .clicked();
        });
        if let Some(d) = pick {
            self.selected = HashSet::from([d]);
        }
        if keep {
            self.keep_rack(id);
        }
        if twice {
            if let Some(k) = self.doc.as_ref().and_then(|d| d.project.kit(id)) {
                self.insert_kit(&k);
            }
        }
        if del {
            if let Some(doc) = self.doc.as_mut() {
                doc.seal();
                doc.edit("rack:delete", |p| p.remove_rack(id));
            }
            self.after_jump();
        }
        if let Some(c) = jump {
            self.set_mode(Mode::Draw);
            self.jump_to(c);
        }
    }
}
