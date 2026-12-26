//! Where things are on a sheet: device boxes with their ports, and the way
//! each cable takes around the boxes.

use crate::model::{Area, Dir, End, Id, Project};
use crate::plug::{Plug, Signal};
use std::collections::HashMap;

pub const GRID: f32 = 10.0;
pub const ROW: f32 = 20.0;
pub const NAME: f32 = 13.0;
pub const MODEL: f32 = 10.5;
pub const PORT: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

pub fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> Pt {
        pt(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
    pub fn touches(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn holds(&self, o: &Rect) -> bool {
        o.x >= self.x && o.right() <= self.right() && o.y >= self.y && o.bottom() <= self.bottom()
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect {
            x,
            y,
            w: self.right().max(o.right()) - x,
            h: self.bottom().max(o.bottom()) - y,
        }
    }
    pub fn grow(&self, d: f32) -> Rect {
        Rect {
            x: self.x - d,
            y: self.y - d,
            w: self.w + 2.0 * d,
            h: self.h + 2.0 * d,
        }
    }
}

/// About how wide a text is (Inter and egui's Ubuntu are close enough).
pub fn text_width(s: &str, size: f32) -> f32 {
    s.chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '(' | ')' | ' ' => {
                0.31
            }
            'f' | 't' | 'r' | '-' | '/' => 0.40,
            'm' | 'w' | 'M' | 'W' | '…' | '→' => 0.92,
            c if c.is_uppercase() => 0.71,
            _ => 0.61,
        })
        .sum::<f32>()
        * size
}

/// `s`, cut with "…" to fit into `width`.
pub fn cut(s: &str, size: f32, width: f32) -> String {
    if text_width(s, size) <= width {
        return s.into();
    }
    let mut out = String::new();
    let mut w = text_width("…", size);
    for c in s.chars() {
        w += text_width(c.encode_utf8(&mut [0; 4]), size);
        if w > width {
            break;
        }
        out.push(c);
    }
    format!("{}…", out.trim_end())
}

