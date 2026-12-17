//! Adding, copying and deleting sheets and changing their heads through `Book` gives the same book on an EWF project and on its
//! kloxy copy: the same new sheet, the same head and data fields on every sheet, the same register, and undo brings the
//! book back on both.

use super::drawing::picture;
use super::parity::{both, compare, spot, PAGE};
use kxewf::library::Library;
use kxewf::session::Session;
use kxmodel::breaks::BreakPoint;
use kxmodel::edit::{Book, Edit, FormDef, HeadData, History, SheetEdit, Splice, Store, SymbolBody, Undo};
use kxmodel::{Field, SheetId};
use std::sync::Arc;

/// The form of the sample sheet: its locked elements.
fn form(s: &mut Session) -> Arc<FormDef> {
    s.ensure_loaded(PAGE).unwrap();
    let mut doc = s.doc(PAGE).unwrap().clone();
    doc.objects.retain(|o| o.is_locked());
    Arc::new(FormDef { name: "Formular".into(), body: SymbolBody::Ewf(doc.to_bytes()) })
}

/// Both books list the same sheets, and every sheet has the same head, model, register and look.
fn same_book(s: &mut Session, k: &mut kxkxp::store::Project, what: &str) {
    let (a, b) = (Book::sheets(s), Book::sheets(k));
    assert_eq!(a, b, "the sheets of the book after {what}");
    for info in a {
        let (x, y) = (s.open_sheet(info.number), k.open_sheet(info.number));
        assert_eq!(x, y, "the id of sheet {} after {what}", info.number);
        assert_eq!(s.head(x.unwrap()), k.head(x.unwrap()), "the head of sheet {} after {what}", info.number);
        compare(s, k, x.expect("sheet"), &format!("{what}, sheet {}", info.number));
    }
}

/// The operation without the bytes of its form.
fn label(edit: &SheetEdit) -> String {
    match edit {
        SheetEdit::Add { number, title, .. } => format!("adding sheet {number} «{title}»"),
        SheetEdit::Delete { sheet } => format!("deleting {sheet:?}"),
        SheetEdit::SetHead { sheet, head } => format!("setting the head of {sheet:?} to {head:?}"),
        SheetEdit::SetPlace { sheets, plant, place } => format!("setting plant {plant:?} and place {place:?} of {sheets:?}"),
        SheetEdit::Copy { sheet, number, swaps, .. } => format!("copying {sheet:?} to {number} with {swaps:?}"),
        SheetEdit::Renumber { sheet, number } => format!("renumbering {sheet:?} to {number}"),
        SheetEdit::SetForm { sheet, form } => format!("drawing {sheet:?} on «{}»", form.name),
        SheetEdit::LinkBreaks => "pairing the break points".into(),
    }
}

fn apply(s: &mut Session, k: &mut kxkxp::store::Project, edit: &SheetEdit) -> Option<SheetId> {
    let (a, b) = (s.apply_sheet(edit), k.apply_sheet(edit));
    assert_eq!(a, b, "answer to {}", label(edit));
    same_book(s, k, &label(edit));
    a.unwrap()
}

/// The data fields the form shows on sheet `sheet`, as key and text.
fn fields(k: &kxkxp::store::Project, sheet: SheetId) -> Vec<(String, String)> {
    let f = k.folder.loaded(sheet.as_u32()).expect("sheet");
    f.items
        .iter()
        .filter_map(|i| match i {
            kxkxp::file::Item::Form { form: kxkxp::file::FormKind::Field(key), text, .. } => Some((key.trim().to_string(), text.clone().unwrap_or_default())),
            _ => None,
        })
        .collect()
}

