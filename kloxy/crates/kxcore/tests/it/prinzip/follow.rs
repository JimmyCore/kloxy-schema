//! The follow-up after a change: principle links and their references, the tag rule by path, the contact mirror.
//! Works on a copy of Mehrzweckhalle Nord (devices -102M2 on page 102, principle base from page 102), opened as a kloxy project.

use super::{add_sheet, place_symbol};
use kxcore::{exec_arg, Workspace};
use kxmodel::edit::{Edit, Wires};
use kxmodel::{ElementId, Field, PlacementId};

/// Working copy of Mehrzweckhalle Nord; hold it as `_p`, dropping it removes the folder.
fn sample(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("follow-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    (w, p)
}

/// The sensor KTB002 of the HLK library.
fn sensor_file() -> kxmodel::symbol::SymbolDefinition {
    let lib = kxmodel::library::Library::open(&kxtest::vendor("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    kxadapter::ewf::read_library_symbol(&lib.find("KTB002").unwrap()).unwrap()
}

/// Adds the principle sheet 50 (form of sheet 102) with a sensor at (300, 800); returns the sensor's placement and its parts.
fn principle_page(w: &mut Workspace) -> (PlacementId, Vec<ElementId>) {
    add_sheet(w, 50, "Prinzip", 102, true);
    place_symbol(w, 50, &sensor_file(), [300.0, 800.0])
}

/// Free texts on a page that start with `prefix`.
fn texts(w: &Workspace, page: i64, prefix: &str) -> Vec<(ElementId, String)> {
    w.doc.model(page).unwrap().texts.iter().filter(|t| t.text.starts_with(prefix)).map(|t| (t.id, t.text.clone())).collect()
}

/// Text of the field `kind` of a symbol and its id.
fn field_text(w: &Workspace, page: i64, sym: PlacementId, kind: &Field) -> Option<(ElementId, String)> {
    w.doc.model(page)?.dev_texts().find(|t| t.placement == Some(sym) && &t.field == kind).map(|t| (t.id, t.text.clone()))
}

/// The page and the parts of a placement.
fn parts_of(w: &Workspace, sym: PlacementId) -> (i64, Vec<ElementId>) {
    let page = w.doc.devices().placement(sym).expect("the placement").page;
    let members = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(sym)).expect("the symbol on its sheet").members.clone();
    (page, members)
}

/// Main placement of the device with this tag: page and parts.
fn located(w: &Workspace, tag: &str) -> (i64, Vec<ElementId>) {
    let k = w.doc.devices().by_tag(tag).unwrap_or_else(|| panic!("no device {tag}")).id;
    parts_of(w, kxsdk::api::principle::xrefs::syms_of_ken(w.doc.store().unwrap(), k)[0])
}

/// Moves parts of a page sideways as one step, the wires on them following as when dragging; false when the rules refuse.
fn try_shift(w: &mut Workspace, page: i64, ids: &[ElementId], dx: f64) -> bool {
    let ids = ids.to_vec();
    w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, |sheet| Edit::MoveParts { sheet, ids, by: [dx, 0.0], wires: Wires::Follow })).is_ok()
}

/// [`try_shift`] where the move has to work.
fn shift(w: &mut Workspace, page: i64, ids: &[ElementId], dx: f64) {
    assert!(try_shift(w, page, ids, dx), "the move of {ids:?} by {dx} is refused");
}

/// Without a change the follow-up writes nothing and stays fast.
#[test]
fn follow_without_edit_changes_nothing() {
    let (mut w, _p) = sample("idle");
    let r = w.follow_after();
    assert!(r.pages.is_empty(), "{r:?}");
    let g = w.doc.gen;
    let t = std::time::Instant::now();
    let r = w.follow_after();
    assert!(r.pages.is_empty());
    assert_eq!(w.doc.gen, g);
    assert!(t.elapsed().as_millis() < 5, "a second run without a change must return at once");
}

