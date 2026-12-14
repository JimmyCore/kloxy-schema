//! The inspector in the core: sections for the selection and the change commands with one undo step each.
//! Works only on copies (Schema_A3 sheets 10–13, 15, and the Mehrzweckhalle Nord).

use kxcatalog::Author;
use kxcatalog::Catalog;
use kxcore::inspector::inspect_full;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxewf::draw::Prim;
use std::path::PathBuf;

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("inspector-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("inspector-{tag}"))
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

/// A point on a selectable device (closed path with an object) of sheet `page`.
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    let items = w.doc.page_items(page);
    let ok = w.doc.selectable(page);
    for it in items.iter() {
        if let (Some(o), Prim::Path { pts, closed: true, .. }) = (it.obj, &it.prim) {
            if ok(o) && pts.len() >= 4 {
                return pts[0];
            }
        }
    }
    panic!("kein Gerät auf Blatt {page}");
}

fn select_device(w: &mut Workspace, page: i64) {
    let p = device_point(w, page);
    w.input(ev("down", page, p[0], p[1]));
    w.input(ev("up", page, p[0], p[1]));
    assert!(!w.view.selection().is_empty());
}

fn undo_all(w: &mut Workspace) {
    while exec(w, "edit.undo").ok {}
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-t8-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open_ewf(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

#[test]
fn a_device_shows_fields_pins_position_and_palette() {
    let proj = work_copy_a3("insp-dev");
    let mut w = Workspace::open_ewf(proj.path());
    select_device(&mut w, 12);
    let i = inspect_full(&mut w);
    assert_eq!(i.count, w.view.selection().len());
    let d = i.detail.expect("Abschnitte");
    assert_eq!(d.kind, "device");
    assert_eq!(d.units, 1);
    assert!(d.bbox.is_some());
    let dev = d.device.expect("Gerät");
    assert_eq!(d.title, if dev.tag.trim().is_empty() { "(ohne Kennzeichen)".to_string() } else { dev.tag.clone() });
    assert!(dev.project);
    assert!(dev.fields.iter().any(|f| f.label == "Kennzeichen"), "Kennzeichen-Feld");
    assert!(!dev.sub.is_empty());
    assert_eq!(d.palette.dashes.len(), 4);
    assert!(d.palette.colors.iter().any(|c| c.1 == "Rot"));
    // no selection, no sections, and the old view stays as it was
    w.view.clear_selection();
    assert!(inspect_full(&mut w).detail.is_none());
    select_device(&mut w, 12);
    let old = kxcore::inspect(&w);
    assert!(old.detail.is_none() && old.device.is_some());
}

#[test]
fn field_text_changes_are_one_undo_step_and_refuse_foreign_objects() {
    let proj = work_copy_a3("insp-text");
    let mut w = Workspace::open_ewf(proj.path());
    select_device(&mut w, 12);
    let before = bytes(&mut w, 12);
    let dev = inspect_full(&mut w).detail.unwrap().device.unwrap();
    let ken = dev.fields.iter().find(|f| f.label == "Kennzeichen").unwrap().clone();
    // change the tag through the field: the prefix is added as with dev.tag
    let r = exec_arg(&mut w, "obj.text", Some(&format!("{}\nK88", ken.obj)));
    assert!(r.ok, "{}", r.message);
    let now = inspect_full(&mut w).detail.unwrap().device.unwrap();
    assert!(now.tag.contains("K88"), "{}", now.tag);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 12), before);
    select_device(&mut w, 12);

    // unchanged, empty, foreign object
    let old = ken.text.replace('\n', " ");
    let same = exec_arg(&mut w, "obj.text", Some(&format!("{}\n{}", ken.obj, old)));
    assert!(same.ok, "{}", same.message);
    assert!(!exec_arg(&mut w, "obj.text", Some(&format!("{}\n  ", ken.obj))).ok, "Kennzeichen leer");
    assert!(!exec_arg(&mut w, "obj.text", Some("abc\nx")).ok, "keine Objektnummer");
    assert!(!exec_arg(&mut w, "obj.text", Some("99999\nx")).ok, "Objekt nicht gewählt");
    assert_eq!(bytes(&mut w, 12), before);
    assert!(!w.info().can_undo, "keiner der Fehlversuche hat einen Schritt angelegt");

    // a connection name
    if let Some(pin) = dev.pins.first() {
        let r = exec_arg(&mut w, "obj.text", Some(&format!("{}\n77", pin.obj)));
        assert!(r.ok, "{}", r.message);
        let d2 = inspect_full(&mut w).detail.unwrap().device.unwrap();
        assert_eq!(d2.pins[0].text, "77");
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(bytes(&mut w, 12), before);
    }
}

