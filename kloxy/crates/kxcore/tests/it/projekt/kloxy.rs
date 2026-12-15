//! Converting the open project into the kloxy format, and opening the result.

use kxcore::{exec, Workspace};

#[test]
fn the_project_is_converted_next_to_itself_and_never_over_an_existing_one() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("tokloxy");
    // the conversion reads the EWF session
    let mut w = super::ewf_store(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let (dir, msg) = kxcore::kloxy::convert(&mut w).expect("converted");
    assert_eq!(dir, p.path().with_extension("kxs"));
    assert!(msg.contains("In kloxy umgewandelt"), "{msg}");
    let back = kxkxp::Folder::open(&dir).expect("a kloxy schematic");
    assert_eq!(back.data.project.sheets.len(), w.doc.page_nums().len());
    let again = exec(&mut w, "file.tokloxy");
    assert!(!again.ok && again.message.contains("gibt es schon"), "{}", again.message);
    // the result opens as the app opens a schematic
    let mut k = Workspace::open(&dir);
    kxcore::plc::on_open(&mut k);
    assert!(k.info().error.is_none() && k.doc.kloxy.is_some(), "{:?}", k.info().error);
    assert_eq!(k.info().pages.len(), back.data.project.sheets.len());
}

/// What the page list shows of a page: number, title, paper, kind, columns.
type PageRow = (i64, String, [f64; 4], &'static str, Option<[f64; 3]>);

fn pages(w: &Workspace) -> Vec<PageRow> {
    w.info().pages.into_iter().map(|p| (p.num, p.title, p.paper, p.kind, p.columns)).collect()
}

#[test]
fn a_converted_project_opens_with_the_pages_drawings_and_model_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-open");
    let mut ewf = super::ewf_store(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.is_open() && k.doc.session.is_none() && k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    assert_eq!(pages(&k), pages(&ewf));
    for num in ewf.doc.page_nums() {
        let (a, b) = (ewf.doc.model(num).expect("model"), k.doc.model(num).expect("model"));
        assert_eq!((&a.order, &a.what), (&b.order, &b.what), "the elements of sheet {num}");
        let drawn = |items: &[kxmodel::draw::Item]| items.iter().map(|i| i.obj).collect::<Vec<_>>();
        let (da, db) = (ewf.doc.page_items(num), k.doc.page_items(num));
        assert_eq!(drawn(&da), drawn(&db), "the draw list of sheet {num}");
        assert_eq!(ewf.doc.header(num), k.doc.header(num), "the head of sheet {num}");
        let (pa, pb) = (ewf.doc.page_bytes(num).0, k.doc.page_bytes(num).0);
        assert_eq!(pa[..4 + 8 * 11], pb[..4 + 8 * 11], "the head of the picture of sheet {num}");
        let device = b.devices.first().map(|d| d.symbol);
        assert_eq!(device.map(|d| k.doc.selectable(num)(d)), device.map(|d| ewf.doc.selectable(num)(d)));
    }
    // a command without its argument says so; view commands work
    k.select_ids(102, [k.doc.model(102).unwrap().devices[0].symbol]);
    let r = exec(&mut k, "sheet.template");
    assert!(!r.ok && r.message == "Kein Ziel angegeben.", "{}", r.message);
    assert!(exec(&mut k, "view.grid").ok);
}

fn ev(kind: &str, page: i64, at: [f64; 2]) -> kxcore::InputEv {
    kxcore::InputEv { kind: kind.into(), page, x: at[0], y: at[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

#[test]
fn clicks_and_frames_select_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-select");
    let mut ewf = super::ewf_store(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    let mut selected = 0;
    for num in ewf.doc.page_nums() {
        let m = ewf.doc.model(num).unwrap();
        let spots: Vec<[f64; 2]> = m.devices.iter().filter_map(|d| d.pins.first()).map(|p| p.at).take(6).collect();
        for at in spots {
            for w in [&mut ewf, &mut k] {
                w.input(ev("move", num, at));
                w.input(ev("down", num, at));
                w.input(ev("up", num, at));
            }
            let (a, b) = (ewf.input(ev("move", num, at)), k.input(ev("move", num, at)));
            assert_eq!(a.hover, b.hover, "the hover at {at:?} on sheet {num}");
            assert_eq!(ewf.sel_ids(), k.sel_ids(), "a click at {at:?} on sheet {num}");
            selected += usize::from(!k.sel_ids().is_empty());
        }
        let paper = ewf.doc.header(num).unwrap().paper;
        for w in [&mut ewf, &mut k] {
            w.input(ev("down", num, [paper[0] + 1.0, paper[1] + 1.0]));
            w.input(ev("move", num, [paper[0] + paper[2] / 2.0, paper[1] + paper[3] / 2.0]));
            w.input(ev("up", num, [paper[0] + paper[2] / 2.0, paper[1] + paper[3] / 2.0]));
        }
        assert_eq!(ewf.sel_ids(), k.sel_ids(), "a frame over a quarter of sheet {num}");
    }
    assert!(selected > 20, "clicks hit something: {selected}");
}

/// Pins of every device on the sheet, by element, rounded to what EWF keeps.
fn pins(w: &Workspace, num: i64) -> Vec<(kxmodel::ElementId, [i64; 2])> {
    let m = w.doc.model(num).unwrap();
    m.devices.iter().flat_map(|d| d.pins.iter()).map(|p| (p.id, [(p.at[0] * 100.0).round() as i64, (p.at[1] * 100.0).round() as i64])).collect()
}

/// A device with two pins on a sheet `keep` takes, that EWF lets turn without breaking a rule: the sheet and its parts.
fn turnable(ewf: &mut Workspace, keep: impl Fn(&kxmodel::Sheet) -> bool) -> (i64, Vec<kxmodel::ElementId>) {
    let sheets: Vec<(i64, std::sync::Arc<kxmodel::Sheet>)> = ewf.doc.page_nums().into_iter().filter_map(|n| ewf.doc.model(n).filter(|m| keep(m)).map(|m| (n, m))).collect();
    let mut turns = |num: i64, d: &kxmodel::Placement| {
        ewf.select_ids(num, d.members.iter().copied());
        exec(ewf, "mod.rotate").ok && exec(ewf, "edit.undo").ok
    };
    sheets.iter().find_map(|(n, m)| m.devices.iter().filter(|d| d.pins.len() > 1).find(|d| turns(*n, d)).map(|d| (*n, d.members.clone()))).expect("a device that turns")
}

/// What both stores must agree on after a step: drawing order, pins, free texts.
type State = (Vec<kxmodel::ElementId>, Vec<(kxmodel::ElementId, [i64; 2])>, Vec<String>);

fn state(w: &Workspace, num: i64) -> State {
    let m = w.doc.model(num).unwrap();
    (m.order.clone(), pins(w, num), m.texts.iter().map(|t| t.text.clone()).collect())
}

#[test]
fn turning_ordering_texts_and_deleting_work_on_a_kloxy_schematic_as_on_its_original_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-edit");
    let mut ewf = super::ewf_store(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    let (num, device) = turnable(&mut ewf, |m| !m.texts.is_empty());
    let start = state(&k, num);
    assert_eq!(start, state(&ewf, num));
    let m = k.doc.model(num).unwrap();
    let text = m.texts[0].id;
    let steps: [(&str, Vec<kxmodel::ElementId>, Option<String>); 5] = [
        ("mod.rotate", device.clone(), None),
        ("mod.mirror", device.clone(), None),
        ("mod.back", device.clone(), None),
        ("text.set", vec![text], Some(format!("{}\nGeändert", text.as_u32()))),
        ("mod.delete", device.clone(), None),
    ];
    for (cmd, sel, arg) in &steps {
        for w in [&mut ewf, &mut k] {
            w.select_ids(num, sel.iter().copied());
            let r = kxcore::exec_arg(w, cmd, arg.as_deref());
            assert!(r.ok, "{cmd}: {}", r.message);
        }
        assert_eq!(state(&k, num), state(&ewf, num), "after {cmd}");
        assert_ne!(state(&k, num), start, "{cmd} changed the sheet");
    }
    assert!(k.doc.model(num).unwrap().pos_of(device[0]).is_none(), "the device is deleted");
    for _ in &steps {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(state(&k, num), start, "undo brings every step back");
    assert!(!exec(&mut k, "edit.undo").ok, "nothing more to undo");
    for _ in &steps {
        assert!(exec(&mut k, "edit.redo").ok);
    }
    assert_eq!(state(&k, num), state(&ewf, num), "redo does every step again");
}

#[test]
fn a_kloxy_schematic_saves_its_edits_and_opens_with_them_again() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-save");
    let mut ewf = super::ewf_store(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let dir = p.path().with_extension("kxs");
    let mut k = Workspace::open(&dir);
    let (num, device) = turnable(&mut ewf, |_| true);
    assert!(!k.flags().dirty && !k.flags().can_undo);
    k.select_ids(num, device.iter().copied());
    assert!(exec(&mut k, "mod.rotate").ok);
    assert!(k.flags().dirty && k.flags().can_undo);
    let r = exec(&mut k, "file.save");
    assert!(r.ok, "{}", r.message);
    assert!(!k.flags().dirty, "saved");
    assert!(k.flags().can_undo, "the undo history stays");
    let edited = state(&k, num);
    let again = Workspace::open(&dir);
    assert_eq!(state(&again, num), edited, "opened again with the turn");
    assert_ne!(state(&ewf, num), edited, "the turn changed the sheet");
}

#[test]
fn a_turn_that_joins_two_nets_is_refused_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-rules");
    let mut ewf = super::ewf_store(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    let refused = |w: &mut Workspace, num: i64, d: &kxmodel::Placement| {
        w.select_ids(num, d.members.iter().copied());
        let r = exec(w, "mod.rotate");
        (!r.ok).then_some(r.message)
    };
    let sheets: Vec<(i64, std::sync::Arc<kxmodel::Sheet>)> = ewf.doc.page_nums().into_iter().filter_map(|n| ewf.doc.model(n).map(|m| (n, m))).collect();
    let (num, device, message) = sheets
        .iter()
        .find_map(|(n, m)| m.devices.iter().find_map(|d| refused(&mut ewf, *n, d).filter(|t| t.contains("verbände")).map(|t| (*n, d.clone(), t))))
        .expect("a turn EWF refuses because it joins two nets");
    let start = state(&k, num);
    let r = refused(&mut k, num, &device).expect("refused on kloxy too");
    assert_eq!(r, message);
    assert_eq!(state(&k, num), start, "the turn is taken back");
    assert!(!k.flags().can_undo && !k.flags().dirty, "no step is left");
}

/// Wire ends of the sheet, by element, rounded to what EWF keeps.
fn wires(w: &Workspace, num: i64) -> Vec<(kxmodel::ElementId, [i64; 4])> {
    let m = w.doc.model(num).unwrap();
    let r = |v: f64| (v * 100.0).round() as i64;
    m.wires.iter().map(|x| (x.id, [r(x.a[0]), r(x.a[1]), r(x.b[0]), r(x.b[1])])).collect()
}

#[test]
fn dragging_a_device_moves_it_and_its_wires_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-drag");
    let mut ewf = super::ewf_store(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    let drag = |w: &mut Workspace, num: i64, from: [f64; 2], by: [f64; 2]| {
        let to = [from[0] + by[0], from[1] + by[1]];
        for e in [ev("move", num, from), ev("down", num, from), ev("move", num, to), ev("up", num, to)] {
            w.input(e);
        }
    };
    // what differs between the stores: pins and wire ends only one of them has
    let differ = |k: &Workspace, ewf: &Workspace, num: i64| {
        let (a, b) = ((pins(k, num), wires(k, num)), (pins(ewf, num), wires(ewf, num)));
        let pins: Vec<_> = a.0.iter().filter(|x| !b.0.contains(x)).chain(b.0.iter().filter(|x| !a.0.contains(x))).cloned().collect();
        let wires: Vec<_> = a.1.iter().filter(|x| !b.1.contains(x)).chain(b.1.iter().filter(|x| !a.1.contains(x))).cloned().collect();
        (pins, wires)
    };
    let mut dragged = 0;
    for num in ewf.doc.page_nums() {
        let m = ewf.doc.model(num).unwrap();
        if m.wires.is_empty() {
            continue;
        }
        for d in m.devices.iter().filter(|d| d.pins.len() > 1).take(8) {
            // the middle of the device, away from the wire ends at its pins
            let Some(e) = m.extent(d.symbol) else { continue };
            let at = [(e[0] + e[2]) / 2.0, (e[1] + e[3]) / 2.0];
            // the first way the rules let it go; a refused drag must be refused on both stores
            for by in [[0.0, 40.0], [0.0, -40.0], [40.0, 0.0], [-40.0, 0.0]] {
                let before = state(&ewf, num);
                drag(&mut ewf, num, at, by);
                drag(&mut k, num, at, by);
                assert_eq!(differ(&k, &ewf, num), (vec![], vec![]), "dragging {} by {by:?} on sheet {num}", d.tag());
                assert_eq!(state(&k, num), state(&ewf, num));
                if state(&ewf, num) != before {
                    dragged += 1;
                    break;
                }
            }
        }
    }
    assert!(dragged >= 5, "drags that moved something: {dragged}");
    assert!(k.flags().can_undo && exec(&mut k, "edit.undo").ok);
}

/// The wires and dots of the sheet by place only, sorted: after an undo EWF gives the id of a taken back piece again,
/// kloxy does not.
fn drawn(w: &Workspace, num: i64) -> (Vec<[i64; 4]>, Vec<[i64; 2]>) {
    let m = w.doc.model(num).unwrap();
    let r = |v: f64| (v * 100.0).round() as i64;
    let mut lines: Vec<[i64; 4]> = m.wires.iter().map(|x| [r(x.a[0]), r(x.a[1]), r(x.b[0]), r(x.b[1])]).collect();
    let mut dots: Vec<[i64; 2]> = m.junctions.iter().map(|j| [r(j.at[0]), r(j.at[1])]).collect();
    lines.sort();
    dots.sort();
    (lines, dots)
}

/// Grips on wires: shifting a piece, dragging a free end, inserting a bend give the same wires on a kloxy schematic as on
/// its original, each one undo step.
#[test]
fn wire_grips_edit_wires_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-grips");
    let input = |w: &mut Workspace, num: i64, steps: &[(&str, [f64; 2])]| {
        for (kind, at) in steps {
            w.input(ev(kind, num, *at));
        }
    };
    let (mut shifted, mut ends, mut bends) = (0, 0, 0);
    for num in ewf.doc.page_nums() {
        let m = ewf.doc.model(num).unwrap();
        let long: Vec<(kxmodel::ElementId, [f64; 2], [f64; 2])> = m
            .wires
            .iter()
            .filter(|w| ((w.a[0] - w.b[0]).abs() < 0.01) != ((w.a[1] - w.b[1]).abs() < 0.01) && (w.a[0] - w.b[0]).hypot(w.a[1] - w.b[1]) > 80.0)
            .map(|w| (w.id, w.a, w.b))
            .take(3)
            .collect();
        for (id, a, b) in long {
            let vertical = (a[0] - b[0]).abs() < 0.01;
            let off = if vertical { [20.0, 0.0] } else { [0.0, 20.0] };
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let moved = [mid[0] + off[0], mid[1] + off[1]];
            // a drag at the middle of a piece shifts it
            let before = drawn(&k, num);
            for w in [&mut ewf, &mut k] {
                input(w, num, &[("move", mid), ("down", mid), ("move", moved), ("up", moved)]);
            }
            assert_eq!(drawn(&k, num), drawn(&ewf, num), "shifting {id:?} on sheet {num}");
            if drawn(&k, num) != before {
                shifted += 1;
                assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
                assert_eq!(drawn(&k, num), drawn(&ewf, num), "undo takes the shift back");
            }
            // a free end follows the pointer
            if let Some(end) = (0..2).find(|e| k.doc.fabric(num).is_some_and(|f| f.end_free(id, *e))) {
                let p = if end == 0 { a } else { b };
                let to = [p[0] + off[0], p[1] + off[1]];
                for w in [&mut ewf, &mut k] {
                    input(w, num, &[("move", mid), ("down", mid), ("up", mid), ("move", p), ("down", p), ("move", to), ("up", to)]);
                }
                assert_eq!(drawn(&k, num), drawn(&ewf, num), "dragging the end {end} of {id:?} on sheet {num}");
                ends += usize::from(drawn(&k, num) != before);
                exec(&mut k, "edit.undo");
                exec(&mut ewf, "edit.undo");
            }
            // a double click inserts a bend, a double click on it flips it
            let third = [a[0] + (b[0] - a[0]) / 3.0, a[1] + (b[1] - a[1]) / 3.0];
            for w in [&mut ewf, &mut k] {
                input(w, num, &[("move", third), ("double", third)]);
            }
            assert_eq!(drawn(&k, num), drawn(&ewf, num), "a bend in {id:?} on sheet {num}");
            if drawn(&k, num) != before {
                bends += 1;
                assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
                assert_eq!(drawn(&k, num), drawn(&ewf, num), "undo takes the bend back");
            }
        }
    }
    assert!(shifted >= 3 && bends >= 3 && ends >= 1, "shifted {shifted}, ends {ends}, bends {bends}");
}

/// The terminal tool sets terminals into wires on a kloxy schematic as on its original, a strip of its own with Shift.
#[test]
fn the_terminal_tool_sets_terminals_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-terminals", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    let spots: Vec<[f64; 2]> = m.wires.iter().filter(|w| (w.a[0] - w.b[0]).abs() < 0.01 && (w.a[1] - w.b[1]).abs() > 60.0).map(|w| [w.a[0], (w.a[1] + w.b[1]) / 2.0]).take(3).collect();
    assert_eq!(spots.len(), 3, "vertical wires on sheet {num}");
    let start = tags(&k, num);
    for (i, at) in spots.iter().enumerate() {
        for w in [&mut ewf, &mut k] {
            let r = exec(w, "tool.terminal");
            assert!(r.ok, "{}", r.message);
            let e = |kind: &str| kxcore::InputEv { shift: i == 2, ..ev(kind, num, *at) };
            w.input(e("move"));
            w.input(e("down"));
            exec(w, "tool.select");
        }
        assert_eq!(apart(&k, &ewf, num), Apart::default(), "a terminal at {at:?}");
    }
    assert!(tags(&k, num).len() > start.len(), "terminals set");
    for _ in &spots {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(tags(&k, num), start);
}

/// Loose part symbols of sheet `num`: their symbols and the devices they show (none while loose).
fn loose_parts(w: &Workspace, num: i64) -> Vec<(kxmodel::ElementId, Option<kxmodel::DeviceId>)> {
    let devs = w.doc.book().unwrap().devices();
    let m = w.doc.model(num).unwrap();
    let parts = m.devices.iter().filter(|d| d.role == kxmodel::Role::Part);
    parts.filter_map(|d| Some((d.symbol, devs.device_of(d.placement?).map(|x| x.id)))).collect()
}

/// Linking the loose terminals of a sheet to their strip is one undo step on a kloxy schematic as on its original.
#[test]
fn linking_symbols_to_a_device_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-link");
    let num = 101;
    let before = loose_parts(&k, num);
    assert_eq!(before, loose_parts(&ewf, num));
    let terms: Vec<kxmodel::ElementId> = before.iter().filter(|x| x.1.is_none()).map(|x| x.0).collect();
    assert!(!terms.is_empty(), "loose terminals on sheet {num}");
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, terms.clone());
        let r = kxcore::exec_arg(w, "dev.link", Some("geraet=-101X1"));
        assert!(r.ok && r.message.contains("-101X1"), "{}", r.message);
    }
    let after = loose_parts(&k, num);
    assert_eq!(after, loose_parts(&ewf, num));
    assert!(after.iter().all(|x| x.1.is_some()), "all linked: {after:?}");
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(loose_parts(&k, num), before, "one undo step takes the links back");
}

/// Copy, paste and cut work on a kloxy schematic as on its original, each paste and cut one undo step; a clip from the
/// other format is refused.
#[test]
fn copy_paste_and_cut_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-clip");
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    let picked: Vec<kxmodel::ElementId> = m.devices.iter().map(|d| d.id).take(4).chain(m.wires.iter().map(|w| w.id).take(6)).collect();
    let start = tags(&k, num);
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, picked.clone());
        assert!(exec(w, "edit.copy").ok);
        let r = kxcore::exec_arg(w, "edit.paste", Some(&format!("seite={num}")));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same paste");
    assert_eq!(k.sel_ids(), ewf.sel_ids(), "the copy is selected");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
        assert_eq!(tags(w, num), start, "one undo step takes the paste back");
    }

    for w in [&mut ewf, &mut k] {
        w.select_ids(num, picked.clone());
        let r = exec(w, "edit.cut");
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same cut");
}

/// The line tool draws wires by mouse on a kloxy schematic as on its original: a branch from a wire, a typed length,
/// Backspace takes back the last piece, each piece one undo step.
#[test]
fn the_line_tool_draws_wires_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-line");
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    let w0 = m.wires.iter().find(|w| (w.a[0] - w.b[0]).abs() < 0.01 && (w.a[1] - w.b[1]).abs() > 60.0).expect("a long vertical wire");
    let start = [w0.a[0], ((w0.a[1] + w0.b[1]) / 2.0).round()];
    let before = drawn(&k, num);
    assert_eq!(before, drawn(&ewf, num));
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "tool.line").ok);
        for at in [start, [start[0] + 40.0, start[1]], [start[0] + 40.0, start[1] + 40.0], [start[0] + 80.0, start[1] + 40.0]] {
            w.input(ev("move", num, at));
            w.input(ev("down", num, at));
        }
        // Backspace takes back the last piece, a typed length draws one
        w.input(ev("back", num, [0.0, 0.0]));
        w.input(ev("move", num, [start[0] + 40.0, start[1] + 90.0]));
        for d in [2.0, 0.0] {
            w.input(ev("digit", num, [d, 0.0]));
        }
        w.input(ev("finish", num, [0.0, 0.0]));
        w.input(ev("cancel", num, [0.0, 0.0]));
    }
    let after = drawn(&k, num);
    assert_eq!(after, drawn(&ewf, num), "the same wires and junctions");
    assert!(after.0.len() >= before.0.len() + 3 && after.1.len() > before.1.len(), "pieces and a branch dot drawn");
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    for w in [&mut ewf, &mut k] {
        while drawn(w, num) != before {
            assert!(exec(w, "edit.undo").ok, "undo step by step");
        }
    }
}

#[test]
fn a_new_project_from_the_template_opens_the_same_in_either_format() {
    use kxcore::pages::{new_project_as, ProjectFormat};
    let _einst = kxcore::settings::SettingsHere::enter();
    let template = kxtest::Projekt::mehrzweckhalle("new-template");
    let form = kxcore::pages::forms().into_iter().next().expect("a form next to the libraries");
    let dir = template.dir().join("neu");
    std::fs::create_dir_all(&dir).unwrap();
    let ewf = new_project_as("Neu", &dir, template.path(), std::path::Path::new(&form.path), "Deckblatt", ProjectFormat::Ewf).expect("an EWF project");
    let kloxy = new_project_as("Neu", &dir, template.path(), std::path::Path::new(&form.path), "Deckblatt", ProjectFormat::Kloxy).expect("a kloxy schematic");
    assert_eq!((ewf.extension().unwrap(), kloxy.extension().unwrap()), ("ewf".as_ref(), "kxs".as_ref()));
    let (a, b) = (super::ewf_store(&ewf), Workspace::open(&kloxy));
    assert!(a.doc.error.is_none() && b.doc.error.is_none() && b.doc.kloxy.is_some(), "{:?} {:?}", a.doc.error, b.doc.error);
    assert_eq!(pages(&a), pages(&b), "the same first sheet");
    assert_eq!(a.doc.header(1), b.doc.header(1), "the same head data from the template");
    assert!(new_project_as("Neu", &dir, template.path(), std::path::Path::new(&form.path), "x", ProjectFormat::Kloxy).is_err(), "never over an existing one");
    assert_eq!(ProjectFormat::parse(" Kloxy "), Some(ProjectFormat::Kloxy));
    assert_eq!(ProjectFormat::parse("pdf"), None);
}

/// Free texts and figures of the sheet, rounded to 0.01 and sorted.
fn figures(w: &Workspace, num: i64) -> (Vec<(String, [i64; 2])>, Vec<String>) {
    let m = w.doc.model(num).unwrap();
    let r = |v: f64| (v * 100.0).round() as i64;
    let mut texts: Vec<(String, [i64; 2])> = m.texts.iter().map(|t| (t.text.clone(), [r(t.at[0]), r(t.at[1])])).collect();
    let mut shapes: Vec<String> = m.shapes.iter().map(|s| format!("{:?} {:?} {:?}", s.kind, s.bbox.map(|b| b.map(r)), s.points.iter().map(|p| [r(p[0]), r(p[1])]).collect::<Vec<_>>())).collect();
    texts.sort();
    shapes.sort();
    (texts, shapes)
}

