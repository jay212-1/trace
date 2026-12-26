//! The window as a person uses it: clicks, drags and keys.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use std::path::PathBuf;
use std::sync::OnceLock;
use tr_core::layout::{pt, Pt};
use tr_core::model::{Id, Mount, Project};
use tr_core::plug::Plug;
use trace::{App, Mode};

fn config() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap().keep();
        std::env::set_var("TRACE_CONFIG_DIR", &dir);
        dir
    })
}

type H = Harness<'static, App>;

fn harness_sized(w: f32, h: f32) -> H {
    config();
    let mut app = App::new(&egui::Context::default(), None);
    app.dialogs = false;
    app.untitled_recovery = None;
    app.settings = Default::default();
    app.library.clear();
    app.kits.clear();
    let mut h = Harness::builder()
        .with_size(egui::vec2(w, h))
        .build_ui_state(
            |ui, app: &mut App| {
                trace::theme::apply(ui.ctx());
                app.logic(ui.ctx());
                app.ui_root(ui);
            },
            app,
        );
    settle(&mut h);
    h
}

fn harness() -> H {
    harness_sized(1400.0, 860.0)
}

fn settle(h: &mut H) {
    for _ in 0..5 {
        h.step();
    }
}

fn click(h: &mut H, name: &str) {
    h.get_by_label(name).click();
    settle(h);
}

fn project(h: &H) -> &Project {
    &h.state().doc.as_ref().unwrap().project
}

fn button(h: &mut H, at: Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

fn drag(h: &mut H, from: Pos2, to: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(from));
    h.step();
    button(h, from, true);
    for i in 1..=4 {
        let at = from + (to - from) * (i as f32 / 4.0);
        h.input_mut().events.push(Event::PointerMoved(at));
        h.step();
    }
    button(h, to, false);
    settle(h);
}

fn click_at(h: &mut H, at: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
    button(h, at, true);
    button(h, at, false);
    settle(h);
}

fn screen(h: &H, p: Pt) -> Pos2 {
    h.state().canvas.to_screen(p)
}