#[test]
fn position_sets_the_lower_left_corner_and_undo_restores_the_page() {
    let proj = work_copy_a3("insp-pos");
    let mut w = Workspace::open_ewf(proj.path());
    select_device(&mut w, 12);
    let before = bytes(&mut w, 12);
    let b0 = inspect_full(&mut w).detail.unwrap().bbox.unwrap();
    // 20 pt to the right its connections land on the wires of the next fuse: two nets would join, refused
    let r = exec_arg(&mut w, "obj.pos", Some(&format!("x={}", b0[0] + 20.0)));
    assert!(!r.ok && r.message.contains("Netz"), "{}", r.message);
    assert_eq!(bytes(&mut w, 12), before);
    let r = exec_arg(&mut w, "obj.pos", Some(&format!("x={}", b0[0] + 10.0)));
    assert!(r.ok, "{}", r.message);
    let b1 = inspect_full(&mut w).detail.unwrap().bbox.unwrap();
    assert!((b1[0] - (b0[0] + 10.0)).abs() < 0.01, "{b0:?} -> {b1:?}");
    assert!((b1[1] - b0[1]).abs() < 0.01, "y bleibt");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 12), before);
    // same place: no step; without a value and too far away: error
    select_device(&mut w, 12);
    assert!(exec_arg(&mut w, "obj.pos", Some(&format!("x={};y={}", b0[0], b0[1]))).ok);
    assert!(!exec(&mut w, "edit.undo").ok, "keine Bewegung, kein Schritt");
    assert!(!exec_arg(&mut w, "obj.pos", Some("")).ok);
    assert!(!exec_arg(&mut w, "obj.pos", Some("x=1000000")).ok);
    w.view.clear_selection();
    assert!(!exec_arg(&mut w, "obj.pos", Some("x=5")).ok, "nichts gewählt");
}

#[test]
fn free_text_has_size_alignment_and_frame_sections() {
    let proj = work_copy("insp-free");
    let mut w = Workspace::open_ewf(proj.path());
    let i = w.doc.session.as_mut().unwrap().add_text(102, [200.0, 300.0], "Hallo Welt", 12.0).expect("Text");
    w.doc.touch(102);
    w.select_ids(102, vec![i]);
    let d = inspect_full(&mut w).detail.unwrap();
    assert_eq!(d.kind, "text");
    let t = d.text.expect("Textabschnitt");
    assert_eq!((t.text.as_str(), t.size, t.just), ("Hallo Welt", 12.0, 0));
    assert!(d.rect.is_some(), "Texte haben einen Rahmen");
    let before = bytes(&mut w, 102);

    assert!(exec_arg(&mut w, "obj.style", Some("attr=tsize;wert=18")).ok);
    assert!(exec_arg(&mut w, "obj.style", Some("attr=tjust;wert=1")).ok);
    let t = inspect_full(&mut w).detail.unwrap().text.unwrap();
    assert_eq!((t.size, t.just), (18.0, 1));
    // the same size again: unchanged, no step
    assert!(exec_arg(&mut w, "obj.style", Some("attr=tsize;wert=18")).message.contains("unverändert"));
    // change text, change frame
    assert!(exec_arg(&mut w, "obj.text", Some(&format!("{i}\nNeuer Text\nzweite Zeile"))).ok);
    assert_eq!(inspect_full(&mut w).detail.unwrap().text.unwrap().text, "Neuer Text\nzweite Zeile");
    let (_, r) = inspect_full(&mut w).detail.unwrap().rect.unwrap();
    assert!(exec_arg(&mut w, "obj.size", Some(&format!("obj={i};b={};h=40", r[2] + 30.0))).ok);
    let (_, r2) = inspect_full(&mut w).detail.unwrap().rect.unwrap();
    assert_eq!((r2[2], r2[3]), (r[2] + 30.0, 40.0));
    // exactly five steps: size, alignment, text, frame (the text is unchanged when repeated)
    let mut n = 0;
    while exec(&mut w, "edit.undo").ok {
        n += 1;
    }
    assert_eq!(n, 4);
    assert_eq!(bytes(&mut w, 102), before);

    // invalid values
    for bad in ["attr=tsize;wert=3", "attr=tsize;wert=100", "attr=tsize;wert=abc", "attr=tjust;wert=5", "attr=quatsch;wert=1", "attr=tsize"] {
        assert!(!exec_arg(&mut w, "obj.style", Some(bad)).ok, "{bad}");
    }
    assert!(!exec_arg(&mut w, "obj.size", Some(&format!("obj={i};b=0"))).ok);
    assert!(!exec_arg(&mut w, "obj.size", Some(&format!("obj={i};b=99999"))).ok);
    assert!(!exec_arg(&mut w, "obj.size", Some("obj=3;b=10")).ok, "Objekt nicht gewählt");
    assert!(!exec(&mut w, "edit.undo").ok, "die Fehlversuche haben nichts geändert");
    // empty text is refused
    assert!(!exec_arg(&mut w, "obj.text", Some(&format!("{i}\n   "))).ok);
}