/// Points, texts, figures, duplicating and aligning work on a kloxy schematic as on its original, each one undo step.
#[test]
fn drawing_tools_duplicating_and_aligning_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-draw");
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    let w0 = m.wires.iter().find(|w| (w.a[0] - w.b[0]).abs() < 0.01 && (w.a[1] - w.b[1]).abs() > 60.0).expect("a long vertical wire");
    let on_wire = [w0.a[0], ((w0.a[1] + w0.b[1]) / 2.0).round()];
    let paper = ewf.doc.header(num).unwrap().paper;
    let free = [(paper[0] + paper[2] * 0.5).round(), (paper[1] + paper[3] * 0.5).round()];
    let devices: Vec<kxmodel::ElementId> = m.devices.iter().map(|d| d.symbol).take(3).collect();
    let start = (drawn(&k, num), figures(&k, num), tags(&k, num));
    let same = |k: &Workspace, ewf: &Workspace, what: &str| {
        assert_eq!(figures(k, num), figures(ewf, num), "{what}: texts and figures");
        assert_eq!(drawn(k, num), drawn(ewf, num), "{what}: wires and junctions");
        assert_eq!(apart(k, ewf, num), Apart::default(), "{what}");
    };
    let (mut steps, mut refusals) = (0, Vec::new());
    for w in [&mut ewf, &mut k] {
        // a junction on a wire
        assert!(exec(w, "tool.point").ok);
        assert!(w.input(ev("down", num, on_wire)).committed.is_some(), "a point");
        // a text
        assert!(exec(w, "tool.text").ok);
        w.input(ev("down", num, free));
        let r = kxcore::exec_arg(
            w,
            "tool.text.commit",
            Some(
                "10
Hallo",
            ),
        );
        assert!(r.ok, "{}", r.message);
        // a rectangle and a polygon
        let mut drawn_figures = Vec::new();
        for (tool, pts) in [
            ("tool.rect", vec![[free[0], free[1] - 40.0], [free[0] + 60.0, free[1] - 80.0]]),
            ("tool.poly", vec![[free[0] + 80.0, free[1]], [free[0] + 120.0, free[1]], [free[0] + 120.0, free[1] - 40.0]]),
        ] {
            assert!(exec(w, tool).ok);
            for p in &pts {
                w.input(ev("down", num, *p));
            }
            w.input(ev("finish", num, [0.0, 0.0]));
            drawn_figures.extend(w.sel_ids());
        }
        exec(w, "tool.select");
        // a duplicate of three devices; aligning them would join nets and is refused, the two figures align
        w.select_ids(num, devices.clone());
        let r = exec(w, "mod.copy");
        assert!(r.ok, "{}", r.message);
        w.select_ids(num, devices.clone());
        refusals.push(exec(w, "align.top").message);
        w.select_ids(num, drawn_figures);
        let r = exec(w, "align.top");
        assert!(r.ok && r.message.ends_with("1 verschoben."), "{}", r.message);
        steps = 6;
    }
    assert!(refusals[0] == refusals[1] && refusals[0].contains("verschiedenen Netzen"), "{refusals:?}");
    same(&k, &ewf, "drawn, duplicated and aligned");
    let now = figures(&k, num);
    assert!(now.0.len() > start.1 .0.len() && now.1.len() >= start.1 .1.len() + 2, "a text and two figures");
    assert!(tags(&k, num).len() >= start.2.len() + 3, "three devices duplicated");
    for w in [&mut ewf, &mut k] {
        for _ in 0..steps {
            assert!(exec(w, "edit.undo").ok);
        }
        assert_eq!((drawn(w, num), figures(w, num), tags(w, num)), start, "one undo step each");
    }
}

/// What the inspector shows for the selection, as the UI gets it.
fn inspected(w: &mut Workspace) -> serde_json::Value {
    let mut v = serde_json::to_value(kxcore::inspector::inspect_full(w).detail).unwrap();
    // only kloxy has the core of a wire as a field: EWF shows a core by its symbol
    if let Some(wire) = v.pointer_mut("/wire").and_then(|x| x.as_object_mut()) {
        wire.remove("core");
    }
    v
}

/// The inspector shows the same for a device, a wire, a text, a figure and several elements on a kloxy schematic as on
/// its original, and its fields change text, look, size and position the same, each one undo step.
#[test]
fn the_inspector_reads_and_changes_a_kloxy_schematic_as_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    // consecutive tags: a tag set by hand stays (by path the rule would set it back)
    let (mut ewf, mut k, _p) = pair_with("kxs-inspect", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    let device = m.devices.iter().find(|d| !d.tag().is_empty()).expect("a device with a tag");
    let (symbol, tag_field) = (device.symbol, device.text(&kxmodel::Field::Tag).unwrap().id);
    let wire = m.wires[0].id;
    let paper = ewf.doc.header(num).unwrap().paper;
    let free = [(paper[0] + paper[2] * 0.5).round(), (paper[1] + paper[3] * 0.5).round()];
    let mut drawn = Vec::new();
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "tool.text").ok);
        w.input(ev("down", num, free));
        assert!(
            kxcore::exec_arg(
                w,
                "tool.text.commit",
                Some(
                    "10
Hallo"
                )
            )
            .ok
        );
        assert!(exec(w, "tool.rect").ok);
        for p in [[free[0], free[1] - 40.0], [free[0] + 60.0, free[1] - 80.0]] {
            w.input(ev("down", num, p));
        }
        exec(w, "tool.select");
        let text = w.doc.model(num).unwrap().texts.iter().find(|t| t.text == "Hallo").unwrap().id;
        drawn.push((text, w.sel_ids()[0]));
    }
    assert_eq!(drawn[0], drawn[1], "the same ids");
    let (text, rect) = drawn[0];
    let picks: [(&str, Vec<kxmodel::ElementId>); 5] = [("device", vec![symbol]), ("wire", vec![wire]), ("text", vec![text]), ("figure", vec![rect]), ("several", vec![symbol, wire, text, rect])];
    for (what, ids) in &picks {
        let shown: Vec<serde_json::Value> = [&mut ewf, &mut k]
            .into_iter()
            .map(|w| {
                w.select_ids(num, ids.clone());
                inspected(w)
            })
            .collect();
        assert!(!shown[0].is_null(), "{what}: a detail");
        assert_eq!(shown[1], shown[0], "{what}: the same on both");
    }
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, vec![symbol]);
        let r = kxcore::exec_arg(
            w,
            "obj.text",
            Some(&format!(
                "{}
K77",
                tag_field.as_u32()
            )),
        );
        assert!(r.ok && r.message.contains("-K77"), "{}", r.message);
        w.select_ids(num, vec![rect]);
        for (attr, value) in [("lsize", "0.5"), ("lcolor", "&00C00000"), ("fkind", "8")] {
            let r = kxcore::exec_arg(w, "obj.style", Some(&format!("attr={attr};wert={value}")));
            assert!(r.ok, "{attr}: {}", r.message);
        }
        let r = kxcore::exec_arg(w, "obj.size", Some(&format!("obj={};b=80;h=50", rect.as_u32())));
        assert!(r.ok, "{}", r.message);
        w.select_ids(num, vec![text]);
        let r = kxcore::exec_arg(w, "obj.style", Some("attr=tsize;wert=14"));
        assert!(r.ok, "{}", r.message);
        let r = kxcore::exec_arg(w, "obj.pos", Some(&format!("x={};y={}", free[0] + 100.0, free[1])));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same changes");
    for (what, ids) in &picks {
        let shown: Vec<serde_json::Value> = [&mut ewf, &mut k]
            .into_iter()
            .map(|w| {
                w.select_ids(num, ids.clone());
                inspected(w)
            })
            .collect();
        assert_eq!(shown[1], shown[0], "{what} after the changes: the same on both");
    }
    k.select_ids(num, vec![symbol]);
    assert!(inspected(&mut k).to_string().contains("-K77"), "the new tag shows");
    k.select_ids(num, vec![rect]);
    let figure = inspected(&mut k);
    assert!(figure["stroke"]["lcolor"] == "&00C00000" && figure["rect"][1][2] == 80.0, "{figure}");
    for _ in 0..7 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    k.select_ids(num, vec![symbol]);
    assert!(!inspected(&mut k).to_string().contains("K77"), "undone");
}

/// Tags of the devices of the sheet, in drawing order.
fn tags(w: &Workspace, num: i64) -> Vec<String> {
    w.doc.model(num).unwrap().devices.iter().map(|d| d.tag().to_string()).collect()
}

/// What only the first and only the second of two lists has.
type OnlyIn<T> = (Vec<T>, Vec<T>);

/// What only one of two workspaces has on a sheet: kloxy first, then EWF.
#[derive(Debug, Default, PartialEq)]
struct Apart {
    order: OnlyIn<kxmodel::ElementId>,
    pins: OnlyIn<(kxmodel::ElementId, [i64; 2])>,
    wires: OnlyIn<(kxmodel::ElementId, [i64; 4])>,
    tags: OnlyIn<String>,
}

fn apart(k: &Workspace, ewf: &Workspace, num: i64) -> Apart {
    fn only<T: Clone + PartialEq>(a: &[T], b: &[T]) -> OnlyIn<T> {
        (a.iter().filter(|x| !b.contains(x)).cloned().collect(), b.iter().filter(|x| !a.contains(x)).cloned().collect())
    }
    let (sk, se) = (state(k, num), state(ewf, num));
    Apart { order: only(&sk.0, &se.0), pins: only(&sk.1, &se.1), wires: only(&wires(k, num), &wires(ewf, num)), tags: only(&tags(k, num), &tags(ewf, num)) }
}

/// A converted sample next to its original, both open.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    pair_with(tag, |_| {})
}

/// Like [`pair`], with `prepare` run on the original before it is converted.
fn pair_with(tag: &str, prepare: impl FnOnce(&mut Workspace)) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = super::ewf_store(p.path());
    prepare(&mut ewf);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

#[test]
fn placing_symbols_by_mouse_gives_the_same_sheet_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    // consecutive tags here: tags by path have their own test
    let (mut ewf, mut k, _p) = pair_with("kxs-place", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    // the middles of vertical wires pull a device into the wire, a free spot does not
    let mut spots: Vec<[f64; 2]> = m.wires.iter().filter(|w| (w.a[0] - w.b[0]).abs() < 0.01 && (w.a[1] - w.b[1]).abs() > 60.0).map(|w| [w.a[0], (w.a[1] + w.b[1]) / 2.0]).take(3).collect();
    let paper = ewf.doc.header(num).unwrap().paper;
    spots.push([paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3]);
    spots.push([paper[0] + paper[2] * 0.6, paper[1] + paper[3] * 0.25]);
    let mut placed = 0;
    for (n, name) in ["schliesser", "schütz", "klemme", "motor"].iter().enumerate() {
        let id = ewf.doc.book.search(name, false, 5).first().unwrap_or_else(|| panic!("a symbol {name}")).id.clone();
        for (i, at) in spots.iter().enumerate() {
            // turned every other time, laid without cutting (Alt) once per symbol
            let (turn, alt) = ((i + n) % 2 == 1, i == n);
            for w in [&mut ewf, &mut k] {
                assert!(kxcore::exec_arg(w, "tool.place", Some(&id)).ok);
                if turn {
                    assert!(exec(w, "tool.place.rotate").ok);
                }
                let e = |kind: &str| kxcore::InputEv { alt, ..ev(kind, num, *at) };
                w.input(e("move"));
                let out = w.input(e("down"));
                assert!(out.message.is_empty() || !out.message.contains("nur bei EWF"), "{}", out.message);
                exec(w, "tool.select");
            }
            assert_eq!(apart(&k, &ewf, num), Apart::default(), "{name} at {at:?}, turned {turn}, alt {alt}");
            placed += 1;
        }
    }
    assert!(placed >= 16 && tags(&k, num).len() > m.devices.len() + 10, "devices placed: {}", tags(&k, num).len() - m.devices.len());
    // every click is one undo step
    for _ in 0..placed {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(tags(&k, num), m.devices.iter().map(|d| d.tag().to_string()).collect::<Vec<_>>());
}

/// The sample is tagged by path: the rule goes along to the kloxy schematic, and a placed or moved device gets the tag of
/// its path there as on the original, in the same undo step.
#[test]
fn tags_by_path_follow_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-pathtags");
    assert!(ewf.doc.tag_rule_on() && k.doc.tag_rule_on(), "the rule goes along");
    assert_eq!(k.doc.tag_options(), ewf.doc.tag_options());
    let num = 102;
    let start = tags(&k, num);
    let paper = ewf.doc.header(num).unwrap().paper;
    let spots = [[paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3], [paper[0] + paper[2] * 0.6, paper[1] + paper[3] * 0.25], [paper[0] + paper[2] * 0.62, paper[1] + paper[3] * 0.4]];
    for name in ["schütz", "motor"] {
        let id = ewf.doc.book.search(name, false, 5).first().unwrap_or_else(|| panic!("a symbol {name}")).id.clone();
        for at in spots {
            for w in [&mut ewf, &mut k] {
                assert!(kxcore::exec_arg(w, "tool.place", Some(&id)).ok);
                w.input(ev("move", num, at));
                w.input(ev("down", num, at));
                exec(w, "tool.select");
            }
            ewf.follow_pending();
            assert_eq!(apart(&k, &ewf, num).tags, Default::default(), "{name} at {at:?}");
        }
    }
    let placed = tags(&k, num);
    assert!(placed.iter().any(|t| t.starts_with("-102M")), "{placed:?}");
    // a device moved into another path takes its tag
    let moved = k.doc.model(num).unwrap().devices.iter().rev().find(|d| d.tag().starts_with("-102M")).unwrap().members.clone();
    let width = k.doc.header(num).unwrap().path_width();
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, moved.iter().copied());
        let r = kxcore::exec_arg(w, "edit.nudge", Some(&format!("dx={};dy=0", width / 10.0)));
        assert!(r.ok, "{}", r.message);
    }
    ewf.follow_pending();
    assert_eq!(apart(&k, &ewf, num).tags, Default::default(), "after moving into the next path");
    assert_ne!(tags(&k, num), placed);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(tags(&k, num), placed, "undo takes the move and its tag back together");
    for _ in 0..spots.len() * 2 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(tags(&k, num), start);
}

#[test]
fn arrow_keys_and_the_move_command_move_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-nudge");
    let (num, device) = turnable(&mut ewf, |m| !m.wires.is_empty());
    let start = state(&k, num);
    // a way the rules let it go two steps
    ewf.select_ids(num, device.iter().copied());
    let step = ["dx=1;dy=0", "dx=-1;dy=0", "dx=0;dy=1", "dx=0;dy=-1"]
        .into_iter()
        .find(|a| {
            let ok = (0..2).all(|_| kxcore::exec_arg(&mut ewf, "edit.nudge", Some(a)).ok);
            while ewf.flags().can_undo {
                exec(&mut ewf, "edit.undo");
            }
            ewf.select_ids(num, device.iter().copied());
            ok
        })
        .expect("a way to nudge");
    // two key presses in a row are one step (when the second follows within the window: a loaded machine may be slower)
    let mut joined = [true; 2];
    for (n, w) in [&mut ewf, &mut k].into_iter().enumerate() {
        w.select_ids(num, device.iter().copied());
        for i in 0..2 {
            let t = std::time::Instant::now();
            let r = kxcore::exec_arg(w, "edit.nudge", Some(step));
            assert!(r.ok, "{step} on {}: {}", if w.doc.session.is_some() { "EWF" } else { "kloxy" }, r.message);
            joined[n] &= i == 0 || t.elapsed() < kxcore::workspace::NUDGE_WINDOW / 2;
        }
    }
    assert_eq!((state(&k, num), wires(&k, num)), (state(&ewf, num), wires(&ewf, num)), "after two steps right");
    assert_ne!(state(&k, num), start);
    for (n, w) in [&mut ewf, &mut k].into_iter().enumerate() {
        assert!(exec(w, "edit.undo").ok);
        if joined[n] {
            assert_eq!(state(w, num), start, "one undo takes both steps back");
        }
        while state(w, num) != start {
            assert!(exec(w, "edit.undo").ok);
        }
    }
    // the move command: base point, then target point
    let m = k.doc.model(num).unwrap();
    let base = m.pin_at(device[0]).map(|p| p.at).or_else(|| m.devices.iter().find(|d| d.members.contains(&device[0])).and_then(|d| d.pins.first()).map(|p| p.at)).expect("a pin");
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, device.iter().copied());
        let r = exec(w, "mod.move");
        assert!(r.ok, "{}", r.message);
        w.input(ev("down", num, base));
        w.input(ev("move", num, [base[0], base[1] - 20.0]));
        w.input(ev("down", num, [base[0], base[1] - 20.0]));
    }
    assert_eq!((state(&k, num), wires(&k, num)), (state(&ewf, num), wires(&ewf, num)), "after the move command");
    assert_ne!(state(&k, num), start, "the move command moved");
}

#[test]
fn a_held_arrow_key_stops_where_the_next_step_would_join_two_nets_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-nudge-rule");
    let (num, device) = turnable(&mut ewf, |m| !m.wires.is_empty());
    let mut answers: [Vec<(bool, String)>; 2] = Default::default();
    for (n, w) in [&mut ewf, &mut k].into_iter().enumerate() {
        w.select_ids(num, device.iter().copied());
        for _ in 0..3 {
            let was = w.doc.model(num).unwrap();
            let r = kxcore::exec_arg(w, "edit.nudge", Some("dx=1;dy=0"));
            assert!(kxmodel::joined_pins(&was, &w.doc.model(num).unwrap()).is_empty(), "a step joined two nets: {}", r.message);
            answers[n].push((r.ok, r.message));
        }
    }
    assert_eq!(answers[0], answers[1]);
    assert!(answers[0].iter().any(|(ok, m)| !ok && m.contains("verbände")), "{:?}", answers[0]);
    assert_eq!((state(&k, num), wires(&k, num)), (state(&ewf, num), wires(&ewf, num)));
}

/// Search hits of a text over all sheets: sheet, element, text and where the hit starts.
fn hits(w: &mut Workspace, text: &str) -> Vec<(i64, kxmodel::ElementId, String, usize)> {
    let q = kxcore::search::SearchQuery { text: text.into(), case: false, whole: false };
    w.doc.search(&q).hits.into_iter().map(|h| (h.page, h.obj, h.text, h.start)).collect()
}

/// Finding and replacing texts work on a kloxy schematic as on its original, replacing all is one undo step.
#[test]
fn find_and_replace_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-search", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let num = 102;
    let tag = tags(&ewf, num).into_iter().find(|t| t.len() >= 3).expect("a device with a tag");
    let found = hits(&mut ewf, &tag);
    assert!(!found.is_empty());
    assert_eq!(hits(&mut k, &tag), found, "the same hits");
    let arg = format!("suche={tag}\nersatz={tag}Z");
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "edit.find", Some(&format!("suche={tag}")));
        assert!(r.ok, "{}", r.message);
        let r = kxcore::exec_arg(w, "edit.replace", Some(&arg));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same texts after replacing");
    assert!(tags(&k, num).contains(&format!("{tag}Z")));
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
        assert_eq!(hits(w, &tag), found, "one undo step");
    }
}

/// The connection points of a sheet, rounded to 0.01, with whether something is attached; sorted.
fn marks(w: &Workspace, num: i64) -> Vec<([i64; 2], bool)> {
    let mut v: Vec<([i64; 2], bool)> = w.doc.pin_marks(num).into_iter().map(|(p, c)| (p.map(|v| (v * 100.0).round() as i64), c)).collect();
    v.sort();
    v
}

/// An array of a device and the multi-wire tool work on a kloxy schematic as on its original; the open and used
/// connection points read the same on both.
#[test]
fn arrays_and_multi_wires_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-array", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    for num in ewf.doc.page_nums() {
        assert_eq!(marks(&k, num), marks(&ewf, num), "the same connection points on sheet {num}");
    }
    let num = ewf.doc.page_nums().into_iter().find(|n| marks(&ewf, *n).iter().any(|m| !m.1) && marks(&ewf, *n).iter().any(|m| m.1)).expect("a sheet with open and used pins");

    // a free pin gets a wire from the multi-wire tool
    let free = ewf.doc.pin_marks(num).into_iter().find(|m| !m.1).expect("a free pin").0;
    let before = wires(&ewf, num).len();
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "tool.multi").ok);
        w.input(ev("down", num, [free[0] - 2.0, free[1] - 2.0]));
        w.input(ev("up", num, [free[0] + 2.0, free[1] + 2.0]));
        let to = [free[0], free[1] + 30.0];
        w.input(ev("move", num, to));
        w.input(ev("down", num, to));
        w.input(ev("cancel", num, to));
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same wires");
    assert_eq!(wires(&k, num).len(), before + 1, "{}", k.take_message());
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
        assert_eq!(wires(w, num).len(), before);
    }

    // three copies of a device in a row
    let m = ewf.doc.model(num).unwrap();
    let d = m.devices.iter().find(|d| d.pins.is_empty() && d.bbox.is_some()).or_else(|| m.devices.first()).expect("a device");
    let b = d.bbox.unwrap();
    let devices = m.devices.len();
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [d.id]);
        assert!(exec(w, "mod.array").ok);
        let to = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0 - 3.0 * (b[3] - b[1] + 20.0)];
        w.input(ev("move", num, to));
        w.input(ev("digit", num, [3.0, 0.0]));
        w.input(ev("finish", num, to));
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same copies: {}", k.take_message());
    assert_eq!(k.doc.model(num).unwrap().devices.len(), devices + 3, "{}", k.take_message());
}

/// PDF, DXF and SVG come out of a kloxy schematic as out of its original: the same sheets, the file named after the
/// schematic, the same drawing in the SVG.
#[test]
fn pdf_dxf_and_svg_come_out_of_a_kloxy_schematic_as_out_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-output");
    let num = 102;
    let dir = p.dir().join("ausgabe");
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(k.doc.page_nums(), ewf.doc.page_nums(), "the sheets a whole PDF holds");
    assert_eq!(k.export_pdf(&dir.join("k.pdf"), Some(num)), Ok(1));
    assert!(std::fs::read(dir.join("k.pdf")).unwrap().starts_with(b"%PDF"));
    assert_eq!(k.doc.default_output_name(Some(num), "pdf").replace(".kxs", ""), ewf.doc.default_output_name(Some(num), "pdf").replace(".ewf", ""));
    k.export_dxf(&dir.join("k.dxf"), num).unwrap();
    assert!(std::fs::metadata(dir.join("k.dxf")).unwrap().len() > 1000);
    let mut svg = Vec::new();
    for (w, name) in [(&mut ewf, "e.svg"), (&mut k, "k.svg")] {
        let r = kxcore::exec_arg(w, "out.svg", Some(&format!("datei={};blatt={num}", dir.join(name).display())));
        assert!(r.ok, "{}", r.message);
        let s = std::fs::read_to_string(dir.join(name)).unwrap();
        svg.push((s.matches("<path").count(), s.matches("<text").count()));
    }
    assert_eq!(svg[0], svg[1], "the same strokes and texts");
    assert!(svg[1].0 > 50);
}

/// What a check found, without its place in the list: rule, severity, sheet, elements and text.
type Found = Vec<(String, &'static str, i64, Vec<kxmodel::ElementId>, String)>;

fn found(items: &[kxcore::checks::Finding]) -> Found {
    items.iter().map(|f| (f.rule.clone(), f.severity, f.page, f.objs.clone(), f.text.clone())).collect()
}

#[test]
fn the_attribute_check_runs_on_a_kloxy_schematic_and_the_ewf_original_answers_with_the_hint() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-attributes");
    let hint = exec(&mut ewf, "check.attributes");
    assert!(!hint.ok && hint.message == kxcore::checks::ATTRIBUTES_ONLY_IN_KLOXY, "{}", hint.message);
    let r = exec(&mut k, "check.attributes");
    assert!(r.ok && r.message.starts_with("Attribute geprüft"), "{}", r.message);
    assert!(!k.info().dirty, "checking changes nothing");
    // the same sheets and devices give the same report on the model of the original
    let models = ewf.doc.sheet_models();
    let views: Vec<_> = models.iter().map(|(id, page, sheet)| kxsdk::checks::attributes::SheetView { id: *id, page: *page, sheet }).collect();
    let expected = kxsdk::checks::attributes::check(&views, &ewf.doc.devices());
    let shown = if expected.findings.is_empty() { "Attribute geprüft: keine Befunde.".to_string() } else { format!("Attribute geprüft: {} Befunde", expected.findings.len()) };
    assert!(r.message.starts_with(&shown), "{} against {shown}", r.message);
    assert_eq!(k.doc.sheet_models().len(), models.len(), "every sheet is read");
}

#[test]
fn the_device_check_finds_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-devices");
    let (a, b) = (ewf.doc.device_check().expect("EWF"), k.doc.device_check().expect("kloxy"));
    assert!(!a.items.is_empty(), "the sample has loose part symbols");
    assert_eq!(found(&b.items), found(&a.items));
    assert_eq!(b.note, a.note);
    let (ra, rb) = (exec(&mut ewf, "check.devices"), exec(&mut k, "check.devices"));
    assert!(rb.ok && rb.message == ra.message, "{} against {}", rb.message, ra.message);
    assert!(!k.info().dirty);
}