/// Linking a principle symbol with -102M2 (without AKS), natively like EWF: it becomes a part symbol of -102M2 and shows
/// tag and place in own fields; the device shows the reference into the principle. Both jump to the other side;
/// after moving -102M2 the principle shows the new column. Undo takes everything back, unlinking too.
#[test]
fn principle_symbol_linked_to_device_without_aks() {
    let (mut w, _p) = sample("link");
    let (sensor, objs) = principle_page(&mut w);
    w.select_ids(50, objs);
    w.view.set_sel_page(50);
    w.follow_after();
    let r = exec_arg(&mut w, "pr.link", Some("bmk=-102M2"));
    assert!(r.ok, "{}", r.message);
    // M1 is on page 102, column 2; the principle symbol on page 50
    let (m1, m1_place) = {
        let k = w.doc.devices().by_tag("-102M2").unwrap().id;
        let d = kxsdk::api::principle::xrefs::syms_of_ken(w.doc.store().unwrap(), k)[0];
        (d, w.doc.devices().placement(d).unwrap().location.clone())
    };
    // native: part symbol of -102M2 (kind LGer), fields tag and place, no free texts
    {
        let devs = w.doc.devices();
        let p = devs.placement(sensor).unwrap();
        assert_eq!(p.master, Some(m1));
        assert_eq!((p.role, p.class, p.letter.as_str()), (kxmodel::Role::Linked, kxmodel::Class::Equipment, ""), "LGer");
    }
    assert_eq!(field_text(&w, 50, sensor, &Field::Tag).map(|f| f.1), Some("=L01+TZ01-102M2".to_string()));
    assert_eq!(field_text(&w, 50, sensor, &Field::Location).map(|f| f.1), Some(format!("/{m1_place}")));
    assert!(texts(&w, 50, "-102M2").is_empty(), "no text group any more: {:?}", texts(&w, 50, ""));
    let on_dev = texts(&w, 102, "/50.");
    assert_eq!(on_dev.len(), 1, "reference at the device missing: {:?}", texts(&w, 102, "/"));
    // a click on "/50.x" at the device leads to the principle symbol, a click on the place in the principle to the device
    assert_eq!(w.doc.xref_text_targets(102, on_dev[0].0), vec![(50, sensor)]);
    let lge = field_text(&w, 50, sensor, &Field::Location).unwrap().0;
    assert!(w.doc.link_targets(50, lge).iter().any(|t| t.page == 102), "jump into the circuit diagram missing");
    // linked in the PDF (at the device; the place in the principle is a reference field as for contacts)
    let pdf = w.doc.xref_pdf_links(&[102, 50]);
    assert!(pdf.get(&102).is_some_and(|v| !v.is_empty()), "{pdf:?}");
    // -102M2 one column to the right: the principle shows the new place
    let (pg, objs) = parts_of(&w, m1);
    shift(&mut w, pg, &objs, 200.0);
    w.follow_after();
    let moved = field_text(&w, 50, sensor, &Field::Location).unwrap().1;
    assert_ne!(moved, format!("/{m1_place}"), "the principle must show the new column");
    assert_eq!(texts(&w, 102, "/50.").len(), 1, "the reference at the device moves along");
    assert!(w.undo());
    w.follow_after();
    assert_eq!(field_text(&w, 50, sensor, &Field::Location).unwrap().1, format!("/{m1_place}"));
    // unlink: fields empty, no reference at the device, the symbol stays LGer without a device
    let ids = parts_of(&w, sensor).1;
    w.select_ids(50, ids);
    let r = exec_arg(&mut w, "pr.link", Some("aktion=entfernen"));
    assert!(r.ok, "{}", r.message);
    w.follow_after();
    assert_eq!(w.doc.devices().placement(sensor).unwrap().master, None);
    assert_eq!(field_text(&w, 50, sensor, &Field::Tag).map(|f| f.1), Some(String::new()));
    assert!(texts(&w, 102, "/50.").is_empty(), "the reference at the device must go: {:?}", texts(&w, 102, "/"));
    assert!(w.undo());
    w.follow_after();
    assert_eq!(w.doc.devices().placement(sensor).unwrap().master, Some(m1));
    assert_eq!(texts(&w, 102, "/50.").len(), 1);
}

