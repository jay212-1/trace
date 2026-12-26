//! The drawing as simple shapes: the window and the prints paint the same.

use crate::layout::{area_rect, cut, pt, text_width, Pt, Rect, View, MODEL, NAME, PORT};
use crate::model::{Dir, Id};
use std::collections::HashMap;

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Box {
        rect: Rect,
        round: f32,
        fill: Option<Rgb>,
        line: Option<(f32, Rgb)>,
    },
    Line {
        points: Vec<Pt>,
        width: f32,
        color: Rgb,
        dashed: bool,
    },
    Dot {
        at: Pt,
        r: f32,
        fill: Rgb,
        line: Rgb,
    },
    /// `at` is the middle of the line of text.
    Text {
        at: Pt,
        size: f32,
        color: Rgb,
        anchor: Anchor,
        strong: bool,
        text: String,
    },
}

pub struct Palette {
    pub paper: Rgb,
    pub area: Rgb,
    pub area_line: Rgb,
    pub body: Rgb,
    pub head: Rgb,
    pub line: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub error: Rgb,
    pub warn: Rgb,
    pub ok: Rgb,
    pub print: bool,
}

pub const DARK: Palette = Palette {
    paper: [15, 17, 20],
    area: [19, 22, 26],
    area_line: [70, 77, 89],
    body: [28, 31, 37],
    head: [42, 47, 56],
    line: [70, 77, 89],
    text: [236, 238, 241],
    muted: [166, 172, 182],
    accent: [167, 139, 250],
    error: [240, 82, 79],
    warn: [227, 179, 65],
    ok: [63, 185, 80],
    print: false,
};

pub const PAPER: Palette = Palette {
    paper: [255, 255, 255],
    area: [247, 248, 250],
    area_line: [150, 158, 170],
    body: [255, 255, 255],
    head: [232, 235, 240],
    line: [90, 98, 112],
    text: [20, 23, 28],
    muted: [84, 92, 106],
    accent: [109, 40, 217],
    error: [190, 30, 44],
    warn: [166, 116, 0],
    ok: [20, 128, 62],
    print: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// On the path.
    Lit,
    /// Switched off by hand.
    Off,
    /// No power.
    Dark,
    /// Nothing arrives.
    Dead,
    Partial,
    Backup,
    Error,
    Warning,
}

#[derive(Clone, Debug, Default)]
pub struct Marks {
    pub marks: HashMap<Id, Mark>,
    /// Everything without a mark steps back.
    pub dim: bool,
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8;
    [f(0), f(1), f(2)]
}

/// The word shown at a device in this state.
fn tag(m: Mark) -> Option<&'static str> {
    match m {
        Mark::Off => Some("OFF"),
        Mark::Dark => Some("NO POWER"),
        Mark::Dead => Some("NO SIGNAL"),
        Mark::Partial => Some("SOURCES MISSING"),
        Mark::Backup => Some("ON BACKUP"),
        _ => None,
    }
}

