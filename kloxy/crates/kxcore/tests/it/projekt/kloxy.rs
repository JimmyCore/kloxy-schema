//! Converting the open project into the kloxy format, and opening the result.

use kxcore::{exec, Workspace};

#[test]
fn the_project_is_converted_next_to_itself_and_never_over_an_existing_one() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("tokloxy");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let (dir, msg) = kxcore::kloxy::convert(&mut w).expect("converted");
    assert_eq!(dir, p.path().with_extension("kxs"));
    assert!(msg.contains("In kloxy umgewandelt"), "{msg}");
    let back = kxkxp::Folder::open(&dir).expect("a kloxy schematic");
    assert_eq!(back.data.project.sheets.len(), w.doc.session.as_ref().unwrap().page_nums().len());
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
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.is_open() && k.doc.session.is_none() && k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    assert_eq!(pages(&k), pages(&ewf));
    for num in ewf.doc.page_nums() {
        let (a, b) = (ewf.doc.model(num).expect("model"), k.doc.model(num).expect("model"));
        assert_eq!((&a.order, &a.what), (&b.order, &b.what), "the elements of sheet {num}");
        // the company logo is not kept with a kloxy project
        let logos: Vec<_> = a.form_items.iter().filter(|f| f.kind == kxmodel::FormKind::Logo).map(|f| f.id).collect();
        let drawn = |items: &[kxmodel::draw::Item]| items.iter().filter(|i| !i.obj.is_some_and(|o| logos.contains(&o))).map(|i| i.obj).collect::<Vec<_>>();
        let (da, db) = (ewf.doc.page_items(num), k.doc.page_items(num));
        assert_eq!(drawn(&da), drawn(&db), "the draw list of sheet {num}");
        assert_eq!(ewf.doc.header(num), k.doc.header(num), "the head of sheet {num}");
        let (pa, pb) = (ewf.doc.page_bytes(num).0, k.doc.page_bytes(num).0);
        assert_eq!(pa[..4 + 8 * 11], pb[..4 + 8 * 11], "the head of the picture of sheet {num}");
        let device = b.devices.first().map(|d| d.symbol);
        assert_eq!(device.map(|d| k.doc.selectable(num)(d)), device.map(|d| ewf.doc.selectable(num)(d)));
    }
    // what still needs the EWF session says so; view commands work
    k.select_ids(102, [k.doc.model(102).unwrap().devices[0].symbol]);
    let r = exec(&mut k, "mod.copy");
    assert!(!r.ok && r.message == kxcore::commands::EWF_ONLY, "{}", r.message);
    assert!(exec(&mut k, "view.grid").ok);
}

fn ev(kind: &str, page: i64, at: [f64; 2]) -> kxcore::InputEv {
    kxcore::InputEv { kind: kind.into(), page, x: at[0], y: at[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

#[test]
fn clicks_and_frames_select_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-select");
    let mut ewf = Workspace::open(p.path());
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
    let mut ewf = Workspace::open(p.path());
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
    let mut ewf = Workspace::open(p.path());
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
    let mut ewf = Workspace::open(p.path());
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
    let mut ewf = Workspace::open(p.path());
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
    let (a, b) = (Workspace::open(&ewf), Workspace::open(&kloxy));
    assert!(a.doc.error.is_none() && b.doc.error.is_none() && b.doc.kloxy.is_some(), "{:?} {:?}", a.doc.error, b.doc.error);
    assert_eq!(pages(&a), pages(&b), "the same first sheet");
    assert_eq!(a.doc.header(1), b.doc.header(1), "the same head data from the template");
    assert!(new_project_as("Neu", &dir, template.path(), std::path::Path::new(&form.path), "x", ProjectFormat::Kloxy).is_err(), "never over an existing one");
    assert_eq!(ProjectFormat::parse(" Kloxy "), Some(ProjectFormat::Kloxy));
    assert_eq!(ProjectFormat::parse("pdf"), None);
}
