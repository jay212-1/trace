//! The project: sheets, devices with ports, cables and areas. Everything
//! refers to everything else by id.

use crate::plug::{Fit, Plug, Signal};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type Id = u64;
/// 2: racks.
pub const SCHEMA_VERSION: u32 = 2;
/// A 19" rack is this many columns wide: halves and thirds both fit.
pub const RACK_COLUMNS: u8 = 6;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Project {
    pub schema_version: u32,
    pub next_id: Id,
    pub meta: Meta,
    pub sheets: Vec<Sheet>,
    pub areas: Vec<Area>,
    pub devices: Vec<Device>,
    pub cables: Vec<Cable>,
    pub racks: Vec<Rack>,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            schema_version: SCHEMA_VERSION,
            next_id: 2,
            meta: Meta::default(),
            sheets: vec![Sheet::new(1, "Plan")],
            areas: Vec::new(),
            devices: Vec::new(),
            cables: Vec::new(),
            racks: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Meta {
    pub title: String,
    pub venue: String,
    pub date: String,
    pub author: String,
    pub notes: String,
}

/// A page of the plan. Devices can be on several.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Sheet {
    pub id: Id,
    pub name: String,
    /// Signals not shown on this sheet.
    pub hidden: Vec<crate::plug::Signal>,
}

impl Sheet {
    pub fn new(id: Id, name: &str) -> Sheet {
        Sheet {
            id,
            name: name.into(),
            hidden: Vec::new(),
        }
    }
}

/// A frame around devices: stage, FOH, OB van.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Area {
    pub id: Id,
    pub sheet: Id,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// A 19" rack put together from devices of the plan.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Rack {
    pub id: Id,
    pub name: String,
    /// Height in units.
    pub units: u8,
    pub notes: String,
}

/// Where in a rack a device sits.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mount {
    pub rack: Id,
    /// Its lowest unit; 1 is at the bottom.
    pub unit: u8,
    /// Its first column from the left, 0 to 5.
    pub left: u8,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Dir {
    #[default]
    In,
    Out,
    /// Both ways over one cable (network, AES50).
    Both,
}

impl Dir {
    pub fn takes(self) -> bool {
        self != Dir::Out
    }
    pub fn gives(self) -> bool {
        self != Dir::In
    }
    pub fn label(self) -> &'static str {
        match self {
            Dir::In => "Input",
            Dir::Out => "Output",
            Dir::Both => "Both ways",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Port {
    pub id: Id,
    pub name: String,
    pub dir: Dir,
    pub plug: Plug,
    /// Ports for both ways: drawn on the left side.
    #[serde(default)]
    pub left: bool,
}

impl Port {
    pub fn on_left(&self) -> bool {
        match self.dir {
            Dir::In => true,
            Dir::Out => false,
            Dir::Both => self.left,
        }
    }
}

/// How signals pass through a device.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub enum Routing {
    /// Every input can reach every output (mixers, matrices, splitters).
    #[default]
    All,
    /// First input to first output, second to second (converters).
    Paired,
    /// Its own inputs to the line, the line to its own outputs (stageboxes,
    /// network adapters).
    Line,
    /// From every port to every other one (network switches).
    Switch,
    /// Nothing passes through.
    None,
    /// Exactly these (input, output).
    Custom(Vec<(Id, Id)>),
}

impl Routing {
    pub fn label(&self) -> &'static str {
        match self {
            Routing::All => "Every input to every output",
            Routing::Paired => "Input 1 to output 1, 2 to 2",
            Routing::Line => "Own sockets to and from the line",
            Routing::Switch => "Network switch",
            Routing::None => "Nothing passes through",
            Routing::Custom(_) => "Own list",
        }
    }
}