/// An old principle page with a free text "-102M2" beside the symbol: a suggestion in the check, one click links.
#[test]
fn free_tag_text_beside_principle_symbol_is_suggested() {
    let (mut w, _p) = sample("suggest");
    principle_page(&mut w);
    let sheet = w.doc.sheet_id(50).unwrap();
    w.doc.edit(50, |s| s.apply(&Edit::AddText { sheet, at: [330.0, 800.0], text: "-102M2".into(), size: 9.0 }).map(|_| ())).unwrap();
    // as in the program: the first job after opening sets the base
    w.follow_pending();
    let r = w.doc.chan_check().unwrap();
    let hit = r.items.iter().find(|f| f.rule == "Verknüpfung vorgeschlagen").unwrap_or_else(|| panic!("{:?}", r.items));
    let o = w.chan_fix(r.gen, Some(hit.idx));
    assert!(o.ok, "{}", o.message);
    // the core thread runs the follow-up after every job
    assert!(w.follow_pending());
    assert!(w.doc.take_followed().is_some_and(|f| f.changed.contains(&102)));
    assert_eq!(texts(&w, 102, "/50.").len(), 1, "after linking the reference stands at the device");
    let r = w.doc.chan_check().unwrap();
    assert!(!r.items.iter().any(|f| f.rule == "Verknüpfung vorgeschlagen"), "{:?}", r.items);
}

fn has_tag(w: &Workspace, txt: &str) -> bool {
    w.doc.devices().by_tag(txt).is_some()
}

/// Switching tagging by page and path on, undo; moving a device changes its tag; one set by hand stays.
#[test]
fn tag_rule_by_path_live() {
    let (mut w, _p) = sample("tagrule");
    w.follow_pending();
    assert!(exec_arg(&mut w, "proj.tagrule", Some("nummer")).ok);
    assert!(exec_arg(&mut w, "proj.tagrule", Some("muster={bk}{blatt}{pfad}")).ok);
    assert!(has_tag(&w, "102M2"));
    let r = exec_arg(&mut w, "proj.tagrule", Some("pfad"));
    assert!(r.ok, "{}", r.message);
    assert!(has_tag(&w, "M1022") && !has_tag(&w, "102M2"), "{}", r.message);
    assert!(w.undo());
    w.follow_pending();
    assert!(has_tag(&w, "102M2") && !w.doc.tag_rule_on());
    assert!(w.redo());
    w.follow_pending();
    assert!(has_tag(&w, "M1022") && w.doc.tag_rule_on());
    // 102M2 one column to the right: 102M3
    let (pg, objs) = located(&w, "M1022");
    shift(&mut w, pg, &objs, 200.0);
    let f = w.follow_after();
    assert!(has_tag(&w, "M1023"), "{f:?}");
    // "M9" by hand: stays also after moving
    let (pg, objs) = located(&w, "M1023");
    w.select_ids(pg, objs);
    let r = exec_arg(&mut w, "dev.tag", Some("-M9"));
    assert!(r.ok, "{}", r.message);
    assert!(has_tag(&w, "M9"));
    let (pg, objs) = located(&w, "M9");
    shift(&mut w, pg, &objs, -200.0);
    w.follow_after();
    assert!(has_tag(&w, "M9"), "set by hand stays");
    // "auto": by path again
    let (pg, objs) = located(&w, "M9");
    w.select_ids(pg, objs);
    let r = exec_arg(&mut w, "dev.tag", Some("auto"));
    assert!(r.ok, "{}", r.message);
    assert!(has_tag(&w, "M1022"), "after \"auto\" by path again");
}

