//! Tests of the device tree, the object list and the navigator rows. They only read, on a copy of the sample project.

use kxcore::{exec_arg, Workspace};

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("devtree-{tag}"))
}

#[test]
fn device_tree_is_grouped_by_kind_then_tag_and_sorted_naturally() {
    let proj = work_copy("tree");
    let w = Workspace::open_ewf(proj.path());
    let t = w.doc.device_tree();
    assert!(t.is_project && t.total > 0);
    let titles: Vec<&str> = t.groups.iter().map(|g| g.title).collect();
    assert!(titles.contains(&"Geräte"), "{titles:?}");
    // the cables of the register are a group of their own, and no cable is under the devices
    let cables: Vec<&str> = t.groups.iter().filter(|g| g.title == "Kabel").flat_map(|g| &g.tags).map(|t| t.label.as_str()).collect();
    assert_eq!(cables.len(), w.doc.session.as_ref().unwrap().devices().cables().iter().filter(|c| !c.placements.is_empty()).count(), "{cables:?}");
    assert!(cables.contains(&"-104W2"), "{cables:?}");
    assert!(t.groups.iter().filter(|g| g.title != "Kabel").flat_map(|g| &g.tags).all(|t| !cables.contains(&t.label.as_str())));
    assert!(t.groups.iter().all(|g| !g.tags.is_empty()), "empty kinds are left out");
    assert_eq!(t.total, t.groups.iter().map(|g| g.tags.len()).sum::<usize>());
    for g in &t.groups {
        assert!(g.tags.iter().all(|tag| !tag.rows.is_empty()));
        // within a tag the symbols are ordered by sheet
        for tag in &g.tags {
            let pages: Vec<Option<i64>> = tag.rows.iter().map(|r| r.page).collect();
            let mut sorted = pages.clone();
            sorted.sort();
            assert_eq!(pages, sorted);
        }
    }
    // "Q2" before "Q10": natural order within a kind
    let geraete = t.groups.iter().find(|g| g.title == "Geräte").unwrap();
    let key = |l: &str| -> (String, u64) {
        let l = l.trim_start_matches('-');
        let letters: String = l.chars().take_while(|c| !c.is_ascii_digit()).collect();
        let digits: String = l[letters.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
        (letters.to_lowercase(), digits.parse().unwrap_or(0))
    };
    let keys: Vec<(String, u64)> = geraete.tags.iter().map(|t| key(&t.label)).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "{:?}", geraete.tags.iter().map(|t| &t.label).collect::<Vec<_>>());
}

#[test]
fn a_symbol_of_the_tree_is_found_on_its_sheet_and_nowhere_else() {
    let proj = work_copy("locate");
    let w = Workspace::open_ewf(proj.path());
    let t = w.doc.device_tree();
    let mut checked = 0;
    for r in t.groups.iter().flat_map(|g| &g.tags).flat_map(|t| &t.rows).filter(|r| r.page.is_some()).take(40) {
        let page = r.page.unwrap();
        let ids = w.doc.locate_symbol(page, r.sym);
        if ids.is_empty() {
            continue; // symbols without a device on the sheet (e.g. references) have no group
        }
        checked += 1;
        let doc = w.doc.session.as_ref().unwrap().doc(page).unwrap();
        let m = w.doc.session.as_ref().unwrap().model(page).unwrap();
        let pos: Vec<usize> = ids.iter().map(|i| m.pos_of(*i).unwrap()).collect();
        assert!(pos.windows(2).all(|p| p[1] == p[0] + 1), "eine Gruppe liegt am Stück");
        assert!(ids.iter().filter_map(|i| doc.obj(*i)).any(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(r.sym)));
        // this symbol does not exist on another sheet
        let other = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
        assert!(w.doc.locate_symbol(other, r.sym).is_empty());
    }
    assert!(checked >= 5, "nur {checked} Symbole gefunden");
    assert!(w.doc.locate_symbol(999, kxewf::devices::placement_id(1)).is_empty());
    assert!(w.doc.locate_symbol(102, kxewf::devices::placement_id(-5)).is_empty());
}

#[test]
fn page_objects_list_devices_wires_and_texts_with_clickable_ids() {
    let proj = work_copy("objects");
    let mut w = Workspace::open_ewf(proj.path());
    let o = w.doc.page_objects(102);
    assert_eq!(o.page, 102);
    let kinds: Vec<&str> = o.groups.iter().map(|g| g.kind).collect();
    assert!(kinds.contains(&"device") && kinds.contains(&"wire"), "{kinds:?}");
    let dev = o.groups.iter().find(|g| g.kind == "device").unwrap();
    assert!(dev.total >= dev.rows.len() && !dev.rows.is_empty());
    // every row names its objects; a click on it selects them
    let m = w.doc.session.as_ref().unwrap().model(102).unwrap();
    for g in &o.groups {
        for r in &g.rows {
            assert!(!r.ids.is_empty() && r.ids.iter().all(|i| m.has(*i)));
            assert!(r.at[0].is_finite() && r.at[1].is_finite());
        }
        // top to bottom (y grows upwards): rounded y values fall
        let ys: Vec<f64> = g.rows.iter().map(|r| r.at[1].round()).collect();
        assert!(ys.windows(2).all(|p| p[0] >= p[1]), "{}", g.title);
    }
    let first = &dev.rows[0];
    let ids = first.ids.iter().map(|i| kxewf::model::handle(*i).to_string()).collect::<Vec<_>>().join(",");
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=102;ids={ids}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.view.sel_page(), 102);
    assert!(first.ids.iter().all(|i| w.sel_ids().contains(i)));
    // no object appears in two rows
    let mut all: Vec<kxmodel::ElementId> = o.groups.iter().flat_map(|g| g.rows.iter().flat_map(|r| r.ids.clone())).collect();
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), n, "doppelte Objekte in der Liste");
}