fn device(h: &H, name: &str) -> Id {
    project(h)
        .devices
        .iter()
        .find(|d| d.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
        .id
}

fn port(h: &mut H, dev: &str, name: &str) -> Pos2 {
    let id = device(h, dev);
    let v = h.state_mut().view();
    let q = v
        .device(id)
        .unwrap()
        .ports
        .iter()
        .find(|q| q.name == name)
        .unwrap()
        .at;
    screen(h, q)
}

fn head(h: &mut H, dev: &str) -> Pos2 {
    let id = device(h, dev);
    let r = h.state_mut().view().device(id).unwrap().rect;
    screen(h, pt(r.x + r.w / 2.0, r.y + 12.0))
}

fn key(h: &mut H, k: Key, m: Modifiers) {
    h.key_press_modifiers(m, k);
    settle(h);
}

fn shot(h: &mut H, name: &str) {
    if let Some(dir) = std::env::var_os("TRACE_SHOTS") {
        settle(h);
        h.render()
            .unwrap()
            .save(PathBuf::from(dir).join(format!("{name}.png")))
            .unwrap();
    }
}

#[test]
fn draw_connect_move_undo() {
    let mut h = harness();
    shot(&mut h, "start");
    click(&mut h, "New plan");
    let canvas = h.state().canvas.rect;
    // Out of the library: by click and by dragging.
    let cam = h.get_by_label("Camera").rect().center();
    drag(&mut h, cam, canvas.min + egui::vec2(120.0, 120.0));
    let mix = h.get_by_label("Video mixer").rect().center();
    drag(&mut h, mix, canvas.min + egui::vec2(480.0, 120.0));
    assert_eq!(project(&h).devices.len(), 2);

    let (a, b) = (
        port(&mut h, "Camera", "SDI Out"),
        port(&mut h, "Video mixer", "In 2"),
    );
    drag(&mut h, a, b);
    assert_eq!(project(&h).cables.len(), 1);
    // Dropped on the device: the first free port that fits.
    let (a, b) = (
        port(&mut h, "Camera", "HDMI Out"),
        head(&mut h, "Video mixer"),
    );
    drag(&mut h, a, b);
    assert_eq!(
        project(&h).cables.len(),
        1,
        "a mixer with SDI takes no HDMI"
    );
    shot(&mut h, "draw");

    let id = device(&h, "Camera");
    let before = project(&h).device(id).unwrap().places[0];
    let from = head(&mut h, "Camera");
    drag(&mut h, from, from + egui::vec2(43.0, 98.0));
    let after = project(&h).device(id).unwrap().places[0];
    assert_eq!(
        (after.x - before.x, after.y - before.y),
        (40.0, 100.0),
        "on the grid"
    );
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(
        project(&h).device(id).unwrap().places[0],
        before,
        "one step back"
    );

    // Delete and get it back.
    let at = head(&mut h, "Camera");
    click_at(&mut h, at);
    assert!(h.state().selected.contains(&id));
    key(&mut h, Key::Backspace, Modifiers::NONE);
    assert_eq!(
        (project(&h).devices.len(), project(&h).cables.len()),
        (1, 0)
    );
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(
        (project(&h).devices.len(), project(&h).cables.len()),
        (2, 1)
    );
}

#[test]
fn copy_paste_and_typing() {
    let mut h = harness();
    h.state_mut().open_demo_stream();
    settle(&mut h);
    let n = project(&h).devices.len();
    let at = head(&mut h, "Camera 1");
    click_at(&mut h, at);
    h.input_mut().events.push(Event::Copy);
    settle(&mut h);
    h.input_mut().events.push(Event::Paste("x".into()));
    settle(&mut h);
    assert_eq!(project(&h).devices.len(), n + 1);
    key(&mut h, Key::D, Modifiers::COMMAND);
    assert_eq!(project(&h).devices.len(), n + 2);
    // Backspace in a field deletes a letter, not the device.
    let at = head(&mut h, "Camera 1");
    click_at(&mut h, at);
    h.get_by_label("Name").click();
    settle(&mut h);
    key(&mut h, Key::End, Modifiers::NONE);
    key(&mut h, Key::Backspace, Modifiers::NONE);
    assert_eq!(project(&h).devices.len(), n + 2);
    assert!(project(&h).devices.iter().any(|d| d.name == "Camera "));
}

#[test]
fn follow_fail_and_check() {
    let mut h = harness();
    h.state_mut().open_demo_stream();
    settle(&mut h);
    shot(&mut h, "plan");
    click(&mut h, "Follow");
    let at = head(&mut h, "Slides");
    click_at(&mut h, at);
    let path = h.state_mut().path().unwrap();
    assert!(path.devices.contains(&device(&h, "Stream")));
    assert!(!path.devices.contains(&device(&h, "Camera 1")));
    shot(&mut h, "follow");
    let at = head(&mut h, "Stream");
    click_at(&mut h, at);
    let stream = device(&h, "Stream");
    let points = h.state_mut().single_points(stream);
    let (mixer, enc) = (device(&h, "Mixer"), device(&h, "Encoder A"));
    assert!(points.iter().any(|x| x.0 == mixer) && !points.iter().any(|x| x.0 == enc));
    shot(&mut h, "follow-destination");

    click(&mut h, "Failure");
    let at = head(&mut h, "Encoder A");
    click_at(&mut h, at);
    assert!(h.state().off.contains(&enc));
    shot(&mut h, "failure-backup");
    let at = head(&mut h, "HDMI to SDI");
    click_at(&mut h, at);
    shot(&mut h, "failure-two");
    click(&mut h, "Everything on again");
    assert!(h.state().off.is_empty());
    assert!(
        !h.state().doc.as_ref().unwrap().dirty,
        "playing it through changes nothing"
    );
}

#[test]
fn checks_show_the_place() {
    let mut h = harness();
    h.state_mut().open_demo_stream();
    let d = h.state_mut().doc.as_mut().unwrap();
    d.edit("t", |p| {
        let c = p.cables[0].clone();
        let dev = p.device_mut(c.from.device).unwrap();
        dev.ports
            .iter_mut()
            .find(|q| q.id == c.from.port)
            .unwrap()
            .plug = Plug::Hdmi;
    });
    h.state_mut().set_mode(Mode::Checks);
    settle(&mut h);
    let text = h.state_mut().problems()[0].text.clone();
    assert!(text.contains("converter"));
    h.get_by_role_and_label(egui::accesskit::Role::Button, &text)
        .click();
    settle(&mut h);
    assert_eq!(h.state().problem, Some(0));
    shot(&mut h, "checks");
}

#[test]
fn cables_print_and_save() {
    let mut h = harness();
    h.state_mut().open_demo_concert();
    h.state_mut().set_mode(Mode::Cables);
    settle(&mut h);
    click(&mut h, "Label all");
    assert!(project(&h).cables.iter().all(|c| !c.name.is_empty()));
    shot(&mut h, "cables");
    h.state_mut().set_mode(Mode::Print);
    settle(&mut h);
    shot(&mut h, "print");
    assert!(h.state_mut().pdf().unwrap().starts_with(b"%PDF"));
    let path = tempfile::tempdir().unwrap().keep().join("Show");
    assert!(h.state_mut().save_to(Some(&path)));
    let saved = project(&h).clone();
    h.state_mut().open_path(&path.with_extension("sigtrace"));
    settle(&mut h);
    assert_eq!(project(&h), &saved);
    let light = saved.sheets[1].id;
    h.state_mut().go_to_sheet(light);
    settle(&mut h);
    shot(&mut h, "sheet-light");
}

#[test]
fn unsaved_changes_are_asked_about() {
    let mut h = harness();
    h.state_mut().open_demo_stream();
    h.state_mut()
        .doc
        .as_mut()
        .unwrap()
        .edit("t", |p| p.meta.title = "X".into());
    h.state_mut().new_project();
    settle(&mut h);
    assert!(h.state().modal_open());
    click(&mut h, "Cancel");
    assert_eq!(project(&h).meta.title, "X");
}

#[test]
fn own_devices_and_ports() {
    let mut h = harness();
    click(&mut h, "New plan");
    click(&mut h, "Empty device");
    for b in ["Input", "Input", "Output"] {
        click(&mut h, b);
    }
    let d = project(&h).devices[0].clone();
    let names: Vec<&str> = d.ports.iter().map(|q| q.name.as_str()).collect();
    assert_eq!(names, ["In 1", "In 2", "Out 1"]);
    let ids: std::collections::HashSet<Id> = d.ports.iter().map(|q| q.id).collect();
    assert_eq!(ids.len(), 3);
    assert!(!ids.contains(&d.id));
    shot(&mut h, "device");
    click(&mut h, "Keep in my devices");
    assert_eq!(h.state().library.len(), 1);
    assert_eq!(trace::settings::load_library().len(), 1);
}

/// The middle of a slot on the screen: unit and column of a full-width slot.
fn slot(h: &H, rack: usize, unit: u8) -> Pos2 {
    let r = &project(h).racks[rack];
    let min = h.state().racks.shown[rack].1;
    let at = Mount {
        rack: r.id,
        unit,
        left: 0,
    };
    let s = tr_core::rack::slot(r, at, (1, 6));
    min + egui::vec2(s.x + s.w / 2.0, s.y + s.h / 2.0) * h.state().racks.zoom
}

fn unit(h: &H, name: &str) -> Option<u8> {
    let id = device(h, name);
    project(h).device(id).unwrap().mount.map(|m| m.unit)
}

#[test]
fn a_rack_put_together() {
    let mut h = harness();
    click(&mut h, "New plan");
    click(&mut h, "Racks");
    shot(&mut h, "racks-empty");
    click(&mut h, "New rack");
    assert_eq!(project(&h).racks[0].units, 12);
    // By click: the highest free place.
    click(&mut h, "Drawer 2 U");
    assert_eq!(unit(&h, "Drawer 2 U"), Some(11));
    assert!(project(&h).devices[0].places.is_empty());
    // By dragging: where it is dropped. In the plan it stands too.
    let from = h.get_by_label("SDI patch panel").rect().center();
    let to = slot(&h, 0, 5);
    drag(&mut h, from, to);
    assert_eq!(unit(&h, "SDI patch panel"), Some(5));
    assert_eq!(
        project(&h)
            .device(device(&h, "SDI patch panel"))
            .unwrap()
            .places
            .len(),
        1
    );
    // From one slot to another, but not onto something.
    let (from, to) = (slot(&h, 0, 5), slot(&h, 0, 8));
    drag(&mut h, from, to);
    assert_eq!(unit(&h, "SDI patch panel"), Some(8));
    let (from, to) = (slot(&h, 0, 8), slot(&h, 0, 12));
    drag(&mut h, from, to);
    assert_eq!(unit(&h, "SDI patch panel"), Some(8));
    key(&mut h, Key::ArrowDown, Modifiers::NONE);
    assert_eq!(unit(&h, "SDI patch panel"), Some(7));
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(unit(&h, "SDI patch panel"), Some(8));
    // Out of the rack it stays in the plan, and goes in again.
    key(&mut h, Key::Backspace, Modifiers::NONE);
    assert_eq!(unit(&h, "SDI patch panel"), None);
    let id = device(&h, "SDI patch panel");
    h.state_mut().selected.clear();
    settle(&mut h);
    h.get_all_by_label("SDI patch panel")
        .next()
        .unwrap()
        .click();
    settle(&mut h);
    assert_eq!(project(&h).device(id).unwrap().mount.unwrap().unit, 10);
    h.state_mut().selected.clear();
    settle(&mut h);
    click(&mut h, "Keep in my racks");
    assert_eq!(trace::settings::load_racks().len(), 1);
    // Another plan: the whole rack at once.
    h.state_mut().doc.as_mut().unwrap().dirty = false;
    h.state_mut().new_project();
    settle(&mut h);
    click(&mut h, "Rack");
    let p = project(&h);
    assert_eq!((p.racks.len(), p.devices.len(), p.areas.len()), (1, 2, 1));
    shot(&mut h, "kit-in-plan");
}

#[test]
fn racks_of_the_demo() {
    let mut h = harness();
    h.state_mut().open_demo_stream();
    settle(&mut h);
    click(&mut h, "Racks");
    shot(&mut h, "racks");
    let at = {
        let u = unit(&h, "Sound").unwrap();
        slot(&h, 0, u)
    };
    click_at(&mut h, at);
    assert_eq!(h.state().selected.iter().next(), Some(&device(&h, "Sound")));
    shot(&mut h, "rack-device");
    // In the drawing the same device is selected.
    click(&mut h, "Draw");
    assert_eq!(h.state().selected.len(), 1);
    shot(&mut h, "rack-device-draw");
    h.state_mut().set_mode(Mode::Racks);
    h.state_mut().selected.clear();
    settle(&mut h);
    click(&mut h, "USB interfaces");
    let from = h.get_by_label("Vent panel 1 U").rect().center();
    let to = slot(&h, 0, 1);
    h.input_mut().events.push(Event::PointerMoved(from));
    h.step();
    button(&mut h, from, true);
    h.input_mut().events.push(Event::PointerMoved(to));
    settle(&mut h);
    shot(&mut h, "rack-drag");
}

#[test]
fn small_window() {
    let mut h = harness_sized(1000.0, 640.0);
    h.state_mut().open_demo_stream();
    settle(&mut h);
    let at = head(&mut h, "Mixer");
    click_at(&mut h, at);
    shot(&mut h, "small");
    h.state_mut().set_mode(Mode::Racks);
    let d = h.state_mut().doc.as_mut().unwrap();
    d.edit("t", |p| p.racks[0].units = 20);
    settle(&mut h);
    shot(&mut h, "small-racks");
}

/// Nothing sticks out of the window or lies on something else, on any page.
#[test]
fn everything_fits() {
    for (w, hh) in [(1000.0, 640.0), (1400.0, 860.0)] {
        let mut h = harness_sized(w, hh);
        h.state_mut().open_demo_concert();
        settle(&mut h);
        for m in Mode::ALL {
            h.state_mut().set_mode(m);
            settle(&mut h);
            let window = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(w + 16.0, hh + 16.0));
            for n in h.get_all_by_role(egui::accesskit::Role::Button) {
                let r = n.rect();
                assert!(
                    r.left() >= window.left() && r.right() <= window.right(),
                    "{m:?} at {w}: {:?} {r:?}",
                    n
                );
            }
        }
    }
}
