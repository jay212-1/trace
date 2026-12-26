//! The side panels: the library on the left; on the right what is selected,
//! followed, switched off or wrong.

use crate::app::{App, Mode};
use crate::theme::{self, field, group, note};
use crate::ui_buttons::{button, icon_only, Icon};
use crate::ui_kit::{self, c, sp, Status};
use egui::{vec2, Color32, RichText, Sense, TextEdit, Ui};
use std::collections::HashSet;
use tr_core::checks::Level;
use tr_core::graph::{Outcome, State, Target};
use tr_core::layout::{area_rect, Rect};
use tr_core::library::{templates, Kind};
use tr_core::list;
use tr_core::model::{Device, Dir, End, Id, Place, Port, Role, Routing};
use tr_core::plug::{Fit, Plug, Signal};

pub(crate) fn signal_color(s: Signal) -> Color32 {
    let k = s.color();
    Color32::from_rgb(k[0], k[1], k[2])
}

/// The mark in front of a device: its signal, or none for drawers and panels.
pub(crate) fn device_color(d: &Device) -> Color32 {
    if d.is_part() {
        c::OFF
    } else {
        signal_color(d.main_signal())
    }
}

/// A one-line field over the whole width. True when it changed.
pub(crate) fn line_edit(ui: &mut Ui, label: &str, text: &mut String, hint: &str) -> bool {
    let l = field(ui, label);
    ui.add(
        TextEdit::singleline(text)
            .desired_width(f32::INFINITY)
            .hint_text(hint),
    )
    .labelled_by(l.id)
    .changed()
}

pub(crate) fn notes_edit(ui: &mut Ui, text: &mut String) -> bool {
    let l = field(ui, "Notes");
    ui.add(
        TextEdit::multiline(text)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(l.id)
    .changed()
}

/// A line with a coloured mark that can be clicked.
pub(crate) fn entry(
    ui: &mut Ui,
    color: Color32,
    text: &str,
    right: &str,
    on: bool,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if on {
            p.rect_filled(rect, 4.0, theme::ACCENT_BG);
        } else if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, 4.0, c::BG3);
        }
        p.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 8.0, rect.center().y),
                vec2(4.0, 12.0),
            ),
            1.0,
            color,
        );
        let font = |s| egui::FontId::proportional(s);
        let mut room = rect.width() - 26.0;
        if !right.is_empty() {
            let g = p.layout_no_wrap(right.into(), font(12.0), c::TEXT2);
            room -= g.size().x + 8.0;
            p.galley(
                egui::pos2(
                    rect.right() - 8.0 - g.size().x,
                    rect.center().y - g.size().y / 2.0,
                ),
                g,
                c::TEXT2,
            );
        }
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font(14.0), c::TEXT);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(20.0));
        let g = p.layout_job(job);
        let cut = g.elided;
        p.galley(
            egui::pos2(rect.left() + 18.0, rect.center().y - g.size().y / 2.0),
            g,
            c::TEXT,
        );
        if cut {
            return resp.on_hover_text(text);
        }
    }
    resp
}