#[test]
fn sheets_added_and_deleted_give_the_same_book_on_both_stores() {
    let (mut s, mut k, _, _p) = both("book");
    k.load_all().unwrap();
    let form = form(&mut s);
    let before = Book::sheets(&s);
    let (ms, mk) = (s.mark(), k.mark());
    let numbers: Vec<i64> = before.iter().map(|i| i.number).collect();
    let last = *numbers.last().unwrap();
    let middle = (numbers[0] + 1..last).find(|n| !numbers.contains(n)).expect("a free number between the sheets");

    let end = apply(&mut s, &mut k, &SheetEdit::Add { number: last + 1, title: "Ende".into(), form: form.clone() }).expect("a new sheet");
    let between = apply(&mut s, &mut k, &SheetEdit::Add { number: middle, title: "Dazwischen".into(), form: form.clone() }).expect("a new sheet");
    // made from the sample's form, the new sheets are drawn on the form the conversion kept
    let on = |k: &mut kxkxp::store::Project, sheet: SheetId| k.folder.sheet(sheet.as_u32()).unwrap().head.form.clone();
    let sample = s.sheet_id(PAGE).unwrap();
    assert_eq!((on(&mut k, end), on(&mut k, between)), (on(&mut k, sample), on(&mut k, sample)));
    assert_eq!(k.folder.data.forms.len(), 1, "the form is kept once");
    for sheet in [end, between] {
        let (_, wrong) = picture(&s, &mut k, sheet);
        assert!(wrong.is_none(), "{}", wrong.unwrap_or_default());
    }
    let shown = fields(&k, end);
    let field = |key: &str| shown.iter().find(|(k, _)| k == key).map(|(_, t)| t.as_str());
    assert_eq!(field("Pge_num"), Some((last + 1).to_string().as_str()), "the new sheet shows its number: {shown:?}");
    assert_eq!(field("Pge_tit_0"), Some("Ende"), "and its title: {shown:?}");
    assert!(fields(&k, s.sheet_id(last).unwrap()).contains(&("Pge_nxt".into(), (last + 1).to_string())), "the sheet before shows the new one as next");

    // a number that is taken is refused on both
    apply_refused(&mut s, &mut k, &SheetEdit::Add { number: middle, title: "Doppelt".into(), form: form.clone() });

    apply(&mut s, &mut k, &SheetEdit::Delete { sheet: between });
    // a sheet with devices: their placements leave the register, links to them go
    let with_devices = numbers.iter().rev().copied().find(|n| *n != PAGE && s.model(*n).is_some_and(|m| !m.devices.is_empty())).expect("a sheet with devices");
    let gone = s.sheet_id(with_devices).unwrap();
    apply(&mut s, &mut k, &SheetEdit::Delete { sheet: gone });
    apply(&mut s, &mut k, &SheetEdit::Delete { sheet: end });
    assert!(Book::sheets(&k).iter().all(|i| i.number != with_devices));

    // undo brings the book back on both, redo takes it away again
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!(kxmodel::op::count(&ds.changes()).pages, kxmodel::op::count(&dk.changes()).pages, "the same sheets came and went");
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    assert_eq!(Book::sheets(&k), before, "the book as it was");
    same_book(&mut s, &mut k, "undo");
    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    same_book(&mut s, &mut k, "redo");
    assert!(Book::sheets(&k).iter().all(|i| i.number != with_devices));
}

fn apply_refused(s: &mut Session, k: &mut kxkxp::store::Project, edit: &SheetEdit) {
    let (a, b) = (s.apply_sheet(edit), k.apply_sheet(edit));
    assert!(a.is_err() && a == b, "{} refused on both: {a:?} / {b:?}", label(edit));
}

#[test]
fn without_a_form_reader_the_kloxy_store_refuses_a_new_sheet() {
    let (mut s, mut k, _, _p) = both("book-refused");
    k.set_forms(None);
    let form = form(&mut s);
    let r = k.apply_sheet(&SheetEdit::Add { number: 9000, title: "Neu".into(), form });
    assert!(matches!(r, Err(kxmodel::edit::EditError::Refused(_))), "{r:?}");
    assert!(Book::sheets(&k).iter().all(|i| i.number != 9000));
}

