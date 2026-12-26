//! Colours and visual style, the same as the other Showtime Suite tools:
//! dark, with the same meaning colours everywhere (green = good, amber =
//! attention, red = error). Trace's own violet is also the colour of what
//! is active or selected: there is only one violet.

use crate::ui_buttons::{self, icon_only, Icon, IconButton};
use crate::ui_kit::{self, c, mix, r, sp, ts, Brand};
use egui::{pos2, vec2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui};

// The suite's tokens under the names Trace uses (see `ui_kit`).
pub const BG: Color32 = c::BG0;
pub const PANEL: Color32 = c::BG1;
pub const CARD: Color32 = c::BG2;
pub const LINE: Color32 = c::LINE;
pub const TEXT: Color32 = c::TEXT;
pub const MUTED: Color32 = c::TEXT2;
pub const OK: Color32 = c::OK;
/// Active, selected, focused: the brand violet.
pub const ACCENT: Color32 = BRAND;
/// Behind selected rows and texts.
pub const ACCENT_BG: Color32 = Color32::from_rgb(56, 42, 92);
/// The violet for texts and thin outlines on dark surfaces.
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(196, 181, 253);
pub const WARN: Color32 = c::WARN;
pub const ERROR: Color32 = c::ERROR;
/// Trace's own colour (launcher tile, icon).
pub const BRAND: Color32 = Color32::from_rgb(167, 139, 250);
/// Ink on the brand colour.
pub const ON_BRAND: Color32 = Color32::from_rgb(22, 12, 44);
/// The dimension lines beside group titles.
pub const HEAD_LINE: Color32 = Color32::from_rgb(86, 70, 130);

/// Small print: 12 px, secondary.
pub fn note(text: impl Into<String>) -> RichText {
    RichText::new(text).size(ts::META).color(c::TEXT2)
}

/// The name of a field.
pub fn field(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).color(c::TEXT2))
}

/// The title of a group in a side panel, drawn like a dimension line on a
/// plan: the word, a thin line, a tick at its end.
pub fn group(ui: &mut Ui, text: &str) {
    ui.add_space(sp::S);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        ui.label(RichText::new(text).size(ts::META).color(ACCENT_TEXT));
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(8.0), 14.0), Sense::hover());
        let line = Stroke::new(1.0, HEAD_LINE);
        let (y, x) = (rect.center().y + 1.0, rect.right() - 0.5);
        let p = ui.painter();
        p.hline(rect.left()..=x, y, line);
        p.vline(x, y - 3.5..=y + 3.5, line);
    });
    ui.add_space(1.0);
}

/// A line in a side panel: symbol, name (cut when too long), a number at the
/// right. The one shown has a tint and the violet edge.
pub fn nav_row(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    count: Option<usize>,
    on: bool,
    color: Option<Color32>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, label));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let radius = CornerRadius::same(r::S);
        if on {
            p.rect_filled(rect, radius, ACCENT_BG);
            ui_kit::row_edge(p, rect, ACCENT);
        } else if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, radius, c::BG3);
        }
        let mut x = rect.left() + 10.0;
        if let Some(i) = icon {
            let at = Rect::from_center_size(pos2(x + 7.0, rect.center().y), vec2(13.0, 13.0));
            let tint = color.unwrap_or(if on { ACCENT_TEXT } else { ACCENT });
            ui_buttons::paint(p, at, i, tint);
            x += 23.0;
        }
        let mut right = rect.right() - 8.0;
        if let Some(n) = count {
            let g = p.layout_no_wrap(
                n.to_string(),
                egui::FontId::monospace(ts::META),
                if on { c::TEXT } else { c::TEXT3 },
            );
            right -= g.size().x;
            p.galley(pos2(right, rect.center().y - g.size().y / 2.0), g, c::TEXT3);
            right -= 6.0;
        }
        let ink = color.unwrap_or(if on { c::TEXT_STRONG } else { c::TEXT });
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            egui::FontId::proportional(ts::BODY),
            ink,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(10.0));
        let g = p.layout_job(job);
        let cut = g.elided;
        p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, ink);
        if cut {
            return resp.on_hover_text(label);
        }
    }
    resp
}

/// Deletes rows and small things: quiet, with a red symbol.
pub fn remove(text: &str) -> IconButton {
    ui_buttons::button(Icon::Trash, text)
        .quiet()
        .small()
        .color(ERROR)
}

/// The same as a symbol alone.
pub fn remove_icon(name: &str) -> IconButton {
    icon_only(Icon::Trash, name).quiet().small().color(ERROR)
}

pub fn apply(ctx: &egui::Context) {
    let brand = Brand {
        color: BRAND,
        on: ON_BRAND,
    };
    ui_kit::apply(ctx, brand);
    ui_buttons::install(ctx, brand);
    // The kit's selection blue gives way to Trace's violet.
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.selection.bg_fill = ACCENT_BG;
        v.selection.stroke = Stroke::new(1.0, ACCENT_TEXT);
        v.hyperlink_color = ACCENT_TEXT;
        v.text_cursor.stroke.color = ACCENT_TEXT;
        // Fields and menus: a line one can see, violet under the pointer.
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, c::LINE);
        let lit = Stroke::new(1.0, mix(c::BG3, BRAND, 0.6));
        for w in [
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.bg_stroke = lit;
        }
    });
}