#[test]
fn locked_text_cannot_be_changed_from_the_inspector() {
    let proj = work_copy_a3("insp-lock");
    let mut w = Workspace::open_ewf(proj.path());
    let i = w.doc.session.as_mut().unwrap().add_text(12, [200.0, 300.0], "Fest", 12.0).unwrap();
    w.doc.touch(12);
    w.select_ids(12, vec![i]);
    assert!(exec(&mut w, "mod.lock").ok);
    // locked: selecting through the list does not work, nor does a direct change
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=12;ids={i}")));
    assert!(!r.ok && r.message.contains("gesperrt"), "{}", r.message);
    w.select_ids(12, vec![i]);
    assert!(!exec_arg(&mut w, "obj.text", Some(&format!("{i}\nNeu"))).ok);
    assert!(!exec_arg(&mut w, "obj.style", Some("attr=tsize;wert=20")).ok);
    assert!(!exec_arg(&mut w, "obj.size", Some(&format!("obj={i};b=50"))).ok);
}

#[test]
fn wires_show_geometry_and_take_line_style_for_the_whole_selection() {
    let proj = work_copy("insp-wire");
    let mut w = Workspace::open_ewf(proj.path());
    let line = {
        let doc = w.doc.session.as_ref().unwrap().doc(102).unwrap();
        doc.objects.iter().position(|o| o.raw_kind() == "Line").expect("eine Leitung auf Blatt 12")
    };
    let run = w.doc.session.as_ref().unwrap().wire_chain_slots(102, line);
    w.select(102, run.clone());
    let d = inspect_full(&mut w).detail.unwrap();
    assert_eq!(d.kind, "wire");
    assert_eq!(d.wire.as_ref().unwrap().runs, 1);
    let st = d.stroke.expect("Darstellung");
    assert!(!st.fill, "Leitungen haben keine Füllung");
    let before = bytes(&mut w, 102);
    assert!(exec_arg(&mut w, "obj.style", Some("attr=lsize;wert=2")).ok);
    assert!(exec_arg(&mut w, "obj.style", Some("attr=lcolor;wert=&00C00000")).ok);
    assert!(exec_arg(&mut w, "obj.style", Some("attr=lkind;wert=13_3")).ok);
    let st = inspect_full(&mut w).detail.unwrap().stroke.unwrap();
    assert_eq!((st.lsize, st.lcolor.as_deref(), st.lkind.as_deref()), (Some(2.0), Some("&00C00000"), Some("13_3")));
    // thinner than 1 pt or short-dashed it would be a drawing line, out of the net
    let r = exec_arg(&mut w, "obj.style", Some("attr=lsize;wert=0,5"));
    assert!(!r.ok && r.message.contains("Leitung"), "{}", r.message);
    assert!(!exec_arg(&mut w, "obj.style", Some("attr=lkind;wert=5_3")).ok);
    // wires have no fill
    assert!(!exec_arg(&mut w, "obj.style", Some("attr=fkind;wert=8")).ok);
    assert!(!exec_arg(&mut w, "obj.style", Some("attr=lcolor;wert=pink")).ok);
    assert!(!exec_arg(&mut w, "obj.style", Some("attr=lsize;wert=0.1")).ok);
    undo_all(&mut w);
    assert_eq!(bytes(&mut w, 102), before);
    // a single piece shows the geometry
    w.select(102, vec![line]);
    let d = inspect_full(&mut w).detail.unwrap();
    let l = d.line.expect("Stück");
    assert!(l.length >= 0.0 && d.sub.contains("pt"));
}

#[test]
fn sel_set_selects_whole_devices_by_symbol_and_by_ids() {
    let proj = work_copy_a3("insp-sel");
    let mut w = Workspace::open_ewf(proj.path());
    let tree = w.doc.device_tree();
    let row = tree.groups.iter().flat_map(|g| &g.tags).flat_map(|t| &t.rows).find(|r| r.page == Some(12)).expect("ein Symbol auf Blatt 12").clone();
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=12;sym={}", row.sym)));
    assert!(r.ok, "{}", r.message);
    let ids = w.doc.locate_symbol(12, row.sym);
    assert!(!ids.is_empty());
    let got = w.sel_ids();
    assert!(ids.iter().all(|i| got.contains(i)));
    assert_eq!(w.view.sel_page(), 12);
    assert_eq!(inspect_full(&mut w).detail.unwrap().kind, "device");
    // an object number selects the whole device
    w.view.clear_selection();
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=12;ids={}", ids[0])));
    assert!(r.ok);
    assert!(ids.iter().all(|i| w.sel_ids().contains(i)));
    // errors: no sheet, unknown sheet, nothing valid
    assert!(!exec_arg(&mut w, "sel.set", Some("ids=1")).ok);
    assert!(!exec_arg(&mut w, "sel.set", Some("blatt=999;ids=1")).ok);
    assert!(!exec_arg(&mut w, "sel.set", Some("blatt=12;ids=99999")).ok);
    assert!(!exec_arg(&mut w, "sel.set", Some("blatt=12;sym=999999")).ok);
    assert!(!exec(&mut w, "edit.undo").ok, "Auswählen ist kein Schritt");
}