/// What a device is for the signal.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    Source,
    #[default]
    Through,
    Destination,
    /// Source and destination (intercom, computers).
    Both,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Source, Role::Through, Role::Destination, Role::Both];
    pub fn label(self) -> &'static str {
        match self {
            Role::Source => "Source",
            Role::Through => "On the way",
            Role::Destination => "Destination",
            Role::Both => "Source and destination",
        }
    }
    pub fn is_source(self) -> bool {
        matches!(self, Role::Source | Role::Both)
    }
    pub fn is_destination(self) -> bool {
        matches!(self, Role::Destination | Role::Both)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Place {
    pub sheet: Id,
    pub x: f32,
    pub y: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Device {
    pub id: Id,
    pub name: String,
    pub model: String,
    pub role: Role,
    pub ports: Vec<Port>,
    pub routing: Routing,
    pub notes: String,
    /// Draw only the ports in use.
    pub compact: bool,
    /// Where it stands, at most once per sheet.
    pub places: Vec<Place>,
    /// Height in rack units; 0 = not made for a rack.
    pub units: u8,
    /// Width in sixths of a rack; 0 = all of it.
    pub width: u8,
    pub mount: Option<Mount>,
}

impl Device {
    /// Columns it takes in a rack.
    pub fn columns(&self) -> u8 {
        match self.width {
            0 => RACK_COLUMNS,
            w => w.min(RACK_COLUMNS),
        }
    }
    /// Something that only sits in a rack: drawers, blank panels.
    pub fn is_part(&self) -> bool {
        self.ports.is_empty() && self.units > 0
    }
    /// What it is about: its outputs first, power last.
    pub fn main_signal(&self) -> Signal {
        let of = |out: bool| {
            self.ports
                .iter()
                .filter(|q| q.dir.gives() == out)
                .map(|q| q.plug.signal())
                .find(|s| *s != Signal::Power && *s != Signal::Sync)
        };
        of(true)
            .or(of(false))
            .or(self.ports.first().map(|q| q.plug.signal()))
            .unwrap_or(Signal::Control)
    }
    pub fn port(&self, id: Id) -> Option<&Port> {
        self.ports.iter().find(|p| p.id == id)
    }
    pub fn place(&self, sheet: Id) -> Option<Place> {
        self.places.iter().copied().find(|p| p.sheet == sheet)
    }
    pub fn place_mut(&mut self, sheet: Id) -> Option<&mut Place> {
        self.places.iter_mut().find(|p| p.sheet == sheet)
    }
    /// Which input reaches which output inside the device.
    pub fn internals(&self) -> Vec<(Id, Id)> {
        let ins = || self.ports.iter().filter(|p| p.dir.takes());
        let outs = || self.ports.iter().filter(|p| p.dir.gives());
        let mut v = Vec::new();
        match &self.routing {
            Routing::None => {}
            Routing::Custom(list) => {
                for &(a, b) in list {
                    if let (Some(x), Some(y)) = (self.port(a), self.port(b)) {
                        if x.dir.takes() && y.dir.gives() {
                            v.push((a, b));
                        }
                    }
                }
            }
            Routing::Paired => {
                // Pair by pair, power and sync apart.
                let ok = |p: &&Port| p.dir != Dir::Both && !aside(p.plug);
                for (a, b) in ins().filter(ok).zip(outs().filter(ok)) {
                    v.push((a.id, b.id));
                }
                // Patch panels: left and right side of the same line.
                let side = |left: bool| {
                    self.ports
                        .iter()
                        .filter(move |p| p.dir == Dir::Both && p.left == left && !aside(p.plug))
                };
                for (a, b) in side(true).zip(side(false)) {
                    v.push((a.id, b.id));
                    v.push((b.id, a.id));
                }
            }
            Routing::All | Routing::Line | Routing::Switch => {
                for a in ins() {
                    for b in outs() {
                        let line = a.dir == Dir::Both || b.dir == Dir::Both;
                        let same = a.id == b.id;
                        let ok = match self.routing {
                            Routing::Line => line && !same,
                            Routing::Switch => !same,
                            _ => true,
                        };
                        if ok && a.plug.passes(b.plug) {
                            v.push((a.id, b.id));
                        }
                    }
                }
            }
        }
        // Power feeds power in every device, whatever its signals do.
        if !matches!(self.routing, Routing::All | Routing::Custom(_)) {
            for a in ins().filter(|p| aside(p.plug)) {
                for b in outs().filter(|p| p.plug.signal() == a.plug.signal()) {
                    if !v.contains(&(a.id, b.id)) {
                        v.push((a.id, b.id));
                    }
                }
            }
        }
        v
    }
}

fn aside(p: Plug) -> bool {
    matches!(
        p.signal(),
        crate::plug::Signal::Power | crate::plug::Signal::Sync
    )
}

/// One end of a cable.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct End {
    pub device: Id,
    pub port: Id,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Cable {
    pub id: Id,
    /// The label on the cable ("V-012").
    pub name: String,
    pub from: End,
    pub to: End,
    /// Metres; 0 = not known.
    pub length: f32,
    pub notes: String,
}

impl Project {
    pub fn alloc_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    pub fn device(&self, id: Id) -> Option<&Device> {
        self.devices.iter().find(|d| d.id == id)
    }
    pub fn device_mut(&mut self, id: Id) -> Option<&mut Device> {
        self.devices.iter_mut().find(|d| d.id == id)
    }
    pub fn cable(&self, id: Id) -> Option<&Cable> {
        self.cables.iter().find(|c| c.id == id)
    }
    pub fn cable_mut(&mut self, id: Id) -> Option<&mut Cable> {
        self.cables.iter_mut().find(|c| c.id == id)
    }
    pub fn area_mut(&mut self, id: Id) -> Option<&mut Area> {
        self.areas.iter_mut().find(|a| a.id == id)
    }
    pub fn sheet(&self, id: Id) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.id == id)
    }
    pub fn port(&self, e: End) -> Option<&Port> {
        self.device(e.device)?.port(e.port)
    }

    /// "Camera 1 · SDI Out"
    pub fn end_label(&self, e: End) -> String {
        match (self.device(e.device), self.port(e)) {
            (Some(d), Some(p)) => format!("{} · {}", d.name, p.name),
            (Some(d), None) => d.name.clone(),
            _ => "?".into(),
        }
    }

    /// Every port with a cable in it.
    pub fn used_ports(&self) -> HashSet<End> {
        self.cables.iter().flat_map(|c| [c.from, c.to]).collect()
    }

    /// A name nobody has yet: "Camera", "Camera 2", "Camera 3".
    pub fn free_name(&self, base: &str) -> String {
        let taken = |n: &str| self.devices.iter().any(|d| d.name == n);
        if !taken(base) {
            return base.into();
        }
        let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
        let stem = stem.trim_end();
        (2..)
            .map(|n| format!("{stem} {n}"))
            .find(|n| !taken(n))
            .unwrap_or_else(|| base.into())
    }

    /// Put a copy of `d` on a sheet, with new ids. Returns its id and the new
    /// ids of its ports.
    pub fn insert_device(
        &mut self,
        d: &Device,
        sheet: Id,
        x: f32,
        y: f32,
    ) -> (Id, HashMap<Id, Id>) {
        let mut d = d.clone();
        d.id = self.alloc_id();
        d.name = self.free_name(&d.name);
        d.places = vec![Place { sheet, x, y }];
        d.mount = None;
        let mut map = HashMap::new();
        for p in &mut d.ports {
            let new = self.alloc_id();
            map.insert(p.id, new);
            p.id = new;
        }
        if let Routing::Custom(list) = &mut d.routing {
            for (a, b) in list {
                *a = map.get(a).copied().unwrap_or(0);
                *b = map.get(b).copied().unwrap_or(0);
            }
        }
        let id = d.id;
        self.devices.push(d);
        (id, map)
    }

    /// Lay a cable between two ports, whichever way round they were given.
    pub fn connect(&mut self, a: End, b: End) -> Result<Id, String> {
        let (Some(pa), Some(pb)) = (self.port(a), self.port(b)) else {
            return Err("This port is not there any more".into());
        };
        if a == b {
            return Err("A cable needs two ports".into());
        }
        let (from, to) =
            if pa.dir.gives() && pb.dir.takes() && !(pa.dir == Dir::Both && pb.dir == Dir::Out) {
                (a, b)
            } else if pb.dir.gives() && pa.dir.takes() {
                (b, a)
            } else {
                return Err(format!(
                    "Both are {}: connect an output with an input",
                    if pa.dir == Dir::In {
                        "inputs"
                    } else {
                        "outputs"
                    }
                ));
            };
        if self
            .cables
            .iter()
            .any(|c| (c.from == from && c.to == to) || (c.from == to && c.to == from))
        {
            return Err("There is a cable already".into());
        }
        let id = self.alloc_id();
        self.cables.push(Cable {
            id,
            from,
            to,
            ..Cable::default()
        });
        Ok(id)
    }

    /// The best free port of `device` for a cable from `from`.
    pub fn free_port_for(&self, from: End, device: Id) -> Option<End> {
        let start = self.port(from)?;
        let used = self.used_ports();
        let d = self.device(device)?;
        let (mut same, mut adapter) = (None, None);
        for p in &d.ports {
            let e = End { device, port: p.id };
            let fits = if start.dir.gives() && p.dir.takes() {
                start.plug.fits(p.plug)
            } else if p.dir.gives() && start.dir.takes() {
                p.plug.fits(start.plug)
            } else {
                continue;
            };
            if used.contains(&e) || e == from {
                continue;
            }
            match fits {
                Fit::Same if p.plug == start.plug => return Some(e),
                // USB is USB, but the socket meant for it comes first.
                Fit::Same => {
                    same.get_or_insert(e);
                }
                Fit::Adapter => {
                    adapter.get_or_insert(e);
                }
                Fit::Wrong(_) => {}
            }
        }
        same.or(adapter)
    }

    /// Delete devices, cables and areas by id, and what hangs on them.
    pub fn remove(&mut self, ids: &HashSet<Id>) {
        self.devices.retain(|d| !ids.contains(&d.id));
        self.areas.retain(|a| !ids.contains(&a.id));
        self.cables.retain(|c| !ids.contains(&c.id));
        self.tidy();
    }

    /// Take devices off one sheet; those on no other sheet are deleted.
    pub fn remove_from_sheet(&mut self, sheet: Id, ids: &HashSet<Id>) {
        for d in self.devices.iter_mut().filter(|d| ids.contains(&d.id)) {
            d.places.retain(|p| p.sheet != sheet);
        }
        self.devices
            .retain(|d| !ids.contains(&d.id) || !d.places.is_empty());
        self.tidy();
    }

    pub fn add_sheet(&mut self, name: &str) -> Id {
        let id = self.alloc_id();
        self.sheets.push(Sheet::new(id, name));
        id
    }

    /// Delete a sheet (not the last one) with what is only on it.
    pub fn remove_sheet(&mut self, sheet: Id) {
        if self.sheets.len() < 2 {
            return;
        }
        // Drawers and panels in racks are on no sheet at all.
        let on = |d: &&Device| d.place(sheet).is_some();
        let all: HashSet<Id> = self.devices.iter().filter(on).map(|d| d.id).collect();
        self.sheets.retain(|s| s.id != sheet);
        self.areas.retain(|a| a.sheet != sheet);
        self.remove_from_sheet(sheet, &all);
    }

    /// Drop what refers to something that is gone.
    pub fn tidy(&mut self) {
        let ports: HashSet<End> = self
            .devices
            .iter()
            .flat_map(|d| {
                d.ports.iter().map(|p| End {
                    device: d.id,
                    port: p.id,
                })
            })
            .collect();
        self.cables
            .retain(|c| ports.contains(&c.from) && ports.contains(&c.to));
        for d in &mut self.devices {
            let own: HashSet<Id> = d.ports.iter().map(|p| p.id).collect();
            if let Routing::Custom(list) = &mut d.routing {
                list.retain(|(a, b)| own.contains(a) && own.contains(b));
            }
        }
        self.tidy_racks();
    }

    /// Copy devices with the cables between them. Returns the new ids.
    pub fn duplicate(&mut self, clip: &Clip, sheet: Id, dx: f32, dy: f32) -> HashSet<Id> {
        let mut ports: HashMap<End, End> = HashMap::new();
        let mut made = HashSet::new();
        for d in &clip.devices {
            let at = d.places.first().copied().unwrap_or_default();
            let (id, map) = self.insert_device(d, sheet, at.x + dx, at.y + dy);
            made.insert(id);
            for (old, new) in map {
                ports.insert(
                    End {
                        device: d.id,
                        port: old,
                    },
                    End {
                        device: id,
                        port: new,
                    },
                );
            }
        }
        for c in &clip.cables {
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
        made
    }

    /// What copying these devices puts on the clipboard.
    pub fn clip(&self, sheet: Id, ids: &HashSet<Id>) -> Clip {
        let devices: Vec<Device> = self
            .devices
            .iter()
            .filter(|d| ids.contains(&d.id))
            .filter_map(|d| {
                let at = d.place(sheet)?;
                let mut d = d.clone();
                d.places = vec![at];
                Some(d)
            })
            .collect();
        let cables = self
            .cables
            .iter()
            .filter(|c| ids.contains(&c.from.device) && ids.contains(&c.to.device))
            .cloned()
            .collect();
        Clip { devices, cables }
    }
}

/// Copied devices and the cables between them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Clip {
    pub devices: Vec<Device>,
    pub cables: Vec<Cable>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::device;

    #[test]
    fn connecting() {
        let mut p = Project::default();
        let cam = device("Camera", "", Role::Source, Routing::All, ">SDI Out:sdi");
        let mon = device(
            "Monitor",
            "",
            Role::Destination,
            Routing::None,
            "<SDI In:sdi; <HDMI In:hdmi",
        );
        let (a, _) = p.insert_device(&cam, 1, 0.0, 0.0);
        let (b, _) = p.insert_device(&mon, 1, 300.0, 0.0);
        let out = End {
            device: a,
            port: p.devices[0].ports[0].id,
        };
        let to = p.free_port_for(out, b).unwrap();
        // Drawn backwards it still runs from the output to the input.
        let c = p.connect(to, out).unwrap();
        assert_eq!(p.cable(c).unwrap().from, out);
        assert!(p.connect(out, to).is_err(), "twice the same");
        assert!(p.free_port_for(out, b).is_none(), "HDMI does not take SDI");
        let (e, _) = p.insert_device(&cam, 1, 0.0, 0.0);
        assert_eq!(p.device(e).unwrap().name, "Camera 2");
        let other = End {
            device: e,
            port: p.device(e).unwrap().ports[0].id,
        };
        assert!(p.connect(out, other).unwrap_err().contains("outputs"));
        p.remove(&HashSet::from([b]));
        assert!(p.cables.is_empty());
    }

    #[test]
    fn copies_take_their_cables_along() {
        let mut p = Project::default();
        let sw = device("A", "", Role::Through, Routing::All, "<1:sdi; >1:sdi");
        let (a, _) = p.insert_device(&sw, 1, 0.0, 0.0);
        let (b, _) = p.insert_device(&sw, 1, 200.0, 0.0);
        let out = End {
            device: a,
            port: p.device(a).unwrap().ports[1].id,
        };
        let to = p.free_port_for(out, b).unwrap();
        p.connect(out, to).unwrap();
        let clip = p.clip(1, &HashSet::from([a, b]));
        let made = p.duplicate(&clip, 1, 20.0, 20.0);
        assert_eq!((made.len(), p.cables.len()), (2, 2));
        assert!(made.contains(&p.cables[1].from.device));
    }

    #[test]
    fn a_device_on_two_sheets_survives_one() {
        let mut p = Project::default();
        let s = p.add_sheet("Audio");
        let d = device("A", "", Role::Through, Routing::All, "<1:sdi");
        let (a, _) = p.insert_device(&d, 1, 0.0, 0.0);
        p.device_mut(a).unwrap().places.push(Place {
            sheet: s,
            x: 0.0,
            y: 0.0,
        });
        p.remove_sheet(s);
        assert_eq!(p.devices.len(), 1);
        p.remove_from_sheet(1, &HashSet::from([a]));
        assert!(p.devices.is_empty());
    }
}