#[derive(Clone, Debug, PartialEq)]
pub struct PortSpot {
    pub end: End,
    pub at: Pt,
    pub left: bool,
    pub name: String,
    pub plug: Plug,
    pub dir: Dir,
    pub used: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DevBox {
    pub id: Id,
    pub rect: Rect,
    /// Height of the head with the name.
    pub head: f32,
    pub name: String,
    pub model: String,
    pub ports: Vec<PortSpot>,
    /// Free ports not drawn.
    pub hidden: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub cable: Id,
    pub signal: Signal,
    pub points: Vec<Pt>,
    pub label: String,
    /// The other end is on another sheet: its name, and whether the text
    /// goes to the right.
    pub away: Option<(String, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub boxes: Vec<DevBox>,
    pub wires: Vec<Wire>,
    pub areas: Vec<Area>,
}

impl View {
    pub fn new(p: &Project, sheet: Id) -> View {
        let hidden = p.sheet(sheet).map(|s| s.hidden.clone()).unwrap_or_default();
        let shown = |plug: Plug| !hidden.contains(&plug.signal());
        let used = p.used_ports();
        let mut boxes = Vec::new();
        for d in &p.devices {
            let Some(at) = d.place(sheet) else { continue };
            let head = if d.model.is_empty() { 30.0 } else { 40.0 };
            let mut ports = Vec::new();
            let (mut rows, mut hidden) = ([0usize; 2], 0);
            let (mut lw, mut rw) = (0.0f32, 0.0f32);
            for q in d.ports.iter().filter(|q| shown(q.plug)) {
                let end = End {
                    device: d.id,
                    port: q.id,
                };
                let is_used = used.contains(&end);
                if d.compact && !is_used {
                    hidden += 1;
                    continue;
                }
                let left = q.on_left();
                let row = &mut rows[usize::from(!left)];
                let w = text_width(&q.name, PORT);
                if left {
                    lw = lw.max(w);
                } else {
                    rw = rw.max(w);
                }
                ports.push(PortSpot {
                    end,
                    at: pt(0.0, at.y + head + ROW / 2.0 + *row as f32 * ROW),
                    left,
                    name: q.name.clone(),
                    plug: q.plug,
                    dir: q.dir,
                    used: is_used,
                });
                *row += 1;
            }
            let w = (lw + rw + 44.0)
                .max(text_width(&d.name, NAME) * 1.06 + 24.0)
                .max(text_width(&d.model, MODEL).min(200.0) + 24.0)
                .clamp(120.0, 340.0);
            let w = (w / 20.0).ceil() * 20.0;
            for q in &mut ports {
                q.at.x = if q.left { at.x } else { at.x + w };
            }
            let n = rows[0].max(rows[1]);
            let more = if hidden > 0 { ROW } else { 0.0 };
            boxes.push(DevBox {
                id: d.id,
                rect: Rect {
                    x: at.x,
                    y: at.y,
                    w,
                    h: head + n as f32 * ROW + more,
                },
                head,
                name: d.name.clone(),
                model: d.model.clone(),
                ports,
                hidden,
            });
        }
        let wires = route_all(p, &boxes);
        View {
            boxes,
            wires,
            areas: p
                .areas
                .iter()
                .filter(|a| a.sheet == sheet)
                .cloned()
                .collect(),
        }
    }

    pub fn device(&self, id: Id) -> Option<&DevBox> {
        self.boxes.iter().find(|b| b.id == id)
    }

    /// Everything on the sheet; `None` when it is empty.
    pub fn bounds(&self) -> Option<Rect> {
        let wires = self.wires.iter().map(|w| {
            let mut r: Option<Rect> = None;
            for q in &w.points {
                let one = Rect {
                    x: q.x,
                    y: q.y,
                    w: 0.0,
                    h: 0.0,
                };
                r = Some(r.map_or(one, |r| r.union(&one)));
            }
            let mut r = r.unwrap_or_default();
            if let Some((text, right)) = &w.away {
                let tw = text_width(text, PORT) + 6.0;
                r.w += tw;
                if !right {
                    r.x -= tw;
                }
            }
            r
        });
        self.boxes
            .iter()
            .map(|b| b.rect)
            .chain(self.areas.iter().map(area_rect))
            .chain(wires)
            .reduce(|a, b| a.union(&b))
    }

    /// The topmost device at `at`.
    pub fn device_at(&self, at: Pt) -> Option<&DevBox> {
        self.boxes.iter().rev().find(|b| b.rect.contains(at))
    }

    /// The nearest port within `reach`.
    pub fn port_at(&self, at: Pt, reach: f32) -> Option<&PortSpot> {
        self.boxes
            .iter()
            .flat_map(|b| &b.ports)
            .map(|q| {
                (
                    ((q.at.x - at.x).powi(2) + (q.at.y - at.y).powi(2)).sqrt(),
                    q,
                )
            })
            .filter(|(d, _)| *d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    /// The nearest cable within `reach`.
    pub fn wire_at(&self, at: Pt, reach: f32) -> Option<&Wire> {
        self.wires
            .iter()
            .filter_map(|w| {
                let d = w
                    .points
                    .windows(2)
                    .map(|s| {
                        let (x0, x1) = (s[0].x.min(s[1].x), s[0].x.max(s[1].x));
                        let (y0, y1) = (s[0].y.min(s[1].y), s[0].y.max(s[1].y));
                        let (dx, dy) = (at.x - at.x.clamp(x0, x1), at.y - at.y.clamp(y0, y1));
                        (dx * dx + dy * dy).sqrt()
                    })
                    .fold(f32::INFINITY, f32::min);
                (d <= reach).then_some((d, w))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }
}

pub fn area_rect(a: &Area) -> Rect {
    Rect {
        x: a.x,
        y: a.y,
        w: a.w,
        h: a.h,
    }
}

fn route_all(p: &Project, boxes: &[DevBox]) -> Vec<Wire> {
    let spots: HashMap<End, &PortSpot> = boxes
        .iter()
        .flat_map(|b| &b.ports)
        .map(|q| (q.end, q))
        .collect();
    let on_sheet: std::collections::HashSet<Id> = boxes.iter().map(|b| b.id).collect();
    let rects: Vec<Rect> = boxes.iter().map(|b| b.rect).collect();
    let mut laid = Laid::default();
    let mut wires = Vec::new();
    for c in &p.cables {
        let mut label = c.name.clone();
        if !label.is_empty() && c.length > 0.0 {
            label = format!("{label} · {} m", c.length);
        }
        let mut wire = Wire {
            cable: c.id,
            signal: Signal::Control,
            points: Vec::new(),
            label,
            away: None,
        };
        match (spots.get(&c.from), spots.get(&c.to)) {
            (Some(a), Some(b)) => {
                wire.signal = a.plug.signal();
                wire.points = laid.route(a, b, &rects);
                wires.push(wire);
            }
            (Some(a), None) if !on_sheet.contains(&c.to.device) => {
                wires.push(away(wire, a, p.end_label(c.to)));
            }
            (None, Some(b)) if !on_sheet.contains(&c.from.device) => {
                wires.push(away(wire, b, p.end_label(c.from)));
            }
            _ => {}
        }
    }
    wires
}

fn away(mut w: Wire, q: &PortSpot, other: String) -> Wire {
    let dir = if q.left { -1.0 } else { 1.0 };
    w.signal = q.plug.signal();
    w.points = vec![q.at, pt(q.at.x + dir * 24.0, q.at.y)];
    w.label = String::new();
    w.away = Some((other, !q.left));
    w
}

/// Straight pieces already in use: position, from, to, and whose they are;
/// sorted by position, so that only the ones nearby are looked at.
#[derive(Default)]
struct Laid {
    upright: Vec<Piece>,
    level: Vec<Piece>,
}

/// How long two ranges run along each other.
fn shared(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

type Piece = (f32, f32, f32, End);

/// The pieces with a position between `lo` and `hi` (without them).
fn between(all: &[Piece], lo: f32, hi: f32) -> &[Piece] {
    let a = all.partition_point(|l| l.0 <= lo);
    let b = all.partition_point(|l| l.0 < hi);
    all.get(a..b).unwrap_or(&[])
}

fn insert(all: &mut Vec<Piece>, new: Piece) {
    let at = all.partition_point(|l| l.0 <= new.0);
    all.insert(at, new);
}

impl Laid {
    /// What a way costs: boxes it runs through, then length, corners and
    /// other cables. `None` as soon as it cannot beat `best`.
    fn cost(
        &self,
        pts: &[Pt],
        from: End,
        rects: &[Rect],
        best: Option<(usize, f32)>,
    ) -> Option<(usize, f32)> {
        let pieces = || {
            pts.windows(2).map(|s| {
                let xs = (s[0].x.min(s[1].x), s[0].x.max(s[1].x));
                let ys = (s[0].y.min(s[1].y), s[0].y.max(s[1].y));
                (xs, ys, s[0].x == s[1].x)
            })
        };
        let worse = |hits: usize, cost: f32| {
            best.is_some_and(|b| hits > b.0 || (hits == b.0 && cost >= b.1))
        };
        // The cheap part first: most ways end here.
        let mut cost = pts.len() as f32 * 12.0;
        cost += pieces()
            .map(|(xs, ys, _)| (xs.1 - xs.0) + (ys.1 - ys.0))
            .sum::<f32>();
        if worse(0, cost) {
            return None;
        }
        let mut hits = 0;
        for (xs, ys, _) in pieces() {
            hits += rects
                .iter()
                .filter(|r| xs.0 < r.right() && xs.1 > r.x && ys.0 < r.bottom() && ys.1 > r.y)
                .count();
            if worse(hits, cost) {
                return None;
            }
        }
        for (xs, ys, up) in pieces() {
            let (at, range) = if up { (xs.0, ys) } else { (ys.0, xs) };
            let (along, across) = if up {
                (&self.upright, &self.level)
            } else {
                (&self.level, &self.upright)
            };
            for l in between(along, at - 7.0, at + 7.0)
                .iter()
                .filter(|l| l.3 != from)
            {
                let n = shared(range, (l.1, l.2));
                if n > 0.0 {
                    cost += 60.0 + n * 3.0;
                }
            }
            if worse(hits, cost) {
                return None;
            }
            cost += between(across, range.0, range.1)
                .iter()
                .filter(|l| at > l.1 && at < l.2)
                .count() as f32
                * 14.0;
        }
        (!worse(hits, cost)).then_some((hits, cost))
    }

    fn route(&mut self, a: &PortSpot, b: &PortSpot, rects: &[Rect]) -> Vec<Pt> {
        let (sa, sb) = (
            if a.left { -1.0 } else { 1.0 },
            if b.left { -1.0 } else { 1.0 },
        );
        let (p, q) = (a.at, b.at);
        let mut best: Option<((usize, f32), Vec<Pt>)> = None;
        let offer = |laid: &Laid, best: &mut Option<((usize, f32), Vec<Pt>)>, pts: Vec<Pt>| {
            let pts = straighten(pts);
            if let Some(c) = laid.cost(&pts, a.end, rects, best.as_ref().map(|b| b.0)) {
                *best = Some((c, pts));
            }
        };
        // One upright piece.
        let one = |x: f32| vec![p, pt(x, p.y), pt(x, q.y), q];
        if sa != sb {
            let (lo, hi) = if sa > 0.0 {
                (p.x + 10.0, q.x - 10.0)
            } else {
                (q.x + 10.0, p.x - 10.0)
            };
            if lo <= hi {
                let step = (((hi - lo) / 48.0 / GRID).ceil() * GRID).max(GRID);
                let mut x = lo;
                while x <= hi {
                    offer(self, &mut best, one(x));
                    x += step;
                }
            }
        } else {
            let edge = if sa > 0.0 { p.x.max(q.x) } else { p.x.min(q.x) };
            for k in 1..=10 {
                offer(self, &mut best, one(edge + sa * GRID * k as f32));
            }
        }
        // Around something: two upright pieces.
        if best.as_ref().is_none_or(|(c, _)| c.0 > 0) {
            let mut levels: Vec<f32> = rects
                .iter()
                .flat_map(|r| {
                    [
                        r.y - 10.0,
                        r.y - 20.0,
                        r.y - 30.0,
                        r.bottom() + 10.0,
                        r.bottom() + 20.0,
                        r.bottom() + 30.0,
                    ]
                })
                .chain([(p.y + q.y) / 2.0])
                .collect();
            let far = |y: f32| (y - p.y).abs() + (y - q.y).abs();
            levels.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
            levels.dedup();
            let way = |y: f32, k: i32, m: i32| {
                let (x0, x1) = (p.x + sa * GRID * k as f32, q.x + sb * GRID * m as f32);
                vec![p, pt(x0, p.y), pt(x0, y), pt(x1, y), pt(x1, q.y), q]
            };
            // First the height, then how far out it goes up and down.
            let mut height = None;
            for y in levels.into_iter().take(48) {
                for k in [1, 3] {
                    let before = best.as_ref().map(|b| b.0);
                    offer(self, &mut best, way(y, k, k));
                    if best.as_ref().map(|b| b.0) != before {
                        height = Some(y);
                    }
                }
            }
            if let Some(y) = height {
                for k in 1..=4 {
                    for m in 1..=4 {
                        offer(self, &mut best, way(y, k, m));
                    }
                }
            }
        }
        let pts = best.map(|b| b.1).unwrap_or_else(|| vec![p, q]);
        for s in pts.windows(2) {
            if s[0].x == s[1].x {
                insert(
                    &mut self.upright,
                    (s[0].x, s[0].y.min(s[1].y), s[0].y.max(s[1].y), a.end),
                );
            } else {
                insert(
                    &mut self.level,
                    (s[0].y, s[0].x.min(s[1].x), s[0].x.max(s[1].x), a.end),
                );
            }
        }
        pts
    }
}

/// Without points in the middle of a straight line.
fn straighten(pts: Vec<Pt>) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::new();
    for q in pts {
        if out.last() == Some(&q) {
            continue;
        }
        if let [.., a, b] = out[..] {
            if (a.x == b.x && b.x == q.x) || (a.y == b.y && b.y == q.y) {
                out.pop();
            }
        }
        out.push(q);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn cables_go_round_the_boxes() {
        for p in [demo::stream(), demo::concert()] {
            for s in &p.sheets {
                let v = View::new(&p, s.id);
                for w in &v.wires {
                    assert!(w.points.len() >= 2);
                    for seg in w.points.windows(2) {
                        assert!(seg[0].x == seg[1].x || seg[0].y == seg[1].y, "right angles");
                        let (x0, x1) = (seg[0].x.min(seg[1].x), seg[0].x.max(seg[1].x));
                        let (y0, y1) = (seg[0].y.min(seg[1].y), seg[0].y.max(seg[1].y));
                        for b in &v.boxes {
                            let r = b.rect;
                            let through = x0 < r.right() && x1 > r.x && y0 < r.bottom() && y1 > r.y;
                            assert!(!through, "a cable runs through {}", b.name);
                        }
                    }
                }
                for (i, a) in v.boxes.iter().enumerate() {
                    for b in &v.boxes[i + 1..] {
                        assert!(!a.rect.touches(&b.rect), "{} on {}", a.name, b.name);
                    }
                }
            }
        }
    }

    #[test]
    fn hidden_signals_and_other_sheets() {
        let mut p = demo::concert();
        let light = p.sheets[1].id;
        let v = View::new(&p, light);
        assert!(
            v.wires.iter().any(|w| w.away.is_some()),
            "the power comes from another sheet"
        );
        p.sheets[1].hidden = vec![Signal::Power];
        let v = View::new(&p, light);
        assert!(v.wires.iter().all(|w| w.signal != Signal::Power));
    }

    #[test]
    fn a_big_plan_is_laid_out_quickly() {
        let mut p = Project::default();
        let d = crate::library::device(
            "D",
            "",
            Default::default(),
            Default::default(),
            "<In 1-8:sdi; >Out 1-8:sdi",
        );
        let ids: Vec<Id> = (0..120)
            .map(|i| {
                p.insert_device(&d, 1, (i % 12) as f32 * 260.0, (i / 12) as f32 * 260.0)
                    .0
            })
            .collect();
        for i in 0..400usize {
            let (a, b) = (ids[(i + i / 120) % 120], ids[(i * 7 + 13) % 120]);
            let end = |p: &Project, d: Id, n: usize| End {
                device: d,
                port: p.device(d).unwrap().ports[n].id,
            };
            let (x, y) = (end(&p, a, 8 + i % 8), end(&p, b, (i + i / 120) % 8));
            let _ = p.connect(x, y);
        }
        let t = std::time::Instant::now();
        let v = View::new(&p, 1);
        assert!(v.wires.len() > 300);
        // Generous: tests run without optimisation and next to others.
        eprintln!("laid out in {:?}", t.elapsed());
        assert!(t.elapsed().as_secs_f32() < 8.0, "{:?}", t.elapsed());
    }
}
