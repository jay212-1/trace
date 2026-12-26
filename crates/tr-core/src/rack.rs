//! Racks: what fits where, how a rack looks from the front, and whole racks
//! as templates.

use crate::layout::{cut, pt, Rect, View};
use crate::model::{Area, Cable, Clip, Device, End, Id, Mount, Project, Rack, RACK_COLUMNS};
use crate::scene::{Anchor, Palette, Prim};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Nobody builds higher ones.
pub const MAX_UNITS: u8 = 60;

/// Do two devices with these places and sizes (units, columns) overlap?
fn overlap(a: Mount, sa: (u8, u8), b: Mount, sb: (u8, u8)) -> bool {
    a.rack == b.rack
        && a.unit < b.unit.saturating_add(sb.0)
        && b.unit < a.unit.saturating_add(sa.0)
        && a.left < b.left.saturating_add(sb.1)
        && b.left < a.left.saturating_add(sa.1)
}

fn size(d: &Device) -> (u8, u8) {
    (d.units.max(1), d.columns())
}

impl Project {
    pub fn rack(&self, id: Id) -> Option<&Rack> {
        self.racks.iter().find(|r| r.id == id)
    }
    pub fn rack_mut(&mut self, id: Id) -> Option<&mut Rack> {
        self.racks.iter_mut().find(|r| r.id == id)
    }

    /// The devices in a rack, from the top down.
    pub fn mounted(&self, rack: Id) -> Vec<&Device> {
        let mut v: Vec<(&Device, Mount)> = self
            .devices
            .iter()
            .filter_map(|d| Some((d, d.mount.filter(|m| m.rack == rack)?)))
            .collect();
        v.sort_by_key(|(_, m)| (std::cmp::Reverse(m.unit), m.left));
        v.into_iter().map(|(d, _)| d).collect()
    }

