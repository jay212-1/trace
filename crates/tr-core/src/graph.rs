//! Paths: what a signal reaches and where it comes from, and what is left
//! when something fails.
//!
//! Every port has two sides, "coming in" and "going out". Cables lead from an
//! out side to an in side, the inside of a device from in to out. Where one
//! cable carries many channels (Dante, AES50, a mixer), the path is
//! everything the signal *can* reach that way.

use crate::model::{Dir, End, Id, Project};
use crate::plug::Signal;
use std::collections::{HashMap, HashSet, VecDeque};

struct Edge {
    from: usize,
    to: usize,
    cable: Option<Id>,
}

pub struct Graph {
    ends: Vec<End>,
    index: HashMap<End, usize>,
    edges: Vec<Edge>,
    fwd: Vec<Vec<usize>>,
    back: Vec<Vec<usize>>,
}

/// What was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Device(Id),
    Port(End),
    Cable(Id),
}

/// A path: everything on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub devices: HashSet<Id>,
    pub cables: HashSet<Id>,
    /// Where it comes from and where it ends up (sources and destinations).
    pub sources: Vec<Id>,
    pub destinations: Vec<Id>,
}

impl Graph {
    /// Without the devices and cables in `off`.
    pub fn new(p: &Project, off: &HashSet<Id>) -> Graph {
        let mut g = Graph {
            ends: Vec::new(),
            index: HashMap::new(),
            edges: Vec::new(),
            fwd: Vec::new(),
            back: Vec::new(),
        };
        let alive = || p.devices.iter().filter(|d| !off.contains(&d.id));
        for d in alive() {
            for q in &d.ports {
                let e = End {
                    device: d.id,
                    port: q.id,
                };
                g.index.insert(e, g.ends.len());
                g.ends.push(e);
            }
        }
        g.fwd = vec![Vec::new(); g.ends.len() * 2];
        g.back = g.fwd.clone();
        for d in alive() {
            for (a, b) in d.internals() {
                let end = |port| End { device: d.id, port };
                if let (Some(a), Some(b)) = (g.incoming(end(a)), g.outgoing(end(b))) {
                    g.edge(a, b, None);
                }
            }
        }
        for c in p.cables.iter().filter(|c| !off.contains(&c.id)) {
            let (Some(a), Some(b)) = (p.port(c.from), p.port(c.to)) else {
                continue;
            };
            if a.dir.gives() && b.dir.takes() {
                if let (Some(x), Some(y)) = (g.outgoing(c.from), g.incoming(c.to)) {
                    g.edge(x, y, Some(c.id));
                }
            }
            if a.dir == Dir::Both && b.dir == Dir::Both {
                if let (Some(x), Some(y)) = (g.outgoing(c.to), g.incoming(c.from)) {
                    g.edge(x, y, Some(c.id));
                }
            }
        }
        g
    }

    fn incoming(&self, e: End) -> Option<usize> {
        self.index.get(&e).map(|i| i * 2)
    }
    fn outgoing(&self, e: End) -> Option<usize> {
        self.index.get(&e).map(|i| i * 2 + 1)
    }
    fn edge(&mut self, from: usize, to: usize, cable: Option<Id>) {
        let n = self.edges.len();
        self.edges.push(Edge { from, to, cable });
        self.fwd[from].push(n);
        self.back[to].push(n);
    }

    fn walk(&self, start: &[usize], down: bool) -> Vec<bool> {
        let mut seen = vec![false; self.fwd.len()];
        let mut todo: VecDeque<usize> = start.iter().copied().collect();
        for &s in start {
            seen[s] = true;
        }
        while let Some(n) = todo.pop_front() {
            for &e in if down { &self.fwd[n] } else { &self.back[n] } {
                let next = if down {
                    self.edges[e].to
                } else {
                    self.edges[e].from
                };
                if !seen[next] {
                    seen[next] = true;
                    todo.push_back(next);
                }
            }
        }
        seen
    }