#[test]
fn the_head_of_a_sheet_changes_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("book-head");
    k.load_all().unwrap();
    let before = s.head(sheet).expect("the head of the sample sheet");
    let (ms, mk) = (s.mark(), k.mark());
    let head = |title: &str, plant: &str, place: &str, index: &str| HeadData { title: title.into(), plant: plant.into(), place: place.into(), index: index.into(), created: before.created.clone() };

    apply(&mut s, &mut k, &SheetEdit::SetHead { sheet, head: head("Neuer Titel", "A9", "S1", "b") });
    assert_eq!(k.head(sheet), Some(head("Neuer Titel", "A9", "S1", "b")));
    let shown = fields(&k, sheet);
    for (key, want) in [("Pge_tit_0", "Neuer Titel"), ("Pge_anl", "=A9"), ("Pge_ort", "+S1"), ("Pge_idx", "b")] {
        assert!(shown.iter().any(|(k, t)| k == key && t == want), "{key} shows {want}: {shown:?}");
    }
    assert!(Book::sheets(&k).iter().any(|i| i.number == PAGE && i.title == "Neuer Titel"), "the book lists the new title");
    // an emptied index is the index before the first revision; emptied texts are empty
    apply(&mut s, &mut k, &SheetEdit::SetHead { sheet, head: head("", "", "", "") });
    assert_eq!(k.head(sheet), Some(head("", "", "", "-")));

    // the day the sheet was made: a day left out stays, one given shows in the created-date fields
    apply(&mut s, &mut k, &SheetEdit::SetHead { sheet, head: HeadData { created: String::new(), ..head("Neuer Titel", "A9", "S1", "b") } });
    assert_eq!(k.head(sheet).map(|h| h.created), Some(before.created.clone()));
    apply(&mut s, &mut k, &SheetEdit::SetHead { sheet, head: HeadData { created: "2025-02-01".into(), ..head("Neuer Titel", "A9", "S1", "b") } });
    assert_eq!((s.head(sheet).map(|h| h.created), k.head(sheet).map(|h| h.created)), (Some("2025-02-01".into()), Some("2025-02-01".into())));
    let shown = fields(&k, sheet);
    assert!(shown.iter().any(|(key, t)| key == "Pge_cre_dd.MM.yyyy" && t == "01.02.2025"), "{shown:?}");

    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    same_book(&mut s, &mut k, "undo");
    assert_eq!(k.head(sheet), Some(before), "the head as it was");
    assert!(apply_err(&mut s, &mut k, SheetId::from_u32(9999)), "a sheet that is not there is refused on both");
}

#[test]
fn plant_and_place_of_a_sheet_change_with_its_devices_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("book-place");
    k.load_all().unwrap();
    let (ms, mk) = (s.mark(), k.mark());
    let before = Book::head(&s, sheet).expect("the head of the sample sheet");
    let moved = |s: &Session| Book::devices(s).devices().iter().filter(|d| (d.plant.as_str(), d.place.as_str()) == ("A9", "S1")).count();

    apply(&mut s, &mut k, &SheetEdit::SetPlace { sheets: vec![sheet], plant: Some("A9".into()), place: Some("S1".into()) });
    let head = k.head(sheet).unwrap();
    assert_eq!((head.plant.as_str(), head.place.as_str()), ("A9", "S1"));
    assert_eq!(head.title, before.title, "the rest of the head stays");
    assert!(moved(&s) > 0, "the devices on the sheet took plant and place");
    let shown = fields(&k, sheet);
    assert!(shown.iter().any(|(key, t)| key == "Pge_anl" && t == "=A9"), "{shown:?}");
    // a part left out stays; an empty one is removed
    apply(&mut s, &mut k, &SheetEdit::SetPlace { sheets: vec![sheet], plant: None, place: Some(String::new()) });
    assert_eq!(k.head(sheet).map(|h| (h.plant, h.place)), Some(("A9".into(), String::new())));
    let ghost = SheetId::from_u32(9999);
    let edit = SheetEdit::SetPlace { sheets: vec![ghost], plant: Some("X".into()), place: None };
    let (a, b) = (s.apply_sheet(&edit), k.apply_sheet(&edit));
    assert!(a.is_err() && a == b, "a sheet that is not there is refused on both");

    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    same_book(&mut s, &mut k, "undo");
    assert_eq!(k.head(sheet), Some(before), "the head as it was");
    assert_eq!(moved(&s), 0);
}

/// Setting the head of `sheet` is refused on both stores the same way.
fn apply_err(s: &mut Session, k: &mut kxkxp::store::Project, sheet: SheetId) -> bool {
    let edit = SheetEdit::SetHead { sheet, head: HeadData::default() };
    let (a, b) = (s.apply_sheet(&edit), k.apply_sheet(&edit));
    a.is_err() && a == b
}

