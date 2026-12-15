//! The follow-up after a change: principle links and their references, the tag rule by path, the contact mirror.
//! Works on a copy of Schema_A3 (devices -M1 on page 11, principle base from page 12).

use kxcore::{exec_arg, Workspace};
use kxmodel::{ElementId, PlacementId};

/// Working copy of Schema_A3; hold it as `_p`, dropping it removes the folder.
fn sample_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::schema_a3(&format!("follow-{tag}"));
    let w = Workspace::open_ewf(p.path()); // needs the session: a principle sheet is made by cloning a sheet file (`add_page_doc`) and symbols are located through it
    assert!(w.doc.session.is_some(), "{:?}", w.doc.error);
    (w, p)
}

/// The sensor KTB002 of the HLK library.
fn sensor_file() -> kxewf::library::SymbolFile {
    let lib = kxewf::library::Library::open(&kxtest::vendor("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    kxewf::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap()
}

/// Adds the principle page 50 (frame of page 12) with a sensor at (300, 800); returns the sensor's placement.
fn principle_page(w: &mut Workspace) -> (PlacementId, Vec<ElementId>) {
    let f = sensor_file();
    let s = w.doc.session.as_mut().unwrap();
    s.ensure_loaded(12).unwrap();
    let mut doc = s.doc(12).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(50, doc, "Prinzip").unwrap();
    let r = s.place_symbol(50, &f, [300.0, 800.0], None).unwrap();
    let sym = s.doc(50).unwrap().objs(&r).into_iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).map(kxewf::devices::placement_id).unwrap();
    (sym, r)
}

/// Texts on a page that start with `prefix`.
fn texts(w: &Workspace, page: i64, prefix: &str) -> Vec<(ElementId, String)> {
    let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    d.objects.iter().zip(d.ids()).filter(|(o, _)| o.raw_kind() == "Text").filter_map(|(o, i)| o.text().filter(|t| t.starts_with(prefix)).map(|t| (ElementId::from_u32(i), t))).collect()
}

/// Text of the field `kind` (`sKen`, `sLge` …) of a symbol and its id.
fn field(w: &Workspace, page: i64, sym: PlacementId, kind: &str) -> Option<(ElementId, String)> {
    let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    d.objects
        .iter()
        .zip(d.ids())
        .find(|(o, _)| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym))
        .map(|(o, i)| (ElementId::from_u32(i), o.text().unwrap_or_default()))
}

/// Main placement of the device with this tag: page and objects.
fn located(w: &mut Workspace, tag: &str) -> (i64, Vec<ElementId>) {
    let s = w.doc.session.as_mut().unwrap();
    let k = s.devices().by_tag(tag).unwrap_or_else(|| panic!("no device {tag}")).id;
    let d = kxsdk::principle::xrefs::syms_of_ken(s, k)[0];
    s.locate(d).unwrap()
}

/// Without a change the follow-up writes nothing and stays fast.
#[test]
fn follow_without_edit_changes_nothing() {
    let (mut w, _p) = sample_a3("idle");
    let r = w.follow_after();
    assert!(r.pages.is_empty(), "{r:?}");
    let g = w.doc.gen;
    let t = std::time::Instant::now();
    let r = w.follow_after();
    assert!(r.pages.is_empty());
    assert_eq!(w.doc.gen, g);
    assert!(t.elapsed().as_millis() < 5, "a second run without a change must return at once");
}