    fn collect(&self, seen: &[bool], path: &mut Path) {
        for (n, _) in seen.iter().enumerate().filter(|(_, s)| **s) {
            path.devices.insert(self.ends[n / 2].device);
        }
        for e in &self.edges {
            if let (Some(c), true, true) = (e.cable, seen[e.from], seen[e.to]) {
                path.cables.insert(c);
            }
        }
    }

    /// The whole way through `t`: up to the sources, down to the destinations.
    pub fn trace(&self, p: &Project, t: Target) -> Path {
        let (mut up, mut down) = (Vec::new(), Vec::new());
        let mut path = Path::default();
        match t {
            Target::Device(id) => {
                path.devices.insert(id);
                for q in p.device(id).into_iter().flat_map(|d| &d.ports) {
                    let e = End {
                        device: id,
                        port: q.id,
                    };
                    // Power is asked for by its own cables.
                    if q.plug.signal() == Signal::Power
                        && p.device(id).is_some_and(|d| {
                            d.ports.iter().any(|x| x.plug.signal() != Signal::Power)
                        })
                    {
                        continue;
                    }
                    up.extend(self.incoming(e).filter(|_| q.dir.takes()));
                    down.extend(self.outgoing(e).filter(|_| q.dir.gives()));
                }
            }
            Target::Port(e) => {
                path.devices.insert(e.device);
                if let Some(q) = p.port(e) {
                    if q.dir.takes() {
                        up.extend(self.incoming(e));
                        down.extend(self.incoming(e));
                    }
                    if q.dir.gives() {
                        up.extend(self.outgoing(e));
                        down.extend(self.outgoing(e));
                    }
                }
            }
            Target::Cable(id) => {
                path.cables.insert(id);
                for e in self.edges.iter().filter(|e| e.cable == Some(id)) {
                    up.push(e.from);
                    down.push(e.to);
                }
            }
        }
        let own = match t {
            Target::Device(d) => Some(d),
            _ => None,
        };
        for (start, is_down) in [(up, false), (down, true)] {
            let mut part = Path::default();
            self.collect(&self.walk(&start, is_down), &mut part);
            let list: Vec<Id> = p
                .devices
                .iter()
                .filter(|d| part.devices.contains(&d.id) && Some(d.id) != own)
                .filter(|d| {
                    if is_down {
                        d.role.is_destination()
                    } else {
                        d.role.is_source()
                    }
                })
                .map(|d| d.id)
                .collect();
            if is_down {
                path.destinations = list;
            } else {
                path.sources = list;
            }
            path.devices.extend(part.devices);
            path.cables.extend(part.cables);
        }
        path
    }

    /// Everything that feeds this device with signal (not its power).
    fn feeding(&self, p: &Project, device: Id, power: bool) -> Path {
        let start: Vec<usize> = p
            .device(device)
            .into_iter()
            .flat_map(|d| &d.ports)
            .filter(|q| q.dir.takes() && (q.plug.signal() == Signal::Power) == power)
            // Sync alone is no picture.
            .filter(|q| q.plug.signal() != Signal::Sync)
            .filter_map(|q| self.incoming(End { device, port: q.id }))
            .collect();
        let mut path = Path::default();
        self.collect(&self.walk(&start, false), &mut path);
        path.devices.remove(&device);
        path.sources = p
            .devices
            .iter()
            .filter(|d| d.role.is_source() && path.devices.contains(&d.id))
            .map(|d| d.id)
            .collect();
        path
    }

    /// Sources whose signal reaches `device`.
    pub fn sources_of(&self, p: &Project, device: Id) -> Vec<Id> {
        self.feeding(p, device, false).sources
    }
}

/// How a destination does while something is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum State {
    /// Switched off itself, or without power.
    Off,
    /// Nothing arrives any more.
    Dead,
    /// Some sources are missing.
    Partial,
    /// All there, over another way.
    Backup,
    Fine,
    /// Nothing arrived before either.
    Unfed,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Off => "Off",
            State::Dead => "No signal",
            State::Partial => "Sources missing",
            State::Backup => "On backup",
            State::Fine => "Not affected",
            State::Unfed => "Never had a signal",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub device: Id,
    pub state: State,
    pub lost: Vec<Id>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Failure {
    /// Devices that go dark because their power is gone.
    pub dark: HashSet<Id>,
    pub outcomes: Vec<Outcome>,
    /// Cables that carried a source and carry none now.
    pub dead_cables: HashSet<Id>,
}