    /// "Rack", "Rack 2", ...
    pub fn free_rack_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 2;
        while self.racks.iter().any(|r| r.name == name) {
            name = format!("{} {n}", base.trim_end());
            n += 1;
        }
        name
    }

    /// A free place on a sheet for a device that nobody pointed out one for.
    pub fn free_place(&self, sheet: Id, d: &Device) -> (f32, f32) {
        let v = View::new(self, sheet);
        let Some(b) = v.bounds() else {
            return (40.0, 80.0);
        };
        let ports = if d.compact { 0 } else { d.ports.len() };
        let (w, h) = (260.0, 80.0 + 20.0 * ports as f32);
        let areas = self.areas.iter().filter(|a| a.sheet == sheet);
        let taken: Vec<Rect> = v
            .boxes
            .iter()
            .map(|b| b.rect)
            .chain(areas.map(crate::layout::area_rect))
            .collect();
        let snap = |v: f32| (v / 20.0).ceil() * 20.0;
        let mut rows: Vec<f32> = taken.iter().map(|r| snap(r.y + r.h + 40.0)).collect();
        rows.sort_by(f32::total_cmp);
        let left = snap(b.x);
        for y in &rows {
            for k in 0..5 {
                let x = left + 340.0 * k as f32;
                let hit = |r: &Rect| {
                    x < r.x + r.w + 20.0 && r.x < x + w && *y < r.y + r.h + 20.0 && r.y < y + h
                };
                if !taken.iter().any(hit) {
                    return (x, *y);
                }
            }
        }
        (left, snap(b.y + b.h + 40.0))
    }

    /// After a device got another size or other ports: it stays in its rack
    /// if there is room anywhere, and it stands on a sheet if it has ports.
    pub fn settle(&mut self, id: Id, sheet: Id) {
        let Some(d) = self.device(id) else { return };
        let s = size(d);
        if let Some(m) = d.mount.filter(|m| !self.fits_at(*m, s, id)) {
            let spot = self.free_spot(m.rack, s, id);
            if let Some(d) = self.device_mut(id) {
                d.mount = spot;
            }
        }
        let Some(d) = self.device(id) else { return };
        if d.places.is_empty() && !(d.is_part() && d.mount.is_some()) {
            let (x, y) = self.free_place(sheet, d);
            if let Some(d) = self.device_mut(id) {
                d.places.push(crate::model::Place { sheet, x, y });
            }
        }
    }

    pub fn add_rack(&mut self, name: &str, units: u8) -> Id {
        let id = self.alloc_id();
        self.racks.push(Rack {
            id,
            name: name.into(),
            units: units.clamp(1, MAX_UNITS),
            notes: String::new(),
        });
        id
    }

    /// Is this place in a rack free for something of this size (units,
    /// columns)? `me` does not stand in its own way.
    pub fn fits_at(&self, at: Mount, size: (u8, u8), me: Id) -> bool {
        let Some(r) = self.rack(at.rack) else {
            return false;
        };
        at.unit >= 1
            && u16::from(at.unit) + u16::from(size.0) <= u16::from(r.units) + 1
            && u16::from(at.left) + u16::from(size.1) <= u16::from(RACK_COLUMNS)
            && !self
                .devices
                .iter()
                .filter(|d| d.id != me)
                .any(|d| d.mount.is_some_and(|m| overlap(at, size, m, self::size(d))))
    }

    /// The highest free place in a rack.
    pub fn free_spot(&self, rack: Id, size: (u8, u8), me: Id) -> Option<Mount> {
        let top = self.rack(rack)?.units;
        (1..=top)
            .rev()
            .flat_map(|unit| (0..RACK_COLUMNS).map(move |left| Mount { rack, unit, left }))
            // Next to each other, not somewhere in between.
            .filter(|m| m.left % size.1.max(1) == 0)
            .find(|m| self.fits_at(*m, size, me))
    }

    /// Put a device into a rack. False when there is no room.
    pub fn mount(&mut self, device: Id, at: Mount) -> bool {
        let Some(d) = self.device(device) else {
            return false;
        };
        if !self.fits_at(at, size(d), device) {
            return false;
        }
        if let Some(d) = self.device_mut(device) {
            d.units = d.units.max(1);
            d.mount = Some(at);
        }
        true
    }

    /// Take devices out of their racks. They stay in the plan; drawers and
    /// panels, which are nowhere else, go.
    pub fn unmount(&mut self, ids: &HashSet<Id>) {
        for d in self.devices.iter_mut().filter(|d| ids.contains(&d.id)) {
            d.mount = None;
        }
        self.devices
            .retain(|d| !ids.contains(&d.id) || !(d.is_part() && d.places.is_empty()));
        self.tidy();
    }

    /// Delete a rack; its devices stay in the plan.
    pub fn remove_rack(&mut self, rack: Id) {
        let ids = self.mounted(rack).iter().map(|d| d.id).collect();
        self.racks.retain(|r| r.id != rack);
        self.unmount(&ids);
    }

    /// The lowest a rack can be with what is in it.
    pub fn least_units(&self, rack: Id) -> u8 {
        self.mounted(rack)
            .iter()
            .filter_map(|d| Some(d.mount?.unit.saturating_add(d.units.max(1)) - 1))
            .max()
            .unwrap_or(1)
    }

    /// Cables with one end in the rack.
    pub fn leaving(&self, rack: Id) -> Vec<&Cable> {
        let ids: HashSet<Id> = self.mounted(rack).iter().map(|d| d.id).collect();
        self.cables
            .iter()
            .filter(|c| ids.contains(&c.from.device) != ids.contains(&c.to.device))
            .collect()
    }

    /// No device in a missing rack, outside of it or on top of another one:
    /// it moves to a free place, or out of the rack.
    pub(crate) fn tidy_racks(&mut self) {
        for r in &mut self.racks {
            r.units = r.units.clamp(1, MAX_UNITS);
        }
        let mut kept: Vec<(Mount, (u8, u8))> = Vec::new();
        let mut later = Vec::new();
        for i in 0..self.devices.len() {
            let Some(m) = self.devices[i].mount else {
                continue;
            };
            let s = size(&self.devices[i]);
            let inside = self.rack(m.rack).is_some_and(|r| {
                m.unit >= 1
                    && u16::from(m.unit) + u16::from(s.0) <= u16::from(r.units) + 1
                    && u16::from(m.left) + u16::from(s.1) <= u16::from(RACK_COLUMNS)
            });
            if inside && !kept.iter().any(|(k, ks)| overlap(m, s, *k, *ks)) {
                kept.push((m, s));
            } else {
                self.devices[i].mount = None;
                later.push((i, m.rack, s));
            }
        }
        for (i, rack, s) in later {
            self.devices[i].mount = self.free_spot(rack, s, self.devices[i].id);
        }
    }
}