pub fn draw(v: &View, c: &Palette, marks: &Marks) -> Vec<Prim> {
    let mut out = Vec::new();
    let back = |on: bool, k: Rgb| if on { mix(k, c.paper, 0.78) } else { k };
    for a in &v.areas {
        let rect = area_rect(a);
        out.push(Prim::Box {
            rect,
            round: 4.0,
            fill: Some(c.area),
            line: Some((1.0, back(marks.dim, c.area_line))),
        });
        out.push(Prim::Text {
            at: pt(a.x + 10.0, a.y + 14.0),
            size: NAME,
            color: back(marks.dim, c.muted),
            anchor: Anchor::Left,
            strong: true,
            text: cut(&a.name, NAME, a.w - 20.0),
        });
    }
    // Those that matter on top.
    let mut wires: Vec<_> = v.wires.iter().collect();
    wires.sort_by_key(|w| marks.marks.contains_key(&w.cable));
    for w in wires {
        let mark = marks.marks.get(&w.cable).copied();
        let own = if c.print {
            w.signal.ink()
        } else {
            w.signal.color()
        };
        let dim = marks.dim && mark.is_none();
        let (color, width, dashed) = match mark {
            Some(Mark::Lit) => (own, 3.0, false),
            Some(Mark::Error) => (c.error, 3.0, false),
            Some(Mark::Warning) => (c.warn, 3.0, false),
            Some(Mark::Off | Mark::Dead | Mark::Dark) => (c.error, 1.8, true),
            _ => (back(dim, own), 1.8, false),
        };
        out.push(Prim::Line {
            points: w.points.clone(),
            width,
            color,
            dashed,
        });
        if mark == Some(Mark::Off) {
            // A cross where it is cut.
            let m = middle(&w.points);
            for d in [1.0, -1.0] {
                out.push(Prim::Line {
                    points: vec![pt(m.x - 6.0, m.y - 6.0 * d), pt(m.x + 6.0, m.y + 6.0 * d)],
                    width: 2.5,
                    color: c.error,
                    dashed: false,
                });
            }
        }
        if let (Some((text, right)), Some(end)) = (&w.away, w.points.last()) {
            out.push(Prim::Text {
                at: pt(end.x + if *right { 4.0 } else { -4.0 }, end.y),
                size: PORT,
                color: back(dim, own),
                anchor: if *right { Anchor::Left } else { Anchor::Right },
                strong: false,
                text: text.clone(),
            });
        }
        if !w.label.is_empty() {
            let size = 10.0;
            let tw = text_width(&w.label, size) + 6.0;
            // On the longest level piece that has room for it.
            let spot = w
                .points
                .windows(2)
                .filter(|s| s[0].y == s[1].y)
                .map(|s| ((s[0].x - s[1].x).abs(), pt((s[0].x + s[1].x) / 2.0, s[0].y)))
                .filter(|s| s.0 >= tw + 4.0)
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, at)) = spot {
                out.push(Prim::Box {
                    rect: Rect {
                        x: at.x - tw / 2.0,
                        y: at.y - 7.0,
                        w: tw,
                        h: 14.0,
                    },
                    round: 2.0,
                    fill: Some(if v.areas.iter().any(|a| area_rect(a).contains(at)) {
                        c.area
                    } else {
                        c.paper
                    }),
                    line: None,
                });
                out.push(Prim::Text {
                    at,
                    size,
                    color: back(dim, mix(own, c.text, 0.35)),
                    anchor: Anchor::Middle,
                    strong: false,
                    text: w.label.clone(),
                });
            }
        }
    }
    for b in &v.boxes {
        let mark = marks.marks.get(&b.id).copied();
        let dim = marks.dim && mark.is_none();
        let edge = match mark {
            Some(Mark::Lit) => Some(c.accent),
            Some(Mark::Off | Mark::Dead | Mark::Dark | Mark::Error) => Some(c.error),
            Some(Mark::Partial | Mark::Warning) => Some(c.warn),
            Some(Mark::Backup) => Some(c.ok),
            None => None,
        };
        let line = edge.map_or((1.0, back(dim, c.line)), |k| (2.0, k));
        out.push(Prim::Box {
            rect: b.rect,
            round: 4.0,
            fill: Some(c.body),
            line: None,
        });
        out.push(Prim::Box {
            rect: Rect {
                h: b.head - 4.0,
                ..b.rect
            },
            round: 4.0,
            fill: Some(back(dim, c.head)),
            line: None,
        });
        out.push(Prim::Box {
            rect: b.rect,
            round: 4.0,
            fill: None,
            line: Some(line),
        });
        let text =
            |x: f32, y: f32, size: f32, color: Rgb, anchor, strong, text: String| Prim::Text {
                at: pt(x, y),
                size,
                color,
                anchor,
                strong,
                text,
            };
        let room = b.rect.w - 20.0;
        let left = b.rect.x + 10.0;
        out.push(text(
            left,
            b.rect.y + 13.0,
            NAME,
            back(dim, c.text),
            Anchor::Left,
            true,
            cut(&b.name, NAME * 1.06, room),
        ));
        if !b.model.is_empty() {
            out.push(text(
                left,
                b.rect.y + 27.5,
                MODEL,
                back(dim, c.muted),
                Anchor::Left,
                false,
                cut(&b.model, MODEL, room),
            ));
        }
        for q in &b.ports {
            let own = if c.print {
                q.plug.signal().ink()
            } else {
                q.plug.signal().color()
            };
            let own = back(dim, own);
            out.push(Prim::Dot {
                at: q.at,
                r: if q.dir == Dir::Both { 5.0 } else { 4.2 },
                fill: if q.used { own } else { c.body },
                line: own,
            });
            let (x, anchor) = if q.left {
                (q.at.x + 10.0, Anchor::Left)
            } else {
                (q.at.x - 10.0, Anchor::Right)
            };
            let k = if q.used { c.text } else { c.muted };
            out.push(text(
                x,
                q.at.y,
                PORT,
                back(dim, k),
                anchor,
                false,
                cut(&q.name, PORT, b.rect.w - 30.0),
            ));
        }
        if b.hidden > 0 {
            let t = format!("{} free", b.hidden);
            let at = b.rect;
            out.push(text(
                at.center().x,
                at.bottom() - 10.0,
                PORT,
                back(dim, c.muted),
                Anchor::Middle,
                false,
                t,
            ));
        }
        if let (Some(t), Some(k)) = (mark.and_then(tag), edge) {
            let w = text_width(t, 10.0) + 10.0;
            let r = Rect {
                x: b.rect.x,
                y: b.rect.y - 18.0,
                w,
                h: 15.0,
            };
            out.push(Prim::Box {
                rect: r,
                round: 2.0,
                fill: Some(k),
                line: None,
            });
            let ink = if c.print { [255; 3] } else { [12, 14, 16] };
            out.push(text(
                r.center().x,
                r.center().y,
                10.0,
                ink,
                Anchor::Middle,
                true,
                t.into(),
            ));
        }
    }
    out
}

/// Half way along a line.
pub fn middle(points: &[Pt]) -> Pt {
    let len = |s: &[Pt]| (s[0].x - s[1].x).abs() + (s[0].y - s[1].y).abs();
    let mut left = points.windows(2).map(len).sum::<f32>() / 2.0;
    for s in points.windows(2) {
        let l = len(s);
        if l > 0.0 && left <= l {
            let t = left / l;
            return pt(
                s[0].x + (s[1].x - s[0].x) * t,
                s[0].y + (s[1].y - s[0].y) * t,
            );
        }
        left -= l;
    }
    points.first().copied().unwrap_or_default()
}