#[test]
fn a_sheet_copied_with_its_devices_gives_the_same_book_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("book-copy");
    k.load_all().unwrap();
    let before = Book::sheets(&s);
    let last = before.last().unwrap().number;
    let devices = s.model(PAGE).unwrap().devices.iter().filter(|d| d.placement.is_some()).count();
    assert!(devices > 0, "the sample sheet has devices");
    let register = |s: &Session| (s.devices().devices().len(), s.devices().placements().len());
    let places0 = register(&s).1;
    let (ms, mk) = (s.mark(), k.mark());

    // as it is; the copy takes the plant of the sheet before it, and its tags are resolved there
    let plain = apply(&mut s, &mut k, &SheetEdit::Copy { sheet, number: last + 1, title: "Kopie".into(), swaps: vec![], along: vec![] }).expect("the copy");
    assert_eq!(s.model(last + 1).unwrap().devices.iter().filter(|d| d.placement.is_some()).count(), devices, "every device copied along");
    let (devs1, places1) = register(&s);
    assert_eq!(places1, places0 + devices, "every device placed anew");
    // for another plant: the words of the plant change in every text, so the tags are new devices
    let plant = s.head(sheet).unwrap().plant;
    let words =
        s.model(PAGE).unwrap().texts.iter().map(|t| t.text.clone()).chain([plant.clone()]).find(|t| !t.trim().is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric())).expect("a word on the sheet");
    let swaps = vec![(words.clone(), format!("{words}X"))];
    apply(&mut s, &mut k, &SheetEdit::Copy { sheet, number: last + 2, title: "Kopie anders".into(), swaps, along: vec![] });
    assert!(register(&s).0 > devs1, "tags with the word swapped are new devices");
    // a taken number is refused on both
    apply_refused(&mut s, &mut k, &SheetEdit::Copy { sheet: plain, number: last + 1, title: "Doppelt".into(), swaps: vec![], along: vec![] });

    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    assert_eq!(Book::sheets(&k), before, "the book as it was");
    same_book(&mut s, &mut k, "undo");
}

/// The form of a sheet is a form for a new sheet on either store, and each store takes the form of the other.
#[test]
fn the_form_of_a_sheet_makes_the_same_new_sheet_on_both_stores() {
    let (mut s, mut k, _, _p) = both("book-form");
    k.load_all().unwrap();
    let sheet = s.open_sheet(PAGE).expect("the sample sheet");
    let (from_ewf, from_kxs) = (s.form_definition(sheet).expect("the form of the sample sheet"), k.form_definition(sheet).expect("the form of the sample sheet"));
    let gone = SheetId::from_u32(9999);
    assert!(s.form_definition(gone).is_none() && k.form_definition(gone).is_none(), "no form for a sheet that is not there");
    let last = Book::sheets(&s).last().unwrap().number;
    apply(&mut s, &mut k, &SheetEdit::Add { number: last + 1, title: "Aus EWF".into(), form: from_ewf });
    apply(&mut s, &mut k, &SheetEdit::Add { number: last + 2, title: "Aus kloxy".into(), form: from_kxs });
}

/// Sheets copied together: a tag that starts with the number of a sheet copied along takes its new number, on both stores.
#[test]
fn sheets_copied_together_renumber_the_tags_alike_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("book-along");
    k.load_all().unwrap();
    let last = Book::sheets(&s).last().unwrap().number;
    let (first, second) = (last + 1, last + 2);
    let along = vec![(PAGE, first), (PAGE + 1, second)];
    let next = s.sheet_id(PAGE + 1).expect("the next sample sheet");
    apply(&mut s, &mut k, &SheetEdit::Copy { sheet, number: first, title: "Kopie".into(), swaps: vec![], along: along.clone() });
    apply(&mut s, &mut k, &SheetEdit::Copy { sheet: next, number: second, title: "Kopie 2".into(), swaps: vec![], along });
    let tags = |s: &Session, n: i64| s.model(n).unwrap().devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect::<Vec<_>>();
    assert!(tags(&s, first).iter().any(|t| t.contains(&first.to_string())), "the tags follow the new number: {:?}", tags(&s, first));
}