impl App {
    pub(crate) fn library_panel(&mut self, ui: &mut Ui) {
        ui.add_space(sp::XS);
        let r = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search devices")
                .desired_width(f32::INFINITY),
        );
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search devices"));
        let words: Vec<String> = self
            .search
            .to_lowercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        let hit = |parts: &[&str]| {
            let all = parts.join(" ").to_lowercase();
            words.iter().all(|w| all.contains(w))
        };
        let mut add: Option<Device> = None;
        let mut carry: Option<Device> = None;
        let mut forget = None;
        let (mut kit, mut forget_kit) = (None, None);
        let mut found = false;
        let racks = self.mode == Mode::Racks;
        ui.add_space(sp::XS);
        let b = button(Icon::Plus, "Empty device").quiet().small();
        if ui
            .add(b)
            .on_hover_text("A device without ports, to make your own")
            .clicked()
        {
            add = Some(tr_core::library::device(
                "Device",
                "",
                Role::Through,
                Routing::All,
                "",
            ));
        }
        ui.add_space(sp::XS);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if racks {
                    self.unmounted(ui, &hit);
                }
                let kits = self.kits.iter().enumerate();
                let kits: Vec<_> = kits
                    .filter(|(_, k)| hit(&[&k.rack.name, "my racks"]))
                    .collect();
                if !kits.is_empty() {
                    found = true;
                    group(ui, "My racks");
                }
                for (i, k) in kits {
                    let size = format!("{} U", k.rack.units);
                    let r = entry(ui, theme::ACCENT, &k.rack.name, &size, false);
                    if r.clicked() {
                        kit = Some(i);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Remove from my racks").clicked() {
                            forget_kit = Some(i);
                            ui.close();
                        }
                    });
                }
                let mut row = |ui: &mut Ui, d: &dyn Fn() -> Device, title: &str| {
                    let dev = d();
                    // The kind says it already, and the model is what differs.
                    let short = title.strip_prefix("Blackmagic ").unwrap_or(title);
                    let size = if racks {
                        crate::racks::size_label(dev.units, dev.width)
                    } else {
                        String::new()
                    };
                    let short = short.replace("ATEM Television Studio", "ATEM TVS");
                    let r = entry(ui, device_color(&dev), &short, &size, false);
                    if r.clicked() {
                        add = Some(dev);
                    } else if r.drag_started() {
                        carry = Some(dev);
                    }
                    r
                };
                let own: Vec<(usize, &Device)> = self
                    .library
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| hit(&[&d.name, &d.model, "my devices"]))
                    .collect();
                if !own.is_empty() {
                    found = true;
                    group(ui, "My devices");
                    for (i, d) in own {
                        let r = row(ui, &|| d.clone(), &d.name);
                        r.context_menu(|ui| {
                            if ui.button("Remove from my devices").clicked() {
                                forget = Some(i);
                                ui.close();
                            }
                        });
                    }
                }
                let mut kinds = Kind::ALL;
                if racks {
                    kinds.rotate_right(1);
                }
                for k in kinds {
                    let list: Vec<_> = templates()
                        .iter()
                        // Drawers and panels carry no signal.
                        .filter(|t| racks || !t.device().is_part())
                        .filter(|t| t.kind == k && hit(&[t.name, t.model, k.label()]))
                        .collect();
                    if list.is_empty() {
                        continue;
                    }
                    found = true;
                    if words.is_empty() {
                        let head = egui::CollapsingHeader::new(k.label())
                            // Open and closed apart on the two pages.
                            .id_salt((racks, k.label()))
                            .default_open(if racks {
                                k == Kind::Rack
                            } else {
                                matches!(k, Kind::Cameras | Kind::Mixers)
                            });
                        head.show(ui, |ui| {
                            for t in list {
                                row(ui, &|| t.device(), t.title());
                            }
                        });
                    } else {
                        group(ui, k.label());
                        for t in list {
                            row(ui, &|| t.device(), t.title());
                        }
                    }
                }
                if !found {
                    ui_kit::empty(ui, "Nothing with this name.");
                }
            });
        if let Some(d) = add {
            if racks {
                self.add_to_rack(&d, None);
            } else {
                self.place_device(&d, None);
            }
        }
        if let Some(k) = kit.and_then(|i| self.kits.get(i)).cloned() {
            self.insert_kit(&k);
        }
        if let Some(i) = forget_kit {
            self.kits.remove(i);
            self.store_kits();
        }
        if carry.is_some() {
            self.canvas.carried = carry;
        }
        if let Some(i) = forget {
            self.library.remove(i);
            self.store_library();
        }
    }

    fn store_library(&mut self) -> bool {
        match crate::settings::save_library(&self.library) {
            Ok(()) => true,
            Err(e) => {
                self.notify(format!("Could not save your devices: {e}"), true);
                false
            }
        }
    }

    pub(crate) fn side_panel(&mut self, ui: &mut Ui) {
        let id = match self.mode {
            Mode::Draw | Mode::Racks => ("side", self.selected.iter().copied().min().unwrap_or(0)),
            _ => (self.mode.label(), 0),
        };
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Room for the scroll bar.
                ui.set_max_width(ui.available_width() - 6.0);
                match self.mode {
                    Mode::Trace => self.trace_panel(ui),
                    Mode::Failure => self.failure_panel(ui),
                    Mode::Checks => self.checks_panel(ui),
                    _ => self.inspector(ui),
                }
            });
    }

    // ------------------------------------------------------------------
    // Draw: what is selected

    fn inspector(&mut self, ui: &mut Ui) {
        let Some(d) = &self.doc else { return };
        let p = &d.project;
        if self.selected.len() > 1 {
            return self.many_panel(ui);
        }
        let none = self.selected.is_empty();
        if self.mode == Mode::Racks && none {
            return self.rack_panel(ui);
        }
        match self.selected.iter().next().copied() {
            Some(id) if p.device(id).is_some() => self.device_panel(ui, id),
            Some(id) if p.cable(id).is_some() => self.cable_panel(ui, id),
            Some(id) => self.area_panel(ui, id),
            None => self.plan_panel(ui),
        }
    }

    fn plan_panel(&mut self, ui: &mut Ui) {
        let sheet_id = self.sheet;
        let Some(doc) = self.doc.as_mut() else { return };
        group(ui, "Plan");
        let mut m = doc.project.meta.clone();
        let mut changed = None;
        for (label, text, hint) in [
            ("Title", &mut m.title, "Summer festival"),
            ("Venue", &mut m.venue, ""),
            ("Date", &mut m.date, ""),
            ("Made by", &mut m.author, ""),
        ] {
            if line_edit(ui, label, text, hint) {
                changed = Some(label);
            }
        }
        if notes_edit(ui, &mut m.notes) {
            changed = Some("Notes");
        }
        if let Some(what) = changed {
            doc.edit(&format!("meta:{what}"), |p| p.meta = m);
        }

        group(ui, "Sheet");
        let Some(mut s) = doc.project.sheet(sheet_id).cloned() else {
            return;
        };
        let before = s.clone();
        line_edit(ui, "Name", &mut s.name, "");
        field(ui, "Signals shown");
        ui.horizontal_wrapped(|ui| {
            for x in Signal::ALL {
                let mut on = !s.hidden.contains(&x);
                let text = RichText::new(x.label()).color(signal_color(x));
                if ui.checkbox(&mut on, text).changed() {
                    if on {
                        s.hidden.retain(|h| *h != x);
                    } else {
                        s.hidden.push(x);
                    }
                }
            }
        });
        if s != before {
            doc.edit("sheet", |p| {
                if let Some(x) = p.sheets.iter_mut().find(|x| x.id == sheet_id) {
                    *x = s;
                }
            });
        }
        // Devices of other sheets that could be shown here too.
        let others: Vec<(Id, String)> = doc
            .project
            .devices
            .iter()
            .filter(|d| d.place(sheet_id).is_none())
            .map(|d| (d.id, d.name.clone()))
            .collect();
        let several = doc.project.sheets.len() > 1;
        let mut show = None;
        let mut delete = false;
        ui.add_space(sp::XS);
        ui.horizontal(|ui| {
            if !others.is_empty() {
                let r = ui
                    .add(button(Icon::Plus, "From another sheet").quiet().small())
                    .on_hover_text(
                        "Show a device of another sheet here too: paths go on through it",
                    );
                egui::Popup::menu(&r).show(|ui| {
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for (id, name) in others {
                                if ui.button(name).clicked() {
                                    show = Some(id);
                                    ui.close();
                                }
                            }
                        });
                });
            }
            if several {
                delete = ui
                    .add(theme::remove("Delete"))
                    .on_hover_text("Delete this sheet")
                    .clicked();
            }
        });
        let mid = self.canvas.to_plan(self.canvas.rect.center());
        if let Some(id) = show {
            doc.seal();
            doc.edit("device:show", |p| {
                if let Some(d) = p.device_mut(id) {
                    let round = |v: f32| (v / 10.0).round() * 10.0;
                    d.places.push(Place {
                        sheet: sheet_id,
                        x: round(mid.x - 80.0),
                        y: round(mid.y - 40.0),
                    });
                }
            });
            self.selected = HashSet::from([id]);
        }
        let n = &doc.project;
        ui.add_space(sp::S);
        ui.label(note(format!(
            "{} devices, {} cables in the plan",
            n.devices.len(),
            n.cables.len()
        )));
        if delete {
            self.ask_delete_sheet(sheet_id);
        }
        group(ui, "How to draw");
        for t in [
            "Drag a device from the library into the plan.",
            "Drag from a port to another port or device to connect them.",
            "Scroll to move around, Cmd/Ctrl+scroll or pinch to zoom, F to see everything.",
            "Drag over empty space or Shift+click to select several.",
        ] {
            ui.label(note(t));
        }
    }

    fn device_panel(&mut self, ui: &mut Ui, id: Id) {
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(mut d) = doc.project.device(id).cloned() else {
            return;
        };
        let before = d.clone();
        let used = doc.project.used_ports();
        let mut key = "";
        group(ui, "Device");
        if line_edit(ui, "Name", &mut d.name, "") {
            key = "name";
        }
        if line_edit(ui, "Model", &mut d.model, "Maker and model") {
            key = "model";
        }
        field(ui, "For the signal it is");
        egui::ComboBox::from_id_salt("role")
            .width(ui.available_width())
            .selected_text(d.role.label())
            .show_ui(ui, |ui| {
                for r in Role::ALL {
                    ui.selectable_value(&mut d.role, r, r.label());
                }
            });
        field(ui, "What passes through");
        let mut custom = false;
        egui::ComboBox::from_id_salt("routing")
            .width(ui.available_width())
            .selected_text(d.routing.label())
            .show_ui(ui, |ui| {
                for r in [
                    Routing::All,
                    Routing::Paired,
                    Routing::Line,
                    Routing::Switch,
                    Routing::None,
                ] {
                    let label = r.label();
                    ui.selectable_value(&mut d.routing, r, label);
                }
                let is = matches!(d.routing, Routing::Custom(_));
                if ui
                    .selectable_label(is, Routing::Custom(Vec::new()).label())
                    .clicked()
                    && !is
                {
                    custom = true;
                }
            });
        if custom {
            // Start with what it does now.
            d.routing = Routing::Custom(d.internals());
        }
        if matches!(d.routing, Routing::Custom(_)) {
            routing_edit(ui, &mut d);
        }
        if notes_edit(ui, &mut d.notes) {
            key = "notes";
        }

        group(ui, "Rack");
        let mounted = d.mount.and_then(|m| Some((m, doc.project.rack(m.rack)?)));
        let mut show_rack = None;
        ui.horizontal(|ui| {
            let l = field(ui, "Height");
            // In a rack everything has a height.
            let least = u8::from(d.mount.is_some() || d.is_part());
            let v = egui::DragValue::new(&mut d.units)
                .range(least..=20)
                .speed(0.05)
                .suffix(" U");
            if ui
                .add(v)
                .labelled_by(l.id)
                .on_hover_text("Height in rack units; 0 = not made for a rack")
                .changed()
            {
                key = "units";
            }
            if d.units > 0 {
                let name = |w: u8| match w {
                    2 => "1/3 wide",
                    3 => "1/2 wide",
                    _ => "Full width",
                };
                egui::ComboBox::from_id_salt("rack_width")
                    .width(110.0)
                    .selected_text(name(d.width))
                    .show_ui(ui, |ui| {
                        for w in [6, 3, 2] {
                            let on = d.columns() == w;
                            if ui.selectable_label(on, name(w)).clicked() {
                                d.width = w;
                            }
                        }
                    });
            }
        });
        if let Some((m, r)) = mounted {
            ui.label(note(format!("In {}, unit {}", r.name, m.unit)));
            if self.mode == Mode::Draw
                && ui
                    .add(button(Icon::Grid, "Show in the rack").quiet().small())
                    .clicked()
            {
                show_rack = Some(r.id);
            }
        }

        group(ui, "Ports");
        ui.checkbox(&mut d.compact, "Draw only ports in use");
        ports_edit(
            ui,
            &mut d,
            &used,
            &mut doc.project.next_id.clone(),
            &mut key,
        );

        if doc.project.sheets.len() > 1 {
            group(ui, "On the sheets");
            for s in &doc.project.sheets {
                let mut on = d.place(s.id).is_some();
                let only = on && d.places.len() == 1;
                if ui
                    .add_enabled(!only, egui::Checkbox::new(&mut on, s.name.as_str()))
                    .changed()
                {
                    if on {
                        let at = d.places.first().copied().unwrap_or_default();
                        d.places.push(Place { sheet: s.id, ..at });
                    } else {
                        d.places.retain(|q| q.sheet != s.id);
                    }
                }
            }
        }
        if d != before {
            let ports_gone = d.ports.len() < before.ports.len();
            let sheet = self.sheet;
            doc.edit(&format!("device:{id}:{key}"), |p| {
                let top = d.ports.iter().map(|q| q.id).max().unwrap_or(0);
                p.next_id = p.next_id.max(top + 1);
                if let Some(x) = p.device_mut(id) {
                    *x = d.clone();
                }
                p.settle(id, sheet);
                if ports_gone {
                    p.tidy();
                }
            });
        }

        ui.add_space(sp::M);
        let mut out = false;
        let (mut keep, mut dup, mut del, mut follow) = (false, false, false, false);
        ui.horizontal(|ui| {
            follow = ui
                .add_enabled(!d.is_part(), button(Icon::Link, "Follow").small())
                .on_hover_text("Follow the signal through this device")
                .clicked();
            if self.mode == Mode::Racks {
                out = d.mount.is_some()
                    && ui
                        .add(button(Icon::Export, "Take out").quiet().small())
                        .on_hover_text("Out of the rack; it stays in the plan")
                        .clicked();
            } else {
                dup = ui
                    .add(button(Icon::Duplicate, "Duplicate").quiet().small())
                    .clicked();
            }
        });
        ui.horizontal(|ui| {
            keep = ui
                .add(button(Icon::Save, "Keep in my devices").quiet().small())
                .on_hover_text("Puts it into the library, for every plan")
                .clicked();
            del = ui.add(theme::remove("Delete")).clicked();
        });
        if keep {
            let mut d = d;
            d.id = 0;
            d.places.clear();
            d.mount = None;
            let name = d.name.clone();
            match self.library.iter_mut().find(|x| x.name == d.name) {
                Some(x) => *x = d,
                None => self.library.push(d),
            }
            self.library.sort_by_key(|d| d.name.to_lowercase());
            if self.store_library() {
                self.notify(format!("{name} is in your devices"), false);
            }
        }
        if dup {
            self.duplicate_selected();
        }
        if del {
            self.delete_selected();
        }
        if out {
            self.take_out();
        }
        if follow {
            self.set_mode(Mode::Trace);
        }
        if let Some(r) = show_rack {
            self.open_rack(r);
        }
        self.after_jump();
    }

    fn cable_panel(&mut self, ui: &mut Ui, id: Id) {
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(mut x) = doc.project.cable(id).cloned() else {
            return;
        };
        let before = x.clone();
        group(ui, "Cable");
        let p = &doc.project;
        if let (Some(a), Some(b)) = (p.port(x.from), p.port(x.to)) {
            ui.label(RichText::new(a.plug.label()).color(signal_color(a.plug.signal())));
            ui.label(ui_kit::strong(p.end_label(x.from)));
            ui.label(note(if a.dir == Dir::Both && b.dir == Dir::Both {
                "to and from"
            } else {
                "to"
            }));
            ui.label(ui_kit::strong(p.end_label(x.to)));
            match a.plug.fits(b.plug) {
                Fit::Same => {}
                Fit::Adapter => {
                    ui_kit::status(ui, Status::Warn, "needs an adapter cable", 12.0);
                }
                Fit::Wrong(why) => {
                    ui.add_space(sp::XS);
                    ui.label(RichText::new(why).color(theme::ERROR));
                }
            }
        }
        ui.add_space(sp::XS);
        let mut key = "";
        if line_edit(ui, "Label", &mut x.name, "V-01") {
            key = "name";
        }
        field(ui, "Length");
        ui.add(length_field(&mut x.length));
        if notes_edit(ui, &mut x.notes) {
            key = "notes";
        }
        if x != before {
            doc.edit(&format!("cable:{id}:{key}"), |p| {
                if let Some(c) = p.cable_mut(id) {
                    *c = x;
                }
            });
        }
        ui.add_space(sp::M);
        ui.horizontal(|ui| {
            if ui.add(button(Icon::Link, "Follow").small()).clicked() {
                self.set_mode(Mode::Trace);
            }
            if ui.add(theme::remove("Delete")).clicked() {
                self.delete_selected();
            }
        });
    }

    fn area_panel(&mut self, ui: &mut Ui, id: Id) {
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(mut a) = doc.project.areas.iter().find(|a| a.id == id).cloned() else {
            return;
        };
        group(ui, "Area");
        if line_edit(ui, "Name", &mut a.name, "Stage") {
            doc.edit(&format!("area:{id}"), |p| {
                if let Some(x) = p.area_mut(id) {
                    x.name = a.name;
                }
            });
        }
        ui.label(note(
            "Drag its name to move it with everything in it, its lower right corner to resize it.",
        ));
        ui.add_space(sp::S);
        if ui
            .add(theme::remove("Delete"))
            .on_hover_text("The devices in it stay")
            .clicked()
        {
            self.delete_selected();
        }
    }

    fn many_panel(&mut self, ui: &mut Ui) {
        let view = self.view();
        let boxes: Vec<_> = view
            .boxes
            .iter()
            .filter(|b| self.selected.contains(&b.id))
            .collect();
        group(ui, "Selected");
        ui.label(format!(
            "{} things, {} of them devices",
            self.selected.len(),
            boxes.len()
        ));
        ui.add_space(sp::XS);
        let mut align = None;
        ui.horizontal(|ui| {
            let ok = boxes.len() > 1;
            if ui
                .add_enabled(ok, button(Icon::Left, "Align left").quiet().small())
                .clicked()
            {
                align = Some(true);
            }
            if ui
                .add_enabled(ok, button(Icon::Up, "Align top").quiet().small())
                .clicked()
            {
                align = Some(false);
            }
        });
        let around = boxes.iter().map(|b| b.rect).reduce(|a, b| a.union(&b));
        let frame = ui
            .add_enabled(
                around.is_some(),
                button(Icon::Shape, "Area around them").quiet().small(),
            )
            .clicked();
        let (mut dup, mut del) = (false, false);
        ui.horizontal(|ui| {
            dup = ui
                .add(button(Icon::Duplicate, "Duplicate").quiet().small())
                .clicked();
            del = ui.add(theme::remove("Delete")).clicked();
        });
        if let (Some(left), Some(r)) = (align, around) {
            let sheet = self.sheet;
            let ids: Vec<Id> = boxes.iter().map(|b| b.id).collect();
            if let Some(d) = self.doc.as_mut() {
                d.seal();
                d.edit("align", |p| {
                    for id in ids {
                        if let Some(q) = p.device_mut(id).and_then(|d| d.place_mut(sheet)) {
                            if left {
                                q.x = r.x;
                            } else {
                                q.y = r.y;
                            }
                        }
                    }
                });
            }
        }
        if let (true, Some(r)) = (frame, around) {
            self.add_area(Rect {
                x: r.x - 20.0,
                y: r.y - 40.0,
                w: r.w + 40.0,
                h: r.h + 60.0,
            });
        }
        if dup {
            self.duplicate_selected();
        }
        if del {
            self.delete_selected();
        }
    }

    // ------------------------------------------------------------------
    // Follow

    fn trace_panel(&mut self, ui: &mut Ui) {
        group(ui, "Follow a signal");
        let Some((target, path)) = self.target.zip(self.path()) else {
            ui.label("Click a device, a port or a cable.");
            ui.label(note(
                "Everything its signal comes from and everything it can reach lights up. A click on empty space or Esc ends it.",
            ));
            return;
        };
        let Some(doc) = &self.doc else { return };
        let p = &doc.project;
        let name = |id: Id| p.device(id).map_or(String::new(), |d| d.name.clone());
        let title = match target {
            Target::Device(d) => name(d),
            Target::Port(e) => p.end_label(e),
            Target::Cable(x) => p.cable(x).map_or(String::new(), |x| {
                format!("{} > {}", p.end_label(x.from), p.end_label(x.to))
            }),
        };
        let (sources, dests): (Vec<_>, Vec<_>) = (
            path.sources.iter().map(|d| (*d, name(*d))).collect(),
            path.destinations.iter().map(|d| (*d, name(*d))).collect(),
        );
        let dest = match target {
            Target::Device(d) if p.device(d).is_some_and(|d| d.role.is_destination()) => Some(d),
            _ => None,
        };
        ui.label(ui_kit::strong(title));
        ui.label(note(format!(
            "{} devices, {} cables on the way",
            path.devices.len(),
            path.cables.len()
        )));
        let mut jump = None;
        for (what, none, list) in [
            ("Comes from", "No source reaches it.", &sources),
            ("Ends up at", "It reaches no destination.", &dests),
        ] {
            // A source comes from nowhere, that is no news.
            let quiet = list.is_empty()
                && matches!(target, Target::Device(d) if p.device(d).is_some_and(|d| if what == "Comes from" { d.role.is_source() } else { d.role.is_destination() }));
            if quiet {
                continue;
            }
            group(ui, what);
            if list.is_empty() {
                ui.label(note(none));
            }
            for (id, name) in list {
                if entry(ui, theme::ACCENT, name, "", false).clicked() {
                    jump = Some(*id);
                }
            }
        }
        if let Some(d) = dest {
            let points = self.single_points(d);
            let Some(doc) = &self.doc else { return };
            let p = &doc.project;
            group(ui, "Without a spare");
            if sources.is_empty() {
                ui.label(note("Nothing arrives here yet."));
            } else if points.is_empty() {
                ui.label(note(
                    "Nothing: no single failure on the way takes a signal away.",
                ));
            } else {
                ui.label(note("If one of these fails, signals are missing here:"));
            }
            for (id, n) in points.iter() {
                let name = match (p.device(*id), p.cable(*id)) {
                    (Some(d), _) => d.name.clone(),
                    (_, Some(x)) => format!("{} > {}", p.end_label(x.from), p.end_label(x.to)),
                    _ => continue,
                };
                let lost = if *n >= sources.len() {
                    "all".into()
                } else {
                    format!("{n} of {}", sources.len())
                };
                if entry(ui, theme::WARN, &name, &lost, false).clicked() {
                    jump = Some(*id);
                }
            }
        }
        if let Some(id) = jump {
            self.jump_to(id);
        }
    }

    // ------------------------------------------------------------------
    // Failure

    fn failure_panel(&mut self, ui: &mut Ui) {
        group(ui, "Switch something off");
        if self.off.is_empty() {
            ui.label("Click a device or a cable to let it fail.");
            ui.label(note(
                "Several can fail at once. This is only played through: the plan is not changed.",
            ));
            return;
        }
        let f = self.failure();
        let Some(doc) = &self.doc else { return };
        let p = &doc.project;
        let name = |id: Id| match (p.device(id), p.cable(id)) {
            (Some(d), _) => d.name.clone(),
            (_, Some(x)) => format!("{} > {}", p.end_label(x.from), p.end_label(x.to)),
            _ => String::new(),
        };
        let mut on = None;
        let mut off: Vec<(String, Id)> = self.off.iter().map(|i| (name(*i), *i)).collect();
        off.sort();
        for (n, id) in off {
            ui.horizontal(|ui| {
                if ui
                    .add(icon_only(Icon::Power, "On again").quiet().small())
                    .clicked()
                {
                    on = Some(id);
                }
                ui.add(egui::Label::new(ui_kit::strong(n)).truncate());
            });
        }
        let reset = ui
            .add(button(Icon::Refresh, "Everything on again").quiet().small())
            .clicked();
        let mut jump = None;
        if !f.dark.is_empty() {
            group(ui, "Without power");
            for d in p.devices.iter().filter(|d| f.dark.contains(&d.id)) {
                if entry(ui, theme::ERROR, &d.name, "", false).clicked() {
                    jump = Some(d.id);
                }
            }
        }
        group(ui, "What arrives");
        if f.outcomes.is_empty() {
            ui.label(note(
                "The plan has no destination yet (screen, speaker, recorder).",
            ));
        }
        let mut list: Vec<&Outcome> = f.outcomes.iter().collect();
        list.sort_by_key(|o| o.state);
        for o in list {
            let k = match o.state {
                State::Off | State::Dead => theme::ERROR,
                State::Partial => theme::WARN,
                State::Backup | State::Fine => theme::OK,
                State::Unfed => c::OFF,
            };
            let r = entry(ui, k, &name(o.device), o.state.label(), false);
            if r.clicked() {
                jump = Some(o.device);
            }
            if o.state == State::Partial {
                let lost: Vec<String> = o.lost.iter().map(|s| name(*s)).collect();
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.label(note(format!("missing: {}", lost.join(", "))));
                });
            }
        }
        if let Some(id) = on {
            self.off.remove(&id);
        }
        if reset {
            self.off.clear();
        }
        if let Some(id) = jump {
            self.jump_to(id);
        }
    }

    // ------------------------------------------------------------------
    // Checks

    fn checks_panel(&mut self, ui: &mut Ui) {
        let list = self.problems();
        if list.is_empty() {
            group(ui, "Checks");
            ui_kit::status(ui, Status::Ok, "Nothing looks wrong", 14.0);
            return;
        }
        let mut pick = None;
        for (level, title, color) in [
            (Level::Error, "Errors", theme::ERROR),
            (Level::Warning, "Warnings", theme::WARN),
            (Level::Note, "Notes", c::OFF),
        ] {
            let some: Vec<_> = list
                .iter()
                .enumerate()
                .filter(|(_, x)| x.level == level)
                .collect();
            if some.is_empty() {
                continue;
            }
            group(ui, &format!("{title} ({})", some.len()));
            for (i, x) in some {
                let on = self.problem == Some(i);
                let fill = if on { theme::ACCENT_BG } else { c::BG2 };
                let r = egui::Frame::new()
                    .fill(fill)
                    .corner_radius(4)
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 8,
                        top: 6,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(RichText::new(&x.text).color(c::TEXT))
                                .selectable(false)
                                .wrap(),
                        );
                    });
                ui_kit::row_edge(ui.painter(), r.response.rect, color);
                let hit = ui.interact(
                    r.response.rect,
                    ui.scope_id().with(("problem", i)),
                    Sense::click(),
                );
                hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &x.text));
                if hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    pick = Some((i, x.about.first().copied()));
                }
            }
        }
        if let Some((i, about)) = pick {
            if self.problem == Some(i) {
                self.problem = None;
            } else {
                self.problem = Some(i);
                if let Some(id) = about {
                    self.jump_to(id);
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // The cable list as a page

    pub(crate) fn cables_page(&mut self, ui: &mut Ui) {
        let mut export = false;
        let mut number = false;
        let mut jump = None;
        let mut change = None;
        ui.horizontal(|ui| {
            ui_kit::heading(ui, "Cables");
            ui.add_space(sp::L);
            number = ui
                .add(button(Icon::Text, "Label all"))
                .on_hover_text("Gives every cable without a label one: V-01, A-01, P-01 …")
                .clicked();
            export = ui
                .add(button(Icon::Export, "Export CSV").quiet())
                .on_hover_text("For Excel or Numbers")
                .clicked();
        });
        ui.add_space(sp::S);
        let Some(doc) = &self.doc else { return };
        let rows = list::rows(&doc.project);
        let count = list::count(&doc.project);
        egui::Panel::right("pack")
            .resizable(false)
            .exact_size(280.0)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 18,
                ..Default::default()
            }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        group(ui, "To pack");
                        if count.is_empty() {
                            ui.label(note("No cables yet."));
                        }
                        for (kind, len, n) in &count {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [34.0, 20.0],
                                    egui::Label::new(ui_kit::mono(format!("{n} ×"))),
                                );
                                let len = if *len > 0.0 {
                                    format!("{len} m")
                                } else {
                                    "length open".into()
                                };
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(note(len));
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(egui::Label::new(kind).truncate());
                                            },
                                        );
                                    },
                                );
                            });
                        }
                    });
            });
        if rows.is_empty() {
            ui_kit::empty(ui, "No cables yet. Connect two ports in the drawing.");
        }
        // Columns that share the width; the last one takes the rest.
        let full = (ui.available_width() - 14.0).max(500.0);
        let gap = 8.0;
        let widths = [
            70.0,
            130.0,
            (full - 440.0) / 2.0 - 20.0,
            (full - 440.0) / 2.0 - 20.0,
            74.0,
        ];
        let last = full - widths.iter().sum::<f32>() - 6.0 * gap - 30.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (t, w) in ["Label", "Cable", "From", "To", "Length", "Notes"]
                .into_iter()
                .zip(widths.into_iter().chain([last]))
            {
                ui.allocate_ui_with_layout(
                    vec2(w, 18.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(w);
                        ui.label(note(t));
                    },
                );
            }
        });
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 26.0, rows.len(), |ui, range| {
                for r in &rows[range] {
                    let mut r = r.clone();
                    ui.push_id(r.id, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(26.0);
                            ui.spacing_mut().item_spacing.x = gap;
                            let mut key = None;
                            if ui
                                .add_sized([widths[0], 24.0], TextEdit::singleline(&mut r.name))
                                .changed()
                            {
                                key = Some("name");
                            }
                            let cell = |ui: &mut Ui, w: f32, text: RichText| {
                                ui.allocate_ui_with_layout(
                                    vec2(w, 24.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_width(w);
                                        ui.add(egui::Label::new(text).truncate());
                                    },
                                );
                            };
                            cell(
                                ui,
                                widths[1],
                                RichText::new(&r.kind).color(signal_color(r.signal)),
                            );
                            cell(ui, widths[2], RichText::new(&r.from));
                            cell(ui, widths[3], RichText::new(&r.to));
                            if ui
                                .add_sized([widths[4], 24.0], length_field(&mut r.length))
                                .changed()
                            {
                                key = Some("length");
                            }
                            if ui
                                .add_sized(
                                    [last.max(40.0), 24.0],
                                    TextEdit::singleline(&mut r.notes),
                                )
                                .changed()
                            {
                                key = Some("notes");
                            }
                            if ui
                                .add(icon_only(Icon::Eye, "Show in the plan").quiet().small())
                                .clicked()
                            {
                                jump = Some(r.id);
                            }
                            if let Some(k) = key {
                                change = Some((k, r));
                            }
                        });
                    });
                }
            });
        if let (Some((key, r)), Some(d)) = (change, self.doc.as_mut()) {
            d.edit(&format!("cable:{}:{key}", r.id), |p| {
                if let Some(x) = p.cable_mut(r.id) {
                    x.name = r.name;
                    x.length = r.length;
                    x.notes = r.notes;
                }
            });
        }
        if let (true, Some(d)) = (number, self.doc.as_mut()) {
            d.seal();
            d.edit("number", list::number);
        }
        if export {
            if let Some(path) = self.pick_save("csv", "CSV table") {
                let text = self
                    .doc
                    .as_ref()
                    .map(|d| list::csv(&d.project))
                    .unwrap_or_default();
                self.export(&path.with_extension("csv"), Ok(text.into_bytes()));
            }
        }
        if let Some(id) = jump {
            self.set_mode(Mode::Draw);
            self.jump_to(id);
            self.selected = HashSet::from([id]);
        }
    }

    /// The areas of the sheet as rectangles (tests).
    pub fn area_rects(&mut self) -> Vec<Rect> {
        self.view().areas.iter().map(area_rect).collect()
    }
}