// ----------------------------------------------------------------------
// The front view

/// Height of a rack unit and width between the rails.
pub const UNIT: f32 = 36.0;
pub const WIDE: f32 = 390.0;
const RAIL: f32 = 26.0;
const HEAD: f32 = 30.0;
/// The whole drawing is this wide.
pub const OUTER: f32 = WIDE + 2.0 * RAIL;

/// The size of the drawing of a rack.
pub fn outline(r: &Rack) -> (f32, f32) {
    (OUTER, HEAD + f32::from(r.units) * UNIT + 12.0)
}

/// Where something of this size sits in the drawing.
pub fn slot(r: &Rack, at: Mount, size: (u8, u8)) -> Rect {
    let col = WIDE / f32::from(RACK_COLUMNS);
    let top = f32::from(r.units) - f32::from(at.unit) - f32::from(size.0) + 1.0;
    Rect {
        x: RAIL + f32::from(at.left) * col,
        y: HEAD + top * UNIT,
        w: f32::from(size.1) * col,
        h: f32::from(size.0) * UNIT,
    }
}

/// The slot of a device in its rack.
pub fn slot_of(r: &Rack, d: &Device) -> Option<Rect> {
    let m = d.mount.filter(|m| m.rack == r.id)?;
    Some(slot(r, m, size(d)))
}

/// The place under a point of the drawing for something of this size, held at
/// its upper left corner.
pub fn place_at(r: &Rack, x: f32, y: f32, size: (u8, u8)) -> Option<Mount> {
    let (w, h) = outline(r);
    if !(0.0..=w).contains(&x) || !(0.0..=h).contains(&y) {
        return None;
    }
    let col = WIDE / f32::from(RACK_COLUMNS);
    // Halves on halves, thirds on thirds.
    let step = f32::from(size.1.max(1));
    let left = (((x - RAIL) / col / step).round() * step)
        .clamp(0.0, f32::from(RACK_COLUMNS.saturating_sub(size.1)));
    let room = f32::from(r.units) - f32::from(size.0);
    let top = ((y - HEAD) / UNIT).round().clamp(0.0, room.max(0.0));
    let unit = room - top + 1.0;
    (unit >= 1.0).then_some(Mount {
        rack: r.id,
        unit: unit as u8,
        left: left as u8,
    })
}

