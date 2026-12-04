//! Tests von Gerätebaum und Objektliste. Arbeiten nur lesend mit einer Kopie des Beispielprojekts Schema_A3
//! (Prinzip 24, Elektro 10–13, 15, Listen 2, 18, 20–23).

use mscore::{exec_arg, Workspace};
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// Arbeitskopie von Schema_A3.ewf in einem frischen Ordner.
fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dir = std::env::temp_dir().join(format!("mscore-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

#[test]
fn device_tree_is_grouped_by_kind_then_tag_and_sorted_naturally() {
    let w = Workspace::open(&work_copy("tree"));
    let t = w.device_tree();
    assert!(t.is_project && t.total > 0);
    let titles: Vec<&str> = t.groups.iter().map(|g| g.title).collect();
    assert!(titles.contains(&"Geräte"), "{titles:?}");
    assert!(t.groups.iter().all(|g| !g.tags.is_empty()), "leere Arten fehlen");
    assert_eq!(t.total, t.groups.iter().map(|g| g.tags.len()).sum::<usize>());
    for g in &t.groups {
        assert!(g.tags.iter().all(|tag| !tag.rows.is_empty()));
        // in einem Kennzeichen sind die Symbole nach Blatt geordnet
        for tag in &g.tags {
            let pages: Vec<Option<i64>> = tag.rows.iter().map(|r| r.page).collect();
            let mut sorted = pages.clone();
            sorted.sort();
            assert_eq!(pages, sorted);
        }
    }
    // „Q2“ vor „Q10“: natürliche Reihenfolge innerhalb einer Art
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
    let w = Workspace::open(&work_copy("locate"));
    let t = w.device_tree();
    let mut checked = 0;
    for r in t.groups.iter().flat_map(|g| &g.tags).flat_map(|t| &t.rows).filter(|r| r.page.is_some()).take(40) {
        let page = r.page.unwrap();
        let ids = w.locate_symbol(page, r.sym);
        if ids.is_empty() {
            continue; // Symbole ohne Gerät auf dem Blatt (z. B. Verweise) haben keine Gruppe
        }
        checked += 1;
        let doc = w.session.as_ref().unwrap().doc(page).unwrap();
        assert!(ids.windows(2).all(|p| p[1] == p[0] + 1), "eine Gruppe liegt am Stück");
        assert!(ids.iter().any(|i| doc.objects[*i].raw_kind() == "Symb" && doc.objects[*i].raw_int("sym") == Some(r.sym)));
        // auf einem anderen Blatt gibt es dieses Symbol nicht
        let other = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
        assert!(w.locate_symbol(other, r.sym).is_empty());
    }
    assert!(checked >= 5, "nur {checked} Symbole gefunden");
    assert!(w.locate_symbol(999, 1).is_empty());
    assert!(w.locate_symbol(12, -5).is_empty());
}

#[test]
fn page_objects_list_devices_wires_and_texts_with_clickable_ids() {
    let mut w = Workspace::open(&work_copy("objects"));
    let o = w.page_objects(12);
    assert_eq!(o.page, 12);
    let kinds: Vec<&str> = o.groups.iter().map(|g| g.kind).collect();
    assert!(kinds.contains(&"device") && kinds.contains(&"wire"), "{kinds:?}");
    let dev = o.groups.iter().find(|g| g.kind == "device").unwrap();
    assert!(dev.total >= dev.rows.len() && !dev.rows.is_empty());
    // jede Zeile nennt ihre Objekte; ein Klick darauf wählt sie
    let doc_len = w.session.as_ref().unwrap().doc(12).unwrap().objects.len();
    for g in &o.groups {
        for r in &g.rows {
            assert!(!r.ids.is_empty() && r.ids.iter().all(|i| *i < doc_len));
            assert!(r.at[0].is_finite() && r.at[1].is_finite());
        }
        // von oben nach unten (y wächst nach oben): runde y fallen
        let ys: Vec<f64> = g.rows.iter().map(|r| r.at[1].round()).collect();
        assert!(ys.windows(2).all(|p| p[0] >= p[1]), "{}", g.title);
    }
    let first = &dev.rows[0];
    let ids = first.ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=12;ids={ids}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.sel_page, 12);
    assert!(first.ids.iter().all(|i| w.selection.contains(i)));
    // kein Objekt kommt in zwei Zeilen vor
    let mut all: Vec<usize> = o.groups.iter().flat_map(|g| g.rows.iter().flat_map(|r| r.ids.clone())).collect();
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), n, "doppelte Objekte in der Liste");
}

#[test]
fn page_objects_skip_the_form_and_handle_empty_and_unknown_pages() {
    let w = Workspace::open(&work_copy("objects2"));
    // Formularteile (Rahmen, Schriftfeld) sind gesperrt und fehlen
    let doc = w.session.as_ref().unwrap().doc(12).unwrap();
    let locked: Vec<usize> = doc.objects.iter().enumerate().filter(|(_, o)| o.is_locked()).map(|(i, _)| i).collect();
    assert!(!locked.is_empty());
    let o = w.page_objects(12);
    assert!(o.groups.iter().flat_map(|g| g.rows.iter().flat_map(|r| &r.ids)).all(|i| !locked.contains(i)));
    // Blatt, das es nicht gibt: leer
    assert!(w.page_objects(999).groups.is_empty());
    // Prinzip- und Listenblatt lassen sich ebenso lesen
    for n in [24, 2, 20] {
        let o = w.page_objects(n);
        assert_eq!(o.page, n);
        assert!(o.groups.iter().all(|g| g.total >= g.rows.len() && g.rows.len() <= 300));
    }
    // ohne Schema: nichts
    let empty = Workspace::default();
    assert!(empty.page_objects(1).groups.is_empty());
    assert!(!empty.device_tree().is_project);
}

#[test]
fn nav_rows_give_the_aks_view_and_one_device_per_row() {
    let mut w = Workspace::open(&work_copy("nav"));
    let rows = w.nav_rows();
    // die Zeilen kommen aus dem Anlagenmodell; hat das Beispiel keines, bleibt die Liste leer, ohne Fehler
    for r in &rows {
        assert!(matches!(r.state, "offen" | "platziert" | "abweichend"));
        assert!(!r.key.is_empty());
    }
    assert_eq!(rows.len(), w.nav_rows().len(), "zweiter Aufruf liefert dasselbe (Zwischenspeicher)");
}