/// Linking a principle symbol with -M1 (without AKS), natively like EWF: it becomes a part symbol of -M1 and shows
/// tag and place in own fields; the device shows the reference into the principle. Both jump to the other side;
/// after moving -M1 the principle shows the new column. Undo takes everything back, unlinking too.
#[test]
fn principle_symbol_linked_to_device_without_aks() {
    let (mut w, _p) = sample_a3("link");
    let (sensor, objs) = principle_page(&mut w);
    w.select_ids(50, objs);
    w.view.set_sel_page(50);
    w.doc.touch_all();
    assert!(w.doc.ensure_kp().is_some());
    w.follow_after();
    let r = exec_arg(&mut w, "pr.link", Some("bmk=-M1"));
    assert!(r.ok, "{}", r.message);
    // M1 is on page 11, column 4; the principle symbol on page 50
    let (m1, m1_place) = {
        let s = w.doc.session.as_ref().unwrap();
        let k = s.devices().by_tag("-M1").unwrap().id;
        let d = kxsdk::principle::xrefs::syms_of_ken(s, k)[0];
        (d, s.devices().placement(d).unwrap().location.clone())
    };
    // native: part symbol of -M1 (kind LGer), fields tag and place, no free texts
    {
        let devs = w.doc.devices();
        let p = devs.placement(sensor).unwrap();
        assert_eq!(p.master, Some(m1));
        assert_eq!((p.role, p.class, p.letter.as_str()), (kxmodel::Role::Linked, kxmodel::Class::Equipment, ""), "LGer");
    }
    assert_eq!(field(&w, 50, sensor, "sKen").map(|f| f.1), Some("-M1".to_string()));
    assert_eq!(field(&w, 50, sensor, "sLge").map(|f| f.1), Some(format!("/{m1_place}")));
    assert!(texts(&w, 50, "-M1").is_empty(), "no text group any more: {:?}", texts(&w, 50, ""));
    let on_dev = texts(&w, 11, "/50.");
    assert_eq!(on_dev.len(), 1, "reference at the device missing: {:?}", texts(&w, 11, "/"));
    // a click on "/50.x" at the device leads to the principle symbol, a click on the place in the principle to the device
    assert_eq!(w.doc.xref_text_targets(11, on_dev[0].0), vec![(50, sensor)]);
    let lge = field(&w, 50, sensor, "sLge").unwrap().0;
    assert!(w.doc.session.as_ref().unwrap().link_targets(50, lge).iter().any(|t| t.page == 11), "jump into the circuit diagram missing");
    // linked in the PDF (at the device; the place in the principle is a reference field as for contacts)
    let pdf = w.doc.xref_pdf_links(&[11, 50]);
    assert!(pdf.get(&11).is_some_and(|v| !v.is_empty()), "{pdf:?}");
    // -M1 one column to the right: the principle shows the new place
    let (pg, objs) = w.doc.session.as_mut().unwrap().locate(m1).unwrap();
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().move_objects(pg, &objs, 200.0, 0.0);
    w.doc.touch(pg);
    w.follow_after();
    let moved = field(&w, 50, sensor, "sLge").unwrap().1;
    assert_ne!(moved, format!("/{m1_place}"), "the principle must show the new column");
    assert_eq!(texts(&w, 11, "/50.").len(), 1, "the reference at the device moves along");
    assert!(w.undo());
    w.follow_after();
    assert_eq!(field(&w, 50, sensor, "sLge").unwrap().1, format!("/{m1_place}"));
    // unlink: fields empty, no reference at the device, the symbol stays LGer without a device
    let ids = {
        let s = w.doc.session.as_ref().unwrap();
        let d = s.doc(50).unwrap();
        let id =
            d.objects.iter().zip(d.ids()).find(|(o, _)| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sensor)).map(|(_, i)| ElementId::from_u32(i)).unwrap();
        s.expand_groups(50, &[id])
    };
    w.select_ids(50, ids);
    let r = exec_arg(&mut w, "pr.link", Some("aktion=entfernen"));
    assert!(r.ok, "{}", r.message);
    w.follow_after();
    assert_eq!(w.doc.devices().placement(sensor).unwrap().master, None);
    assert_eq!(field(&w, 50, sensor, "sKen").map(|f| f.1), Some(String::new()));
    assert!(texts(&w, 11, "/50.").is_empty(), "the reference at the device must go: {:?}", texts(&w, 11, "/"));
    assert!(w.undo());
    w.follow_after();
    assert_eq!(w.doc.devices().placement(sensor).unwrap().master, Some(m1));
    assert_eq!(texts(&w, 11, "/50.").len(), 1);
}

/// An old principle page with a free text "-M1" beside the symbol: a suggestion in the check, one click links.
#[test]
fn free_tag_text_beside_principle_symbol_is_suggested() {
    let (mut w, _p) = sample_a3("suggest");
    principle_page(&mut w);
    w.doc.session.as_mut().unwrap().add_text(50, [330.0, 800.0], "-M1", 9.0).unwrap();
    w.doc.touch_all();
    assert!(w.doc.ensure_kp().is_some());
    // as in the program: the first job after opening sets the base
    w.follow_pending();
    let r = w.doc.chan_check().unwrap();
    let hit = r.items.iter().find(|f| f.rule == "Verknüpfung vorgeschlagen").unwrap_or_else(|| panic!("{:?}", r.items));
    let o = w.chan_fix(r.gen, Some(hit.idx));
    assert!(o.ok, "{}", o.message);
    // the core thread runs the follow-up after every job
    assert!(w.follow_pending());
    assert!(w.doc.take_followed().is_some_and(|f| f.changed.contains(&11)));
    assert_eq!(texts(&w, 11, "/50.").len(), 1, "after linking the reference stands at the device");
    let r = w.doc.chan_check().unwrap();
    assert!(!r.items.iter().any(|f| f.rule == "Verknüpfung vorgeschlagen"), "{:?}", r.items);
}