#[test]
fn the_designation_check_finds_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-designations");
    for profile in ["din40719", "81346-2009", "81346-2020"] {
        let (a, b) = (ewf.doc.designation_check(Some(profile)), k.doc.designation_check(Some(profile)));
        assert!(b.is_project && a.is_project);
        let issues = |r: &kxcore::checks::DesigOut| r.issues.iter().map(|i| (i.ken, i.tag.clone(), i.expected.clone(), i.page, i.sym)).collect::<Vec<_>>();
        assert_eq!(issues(&b), issues(&a), "profile {profile}");
        assert_eq!((b.profile, b.current, b.profiles), (a.profile, a.current, a.profiles), "profile {profile}");
        let arg = format!("profil={profile}");
        let (ra, rb) = (kxcore::exec_arg(&mut ewf, "check.designations", Some(&arg)), kxcore::exec_arg(&mut k, "check.designations", Some(&arg)));
        assert!(rb.ok && rb.message == ra.message, "{} against {}", rb.message, ra.message);
    }
    assert!(!ewf.doc.designation_check(Some("81346-2009")).issues.is_empty(), "the sample has devices whose letters differ in IEC 81346");
    assert!(!kxcore::exec_arg(&mut k, "check.designations", Some("profil=quatsch")).ok);
    assert!(!k.info().dirty);
}

/// Switching the letters of all tags to a profile gives the same tags, answers and undo steps on both stores; the profile
/// is remembered in the project and kept when the kloxy project is saved and opened again.
#[test]
fn designations_are_switched_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-desig-apply");
    let start = device_tags(&k);
    assert_eq!(start, device_tags(&ewf));
    assert_eq!(k.doc.tag_profile(), "din40719");
    // refused input: the same words, no step
    for arg in [Some("quatsch"), None] {
        let r = same_answer(&mut ewf, &mut k, "proj.designations.apply", arg);
        assert!(!r.ok, "{arg:?}");
    }
    assert!(!k.flags().can_undo && !ewf.flags().can_undo);
    let r = same_answer(&mut ewf, &mut k, "proj.designations.apply", Some("81346-2009"));
    assert!(r.ok && r.message.contains("umgestellt") && !r.changed.is_empty(), "{}", r.message);
    assert_ne!(device_tags(&k), start, "the letters changed");
    assert_eq!(device_tags(&k), device_tags(&ewf));
    for num in k.doc.page_nums() {
        assert_eq!(apart(&k, &ewf, num), Apart::default(), "sheet {num}");
    }
    for w in [&ewf, &k] {
        assert!(w.doc.designation_check(Some("81346-2009")).issues.is_empty(), "every tag follows the profile");
        assert_eq!(w.doc.tag_profile(), "81346-2009");
    }
    // nothing more to change: no step
    let again = same_answer(&mut ewf, &mut k, "proj.designations.apply", Some("81346-2009"));
    assert!(again.ok && again.message.contains("schon") && again.changed.is_empty(), "{}", again.message);
    // the profile is part of the project file
    assert!(exec(&mut k, "file.save").ok);
    let reopened = Workspace::open(&p.path().with_extension("kxs"));
    assert_eq!(reopened.doc.tag_profile(), "81346-2009");
    assert_eq!(device_tags(&reopened), device_tags(&ewf));
    // one undo step takes everything back, the profile too
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
        assert!(!w.flags().can_undo, "it was one step");
        assert_eq!(w.doc.tag_profile(), "din40719");
    }
    assert_eq!(device_tags(&k), start);
    assert_eq!(device_tags(&ewf), start);
}

#[test]
fn the_pipe_check_reads_the_principle_sheets_of_a_kloxy_schematic_as_those_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-pipes");
    let (a, b) = (ewf.doc.pipe_check().expect("EWF"), k.doc.pipe_check().expect("kloxy"));
    assert!(a.note.is_empty(), "the sample has a principle sheet: {}", a.note);
    assert_eq!(found(&b.items), found(&a.items));
    assert_eq!(k.doc.principle_pages(), ewf.doc.principle_pages());
    // the pipe network itself, not only what the check says of it
    let table = kxsdk::principle::media::MediaTable::default();
    let ports = kxsdk::principle::ports::PortTable::default();
    let graph = |w: &Workspace, page: i64| kxsdk::principle::graph::build_from(page, &w.doc.model(page).unwrap(), &w.doc.devices(), &w.doc.appearances(page), &table, &ports, &|_| None);
    let mut nets = 0;
    for page in ewf.doc.principle_pages() {
        let (ga, gb) = (graph(&ewf, page), graph(&k, page));
        nets += ga.nets.len();
        assert_eq!(gb, ga, "the pipe network of sheet {page}");
    }
    assert!(nets > 0, "the principle sheets have pipes");
    let (ra, rb) = (exec(&mut ewf, "check.pipes"), exec(&mut k, "check.pipes"));
    assert!(rb.ok && rb.message == ra.message, "{} against {}", rb.message, ra.message);
    assert!(!k.info().dirty);
}

#[test]
fn the_standard_check_finds_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-standard");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let none = exec(&mut k, "check.standard");
    assert!(!none.ok && none.message.contains("Noch kein Firmenstandard"), "{}", none.message);
    // rules that the sample breaks on purpose: tag text, wire width, grid, code letters
    let mut edit = ewf.doc.std_get();
    let std = &mut edit.standard;
    std.check_symbols = false;
    std.check_tags = true;
    std.tag_profile = "81346-2009".into();
    std.wire_width = 2.5;
    std.grid = 7.0;
    for t in std.texts.iter_mut().filter(|t| t.kind == "sKen") {
        (t.size, t.font, t.bold) = (Some(14.0), Some("Arial".into()), Some(true));
    }
    ewf.doc.std_save(std.clone(), "rules").expect("saved");

    let (a, b) = (ewf.doc.std_run().expect("EWF"), k.doc.std_run().expect("kloxy"));
    assert!(a.findings.len() > 3, "the sample breaks the rules: {:?}", a.findings);
    for rule in ["Texte", "Leitungen", "Raster", "Kennzeichnung"] {
        assert!(a.findings.iter().any(|f| f.rule == rule), "{rule} is found: {:?}", a.by_rule);
    }
    assert_eq!(found(&b.findings), found(&a.findings));
    // a kloxy sheet keeps no box for some elements: the mark falls back to the extent the model gives, so it is there
    assert_eq!(b.findings.iter().map(|f| (f.at.is_some(), f.fix.clone())).collect::<Vec<_>>(), a.findings.iter().map(|f| (f.at.is_some(), f.fix.clone())).collect::<Vec<_>>());
    assert_eq!((b.fixable, b.by_rule.clone(), b.info.rules.clone()), (a.fixable, a.by_rule.clone(), a.info.rules.clone()));
    let (ra, rb) = (exec(&mut ewf, "check.standard"), exec(&mut k, "check.standard"));
    assert!(rb.ok && rb.message == ra.message, "{} against {}", rb.message, ra.message);
    assert!(!k.info().dirty);
    // correcting looks and moves is the same step on both stores
    let (ra, rb) = (kxcore::exec_arg(&mut ewf, "check.standard", Some("korrigieren")), kxcore::exec_arg(&mut k, "check.standard", Some("korrigieren")));
    assert!(ra.ok && rb.ok && rb.message == ra.message, "{} against {}", rb.message, ra.message);
    assert!(k.info().dirty && k.info().can_undo);
    let (c, d) = (ewf.doc.std_run().expect("EWF"), k.doc.std_run().expect("kloxy"));
    assert!(d.findings.len() < b.findings.len(), "the correction took findings away: {} -> {}", b.findings.len(), d.findings.len());
    assert_eq!(found(&d.findings), found(&c.findings), "what is left after the correction");
    assert!(ewf.undo() && k.undo());
    assert!(!k.info().can_undo, "one undo step for all corrections");
    assert_eq!(found(&k.doc.std_run().expect("kloxy").findings), found(&b.findings), "undo brings the findings back");
}

/// Where the references of every element lead: the same on both stores, and the places the EWF session finds by its raw
/// lines.
#[test]
fn references_lead_to_the_same_places_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (ewf, k, _p) = pair("kxs-xlinks");
    let mut counted = 0;
    for num in ewf.doc.page_nums() {
        let m = ewf.doc.model(num).unwrap();
        for id in m.order.iter().copied() {
            let (a, b) = (ewf.doc.link_targets(num, id), k.doc.link_targets(num, id));
            assert_eq!(a, b, "the targets of element {id} on sheet {num}");
            let raw: Vec<_> = ewf.doc.session.as_ref().unwrap().link_targets(num, id).iter().map(|t| (t.page, t.placement)).collect();
            assert_eq!(a.iter().map(|t| (t.page, t.placement)).collect::<Vec<_>>(), raw, "the places of element {id} on sheet {num}");
            counted += usize::from(!a.is_empty());
        }
    }
    assert!(counted > 5, "the sample has references: {counted}");
}

/// The first element of the sample with `n` targets (`n` or more when `more`): sheet and element.
fn leading_to(w: &Workspace, n: usize, more: bool) -> (i64, kxmodel::ElementId) {
    w.doc
        .page_nums()
        .into_iter()
        .find_map(|num| {
            let m = w.doc.model(num)?;
            m.order.iter().copied().find(|id| w.doc.link_targets(num, *id).len() == n || (more && w.doc.link_targets(num, *id).len() > n)).map(|id| (num, id))
        })
        .unwrap_or_else(|| panic!("an element with {n} targets"))
}

/// Following a reference with J, the choice among several targets and the way back give the same jump on both stores.
#[test]
fn following_references_jumps_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-follow");
    assert!(!exec(&mut k, "xlink.follow").ok, "nothing selected");
    for (num, id) in [leading_to(&ewf, 1, false), leading_to(&ewf, 2, true)] {
        for w in [&mut ewf, &mut k] {
            w.select_ids(num, [id]);
        }
        let depth = ewf.nav_depth();
        let (a, b) = (exec(&mut ewf, "xlink.follow"), exec(&mut k, "xlink.follow"));
        assert!(a.ok, "{}", a.message);
        assert_eq!((a.ok, &a.message), (b.ok, &b.message));
        let (ga, gb) = (ewf.take_goto().expect("a jump request"), k.take_goto().expect("a jump request"));
        assert_eq!(ga, gb, "the jump from {id} on sheet {num}");
        assert_eq!((ewf.view.sel_page(), ewf.sel_ids()), (k.view.sel_page(), k.sel_ids()));
        if let Some(pick) = ga.choices.get(1) {
            assert_eq!(ewf.nav_depth(), depth, "not jumped yet");
            let arg = format!("sym={}", pick.sym);
            let (a, b) = (kxcore::exec_arg(&mut ewf, "xlink.goto", Some(&arg)), kxcore::exec_arg(&mut k, "xlink.goto", Some(&arg)));
            assert_eq!((a.ok, &a.message), (b.ok, &b.message));
            assert_eq!(ewf.take_goto(), k.take_goto(), "the jump to the chosen target");
        }
        assert_eq!(ewf.nav_depth(), k.nav_depth());
        assert!(ewf.nav_depth().0 > depth.0, "jumped");
        let (a, b) = (exec(&mut ewf, "nav.back"), exec(&mut k, "nav.back"));
        assert_eq!((a.ok, &a.message), (b.ok, &b.message));
        assert_eq!((ewf.view.sel_page(), ewf.sel_ids()), (num, vec![id]));
        assert_eq!((k.view.sel_page(), k.sel_ids()), (num, vec![id]));
        assert_eq!(ewf.take_goto(), k.take_goto());
    }
    // a target that is not there, and a wire that leads nowhere
    assert!(!kxcore::exec_arg(&mut k, "xlink.goto", Some("sym=99999999")).ok);
    assert!(!kxcore::exec_arg(&mut k, "xlink.goto", Some("sym=abc")).ok);
    let wire = k.doc.model(102).unwrap().wires[0].id;
    k.select_ids(102, [wire]);
    let r = exec(&mut k, "xlink.follow");
    assert!(!r.ok && r.message.contains("keinen Verweis"), "{}", r.message);
}

/// What the register says of every placement: sheet, place, tag, pins.
type Views = Vec<(kxmodel::PlacementId, i64, String, String, Vec<String>)>;

fn views_of(w: &Workspace) -> Views {
    let devs = w.doc.book().unwrap().devices();
    devs.placements().iter().map(|p| (p.id, p.page, p.location.clone(), devs.device_of(p.id).map(|d| d.tag.clone()).unwrap_or_default(), p.pins.clone())).collect()
}

/// The symbol of the device `tag` on sheet `num`.
fn symbol_of(w: &Workspace, num: i64, tag: &str) -> kxmodel::ElementId {
    w.doc.model(num).unwrap().devices.iter().find(|d| d.tag() == tag).unwrap_or_else(|| panic!("{tag} on sheet {num}")).symbol
}

/// Device types for the company catalog: a main switch with two places at the side, an auxiliary block for it, a pump with
/// a fault contact as option and an I/O card.
fn firm_types() -> Vec<kxcatalog::DeviceType> {
    use kxcatalog::{BusAmount, Conn, ConnRole, DevOption, DeviceType, Meta, Mount, Place};
    let conn = |n: &str, role| Conn { name: n.into(), role, ..Default::default() };
    vec![
        DeviceType {
            meta: Meta::new("geraet.qs40"),
            typ: "QS40".into(),
            connections: ["1", "2", "3", "4", "5", "6"].iter().map(|n| conn(n, ConnRole::Other)).collect(),
            places: vec![Place { name: "seitlich".into(), count: 2 }],
            ..Default::default()
        },
        DeviceType {
            meta: Meta::new("geraet.hn11"),
            typ: "HN11".into(),
            connections: vec![conn("13", ConnRole::ContactCommon), conn("14", ConnRole::ContactMake)],
            mounts_on: Some(Mount { carriers: vec!["QS40".into()], place: "seitlich".into() }),
            ..Default::default()
        },
        DeviceType {
            meta: Meta::new("geraet.up25"),
            typ: "UP 25-60".into(),
            connections: vec![conn("L", ConnRole::L), conn("N", ConnRole::N), conn("PE", ConnRole::Pe)],
            options: vec![DevOption {
                key: "stoermeldung".into(),
                label: "Störmeldung".into(),
                connections: vec![conn("11", ConnRole::ContactCommon), conn("14", ConnRole::ContactMake)],
                ..Default::default()
            }],
            ..Default::default()
        },
        DeviceType { meta: Meta::new("geraet.ea8"), typ: "EA8".into(), card_kind: "E/A".into(), bus_load: vec![BusAmount { bus: "+5V".into(), ma: 50 }], ..Default::default() },
    ]
}

/// A pair of the sample with a company folder that has the electrical library and the device `types` in its catalog;
/// `prepare` runs on the original before it is converted.
fn pair_firm(tag: &str, types: Vec<kxcatalog::DeviceType>, prepare: impl FnOnce(&mut Workspace)) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let firma = p.firma();
    kxcore::settings::update(&serde_json::json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    kxsdk::library::electrical::create_electro_library(&firma).unwrap();
    let mut cat = kxcatalog::Catalog::open(&firma.join("Katalog"));
    for t in types {
        cat.save_device_type(t, None, &kxcatalog::Author("Test".into()), "neu").unwrap();
    }
    let mut ewf = super::ewf_store(p.path());
    prepare(&mut ewf);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

/// A frame around a device and views of a device placed by clicks are the same on both stores, each one undo step.
#[test]
fn views_and_frames_of_a_device_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_firm("kxs-views", vec![], |_| {});
    let num = 102;
    let (start, register) = (state(&k, num), views_of(&k));
    assert_eq!((&start, &register), (&state(&ewf, num), &views_of(&ewf)));
    let q2 = symbol_of(&k, num, "-102Q2");
    // a frame with the tag once at its corner
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [q2]);
        let r = exec(w, "dev.frame");
        assert!(r.ok && r.message.contains("-102Q2 umrahmt"), "{}", r.message);
    }
    assert_eq!(ewf.sel_ids(), k.sel_ids(), "the frame and the name are selected");
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_eq!(views_of(&k), views_of(&ewf));
    assert!(k.doc.model(num).unwrap().devices.len() > ewf.doc.model(num).unwrap().devices.len() - 1);
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!((state(&k, num), views_of(&k)), (start.clone(), register.clone()), "one undo step takes the frame back");
    assert_eq!(state(&ewf, num), start);
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, []);
        assert!(!exec(w, "dev.frame").ok, "nothing selected");
    }
    // views of the contactor, placed one click each
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [q2]);
        let r = kxcore::exec_arg(w, "dev.view", Some("anschluss=13 14"));
        assert!(r.ok, "{}", r.message);
    }
    let paper = ewf.doc.header(num).unwrap().paper;
    for at in [[paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3], [paper[0] + paper[2] * 0.6, paper[1] + paper[3] * 0.25]] {
        for w in [&mut ewf, &mut k] {
            w.input(ev("move", num, at));
            w.input(ev("down", num, at));
        }
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_eq!(views_of(&k), views_of(&ewf));
    let after = views_of(&k);
    assert_eq!(after.len(), register.len() + 2, "two more views");
    assert!(after.iter().filter(|v| v.3 == "102Q2").count() >= 2, "{after:?}");
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!((state(&k, num), views_of(&k)), (start, register), "each view is one undo step");
}

/// A tag typed by hand: with the path rule it stays fixed until it is given back to the rule, without the rule it is
/// just a tag; the same on both stores, in one undo step each.
#[test]
fn a_tag_set_by_hand_stays_fixed_under_the_path_rule_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-tag");
    assert!(ewf.doc.tag_rule_on() && k.doc.tag_rule_on());
    ewf.follow_pending();
    let num = 102;
    let motor = k.doc.model(num).unwrap().devices.iter().find(|d| d.tag().starts_with("-102M")).map(|d| (d.symbol, d.members.clone(), d.tag())).unwrap();
    let start = tags(&k, num);
    let step = |ewf: &mut Workspace, k: &mut Workspace, cmd: &str, arg: &str| {
        for w in [&mut *ewf, &mut *k] {
            w.select_ids(num, [motor.0]);
        }
        let (a, b) = (kxcore::exec_arg(ewf, cmd, Some(arg)), kxcore::exec_arg(k, cmd, Some(arg)));
        ewf.follow_pending();
        // the original adds what its follow-up renamed; the kloxy schematic renames in the same step
        assert!(a.ok == b.ok && a.message.starts_with(&b.message), "{cmd} {arg}: {} / {}", a.message, b.message);
        a
    };
    let r = step(&mut ewf, &mut k, "dev.tag", "M99");
    assert!(r.ok && r.message.contains("-M99") && r.message.contains("bleibt fest"), "{}", r.message);
    assert_eq!(apart(&k, &ewf, num).tags, Default::default());
    assert!(tags(&k, num).contains(&"-M99".to_string()), "{:?}", tags(&k, num));
    // it is not renamed by the rule when it moves into the next path
    let width = k.doc.header(num).unwrap().path_width();
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, motor.1.iter().copied());
        assert!(kxcore::exec_arg(w, "edit.nudge", Some(&format!("dx={};dy=0", width / 10.0))).ok);
    }
    ewf.follow_pending();
    assert_eq!(apart(&k, &ewf, num).tags, Default::default());
    assert!(tags(&k, num).contains(&"-M99".to_string()), "fixed: {:?}", tags(&k, num));
    // given back to the rule
    let r = step(&mut ewf, &mut k, "dev.tag", "auto");
    assert!(r.ok && r.message.contains("automatisch"), "{}", r.message);
    assert_eq!(apart(&k, &ewf, num).tags, Default::default());
    assert!(!tags(&k, num).contains(&"-M99".to_string()), "{:?}", tags(&k, num));
    // every step is one undo step on both
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(tags(&k, num).contains(&"-M99".to_string()), "the rule's step is taken back");
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(tags(&k, num), start);
    // a device that has no tag to set, or an empty tag
    assert!(!step(&mut ewf, &mut k, "dev.tag", "  ").ok);
}

/// Without the path rule a tag is just set.
#[test]
fn a_tag_is_set_on_a_kloxy_schematic_without_the_path_rule_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-tag-plain", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    assert!(!ewf.doc.tag_rule_on() && !k.doc.tag_rule_on());
    let num = 102;
    let motor = symbol_of(&k, num, "-102M2");
    let start = tags(&k, num);
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [motor]);
        let r = kxcore::exec_arg(w, "dev.tag", Some("M42"));
        assert!(r.ok && r.message == "Kennzeichen -M42", "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert!(tags(&k, num).contains(&"-M42".to_string()));
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(tags(&k, num), start);
}

/// Supplied by others: switched, said and kept on both stores; the converted project takes it along; undo and a reopened
/// schematic agree.
#[test]
fn a_device_supplied_by_others_is_kept_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let num = 102;
    // the contactor is already supplied by others in the original: the conversion takes that along
    let (mut ewf, mut k, p) = pair_with("kxs-foreign", |w| {
        w.select_ids(102, [w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102Q4").unwrap().symbol]);
        assert!(exec(w, "dev.foreign").ok);
    });
    let (q4, q2) = (symbol_of(&k, num, "-102Q4"), symbol_of(&k, num, "-102Q2"));
    let attrs = |w: &Workspace, sym: kxmodel::ElementId| {
        let dev = w.doc.model(num).unwrap().device_of(sym).and_then(|d| d.placement).and_then(|p| w.doc.book().unwrap().devices().device_of(p).map(|d| d.id)).unwrap();
        w.doc.device_attrs(dev)
    };
    assert!(attrs(&ewf, q4).foreign && attrs(&k, q4).foreign, "the conversion carries it");
    assert!(!attrs(&k, q2).foreign);
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [q2]);
    }
    let (a, b) = (exec(&mut ewf, "dev.foreign"), exec(&mut k, "dev.foreign"));
    assert!(a.ok && a.message.contains("Fremdlieferung"), "{}", a.message);
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert_eq!(attrs(&k, q2), attrs(&ewf, q2));
    assert!(attrs(&k, q2).foreign);
    for (cmd_arg, said) in [("an", "schon"), ("aus", "eigene Lieferung")] {
        let (a, b) = (kxcore::exec_arg(&mut ewf, "dev.foreign", Some(cmd_arg)), kxcore::exec_arg(&mut k, "dev.foreign", Some(cmd_arg)));
        assert_eq!((a.ok, &a.message), (b.ok, &b.message));
        assert!(a.message.contains(said), "{}", a.message);
    }
    assert!(!kxcore::exec_arg(&mut k, "dev.foreign", Some("vielleicht")).ok);
    assert!(!attrs(&k, q2).foreign);
    // undo takes the last step back, and what was saved opens again
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(attrs(&k, q2).foreign, "undo of the last step");
    assert!(exec(&mut k, "file.save").ok);
    let again = Workspace::open(&p.path().with_extension("kxs"));
    assert!(attrs(&again, q2).foreign && attrs(&again, q4).foreign, "kept in the file");
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(!attrs(&k, q2).foreign, "back where it started");
}

/// The attributes of the device `tag`, which has a symbol on sheet `num`.
fn attrs_of(w: &Workspace, num: i64, tag: &str) -> kxmodel::DeviceAttrs {
    let sym = w.doc.model(num).unwrap().device_of(symbol_of(w, num, tag)).and_then(|d| d.placement).unwrap();
    w.doc.device_attrs(w.doc.book().unwrap().devices().device_of(sym).map(|d| d.id).unwrap())
}

/// Runs `cmd arg` on device `tag` of sheet `page` in both workspaces; the answers and the attributes must be the same.
fn run_on_both(ewf: &mut Workspace, k: &mut Workspace, page: i64, tag: &str, cmd: &str, arg: &str) -> kxcore::CommandOut {
    let sym = symbol_of(k, page, tag);
    let mut out = Vec::new();
    for w in [&mut *ewf, &mut *k] {
        w.select_ids(page, [sym]);
        out.push(kxcore::exec_arg(w, cmd, Some(arg)));
    }
    let (b, a) = (out.pop().unwrap(), out.pop().unwrap());
    assert_eq!((a.ok, &a.message), (b.ok, &b.message), "{cmd} {arg}");
    assert_eq!(attrs_of(k, page, tag), attrs_of(ewf, page, tag), "{cmd} {arg}");
    a
}

