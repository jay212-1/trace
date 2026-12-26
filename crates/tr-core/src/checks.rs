//! What looks wrong in the plan.

use crate::graph::{self, Graph};
use crate::model::{Dir, End, Id, Project, Routing};
use crate::plug::{Fit, Signal};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warning,
    Note,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub level: Level,
    pub text: String,
    /// What it is about: devices and cables, the first one to jump to.
    pub about: Vec<Id>,
}

pub fn check(p: &Project) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut add = |level, text: String, about: Vec<Id>| {
        out.push(Problem { level, text, about });
    };
    let name = |id: Id| p.device(id).map_or("?", |d| d.name.as_str());

    for c in &p.cables {
        let (Some(a), Some(b)) = (p.port(c.from), p.port(c.to)) else {
            continue;
        };
        let way = format!("{} > {}", p.end_label(c.from), p.end_label(c.to));
        let about = vec![c.id, c.from.device, c.to.device];
        if !a.dir.gives() || !b.dir.takes() {
            add(
                Level::Error,
                format!("{way}: runs against the direction of its ports"),
                about,
            );
            continue;
        }
        match a.plug.fits(b.plug) {
            Fit::Same => {}
            Fit::Adapter => add(
                Level::Note,
                format!(
                    "{way}: needs an adapter cable, {} to {}",
                    a.plug.label(),
                    b.plug.label()
                ),
                about.clone(),
            ),
            Fit::Wrong(why) => add(Level::Error, format!("{way}: {why}"), about.clone()),
        }
        let max = [a.plug, b.plug]
            .iter()
            .map(|x| x.max_length())
            .filter(|m| *m > 0.0)
            .fold(f32::INFINITY, f32::min);
        if c.length > max {
            add(
                Level::Warning,
                format!(
                    "{way}: {} m is long for {} (usually up to {max} m)",
                    c.length,
                    a.plug.label()
                ),
                about,
            );
        }
    }

    // Sockets with several cables.
    let mut plugged: HashMap<End, Vec<Id>> = HashMap::new();
    for c in &p.cables {
        plugged.entry(c.from).or_default().push(c.id);
        plugged.entry(c.to).or_default().push(c.id);
    }
    for d in &p.devices {
        for q in &d.ports {
            let e = End {
                device: d.id,
                port: q.id,
            };
            let Some(cables) = plugged
                .get(&e)
                .filter(|c| c.len() > 1 && !q.plug.is_radio())
            else {
                continue;
            };
            let mut about = cables.clone();
            about.push(d.id);
            let what = format!("{} · {}", d.name, q.name);
            match q.dir {
                Dir::In => add(
                    Level::Error,
                    format!("{what}: {} cables in one input", cables.len()),
                    about,
                ),
                _ if q.plug.splits() => add(
                    Level::Note,
                    format!(
                        "{what}: feeds {} cables, needs a Y cable or splitter",
                        cables.len()
                    ),
                    about,
                ),
                _ => add(
                    Level::Error,
                    format!(
                        "{what}: {} cables in one socket, needs a {}",
                        cables.len(),
                        if q.plug.is_lan() {
                            "network switch"
                        } else {
                            "splitter"
                        }
                    ),
                    about,
                ),
            }
        }
    }

    // Signals running round.
    for l in graph::loops(p) {
        let names: Vec<&str> = l.iter().map(|d| name(*d)).collect();
        add(
            Level::Warning,
            format!(
                "The signal can run in a circle (feedback): {}",
                names.join(", ")
            ),
            l,
        );
    }
    let mut group: HashMap<Id, Id> = p
        .devices
        .iter()
        .filter(|d| d.routing == Routing::Switch)
        .map(|d| (d.id, d.id))
        .collect();
    for c in &p.cables {
        let lan = |e| {
            p.port(e)
                .is_some_and(|q| q.plug.signal() == Signal::Network)
        };
        if let (Some(&a), Some(&b), true) = (
            group.get(&c.from.device),
            group.get(&c.to.device),
            lan(c.from),
        ) {
            if a == b {
                add(
                    Level::Warning,
                    format!(
                        "{} and {} are linked in a ring: the switches must be set up for it (RSTP or link aggregation)",
                        name(c.from.device),
                        name(c.to.device)
                    ),
                    vec![c.id, c.from.device, c.to.device],
                );
            } else {
                group.values_mut().filter(|g| **g == b).for_each(|g| *g = a);
            }
        }
    }

    // Destinations without a signal, devices without a cable.
    let g = Graph::new(p, &HashSet::new());
    let wired: HashSet<Id> = p
        .cables
        .iter()
        .flat_map(|c| [c.from.device, c.to.device])
        .collect();
    let signal = |d: &crate::model::Device| {
        d.ports
            .iter()
            .any(|q| q.dir.takes() && q.plug.signal() != Signal::Power)
    };
    for d in &p.devices {
        if d.is_part() {
            continue;
        }
        if !wired.contains(&d.id) {
            add(
                Level::Note,
                format!("{}: not connected", d.name),
                vec![d.id],
            );
        } else if d.role == crate::model::Role::Destination
            && signal(d)
            && g.sources_of(p, d.id).is_empty()
        {
            add(
                Level::Warning,
                format!("{}: no source reaches it", d.name),
                vec![d.id],
            );
        }
    }
    let mut names: HashMap<&str, Vec<Id>> = HashMap::new();
    for d in &p.devices {
        names.entry(d.name.trim()).or_default().push(d.id);
    }
    for d in &p.devices {
        if let Some(ids) = names.remove(d.name.trim()).filter(|i| i.len() > 1) {
            add(
                Level::Note,
                format!("{} devices are called “{}”", ids.len(), d.name),
                ids,
            );
        }
    }
    out.sort_by_key(|x| x.level);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{self, Build};
    use crate::model::Role;

    fn has(b: &Build, level: Level, part: &str) -> bool {
        check(&b.p)
            .iter()
            .any(|x| x.level == level && x.text.contains(part))
    }

    #[test]
    fn the_demos_are_clean() {
        for p in [demo::stream(), demo::concert()] {
            let bad: Vec<_> = check(&p)
                .into_iter()
                .filter(|x| x.level != Level::Note)
                .collect();
            assert!(bad.is_empty(), "{bad:#?}");
        }
    }

    #[test]
    fn plugs_sockets_and_lengths() {
        let mut b = Build::new("t");
        let c = b.own("Cam", Role::Source, Routing::None, ">SDI:sdi; >HDMI:hdmi");
        let m = b.own(
            "Mixer",
            Role::Through,
            Routing::All,
            "<1:hdmi; <2:hdmi; >Out:hdmi",
        );
        let s = b.own(
            "Screen",
            Role::Destination,
            Routing::None,
            "<A:hdmi; <B:hdmi",
        );
        b.wire(c, "SDI", m, "1");
        assert!(has(&b, Level::Error, "converter"));
        let long = b.wire(c, "HDMI", m, "2");
        b.p.cable_mut(long).unwrap().length = 30.0;
        assert!(has(&b, Level::Warning, "30 m is long"));
        b.wire(m, "Out", s, "A");
        assert!(!has(&b, Level::Error, "splitter"));
        b.wire(m, "Out", s, "B");
        assert!(has(&b, Level::Error, "needs a splitter"));
        b.wire(c, "HDMI", s, "B");
        assert!(has(&b, Level::Error, "2 cables in one input"));
    }

    #[test]
    fn ndi_goes_through_the_network() {
        let mut b = Build::new("t");
        let cam = b.lib("NDI camera", "Cam", 0.0, 0.0);
        let sw = b.lib("Network switch", "Switch", 0.0, 0.0);
        let mix = b.lib("NDI production computer", "Mixer", 0.0, 0.0);
        let dec = b.lib("NDI to HDMI", "Decoder", 0.0, 0.0);
        let tv = b.lib("Screen", "TV", 0.0, 0.0);
        b.wire(cam, "NDI", sw, "Port 1");
        b.wire(sw, "Port 5", mix, "NDI");
        b.wire(sw, "Port 6", dec, "NDI In");
        b.wire(dec, "HDMI Out", tv, "HDMI");
        let bad = check(&b.p);
        assert!(bad.iter().all(|x| x.level == Level::Note), "{bad:?}");
        let g = Graph::new(&b.p, &HashSet::new());
        let from = g.sources_of(&b.p, tv);
        assert!(from.contains(&cam) && from.contains(&mix), "{from:?}");
        // To pack: ordinary network cables, all of one kind.
        let pack = crate::list::count(&b.p);
        assert_eq!(pack.iter().filter(|x| x.0.contains("RJ45")).count(), 1);
        assert!(crate::list::rows(&b.p).iter().any(|r| r.kind == "NDI"));
        b.wire(cam, "NDI", sw, "Port 2");
        assert!(has(&b, Level::Error, "needs a network switch"));
    }

    #[test]
    fn rings_and_missing_sources() {
        let mut b = Build::new("t");
        let spec = "[1-2:lan; =3-4:lan";
        let x = b.own("SW1", Role::Through, Routing::Switch, spec);
        let y = b.own("SW2", Role::Through, Routing::Switch, spec);
        let n = b.own("Node", Role::Destination, Routing::None, "[Net:lan");
        b.wire(x, "3", y, "1");
        b.wire(y, "3", n, "Net");
        assert!(!has(&b, Level::Warning, "ring"));
        assert!(has(&b, Level::Warning, "Node: no source"));
        b.wire(x, "4", y, "2");
        assert!(has(&b, Level::Warning, "ring"));
        b.own("Spare", Role::Source, Routing::None, ">1:lan");
        assert!(has(&b, Level::Note, "Spare: not connected"));
    }
}