/// Places a break point of `kind` with potential `potential` on `sheet` of either store; gives its placement.
fn put_break<S: Store + ?Sized>(st: &mut S, sheet: SheetId, symbol: &kxmodel::edit::Symbol, at: kxmodel::P, potential: &str) -> kxmodel::PlacementId {
    let new = st.apply(&Edit::Place { sheet, symbol: symbol.clone(), at, tag: Some("-W9".into()), turn: vec![], splice: Splice::default() }).expect("placed").new;
    let m = st.sheet(sheet).unwrap();
    let d = m.device_of(new[0]).expect("the break point");
    let pin = d.pins[0].id;
    st.apply(&Edit::SetPinName { sheet, pin, name: potential.into() }).expect("named");
    d.placement.expect("a placement")
}

#[test]
fn break_points_are_paired_the_same_on_both_stores() {
    let (mut s, mut k, sheet, p) = both("book-breaks");
    k.load_all().unwrap();
    let sorted = |mut v: Vec<BreakPoint>| {
        v.sort_by_key(|b| b.id);
        v
    };
    let points = sorted(Book::break_points(&s));
    assert!(points.len() > 4, "the sample has break points: {points:?}");
    assert_eq!(points, sorted(Book::break_points(&k)), "both stores read the same break points");
    // paired as the sample is: the same on both
    apply(&mut s, &mut k, &SheetEdit::LinkBreaks);

    // a rail that ends on the sample sheet and goes on two sheets later, of a new potential
    let lib = Library::open(&kxsdk::api::library::electrical::create_electro_library(&p.dir().join("firma"), kxadapter::ewf::write_library).unwrap());
    let index = kxsdk::api::tools::build_sym_index(std::slice::from_ref(&lib), kxadapter::ewf::read_library_symbol);
    let sym = |kind: &str| kxsdk::api::ops::symbol(&kxadapter::ewf::read_library_symbol(&index.iter().find(|i| i.kind.trim() == kind).unwrap_or_else(|| panic!("{kind}")).path).unwrap());
    let later = Book::sheets(&s).iter().map(|i| i.number).find(|n| *n > PAGE + 1).expect("a later sheet");
    let later = s.open_sheet(later).zip(k.open_sheet(later)).map(|(a, _)| a).unwrap();
    let (ms, mk) = (s.mark(), k.mark());
    let at = spot(&s, 0.0, -200.0);
    let (onward, back) = (sym("lAbb_nxt"), sym("lAbb_prv"));
    let a = (put_break(&mut s, sheet, &onward, at, "Z9"), put_break(&mut s, later, &back, at, "Z9"));
    let b = (put_break(&mut k, sheet, &onward, at, "Z9"), put_break(&mut k, later, &back, at, "Z9"));
    assert_eq!(a, b, "the same placements");
    apply(&mut s, &mut k, &SheetEdit::LinkBreaks);
    for (what, register) in [("ewf", s.devices()), ("kloxy", Arc::new(kxkxp::model::devices(&k.folder.data)))] {
        assert_eq!(register.placement(a.0).and_then(|p| p.master), Some(a.1), "{what}: the end goes on at its continuation");
        assert_eq!(register.placement(a.1).and_then(|p| p.master), Some(a.0), "{what}: and back");
    }
    let shown = |st: &dyn Store| st.sheet(sheet).unwrap().devices.iter().find(|d| d.placement == Some(a.0)).and_then(|d| d.text(&Field::Location)).map(|t| t.text.clone());
    let want = format!("/{}", s.devices().placement(a.1).unwrap().location);
    assert_eq!((shown(&s), shown(&k)), (Some(want.clone()), Some(want)), "the end shows where the rail goes on");

    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    same_book(&mut s, &mut k, "undo");
    assert_eq!(sorted(Book::break_points(&k)), points, "the break points as they were");
}

/// Does a sheet of the book show a cross reference to a location on sheet `number`?
fn shows_location_on<S: Book + Store + ?Sized>(st: &mut S, number: i64) -> bool {
    let prefix = format!("/{number}.");
    Book::sheets(st).iter().any(|i| {
        let id = st.open_sheet(i.number).expect("sheet");
        st.sheet(id).is_some_and(|m| m.devices.iter().filter_map(|d| d.text(&Field::Location)).any(|t| t.text.starts_with(&prefix)))
    })
}