/// Options, add-ons and the slot of a card: chosen, refused and said the same on both stores, each one undo step, kept
/// in the saved schematic.
#[test]
fn options_add_ons_and_slots_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair_firm("kxs-attrs", firm_types(), |w| {
        for (page, tag, typ) in [(101, "-101Q1", "QS40"), (102, "-102M2", "UP 25-60"), (104, "-104R2", "EA8")] {
            let sym = w.doc.model(page).unwrap().devices.iter().find(|d| d.tag() == tag).unwrap().symbol;
            w.select_ids(page, [sym]);
            assert!(kxcore::exec_arg(w, "dev.type", Some(&format!("typ={typ}"))).ok);
        }
    });
    macro_rules! step {
        ($page:expr, $tag:expr, $cmd:expr, $arg:expr) => {
            run_on_both(&mut ewf, &mut k, $page, $tag, $cmd, $arg)
        };
    }
    // add-ons: two fit, a third does not, one comes off
    let r = step!(101, "-101Q1", "dev.addon", "HN11");
    assert_eq!(r.message, "-101Q1: Anbau HN11 gesetzt (13, 14).");
    assert!(step!(101, "-101Q1", "dev.addon", "HN11").ok);
    let r = step!(101, "-101Q1", "dev.addon", "HN11");
    assert!(!r.ok && r.message.contains("voll"), "{}", r.message);
    assert_eq!(attrs_of(&k, 101, "-101Q1").addons, ["geraet.hn11", "geraet.hn11"]);
    assert!(step!(101, "-101Q1", "dev.addon", "HN11 weg").ok);
    assert!(!step!(101, "-101Q1", "dev.addon", "XX99").ok);
    assert!(!step!(102, "-102M2", "dev.addon", "HN11").ok, "a pump takes no add-on");
    // the option of a type
    let r = step!(102, "-102M2", "dev.option", "stoermeldung");
    assert!(r.ok && r.message.contains("Störmeldung (11, 14)"), "{}", r.message);
    assert_eq!(attrs_of(&k, 102, "-102M2").options, ["stoermeldung"]);
    assert!(step!(102, "-102M2", "dev.option", "stoermeldung an").message.contains("schon"));
    assert!(!step!(102, "-102M2", "dev.option", "gibtsnicht").ok);
    // a card in a slot its carrier lacks is said, then slot 0 and out again
    let r = step!(104, "-104R2", "dev.seat", "-103A2 99");
    assert!(r.ok && r.message.contains("Achtung"), "{}", r.message);
    assert_eq!(attrs_of(&k, 104, "-104R2").seat.map(|s| s.1), Some("99".to_string()));
    assert!(step!(104, "-104R2", "dev.seat", "geraet=-103A2;platz=0").ok);
    assert!(step!(104, "-104R2", "dev.seat", "-103A2 0").message.contains("schon"));
    assert!(!step!(104, "-104R2", "dev.seat", "-104R2 1").ok, "not into itself");
    let r = step!(104, "-104R2", "dev.seat", "weg");
    assert!(r.ok && r.message.contains("keinem Steckplatz"), "{}", r.message);
    // each step above that changed something is one undo step: the last is the slot taken out
    let (seat, option, addons) = (|w: &Workspace| attrs_of(w, 104, "-104R2").seat, |w: &Workspace| attrs_of(w, 102, "-102M2").options, |w: &Workspace| attrs_of(w, 101, "-101Q1").addons);
    assert!(seat(&k).is_none());
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(seat(&k).is_some_and(|s| s.1 == "0"), "one undo puts the card back");
    // saved, it opens again with all of it
    assert!(exec(&mut k, "file.save").ok);
    let again = Workspace::open(&p.path().with_extension("kxs"));
    assert_eq!((option(&again), addons(&again), seat(&again)), (option(&k), addons(&k), seat(&k)));
    assert_eq!(option(&again), ["stoermeldung"]);
    // undo all the way takes everything back
    for _ in 0..9 {
        let _ = exec(&mut k, "edit.undo");
    }
    assert_eq!((option(&k), addons(&k), seat(&k)), (vec![], vec![], None));
}

/// Switching the tag rule, its pattern and its index option works on a kloxy schematic as on its original: the same
/// tags, each switch one undo step.
#[test]
fn the_tag_rule_switches_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-tagrule", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let num = 102;
    let start = tags(&k, num);
    assert_eq!(start, tags(&ewf, num));
    for arg in ["pfad", "muster={bk}{blatt}{pfad}", "index=neu"] {
        for w in [&mut ewf, &mut k] {
            let r = kxcore::exec_arg(w, "proj.tagrule", Some(arg));
            assert!(r.ok, "{arg}: {}", r.message);
        }
        assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same tags after {arg}");
    }
    assert_ne!(tags(&k, num), start, "the rule renamed");
    for w in [&mut ewf, &mut k] {
        assert!(kxcore::exec_arg(w, "proj.tagrule", Some("leisten=aufteilen")).ok);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same tags after splitting strips");
    for w in [&mut ewf, &mut k] {
        assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        for _ in 0..5 {
            assert!(exec(w, "edit.undo").ok);
        }
        assert_eq!(tags(w, num), start, "five undo steps back to the start");
    }
}

/// Runs `cmd` on the original with `ids` selected on sheet `num`, takes it back, and says whether it answered `message`.
fn answers(ewf: &mut Workspace, num: i64, ids: &[kxmodel::ElementId], cmd: &str, message: &str) -> bool {
    ewf.view.set_sel_page(num);
    ewf.select_ids(num, ids.iter().copied());
    let r = exec(ewf, cmd);
    let done = r.ok && r.message.contains(message);
    while ewf.flags().can_undo {
        exec(ewf, "edit.undo");
    }
    done
}

/// A copy of the sample to try things on: it hands out element ids, so the pair under test is left untouched.
fn probe(tag: &str, prepare: impl FnOnce(&mut Workspace)) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = super::ewf_store(p.path());
    prepare(&mut w);
    (w, p)
}

/// Connecting two devices, proposals for the whole sheet and accepting them work on a kloxy schematic as on its original.
#[test]
fn connecting_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-connect");
    let (mut try_on, _q) = probe("kxs-connect-probe", |_| {});
    // two devices the original joins with one wire
    let found = try_on.doc.page_nums().into_iter().find_map(|num| {
        let devices: Vec<kxmodel::ElementId> = ewf.doc.model(num)?.devices.iter().filter(|d| !d.pins.is_empty()).take(14).map(|d| d.id).collect();
        devices.iter().enumerate().find_map(|(i, a)| devices[i + 1..].iter().find(|b| answers(&mut try_on, num, &[*a, **b], "arr.connect", "Verbunden.")).map(|b| (num, vec![*a, *b])))
    });
    let (num, pair) = found.expect("two devices that connect");
    let start = (state(&k, num), wires(&k, num));
    assert_eq!(start, (state(&ewf, num), wires(&ewf, num)));
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, pair.iter().copied());
        let r = exec(w, "arr.connect");
        assert!(r.ok && r.message == "Verbunden.", "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same wire");
    assert!(wires(&k, num).len() > start.1.len());
    assert_eq!(k.sel_ids(), ewf.sel_ids(), "the new wire is selected");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!((state(&k, num), wires(&k, num)), start, "one undo step");
    assert!(!k.flags().can_undo);

    // a wire taken away leaves a gap the proposals for the whole sheet close again, drawn by Enter
    let removed = |w: &mut Workspace, num: i64, wire: kxmodel::ElementId| {
        w.view.set_sel_page(num);
        w.select_ids(num, [wire]);
        exec(w, "mod.delete").ok && {
            w.select_ids(num, []);
            let r = exec(w, "auto.page");
            r.ok && r.message.contains("vorgeschlagen")
        }
    };
    let (num, wire) = try_on
        .doc
        .page_nums()
        .into_iter()
        .find_map(|num| {
            let wires: Vec<kxmodel::ElementId> = try_on.doc.model(num)?.wires.iter().take(10).map(|x| x.id).collect();
            wires.into_iter().find_map(|wire| {
                let found = removed(&mut try_on, num, wire);
                while try_on.flags().can_undo {
                    exec(&mut try_on, "edit.undo");
                }
                found.then_some((num, wire))
            })
        })
        .expect("a wire whose gap is proposed again");
    for w in [&mut ewf, &mut k] {
        let on = if w.doc.session.is_some() { "EWF" } else { "kloxy" };
        w.view.set_sel_page(num);
        w.select_ids(num, [wire]);
        let d = exec(w, "mod.delete");
        w.select_ids(num, []);
        let r = exec(w, "auto.page");
        assert!(d.ok && r.ok, "{on}: {} / {}", d.message, r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same gap");
    assert_eq!(k.auto_links(), ewf.auto_links());
    let before = wires(&k, num).len();
    for w in [&mut ewf, &mut k] {
        let r = exec(w, "auto.accept");
        assert!(r.ok, "{}", r.message);
    }
    assert!(wires(&k, num).len() > before);
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same proposals drawn");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!(wires(&k, num).len(), before, "one undo step for drawing them");
}

/// Arranging the devices of a sheet moves them and their wires on a kloxy schematic as on its original.
#[test]
fn arranging_devices_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-arrange");
    let num = ewf.doc.page_nums().into_iter().find(|n| answers(&mut ewf, *n, &[], "arr.devices", "Geräte geordnet")).expect("a sheet with devices off the grid");
    let start = (state(&k, num), wires(&k, num));
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, []);
        let r = exec(w, "arr.devices");
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same sheet");
    assert_ne!((state(&k, num), wires(&k, num)), start, "something moved");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!((state(&k, num), wires(&k, num)), start, "one undo step");
    // a second run finds nothing more to do on both
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, []);
        assert!(exec(w, "arr.devices").ok);
        let again = exec(w, "arr.devices");
        assert!(!again.ok, "{}", again.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default());
}

/// Replacing a device by another symbol of its group keeps tag and wires on a kloxy schematic as on its original; a symbol
/// of another group is refused and leaves nothing behind.
#[test]
fn swapping_a_symbol_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-swap", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    // a device the original swaps, with the symbol it takes
    let (mut try_on, _q) = probe("kxs-swap-probe", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let found = try_on.doc.page_nums().into_iter().find_map(|num| {
        let devices: Vec<(kxmodel::ElementId, String)> = try_on.doc.model(num)?.devices.iter().filter(|d| d.role == kxmodel::Role::Main).take(12).map(|d| (d.id, d.symbol_name.clone())).collect();
        devices.into_iter().find_map(|(id, name)| {
            try_on.select_ids(num, [id]);
            let other = kxcore::insert::swap_candidates(&mut try_on, "", false, 80).into_iter().find(|c| c.id != name)?;
            try_on.select_ids(num, [id]);
            let swapped = kxcore::exec_arg(&mut try_on, "mod.swap", Some(&other.id)).ok;
            while try_on.flags().can_undo {
                exec(&mut try_on, "edit.undo");
            }
            swapped.then_some(())?;
            Some((num, id, other.id))
        })
    });
    let (num, device, symbol) = found.expect("a device that swaps");
    let start = (state(&k, num), wires(&k, num));
    assert_eq!(start, (state(&ewf, num), wires(&ewf, num)));
    let old = k.doc.model(num).unwrap().device_of(device).unwrap().clone();
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [device]);
        let r = kxcore::exec_arg(w, "mod.swap", Some(&symbol));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same sheet");
    let (now_k, now_e) = (k.doc.model(num).unwrap(), ewf.doc.model(num).unwrap());
    let new = now_k.device_of(k.sel_ids()[0]).expect("the new device is selected").clone();
    assert_eq!(k.sel_ids(), ewf.sel_ids());
    assert_eq!((new.tag(), &new.article), (old.tag(), &old.article), "tag and article stay");
    assert_eq!(new.tag(), now_e.device_of(ewf.sel_ids()[0]).unwrap().tag());
    assert_ne!(new.symbol_name, old.symbol_name);
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!((state(&k, num), wires(&k, num)), start, "one undo step");

    // another group: refused on both, nothing changed
    let contactor = k.doc.book.search("schütz -11", false, 3).first().expect("a contactor").id.clone();
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [device]);
        let steps = w.flags().can_undo;
        let r = kxcore::exec_arg(w, "mod.swap", Some(&contactor));
        assert!(!r.ok && w.flags().can_undo == steps, "{}", r.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_eq!((state(&k, num), wires(&k, num)), start);
}

/// The date goes into the sheet as a text, in one undo step, on a kloxy schematic as on its original.
#[test]
fn inserting_the_date_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-date");
    let num = 102;
    let start = state(&k, num);
    for w in [&mut ewf, &mut k] {
        w.view.set_sel_page(num);
        let r = kxcore::exec_arg(w, "insert.date", None);
        assert!(r.ok && r.message.contains(&kxcore::insert::date_text(w, num)), "{}", r.message);
        assert_eq!(w.tool(), kxcore::Tool::Text);
        let r = kxcore::exec_arg(w, "insert.date", Some("200,300"));
        assert!(r.ok, "{}", r.message);
    }
    let date = kxcore::insert::date_text(&k, num);
    assert!(k.doc.model(num).unwrap().texts.iter().any(|t| t.text == date), "the date is on the sheet");
    assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same sheet");
    assert_eq!(k.sel_ids(), ewf.sel_ids());
    assert!(!kxcore::exec_arg(&mut k, "insert.date", Some("abc")).ok);
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!(state(&k, num), start, "one undo step");
}

/// Switching every device with a library symbol to a copy of it ("replace in project" of the symbol editor) works on
/// a kloxy schematic as on its original, one undo step; the devices of a symbol are found the same on both.
#[test]
fn replacing_a_symbol_in_the_project_works_on_a_kloxy_schematic_as_on_its_original() {
    use kxcore::symbol_edit as se;
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair_with("kxs-symswap", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let lib = kxsdk::library::field::create_company_library(&p.dir().join("firma")).unwrap();
    let mut paths = kxcore::symbols::library_paths();
    paths.push(lib.clone());
    for w in [&mut ewf, &mut k] {
        w.doc.book = kxcore::symbols::SymbolBook::load(&paths);
    }
    // a symbol whose devices stand alone (no contacts, no further views): those the kloxy store swaps
    let devs = ewf.doc.devices();
    let alone = |sym: &str| {
        let of: Vec<_> = devs.placements().iter().filter(|p| p.symbol == sym).collect();
        !of.is_empty() && of.iter().all(|p| p.device.is_some_and(|d| devs.placements_of(d).count() == 1))
    };
    let mut symbols: Vec<String> = devs.placements().iter().map(|p| p.symbol.clone()).filter(|s| !s.is_empty()).collect();
    symbols.sort();
    symbols.dedup();
    let old = symbols.iter().find(|s| alone(s) && ewf.doc.book.find(s).is_some()).expect("a symbol of devices standing alone").clone();
    let old = old.as_str();
    let found = se::project_devices(&mut ewf, old);
    assert!(!found.is_empty());
    assert_eq!(se::project_devices(&mut k, old), found, "the same devices");
    let copy = se::copy_symbol(&mut ewf, old, Some(&lib.display().to_string())).unwrap();
    for w in [&mut ewf, &mut k] {
        w.doc.book = kxcore::symbols::SymbolBook::load(&paths);
        let msg = se::replace_in_project(w, old, &copy.id).unwrap();
        assert!(msg.starts_with(&format!("{} Geräte", found.len())), "{msg}");
    }
    for num in found.iter().map(|d| d.page).collect::<std::collections::BTreeSet<_>>() {
        assert_eq!(apart(&k, &ewf, num), Apart::default(), "the same sheet {num}");
    }
    assert_eq!(se::project_uses(&mut k, &copy.id), found.len());
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
        assert_eq!(se::project_uses(w, old), found.len(), "one undo step");
    }
}

/// Names of the connections of every terminal and cable symbol, by sheet and element.
fn connection_names(w: &Workspace) -> Vec<(i64, kxmodel::ElementId, Vec<String>)> {
    let strips = |m: &kxmodel::Sheet, n: i64| -> Vec<_> {
        m.devices.iter().filter(|d| matches!(d.class, kxmodel::Class::Terminal | kxmodel::Class::Cable)).map(|d| (n, d.id, d.pins.iter().map(|p| p.name.clone()).collect())).collect()
    };
    w.doc.page_nums().into_iter().flat_map(|n| strips(&w.doc.model(n).unwrap(), n)).collect()
}

/// Id and tag of every device of the project.
fn device_tags(w: &Workspace) -> Vec<(kxmodel::DeviceId, String)> {
    w.doc.devices().devices().iter().map(|d| (d.id, d.tag.clone())).collect()
}

/// Runs `cmd arg` on both stores; the answers must be the same, without the note of what an EWF project follows up in its
/// principle diagrams. Gives the answer.
fn same_answer(ewf: &mut Workspace, k: &mut Workspace, cmd: &str, arg: Option<&str>) -> kxcore::CommandOut {
    let (a, b) = (kxcore::exec_arg(ewf, cmd, arg), kxcore::exec_arg(k, cmd, arg));
    let said = |m: &str| m.split(" Nachgeführt:").next().unwrap_or_default().to_string();
    assert_eq!((a.ok, said(&a.message), a.changed.is_empty()), (b.ok, said(&b.message), b.changed.is_empty()), "{cmd} {arg:?}");
    b
}

/// Terminals of a strip and cores of a cable are numbered as the user asks, on both stores: the same names, the same answers,
/// refused input leaves no step, one undo step takes it back.
#[test]
fn terminals_and_cores_are_numbered_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-numbers");
    let start = connection_names(&k);
    assert_eq!(start, connection_names(&ewf));
    for (cmd, arg) in [
        ("term.number", "leiste=104X2;start=200;nur=ja"),
        ("term.number", "104X2;200"),
        ("term.number", "start=30"),
        ("cable.number", "kabel=104W2;start=7"),
        ("cable.number", "start=50"),
        ("term.number", "start=1;nur=nein"),
    ] {
        let before = connection_names(&k);
        let r = same_answer(&mut ewf, &mut k, cmd, Some(arg));
        assert!(r.ok, "{cmd} {arg}: {}", r.message);
        assert_eq!(connection_names(&k), connection_names(&ewf), "{cmd} {arg}");
        let done = !r.changed.is_empty();
        assert_eq!(done, connection_names(&k) != before, "{cmd} {arg}: a step only when a name changed");
        assert_eq!(ewf.flags().can_undo, k.flags().can_undo);
    }
    assert_ne!(connection_names(&k), start);
    // refused input: the same words, no step
    let steps = |w: &mut Workspace| (0..40).take_while(|_| w.undo()).count();
    for (cmd, arg) in [("term.number", "leiste=Y9"), ("term.number", "start=abc"), ("cable.number", "kabel=Y9")] {
        let r = same_answer(&mut ewf, &mut k, cmd, Some(arg));
        assert!(!r.ok, "{cmd} {arg}");
    }
    // every step that changed something is one undo step, back to the start on both stores
    let (a, b) = (steps(&mut ewf), steps(&mut k));
    assert_eq!(a, b, "the same number of undo steps");
    assert_eq!(connection_names(&k), start);
    assert_eq!(connection_names(&ewf), start);
}

/// Consecutive tags: with the path rule on, it would name the devices again after every step.
fn rule_off(w: &mut Workspace) {
    assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok);
}

/// Renumbering the devices per letter gives the same tags on both stores, in one undo step; a second run changes nothing.
#[test]
fn devices_are_renumbered_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair_with("kxs-projnum", rule_off);
    let start = device_tags(&k);
    assert_eq!(start, device_tags(&ewf));
    let r = same_answer(&mut ewf, &mut k, "proj.number", None);
    assert!(r.ok && r.message.contains("Kennzeichen neu nummeriert") && !r.changed.is_empty(), "{}", r.message);
    assert_ne!(device_tags(&k), start);
    assert_eq!(device_tags(&k), device_tags(&ewf));
    for num in ewf.doc.page_nums() {
        assert_eq!(apart(&k, &ewf, num).tags, Default::default(), "the tags drawn on sheet {num}");
    }
    let r = same_answer(&mut ewf, &mut k, "proj.number", None);
    assert!(r.changed.is_empty(), "{}", r.message);
    assert!(exec(&mut k, "file.save").ok);
    assert_eq!(device_tags(&Workspace::open(&p.path().with_extension("kxs"))), device_tags(&k), "kept in the saved schematic");
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    assert_eq!(device_tags(&k), start);
    assert_eq!(device_tags(&ewf), start);
    assert!(!k.flags().can_undo, "one step");
}

/// Break points are paired again on both stores: one that got another tag finds other counterparts, the same on both.
#[test]
fn break_points_are_paired_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-breaks", rule_off);
    type Links = Vec<(kxmodel::PlacementId, Option<kxmodel::PlacementId>, Option<kxmodel::PlacementId>)>;
    let links = |w: &Workspace| -> Links { w.doc.devices().placements().iter().filter(|p| p.class == kxmodel::Class::Break).map(|p| (p.id, p.master, p.partner)).collect() };
    assert!(!links(&k).is_empty(), "the sample has break points");
    let quiet = same_answer(&mut ewf, &mut k, "term.breaks", None);
    assert!(quiet.changed.is_empty(), "paired already: {}", quiet.message);
    assert_eq!(links(&k), links(&ewf));
    let paired = links(&k);
    // a break with another potential name finds other counterparts
    for w in [&mut ewf, &mut k] {
        let devs = w.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::Break && p.master.is_some() && !p.pins.is_empty()).expect("a paired break");
        let (page, id) = (b.page, b.id);
        let pin = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(id)).unwrap().pins[0].id;
        let renamed = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::SetPinName { sheet, pin, name: "ZZ".into() }).map(|_| ()));
        assert!(renamed.is_ok(), "{:?}", renamed.err());
    }
    assert_eq!(links(&k), links(&ewf));
    let r = same_answer(&mut ewf, &mut k, "term.breaks", None);
    assert!(r.ok && r.message.contains("Abbruchstellen-Verweise geändert") && !r.changed.is_empty(), "{}", r.message);
    assert_ne!(links(&k), paired);
    assert_eq!(links(&k), links(&ewf));
    assert!(same_answer(&mut ewf, &mut k, "term.breaks", None).changed.is_empty(), "paired now");
    // one undo step takes the pairing back, the rename stays
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    assert_eq!(links(&k), links(&ewf));
    assert_eq!(ewf.flags().can_undo, k.flags().can_undo);
}

/// What the structure dialogs and the page list show: the groups of plants, the properties of every page and the plant
/// and place of every device.
fn structure_state(w: &Workspace) -> (String, Vec<String>, Vec<(String, String, String)>) {
    let props = w.doc.page_nums().into_iter().filter_map(|n| w.doc.page_props(n)).map(|p| format!("{p:?}")).collect();
    let mut devices: Vec<(String, String, String)> = w.doc.devices().devices().iter().map(|d| (d.tag.clone(), d.plant.clone(), d.place.clone())).collect();
    devices.sort();
    (format!("{:?}", w.doc.structure_info().groups), props, devices)
}

/// New plants, changing plant and place of pages, and the levels work on a kloxy schematic as on its original; each
/// change is one undo step and a saved schematic keeps it.
#[test]
fn plants_and_levels_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-plants");
    let form = p.dir().join("form.ewd");
    ewf.doc.save_template(102, &form).expect("a form");
    let start = structure_state(&k);
    assert_eq!(start, structure_state(&ewf));
    let pages = k.info().pages.len();

    let new = format!("anl=H12;ort=SGK01;name=Heizgruppe Nord;erstes=300;blaetter=Erstes|Zweites|Drittes;formular={}", form.display());
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.plant.new", Some(&new));
        assert!(r.ok, "{}", r.message);
        assert!(r.changed.contains(&300) && r.changed.contains(&302), "{:?}", r.changed);
    }
    assert_eq!(structure_state(&k), structure_state(&ewf));
    assert_eq!(k.info().pages.len(), pages + 3);
    assert!(k.doc.structure_info().groups.iter().any(|g| g.anl == "H12" && g.ort == "SGK01" && g.name == "Heizgruppe Nord" && g.pages.len() == 3));

    // plant and place of a page with devices: the devices follow
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.plant.change", Some("von=102;bis=102;anl=H77;ort=SGK09"));
        assert!(r.ok && r.message.contains("geändert"), "{}", r.message);
    }
    assert_eq!(structure_state(&k), structure_state(&ewf));
    assert!(k.doc.devices().devices().iter().any(|d| d.plant == "H77" && d.place == "SGK09"), "devices on the page took plant and place");
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.plant.change", Some("von=102;bis=102;anl=H77"));
        assert!(r.ok && r.message.contains("schon so"), "{}", r.message);
        assert!(!kxcore::exec_arg(w, "proj.plant.change", Some("von=102;bis=102")).ok, "nothing to change");
        assert!(!kxcore::exec_arg(w, "proj.plant.change", Some("von=900;bis=999;anl=H1")).ok, "no such pages");
    }

    // the levels: an own record on kloxy, the plant model on EWF
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.levels", Some("fn:H12=0100;ort:SGK01=B1.E2"));
        assert!(r.ok, "{}", r.message);
        assert!(!kxcore::exec_arg(w, "proj.levels", Some("fn:H99=1")).ok);
    }
    let (a, b) = (k.doc.levels(), ewf.doc.levels());
    assert_eq!((format!("{:?}", a.plants), format!("{:?}", a.places), a.example), (format!("{:?}", b.plants), format!("{:?}", b.places), b.example));
    assert!(a.plants.iter().any(|p| p.anl == "H12" && p.function == "0100" && p.name == "Heizgruppe Nord"));

    // a saved schematic keeps all of it
    assert!(exec(&mut k, "file.save").ok);
    let again = Workspace::open(&p.path().with_extension("kxs"));
    assert_eq!(structure_state(&again), structure_state(&k));
    assert_eq!(again.doc.levels().example, k.doc.levels().example);

    // levels, plant change and new plant are three undo steps on kloxy: each takes back only itself
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(k.doc.levels().plants.iter().all(|p| p.function.is_empty()), "the levels are back");
    assert!(k.doc.levels().plants.iter().any(|p| p.anl == "H12" && p.name == "Heizgruppe Nord"), "the plant name stays");
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(k.doc.devices().devices().iter().all(|d| d.plant != "H77"));
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(structure_state(&k), start);
    assert!(k.doc.levels().plants.iter().all(|p| p.anl != "H12"), "the name went with the sheets");
    assert!(exec(&mut k, "edit.redo").ok);
    assert!(k.doc.structure_info().groups.iter().any(|g| g.anl == "H12" && g.name == "Heizgruppe Nord"));
}