#[test]
fn changes_with_a_stale_selection_signature_are_refused() {
    let proj = work_copy_a3("insp-stale");
    let mut w = Workspace::open_ewf(proj.path());
    select_device(&mut w, 12);
    let before = bytes(&mut w, 12);
    let d = inspect_full(&mut w).detail.unwrap();
    assert_eq!(d.page, 12);
    assert_eq!(d.sel, w.sel_ids());
    let ids = d.sel.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let b0 = d.bbox.unwrap();
    // matching signature: takes effect
    let r = exec_arg(&mut w, "obj.pos", Some(&format!("obj={ids};seite=12;x={}", b0[0] + 10.0)));
    assert!(r.ok, "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 12), before);
    // other selection: refused, nothing changed, no step
    let r = exec_arg(&mut w, "obj.pos", Some(&format!("obj=99999;seite=12;x={}", b0[0] + 10.0)));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    let r = exec_arg(&mut w, "obj.pos", Some(&format!("obj={ids};seite=13;x={}", b0[0] + 10.0)));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    let r = exec_arg(&mut w, "obj.style", Some("obj=99999;seite=12;attr=lsize;wert=2"));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    assert!(!exec_arg(&mut w, "obj.pos", Some(&format!("obj={ids},99999;seite=12;x=5"))).ok, "zusätzliches Objekt");
    assert!(!exec_arg(&mut w, "obj.pos", Some("obj=abc;seite=12;x=5")).ok, "unlesbare Signatur");
    // text and frame: the sheet is checked
    let i = w.doc.session.as_mut().unwrap().add_text(12, [200.0, 300.0], "Hallo", 12.0).unwrap();
    w.doc.touch(12);
    w.select_ids(12, vec![i]);
    let r = exec_arg(&mut w, "obj.text", Some(&format!("{i};seite=13\nNeu")));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    let r = exec_arg(&mut w, "obj.size", Some(&format!("obj={i};seite=13;b=50")));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    assert!(exec_arg(&mut w, "obj.text", Some(&format!("{i};seite=12\nNeu"))).ok);
    assert!(exec_arg(&mut w, "obj.style", Some(&format!("obj={i};seite=12;attr=tsize;wert=20"))).ok);
}

#[test]
fn dev_type_with_a_stale_selection_signature_is_refused() {
    let (mut w, _p) = open("devtype");
    let cat = temp("devtype-cat").join("Katalog");
    Catalog::init_with_seed(&cat, &Author("Test".into())).unwrap();
    // contactor -102Q4 selected; the signature names ids as the UI gets them
    let id = |w: &Workspace, tag: &str| w.doc.session.as_ref().unwrap().model(102).unwrap().devices.iter().find(|d| d.tag().trim_start_matches('-') == tag).expect(tag).symbol;
    let (a, b, c) = (id(&w, "102Q2"), id(&w, "102Q4"), id(&w, "102Q6"));
    w.select_ids(102, [b]);
    let sym = w.device_detail().expect("Gerät gewählt").sym.as_i64();
    let typ = move |w: &Workspace| w.doc.session.as_ref().unwrap().project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("typ")).unwrap_or_default().trim().to_string();
    let before = typ(&w);
    // the dialog saw another selection (object) or another sheet
    for sig in [format!("seite=102;obj={a}"), format!("seite=101;obj={b}"), format!("seite=102;obj={b},{c}")] {
        let r = exec_arg(&mut w, "dev.type", Some(&format!("{sig};typ=STALE 1;katalog={}", cat.display())));
        assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{sig}: {}", r.message);
    }
    assert_eq!(typ(&w), before, "nichts geändert");
    assert!(!w.flags().can_undo);
    // dev.article and dev.aux check too
    let r = exec_arg(&mut w, "dev.article", Some(&format!("seite=102;obj=1;produkt=x;katalog={}", cat.display())));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    // if the signature matches (in any order) the command applies; without a signature as before
    assert!(w.selection_matches(102, &[b]) && !w.selection_matches(102, &[a]) && !w.selection_matches(101, &[b]));
    let r = exec_arg(&mut w, "dev.type", Some(&format!("seite=102;obj={b};typ=NEUTYP 1;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(typ(&w), "NEUTYP 1");
    let r = exec_arg(&mut w, "dev.type", Some(&format!("typ=NEUTYP 2;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(typ(&w), "NEUTYP 2");
}