fn length_field(v: &mut f32) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .range(0.0..=10_000.0)
        .speed(0.5)
        .max_decimals(1)
        .custom_formatter(|n, _| {
            if n > 0.0 {
                format!("{n} m")
            } else {
                "– m".into()
            }
        })
        .custom_parser(|s| {
            let s = s.trim().trim_end_matches('m').trim().replace(',', ".");
            if s.is_empty() || s == "–" {
                Some(0.0)
            } else {
                s.parse().ok()
            }
        })
}

/// Which input goes to which outputs.
fn routing_edit(ui: &mut Ui, d: &mut Device) {
    let ins: Vec<(Id, String)> = d
        .ports
        .iter()
        .filter(|q| q.dir.takes())
        .map(|q| (q.id, q.name.clone()))
        .collect();
    let outs: Vec<(Id, String)> = d
        .ports
        .iter()
        .filter(|q| q.dir.gives())
        .map(|q| (q.id, q.name.clone()))
        .collect();
    let Routing::Custom(ways) = &mut d.routing else {
        return;
    };
    for (i, name) in ins {
        ui.horizontal(|ui| {
            let n = ways.iter().filter(|w| w.0 == i).count();
            let text = match n {
                0 => "goes nowhere".to_string(),
                1 => {
                    let to = ways.iter().find(|w| w.0 == i).map_or(0, |w| w.1);
                    outs.iter()
                        .find(|o| o.0 == to)
                        .map_or(String::new(), |o| format!("to {}", o.1))
                }
                n => format!("to {n} outputs"),
            };
            ui.add_sized([110.0, 20.0], egui::Label::new(&name).truncate());
            let r = ui.add(button(Icon::Right, text).quiet().small());
            egui::Popup::menu(&r)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for (o, name) in &outs {
                                let mut on = ways.contains(&(i, *o));
                                if ui.checkbox(&mut on, name).changed() {
                                    if on {
                                        ways.push((i, *o));
                                    } else {
                                        ways.retain(|w| *w != (i, *o));
                                    }
                                }
                            }
                        });
                });
        });
    }
}