#[test]
fn page_objects_skip_the_form_and_handle_empty_and_unknown_pages() {
    let proj = work_copy("objects2");
    let w = Workspace::open_ewf(proj.path());
    // form parts (frame, title block) are locked and missing
    let doc = w.doc.session.as_ref().unwrap().doc(102).unwrap();
    let locked: Vec<kxmodel::ElementId> = doc.objects.iter().zip(doc.ids()).filter(|(o, _)| o.is_locked()).map(|(_, i)| kxmodel::ElementId::from_u32(i)).collect();
    assert!(!locked.is_empty());
    let o = w.doc.page_objects(102);
    assert!(o.groups.iter().flat_map(|g| g.rows.iter().flat_map(|r| &r.ids)).all(|i| !locked.contains(i)));
    // a sheet that does not exist: empty
    assert!(w.doc.page_objects(999).groups.is_empty());
    // principle and list sheets can be read the same way
    for n in [24, 2, 20] {
        let o = w.doc.page_objects(n);
        assert_eq!(o.page, n);
        assert!(o.groups.iter().all(|g| g.total >= g.rows.len() && g.rows.len() <= 300));
    }
    // without a schema: nothing
    let empty = Workspace::default();
    assert!(empty.doc.page_objects(1).groups.is_empty());
    assert!(!empty.doc.device_tree().is_project);
}

#[test]
fn nav_rows_give_the_aks_view_and_one_device_per_row() {
    let proj = work_copy("nav");
    let mut w = Workspace::open_ewf(proj.path());
    let rows = w.doc.nav_rows();
    // the rows come from the plant model; if the sample has none, the list stays empty, without an error
    let pages: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
    for r in &rows {
        assert!(matches!(r.state, "offen" | "platziert" | "abweichend"));
        for p in r.principle_pages.iter().chain(&r.electrical_pages) {
            assert!(pages.contains(p), "sheet {p} does not exist");
        }
        assert!(!r.key.is_empty());
    }
    assert_eq!(rows.len(), w.doc.nav_rows().len(), "zweiter Aufruf liefert dasselbe (Zwischenspeicher)");
}

#[test]
fn navigator_lists_model_aggregates_without_devices_as_open() {
    let proj = work_copy("navagg");
    let mut w = Workspace::open_ewf(proj.path());
    let agg: kxsdk::plant::aggregates::Aggregate = serde_json::from_value(serde_json::json!({"id": 1, "anl": "H12", "code": "PU", "num": "001", "name": "Heizkreispumpe"})).expect("aggregate");
    let mut kp = kxsdk::project::sidecar::KProject::default();
    kp.plant.aggregates.push(agg);
    w.doc.kp = Some(kp);
    let rows = w.doc.nav_rows();
    let r = rows.iter().find(|r| r.title.contains("Heizkreispumpe")).expect("the aggregate is in the list");
    assert_eq!(r.state, "offen", "without a device in the current path it is open");
    assert!(r.suggest.contains("PU"), "tag suggestion: {}", r.suggest);
}

/// What the left column and the findings show of the sample, as text, once per store.
fn columns_of(on: bool) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    crate::projekt::twin::switch(on);
    let proj = work_copy(&format!("both-{on}"));
    let mut w = Workspace::open(proj.path());
    assert_eq!(w.doc.kloxy.is_some(), on, "{:?}", w.doc.error);
    let nav = w.doc.nav_rows().iter().map(|r| format!("{} {} {:?} {:?} {}", r.key, r.state, r.principle_pages, r.electrical_pages, r.channels)).collect();
    let tree = w.doc.device_tree();
    assert!(tree.is_project && tree.total > 0);
    let tree = tree.groups.iter().flat_map(|g| g.tags.iter().map(move |t| format!("{} {} {} {}", g.title, t.label, t.place, t.rows.len()))).collect();
    let objects = [101, 102, 103]
        .into_iter()
        .flat_map(|n| w.doc.page_objects(n).groups.into_iter().filter(|g| g.kind != "wire" && g.kind != "shape").map(move |g| format!("{n} {} {}", g.kind, g.total)))
        .collect();
    let mut problems: Vec<String> = w.doc.problems().iter().map(|p| format!("{} {} {} {}", p.source, p.severity, p.page, p.text)).collect();
    problems.sort();
    (nav, tree, objects, problems)
}

#[test]
fn the_navigator_the_device_tree_the_objects_and_the_findings_are_the_same_on_both_stores() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (ewf, kloxy) = (columns_of(false), columns_of(true));
    assert!(!ewf.0.is_empty() && !ewf.1.is_empty() && !ewf.2.is_empty() && !ewf.3.is_empty(), "the sample fills every list: {} {} {} {}", ewf.0.len(), ewf.1.len(), ewf.2.len(), ewf.3.len());
    assert_eq!(ewf.0, kloxy.0, "the navigator");
    assert_eq!(ewf.1, kloxy.1, "the device tree");
    assert_eq!(ewf.2, kloxy.2, "the objects of a sheet");
    assert_eq!(ewf.3, kloxy.3, "the findings");
}