/// A contact moves into another column: the contact mirror of its coil shows the new place at once, and one
/// undo takes back both.
#[test]
fn moved_contact_updates_mirror_in_same_undo_step() {
    let (mut w, _p) = sample("mirror");
    crate::projekt::mirrored_contact(&mut w);
    w.follow_after();
    // the lines of the contact mirror stand with the coil
    let mirror = |w: &Workspace, coil: PlacementId| -> Vec<String> {
        let page = w.doc.devices().placement(coil).unwrap().page;
        let m = w.doc.model(page).unwrap();
        m.devices.iter().find(|d| d.placement == Some(coil)).map(|d| d.texts.iter().filter(|t| t.field == Field::Source).map(|t| t.text.clone()).collect()).unwrap_or_default()
    };
    // contacts with a coil: linked placements of a switching kind with a master
    let contacts: Vec<(i64, PlacementId, PlacementId)> = {
        let devs = w.doc.devices();
        let is_contact = |p: &kxmodel::PlacementInfo| matches!(p.class, kxmodel::Class::Switch | kxmodel::Class::Coil | kxmodel::Class::Protection);
        devs.placements().iter().filter(|p| p.role == kxmodel::Role::Linked && is_contact(p) && p.master.is_some()).map(|c| (c.page, c.id, c.master.unwrap())).collect()
    };
    assert!(!contacts.is_empty(), "a contact in the sample");
    // the first contact the rules let move to another column, whose coil shows it
    let mut done = None;
    'search: for (page, sym, coil) in contacts {
        let before = mirror(&w, coil);
        if before.is_empty() {
            continue;
        }
        let (_, objs) = parts_of(&w, sym);
        for dx in [400.0, -400.0, 200.0, -200.0] {
            if !try_shift(&mut w, page, &objs, dx) {
                continue;
            }
            let t0 = std::time::Instant::now();
            let r = w.follow_after();
            // under 10 ms on the reference project in the optimized build (measured 8 ms), with room for slow machines
            #[cfg(not(debug_assertions))]
            assert!(t0.elapsed().as_millis() < 20, "follow-up too slow: {:?}", t0.elapsed());
            #[cfg(debug_assertions)]
            let _ = t0;
            if mirror(&w, coil) != before {
                done = Some((coil, before, r));
                break 'search;
            }
            assert!(w.undo());
        }
    }
    let (coil, before, r) = done.expect("a contact whose move changes the mirror of its coil");
    assert_ne!(before, mirror(&w, coil), "the contact mirror must show the new place ({r:?})");
    assert!(w.undo());
    w.follow_after();
    assert_eq!(mirror(&w, coil), before);
}

#[test]
fn local_edit_reuses_other_sheet_facts_quantities_and_pdf_links() {
    use kxdocs::offers::{count, Schematics};
    use kxproject::{Count, Counted, Project};
    let (mut w, _p) = sample("local-reads");
    let (_, objs) = principle_page(&mut w);
    w.select_ids(50, objs);
    w.view.set_sel_page(50);
    w.follow_after();
    assert!(exec_arg(&mut w, "pr.link", Some("bmk=-102M2")).ok);
    w.follow_after();
    let pages = w.doc.page_nums();
    let pdf = w.doc.xref_pdf_links(&pages);
    assert!(pdf.contains_key(&102));
    w.doc.nav_rows();
    w.doc.io_rows();
    let devices = w.doc.devices();
    let sheet = w.doc.sheet_id(50).unwrap();
    let before = w.doc.resource_counts();
    w.doc.edit(50, |s| s.apply(&Edit::AddText { sheet, at: [330.0, 800.0], text: "Notiz".into(), size: 9.0 }).map(|_| ())).unwrap();
    w.follow_after();
    assert_eq!(w.doc.resource_counts().tagging, before.tagging + 1);
    let nav = w.doc.nav_rows();
    let updated = w.doc.derived_reads().0.to_vec();
    assert_eq!(updated, [50]);
    let io = w.doc.io_rows();
    let links = w.doc.xref_pdf_links(&pages);
    assert_eq!(links, pdf);
    assert!(w.doc.derived_reads().1.iter().all(|n| *n == 50));
    assert!(std::sync::Arc::ptr_eq(&devices, &w.doc.devices()));
    assert_eq!(before.registers, w.doc.resource_counts().registers);
    let mut cold = Workspace::default();
    cold.doc.kloxy = Some(kxkxp::store::Project::new(w.doc.kloxy.as_ref().unwrap().folder.read_view()));
    let quantities = |w: &Workspace| count(&Schematics { devices: vec![(None, w.doc.devices())] }, &Project::new(), &Count { what: Counted::Devices, plant: None, article: String::new() }).unwrap();
    assert!(quantities(&w) > 0.);
    assert_eq!(quantities(&w), quantities(&cold));
    assert_eq!(serde_json::to_value(nav).unwrap(), serde_json::to_value(cold.doc.nav_rows()).unwrap());
    assert_eq!(serde_json::to_value(io).unwrap(), serde_json::to_value(cold.doc.io_rows()).unwrap());
    assert_eq!(links, cold.doc.xref_pdf_links(&pages));
}
