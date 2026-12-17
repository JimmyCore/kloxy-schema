//! Revisions: snapshots, change detection, change sheet.

use crate::common::*;
use kxewf::project::Project;
use kxewf::revision::*;
use kxewf::session::Session;

#[test]
fn snapshot_and_changes() {
    let (base, dir) = setup("rev").expect("Testprojekt oder Bibliothek fehlt");
    let snap = base.join("snap1");
    let n = write_snapshot(&dir, &snap).unwrap();
    assert!(n >= 12);
    let out = base.join("restored");
    assert_eq!(extract_snapshot(&snap, &out).unwrap(), n);
    // byte-exact
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "main.ewm" || name.ends_with(".ewd") {
            assert_eq!(std::fs::read(e.path()).unwrap(), std::fs::read(out.join(&name)).unwrap(), "{name}");
        }
    }
    let old = Project::open(&out).unwrap();
    let mut s = Session::open(&dir).unwrap();
    // unchanged schema: no changes
    assert!(s.diff_against(&old, &[]).unwrap().is_empty(), "{:?}", s.diff_against(&old, &[]).unwrap());

    // edit: new text, moved device, deleted wires, new page
    s.ensure_loaded(12).unwrap();
    s.add_text(12, [300.0, 300.0], "Neuer Hinweis", 12.0).unwrap();
    let doc = s.doc(12).unwrap();
    let (gs, ge) = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some("-K11"))).unwrap();
    let ids: Vec<usize> = (gs..=ge).collect();
    s.move_objects_slots(12, &ids, 40.0, 0.0);
    s.ensure_loaded(11).unwrap();
    let wires = s.wire_segments(11);
    let victim = s.doc(11).unwrap().objects.iter().position(|o| o.raw_kind() == "Line" && o.raw_nums("line").map(|v| v[..4] == wires[0][..]).unwrap_or(false)).unwrap();
    s.delete_objects_slots(11, &[victim]);
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    s.add_page(30, &form, "Zusatz").unwrap();
    let ch = s.diff_against(&old, &[]).unwrap();
    for c in &ch {
        println!("{} {:?} {} box {:?}/{:?}", c.page, c.kind, c.what, c.new_box, c.old_box);
    }
    assert!(ch.iter().any(|c| c.page == 12 && c.kind == ChangeKind::New && c.what.contains("Neuer Hinweis")));
    assert!(ch.iter().any(|c| c.page == 12 && c.kind == ChangeKind::Moved && c.what.contains("-K11")), "device moved");
    assert!(ch.iter().any(|c| c.page == 11 && c.kind == ChangeKind::Removed), "wire removed");
    assert!(ch.iter().any(|c| c.page == 30 && c.kind == ChangeKind::PageNew));
    assert_eq!(ch.iter().filter(|c| c.page == 12).count(), 2, "text + device; the wires that follow the device are folded into it");
    // untouched pages stay silent
    assert!(!ch.iter().any(|c| c.page == 13 || c.page == 10));

    // change sheet
    let revs = vec![
        SheetRevision {
            index: "B".into(),
            date: "2026-11-20".into(),
            author: "AW".into(),
            title: "Steuerung erweitert".into(),
            lines: ch.iter().map(|c| format!("Blatt {}: {}", c.page, c.what)).collect(),
        },
        SheetRevision { index: "A".into(), date: "2026-10-01".into(), author: "AW".into(), title: "Erste Freigabe".into(), lines: vec![] },
    ];
    let hidden = s.write_revision_sheet(3, "Änderungen", &revs, &form).unwrap();
    assert_eq!(hidden, 0);
    let again = s.write_revision_sheet(3, "Änderungen", &revs, &form).unwrap();
    assert_eq!(again, 0);
    let texts: Vec<String> = s.doc(3).unwrap().objects.iter().filter_map(|o| o.text()).collect();
    assert_eq!(texts.iter().filter(|t| t.as_str() == "Steuerung erweitert").count(), 1, "regenerated, not duplicated");
    s.save().unwrap();
    verify(&dir, 0);
    // the change sheet is left out when comparing
    assert!(!s.diff_against(&old, &[3]).unwrap().iter().any(|c| c.page == 3));
}