fn has_tag(w: &Workspace, txt: &str) -> bool {
    w.doc.session.as_ref().unwrap().project().unwrap().kens().any(|r| r.get_str("txt").is_some_and(|t| t.trim() == txt))
}

/// Switching tagging by page and path on, undo; moving a device changes its tag; one set by hand stays.
#[test]
fn tag_rule_by_path_live() {
    let (mut w, _p) = sample_a3("tagrule");
    w.follow_pending();
    assert!(has_tag(&w, "M1"));
    let r = exec_arg(&mut w, "proj.tagrule", Some("pfad"));
    assert!(r.ok, "{}", r.message);
    assert!(has_tag(&w, "11M4") && !has_tag(&w, "M1"), "{}", r.message);
    assert!(w.undo());
    w.follow_pending();
    assert!(has_tag(&w, "M1") && !w.doc.tag_rule_on());
    assert!(w.redo());
    w.follow_pending();
    assert!(has_tag(&w, "11M4") && w.doc.tag_rule_on());
    // 11M4 one column to the right: 11M5
    let (pg, objs) = located(&mut w, "11M4");
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().move_objects(pg, &objs, 200.0, 0.0);
    w.doc.touch(pg);
    let f = w.follow_after();
    assert!(has_tag(&w, "11M5"), "{f:?}");
    // "M9" by hand: stays also after moving
    let (pg, objs) = located(&mut w, "11M5");
    w.select_ids(pg, objs);
    let r = exec_arg(&mut w, "dev.tag", Some("-M9"));
    assert!(r.ok, "{}", r.message);
    assert!(has_tag(&w, "M9"));
    let (pg, objs) = located(&mut w, "M9");
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().move_objects(pg, &objs, -200.0, 0.0);
    w.doc.touch(pg);
    w.follow_after();
    assert!(has_tag(&w, "M9"), "set by hand stays");
    // "auto": by path again
    let (pg, objs) = located(&mut w, "M9");
    w.select_ids(pg, objs);
    let r = exec_arg(&mut w, "dev.tag", Some("auto"));
    assert!(r.ok, "{}", r.message);
    assert!(has_tag(&w, "11M4"), "after \"auto\" by path again");
}

/// A contact moves into another column: the contact mirror of its coil shows the new place at once, and one
/// undo takes back both.
#[test]
fn moved_contact_updates_mirror_in_same_undo_step() {
    let (mut w, _p) = sample_a3("mirror");
    w.follow_after();
    // a contact with a coil: a linked placement of a switching kind with a master
    let (page, sym, coil) = {
        let devs = w.doc.devices();
        let is_contact = |p: &kxmodel::PlacementInfo| matches!(p.class, kxmodel::Class::Switch | kxmodel::Class::Coil | kxmodel::Class::Protection);
        let c = devs.placements().iter().find(|p| p.role == kxmodel::Role::Linked && is_contact(p) && p.master.is_some()).expect("a contact in the sample");
        (c.page, c.id, c.master.unwrap())
    };
    // the coil's sQue carry no `sym`: find them through the device group
    let mirror = |w: &mut Workspace| -> Vec<String> {
        let s = w.doc.session.as_mut().unwrap();
        let (num, objs) = s.locate(coil).unwrap();
        let d = s.doc(num).unwrap();
        objs.iter().filter_map(|i| d.obj(*i)).filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).collect()
    };
    let before = mirror(&mut w);
    let (_, objs) = w.doc.session.as_mut().unwrap().locate(sym).unwrap();
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().move_objects(page, &objs, 400.0, 0.0);
    w.doc.touch(page);
    let t0 = std::time::Instant::now();
    let r = w.follow_after();
    // under 10 ms on the reference project in the optimized build (measured 8 ms), with room for slow machines
    #[cfg(not(debug_assertions))]
    assert!(t0.elapsed().as_millis() < 20, "follow-up too slow: {:?}", t0.elapsed());
    #[cfg(debug_assertions)]
    let _ = t0;
    let after = mirror(&mut w);
    assert_ne!(before, after, "the contact mirror must show the new place ({r:?})");
    assert!(w.undo());
    w.follow_after();
    assert_eq!(mirror(&mut w), before);
}