/// Devices without power once `off` is off. A device whose power is not
/// drawn is taken to have some.
pub fn without_power(p: &Project, off: &HashSet<Id>) -> HashSet<Id> {
    let is_power = |e: End| p.port(e).is_some_and(|q| q.plug.signal() == Signal::Power);
    let feeds: Vec<(Id, Id, Id)> = p
        .cables
        .iter()
        .filter(|c| is_power(c.from) && is_power(c.to))
        .map(|c| (c.id, c.from.device, c.to.device))
        .collect();
    let mut dark: HashSet<Id> = HashSet::new();
    loop {
        let gone = |d: &Id| off.contains(d) || dark.contains(d);
        let next: Vec<Id> = p
            .devices
            .iter()
            .map(|d| d.id)
            .filter(|d| !gone(d))
            .filter(|d| {
                let mut own = feeds.iter().filter(|f| f.2 == *d).peekable();
                own.peek().is_some() && own.all(|f| off.contains(&f.0) || gone(&f.1))
            })
            .collect();
        if next.is_empty() {
            return dark;
        }
        dark.extend(next);
    }
}

/// Switch off everything in `off` and see what is left.
pub fn fail(p: &Project, off: &HashSet<Id>) -> Failure {
    let whole = Graph::new(p, &HashSet::new());
    let dests: Vec<Id> = p
        .devices
        .iter()
        .filter(|d| d.role.is_destination())
        .map(|d| d.id)
        .collect();
    let dark = without_power(p, off);
    let gone: HashSet<Id> = off.union(&dark).copied().collect();
    let rest = Graph::new(p, &gone);
    let outcomes = dests
        .into_iter()
        .map(|device| outcome(p, &whole, &rest, &gone, device))
        .collect();
    let (before, after) = (live_cables(p, &whole), live_cables(p, &rest));
    Failure {
        dead_cables: before.difference(&after).copied().collect(),
        dark,
        outcomes,
    }
}

fn outcome(p: &Project, whole: &Graph, rest: &Graph, gone: &HashSet<Id>, device: Id) -> Outcome {
    let before = whole.feeding(p, device, false);
    if gone.contains(&device) {
        return Outcome {
            device,
            state: State::Off,
            lost: before.sources,
        };
    }
    let after = rest.sources_of(p, device);
    let lost: Vec<Id> = before
        .sources
        .iter()
        .copied()
        .filter(|s| !after.contains(s))
        .collect();
    let touched = before
        .devices
        .iter()
        .chain(&before.cables)
        .any(|x| gone.contains(x));
    let state = if before.sources.is_empty() {
        State::Unfed
    } else if after.is_empty() {
        State::Dead
    } else if !lost.is_empty() {
        State::Partial
    } else if touched {
        State::Backup
    } else {
        State::Fine
    };
    Outcome {
        device,
        state,
        lost,
    }
}

/// Cables that carry something from a source.
fn live_cables(p: &Project, g: &Graph) -> HashSet<Id> {
    let start: Vec<usize> = p
        .devices
        .iter()
        .filter(|d| d.role.is_source())
        .flat_map(|d| {
            d.ports.iter().filter(|q| q.dir.gives()).map(|q| End {
                device: d.id,
                port: q.id,
            })
        })
        .filter_map(|e| g.outgoing(e))
        .collect();
    let mut path = Path::default();
    g.collect(&g.walk(&start, true), &mut path);
    path.cables
}