/// A rack from the front, its upper left corner at 0, 0.
pub fn draw(p: &Project, r: &Rack, c: &Palette) -> Vec<Prim> {
    let (w, _) = outline(r);
    let mut out = Vec::new();
    let text = |x: f32, y: f32, size: f32, color, anchor, strong, text: String| Prim::Text {
        at: pt(x, y),
        size,
        color,
        anchor,
        strong,
        text,
    };
    let units = format!("{} U", r.units);
    out.push(text(
        2.0,
        12.0,
        14.0,
        c.text,
        Anchor::Left,
        true,
        cut(&r.name, 14.7, w - 60.0),
    ));
    out.push(text(
        w - 2.0,
        12.0,
        12.0,
        c.muted,
        Anchor::Right,
        false,
        units,
    ));
    let body = f32::from(r.units) * UNIT;
    out.push(Prim::Box {
        rect: Rect {
            x: 0.0,
            y: HEAD - 6.0,
            w,
            h: body + 12.0,
        },
        round: 4.0,
        fill: Some(c.head),
        line: Some((1.0, c.line)),
    });
    out.push(Prim::Box {
        rect: Rect {
            x: RAIL,
            y: HEAD,
            w: WIDE,
            h: body,
        },
        round: 0.0,
        fill: Some(c.paper),
        line: None,
    });
    for u in 1..=r.units {
        let y = HEAD + f32::from(r.units - u) * UNIT;
        for x in [RAIL / 2.0, w - RAIL / 2.0] {
            let n = u.to_string();
            out.push(text(
                x,
                y + UNIT / 2.0,
                12.0,
                c.muted,
                Anchor::Middle,
                false,
                n,
            ));
        }
        if u < r.units {
            out.push(Prim::Line {
                points: vec![pt(RAIL, y), pt(RAIL + WIDE, y)],
                width: 0.6,
                color: c.head,
                dashed: false,
            });
        }
    }
    for d in p.mounted(r.id) {
        let Some(s) = slot_of(r, d) else { continue };
        let s = s.grow(-1.0);
        out.push(Prim::Box {
            rect: s,
            round: 2.0,
            fill: Some(c.body),
            line: Some((1.0, c.line)),
        });
        let mut x = s.x + 8.0;
        if !d.ports.is_empty() {
            let k = d.main_signal();
            out.push(Prim::Box {
                rect: Rect {
                    x: s.x + 5.0,
                    y: s.y + 5.0,
                    w: 3.0,
                    h: s.h - 10.0,
                },
                round: 0.0,
                fill: Some(if c.print { k.ink() } else { k.color() }),
                line: None,
            });
            x += 6.0;
        }
        let room = s.right() - 6.0 - x;
        let model = if d.model.trim() == d.name.trim() {
            ""
        } else {
            d.model.trim()
        };
        let color = if d.is_part() { c.muted } else { c.text };
        // The model below the name where there is room for two lines.
        let two = !model.is_empty();
        let y = s.y + s.h / 2.0 - if two { 7.0 } else { 0.0 };
        out.push(text(
            x,
            y,
            13.0,
            color,
            Anchor::Left,
            !d.is_part(),
            cut(&d.name, 13.7, room),
        ));
        if two {
            let model = cut(model, 12.0, room);
            out.push(text(x, y + 14.5, 12.0, c.muted, Anchor::Left, false, model));
        }
    }
    out
}

// ----------------------------------------------------------------------
// Whole racks as templates

/// A rack with its devices and the cables between them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Kit {
    pub rack: Rack,
    pub clip: Clip,
}

impl Project {
    pub fn kit(&self, rack: Id) -> Option<Kit> {
        let r = self.rack(rack)?.clone();
        let mut devices: Vec<Device> = self.mounted(rack).into_iter().cloned().collect();
        let ids: HashSet<Id> = devices.iter().map(|d| d.id).collect();
        // As they stand in the plan, if they are all on one sheet.
        let first = devices
            .iter()
            .find_map(|d| d.places.first())
            .map(|q| q.sheet);
        let together = first.is_some_and(|s| {
            let placed = |d: &&Device| !d.places.is_empty();
            devices.iter().filter(placed).all(|d| d.place(s).is_some())
        });
        let mut at = pt(0.0, 0.0);
        for d in devices.iter_mut().filter(|d| !d.places.is_empty()) {
            let own = first.and_then(|s| d.place(s)).filter(|_| together);
            let mut q = own.unwrap_or_default();
            if own.is_none() {
                (q.x, q.y) = (at.x, at.y);
                at.y += 80.0 + 20.0 * d.ports.len() as f32;
                if at.y > 800.0 {
                    at = pt(at.x + 340.0, 0.0);
                }
            }
            d.places = vec![q];
        }
        let places = || devices.iter().filter_map(|d| d.places.first());
        let x = places().map(|q| q.x).fold(f32::INFINITY, f32::min);
        let y = places().map(|q| q.y).fold(f32::INFINITY, f32::min);
        for q in devices.iter_mut().filter_map(|d| d.places.first_mut()) {
            (q.x, q.y) = (q.x - x, q.y - y);
        }
        let inside = |c: &&Cable| ids.contains(&c.from.device) && ids.contains(&c.to.device);
        let cables = self.cables.iter().filter(inside).cloned().collect();
        Some(Kit {
            rack: r,
            clip: Clip { devices, cables },
        })
    }

