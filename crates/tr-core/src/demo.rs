//! Two example plans, and a small helper to build plans in code.

use crate::library::{self, device};
use crate::model::{Area, Dir, End, Id, Place, Project, Role, Routing};

/// Builds a plan by names (demos and tests).
pub struct Build {
    pub p: Project,
}

impl Build {
    pub fn new(title: &str) -> Build {
        let mut p = Project::default();
        p.meta.title = title.into();
        Build { p }
    }

    pub fn own(&mut self, name: &str, role: Role, routing: Routing, ports: &str) -> Id {
        self.p
            .insert_device(&device(name, "", role, routing, ports), 1, 0.0, 0.0)
            .0
    }

    /// From the library, by its title.
    pub fn lib(&mut self, title: &str, name: &str, x: f32, y: f32) -> Id {
        let Some(t) = library::templates().iter().find(|t| t.title() == title) else {
            debug_assert!(false, "no {title} in the library");
            return 0;
        };
        let mut d = t.device();
        d.name = name.into();
        d.compact = d.ports.len() > 6;
        self.p.insert_device(&d, 1, x, y).0
    }

    fn find(&self, device: Id, port: &str, out: bool) -> End {
        let id = self.p.device(device).and_then(|d| {
            d.ports
                .iter()
                .find(|q| {
                    q.name == port
                        && if out {
                            q.dir != Dir::In
                        } else {
                            q.dir != Dir::Out
                        }
                })
                .map(|q| q.id)
        });
        debug_assert!(id.is_some(), "no port {port}");
        End {
            device,
            port: id.unwrap_or(0),
        }
    }

    pub fn wire(&mut self, a: Id, out: &str, b: Id, into: &str) -> Id {
        let (x, y) = (self.find(a, out, true), self.find(b, into, false));
        let r = self.p.connect(x, y);
        debug_assert!(r.is_ok(), "{out} to {into}: {r:?}");
        r.unwrap_or(0)
    }

    fn long(&mut self, a: Id, out: &str, b: Id, into: &str, metres: f32) {
        let c = self.wire(a, out, b, into);
        if let Some(c) = self.p.cable_mut(c) {
            c.length = metres;
        }
    }

    /// Into the highest free place of a rack.
    fn mount(&mut self, id: Id, rack: Id) {
        let size = self.p.device(id).map(|d| (d.units.max(1), d.columns()));
        let at = size.and_then(|s| self.p.free_spot(rack, s, id));
        let done = at.is_some_and(|at| self.p.mount(id, at));
        debug_assert!(done, "no room in the rack");
    }

    /// A drawer or panel, only in the rack.
    fn part(&mut self, title: &str, rack: Id) {
        let id = self.lib(title, title, 0.0, 0.0);
        if let Some(d) = self.p.device_mut(id) {
            d.places.clear();
        }
        self.mount(id, rack);
    }

    fn area(&mut self, sheet: Id, name: &str, r: [f32; 4]) {
        let id = self.p.alloc_id();
        self.p.areas.push(Area {
            id,
            sheet,
            name: name.into(),
            x: r[0],
            y: r[1],
            w: r[2],
            h: r[3],
        });
    }
}

/// A conference with a live stream and a spare way to it.
pub fn stream() -> Project {
    let mut b = Build::new("Conference with live stream");
    b.p.meta.venue = "Town hall".into();
    let cam1 = b.lib("Camera", "Camera 1", 40.0, 80.0);
    let cam2 = b.lib("Camera", "Camera 2", 40.0, 200.0);
    let lap = b.lib("Presentation laptop", "Slides", 40.0, 320.0);
    let mic = b.lib("Wireless microphone", "Speaker's mic", 40.0, 480.0);
    let conv = b.lib(
        "Blackmagic Micro Converter HDMI to SDI",
        "HDMI to SDI",
        340.0,
        320.0,
    );
    let rx = b.lib("Wireless receiver", "Receiver", 340.0, 480.0);
    let desk = b.lib("Behringer X32 Rack", "Sound", 640.0, 480.0);
    let atem = b.lib(
        "Blackmagic ATEM Television Studio HD8",
        "Mixer",
        640.0,
        120.0,
    );
    let deck = b.lib(
        "Blackmagic HyperDeck Studio HD Mini",
        "Recorder",
        960.0,
        60.0,
    );
    let mon = b.lib("Screen", "Multiview", 960.0, 200.0);
    let enc1 = b.lib("Stream encoder", "Encoder A", 960.0, 320.0);
    let enc2 = b.lib("Stream encoder", "Encoder B", 960.0, 440.0);
    let pa = b.lib("Active speaker", "PA", 960.0, 560.0);
    let sw = b.lib("Internet router", "Router", 1260.0, 320.0);
    let lte = b.lib("Internet router", "LTE router", 1260.0, 440.0);
    let web = b.lib("Streaming platform", "Stream", 1540.0, 360.0);
    b.long(cam1, "SDI Out", atem, "SDI In 1", 50.0);
    b.long(cam2, "SDI Out", atem, "SDI In 2", 30.0);
    b.long(lap, "HDMI Out", conv, "HDMI In", 2.0);
    b.long(conv, "SDI Out 1", atem, "SDI In 3", 30.0);
    b.wire(mic, "Radio", rx, "Radio 1");
    b.long(rx, "Out 1", desk, "In 1", 3.0);
    b.long(desk, "Out 1", atem, "Audio In 1", 5.0);
    b.long(desk, "Out 7", pa, "In", 25.0);
    b.long(atem, "Program", deck, "SDI In", 2.0);
    b.long(atem, "Multiview HDMI", mon, "HDMI", 5.0);
    b.long(atem, "Aux 1", enc1, "SDI In", 2.0);
    b.long(atem, "Aux 2", enc2, "SDI In", 2.0);
    b.long(enc1, "Network", sw, "LAN 1", 10.0);
    b.long(enc2, "Network", lte, "LAN 1", 5.0);
    b.wire(sw, "Internet", web, "Main");
    b.wire(lte, "Internet", web, "Backup");
    b.area(1, "Hall", [20.0, 30.0, 540.0, 580.0]);
    b.area(1, "Control room", [600.0, 30.0, 880.0, 620.0]);
    let rack = b.p.add_rack("Control rack", 12);
    b.part("Rack light", rack);
    for id in [deck, sw, lte, enc1, enc2, desk] {
        b.mount(id, rack);
    }
    b.part("Drawer 2 U", rack);
    b.p
}