/// Devices and cables whose failure alone takes a signal away from `device`
/// (besides a source itself), with the number of sources that go.
pub fn single_points(p: &Project, device: Id) -> Vec<(Id, usize)> {
    let whole = Graph::new(p, &HashSet::new());
    let before = whole.feeding(p, device, false);
    let mut ask: HashSet<Id> = before.devices.union(&before.cables).copied().collect();
    for d in before.devices.iter().chain([&device]) {
        let power = whole.feeding(p, *d, true);
        ask.extend(power.devices);
        ask.extend(power.cables);
    }
    ask.remove(&device);
    let mut out = Vec::new();
    // In the order of the project, so the list stays put.
    let order = p
        .devices
        .iter()
        .map(|d| d.id)
        .chain(p.cables.iter().map(|c| c.id));
    for x in order.filter(|x| ask.contains(x)) {
        let off = HashSet::from([x]);
        let gone: HashSet<Id> = without_power(p, &off).into_iter().chain([x]).collect();
        let o = outcome(p, &whole, &Graph::new(p, &gone), &gone, device);
        let n = o.lost.iter().filter(|s| **s != x).count();
        if n > 0 {
            out.push((x, n));
        }
    }
    out
}

/// Groups of devices a signal can run round in (one-way cables only: a
/// stagebox line goes both ways without being a loop).
pub fn loops(p: &Project) -> Vec<Vec<Id>> {
    let mut q = p.clone();
    q.cables.retain(|c| {
        let both = |e| p.port(e).is_some_and(|x| x.dir == Dir::Both);
        !(both(c.from) && both(c.to))
    });
    let g = Graph::new(&q, &HashSet::new());
    // Kosaraju, without recursion.
    let n = g.fwd.len();
    let (mut seen, mut order) = (vec![false; n], Vec::with_capacity(n));
    for s in 0..n {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        let mut stack = vec![(s, 0usize)];
        while let Some((v, i)) = stack.pop() {
            match g.fwd[v].get(i) {
                Some(&e) => {
                    stack.push((v, i + 1));
                    let t = g.edges[e].to;
                    if !seen[t] {
                        seen[t] = true;
                        stack.push((t, 0));
                    }
                }
                None => order.push(v),
            }
        }
    }
    let mut group = vec![false; n];
    let mut out: Vec<Vec<Id>> = Vec::new();
    for &s in order.iter().rev() {
        if group[s] {
            continue;
        }
        group[s] = true;
        let (mut members, mut stack) = (Vec::new(), vec![s]);
        while let Some(v) = stack.pop() {
            members.push(v);
            for &e in &g.back[v] {
                let f = g.edges[e].from;
                if !group[f] {
                    group[f] = true;
                    stack.push(f);
                }
            }
        }
        if members.len() > 1 {
            let set: HashSet<Id> = members.iter().map(|m| g.ends[m / 2].device).collect();
            out.push(
                p.devices
                    .iter()
                    .map(|d| d.id)
                    .filter(|d| set.contains(d))
                    .collect(),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Build;
    use crate::model::{Role, Routing};

    /// Two cameras, a mixer with two outputs, a matrix behind it, a screen
    /// with two inputs.
    fn plan(second_way: bool) -> (Build, [Id; 5]) {
        let mut b = Build::new("t");
        let c1 = b.own(
            "Cam 1",
            Role::Source,
            Routing::None,
            ">SDI:sdi; <Power:schuko",
        );
        let c2 = b.own("Cam 2", Role::Source, Routing::None, ">SDI:sdi");
        let m = b.own(
            "Mixer",
            Role::Through,
            Routing::All,
            "<In 1-2:sdi; >Out 1-2:sdi; <Power:schuko",
        );
        let x = b.own(
            "Matrix",
            Role::Through,
            Routing::All,
            "<In 1-2:sdi; >Out 1-2:sdi",
        );
        let s = b.own("Screen", Role::Destination, Routing::None, "<A:sdi; <B:sdi");
        b.wire(c1, "SDI", m, "In 1");
        b.wire(c2, "SDI", m, "In 2");
        b.wire(m, "Out 1", x, "In 1");
        b.wire(x, "Out 1", s, "A");
        if second_way {
            b.wire(m, "Out 2", s, "B");
        }
        (b, [c1, c2, m, x, s])
    }

    #[test]
    fn a_path_leaves_out_the_other_camera() {
        let (b, [c1, c2, m, x, s]) = plan(false);
        let g = Graph::new(&b.p, &HashSet::new());
        let t = g.trace(&b.p, Target::Device(c1));
        assert_eq!(t.devices, HashSet::from([c1, m, x, s]));
        assert_eq!(t.destinations, vec![s]);
        assert_eq!(t.cables.len(), 3);
        let t = g.trace(&b.p, Target::Device(s));
        assert_eq!(t.sources, vec![c1, c2]);
    }

    #[test]
    fn failures_and_backup() {
        let (b, [c1, _, m, x, s]) = plan(false);
        let state = |b: &Build, off: Id| fail(&b.p, &HashSet::from([off])).outcomes[0].clone();
        assert_eq!(state(&b, x).state, State::Dead);
        assert_eq!(state(&b, c1).state, State::Partial);
        assert_eq!(state(&b, c1).lost, vec![c1]);
        assert_eq!(state(&b, s).state, State::Off);
        let points: Vec<Id> = single_points(&b.p, s).iter().map(|x| x.0).collect();
        assert!(points.contains(&m) && points.contains(&x) && !points.contains(&c1));

        let (b, [_, _, m, x, s]) = plan(true);
        assert_eq!(state(&b, x).state, State::Backup);
        assert_eq!(state(&b, m).state, State::Dead);
        let points: Vec<Id> = single_points(&b.p, s).iter().map(|x| x.0).collect();
        assert!(points.contains(&m) && !points.contains(&x));
    }

    #[test]
    fn power_goes_first() {
        let (mut b, [_, _, m, _, s]) = plan(true);
        let d = b.own("Distro", Role::Source, Routing::None, ">1-2:schuko");
        b.wire(d, "1", m, "Power");
        let f = fail(&b.p, &HashSet::from([d]));
        assert_eq!(f.dark, HashSet::from([m]));
        assert_eq!(f.outcomes[0].state, State::Dead);
        assert!(single_points(&b.p, s).iter().any(|x| x.0 == d));
        // The power distribution is no source of the picture.
        let g = Graph::new(&b.p, &HashSet::new());
        assert!(!g.sources_of(&b.p, s).contains(&d));
    }

    #[test]
    fn stagebox_lines_do_not_short_circuit() {
        let mut b = Build::new("t");
        let mic = b.own("Mic", Role::Source, Routing::None, ">Out:xlr");
        let sb = b.own(
            "Box",
            Role::Through,
            Routing::Line,
            "<In 1-2:xlr; >Out 1-2:xlr; =Line:aes50",
        );
        let desk = b.own(
            "Desk",
            Role::Through,
            Routing::All,
            "[Line:aes50; >Main:xlr",
        );
        let wedge = b.own("Wedge", Role::Destination, Routing::None, "<In:xlr");
        let pa = b.own("PA", Role::Destination, Routing::None, "<In:xlr");
        b.wire(mic, "Out", sb, "In 1");
        b.wire(sb, "Line", desk, "Line");
        b.wire(desk, "Main", pa, "In");
        b.wire(sb, "Out 1", wedge, "In");
        let g = Graph::new(&b.p, &HashSet::new());
        assert_eq!(
            g.trace(&b.p, Target::Device(mic)).destinations,
            vec![wedge, pa]
        );
        // Without the desk nothing gets back to the stage.
        let f = fail(&b.p, &HashSet::from([desk]));
        assert!(f.outcomes.iter().all(|o| o.state == State::Dead));
        assert!(loops(&b.p).is_empty());
    }

    #[test]
    fn loops_are_found() {
        let (mut b, [_, _, m, x, _]) = plan(false);
        assert!(loops(&b.p).is_empty());
        b.p.cables
            .retain(|c| c.to.device != m || c.from.device == x);
        b.wire(x, "Out 2", m, "In 2");
        assert_eq!(loops(&b.p), vec![vec![m, x]]);
    }
}