    /// Put a whole rack into the plan: its devices with their cables on the
    /// sheet, with an area around them, and the rack itself. Returns the rack
    /// and its devices.
    pub fn insert_kit(&mut self, k: &Kit, sheet: Id, x: f32, y: f32) -> (Id, HashSet<Id>) {
        let name = self.free_rack_name(&k.rack.name);
        let rack = self.add_rack(&name, k.rack.units);
        if let Some(r) = self.rack_mut(rack) {
            r.notes = k.rack.notes.clone();
        }
        let mut ports: HashMap<End, End> = HashMap::new();
        let mut made = HashSet::new();
        for d in &k.clip.devices {
            let at = d.places.first().copied();
            let q = at.unwrap_or_default();
            let (id, map) = self.insert_device(d, sheet, x + q.x, y + q.y);
            made.insert(id);
            for (old, new) in map {
                let e = |device, port| End { device, port };
                ports.insert(e(d.id, old), e(id, new));
            }
            if let Some(new) = self.device_mut(id) {
                new.mount = d.mount.map(|m| Mount { rack, ..m });
                if at.is_none() && new.is_part() {
                    new.places.clear();
                }
            }
        }
        for c in &k.clip.cables {
            if let (Some(&from), Some(&to)) = (ports.get(&c.from), ports.get(&c.to)) {
                let id = self.alloc_id();
                self.cables.push(Cable {
                    id,
                    from,
                    to,
                    name: String::new(),
                    ..c.clone()
                });
            }
        }
        let v = View::new(self, sheet);
        let around = v
            .boxes
            .iter()
            .filter(|b| made.contains(&b.id))
            .map(|b| b.rect)
            .reduce(|a, b| a.union(&b));
        if let Some(r) = around {
            let id = self.alloc_id();
            self.areas.push(Area {
                id,
                sheet,
                name,
                x: r.x - 20.0,
                y: r.y - 40.0,
                w: r.w + 40.0,
                h: r.h + 60.0,
            });
        }
        self.tidy();
        (rack, made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::templates;

    fn add(p: &mut Project, title: &str) -> Id {
        let t = templates().iter().find(|t| t.title() == title).unwrap();
        let d = t.device();
        let (id, _) = p.insert_device(&d, 1, 0.0, 0.0);
        if d.is_part() {
            p.device_mut(id).unwrap().places.clear();
        }
        id
    }

    fn put(p: &mut Project, rack: Id, title: &str) -> Id {
        let id = add(p, title);
        let s = size(p.device(id).unwrap());
        let at = p.free_spot(rack, s, id).unwrap();
        assert!(p.mount(id, at));
        id
    }

    #[test]
    fn filling_from_the_top_side_by_side() {
        let mut p = Project::default();
        let r = p.add_rack("FOH", 6);
        let desk = put(&mut p, r, "Behringer X32 Rack");
        let a = put(&mut p, r, "RME Fireface UCX II");
        let b = put(&mut p, r, "MOTU UltraLite-mk5");
        let at = |p: &Project, id| {
            let m = p.device(id).unwrap().mount.unwrap();
            (m.unit, m.left)
        };
        assert_eq!(
            (at(&p, desk), at(&p, a), at(&p, b)),
            ((4, 0), (3, 0), (3, 3))
        );
        assert_eq!(p.least_units(r), 6);
        let d = add(&mut p, "Behringer X32 Rack");
        assert!(p.free_spot(r, (3, 6), d).is_none(), "only 2 units left");
        assert!(!p.mount(
            d,
            Mount {
                rack: r,
                unit: 1,
                left: 0
            }
        ));
        // Moving onto its own old place is fine.
        assert!(p.mount(
            desk,
            Mount {
                rack: r,
                unit: 4,
                left: 0
            }
        ));
        assert_eq!(p.mounted(r).len(), 3);
    }

    #[test]
    fn a_grown_device_finds_another_place_or_leaves() {
        let mut p = Project::default();
        let r = p.add_rack("R", 4);
        let a = put(&mut p, r, "Network switch");
        let b = put(&mut p, r, "Network switch");
        p.device_mut(b).unwrap().units = 2;
        p.tidy();
        let m = |p: &Project, id| p.device(id).unwrap().mount;
        assert_eq!(m(&p, b).unwrap().unit, 2, "right below the other one");
        p.device_mut(b).unwrap().units = 4;
        p.tidy();
        assert!(m(&p, b).is_none() && m(&p, a).is_some());
        p.racks.clear();
        p.tidy();
        assert!(m(&p, a).is_none());
    }

    #[test]
    fn places_under_the_pointer() {
        let r = Rack {
            id: 9,
            units: 10,
            ..Rack::default()
        };
        for unit in 1..=9 {
            for (left, w) in [(0, 6), (3, 3), (4, 2)] {
                let m = Mount {
                    rack: 9,
                    unit,
                    left,
                };
                let s = slot(&r, m, (2, w));
                assert_eq!(place_at(&r, s.x + 9.0, s.y + 9.0, (2, w)), Some(m));
            }
        }
        assert_eq!(place_at(&r, -5.0, 50.0, (1, 6)), None);
        assert_eq!(place_at(&r, 50.0, 50.0, (11, 6)), None);
    }

    #[test]
    fn a_whole_rack_again() {
        let mut p = Project::default();
        let r = p.add_rack("Stream rack", 8);
        let a = put(&mut p, r, "Stream encoder");
        let b = put(&mut p, r, "Network switch");
        p.device_mut(b).unwrap().places[0].x = 400.0;
        put(&mut p, r, "Drawer 2 U");
        let from = End {
            device: a,
            port: p
                .device(a)
                .unwrap()
                .ports
                .iter()
                .find(|q| q.name == "Network")
                .unwrap()
                .id,
        };
        let to = p.free_port_for(from, b).unwrap();
        p.connect(from, to).unwrap();
        // The file keeps it all, the drawer too.
        let text = crate::project::to_string(&p).unwrap();
        assert_eq!(crate::project::parse(&text).unwrap(), p);

        let kit = p.kit(r).unwrap();
        let kit: Kit = serde_json::from_str(&serde_json::to_string(&kit).unwrap()).unwrap();
        let (new, made) = p.insert_kit(&kit, 1, 1000.0, 0.0);
        assert_eq!(p.rack(new).unwrap().name, "Stream rack 2");
        assert_eq!(
            (made.len(), p.mounted(new).len(), p.cables.len()),
            (3, 3, 2)
        );
        assert!(made.contains(&p.cables[1].from.device));
        assert_eq!(p.areas.len(), 1);
        assert!(p.leaving(new).is_empty());
        // Without the rack the drawer goes, the devices stay.
        p.remove_rack(new);
        assert_eq!((p.devices.len(), p.cables.len()), (5, 2));
        // A sheet can go without taking drawers along.
        let s = p.add_sheet("B");
        p.remove_sheet(s);
        assert_eq!(p.devices.len(), 5);
    }

    #[test]
    fn files_from_before_racks_open() {
        let mut p = Project::default();
        add(&mut p, "Network switch");
        let mut v: serde_json::Value =
            serde_json::from_str(&crate::project::to_string(&p).unwrap()).unwrap();
        v["schema_version"] = 1.into();
        v.as_object_mut().unwrap().remove("racks");
        for k in ["units", "width", "mount"] {
            v["devices"][0].as_object_mut().unwrap().remove(k);
        }
        let old = crate::project::parse(&v.to_string()).unwrap();
        assert_eq!(old.schema_version, crate::model::SCHEMA_VERSION);
        assert_eq!((old.devices[0].units, old.racks.len()), (0, 0));
        assert_eq!(old.devices[0].ports, p.devices[0].ports);
    }
}