/// The properties and the kind of a page work on a kloxy schematic as on its original; a template is made of an EWF
/// page only.
#[test]
fn page_properties_and_kind_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-props");
    let num = 102;
    let start = structure_state(&k);
    assert_eq!(start, structure_state(&ewf));
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "sheet.props", Some("blatt=102;titel=Neuer Titel;index=b;anl=H5;ort=E1"));
        assert!(r.ok, "{}", r.message);
        let again = kxcore::exec_arg(w, "sheet.props", Some("blatt=102;titel=Neuer Titel"));
        assert!(again.message.contains("unverändert"), "{}", again.message);
        assert!(!kxcore::exec_arg(w, "sheet.props", Some("blatt=102;titel=  ")).ok);
        assert!(!kxcore::exec_arg(w, "sheet.props", Some("blatt=102;anl=H 5")).ok);
        assert!(!kxcore::exec_arg(w, "sheet.props", Some("blatt=999;titel=x")).ok);
    }
    assert_eq!(structure_state(&k), structure_state(&ewf));
    let props = k.doc.page_props(num).unwrap();
    assert_eq!((props.title.as_str(), props.idx.as_str(), props.anl.as_str(), props.ort.as_str()), ("Neuer Titel", "b", "H5", "E1"));
    assert_eq!(k.info().pages.iter().find(|p| p.num == num).unwrap().title, "Neuer Titel");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!(structure_state(&k), start);
    assert_eq!(structure_state(&ewf), start);

    // the kind: chosen, shown in the page list, kept by saving; on kloxy one undo step
    let kind = |w: &Workspace| (w.doc.page_props(num).unwrap().kind, w.info().pages.iter().find(|p| p.num == num).unwrap().kind, w.doc.is_principle_sheet(num));
    assert_eq!(kind(&k), kind(&ewf));
    assert_eq!(kind(&k), ("auto", "elektro", false));
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "sheet.kind", Some("blatt=102;art=prinzip"));
        assert!(r.ok, "{}", r.message);
        assert!(kxcore::exec_arg(w, "sheet.kind", Some("blatt=102;art=prinzip")).message.contains("schon"));
        assert!(!kxcore::exec_arg(w, "sheet.kind", Some("blatt=102;art=quatsch")).ok);
        assert!(!kxcore::exec_arg(w, "sheet.kind", Some("blatt=999;art=auto")).ok);
    }
    assert_eq!(kind(&k), kind(&ewf));
    assert_eq!(kind(&k), ("prinzip", "prinzip", true));
    assert!(exec(&mut k, "file.save").ok);
    assert_eq!(kind(&Workspace::open(&p.path().with_extension("kxs"))), ("prinzip", "prinzip", true), "saved with the sheet");
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(kind(&k), ("auto", "elektro", false), "one undo step");
    assert!(exec(&mut k, "edit.redo").ok);
    for w in [&mut ewf, &mut k] {
        assert!(kxcore::exec_arg(w, "sheet.kind", Some("blatt=102;art=elektro")).ok);
    }
    assert_eq!(kind(&k), kind(&ewf));
    assert_eq!(kind(&k), ("elektro", "elektro", false));
    for w in [&mut ewf, &mut k] {
        assert!(kxcore::exec_arg(w, "sheet.kind", Some("blatt=102;art=auto")).ok);
    }
    assert_eq!(kind(&k), ("auto", "elektro", false));
    assert_eq!(kind(&k), kind(&ewf));

    // a kloxy sheet is saved as a kloxy template under the name asked for
    let target = p.dir().join("vorlage.ewd");
    let r = kxcore::exec_arg(&mut k, "sheet.template", Some(&format!("blatt=102;datei={}", target.display())));
    assert!(r.ok, "{}", r.message);
    let file = p.dir().join("vorlage.kxt");
    assert!(file.is_file() && !target.exists(), "{}", r.message);
    let again = kxcore::exec_arg(&mut k, "sheet.template", Some(&format!("blatt=102;datei={}", target.display())));
    assert!(!again.ok && again.message.contains("gibt es schon"), "{}", again.message);
    assert!(kxkxp::template::SheetTemplate::load(&file).is_ok(), "the file reads back as a template");
}

/// A catalog with one product (two terminals) in a folder of `t`; its folder and the id of the product.
fn article_catalog(t: &kxtest::Temp, symbol: &str) -> (std::path::PathBuf, String) {
    let dir = t.join("Katalog");
    kxcatalog::Catalog::init_with_seed(&dir, &kxcatalog::Author("Test".into())).unwrap();
    let input = kxcore::catalog_edit::ProductInput {
        maker: "Schneider".into(),
        typ: "GV2-TEST9".into(),
        aggregate_type: "aggr.pu".into(),
        article_no: "A-1".into(),
        signal: "Kontakt".into(),
        terminals: "A1, A2".into(),
        symbol: symbol.into(),
        ..Default::default()
    };
    let id = kxcore::catalog_edit::save_product(Some(&dir), &input).unwrap().id;
    (dir, id)
}

/// Tag, article and pin names of the devices of a sheet, in drawing order.
fn articles(w: &Workspace, num: i64) -> Vec<(String, String, Vec<String>)> {
    w.doc.model(num).unwrap().devices.iter().map(|d| (d.tag().to_string(), d.article.clone(), d.pins.iter().map(|p| p.name.clone()).collect())).collect()
}

/// Runs `cmd arg` in both workspaces; the answers must be the same.
fn run_both(ewf: &mut Workspace, k: &mut Workspace, cmd: &str, arg: &str) -> kxcore::CommandOut {
    let a = kxcore::exec_arg(ewf, cmd, Some(arg));
    let b = kxcore::exec_arg(k, cmd, Some(arg));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message), "{cmd} {arg}");
    a
}

/// The type of a device and the pin names its article gives are set the same on both stores, each one undo step.
#[test]
fn the_article_commands_set_type_and_pin_names_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let t = kxtest::Temp::new("kxs-article");
    let (cat, id) = article_catalog(&t, "");
    let (mut ewf, mut k, _p) = pair("kxs-article");
    let num = 102;
    // nothing selected, or a product the catalog lacks: refused the same, no step
    run_both(&mut ewf, &mut k, "dev.type", "typ=X1");
    let q4 = symbol_of(&k, num, "-102Q4");
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [q4]);
    }
    let r = run_both(&mut ewf, &mut k, "dev.article", &format!("produkt=gibtsnicht;katalog={}", cat.display()));
    assert!(!r.ok && !k.flags().can_undo);
    let start = articles(&k, num);
    assert_eq!(start, articles(&ewf, num));
    let mut seen = vec![start];
    let steps = [
        ("dev.article", format!("produkt={id};katalog={}", cat.display())),
        ("dev.type", "typ=XY-1".to_string()),
        ("dev.type", format!("typ=GV2-TEST9;katalog={}", cat.display())),
        ("dev.type", "typ=".to_string()),
    ];
    for (cmd, arg) in &steps {
        let r = run_both(&mut ewf, &mut k, cmd, arg);
        assert!(r.ok, "{cmd} {arg}: {}", r.message);
        assert_eq!(articles(&k, num), articles(&ewf, num), "{cmd} {arg}");
        assert_ne!(Some(&articles(&k, num)), seen.last(), "{cmd} {arg} changed the sheet");
        seen.push(articles(&k, num));
    }
    // the product wrote its type and its two terminal names on the first pins
    assert_eq!(seen[1][seen[1].iter().position(|d| d.0 == "-102Q4").unwrap()].1, "GV2-TEST9");
    let q4_pins = |s: &Vec<(String, String, Vec<String>)>| s.iter().find(|d| d.0 == "-102Q4").unwrap().2.clone();
    assert_eq!(&q4_pins(&seen[1])[..2], ["A1", "A2"]);
    // undo takes the steps back one by one
    for want in seen.iter().rev().skip(1) {
        assert!(exec(&mut k, "edit.undo").ok);
        assert_eq!(&articles(&k, num), want);
    }
    assert!(!k.flags().can_undo, "one step for each command");
}

/// A device placed from an article carries its type and terminal names, in the step of placing.
#[test]
fn placing_a_device_from_an_article_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let t = kxtest::Temp::new("kxs-place-article");
    let (mut ewf, mut k, _p) = pair_with("kxs-place-article", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let symbol = ewf.doc.book.search("schütz", false, 5).first().expect("a contactor symbol").id.clone();
    article_catalog(&t, &symbol);
    kxcore::settings::update(&serde_json::json!({ "paths": { "company_dir": t.path().display().to_string() } })).unwrap();
    let num = 102;
    let paper = ewf.doc.header(num).unwrap().paper;
    let at = [paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3];
    let start = articles(&k, num);
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "tool.place.article", Some("GV2-TEST9"));
        assert!(r.ok, "{}", r.message);
        w.input(ev("move", num, at));
        let out = w.input(ev("down", num, at));
        assert!(out.committed.is_some(), "{}", out.message);
    }
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_eq!(articles(&k, num), articles(&ewf, num));
    let placed = articles(&k, num).into_iter().find(|d| d.1 == "GV2-TEST9").expect("the new device has the article");
    assert_eq!(&placed.2[..2], ["A1", "A2"]);
    assert_eq!(articles(&k, num).len(), start.len() + 1);
    // the type belongs to the step of placing
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(articles(&k, num), start);
}

/// A further terminal goes to the main terminal of another strip: the same register and sheet on both stores.
#[test]
fn a_part_symbol_is_handed_to_another_main_device_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-aux");
    let num = 102;
    let m = ewf.doc.model(num).unwrap();
    let part = m.devices.iter().find(|d| d.role == kxmodel::Role::Part && d.class == kxmodel::Class::Terminal).expect("a further terminal").clone();
    let sym = part.symbol;
    // a main device is no part symbol
    let main = m.devices.iter().find(|d| d.role == kxmodel::Role::Main).unwrap().symbol;
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [main]);
    }
    let r = run_both(&mut ewf, &mut k, "dev.aux", "master=1");
    assert!(!r.ok && r.message.contains("kein Teilsymbol"), "{}", r.message);
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [sym]);
    }
    // without a name the command lists the strips it could go to
    let r = kxcore::exec_arg(&mut ewf, "dev.aux", None);
    let r2 = kxcore::exec_arg(&mut k, "dev.aux", None);
    assert!(!r.ok && r.message.contains("Zu welchem Gerät"), "{}", r.message);
    assert_eq!(r.message, r2.message);
    let register = |w: &Workspace| (views_of(w), tags(w, num), w.doc.book().unwrap().devices().placement(part.placement.unwrap()).map(|p| p.master));
    let start = register(&k);
    assert_eq!(start, register(&ewf));
    let own = start.2.flatten().expect("the part belongs to a main device");
    let cands = k.aux_candidates().unwrap();
    let listed = |c: &[kxcore::articles::MasterCand]| c.iter().map(|m| (m.sym, m.tag.clone(), m.page)).collect::<Vec<_>>();
    assert_eq!(listed(&cands), listed(&ewf.aux_candidates().unwrap()));
    // the same main device again: nothing to do
    let r = run_both(&mut ewf, &mut k, "dev.aux", &format!("master={own}"));
    assert!(r.ok && r.message.contains("gehört schon"), "{}", r.message);
    assert!(!k.flags().can_undo);
    let own_tag = cands.iter().find(|c| c.sym == own).map(|c| c.tag.clone()).unwrap_or_default();
    let other = cands.iter().find(|c| c.sym != own && c.tag != own_tag).expect("a second main device").tag.clone();
    let r = run_both(&mut ewf, &mut k, "dev.aux", &format!("master={}", other.trim()));
    assert!(r.ok && r.message.contains("gehört jetzt zu"), "{}", r.message);
    assert_eq!(register(&k), register(&ewf));
    assert_ne!(register(&k), start);
    assert!(!run_both(&mut ewf, &mut k, "dev.aux", "master=-NIX9").ok);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(register(&k), start);
    assert!(!k.flags().can_undo);
}

/// A field feeder set by a click is the same on both stores, one undo step.
#[test]
fn the_feeder_tool_sets_a_field_feeder_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-feeder");
    let num = 102;
    let name = ewf.doc.field_devices().first().map(|d| d.name.clone()).expect("field devices in the libraries");
    let paper = ewf.doc.header(num).unwrap().paper;
    let at = [paper[0] + paper[2] * 0.75, paper[1] + paper[3] * 0.4];
    let start = (state(&k, num), tags(&k, num));
    let mut previews = Vec::new();
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "tool.feeder", Some(&name));
        assert!(r.ok && r.ghost.is_some(), "{}", r.message);
        let mv = w.input(ev("move", num, at));
        previews.push((mv.feeder.clone(), mv.preview.clone()));
        let out = w.input(ev("down", num, at));
        assert!(out.committed.is_some(), "{}", out.message);
    }
    assert!(previews[0].0.is_some() && !previews[0].1.is_empty(), "a preview");
    assert_eq!(previews[0], previews[1]);
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert!(tags(&k, num).len() > start.1.len() + 3, "the device, the cable and the terminals");
    assert_eq!(k.view.selection().len(), ewf.view.selection().len());
    assert!(!kxcore::exec_arg(&mut k, "tool.feeder", Some("Gibt es nicht")).ok);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!((state(&k, num), tags(&k, num)), start, "one step takes the whole feeder back");
    assert!(!k.flags().can_undo);
}

/// Proposed straight connections for a sheet, and drawing them with Enter, are the same on both stores.
#[test]
fn connection_proposals_are_drawn_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-auto");
    // a sheet with proposals: a device with free pins, set down at a free spot
    let num = 102;
    let paper = ewf.doc.header(num).unwrap().paper;
    let id = ewf.doc.book.search("schliesser", false, 5).first().expect("a symbol").id.clone();
    let at = [paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3];
    let height = |w: &Workspace| {
        let d = w.doc.model(num).unwrap().devices.last().unwrap().clone();
        let ys: Vec<f64> = d.pins.iter().map(|p| p.at[1]).collect();
        ys.iter().cloned().fold(f64::MIN, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min)
    };
    // a second device right above the first: their pins are in line
    for w in [&mut ewf, &mut k] {
        assert!(kxcore::exec_arg(w, "tool.place", Some(&id)).ok);
        w.input(ev("move", num, at));
        assert!(w.input(ev("down", num, at)).committed.is_some());
        let up = [at[0], at[1] + height(w) * 2.0];
        w.input(ev("move", num, up));
        assert!(w.input(ev("down", num, up)).committed.is_some());
        exec(w, "tool.select");
    }
    let placed = state(&k, num);
    let (a, b) = (exec(&mut ewf, "auto.page"), exec(&mut k, "auto.page"));
    assert!(a.ok, "{}", a.message);
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    let links = ewf.auto_links().expect("proposals");
    assert_eq!(Some(&links), k.auto_links().as_ref());
    let (a, b) = (exec(&mut ewf, "auto.accept"), exec(&mut k, "auto.accept"));
    assert!(a.ok && a.message.contains("Verbindung(en) gezogen"), "{}", a.message);
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_ne!(wires(&k, num).len(), 0);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(state(&k, num), placed, "one step takes the connections back");
    // nothing proposed: Enter says so
    let (a, b) = (exec(&mut ewf, "auto.accept"), exec(&mut k, "auto.accept"));
    assert!(!a.ok && a.message.contains("Keine Verbindungen"), "{}", a.message);
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
}

/// Title and index of a sheet are changed from its form field the same on both stores; the rest of the fields stay
/// with EWF.
#[test]
fn form_fields_change_the_title_and_index_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-field");
    let num = 102;
    let heads = |w: &Workspace| w.info().pages.into_iter().map(|p| (p.num, p.title)).collect::<Vec<_>>();
    let index = |w: &Workspace| w.doc.book().unwrap().head(w.doc.sheet_id(num).unwrap()).unwrap().index;
    let start = heads(&k);
    assert_eq!(start, heads(&ewf));
    let r = run_both(&mut ewf, &mut k, "form.field", &format!("blatt={num};feld=Pge_tit_0;wert=Lüfter neu"));
    assert!(r.ok && r.message.contains("geändert"), "{}", r.message);
    assert_eq!(heads(&k), heads(&ewf));
    assert!(heads(&k).contains(&(num, "Lüfter neu".to_string())));
    let r = run_both(&mut ewf, &mut k, "form.field", &format!("blatt={num};feld=Pge_idx;wert=B"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((index(&k), index(&ewf)), ("B".to_string(), "B".to_string()));
    // unchanged and refused values leave no step
    let r = run_both(&mut ewf, &mut k, "form.field", &format!("blatt={num};feld=Pge_idx;wert=B"));
    assert!(r.ok && r.message.contains("unverändert"), "{}", r.message);
    assert!(!run_both(&mut ewf, &mut k, "form.field", &format!("blatt={num};feld=Pge_tit_0;wert=")).ok);
    assert!(!run_both(&mut ewf, &mut k, "form.field", &format!("blatt={num};feld=Pge_idx;wert=ein viel zu langer Index")).ok);
    // plant, place and the free fields move more than the head: EWF only
    let r = kxcore::exec_arg(&mut k, "form.field", Some(&format!("blatt={num};feld=Pro_0;wert=1")));
    assert!(!r.ok && r.message.contains("nur für den Titel und den Index"), "{}", r.message);
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    assert_eq!(heads(&k), start);
    assert_eq!(index(&k), "-");
    assert!(!k.flags().can_undo);
}

/// Rails and a package under them on an electrical sheet without rails are the same on both stores, each one undo step.
#[test]
fn rails_and_packages_are_set_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-insert", |w| assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok));
    let has_rails = |w: &Workspace, p: i64| w.doc.model(p).is_some_and(|m| !kxsdk::wiring::kits::rails_of(&m).is_empty());
    // the sheet layout of a project is learned from EWF drawings only: a kloxy sheet takes the terminal row it shows
    let has_row = |w: &Workspace, p: i64| w.doc.model(p).is_some_and(|m| kxsdk::wiring::feeder::layout_of(&m).is_some());
    let num = k.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).find(|p| !has_rails(&k, *p) && has_row(&k, *p)).expect("an electrical sheet without rails and with a terminal row");
    for w in [&mut ewf, &mut k] {
        w.view.set_sel_page(num);
    }
    let start = (state(&k, num), tags(&k, num));
    let r = run_both(&mut ewf, &mut k, "insert.net", "");
    assert!(r.ok, "{}", r.message);
    assert!(has_rails(&k, num));
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    let rails = (state(&k, num), tags(&k, num));
    assert!(!run_both(&mut ewf, &mut k, "insert.net", "").ok, "the rails are there already");
    let r = run_both(&mut ewf, &mut k, "insert.kit", "Motorabgang 3~@400");
    assert!(r.ok, "{}", r.message);
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert!(tags(&k, num).len() > rails.1.len(), "the package has devices");
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!((state(&k, num), tags(&k, num)), rails);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!((state(&k, num), tags(&k, num)), start);
    assert!(!k.flags().can_undo);
}

/// The potentials as a comparable value: per potential its page nets (sheet, wires, junctions, pin elements and names)
/// and the names the interruption points give it.
fn potential_shapes(w: &mut Workspace) -> std::collections::BTreeSet<String> {
    let pot = w.doc.potentials().expect("potentials");
    let mut by: std::collections::BTreeMap<usize, Vec<String>> = Default::default();
    for ((page, k), id) in &pot.of_net {
        let net = &pot.graphs[page].nets[*k];
        let pins: std::collections::BTreeSet<_> = net.pins.iter().map(|p| (p.obj, p.sym, p.name.clone())).collect();
        by.entry(*id).or_default().push(format!("{page}:{:?}{:?}{pins:?}", net.wires, net.dots));
    }
    by.into_iter()
        .map(|(id, mut nets)| {
            nets.sort();
            format!("{nets:?} {}", pot.name(id))
        })
        .collect()
}

/// The potentials of a kloxy schematic are those of its original: the same joined nets with the same names, and the same
/// facts about every placement.
#[test]
fn the_potentials_of_a_kloxy_schematic_are_those_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-potentials");
    let (a, b) = (potential_shapes(&mut ewf), potential_shapes(&mut k));
    assert!(a.len() > 20, "the sample has potentials: {}", a.len());
    assert_eq!(b, a);
    let (pa, pb) = (ewf.doc.potentials().unwrap(), k.doc.potentials().unwrap());
    assert!(pa.names.values().any(|n| n.contains("L1")), "named potentials: {:?}", pa.names);
    assert_eq!(pb.names, pa.names);
    assert_eq!(pb.of_net, pa.of_net, "the same potential numbers");
    assert_eq!(pb.sym_pins.len(), pa.sym_pins.len());
    // only the contacts read the library name (make or break), only they and the interruption points the main symbol (a contact
    // follows its coil, a break joins its counterpart); the other placements say them differently in the two formats
    // (an EWF file keeps a tag as name of a terminal, a kloxy file names the main symbol of more parts); all else must be equal
    let plain = |f: &kxmodel::PlacementFacts| {
        let reads = f.family.group() == "Kon" || f.class.is_reference();
        kxmodel::PlacementFacts {
            name: if f.family.group() == "Kon" && f.role == kxmodel::Role::Part { f.name.clone() } else { String::new() },
            master: if reads { f.master } else { None },
            ..f.clone()
        }
    };
    for (sym, fact) in &pa.facts {
        assert_eq!(pb.facts.get(sym).map(plain), Some(plain(fact)), "what {sym:?} is");
    }
    // asked again without a change, the same potentials
    assert!(std::sync::Arc::ptr_eq(&pb, &k.doc.potentials().unwrap()));
    // a change builds them anew, and they stay the same on both stores: an interruption point named otherwise
    for w in [&mut ewf, &mut k] {
        let devs = w.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::Break && p.master.is_some() && !p.pins.is_empty()).expect("a paired break");
        let (page, id) = (b.page, b.id);
        let pin = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(id)).unwrap().pins[0].id;
        let renamed = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::SetPinName { sheet, pin, name: "ZZ".into() }).map(|_| ()));
        assert!(renamed.is_ok(), "{:?}", renamed.err());
    }
    let (a, b) = (potential_shapes(&mut ewf), potential_shapes(&mut k));
    assert!(a.iter().any(|s| s.ends_with("ZZ")), "the new name shows");
    assert_eq!(b, a);
}

/// Takes a wire away from the original, so that the connection check finds open ends and unconnected pins.
fn cut_a_wire(w: &mut Workspace) {
    let m = w.doc.model(102).unwrap();
    let wire = m.wires.iter().find(|x| x.horizontal() && (x.b[0] - x.a[0]).abs() > 30.0).expect("a wire on sheet 102").id;
    w.select_ids(102, [wire]);
    assert!(exec(w, "mod.delete").ok);
}

/// What the connection check found, as comparable lines.
fn finding_lines(w: &mut Workspace) -> Vec<String> {
    let mut v: Vec<String> = w
        .doc
        .connection_findings()
        .expect("findings")
        .iter()
        .map(|f| format!("{:?} {} {:?} {:?} {}", f.severity, f.page, f.objs, f.at.map(|p| [(p[0] * 10.0).round(), (p[1] * 10.0).round()]), f.text))
        .collect();
    v.sort();
    v
}

/// The connection check finds the same on a kloxy schematic as on its original, and the command answers the same.
#[test]
fn the_connection_check_finds_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-connections", cut_a_wire);
    let found = finding_lines(&mut ewf);
    assert!(found.iter().any(|l| l.starts_with("Warning") || l.starts_with("Error")), "the cut wire shows: {found:?}");
    assert!(found.iter().any(|l| l.contains("nicht angeschlossen")), "an open pin: {found:?}");
    assert_eq!(finding_lines(&mut k), found);
    let r = same_answer(&mut ewf, &mut k, "check.connections", None);
    assert!(r.ok && r.message.contains("Verbindungen geprüft") && r.changed.is_empty(), "{}", r.message);
    assert!(!k.flags().can_undo || ewf.flags().can_undo, "checking is no step");
}

/// The cable list is the same on a kloxy schematic as on its original, and the command names the same cables.
#[test]
fn the_cable_list_is_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-cables");
    let cores = |w: &mut Workspace| kxcore::terms::cable_cores(w).into_iter().map(|c| (c.cable, c.typ, c.section, c.core, c.color, c.from, c.to, c.potential, c.page, c.sym)).collect::<Vec<_>>();
    let list = cores(&mut ewf);
    assert!(list.len() >= 4 && list.iter().any(|c| !c.5.is_empty() && !c.6.is_empty()), "cores with both ends: {list:?}");
    assert_eq!(cores(&mut k), list);
    let r = same_answer(&mut ewf, &mut k, "cable.cable", None);
    assert!(r.ok && r.message.contains("Adern"), "{}", r.message);
    let r = same_answer(&mut ewf, &mut k, "cable.cable", Some("W4"));
    assert!(r.ok, "{}", r.message);
    assert!(!same_answer(&mut ewf, &mut k, "cable.cable", Some("gibtesnicht")).message.contains("Adern,"), "a filter without a hit");
}

/// What the switched-on sheet shows, as a value that does not depend on the store (the change counter does).
fn sim_picture(w: &mut Workspace) -> serde_json::Value {
    let mut v = serde_json::to_value(w.sim_view().expect("view")).unwrap();
    v.as_object_mut().unwrap().remove("gen");
    v
}