#[test]
fn restore_brings_back_the_old_state() {
    let (base, dir) = setup("rev_restore").expect("Testprojekt oder Bibliothek fehlt");
    let snap = base.join("snap1");
    write_snapshot(&dir, &snap).unwrap();
    let before: Vec<(String, Vec<u8>)> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            (n == "main.ewm" || n.ends_with(".ewd")).then(|| (n, std::fs::read(e.path()).unwrap()))
        })
        .collect();
    // change: text on a page, new page
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    s.add_text(12, [300.0, 300.0], "Spaeter dazu", 12.0).unwrap();
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    s.add_page(30, &form, "Zusatz").unwrap();
    s.save().unwrap();
    drop(s);
    assert!(std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("30")), "new page file exists");
    // restore
    let n = restore_snapshot(&snap, &dir).unwrap();
    assert_eq!(n, before.len());
    for (name, data) in &before {
        assert_eq!(&std::fs::read(dir.join(name)).unwrap(), data, "{name}");
    }
    let after = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        n == "main.ewm" || n.ends_with(".ewd")
    });
    assert_eq!(after.count(), before.len(), "page added later is gone");
    assert!(!dir.join(".restore~").exists(), "no leftovers");
    verify(&dir, 0);
    // a damaged snapshot changes nothing
    let bad = base.join("bad");
    write_snapshot(&dir, &bad).unwrap();
    std::fs::write(bad.join("main.ewm.z"), b"kaputt").unwrap();
    assert!(restore_snapshot(&bad, &dir).is_err());
    for (name, data) in &before {
        assert_eq!(&std::fs::read(dir.join(name)).unwrap(), data, "{name} untouched");
    }
}

fn group_of_tag(s: &Session, page: i64, tag: &str) -> Vec<usize> {
    let doc = s.doc(page).unwrap();
    let (a, b) = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some(tag))).unwrap();
    (a..=b).collect()
}

fn describe(ch: &[Change]) -> Vec<String> {
    let mut v: Vec<String> = ch.iter().map(|c| format!("{} {:?} {}", c.page, c.kind, c.what)).collect();
    v.sort();
    v
}

fn snapshot(base: &std::path::Path, dir: &std::path::Path, name: &str) -> Project {
    let snap = base.join(name);
    write_snapshot(dir, &snap).unwrap();
    let out = base.join(format!("{name}-open"));
    extract_snapshot(&snap, &out).unwrap();
    Project::open(&out).unwrap()
}

#[test]
fn no_false_changes() {
    let (base, dir) = setup("revfalse").expect("Testprojekt oder Bibliothek fehlt");
    let old = snapshot(&base, &dir, "s0");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    // 1. edit and undo: nothing
    let k11 = group_of_tag(&s, 12, "-K11");
    s.move_objects_slots(12, &k11, 40.0, 0.0);
    s.move_objects_slots(12, &k11, -40.0, 0.0);
    s.add_text(12, [300.0, 300.0], "weg damit", 12.0).unwrap();
    let n = s.doc(12).unwrap().objects.len() - 1;
    s.delete_objects_slots(12, &[n]);
    assert!(s.diff_against(&old, &[]).unwrap().is_empty(), "{:?}", describe(&s.diff_against(&old, &[]).unwrap()));
    // 2. forced save of a dirty page, reopen: nothing
    s.save().unwrap();
    let mut s2 = Session::open(&dir).unwrap();
    assert!(s2.diff_against(&old, &[]).unwrap().is_empty(), "{:?}", describe(&s2.diff_against(&old, &[]).unwrap()));
}

#[test]
fn delete_device_is_one_change() {
    let (base, dir) = setup("revdel").expect("Testprojekt oder Bibliothek fehlt");
    let old = snapshot(&base, &dir, "s0");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let g = group_of_tag(&s, 12, "-K14");
    s.delete_objects_slots(12, &g);
    let before_save = describe(&s.diff_against(&old, &[]).unwrap());
    println!("before save: {before_save:#?}");
    // exactly one change: the removed device, the wires that were joined are part of it
    assert_eq!(before_save.len(), 1, "{before_save:?}");
    assert!(before_save[0].contains("Removed") && before_save[0].contains("-K14") && before_save[0].starts_with("12 "), "{before_save:?}");
    // saving renumbers the Sym numbers of all later devices: still the same changes
    s.save().unwrap();
    let mut s2 = Session::open(&dir).unwrap();
    let after = describe(&s2.diff_against(&old, &[]).unwrap());
    println!("after save: {after:#?}");
    assert_eq!(before_save, after, "stable across save and reopen");
}