/// The name of the port after this one: "In 7" → "In 8".
fn next_name(name: &str) -> String {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    match name[stem.len()..].parse::<u32>() {
        Ok(n) => format!("{stem}{}", n.saturating_add(1)),
        Err(_) => format!("{} 2", name.trim_end()),
    }
}

fn ports_edit(
    ui: &mut Ui,
    d: &mut Device,
    used: &HashSet<End>,
    next: &mut Id,
    key: &mut &'static str,
) {
    let mut remove = None;
    let id = d.id;
    for (i, q) in d.ports.iter_mut().enumerate() {
        ui.push_id(q.id, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (icon, tip) = match q.dir {
                    Dir::In => (Icon::Import, "Input; click to change"),
                    Dir::Out => (Icon::Export, "Output; click to change"),
                    Dir::Both => (Icon::Refresh, "Both ways; click to change"),
                };
                let is_used = used.contains(&End {
                    device: id,
                    port: q.id,
                });
                let b = icon_only(icon, tip)
                    .quiet()
                    .small()
                    .color(signal_color(q.plug.signal()));
                // With a cable in it the direction stays.
                if ui.add_enabled(!is_used, b).clicked() {
                    q.dir = match q.dir {
                        Dir::In => Dir::Out,
                        Dir::Out => Dir::Both,
                        Dir::Both => Dir::In,
                    };
                }
                if ui
                    .add_sized([98.0, 24.0], TextEdit::singleline(&mut q.name))
                    .changed()
                {
                    *key = "port";
                }
                egui::ComboBox::from_id_salt("plug")
                    .width(ui.available_width() - 32.0)
                    .height(420.0)
                    .truncate()
                    .selected_text(q.plug.label())
                    .show_ui(ui, |ui| {
                        let mut last = None;
                        for x in Plug::ALL.iter().copied() {
                            if last != Some(x.signal()) {
                                last = Some(x.signal());
                                ui.label(
                                    RichText::new(x.signal().label())
                                        .size(12.0)
                                        .color(signal_color(x.signal())),
                                );
                            }
                            ui.selectable_value(&mut q.plug, x, x.label());
                        }
                    });
                let tip = if is_used {
                    "Delete the port and its cable"
                } else {
                    "Delete the port"
                };
                if ui.add(theme::remove_icon(tip)).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        d.ports.remove(i);
        *key = "port:remove";
    }
    ui.horizontal(|ui| {
        for (dir, text) in [
            (Dir::In, "Input"),
            (Dir::Out, "Output"),
            (Dir::Both, "Both ways"),
        ] {
            if ui.add(button(Icon::Plus, text).quiet().small()).clicked() {
                // Another one like the last of its kind.
                let like = d.ports.iter().rposition(|q| q.dir == dir);
                let mut q = like.and_then(|i| d.ports.get(i)).cloned().unwrap_or(Port {
                    id: 0,
                    name: format!(
                        "{} 0",
                        if dir == Dir::In {
                            "In"
                        } else if dir == Dir::Out {
                            "Out"
                        } else {
                            "Port"
                        }
                    ),
                    dir,
                    plug: d.ports.last().map_or(Plug::Sdi, |q| q.plug),
                    left: false,
                });
                q.name = next_name(&q.name);
                q.id = *next;
                *next += 1;
                let at = like.map_or(d.ports.len(), |i| i + 1);
                d.ports.insert(at, q);
                *key = "port:add";
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_on() {
        assert_eq!(next_name("In 7"), "In 8");
        assert_eq!(next_name("Program"), "Program 2");
        assert_eq!(next_name("7"), "8");
    }
}