/// Switching on, tripping a protective device and resetting give the same on a kloxy schematic as on its original.
#[test]
fn switching_the_schematic_on_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-sim");
    for w in [&mut ewf, &mut k] {
        assert!(!w.doc.sim_on());
    }
    let r = same_answer(&mut ewf, &mut k, "sim.toggle", Some("ein"));
    assert!(r.ok && r.message.contains("eingeschaltet"), "{}", r.message);
    assert!(ewf.doc.sim_on() && k.doc.sim_on());
    let idle = sim_picture(&mut k);
    assert_eq!(idle, sim_picture(&mut ewf));
    let live = idle["pages"].as_array().unwrap().iter().flat_map(|p| p["wires"].as_array().unwrap()).filter(|g| !g["live"].as_array().unwrap().is_empty()).count();
    assert!(live > 0, "the supply reaches wires");
    // the devices a person can operate are the same; trip the first protective device
    let devices = |w: &mut Workspace| -> Vec<(i64, kxmodel::PlacementId, String, String)> {
        (101..=105).flat_map(|p| w.sim_devices(p, None).unwrap().into_iter().map(|d| (d.page, d.sym, d.tag, d.state)).collect::<Vec<_>>()).collect()
    };
    let before = devices(&mut ewf);
    assert!(before.len() > 3, "devices to operate: {before:?}");
    assert_eq!(devices(&mut k), before);
    let (page, sym, ..) = before.iter().find(|d| d.3 == "ein").cloned().unwrap_or_else(|| panic!("a protective device that is on: {before:?}"));
    let (a, b) = (ewf.sim_operate(sym, page, false).unwrap(), k.sim_operate(sym, page, false).unwrap());
    assert!(a.handled && a.message.contains("ausgelöst"), "{}", a.message);
    assert_eq!(b.message, a.message);
    let (pressed, other) = (sim_picture(&mut k), sim_picture(&mut ewf));
    assert_eq!(pressed, other);
    assert_ne!(pressed, idle, "tripping changes the picture");
    assert_eq!(devices(&mut k), devices(&mut ewf));
    // reset: the first picture again, and neither store changed the schematic
    let r = same_answer(&mut ewf, &mut k, "sim.reset", None);
    assert!(r.ok, "{}", r.message);
    assert_eq!(sim_picture(&mut k), idle);
    assert_eq!(sim_picture(&mut ewf), idle);
    assert!(!k.info().dirty && !k.flags().can_undo, "switching changes nothing");
    let r = same_answer(&mut ewf, &mut k, "sim.toggle", Some("aus"));
    assert!(r.ok && !k.doc.sim_on());
}

/// The wire numbers written on a sheet, as comparable values: page, text, corner.
fn wire_number_texts(w: &mut Workspace) -> Vec<(i64, String, i64, i64)> {
    let mut v = Vec::new();
    for page in w.doc.page_nums() {
        let Some(m) = w.doc.model(page) else { continue };
        for t in m.texts.iter().filter(|t| t.placement.is_none() && (t.size - kxmodel::wirelist::WIRE_NUMBER_SIZE).abs() < 0.01) {
            v.push((page, t.text.clone(), (t.at[0] * 10.0).round() as i64, (t.at[1] * 10.0).round() as i64));
        }
    }
    v.sort();
    v
}

/// Wire numbers are written and removed the same on a kloxy schematic as on its original, each as one undo step, and a second
/// run replaces the numbers of the first.
#[test]
fn wire_numbers_are_written_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-wirenums");
    let none = wire_number_texts(&mut ewf);
    assert_eq!(wire_number_texts(&mut k), none);
    let r = same_answer(&mut ewf, &mut k, "cable.wirenums", Some("vorsatz=W;start=1"));
    assert!(r.ok && r.message.contains("Leiternummern gesetzt"), "{}", r.message);
    let written = wire_number_texts(&mut ewf);
    assert!(written.len() > none.len() + 5, "numbers are written: {}", written.len());
    assert_eq!(wire_number_texts(&mut k), written);
    // a second run with another start replaces the old numbers instead of adding to them
    let r = same_answer(&mut ewf, &mut k, "cable.wirenums", Some("vorsatz=X;start=50"));
    assert!(r.ok, "{}", r.message);
    let again = wire_number_texts(&mut ewf);
    assert_eq!(again.len(), written.len());
    assert!(again.iter().any(|t| t.1 == "X50") && !again.iter().any(|t| t.1 == "W1"), "numbers of the first run are gone: {again:?}");
    assert_eq!(wire_number_texts(&mut k), again);
    // one undo step takes the second run back
    assert!(ewf.undo() && k.undo());
    assert_eq!(wire_number_texts(&mut k), wire_number_texts(&mut ewf));
    assert_eq!(wire_number_texts(&mut k), written);
    // removing leaves none
    let r = same_answer(&mut ewf, &mut k, "cable.wirenums", Some("entfernen"));
    assert!(r.ok && r.message.contains("entfernt"), "{}", r.message);
    assert_eq!(wire_number_texts(&mut k), none);
    assert_eq!(wire_number_texts(&mut ewf), none);
    let r = same_answer(&mut ewf, &mut k, "cable.wirenums", Some("entfernen"));
    assert!(r.ok && r.message.contains("keine"), "nothing left to remove: {}", r.message);
}

/// Where the principle sheet has room for a short pipe: below its lowest element, at the paper's left edge.
fn free_stretch(w: &Workspace, num: i64) -> ([f64; 2], [f64; 2]) {
    let paper = w.doc.header(num).unwrap().paper;
    let from = [paper[0] + paper[2] * 0.06, paper[1] + paper[3] * 0.06];
    (from, [from[0] + 60.0, from[1]])
}

/// What a pipe command leaves on a sheet: drawing order, wires and texts, and what the style of every wire says.
fn pipework(w: &Workspace, num: i64) -> (State, Vec<(kxmodel::ElementId, Option<String>)>) {
    let table = kxsdk::principle::media::MediaTable::default();
    let looks = w.doc.appearances(num);
    let media = w.doc.model(num).unwrap().wires.iter().map(|x| (x.id, looks.get(&x.id).and_then(|a| a.stroke.as_ref()).and_then(|s| table.medium_of_stroke(s)).map(|m| m.name.to_string()))).collect();
    (state(w, num), media)
}

/// A pipe is drawn with a medium, a flow arrow and a short name the same on both stores, each one undo step; refused
/// input leaves no step.
#[test]
fn pipes_are_drawn_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-pipe");
    let num = 100;
    let (from, to) = free_stretch(&ewf, num);
    let ports = |w: &Workspace| kxcore::principle::pipe_ports(w, num).into_iter().map(|p| (p.pt, p.sym)).collect::<Vec<_>>();
    assert!(!ports(&k).is_empty());
    assert_eq!(ports(&k), ports(&ewf), "the pipe connections of the sheet");
    let start = pipework(&k, num);
    assert_eq!(start, pipework(&ewf, num));
    let plan = |w: &mut Workspace| kxcore::principle::pipe_plan(w, num, from, [to[0] + 1.0, to[1] + 2.0], Some("HV"), None);
    assert_eq!(plan(&mut ewf), plan(&mut k));
    assert_eq!(start, pipework(&k, num), "a plan changes nothing");
    let arg = format!("blatt={num};medium=Heizung Vorlauf;von={},{};nach={},{};pfeil=vor;kuerzel=ja", from[0], from[1], to[0], to[1]);
    let r = same_answer(&mut ewf, &mut k, "pr.pipe", Some(&arg));
    assert!(r.ok && r.message.contains("Heizung Vorlauf") && r.message.contains("Fliesspfeil") && r.message.contains("Kürzel"), "{}", r.message);
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    let drawn = pipework(&k, num);
    assert_eq!(drawn, pipework(&ewf, num));
    assert!(drawn.1.iter().any(|w| w.1.as_deref() == Some("Heizung Vorlauf")), "the pipe carries its medium");
    assert!(drawn.0 .2.contains(&"HV".to_string()), "the short name");
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(pipework(&k, num), start, "one step takes the pipe back");
    assert!(!k.flags().can_undo);
    // refused: not a principle sheet, no end, an unknown medium, an arrow without a medium
    for arg in ["blatt=102;medium=HV;von=100,100;nach=200,200", "blatt=100", "blatt=100;medium=Zauberwasser;von=100,100;nach=200,200", "blatt=100;von=100,100;nach=200,200;pfeil=vor"] {
        let r = same_answer(&mut ewf, &mut k, "pr.pipe", Some(arg));
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    assert_eq!(pipework(&k, num), start);
    assert!(!k.flags().can_undo);
}

/// The pipe tool previews a route under the pointer and draws it with two clicks, the same on both stores.
#[test]
fn the_pipe_tool_draws_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-pipetool");
    let num = 100;
    let (from, to) = free_stretch(&ewf, num);
    let start = pipework(&k, num);
    for w in [&mut ewf, &mut k] {
        w.view.set_sel_page(num);
        assert!(kxcore::exec_arg(w, "pr.pipe", Some("medium=Zuluft;pfeil=vor")).ok);
    }
    let (mut previews, mut hints) = (Vec::new(), Vec::new());
    for w in [&mut ewf, &mut k] {
        let mv = w.input(ev("move", num, from));
        assert!(mv.snap.is_some());
        assert!(w.input(ev("down", num, from)).committed.is_none(), "the first click sets the start");
        let mv = w.input(ev("move", num, to));
        previews.push(mv.preview.clone());
        hints.push(mv.hint.clone());
        assert!(w.input(ev("down", num, to)).committed.is_some());
    }
    assert!(!previews[0].is_empty(), "a preview of the route");
    assert_eq!((&previews[0], &hints[0]), (&previews[1], &hints[1]));
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_eq!(pipework(&k, num), pipework(&ewf, num));
    assert_ne!(pipework(&k, num), start);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(pipework(&k, num), start);
    // the tool does not draw on an electrical sheet
    let out = k.input(ev("down", 102, [100.0, 100.0]));
    assert!(out.committed.is_none());
}

/// The selected pipes get the colour, width and dashes of a medium, and a flow arrow and a short name go onto a pipe of a
/// medium, the same on both stores, each one undo step.
#[test]
fn media_arrows_and_short_names_are_set_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-medium");
    let num = 100;
    let wire = k.doc.model(num).unwrap().wires[0].id;
    let start = pipework(&k, num);
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [wire]);
    }
    let r = same_answer(&mut ewf, &mut k, "pr.medium", Some("medium=Zuluft"));
    assert!(r.ok && r.message.contains("als Zuluft gezeichnet"), "{}", r.message);
    let styled = pipework(&k, num);
    assert_eq!(styled, pipework(&ewf, num));
    assert_eq!(styled.1.iter().find(|w| w.0 == wire).unwrap().1.as_deref(), Some("Zuluft"));
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    // a flow arrow and the short name on the run, at a spot near its start
    let (a, _) = k.doc.model(num).unwrap().line_ends(wire).unwrap();
    let at = format!("obj={};x={};y={}", wire.as_u32(), a[0] + 1.0, a[1] + 1.0);
    let r = same_answer(&mut ewf, &mut k, "pr.arrow", Some(&format!("{at};weg=1")));
    assert!(r.ok && r.message.contains("Fliesspfeil"), "{}", r.message);
    let r = same_answer(&mut ewf, &mut k, "pr.label", Some(&at));
    assert!(r.ok && r.message.contains("Kürzel"), "{}", r.message);
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    assert_eq!(pipework(&k, num), pipework(&ewf, num));
    assert!(pipework(&k, num).0 .2.contains(&"ZUL".to_string()), "the short name of the medium");
    assert!(!same_answer(&mut ewf, &mut k, "pr.medium", Some("medium=Zauberwasser")).ok);
    // every step is one undo step: label, arrow, medium
    for _ in 0..3 {
        assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    }
    assert_eq!(pipework(&k, num), start);
    assert_eq!(pipework(&ewf, num), start);
    assert!(!k.flags().can_undo);
    // a plain line has no medium to put an arrow or a short name beside
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [wire]);
    }
    assert!(same_answer(&mut ewf, &mut k, "pr.medium", Some("medium=leitung")).ok);
    assert_eq!(pipework(&k, num), pipework(&ewf, num));
    let r = same_answer(&mut ewf, &mut k, "pr.arrow", Some(&at));
    assert!(!r.ok && r.message.contains("kein Medium"), "{}", r.message);
}

/// The numbered texts of a placement.
type Numbered = Vec<(u8, String)>;

/// Texts of a placement by number, and of its main symbol.
fn aks_of(w: &Workspace, sym: kxmodel::PlacementId) -> (Numbered, Option<Numbered>) {
    let devs = w.doc.devices();
    let p = devs.placement(sym).unwrap();
    (p.texts.clone(), p.master.and_then(|m| devs.placement(m)).map(|m| m.texts.clone()))
}

/// The AKS goes into the principle symbol and its device the same on both stores, one undo step; a symbol without a device
/// carries its AKS as a text group.
#[test]
fn the_aks_of_a_principle_symbol_is_set_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-aks");
    let num = 100;
    let m = k.doc.model(num).unwrap();
    let linked = m.devices.iter().find(|d| d.tag() == "-104R4").expect("the linked sensor");
    let (sym, element) = (linked.placement.unwrap(), linked.symbol);
    let start = aks_of(&k, sym);
    assert_eq!(start, aks_of(&ewf, sym));
    assert_eq!(start.0.iter().find(|t| t.0 == 3).map(|t| t.1.as_str()), Some("L01.TF01"));
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [element]);
    }
    let r = same_answer(&mut ewf, &mut k, "pr.assign", Some("aks=L01.TF09"));
    assert!(r.ok && r.message.contains("bei Symbol und Gerät eingetragen"), "{}", r.message);
    let set = aks_of(&k, sym);
    assert_eq!(set, aks_of(&ewf, sym));
    assert_eq!(set.0.iter().find(|t| t.0 == 3).map(|t| t.1.as_str()), Some("L01.TF09"));
    assert_eq!(set.1.as_ref().and_then(|t| t.iter().find(|t| t.0 == 3)).map(|t| t.1.as_str()), Some("L01.TF09"), "the device carries it too");
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    // the same AKS again is no step; refused input leaves none either
    let r = same_answer(&mut ewf, &mut k, "pr.assign", Some("aks=L01.TF09"));
    assert!(r.ok && r.message.contains("steht schon da"), "{}", r.message);
    for arg in ["aks=", "aks=kein Kennzeichen", "aktion=entfernen;aks=L01.TF09"] {
        assert!(!same_answer(&mut ewf, &mut k, "pr.assign", Some(arg)).ok, "{arg}");
    }
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(aks_of(&k, sym), start);
    assert!(!k.flags().can_undo, "one step");
    // the text field of the AKS itself
    let field = m.dev_texts().find(|t| t.field == kxmodel::Field::Text(3) && t.placement == Some(sym)).expect("the AKS field").id;
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [field]);
    }
    let r = same_answer(&mut ewf, &mut k, "pr.assign", Some("ziel=text1;aks=L01.XX"));
    assert_eq!((r.ok, r.message.as_str()), (false, "Dieses Symbol hat kein Textfeld für die AKS (Text 1)."));
    let text1 = m.dev_texts().find(|t| t.field == kxmodel::Field::Text(1) && t.placement == Some(sym)).map(|t| t.id);
    if let Some(text1) = text1 {
        for w in [&mut ewf, &mut k] {
            w.select_ids(num, [text1]);
        }
        let r = same_answer(&mut ewf, &mut k, "pr.assign", Some("ziel=text1;aks=Halle Nord"));
        assert!(r.ok && r.message.contains("eingetragen"), "{}", r.message);
        assert_eq!(texts_shown(&k, num), texts_shown(&ewf, num));
        assert!(texts_shown(&k, num).contains(&"Halle Nord".to_string()));
        assert!(exec(&mut k, "edit.undo").ok);
        assert!(!texts_shown(&k, num).contains(&"Halle Nord".to_string()));
    }
    // a symbol without a device carries its AKS as a text group on both stores
    let bare = m.devices.iter().find(|d| d.tag().is_empty()).expect("a principle symbol without a device").symbol;
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [bare]);
    }
    let r = same_answer(&mut ewf, &mut k, "pr.assign", Some("aks=L01.PU01"));
    assert!(r.ok, "{}", r.message);
    assert!(k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.aks == "L01.PU01"));
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(!k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.aks == "L01.PU01"));
    assert!(!k.flags().can_undo);
}

/// The text of every device field on a sheet, in drawing order.
fn texts_shown(w: &Workspace, num: i64) -> Vec<String> {
    w.doc.model(num).unwrap().dev_texts().map(|t| t.text.clone()).collect()
}

/// The catalog command reads and starts the company's catalog the same on both stores.
#[test]
fn the_catalog_command_answers_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-catalog");
    let t = kxtest::Temp::new("kxs-catalog-dir");
    let dir = t.join("Katalog");
    let at = format!("katalog={}", dir.display());
    let empty = same_answer(&mut ewf, &mut k, "pr.catalog", Some(&at));
    assert!(empty.ok && empty.message.contains("Kein Katalog"), "{}", empty.message);
    // each store starts a catalog of its own: the same answer but for the folder
    let other = t.join("Katalog2");
    let (a, b) = (
        kxcore::exec_arg(&mut ewf, "pr.catalog", Some(&format!("{at};aktion=startkatalog"))),
        kxcore::exec_arg(&mut k, "pr.catalog", Some(&format!("katalog={};aktion=startkatalog", other.display()))),
    );
    assert!(a.ok && a.message.contains("Startkatalog angelegt: 18"), "{}", a.message);
    assert!(b.ok && b.message.contains("Startkatalog angelegt: 18"), "{}", b.message);
    assert!(!kxcore::exec_arg(&mut k, "pr.catalog", Some(&format!("{at};aktion=startkatalog"))).message.contains("angelegt: 18"), "an existing catalog is kept");
    let r = same_answer(&mut ewf, &mut k, "pr.catalog", Some(&at));
    assert!(r.ok && r.message.contains("Aggregattypen"), "{}", r.message);
    let r = same_answer(&mut ewf, &mut k, "pr.catalog", Some(&format!("{at};suche=Pumpe")));
    assert!(r.ok && r.message.contains("Treffer"), "{}", r.message);
    assert!(!same_answer(&mut ewf, &mut k, "pr.catalog", Some(&format!("{at};aktion=quatsch"))).ok);
    assert!(!k.info().dirty);
}

/// The folders of the pages are kept next to a kloxy project as next to an EWF one: the same tree after each command, and
/// the tree is there again when the project is opened anew.
#[test]
fn the_page_folders_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-folders");
    let tree = |w: &mut Workspace| serde_json::to_value(w.doc.folders_tree()).unwrap();
    assert!(tree(&mut k)["available"].as_bool().unwrap());
    assert_eq!(tree(&mut k), tree(&mut ewf));
    assert!(same_answer(&mut ewf, &mut k, "proj.folders", Some("aktion=neu;name=Lüftung")).ok);
    let id = tree(&mut k)["roots"][0]["id"].as_u64().expect("the new folder");
    assert!(same_answer(&mut ewf, &mut k, "proj.folders", Some(&format!("aktion=blatt_dazu;id={id};blatt=102"))).ok);
    assert!(same_answer(&mut ewf, &mut k, "proj.folders", Some("aktion=intelligent;anl=L01;name=Anlage L01")).ok);
    assert!(!same_answer(&mut ewf, &mut k, "proj.folders", Some(&format!("aktion=blatt_dazu;id={id};blatt=999"))).ok);
    assert_eq!(tree(&mut k), tree(&mut ewf));
    assert_eq!(tree(&mut k)["roots"][0]["pages"][0]["num"].as_i64(), Some(102));
    // the tree is not part of the schematic: no undo step, no change to save
    assert!(!k.flags().can_undo && !k.info().dirty);
    let mut again = Workspace::open(&p.path().with_extension("kxs"));
    assert_eq!(tree(&mut again), tree(&mut k));
}

// ------------------------------------------------------------------ versions, revisions, saving as, project data

/// The version rows both stores show: text and head mark. (An EWF project names more sheets than it was changed on:
/// saving it brings its other sheets up to date too.)
fn version_rows(w: &Workspace) -> Vec<(String, bool)> {
    w.doc.versions().rows.iter().map(|r| (r.message.clone(), r.head)).collect()
}

fn version_id(w: &Workspace, message: &str) -> String {
    w.doc.versions().rows.iter().find(|r| r.message == message).unwrap_or_else(|| panic!("no version {message}")).id.clone()
}

/// What a sheet shows, without the ids: reopening a schematic numbers its elements anew.
fn shape(w: &Workspace, num: i64) -> (usize, Vec<[i64; 2]>, Vec<String>) {
    let (order, pins, texts) = state(w, num);
    (order.len(), pins.into_iter().map(|p| p.1).collect(), texts)
}

/// A version holds the saved files; restoring one gives back the earlier sheets, with unsaved work recorded first.
#[test]
fn versions_are_recorded_and_restored_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-ver");
    let dir = p.path().with_extension("kxs");
    let (num, device) = turnable(&mut ewf, |_| true);
    assert!(exec(&mut ewf, "file.save").ok, "the original on disk is the state the copy was made from");
    let start = state(&k, num);
    let shape_start = shape(&k, num);
    let files = kxkxp::io::folder_files(&dir).expect("files");
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "ver.save", Some("Ausgang"));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(version_rows(&k), version_rows(&ewf));
    assert_eq!(k.doc.versions().rows.len(), 1);
    assert!(k.doc.versions().available);

    // a change is saved with the version and the version names the sheet
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, device.iter().copied());
        assert!(exec(w, "mod.delete").ok);
        let r = kxcore::exec_arg(w, "ver.save", Some("Gelöscht"));
        assert!(r.ok, "{}", r.message);
        assert!(w.doc.kloxy.is_none() || !w.flags().dirty, "recording saves");
    }
    let gone = state(&k, num);
    let shape_gone = shape(&k, num);
    assert_ne!(gone, start);
    assert_eq!(gone, state(&ewf, num));
    assert_eq!(version_rows(&k), version_rows(&ewf));
    assert_eq!(k.doc.versions().rows.len(), 2);
    assert!(k.doc.versions().rows[0].pages.contains(&num) && ewf.doc.versions().rows[0].pages.contains(&num));
    assert_eq!(version_rows(&k)[0].0, "Gelöscht");
    // nothing new: no version
    for w in [&mut ewf, &mut k] {
        let m = w.ver_save("nochmal").unwrap().message;
        assert!(m.contains("Keine Änderungen"), "{m}");
        assert_eq!(w.doc.versions().rows.len(), 2);
    }

    // back to the start: the sheets are as before and the files are those of the start
    for w in [&mut ewf, &mut k] {
        let root = version_id(w, "Ausgang");
        let o = w.ver_restore(&root).unwrap();
        assert!(o.message.contains("zurückgeholt"), "{}", o.message);
        assert_eq!(state(w, num), start);
        assert!(!w.flags().dirty && !w.flags().can_undo, "reopened");
        assert!(w.doc.versions().rows.iter().find(|r| r.message == "Ausgang").is_some_and(|r| r.head));
    }
    assert_eq!(kxkxp::io::folder_files(&dir).expect("files"), files, "the files of the start are back");
    assert_eq!(version_rows(&k), [("Gelöscht".to_string(), false), ("Ausgang".to_string(), true)]);
    // already there
    let root = version_id(&k, "Ausgang");
    assert!(k.ver_restore(&root).unwrap().message.contains("schon der aktuelle Stand"));

    // unsaved work is recorded before another version is restored
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, device.iter().copied());
        assert!(exec(w, "mod.rotate").ok && w.flags().dirty);
        let turned = shape(w, num);
        let before = w.doc.versions().rows.len();
        let deleted = version_id(w, "Gelöscht");
        w.ver_restore(&deleted).unwrap();
        assert_eq!(shape(w, num), shape_gone, "the sheet of the version");
        assert!(!w.flags().dirty);
        assert_eq!(w.doc.versions().rows.len(), before + 1, "the unsaved turn is a version");
        // the recorded turn comes back too
        let id = w.doc.versions().rows.iter().find(|r| r.message == "Vor dem Zurückholen gesichert").expect("the backup version").id.clone();
        w.ver_restore(&id).unwrap();
        assert_eq!(shape(w, num), turned, "the recorded turn is back");
        assert_ne!(shape(w, num), shape_start);
    }
    assert!(k.ver_restore("nope").is_err() && ewf.ver_restore("nope").is_err(), "a version that does not exist");
}

/// What a revision list says on either store: index, status, frozen, number of entries, changed sheets.
type RevRows = Vec<(String, String, bool, usize, Vec<i64>)>;

fn revision_rows(w: &Workspace) -> RevRows {
    w.doc.revisions().revisions.iter().map(|r| (r.index.clone(), r.status.clone(), r.frozen, r.changes, r.pages.clone())).collect()
}

/// The sheets and kinds of change an entry list names, without the manual entries.
fn changed_kinds(w: &Workspace, id: &str) -> Vec<(i64, String)> {
    let mut v: Vec<(i64, String)> = w.doc.rev_entries(id).into_iter().filter(|c| !c.manual).map(|c| (c.page, c.kind)).collect();
    v.sort();
    v.dedup();
    v
}