#[test]
fn new_device_and_tag_change() {
    use kxewf::library::{Library, SymbolFile};
    let (base, dir) = setup("revnew").expect("Testprojekt oder Bibliothek fehlt");
    let old = snapshot(&base, &dir, "s0");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(13).unwrap();
    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    let mut lamp: Option<SymbolFile> = None;
    'o: for sec in &lib.sectors {
        for g in &sec.groups {
            for it in &g.items {
                if let Ok(sf) = SymbolFile::load(&lib.path_of(&sec.code, &g.code, it)) {
                    if sf.kind().trim() == "MGer_H" {
                        lamp = Some(sf);
                        break 'o;
                    }
                }
            }
        }
    }
    s.place_symbol(13, &lamp.unwrap(), [1000.0, 300.0], None).unwrap();
    let k = group_of_tag(&s, 13, "-H1");
    let sk = k.iter().copied().find(|i| s.doc(13).unwrap().objects[*i].raw_kind() == "sKen").unwrap();
    s.set_object_text_slots(13, sk, "-H99");
    let before = describe(&s.diff_against(&old, &[]).unwrap());
    println!("{before:#?}");
    assert_eq!(before.iter().filter(|d| d.contains(" New ") && d.contains("neu")).count(), 1, "{before:?}");
    assert!(before.iter().any(|d| d.contains("Changed") && d.contains("-H1") && d.contains("-H99")), "{before:?}");
    assert!(!before.iter().any(|d| !d.starts_with("13 ")), "{before:?}");
    s.save().unwrap();
    let mut s2 = Session::open(&dir).unwrap();
    assert_eq!(before, describe(&s2.diff_against(&old, &[]).unwrap()), "stable across save and reopen");
}

#[test]
fn cloud_outline_and_sheet_object() {
    use kxewf::cloud::{cloud_pts, CLOUD_COLOR};
    let pts = cloud_pts([100.0, 100.0, 300.0, 200.0], 10.0);
    assert!(pts.len() > 40);
    assert_eq!(pts.first(), pts.last(), "closed");
    // the scallops stay near the rectangle: bulge at most half a bump outside
    for p in &pts {
        assert!(p[0] > 100.0 - 6.0 && p[0] < 300.0 + 6.0 && p[1] > 100.0 - 6.0 && p[1] < 200.0 + 6.0, "{p:?}");
    }
    // and it reaches outwards on every side
    assert!(pts.iter().any(|p| p[0] < 100.0) && pts.iter().any(|p| p[0] > 300.0) && pts.iter().any(|p| p[1] < 100.0) && pts.iter().any(|p| p[1] > 200.0));
    let (_b, dir) = setup("cloud").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let before = s.doc(12).unwrap().objects.len();
    let i = s.add_revision_cloud(12, [300.0, 300.0, 420.0, 380.0]).unwrap();
    assert_eq!(s.doc(12).unwrap().obj(i).unwrap().raw_kind(), "Poly");
    s.save().unwrap();
    verify(&dir, 0);
    // survives saving; EWF's own object type; found and removed again
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    assert_eq!(s.doc(12).unwrap().objects.len(), before + 1);
    let n = s.remove_revision_clouds(12);
    assert_eq!(n, 1, "{CLOUD_COLOR}");
    assert_eq!(s.doc(12).unwrap().objects.len(), before);
    assert_eq!(s.remove_revision_clouds(12), 0);
}

#[test]
fn clouds_are_no_changes() {
    let (base, dir) = setup("cloudchange").expect("Testprojekt oder Bibliothek fehlt");
    let old = snapshot(&base, &dir, "s1");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    s.add_revision_cloud(12, [300.0, 300.0, 420.0, 380.0]).unwrap();
    assert!(s.diff_against(&old, &[]).unwrap().is_empty(), "{:?}", describe(&s.diff_against(&old, &[]).unwrap()));
    // a real change next to it is still found
    s.add_text(12, [500.0, 300.0], "Neu", 12.0).unwrap();
    let ch = s.diff_against(&old, &[]).unwrap();
    assert_eq!(ch.len(), 1, "{:?}", describe(&ch));
}

#[test]
fn german_quotes_survive_in_pdf() {
    use kxewf::draw::{Color, Item, Prim};
    use kxewf::pdf::{to_pdf, PdfPage};
    let it = Item {
        obj: None,
        prim: Prim::Text {
            origin: [10.0, 10.0],
            w: 100.0,
            h: 12.0,
            text: "„Hinweis“ ‚a‘ †".into(),
            size: 10.0,
            just: 0,
            bold: false,
            italic: false,
            line: 1.0,
            rotate: 0.0,
            color: Color::BLACK,
            font: "Helvetica".into(),
            kern: 0.0,
        },
    };
    let bytes = to_pdf(&[PdfPage { width: 100.0, height: 100.0, items: vec![it] }]);
    assert!(!bytes.is_empty());
    // the mapping itself
    assert_eq!(kxewf::pdf::win_ansi_for_test("„“"), vec![0x84, 0x93]);
}
