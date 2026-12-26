//! The cable list and the count of cables to pack.

use crate::model::{Id, Project};
use crate::plug::{Fit, Plug, Signal};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: Id,
    pub name: String,
    pub signal: Signal,
    /// "SDI", or "XLR analog to Jack 6.3 mm".
    pub kind: String,
    pub from: String,
    pub to: String,
    pub length: f32,
    pub notes: String,
}

fn kind(a: Plug, b: Plug) -> String {
    if a.fits(b) == Fit::Same {
        // The end that knows what runs over the USB cable.
        if a == Plug::Usb || b == Plug::Ndi {
            b
        } else {
            a
        }
        .label()
        .into()
    } else {
        format!("{} to {}", a.label(), b.label())
    }
}

/// Every cable, by signal, then in the order they were laid.
pub fn rows(p: &Project) -> Vec<Row> {
    let mut v: Vec<Row> = p
        .cables
        .iter()
        .filter_map(|c| {
            let (a, b) = (p.port(c.from)?, p.port(c.to)?);
            Some(Row {
                id: c.id,
                name: c.name.clone(),
                signal: a.plug.signal(),
                kind: kind(a.plug, b.plug),
                from: p.end_label(c.from),
                to: p.end_label(c.to),
                length: c.length,
                notes: c.notes.clone(),
            })
        })
        .collect();
    v.sort_by_key(|r| r.signal);
    v
}

/// What to pack: kind, length (0 = not known), how many. Radio links are no
/// cables.
pub fn count(p: &Project) -> Vec<(String, f32, usize)> {
    let mut m: BTreeMap<(Signal, String, u32), usize> = BTreeMap::new();
    for c in &p.cables {
        let (Some(a), Some(b)) = (p.port(c.from), p.port(c.to)) else {
            continue;
        };
        if a.plug.is_radio() && b.plug.is_radio() {
            continue;
        }
        // The same cable, whatever runs over it.
        let cable = |x: Plug| if x == Plug::Ndi { Plug::Lan } else { x };
        let (a, b) = (cable(a.plug), cable(b.plug));
        let cm = (c.length.max(0.0) * 100.0).round() as u32;
        *m.entry((a.signal(), kind(a, b), cm)).or_default() += 1;
    }
    m.into_iter()
        .map(|((_, k, cm), n)| (k, cm as f32 / 100.0, n))
        .collect()
}

/// Give every cable without a label one: V-01, A-01, …
pub fn number(p: &mut Project) {
    let mut taken: std::collections::HashSet<String> =
        p.cables.iter().map(|c| c.name.clone()).collect();
    let signals: Vec<Option<Signal>> = p
        .cables
        .iter()
        .map(|c| p.port(c.from).map(|x| x.plug.signal()))
        .collect();
    let mut next = BTreeMap::new();
    for (c, s) in p.cables.iter_mut().zip(signals) {
        let (Some(s), true) = (s, c.name.trim().is_empty()) else {
            continue;
        };
        let letter = match s {
            Signal::Video => "V",
            Signal::Audio => "A",
            Signal::Lighting => "L",
            Signal::Network => "N",
            Signal::Comms => "I",
            Signal::Control => "C",
            Signal::Sync => "S",
            Signal::Power => "P",
        };
        let n = next.entry(s).or_insert(1u32);
        let mut name = format!("{letter}-{n:02}");
        while taken.contains(&name) {
            *n += 1;
            name = format!("{letter}-{n:02}");
        }
        *n += 1;
        taken.insert(name.clone());
        c.name = name;
    }
}

/// The cable list for a spreadsheet.
pub fn csv(p: &Project) -> String {
    let q = |s: &str| {
        // A leading = + - @ would be a formula in a spreadsheet.
        let s = if s.starts_with(['=', '+', '-', '@']) {
            format!("'{s}")
        } else {
            s.to_string()
        };
        if s.contains(['"', ';', ',', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s
        }
    };
    let mut out = String::from("\u{feff}Label,Signal,Cable,From,To,Length (m),Notes\r\n");
    for r in rows(p) {
        let len = if r.length > 0.0 {
            r.length.to_string()
        } else {
            String::new()
        };
        let cells = [
            q(&r.name),
            r.signal.label().into(),
            q(&r.kind),
            q(&r.from),
            q(&r.to),
            len,
            q(&r.notes),
        ];
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn numbers_and_counts() {
        let mut p = demo::stream();
        let first = p.cables[0].id;
        p.cable_mut(first).unwrap().name = "V-02".into();
        number(&mut p);
        let mut names: Vec<_> = p.cables.iter().map(|c| c.name.clone()).collect();
        assert!(names.iter().all(|n| !n.is_empty()));
        names.sort();
        names.dedup();
        assert_eq!(names.len(), p.cables.len(), "every label once");
        let radio = p
            .cables
            .iter()
            .filter(|c| p.port(c.from).unwrap().plug.is_radio())
            .count();
        assert_eq!(
            count(&p).iter().map(|c| c.2).sum::<usize>(),
            p.cables.len() - radio
        );
    }

    #[test]
    fn csv_is_safe() {
        let mut p = demo::stream();
        p.cables[0].notes = "a, \"b\"".into();
        p.cables[1].notes = "=1+1".into();
        let t = csv(&p);
        assert!(t.contains("\"a, \"\"b\"\"\"") && t.contains("'=1+1"));
        assert_eq!(t.lines().count(), p.cables.len() + 1);
    }
}