/// Starting revisions, the change list of the open revision, marks, compare view, the revision PDF and the release
/// agree on both stores; a release stays one undo step.
#[test]
fn revisions_list_the_changes_of_a_kloxy_schematic_as_those_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-rev");
    let (num, device) = turnable(&mut ewf, |m| !m.texts.is_empty());
    let text = k.doc.model(num).unwrap().texts[0].id;
    assert!(!k.doc.revisions().tracking && k.doc.revisions().available);
    assert!(!k.doc.rev_open_ask().ask, "no management, no question");
    for w in [&mut ewf, &mut k] {
        w.rev_start().expect("start");
        w.doc.rev_new("Test", None, None).expect("a new revision");
    }
    assert!(p.path().with_extension("kxs.kx").join("revisions.json").exists(), "the revisions lie beside the schematic");
    assert_eq!(revision_rows(&k).iter().map(|r| (r.0.as_str(), r.2)).collect::<Vec<_>>(), [("-", true), ("A", false)]);
    assert!(k.rev_start().is_err(), "it runs already");
    for w in [&mut ewf, &mut k] {
        assert!(w.doc.rev_entries("r002").is_empty());
        assert!(w.doc.rev_marks(None).marks.is_empty());
        // nothing changed: both sheets are drawn as then
        assert_eq!(w.doc.rev_old_page_bytes("r001", num).unwrap(), w.doc.page_bytes(num).0);
        assert!(w.doc.rev_compare("r001", num).unwrap().changes.is_empty());
    }

    // a deleted device and a reworded text
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, device.iter().copied());
        assert!(exec(w, "mod.delete").ok);
        w.select_ids(num, [text]);
        assert!(kxcore::exec_arg(w, "text.set", Some(&format!("{}\nNeu gesagt", text.as_u32()))).ok);
        w.doc.rev_refresh().expect("refresh");
    }
    let (a, b) = (changed_kinds(&k, "r002"), changed_kinds(&ewf, "r002"));
    assert_eq!(a, b, "the same sheets and kinds of change");
    assert!(a.iter().all(|(page, _)| *page == num) && a.iter().any(|(_, kind)| kind == "entfallen"), "{a:?}");
    assert_eq!(revision_rows(&k)[1].4, vec![num]);
    assert_eq!(revision_rows(&k)[1].4, revision_rows(&ewf)[1].4);

    // marks and the compare view of the sheet
    let marks = k.doc.rev_marks(None);
    assert!(marks.open && marks.id == "r002" && marks.index == "A", "{marks:?}");
    assert!(marks.marks.iter().all(|m| m.page == num) && marks.marks.iter().any(|m| m.kind == "entfallen" && m.old_box.is_some()), "{:?}", marks.marks);
    assert_eq!(k.doc.rev_marks(None), marks, "kept for the same state");
    let kinds = |w: &mut Workspace| -> Vec<String> {
        let mut v: Vec<String> = w.doc.rev_compare("r001", num).unwrap().changes.iter().map(|c| c.kind.clone()).collect();
        v.sort();
        v.dedup();
        v
    };
    assert_eq!(kinds(&mut k), kinds(&mut ewf));
    assert_ne!(k.doc.rev_old_page_bytes("r001", num).unwrap(), k.doc.page_bytes(num).0, "the sheet was drawn differently then");
    assert!(k.doc.rev_old_page_bytes("r001", 9999).is_err() && k.doc.rev_old_page_bytes("r002", num).is_err() && k.doc.rev_compare("x", num).is_err());
    assert!(!k.flags().dirty || k.flags().can_undo, "looking at the marks changes nothing");

    // a hand-written entry stays, also when the list is made again
    for w in [&mut ewf, &mut k] {
        assert!(w.doc.rev_add_manual(num, "Handeintrag", Some([100.0, 100.0, 200.0, 160.0])).expect("manual").message.contains("eingetragen"));
        w.doc.rev_refresh().unwrap();
        assert_eq!(w.doc.rev_entries("r002").iter().filter(|c| c.manual).count(), 1);
    }

    // the revision PDF: the list of changes and the changed sheet
    let f = p.dir().join("rev.pdf");
    let r = kxcore::exec_arg(&mut k, "out.revpdf", Some(&format!("datei={}", f.display())));
    assert!(r.ok && std::fs::read(&f).unwrap().starts_with(b"%PDF"), "{}", r.message);
    assert!(!kxcore::exec_arg(&mut k, "out.revpdf", None).ok, "no file named");

    // the release: the index goes on the changed sheets, the state is kept, one undo step, a version records it
    let (idx_of, plain) = (|w: &Workspace, n: i64| w.doc.page_props(n).unwrap().idx, k.doc.page_nums().into_iter().find(|n| *n != num).unwrap());
    assert_eq!(idx_of(&k, num), idx_of(&ewf, num));
    let idx_before = idx_of(&k, num);
    let o = k.rev_release().expect("release");
    assert!(o.message.contains("Revision A freigegeben"), "{}", o.message);
    ewf.rev_release().expect("release");
    assert_eq!(idx_of(&k, num), "A");
    assert_eq!(idx_of(&k, num), idx_of(&ewf, num));
    assert_eq!(idx_of(&k, plain), idx_of(&ewf, plain));
    assert_eq!(revision_rows(&k).iter().map(|r| (r.0.as_str(), r.2)).collect::<Vec<_>>(), [("-", true), ("A", true)]);
    assert_eq!(changed_kinds(&k, "r002").first().map(|c| c.0), Some(num));
    assert!(!k.flags().dirty, "the release saves");
    assert_eq!(Workspace::open(&p.path().with_extension("kxs")).doc.page_props(num).unwrap().idx, "A", "kept in the file");
    let release = k.doc.versions().rows.iter().find(|r| r.message == "Revision A freigegeben").map(|r| r.tag.clone());
    assert_eq!(release, Some(Some("A".into())));
    assert_eq!(ewf.doc.versions().rows.iter().map(|r| r.message.clone()).collect::<Vec<_>>(), k.doc.versions().rows.iter().map(|r| r.message.clone()).collect::<Vec<_>>());
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(idx_of(&k, num), idx_before, "one step takes the index back");
    assert!(exec(&mut k, "edit.redo").ok);

    // the released state is the old one now: no question while nothing differs, a question when it does
    for w in [&mut ewf, &mut k] {
        let ask = w.doc.rev_open_ask();
        assert!(ask.ask && ask.differs == 0 && ask.last_index == "A", "{ask:?}");
    }
    for w in [&mut ewf, &mut k] {
        w.select_ids(num, [text]);
        assert!(kxcore::exec_arg(w, "text.set", Some(&format!("{}\nNach der Freigabe", text.as_u32()))).ok);
        assert!(w.doc.rev_open_ask().differs > 0);
    }
}

/// Saving under another name writes the whole schematic and the companion folder (versions, revisions) to the new
/// place and leaves the old one as it was saved.
#[test]
fn saving_under_another_name_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-saveas");
    let dir = p.path().with_extension("kxs");
    let (num, device) = turnable(&mut ewf, |_| true);
    assert!(exec(&mut ewf, "file.save").ok);
    for w in [&mut ewf, &mut k] {
        assert!(kxcore::exec_arg(w, "ver.save", Some("Ausgang")).ok);
        w.select_ids(num, device.iter().copied());
        assert!(exec(w, "mod.rotate").ok);
    }
    let turned = state(&k, num);
    let saved = kxkxp::io::folder_files(&dir).expect("files");
    assert!(!kxcore::exec_arg(&mut k, "file.saveas", None).ok, "no name");

    let target = p.dir().join("Kopie.kxs");
    let r = kxcore::exec_arg(&mut k, "file.saveas", Some(&target.display().to_string()));
    assert!(r.ok, "{}", r.message);
    let r = kxcore::exec_arg(&mut ewf, "file.saveas", Some(&p.dir().join("Kopie.ewf").display().to_string()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(k.doc.path.as_deref(), Some(target.as_path()));
    assert!(!k.flags().dirty && !ewf.flags().dirty && k.flags().can_undo == ewf.flags().can_undo);
    assert_eq!(state(&Workspace::open(&target), num), turned, "the copy has the turn");
    assert_eq!(kxkxp::io::folder_files(&dir).expect("files"), saved, "the old schematic stays as it was saved");
    assert_ne!(state(&Workspace::open(&dir), num), turned);
    // the versions go along; the old folder keeps its own
    assert!(kxsdk::files::companion_dir(&target).join("versionen").is_dir());
    assert!(kxsdk::files::companion_dir(&dir).join("versionen").is_dir());
    assert_eq!(version_rows(&k), version_rows(&ewf));
    assert!(!k.doc.versions().rows.is_empty());
    // the open schematic is the copy now: saving again goes there
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut k, "file.save").ok);
    assert_ne!(state(&Workspace::open(&target), num), turned);
    assert_eq!(kxkxp::io::folder_files(&dir).expect("files"), saved);
    // a target that exists is not overwritten; a name without the ending gets it
    let r = kxcore::exec_arg(&mut k, "file.saveas", Some(&dir.display().to_string()));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(k.doc.path.as_deref(), Some(target.as_path()));
    let r = kxcore::exec_arg(&mut k, "file.saveas", Some(&p.dir().join("Ohne").display().to_string()));
    assert!(r.ok && k.doc.path.as_deref() == Some(p.dir().join("Ohne.kxs").as_path()) && p.dir().join("Ohne.kxs").is_dir(), "{}", r.message);
}

/// The project texts are set by `proj.data`, in one undo step, and are kept by saving.
#[test]
fn project_data_sets_the_project_texts_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-projdata");
    let start = k.project_data().header;
    assert_eq!(start, ewf.project_data().header);
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.data", Some("nummer=P-77;name=Halle Nord;web=www.test.ch"));
        assert!(r.ok, "{}", r.message);
    }
    let want = ["P-77".to_string(), "Halle Nord".to_string(), "www.test.ch".to_string()];
    assert_eq!(k.project_data().header, want);
    assert_eq!(ewf.project_data().header, want);
    assert!(k.flags().dirty && k.flags().can_undo);
    let shown = k.project_data();
    assert_eq!(shown.attributes.iter().take(3).map(|a| a.value.as_str()).collect::<Vec<_>>(), ["P-77", "Halle Nord", "www.test.ch"]);
    // the same again: no change, no step
    let again = kxcore::exec_arg(&mut k, "proj.data", Some("nummer=P-77"));
    assert!(again.ok && again.message.contains("unverändert"), "{}", again.message);
    // one undo step brings every text back, one redo does them again
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
        assert_eq!(w.project_data().header, start);
    }
    assert!(!k.flags().can_undo, "one step");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.redo").ok);
        assert_eq!(w.project_data().header, want);
    }
    // saved with the schematic
    assert!(exec(&mut k, "file.save").ok);
    assert_eq!(Workspace::open(&p.path().with_extension("kxs")).project_data().header, want);
}

/// A company profile applied to the open schematic sets its project texts.
#[test]
fn applying_the_company_profile_sets_the_project_texts_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-company");
    let firm = kxtest::Temp::new("kxs-company-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    // a profile with a text that goes to the project head
    let mut profile = kxsdk::standard::company::CompanyProfile::default();
    profile.attributes.push(kxsdk::project::sidecar::Attribute { label: "Projektname".into(), value: "Aus dem Profil".into(), target: kxsdk::project::sidecar::Target::Header(1) });
    profile.save(firm.path()).expect("profile saved");
    let start = k.project_data().header;
    assert_ne!(start[1], "Aus dem Profil");
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.company", Some("anwenden"));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(k.project_data().header[1], "Aus dem Profil");
    assert_eq!(k.project_data().header, ewf.project_data().header);
    assert!(k.flags().can_undo);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(k.project_data().header, start, "one step");
}

/// Fixed texts are translated with a table, in one undo step.
#[test]
fn translating_replaces_the_free_texts_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-translate");
    let (num, _) = turnable(&mut ewf, |m| m.texts.iter().any(|t| !t.text.contains('\n') && t.text.chars().any(char::is_alphabetic)));
    let word = k.doc.model(num).unwrap().texts.iter().find(|t| !t.text.contains('\n') && t.text.chars().any(char::is_alphabetic)).map(|t| t.text.clone()).unwrap();
    let table = p.dir().join("Texte_zz.txt");
    std::fs::write(&table, format!("Zweitsprache\n\n*{word}\n>Translated\n")).unwrap();
    let start = state(&k, num);
    let arg = format!("sprache={}", table.display());
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.translate", Some(&arg));
        assert!(r.ok && r.message.contains("übersetzt"), "{}", r.message);
    }
    assert_eq!(state(&k, num), state(&ewf, num));
    assert!(k.doc.model(num).unwrap().texts.iter().any(|t| t.text == "Translated"));
    assert!(!k.doc.model(num).unwrap().texts.iter().any(|t| t.text == word));
    // nothing more to replace: no step
    let r = kxcore::exec_arg(&mut k, "proj.translate", Some(&arg));
    assert!(r.ok && r.message.contains("nichts zu ersetzen"), "{}", r.message);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(state(&k, num), start, "one step brings every text back");
    assert!(!k.flags().can_undo);
    // back with the reversed table
    assert!(exec(&mut k, "edit.redo").ok);
    let r = kxcore::exec_arg(&mut k, "proj.translate", Some(&format!("{arg};richtung=zurück")));
    assert!(r.ok && r.message.contains("zurückübersetzt"), "{}", r.message);
    assert_eq!(state(&k, num), start);
}

/// A list as the evaluations show it: kind, headers, rows and the devices each row points at.
type Listed = (String, Vec<String>, Vec<Vec<String>>, Vec<(Vec<kxmodel::PlacementId>, i64)>);

fn listed(w: &mut Workspace, id: &str) -> Result<Listed, String> {
    let d = w.doc.eval_data(id, &kxcore::articles::ArtSources::default())?;
    Ok((d.title, d.headers, d.rows, d.refs.into_iter().map(|r| (r.syms, r.page)).collect()))
}

/// The evaluations over devices, terminals, sheets, sheet functions, cable cores and connections give the same lists,
/// answers and CSV files on both stores.
#[test]
fn evaluations_read_the_model_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-eval");
    let kinds = same_answer(&mut ewf, &mut k, "eval.list", None);
    assert!(kinds.ok && kinds.message.contains("Bauteilliste"), "{}", kinds.message);
    for id in ["geraete", "stueck", "kabel", "adern", "verbindungen", "bauteile", "klemmen", "anlagen"] {
        let (a, b) = (listed(&mut ewf, id), listed(&mut k, id));
        assert!(a.as_ref().is_ok_and(|d| !d.2.is_empty()), "{id} on EWF: {:?}", a.as_ref().map(|d| d.2.len()));
        assert_eq!(a, b, "the list {id}");
        let r = same_answer(&mut ewf, &mut k, "eval.list", Some(&format!("art={id}")));
        assert!(r.ok && r.message.contains("Zeilen"), "{id}: {}", r.message);
        let files = [p.dir().join(format!("{id}-ewf.csv")), p.dir().join(format!("{id}-kloxy.csv"))];
        for (w, f) in [&mut ewf, &mut k].into_iter().zip(&files) {
            let r = kxcore::exec_arg(w, "eval.list", Some(&format!("art={id};csv={}", f.display())));
            assert!(r.ok, "{id}: {}", r.message);
        }
        assert_eq!(std::fs::read(&files[0]).unwrap(), std::fs::read(&files[1]).unwrap(), "the CSV of {id}");
    }
    assert!(!same_answer(&mut ewf, &mut k, "eval.list", Some("art=gibtesnicht")).ok);
    assert!(!k.flags().can_undo && !k.info().dirty, "evaluations change nothing");
}

/// The texts a refresh brings up to date: the cross reference of every break point with a counterpart and the contact
/// mirror of every coil, by sheet and element.
fn refreshed_texts(w: &Workspace) -> Vec<(i64, kxmodel::ElementId, String)> {
    let mut out = Vec::new();
    for n in w.doc.page_nums() {
        let m = w.doc.model(n).unwrap();
        for d in m.devices.iter().filter(|d| matches!(d.class, kxmodel::Class::Break) || d.text(&kxmodel::Field::Source).is_some()) {
            out.extend(d.texts.iter().filter(|t| matches!(t.field, kxmodel::Field::Location | kxmodel::Field::Source)).map(|t| (n, t.id, t.text.clone())));
        }
    }
    out
}

/// Refreshing brings the references of the break points back on both stores, as one undo step; refreshing again changes
/// nothing.
#[test]
fn refreshing_the_sheets_works_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-refresh");
    let quiet = same_answer(&mut ewf, &mut k, "sheet.refresh", None);
    assert!(quiet.ok && quiet.changed.is_empty() && quiet.message.contains("aktuell"), "{}", quiet.message);
    assert!(!k.flags().can_undo, "nothing to refresh, no step");
    let start = refreshed_texts(&k);
    assert_eq!(start, refreshed_texts(&ewf));
    // a reference gone stale on both stores
    let (page, device, text) = {
        let devs = k.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::Break && p.master.and_then(|m| devs.placement(m)).is_some_and(|m| !m.location.is_empty())).expect("a paired break point");
        let m = k.doc.model(b.page).unwrap();
        let d = m.devices.iter().find(|d| d.placement == Some(b.id)).expect("its symbol");
        (b.page, d.id, d.text(&kxmodel::Field::Location).expect("its reference").id)
    };
    let shown = |w: &Workspace| w.doc.model(page).unwrap().dev_texts().find(|t| t.id == text).map(|t| t.text.clone());
    for w in [&mut ewf, &mut k] {
        let r = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::SetDeviceText { sheet, device, field: kxmodel::Field::Location, text: "/9.9".into() }).map(|_| ()));
        assert!(r.is_ok(), "{:?}", r.err());
        assert_eq!(shown(w).as_deref(), Some("/9.9"));
    }
    // an EWF project follows its references up by itself before the command runs: the answers differ, the texts do not
    let (a, b) = (kxcore::exec_arg(&mut ewf, "sheet.refresh", None), kxcore::exec_arg(&mut k, "sheet.refresh", None));
    assert!(a.ok && b.ok && !b.changed.is_empty() && b.message.contains("1 Verweise"), "{} / {}", a.message, b.message);
    assert_eq!(refreshed_texts(&k), start);
    assert_eq!(refreshed_texts(&k), refreshed_texts(&ewf));
    assert!(same_answer(&mut ewf, &mut k, "sheet.refresh", None).changed.is_empty(), "current now");
    // one step takes it back to the stale text
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k).as_deref(), Some("/9.9"));
    assert!(exec(&mut k, "edit.redo").ok);
    assert_eq!(refreshed_texts(&k), start);
}

/// A saved own net is set on a sheet without rails on both stores, one undo step; the same rails twice are refused.
#[test]
fn an_own_net_is_set_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let has_rails = |w: &Workspace, p: i64| w.doc.model(p).is_some_and(|m| !kxsdk::wiring::kits::rails_of(&m).is_empty());
    let nets = kxtest::Temp::new("kxs-ownnet-files");
    let mut saved = None;
    let (mut ewf, mut k, _p) = pair_with("kxs-ownnet", |w| {
        assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        let bare: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).filter(|p| !has_rails(w, *p)).collect();
        let (from, onto) = (bare[0], bare[1]);
        w.view.set_sel_page(from);
        assert!(kxcore::exec_arg(w, "insert.net", Some("")).ok);
        let dir = nets.join("netze");
        let r = kxcore::exec_arg(w, "insert.macro.save", Some(&format!("name=Eigen;art=netz;ordner={}", dir.display())));
        assert!(r.ok, "{}", r.message);
        assert!(exec(w, "edit.undo").ok);
        saved = Some((dir.join("Eigen.ewd"), onto));
    });
    let (file, num) = saved.unwrap();
    assert!(file.is_file());
    for w in [&mut ewf, &mut k] {
        w.view.set_sel_page(num);
    }
    let start = (state(&k, num), tags(&k, num));
    let arg = format!("own:{}", file.display());
    let (a, b) = (kxcore::exec_arg(&mut ewf, "insert.net", Some(&arg)), kxcore::exec_arg(&mut k, "insert.net", Some(&arg)));
    assert!(a.ok && b.ok && b.message.contains("eingesetzt"), "{} / {}", a.message, b.message);
    assert!(has_rails(&k, num) && has_rails(&ewf, num));
    assert_eq!(apart(&k, &ewf, num), Apart::default());
    let names = |w: &Workspace| kxsdk::wiring::kits::rails_of(&w.doc.model(num).unwrap()).into_iter().map(|r| r.name).collect::<Vec<_>>();
    assert_eq!(names(&k), names(&ewf));
    let (a, b) = (kxcore::exec_arg(&mut ewf, "insert.net", Some(&arg)), kxcore::exec_arg(&mut k, "insert.net", Some(&arg)));
    assert!(!a.ok && !b.ok && a.message == b.message, "{} / {}", a.message, b.message);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!((state(&k, num), tags(&k, num)), start);
    assert!(!k.flags().can_undo, "one step");
}

/// Puts the sheet objects of a symbol onto a sheet of an EWF session: a group with the symbol, its texts (kind, text) and its
/// connections (name, point). The ids are the symbol and the symbol it is linked to. A row of a PLC card is locked.
fn put_group(s: &mut kxewf::session::Session, page: i64, (id, partner): (i64, i64), kind: &str, at: [f64; 2], texts: &[(&str, &str)], pins: &[(&str, [f64; 2])]) {
    use kxewf::doc::Obj;
    use kxewf::style::Style;
    let doc = s.doc_mut(page).expect("sheet");
    let enc = doc.enc;
    let mut b = Obj::new(if kind.starts_with("lMod") { "SBeg_lck" } else { "SBeg" }, Style::initial());
    b.raw_set_nums("bound", &[at[0], at[1], 136.0, 100.0]);
    doc.objects.push(b);
    let mut y = Obj::new("Symb", Style::initial());
    y.raw_set_nums("pt", &at);
    y.rec.set("kind", kind);
    y.raw_set_nums("rect", &[at[0], at[1], 136.0, 100.0]);
    y.rec.set("sym", &id.to_string());
    y.rec.set("ref", &partner.to_string());
    doc.objects.push(y);
    for (n, (k, t)) in texts.iter().enumerate() {
        let mut o = Obj::new(k, Style::initial());
        o.rec.set("sym", &id.to_string());
        o.raw_set_nums("rect", &[at[0], at[1] + 20.0 * n as f64, 136.0, 9.0]);
        o.set_text(t, enc);
        doc.objects.push(o);
    }
    for (name, pt) in pins {
        let mut o = Obj::new("sAns", Style::initial());
        o.rec.set("sym", &id.to_string());
        o.raw_set_nums("pt", pt);
        o.raw_set_nums("rect", &[pt[0] + 3.0, pt[1] - 4.0, 8.0, 12.0]);
        o.set_text(name, enc);
        doc.objects.push(o);
    }
    doc.objects.push(Obj::new("SEnd", Style::initial()));
}

/// Puts PLC I/O boxes onto the sample: three boxes on sheet 104, each with a row on the card sheet 103. The first two are
/// wired to the sensors -104R4 (AKS L01.TF01) and -104R2 (L01.TF02); the first names the wrong sensor, the second has no text, the
/// third has a text and a digital address but nothing wired.
fn add_io_boxes(w: &mut Workspace) {
    use kxewf::raw::Record;
    let (card_page, box_page) = (103, 104);
    let s = w.doc.session.as_mut().expect("EWF project");
    let (ci, bi) = {
        let p = s.project().expect("project");
        (p.page_by_num(card_page).expect("card sheet").index, p.page_by_num(box_page).expect("box sheet").index)
    };
    // (x of the box connection, address, data point text, wired up to the line of the sensor)
    let boxes = [(780.0, "AE1.1", "L01.TF02.MW01", true), (380.0, "AE1.2", "", true), (1100.0, "DE1.1", "L01.PU01.MW01", false)];
    let first = s.project().expect("project").next_sym_index();
    let card = first;
    let rows_and_boxes: Vec<(i64, i64)> = (0..boxes.len() as i64).map(|k| (first + 1 + 2 * k, first + 2 + 2 * k)).collect();
    let p = s.project_mut().expect("project");
    let sym = |id: i64, lines: &[(&str, String)]| {
        let mut r = Record::new(format!("Sym {id}"));
        for (k, v) in lines {
            r.set(k, v);
        }
        r
    };
    p.put_sym(sym(card, &[("kind", "MMod_D".into()), ("lage", format!("{card_page}.9")), ("pge", ci.to_string()), ("typ", "PCD2.E165".into())]));
    for (k, ((row, bx), (_, address, text, _))) in rows_and_boxes.iter().zip(&boxes).enumerate() {
        let texts = vec![("txt", address.to_string()), ("tx1", text.to_string())];
        let mut rl = vec![("kind", format!("lMod_{k:03}")), ("lage", format!("{card_page}.9")), ("pge", ci.to_string()), ("sym", bx.to_string()), ("mod", card.to_string()), ("ans", "0".into())];
        rl.extend(texts.clone());
        p.put_sym(sym(*row, &rl));
        let mut bl = vec![("kind", "LAbb_inp".to_string()), ("lage", format!("{box_page}.9")), ("pge", bi.to_string()), ("sym", row.to_string()), ("ans", "0".into())];
        bl.extend(texts);
        p.put_sym(sym(*bx, &bl));
    }
    let style = kxewf::session::default_line_style();
    for (k, ((row, bx), (x, address, text, wired))) in rows_and_boxes.iter().zip(&boxes).enumerate() {
        put_group(s, card_page, (*row, *bx), &format!("lMod_{k:03}"), [1000.0, 300.0 + 120.0 * k as f64], &[("sBez", address), ("sTx1", text)], &[]);
        let at = [*x, 900.0];
        put_group(s, box_page, (*bx, *row), "LAbb_inp", at, &[("sBez", address), ("sTx1", text)], &[("1", at)]);
        if *wired {
            s.add_line(box_page, [*x, 784.0], at, &style).expect("a wire to the sensor line");
        }
    }
    w.doc.touch_all();
}

