//! Pages to print, as SVG: a sheet fitted on paper with a title block, and
//! the cable list.

use crate::layout::{cut, pt, text_width, Pt, Rect, View};
use crate::list;
use crate::model::{Id, Project};
use crate::plug::Signal;
use crate::rack;
use crate::scene::{draw, Anchor, Marks, Prim, Rgb, PAPER};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Paper {
    #[default]
    A4,
    A3,
    A2,
}

impl Paper {
    pub const ALL: [Paper; 3] = [Paper::A4, Paper::A3, Paper::A2];
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
        }
    }
    /// Landscape, in points.
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::A4 => (841.89, 595.28),
            Paper::A3 => (1190.55, 841.89),
            Paper::A2 => (1683.78, 1190.55),
        }
    }
}

const MARGIN: f32 = 26.0;
const FOOT: f32 = 44.0;

struct Page {
    w: f32,
    h: f32,
    body: String,
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn escape(s: &str) -> String {
    s.chars()
        // Control characters are not allowed in XML.
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

impl Page {
    fn new(paper: Paper) -> Page {
        let (w, h) = paper.size();
        Page {
            w,
            h,
            body: String::new(),
        }
    }

    fn put(&mut self, p: &Prim) {
        let b = &mut self.body;
        // Writing to a String cannot fail.
        let _ = match p {
            Prim::Box {
                rect: r,
                round,
                fill,
                line,
            } => {
                let fill = fill.map_or("none".into(), hex);
                let line = line.map_or(String::new(), |(w, c)| format!(" stroke=\"{}\" stroke-width=\"{w}\"", hex(c)));
                write!(
                    b,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{round}\" fill=\"{fill}\"{line}/>",
                    r.x,
                    r.y,
                    r.w.max(0.0),
                    r.h.max(0.0)
                )
            }
            Prim::Line {
                points,
                width,
                color,
                dashed,
            } => {
                let pts: Vec<String> = points.iter().map(|q| format!("{},{}", q.x, q.y)).collect();
                write!(
                    b,
                    "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\" stroke-linejoin=\"round\"{}/>",
                    pts.join(" "),
                    hex(*color),
                    if *dashed { " stroke-dasharray=\"6 4\"" } else { "" }
                )
            }
            Prim::Dot { at, r, fill, line } => write!(
                b,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{r}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                at.x,
                at.y,
                hex(*fill),
                hex(*line)
            ),
            Prim::Text {
                at,
                size,
                color,
                anchor,
                strong,
                text,
            } => write!(
                b,
                "<text x=\"{}\" y=\"{}\" font-family=\"Inter\" font-size=\"{size}\" font-weight=\"{}\" text-anchor=\"{}\" fill=\"{}\">{}</text>",
                at.x,
                at.y + size * 0.36,
                if *strong { 600 } else { 400 },
                match anchor {
                    Anchor::Left => "start",
                    Anchor::Middle => "middle",
                    Anchor::Right => "end",
                },
                hex(*color),
                escape(text)
            ),
        };
    }

    fn text(&mut self, at: Pt, size: f32, color: Rgb, strong: bool, anchor: Anchor, text: &str) {
        self.put(&Prim::Text {
            at,
            size,
            color,
            anchor,
            strong,
            text: text.into(),
        });
    }

    fn rule(&mut self, y: f32, color: Rgb) {
        self.put(&Prim::Line {
            points: vec![pt(MARGIN, y), pt(self.w - MARGIN, y)],
            width: 0.8,
            color,
            dashed: false,
        });
    }

    /// The title block at the bottom.
    fn foot(&mut self, p: &Project, name: &str, page: (usize, usize)) {
        let y = self.h - MARGIN - FOOT + 14.0;
        self.rule(y, PAPER.line);
        let title = if p.meta.title.trim().is_empty() {
            "Signal plan"
        } else {
            p.meta.title.trim()
        };
        let half = self.w / 2.0 - MARGIN - 10.0;
        self.text(
            pt(MARGIN, y + 12.0),
            12.0,
            PAPER.text,
            true,
            Anchor::Left,
            &cut(&format!("{title} · {name}"), 12.6, half),
        );
        let meta: Vec<&str> = [&p.meta.venue, &p.meta.date, &p.meta.author]
            .into_iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        self.text(
            pt(MARGIN, y + 26.0),
            9.0,
            PAPER.muted,
            false,
            Anchor::Left,
            &cut(&meta.join(" · "), 9.0, half),
        );
        let n = format!("{} / {}", page.0, page.1);
        self.text(
            pt(self.w - MARGIN, y + 26.0),
            9.0,
            PAPER.muted,
            false,
            Anchor::Right,
            &n,
        );
    }

    fn finish(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\"><rect width=\"{0}\" height=\"{1}\" fill=\"#ffffff\"/>{2}</svg>",
            self.w, self.h, self.body
        )
    }
}

/// One sheet of the plan, as large as fits (never above its natural size).
pub fn sheet(p: &Project, id: Id, paper: Paper, page: (usize, usize)) -> String {
    let mut out = Page::new(paper);
    let v = View::new(p, id);
    if let Some(b) = v.bounds() {
        let b = b.grow(8.0);
        let room = Rect {
            x: MARGIN,
            y: MARGIN,
            w: out.w - 2.0 * MARGIN,
            h: out.h - 2.0 * MARGIN - FOOT,
        };
        let s = (room.w / b.w).min(room.h / b.h).min(1.0);
        let (x, y) = (
            room.x + (room.w - b.w * s) / 2.0 - b.x * s,
            room.y + (room.h - b.h * s) / 2.0 - b.y * s,
        );
        let _ = write!(out.body, "<g transform=\"translate({x} {y}) scale({s})\">");
        for q in draw(&v, &PAPER, &Marks::default()) {
            out.put(&q);
        }
        out.body.push_str("</g>");
    }
    out.foot(p, p.sheet(id).map_or("", |s| s.name.as_str()), page);
    // The signals on this sheet, right aligned.
    let mut x = out.w - MARGIN;
    let y = out.h - MARGIN - FOOT + 26.0;
    for s in Signal::ALL.into_iter().rev() {
        if v.wires.iter().any(|w| w.signal == s) {
            out.text(pt(x, y), 9.0, PAPER.text, false, Anchor::Right, s.label());
            x -= text_width(s.label(), 9.0) + 6.0;
            out.put(&Prim::Line {
                points: vec![pt(x - 14.0, y), pt(x, y)],
                width: 2.4,
                color: s.ink(),
                dashed: false,
            });
            x -= 26.0;
        }
    }
    out.finish()
}

const LINE: f32 = 15.0;

/// The cable list and what to pack, on as many pages as it takes. `first` is
/// the number of its first page, `total` works out the last one.
pub fn cable_pages(
    p: &Project,
    paper: Paper,
    first: usize,
    total: impl Fn(usize) -> usize,
) -> Vec<String> {
    #[derive(Clone)]
    enum Row {
        Head([String; 6]),
        Cells([String; 6], Rgb),
        Title(String),
    }
    let head = Row::Head(["Label", "Cable", "From", "To", "Length", "Notes"].map(String::from));
    let mut rows = vec![Row::Title("Cable list".into()), head.clone()];
    for r in list::rows(p) {
        let len = if r.length > 0.0 {
            format!("{} m", r.length)
        } else {
            String::new()
        };
        rows.push(Row::Cells(
            [r.name, r.kind, r.from, r.to, len, r.notes],
            r.signal.ink(),
        ));
    }
    rows.push(Row::Title("To pack".into()));
    for (kind, len, n) in list::count(p) {
        let len = if len > 0.0 {
            format!("{len} m")
        } else {
            "length open".into()
        };
        rows.push(Row::Cells(
            [
                format!("{n} ×"),
                kind,
                len,
                String::new(),
                String::new(),
                String::new(),
            ],
            PAPER.line,
        ));
    }
    let (w, h) = paper.size();
    let per_page = ((h - 2.0 * MARGIN - FOOT) / LINE).floor().max(4.0) as usize;
    let mut pages: Vec<Vec<Row>> = vec![Vec::new()];
    for (i, r) in rows.iter().enumerate() {
        let full = pages.last().map_or(0, Vec::len);
        // No title at the very bottom.
        let alone = matches!(r, Row::Title(_)) && full + 2 > per_page;
        if full >= per_page || alone {
            let list = !rows[..i]
                .iter()
                .any(|x| matches!(x, Row::Title(t) if t == "To pack"));
            pages.push(if list && !matches!(r, Row::Title(_)) {
                vec![head.clone()]
            } else {
                Vec::new()
            });
        }
        if let Some(last) = pages.last_mut() {
            last.push(r.clone());
        }
    }
    let share = [0.09, 0.19, 0.25, 0.25, 0.08, 0.14];
    let n = pages.len();
    pages
        .into_iter()
        .enumerate()
        .map(|(i, rows)| {
            let mut out = Page::new(paper);
            for (k, r) in rows.iter().enumerate() {
                let y = MARGIN + (k as f32 + 0.5) * LINE;
                let (cells, strong, mark) = match r {
                    Row::Title(t) => {
                        // A little further from what is above it.
                        out.text(pt(MARGIN, y + 2.0), 12.0, PAPER.text, true, Anchor::Left, t);
                        continue;
                    }
                    Row::Head(c) => (c, true, None),
                    Row::Cells(c, k) => (c, false, Some(*k)),
                };
                if let Some(color) = mark {
                    out.put(&Prim::Box {
                        rect: Rect {
                            x: MARGIN,
                            y: y - 4.0,
                            w: 3.0,
                            h: 8.0,
                        },
                        round: 0.0,
                        fill: Some(color),
                        line: None,
                    });
                }
                let mut x = MARGIN + 8.0;
                for (c, s) in cells.iter().zip(share) {
                    let cw = (w - 2.0 * MARGIN - 8.0) * s;
                    out.text(
                        pt(x, y),
                        9.0,
                        PAPER.text,
                        strong,
                        Anchor::Left,
                        &cut(c, 9.2, cw - 6.0),
                    );
                    x += cw;
                }
                out.rule(y + LINE / 2.0, PAPER.head);
            }
            out.foot(p, "Cables", (first + i, total(n)));
            out.finish()
        })
        .collect()
}

/// Every rack from the front, as many on a page as fit, all at one scale.
fn rack_pages(p: &Project, paper: Paper) -> Vec<Page> {
    let (w, h) = paper.size();
    let (room_w, room_h) = (w - 2.0 * MARGIN, h - 2.0 * MARGIN - FOOT);
    let tallest = p.racks.iter().map(|r| rack::outline(r).1);
    let s = (room_h / tallest.fold(1.0, f32::max)).min(1.0);
    let gap = 28.0;
    let mut pages = Vec::new();
    let (mut x, mut y, mut row) = (0.0, 0.0, 0.0f32);
    for r in &p.racks {
        let (rw, rh) = rack::outline(r);
        let (rw, rh) = (rw * s, rh * s);
        if x > 0.0 && x + rw > room_w {
            (x, y, row) = (0.0, y + row + gap, 0.0);
        }
        if pages.is_empty() || y + rh > room_h + 0.5 {
            pages.push(Page::new(paper));
            (x, y, row) = (0.0, 0.0, 0.0);
        }
        if let Some(out) = pages.last_mut() {
            let (tx, ty) = (MARGIN + x, MARGIN + y);
            let _ = write!(
                out.body,
                "<g transform=\"translate({tx} {ty}) scale({s})\">"
            );
            for q in rack::draw(p, r, &PAPER) {
                out.put(&q);
            }
            out.body.push_str("</g>");
        }
        x += rw + gap;
        row = row.max(rh);
    }
    pages
}

/// The whole plan: the given sheets, then the racks and the cable list if
/// wanted.
pub fn pages(p: &Project, sheets: &[Id], racks: bool, cables: bool, paper: Paper) -> Vec<String> {
    let fronts = if racks {
        rack_pages(p, paper)
    } else {
        Vec::new()
    };
    let n = sheets.len() + fronts.len();
    let list = if cables {
        cable_pages(p, paper, n + 1, |k| n + k)
    } else {
        Vec::new()
    };
    let total = n + list.len();
    sheets
        .iter()
        .enumerate()
        .map(|(i, s)| sheet(p, *s, paper, (i + 1, total)))
        .chain(fronts.into_iter().enumerate().map(|(i, mut page)| {
            page.foot(p, "Racks", (sheets.len() + i + 1, total));
            page.finish()
        }))
        .chain(list)
        .collect()
}
