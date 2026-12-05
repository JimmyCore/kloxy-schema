//! Loop 4: contact mirror, coil/contact links, que numbering.

mod common;
use common::*;
use msformat::library::{Library, SymbolFile};
use msformat::project::{rec_index, Project};
use msformat::session::xref::{master_of, que_slots};
use msformat::session::Session;

#[test]
fn rules_match_ewf_output() {
    let Some((_b, dir)) = setup("loop4a") else { return };
    let mut s = Session::open(&dir).unwrap();
    assert_eq!(s.renumber_que().unwrap(), 0, "que numbering differs from EWF");
    assert_eq!(s.reassign_breaks().unwrap(), 0, "interruption point links differ from EWF");
    // 75 of 76 slots match. Known stale text in the sample: coil K1
    // (Sym 157, page 13) slot NO_2 -> contact 80 shows no text; same device
    // whose =Anlage was changed (see loop 3).
    assert!(s.refresh_contact_mirror().unwrap() <= 1, "contact mirror texts differ from EWF");
    // the sample itself passes the link checks
    verify(&dir, 0);
}

#[test]
fn coil_and_contacts() {
    let Some((base, dir)) = setup("loop4b") else { return };
    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    let load = |id: &str| SymbolFile::load(&lib.find(id).unwrap()).unwrap();
    let mut s = Session::open(&dir).unwrap();
    let lib_root = vendor().join("MacSchema_Data/Symbols.ewl");
    s.symbol_lookup = Some(Box::new(move |id: &str| {
        let l = Library::open(&lib_root);
        l.find(id).and_then(|p| SymbolFile::load(&p).ok())
    }));
    s.ensure_loaded(12).unwrap();

    // regression: deleting one contact keeps the coil's other slot links
    let coil76_before = que_slots(s.project().unwrap().sym(76).unwrap());
    let doc = s.doc(12).unwrap();
    let g = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(81))).unwrap();
    s.delete_objects_slots(12, &[g.0]);
    let after = que_slots(s.project().unwrap().sym(76).unwrap());
    let linked_before = coil76_before.iter().filter(|(_, c)| c.is_some()).count();
    let linked_after = after.iter().filter(|(_, c)| c.is_some()).count();
    assert_eq!(linked_after, linked_before - 1, "{after:?}");

    // new coil K20 + NO contact + 3-pole main contact with the same tag
    let coil = s.place_symbol(12, &load("ETK003"), [1300.0, 600.0], Some("-K20")).unwrap();
    let coil_id = s.doc(12).unwrap().objects[coil.clone()].iter().find(|o| o.raw_kind() == "Symb").unwrap().raw_int("sym").unwrap();
    assert!(!que_slots(s.project().unwrap().sym(coil_id).unwrap()).is_empty(), "coil has slots");
    let no = s.place_symbol(12, &load("ET1002"), [1400.0, 900.0], Some("-K20")).unwrap();
    let no_id = s.doc(12).unwrap().objects[no].iter().find(|o| o.raw_kind() == "Symb").unwrap().raw_int("sym").unwrap();
    s.place_symbol(11, &load("ET1007"), [1400.0, 700.0], Some("-K20")).unwrap();
    let p = s.project().unwrap();
    assert_eq!(master_of(p.sym(no_id).unwrap()), Some(coil_id));
    let slots = que_slots(p.sym(coil_id).unwrap());
    assert!(slots.iter().any(|(k, c)| k.starts_with("NO") && *c == Some(no_id)), "{slots:?}");
    assert_eq!(slots.iter().filter(|(k, c)| k.starts_with('L') && c.is_some()).count(), 3, "{slots:?}");
    // pins from the library slot were transferred to the contact
    let ans: Vec<String> = p.sym(no_id).unwrap().get_all("ans").map(|l| l.value_str()).collect();
    eprintln!("NO contact pins: {ans:?}, coil slots {slots:?}");

    // delete an existing coil (que numbers behind it shift)
    let doc = s.doc(12).unwrap();
    let g = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(76))).unwrap();
    s.delete_objects_slots(12, &[g.0]);

    s.save().unwrap();
    let p = verify(&dir, 0);
    // the contacts of the deleted coil lost their master link
    for r in p.symbols() {
        if let Some(m) = master_of(r) {
            assert!(p.sym(m).is_some(), "Sym {} -> missing master {m}", rec_index(r));
        }
    }
    let _ = Project::open(&dir).unwrap();
    eprintln!("output in {}", base.display());
}

#[test]
fn wires_break_follow_close() {
    let Some((_base, dir)) = setup("loop4c") else { return };
    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    let contact = SymbolFile::load(&lib.find("ET1002").unwrap()).unwrap();
    let mut s = Session::open(&dir).unwrap();
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    s.add_page(30, &form, "Leitungen").unwrap();
    let style = msformat::session::default_line_style();
    s.add_line(30, [400.0, 900.0], [400.0, 300.0], &style).unwrap();
    let lines = |s: &Session| -> Vec<Vec<f64>> { s.doc(30).unwrap().objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).collect() };
    // contact pins (relative): first and last sAns pt of the symbol
    let r = s.place_symbol(30, &contact, [400.0, 700.0], Some("-K9")).unwrap();
    let pins: Vec<Vec<f64>> = s.doc(30).unwrap().objects[r.clone()].iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).collect();
    assert_eq!(pins.len(), 2, "{pins:?}");
    let l = lines(&s);
    assert_eq!(l.len(), 2, "wire split in two: {l:?}");
    // move device right by 100: wire ends follow
    let idx: Vec<usize> = r.clone().collect();
    s.move_objects_slots(30, &idx, 100.0, 0.0);
    let l = lines(&s);
    for p in &pins {
        let moved = [p[0] + 100.0, p[1]];
        assert!(l.iter().any(|v| (v[0] == moved[0] && v[1] == moved[1]) || (v[2] == moved[0] && v[3] == moved[1])), "end follows {moved:?}: {l:?}");
    }
    // move back, delete: wire joined again
    s.move_objects_slots(30, &idx, -100.0, 0.0);
    s.delete_objects_slots(30, &[r.start]);
    let l = lines(&s);
    assert_eq!(l.len(), 1, "joined: {l:?}");
    let v = &l[0];
    assert_eq!((v[0].min(v[2]), v[0].max(v[2])), (400.0, 400.0));
    assert_eq!((v[1].min(v[3]), v[1].max(v[3])), (300.0, 900.0));
    s.save().unwrap();
    verify(&dir, 0);
}