/// What the channel check found, as comparable lines: severity, kind, sheet, place, text, objects and the repair.
fn chan_lines(w: &mut Workspace) -> Vec<String> {
    let r = w.doc.chan_report().expect("channel report");
    r.findings.iter().map(|f| format!("{:?} {:?} {} {:?} {} {:?} {:?} {:?}", f.severity, f.kind, f.page, f.at.map(|p| [p[0].round(), p[1].round()]), f.text, f.objs, f.fix, f.token)).collect()
}

/// The texts of the PLC boxes (data point text of every channel), by element.
fn chan_texts(w: &Workspace, num: i64) -> Vec<(kxmodel::ElementId, String)> {
    let m = w.doc.model(num).unwrap();
    m.devices.iter().filter(|d| d.class == kxmodel::Class::PlcChannel).flat_map(|d| d.texts.iter().filter(|t| t.field == kxmodel::Field::Text(1)).map(|t| (t.id, t.text.clone()))).collect()
}

/// The texts of the PLC channels are checked and repaired the same on a kloxy schematic as on its original: the same
/// findings, one undo step for the repair, and the repaired findings are gone.
#[test]
fn the_texts_of_plc_channels_are_checked_on_a_kloxy_schematic_as_on_its_original() {
    use kxmodel::chantext::ChanKind;
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-chantext", add_io_boxes);
    // the symbols and texts of every placement are read from the model as from the EWF objects
    let (a, b) = (ewf.doc.sym_texts(), k.doc.sym_texts());
    let fields = |t: &kxmodel::symtexts::SymTexts| -> std::collections::BTreeMap<kxmodel::PlacementId, Vec<(kxmodel::ElementId, String)>> {
        let wanted = [kxmodel::Field::Text(1), kxmodel::Field::Text(2), kxmodel::Field::Text(3), kxmodel::Field::Text(4), kxmodel::Field::Desc, kxmodel::Field::Note];
        t.texts.iter().map(|(p, v)| (*p, v.iter().filter(|x| wanted.contains(&x.field)).map(|x| (x.obj, x.text.clone())).collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect()
    };
    assert!(fields(&a).len() > 3, "the sample has texts: {}", fields(&a).len());
    assert_eq!(fields(&b), fields(&a), "the texts of the placements");
    let symbols =
        |t: &kxmodel::symtexts::SymTexts| t.symb.iter().map(|(p, s)| (*p, (s.0, s.1, s.2.map(|at| [(at[0] * 10.0).round(), (at[1] * 10.0).round()])))).collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(symbols(&b), symbols(&a), "the first symbol of every placement");
    let found = chan_lines(&mut ewf);
    let report = ewf.doc.chan_report().unwrap();
    for kind in [ChanKind::WrongDevice, ChanKind::Missing, ChanKind::NoDevice, ChanKind::CodeMismatch] {
        assert!(report.findings.iter().any(|f| f.kind == kind), "{kind:?} in {found:#?}");
    }
    assert_eq!(chan_lines(&mut k), found);
    let (rk, re) = (k.doc.chan_report().unwrap(), ewf.doc.chan_report().unwrap());
    assert_eq!((&rk.tokens, &rk.devices, &rk.wired), (&re.tokens, &re.devices, &re.wired));
    assert!(std::sync::Arc::ptr_eq(&rk, &k.doc.chan_report().unwrap()), "asked again without a change, the same report");
    // checking changes nothing
    let r = same_answer(&mut ewf, &mut k, "check.texts", None);
    assert!(r.ok && r.message.starts_with("Kanaltexte: 7 Befunde"), "{}", r.message);
    assert!(!k.flags().can_undo && !k.info().dirty);
    // repairing: one undo step, the same texts, the repaired findings are gone
    let start = (chan_texts(&k, 104), state(&k, 104));
    assert_eq!(start, (chan_texts(&ewf, 104), state(&ewf, 104)));
    let r = same_answer(&mut ewf, &mut k, "check.texts", Some("korrigieren"));
    assert!(r.ok && r.message.contains("Texte korrigiert"), "{}", r.message);
    let fixed = chan_texts(&k, 104);
    assert_eq!(fixed, chan_texts(&ewf, 104));
    assert_ne!(fixed, start.0);
    assert!(fixed.iter().any(|t| t.1 == "L01.TF01.MW01") && fixed.iter().any(|t| t.1 == "L01.TF02.MW02"), "{fixed:?}");
    assert_eq!(apart(&k, &ewf, 104), Apart::default());
    assert_eq!(chan_lines(&mut k), chan_lines(&mut ewf));
    assert!(!report_has(&mut k, ChanKind::WrongDevice) && !report_has(&mut k, ChanKind::Missing));
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    assert_eq!((chan_texts(&k, 104), state(&k, 104)), start);
    assert_eq!(chan_lines(&mut k), found, "undo brings the findings back");
    assert!(!k.flags().can_undo, "one step");
    // a stale check is refused and a repair of one finding repairs only that
    let gen = k.doc.gen;
    assert!(!k.chan_fix(gen + 9, None).ok);
    let (a, b) = (ewf.chan_fix(ewf.doc.gen, Some(0)), k.chan_fix(gen, Some(0)));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert!(!b.ok || chan_texts(&k, 104) != start.0);
    assert_eq!(chan_texts(&k, 104), chan_texts(&ewf, 104));
}

fn report_has(w: &mut Workspace, kind: kxmodel::chantext::ChanKind) -> bool {
    w.doc.chan_report().unwrap().findings.iter().any(|f| f.kind == kind)
}

/// Puts a controller with two channel connections (DI0, AI1) onto sheet 104 of the sample and wires them to the sensors -104R4 and
/// -104R2 (through their terminals and cores), so that both are data points.
fn add_controller(w: &mut Workspace) {
    use kxewf::raw::Record;
    let page = 104;
    let s = w.doc.session.as_mut().expect("EWF project");
    let index = s.project().expect("project").page_by_num(page).expect("sheet").index;
    let id = s.project().expect("project").next_sym_index();
    let ken = s.project_mut().expect("project").intern_ken("SPS", "MMod_D", "", "");
    let mut rec = Record::new(format!("Sym {id}"));
    for (k, v) in [("kind", "MMod_D"), ("lage", "104.9"), ("name", "SPS Test"), ("typ", "PCD2.E165")] {
        rec.set(k, v);
    }
    rec.set("pge", &index.to_string());
    rec.set("ken", &ken.to_string());
    s.project_mut().expect("project").put_sym(rec);
    let pins = [("DI0", [1300.0, 900.0]), ("AI1", [1300.0, 940.0])];
    put_group(s, page, (id, 0), "MMod_D", [1300.0, 900.0], &[("sKen", "SPS")], &pins);
    let style = kxewf::session::default_line_style();
    // the sensor R4 on DI0, the sensor R2 on AI1
    for (a, b) in [([780.0, 784.0], [780.0, 900.0]), ([780.0, 900.0], pins[0].1), ([380.0, 784.0], [380.0, 940.0]), ([380.0, 940.0], pins[1].1)] {
        s.add_line(page, a, b, &style).expect("a wire");
    }
    w.doc.touch_all();
}

/// The data point list of a kloxy schematic is that of its original, and the Excel list is written the same.
#[test]
fn the_data_points_and_the_excel_list_are_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-datapoints", add_controller);
    let pats = kxmodel::datapoints::default_patterns();
    let points = ewf.doc.data_points(&pats).unwrap();
    assert_eq!(points.len(), 2, "{points:#?}");
    assert!(points.iter().any(|p| p.controller.ends_with(":DI0") && p.terminals.iter().any(|t| t.contains("104X4"))), "{points:#?}");
    assert_eq!(k.doc.data_points(&pats).unwrap(), points);
    assert_eq!(k.doc.io_rows().len(), ewf.doc.io_rows().len());
    // the same file, written next to the project as the command names it, and nothing in the schematic changes
    let t = kxtest::Temp::new("kxs-excel");
    let (a, b) = (t.join("ewf.csv"), t.join("kxs.csv"));
    let (ra, rb) = (kxcore::exec_arg(&mut ewf, "io.excel", Some(&a.display().to_string())), kxcore::exec_arg(&mut k, "io.excel", Some(&b.display().to_string())));
    assert!(ra.ok && rb.ok, "{} / {}", ra.message, rb.message);
    assert_eq!(rb.message.replace(&b.display().to_string(), "<file>"), ra.message.replace(&a.display().to_string(), "<file>"));
    assert_eq!(std::fs::read(&b).unwrap(), std::fs::read(&a).unwrap());
    assert!(std::fs::read_to_string(&b).unwrap().contains("-104R4"));
    assert!(!k.flags().can_undo && !k.info().dirty);
    // a project without a controller has nothing to export
    let (mut ewf, mut k, _p) = pair("kxs-datapoints-none");
    let r = same_answer(&mut ewf, &mut k, "io.excel", Some(&t.join("none.csv").display().to_string()));
    assert!(!r.ok && r.message.contains("Keine Datenpunkte"), "{}", r.message);
}

/// Adds a controller with a free channel (DI3) and a device with a free pin to sheet 104 of the sample, for `io.assign`.
fn add_free_channel(w: &mut Workspace) {
    use kxewf::raw::Record;
    let page = 104;
    let s = w.doc.session.as_mut().expect("EWF project");
    let index = s.project().expect("project").page_by_num(page).expect("sheet").index;
    let first = s.project().expect("project").next_sym_index();
    for (n, (tag, kind, name, at, pin)) in
        [("SPS2", "MMod_D", "SPS Frei", [1300.0, 700.0], ("DI3", [1300.0, 700.0])), ("B9", "MGer_B", "Fuehler", [1500.0, 700.0], ("1", [1500.0, 700.0]))].into_iter().enumerate()
    {
        let id = first + n as i64;
        let ken = s.project_mut().expect("project").intern_ken(tag, kind, "", "");
        let mut rec = Record::new(format!("Sym {id}"));
        for (k, v) in [("kind", kind), ("lage", "104.9"), ("name", name)] {
            rec.set(k, v);
        }
        rec.set("pge", &index.to_string());
        rec.set("ken", &ken.to_string());
        s.project_mut().expect("project").put_sym(rec);
        put_group(s, page, (id, 0), kind, at, &[("sKen", tag)], &[pin]);
    }
    w.doc.touch_all();
}

/// Choosing the controllers and assigning a channel give the same answers on a kloxy schematic as on its original. The wire is
/// the same, and one undo step takes it back; the controllers are part of the file of a kloxy project, so choosing one is a step.
#[test]
fn the_io_commands_are_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    // consecutive tags: the path rule would number the hand-made devices on the first edit
    let (mut ewf, mut k, _p) = pair_with("kxs-io", |w| {
        assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        add_controller(w);
        add_free_channel(w);
    });
    let list = same_answer(&mut ewf, &mut k, "io.module", None);
    assert!(list.ok && list.message.contains("SPS"), "{}", list.message);
    assert_eq!(kxcore::io::controllers(&mut ewf), kxcore::io::controllers(&mut k));
    assert!(!k.flags().can_undo);
    for arg in ["name=SPS2", "name=SPS2", "aktion=aendern;name=SPS2;neu=SPS3", "aktion=entfernen;name=SPS3", "aktion=entfernen;name=SPS3"] {
        same_answer(&mut ewf, &mut k, "io.module", Some(arg));
        assert_eq!(ewf.doc.plc_record().controllers, k.doc.plc_record().controllers, "{arg}");
        assert_eq!(kxcore::io::patterns(&ewf), kxcore::io::patterns(&k), "{arg}");
    }
    // the controllers stay, what is wired already is taken, and a wrong request is refused the same
    same_answer(&mut ewf, &mut k, "io.module", Some("name=SPS2"));
    for arg in ["kanal=-SPS2:DI3", "geraet=-B9", "kanal=-SPS2:DI9;geraet=-B9", "kanal=-SPS:DI0;geraet=-B9", "kanal=-SPS2:DI3;geraet=-B99", "kanal=-SPS2:DI3;geraet=-SPS2"] {
        let r = same_answer(&mut ewf, &mut k, "io.assign", Some(arg));
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    let before = state(&k, 104);
    let r = same_answer(&mut ewf, &mut k, "io.assign", Some("kanal=-SPS2:DI3;geraet=-B9"));
    assert!(r.ok && r.message.contains("verbunden"), "{}", r.message);
    assert_ne!(state(&k, 104), before);
    assert_eq!(apart(&k, &ewf, 104), Apart::default());
    assert_eq!(kxcore::io::controllers(&mut ewf), kxcore::io::controllers(&mut k));
    let used = kxcore::io::controllers(&mut k).into_iter().find(|c| c.tag == "-SPS2").unwrap();
    assert!(used.channels.iter().any(|c| c.pin == "DI3" && c.used && c.device.contains("-B9")), "{used:?}");
    assert!(same_answer(&mut ewf, &mut k, "io.assign", Some("kanal=-SPS2:DI3;geraet=-B9")).message.contains("belegt"));
    assert!(exec(&mut ewf, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    assert_eq!(state(&k, 104), before);
    assert_eq!(apart(&k, &ewf, 104), Apart::default());
}

/// The sheets a list was written to on one store: the numbers the project keeps for `key`, and per sheet its title, its
/// texts (with weight) and the number of lines.
type TableState = Vec<(i64, String, Vec<(String, bool)>, usize)>;

fn table_state(w: &Workspace, key: &str) -> (Vec<i64>, TableState) {
    let marks = match &w.doc.kloxy {
        Some(k) => kxdocs::lists::numbers_of(k, &k.table_sheets(key)),
        None => w.doc.kp.as_ref().and_then(|p| p.table_pages.get(key).cloned()).unwrap_or_default(),
    };
    let sheets = marks
        .iter()
        .map(|n| {
            let m = w.doc.model(*n).expect("a marked sheet");
            (*n, w.info().pages.iter().find(|p| p.num == *n).map(|p| p.title.clone()).unwrap_or_default(), m.texts.iter().map(|t| (t.text.clone(), t.bold)).collect(), m.shapes.len())
        })
        .collect();
    (marks, sheets)
}

/// A list written as table sheets is the same on both stores: the numbers kept for it, the title, texts and lines of
/// every sheet, the answer; one undo step takes it all back, one redo brings it again, and a second run replaces the sheets.
#[test]
fn table_sheets_of_a_list_are_the_same_on_a_kloxy_schematic_as_on_its_original_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-tables");
    let pages = ewf.doc.page_nums();
    assert_eq!(pages, k.doc.page_nums());
    for (arg, key) in [("art=bauteile;blatt=ja", "parts"), ("art=adern;blatt=ja", "adern")] {
        let r = same_answer(&mut ewf, &mut k, "eval.list", Some(arg));
        assert!(r.ok && r.message.contains("geschrieben"), "{arg}: {}", r.message);
        let (a, b) = (table_state(&ewf, key), table_state(&k, key));
        assert!(!a.0.is_empty() && a.0.iter().all(|n| !pages.contains(n)), "{arg}: new sheets {:?}", a.0);
        assert_eq!(a, b, "{arg}");
        assert!(a.1.iter().all(|s| s.2.iter().any(|t| t.1) && s.3 > 0), "every sheet has a header and a line under it");
        assert!(k.flags().can_undo && k.info().dirty);
        // again: the same sheets, no further ones
        let all = ewf.doc.page_nums().len();
        assert!(same_answer(&mut ewf, &mut k, "eval.list", Some(arg)).ok);
        assert_eq!((table_state(&ewf, key), ewf.doc.page_nums().len()), (a.clone(), all));
        assert_eq!(table_state(&k, key), a);
        assert_eq!(k.doc.page_nums().len(), all);
    }
    // the steps back: both runs of both lists, then nothing is left
    for _ in 0..4 {
        assert!(exec(&mut ewf, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    }
    assert_eq!((ewf.doc.page_nums(), k.doc.page_nums()), (pages.clone(), pages.clone()));
    assert!(table_state(&ewf, "parts").0.is_empty() && table_state(&k, "parts").0.is_empty() && table_state(&k, "adern").0.is_empty());
    assert!(!k.flags().can_undo);
    let first = table_state(&ewf, "parts");
    assert!(exec(&mut ewf, "edit.redo").ok && exec(&mut k, "edit.redo").ok);
    assert_eq!(table_state(&ewf, "parts"), table_state(&k, "parts"));
    assert!(!table_state(&k, "parts").0.is_empty() && first.0.is_empty());
}

/// The page commands keep the marks of the lists written as table sheets, the same on both stores: moving a list sheet
/// moves its mark, copying leaves the lists alone, removing takes the mark away (and the project record keeps no dead
/// sheet), and every step is one undo.
#[test]
fn the_page_commands_keep_the_marks_of_the_table_sheets_the_same_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-table-pages");
    assert!(same_answer(&mut ewf, &mut k, "eval.list", Some("art=bauteile;blatt=ja")).ok);
    let written = table_state(&ewf, "parts");
    assert_eq!(written, table_state(&k, "parts"));
    let first = written.0[0];
    let to = ewf.doc.next_page_num() + 5;
    for w in [&mut ewf, &mut k] {
        w.page_move(first, to).expect("moved");
    }
    let moved = table_state(&ewf, "parts");
    assert_eq!(moved.0[0], to, "the mark moved with the sheet");
    assert_eq!(moved, table_state(&k, "parts"));
    assert_eq!(k.doc.page_nums(), ewf.doc.page_nums());
    for w in [&mut ewf, &mut k] {
        w.pages_copy(&[to], None, &[]).expect("copied");
    }
    assert_eq!((table_state(&ewf, "parts"), table_state(&k, "parts")), (moved.clone(), moved.clone()), "a copy is no list sheet");
    for w in [&mut ewf, &mut k] {
        w.pages_remove(&[to]).expect("removed");
    }
    let removed = table_state(&ewf, "parts");
    assert!(!removed.0.contains(&to) && !removed.0.contains(&first));
    assert_eq!(removed, table_state(&k, "parts"));
    let kept = k.doc.kloxy.as_ref().unwrap().folder.data.project.tables.get("parts").cloned().unwrap_or_default();
    assert_eq!(kept.len(), removed.0.len(), "the project record keeps no sheet that is gone: {kept:?}");
    // the three steps back
    for _ in 0..3 {
        assert!(exec(&mut ewf, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(table_state(&ewf, "parts"), written);
    assert_eq!(table_state(&k, "parts"), written);
    assert_eq!(k.doc.page_nums(), ewf.doc.page_nums());
}

/// Without a data point the I/O sheets are refused alike and nothing is written.
#[test]
fn the_io_sheets_without_a_data_point_are_refused_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-io-sheets-none");
    let r = same_answer(&mut ewf, &mut k, "io.sheets", None);
    assert!(!r.ok && r.message.contains("Keine Datenpunkte"), "{}", r.message);
    assert!(!k.flags().can_undo && !k.info().dirty);
}

/// A list that is a list object in EWF has no table sheet, on either store.
#[test]
fn a_list_object_is_no_table_sheet_on_either_store() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-table-object");
    let r = same_answer(&mut ewf, &mut k, "eval.list", Some("art=klemmen;blatt=ja"));
    assert!(!r.ok && !k.flags().can_undo, "{}", r.message);
}

/// The words an output shows, sorted: the table and the title block.
fn words(items: &[kxmodel::draw::Item]) -> Vec<String> {
    let mut out: Vec<String> = items
        .iter()
        .filter_map(|i| match &i.prim {
            kxmodel::draw::Prim::Text { text, .. } if !text.trim().is_empty() => Some(text.clone()),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

/// The pages of the PDF of a list show what the sheets written into the project show, title block and logo included,
/// on both stores; the PDF of a list object is laid out the same.
#[test]
fn the_pdf_of_a_list_shows_the_title_block_of_its_sheets_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-pdf-block");
    let mut first_words = Vec::new();
    for w in [&mut ewf, &mut k] {
        for kind in ["adern", "geraete"] {
            let (pages, rows) = w.doc.list_pdf_pages(kind, None).unwrap();
            assert!(rows > 0 && !pages.is_empty(), "{kind}");
            let first = w.doc.next_page_num();
            let written = w.list_write(kind).unwrap();
            assert_eq!((written.pages.len(), written.pages[0]), (pages.len(), first), "{kind}");
            for (n, page) in pages.iter().enumerate() {
                let sheet = w.doc.page_items(written.pages[n]);
                assert_eq!(words(&page.items), words(&sheet), "{kind}: page {n}");
            }
            if kind == "adern" {
                first_words.push(words(&pages[0].items));
            }
            assert!(w.undo());
        }
        let (terminals, _) = w.doc.list_pdf_pages("klemmen", None).unwrap();
        assert!(!terminals.is_empty());
    }
    assert_eq!(first_words[0], first_words[1], "the same page on both stores");
    assert!(first_words[0].iter().any(|t| t == "Firma AG"), "the logo is in the title block");
}

/// The I/O sheets are the same on both stores: the same sheets and texts, replaced when run again, one undo step.
#[test]
fn the_io_sheets_are_the_same_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with("kxs-io-sheets", |w| {
        assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        add_controller(w);
        add_free_channel(w);
    });
    let pages = ewf.doc.page_nums();
    let r = same_answer(&mut ewf, &mut k, "io.sheets", None);
    assert!(r.ok && r.message.contains("E/A-Liste auf Blatt"), "{}", r.message);
    // the data point list is the same on both stores
    let points = (listed(&mut ewf, "datenpunkte"), listed(&mut k, "datenpunkte"));
    assert!(points.0.as_ref().is_ok_and(|d| !d.2.is_empty()), "{:?}", points.0.as_ref().map(|d| d.2.len()));
    assert_eq!(points.0, points.1);
    let (a, b) = (table_state(&ewf, "io"), table_state(&k, "io"));
    assert!(!a.0.is_empty() && a.1[0].2.iter().any(|t| t.0 == "Datenpunkt" && t.1), "{:?}", a.1[0].2);
    assert!(a.1.iter().any(|s| s.2.iter().any(|t| t.0.contains("-SPS"))), "the controller in the channel column");
    assert_eq!(a, b);
    // wrong input is refused alike and changes nothing
    for arg in ["erstes=abc", "form=C:/gibt/es/nicht.ewp"] {
        let r = same_answer(&mut ewf, &mut k, "io.sheets", Some(arg));
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    assert_eq!(table_state(&k, "io"), b);
    // again: replaced; then back to the controllers and the wire, and to the start
    let sheets = ewf.doc.page_nums().len();
    assert!(same_answer(&mut ewf, &mut k, "io.sheets", None).ok);
    assert_eq!((table_state(&ewf, "io"), ewf.doc.page_nums().len()), (b.clone(), sheets));
    assert_eq!((table_state(&k, "io"), k.doc.page_nums().len()), (b, sheets));
    for _ in 0..2 {
        assert!(exec(&mut ewf, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    }
    assert_eq!((ewf.doc.page_nums(), k.doc.page_nums()), (pages.clone(), pages));
    assert!(table_state(&k, "io").0.is_empty() && table_state(&ewf, "io").0.is_empty());
}

/// Wires arranged on both stores come out the same (wires and dots), and one undo step takes the arranging back.
#[test]
fn wires_are_arranged_on_a_kloxy_schematic_as_on_its_original() {
    use super::twin_commands::{draw_untidy_wires, free_spot, PAGE};
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-arrange");
    let at = free_spot(&ewf);
    for w in [&mut ewf, &mut k] {
        draw_untidy_wires(w, at);
    }
    let drawn = apart(&k, &ewf, PAGE);
    assert_eq!(drawn, Apart::default(), "drawn the same");
    let before = wires(&k, PAGE).len();
    let r = same_answer(&mut ewf, &mut k, "arr.wires", None);
    assert!(r.ok && r.message.contains("Leitungen geordnet"), "{}", r.message);
    assert!(wires(&k, PAGE).len() < before, "doubled and joined pieces are gone");
    assert_eq!(apart(&k, &ewf, PAGE), Apart::default(), "arranged the same");
    // arranged once, nothing more to do
    let again = same_answer(&mut ewf, &mut k, "arr.wires", None);
    assert!(again.message.contains("schon sauber"), "{}", again.message);
    // the arranging is one step, the drawing another
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!(wires(&k, PAGE).len(), before);
    assert_eq!(apart(&k, &ewf, PAGE), Apart::default(), "undone the same");
}

/// The terminal plan of a kloxy schematic is never apart from its wiring; `term.plan` leaves the sheets as on its original
/// and has the EWF project rebuild its plan when the twin is saved.
#[test]
fn the_terminal_plan_leaves_the_sheets_of_a_kloxy_schematic_as_those_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-termplan");
    let r = exec(&mut ewf, "term.plan");
    assert!(r.ok, "{}", r.message);
    let r = exec(&mut k, "term.plan");
    assert!(r.ok && r.changed.is_empty(), "{}", r.message);
    for num in k.doc.page_nums() {
        assert_eq!(apart(&k, &ewf, num), Apart::default(), "sheet {num}");
    }
}

#[test]
fn converting_a_kxs_schema_says_it_is_one_already() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("tokloxy-twin");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some() && w.doc.session.is_none(), "{:?}", w.doc.error);
    let r = exec(&mut w, "file.tokloxy");
    assert!(!r.ok && r.message == "Das ist schon ein KXS-Schema.", "{}", r.message);
    assert!(kxcore::commands::spec("file.tokloxy").is_some_and(|c| c.kloxy));
}