/// A concert: sound, light and video on sheets of their own.
pub fn concert() -> Project {
    let mut b = Build::new("Open air concert");
    b.p.meta.venue = "Castle yard".into();
    b.p.sheets[0].name = "Sound".into();
    let vox = b.lib("Microphone", "Vocals", 40.0, 80.0);
    let git = b.lib("Instrument", "Guitar", 40.0, 160.0);
    let di = b.lib("DI box", "DI guitar", 280.0, 160.0);
    let sb = b.lib("Midas DL32", "Stagebox", 540.0, 80.0);
    let desk = b.lib("Midas M32", "FOH desk", 860.0, 80.0);
    let amp = b.lib("Amplifier", "Amp", 860.0, 300.0);
    let left = b.lib("Speaker", "PA left", 1160.0, 260.0);
    let right = b.lib("Speaker", "PA right", 1160.0, 360.0);
    let iem = b.lib("In-ear sender", "In-ear", 860.0, 440.0);
    let ear = b.lib("In-ear receiver", "Singer's in-ear", 1160.0, 460.0);
    let main = b.lib("Mains CEE 63", "Mains", 40.0, 560.0);
    let dist = b.lib("Distribution 63 A", "Stage power", 280.0, 560.0);
    b.long(vox, "Out", sb, "In 1", 10.0);
    b.long(git, "Out", di, "In", 5.0);
    b.long(di, "Out", sb, "In 2", 10.0);
    b.long(sb, "AES50 A", desk, "AES50 A", 60.0);
    b.long(sb, "Out 1", amp, "In 1", 5.0);
    b.long(sb, "Out 2", amp, "In 2", 5.0);
    b.long(sb, "Out 3", iem, "In L", 5.0);
    b.long(sb, "Out 4", iem, "In R", 5.0);
    b.long(amp, "Speaker 1", left, "In", 15.0);
    b.long(amp, "Speaker 2", right, "In", 25.0);
    b.wire(iem, "Radio", ear, "Radio");
    b.long(main, "Out", dist, "In", 25.0);
    b.long(dist, "Schuko 1", amp, "Power", 10.0);
    b.long(dist, "Schuko 2", iem, "Power", 10.0);

    let light = b.p.add_sheet("Light");
    let ma = b.lib("MA grandMA3 compact", "Light desk", 40.0, 80.0);
    let s1 = b.lib("Network switch", "Switch FOH", 340.0, 80.0);
    let s2 = b.lib("Network switch", "Switch stage", 640.0, 80.0);
    let node = b.lib("Art-Net / sACN node", "Node", 940.0, 80.0);
    let front = b.lib("Fixtures", "Front truss", 1220.0, 60.0);
    let back = b.lib("Fixtures", "Back truss", 1220.0, 180.0);
    for d in [ma, s1, s2, node, front, back] {
        if let Some(q) = b.p.device_mut(d).and_then(|d| d.places.first_mut()) {
            q.sheet = light;
        }
    }
    b.long(ma, "etherCON 1", s1, "Port 1", 3.0);
    b.long(s1, "Port 5", s2, "Port 1", 60.0);
    b.long(s2, "Port 5", node, "Network", 10.0);
    b.long(node, "DMX 1", front, "DMX In", 20.0);
    b.long(node, "DMX 2", back, "DMX In", 25.0);
    // The power of the stage shows up here again.
    if let Some(d) = b.p.device_mut(dist) {
        d.places.push(Place {
            sheet: light,
            x: 640.0,
            y: 260.0,
        });
    }
    b.long(dist, "Schuko 3", s2, "Power", 5.0);
    b.long(dist, "Schuko 4", node, "Power", 10.0);
    b.area(1, "Stage", [20.0, 30.0, 780.0, 490.0]);
    b.area(light, "FOH", [20.0, 30.0, 560.0, 200.0]);
    b.p
}
