//! The start page and the print page.

use crate::app::{mark, App};
use crate::theme::{self, field, group, note};
use crate::ui_buttons::{button, icon_only, Icon};
use crate::ui_kit::{self, c, sp};
use egui::{vec2, RichText, Sense, Ui};
use std::path::PathBuf;
use tr_core::model::Id;
use tr_core::svg::{self, Paper};

pub struct PrintState {
    pub paper: Paper,
    /// Sheets left out.
    pub without: Vec<Id>,
    pub racks: bool,
    pub cables: bool,
    page: usize,
    pages: Vec<String>,
    made: Option<(u64, Paper, Vec<Id>, bool, bool)>,
    shown: Option<(usize, egui::TextureHandle)>,
    error: Option<String>,
}

impl Default for PrintState {
    fn default() -> Self {
        PrintState {
            paper: Paper::A4,
            without: Vec::new(),
            racks: true,
            cables: true,
            page: 0,
            pages: Vec::new(),
            made: None,
            shown: None,
            error: None,
        }
    }
}

impl App {
    pub(crate) fn start_page(&mut self, ui: &mut Ui) {
        let mut open: Option<PathBuf> = None;
        let width = 620.0f32.min(ui.available_width() - 40.0);
        let left = (ui.available_width() - width) / 2.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space((ui.available_height() * 0.12).max(20.0));
                ui.horizontal(|ui| {
                    ui.add_space(left);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                            mark(ui.painter(), r);
                            ui.add_space(sp::S);
                            ui.vertical(|ui| {
                                ui.add_space(sp::S);
                                ui.label(RichText::new("Trace").size(30.0).color(c::TEXT_STRONG));
                                ui.label(
                                    RichText::new("Signal paths for shows and broadcasts")
                                        .color(c::TEXT2),
                                );
                            });
                        });
                        ui.add_space(sp::L);
                        ui.horizontal(|ui| {
                            if ui.add(button(Icon::Plus, "New plan").primary()).clicked() {
                                self.new_project();
                            }
                            if ui.add(button(Icon::Folder, "Open…")).clicked() {
                                self.open(None);
                            }
                        });
                        if self.untitled_recovery.is_some() {
                            ui.add_space(sp::L);
                            ui_kit::banner(theme::WARN).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label("There is a plan from last time that was not saved.");
                                ui.add_space(sp::XS);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(button(Icon::Refresh, "Continue it").small())
                                        .clicked()
                                    {
                                        self.recover_untitled();
                                    }
                                    if ui.add(theme::remove("Discard…")).clicked() {
                                        self.ask_discard_recovery();
                                    }
                                });
                            });
                        }
                        ui.add_space(sp::S);
                        if !self.settings.recent.is_empty() {
                            group(ui, "Recent plans");
                            for p in &self.settings.recent {
                                let name = p
                                    .file_stem()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let there = p.exists();
                                let r = ui
                                    .add_enabled_ui(there, |ui| {
                                        theme::nav_row(
                                            ui,
                                            Some(Icon::File),
                                            &name,
                                            None,
                                            false,
                                            None,
                                        )
                                    })
                                    .inner
                                    .on_hover_text(p.display().to_string())
                                    .on_disabled_hover_text(format!("Not there: {}", p.display()));
                                if r.clicked() {
                                    open = Some(p.clone());
                                }
                            }
                        }
                        group(ui, "Examples");
                        if theme::nav_row(
                            ui,
                            Some(Icon::Video),
                            "Conference with live stream",
                            None,
                            false,
                            None,
                        )
                        .clicked()
                        {
                            self.open_demo_stream();
                        }
                        if theme::nav_row(
                            ui,
                            Some(Icon::Sound),
                            "Open air concert",
                            None,
                            false,
                            None,
                        )
                        .clicked()
                        {
                            self.open_demo_concert();
                        }
                        ui.add_space(sp::XL);
                        ui.label(note(format!("Version {}", env!("CARGO_PKG_VERSION"))));
                    });
                });
            });
        if open.is_some() {
            self.open(open);
        }
    }

    /// The sheets to print, in order.
    fn print_sheets(&self) -> Vec<Id> {
        self.doc
            .iter()
            .flat_map(|d| &d.project.sheets)
            .map(|s| s.id)
            .filter(|s| !self.print.without.contains(s))
            .collect()
    }

    fn make_pages(&mut self) {
        let sheets = self.print_sheets();
        let Some(d) = &self.doc else { return };
        let key = (
            d.generation,
            self.print.paper,
            sheets.clone(),
            self.print.racks,
            self.print.cables,
        );
        if self.print.made.as_ref() == Some(&key) {
            return;
        }
        self.print.pages = svg::pages(
            &d.project,
            &sheets,
            self.print.racks,
            self.print.cables,
            self.print.paper,
        );
        self.print.made = Some(key);
        self.print.shown = None;
        self.print.page = self
            .print
            .page
            .min(self.print.pages.len().saturating_sub(1));
    }

    /// The plan as PDF, as chosen on the print page.
    pub fn pdf(&mut self) -> Result<Vec<u8>, String> {
        self.make_pages();
        if self.print.pages.is_empty() {
            return Err("Nothing is chosen to print.".into());
        }
        tr_print::pdf(&self.print.pages).map_err(|e| e.to_string())
    }

    pub(crate) fn print_page(&mut self, ui: &mut Ui) {
        self.make_pages();
        let (mut pdf, mut png) = (false, false);
        egui::Panel::left("print_options")
            .resizable(false)
            .exact_size(250.0)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                right: 18,
                ..Default::default()
            }))
            .show(ui, |ui| {
                ui_kit::heading(ui, "Print");
                group(ui, "Paper");
                ui.horizontal(|ui| {
                    for p in Paper::ALL {
                        if ui
                            .add(
                                button(Icon::File, p.label())
                                    .small()
                                    .selected(self.print.paper == p),
                            )
                            .clicked()
                        {
                            self.print.paper = p;
                        }
                    }
                });
                group(ui, "Pages");
                if let Some(d) = &self.doc {
                    for s in &d.project.sheets {
                        let mut on = !self.print.without.contains(&s.id);
                        if ui.checkbox(&mut on, s.name.as_str()).changed() {
                            if on {
                                self.print.without.retain(|x| *x != s.id);
                            } else {
                                self.print.without.push(s.id);
                            }
                        }
                    }
                }
                if self
                    .doc
                    .as_ref()
                    .is_some_and(|d| !d.project.racks.is_empty())
                {
                    ui.checkbox(&mut self.print.racks, "Racks");
                }
                ui.checkbox(&mut self.print.cables, "Cable list");
                ui.add_space(sp::L);
                let ready = !self.print.pages.is_empty();
                pdf = ui
                    .add_enabled(ready, button(Icon::Export, "Export PDF").primary())
                    .clicked();
                ui.add_space(sp::XS);
                png = ui
                    .add_enabled(ready, button(Icon::Image, "This page as PNG").quiet())
                    .clicked();
                if let Some(e) = &self.print.error {
                    ui.label(RichText::new(e).color(theme::ERROR));
                }
            });
        let n = self.print.pages.len();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.print.page > 0,
                    icon_only(Icon::Left, "Page before").quiet().small(),
                )
                .clicked()
            {
                self.print.page -= 1;
            }
            field(
                ui,
                &format!(
                    "Page {} of {n}",
                    if n == 0 { 0 } else { self.print.page + 1 }
                ),
            );
            if ui
                .add_enabled(
                    self.print.page + 1 < n,
                    icon_only(Icon::Right, "Next page").quiet().small(),
                )
                .clicked()
            {
                self.print.page += 1;
            }
        });
        ui.add_space(sp::S);
        let page = self.print.page;
        if self.print.shown.as_ref().is_none_or(|s| s.0 != page) {
            self.print.error = None;
            if let Some(svg) = self.print.pages.get(page) {
                // Sharp enough for the window, whatever the paper.
                let scale = 1900.0 / self.print.paper.size().0;
                let pic = tr_print::png(svg, scale)
                    .map_err(|e| e.to_string())
                    .and_then(|b| image::load_from_memory(&b).map_err(|e| e.to_string()));
                match pic {
                    Ok(i) => {
                        let i = i.to_rgba8();
                        let size = [i.width() as usize, i.height() as usize];
                        let pic = egui::ColorImage::from_rgba_unmultiplied(size, &i);
                        let t = ui.ctx().load_texture(
                            "page",
                            pic,
                            egui::TextureOptions::LINEAR
                                .with_mipmap_mode(Some(egui::TextureFilter::Linear)),
                        );
                        self.print.shown = Some((page, t));
                    }
                    Err(e) => self.print.error = Some(e),
                }
            }
        }
        match &self.print.shown {
            Some((_, t)) if n > 0 => {
                let (w, h) = self.print.paper.size();
                let room = ui.available_size();
                let s = (room.x / w).min(room.y / h);
                ui.add(egui::Image::new((t.id(), vec2(w, h) * s)).alt_text("Preview of the page"));
            }
            _ => ui_kit::empty(ui, "Choose at least one sheet or the cable list."),
        }
        if pdf {
            if let Some(path) = self.pick_save("pdf", "PDF") {
                let data = self.pdf();
                self.export(&path.with_extension("pdf"), data);
            }
        }
        if png {
            if let Some(path) = self.pick_save("png", "PNG picture") {
                let data = self
                    .print
                    .pages
                    .get(page)
                    .ok_or("no page".to_string())
                    // 300 dpi.
                    .and_then(|s| tr_print::png(s, 300.0 / 72.0).map_err(|e| e.to_string()));
                self.export(&path.with_extension("png"), data);
            }
        }
    }
}