/// A renumbered sheet keeps its id and devices; the locations, path texts and cross references that show its number
/// follow, and undo and redo bring the old and the new number back, on both stores.
#[test]
fn a_renumbered_sheet_keeps_its_content_and_what_shows_its_number_follows_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("book-renumber");
    k.load_all().unwrap();
    apply(&mut s, &mut k, &SheetEdit::LinkBreaks);
    let before = Book::sheets(&s);
    let last = before.last().unwrap().number;
    let devices = s.model(PAGE).unwrap().devices.iter().filter(|d| d.placement.is_some()).count();
    assert!(devices > 0, "the sample sheet has devices");
    assert!(shows_location_on(&mut s, PAGE) && shows_location_on(&mut k, PAGE), "another sheet refers to a location on the sample sheet");
    let (ms, mk) = (s.mark(), k.mark());

    let to = last + 10;
    assert_eq!(apply(&mut s, &mut k, &SheetEdit::Renumber { sheet, number: to }), None);
    assert_eq!(s.open_sheet(to), Some(sheet), "the sheet keeps its id");
    assert!(s.open_sheet(PAGE).is_none() && k.open_sheet(PAGE).is_none(), "and the old number is free");
    assert_eq!(Book::sheets(&k).last().map(|i| i.number), Some(to), "the book stays in the order of the numbers");
    let register = [("ewf", s.devices()), ("kloxy", Arc::new(kxkxp::model::devices(&k.folder.data)))];
    for (what, register) in &register {
        let here: Vec<_> = s.model(to).unwrap().devices.iter().filter_map(|d| d.placement).collect();
        assert_eq!(here.len(), devices, "{what}");
        assert!(here.iter().all(|p| register.placement(*p).is_some_and(|r| r.location.starts_with(&format!("{to}.")))), "{what}: the locations show the new number");
    }
    // the break points on other sheets that show a location on the moved sheet show the new number
    assert!(!shows_location_on(&mut s, PAGE) && !shows_location_on(&mut k, PAGE), "no cross reference shows the old number");

    // a taken number and one out of range are refused on both, an unchanged number is no change
    apply_refused(&mut s, &mut k, &SheetEdit::Renumber { sheet, number: PAGE + 1 });
    apply_refused(&mut s, &mut k, &SheetEdit::Renumber { sheet, number: 0 });
    apply_refused(&mut s, &mut k, &SheetEdit::Renumber { sheet, number: 10_000 });
    apply(&mut s, &mut k, &SheetEdit::Renumber { sheet, number: to });

    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    assert_eq!(Book::sheets(&k), before, "the book as it was");
    assert_eq!(s.open_sheet(PAGE), Some(sheet), "the old number has its sheet back");
    same_book(&mut s, &mut k, "undo");
    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    assert_eq!(k.open_sheet(to), Some(sheet));
    same_book(&mut s, &mut k, "redo");
}

/// A form with ten paths of 160 from 40 instead of the sample's grid: what a sheet drawn on it shows.
fn ten_paths(s: &mut Session) -> Arc<FormDef> {
    s.ensure_loaded(PAGE).unwrap();
    let mut doc = s.doc(PAGE).unwrap().clone();
    doc.objects.retain(|o| o.is_locked());
    doc.set_header("paths", "40 94 160 160");
    Arc::new(FormDef { name: "Zehn Pfade".into(), body: SymbolBody::Ewf(doc.to_bytes()) })
}

#[test]
fn a_sheet_drawn_on_another_form_moves_its_devices_to_their_new_paths_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("book-setform");
    k.load_all().unwrap();
    let form = ten_paths(&mut s);
    let places = |st: &dyn Book| st.devices().placements().iter().filter(|p| p.page == PAGE).map(|p| (p.id, p.location.clone())).collect::<Vec<_>>();
    let before = places(&s);
    let (ms, mk) = (s.mark(), k.mark());
    apply(&mut s, &mut k, &SheetEdit::SetForm { sheet, form });
    let after = places(&s);
    assert_eq!(after, places(&k), "the same places on both");
    assert!(before.iter().zip(&after).any(|(a, b)| a.1 != b.1), "a device changed its path: {after:?}");
    assert_eq!(Book::form(&k, sheet).unwrap().zones.first, 0, "the sheet counts its paths from 0 now");
    assert_eq!(k.folder.sheet(sheet.as_u32()).unwrap().head.form.as_deref(), Some("Zehn Pfade"));
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    assert_eq!(places(&s), before, "undo puts the devices back in their paths");
    same_book(&mut s, &mut k, "undo");
}
