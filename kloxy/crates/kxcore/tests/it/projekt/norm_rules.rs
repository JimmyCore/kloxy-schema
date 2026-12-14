//! The rules of the catalogue that look at potentials, designations, registers, references, colours and documents: each
//! finds the fault made in a copy of the sample, on an EWF project and on its kloxy copy, and the sample itself has none.

use kxcore::{exec, exec_arg, Workspace};
use kxmodel::edit::{Edit, HeadData, SheetEdit, Splice, Symbol};
use kxmodel::norm::{Finding, Group, RuleId};
use kxmodel::{CoreColor, ElementId, Field};

fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(ewf.doc.session.is_some() && k.doc.kloxy.is_some(), "{:?} {:?}", ewf.doc.error, k.doc.error);
    (ewf, k, p)
}

/// The findings of `rule`, whatever group runs them.
fn of(w: &mut Workspace, rule: RuleId) -> Vec<Finding> {
    w.doc.run_group(rule.rule().group).unwrap_or_else(|e| panic!("{:?}: {e}", rule.rule().group)).findings.into_iter().filter(|f| f.rule == rule).collect()
}

/// What a finding says, without the ids: the two stores number new elements alike but the test does not rely on it.
fn said(found: &[Finding]) -> Vec<(i64, String)> {
    found.iter().map(|f| (f.page, f.text.clone())).collect()
}

/// The rule has nothing before the fault, and after it the same single finding on both stores that names elements.
fn finds_one(ewf: &mut Workspace, k: &mut Workspace, rule: RuleId, fault: impl Fn(&mut Workspace)) -> Finding {
    assert!(of(ewf, rule).is_empty() && of(k, rule).is_empty(), "{rule:?} finds nothing before");
    for w in [&mut *ewf, &mut *k] {
        fault(w);
    }
    let (a, b) = (of(ewf, rule), of(k, rule));
    assert_eq!(said(&a), said(&b), "{rule:?}: the kloxy copy finds the same");
    assert_eq!(a.len(), 1, "{rule:?}: {a:?}");
    assert!(!a[0].objs.is_empty() || a[0].page == 0, "{rule:?} names what it found");
    a[0].clone()
}

fn edit(w: &mut Workspace, page: i64, make: impl FnOnce(kxmodel::SheetId) -> Edit) -> Vec<ElementId> {
    w.doc.edit(page, |s| kxsdk::ops::apply(s, page, make)).unwrap_or_else(|e| panic!("edit on sheet {page}: {e:?}")).value.new
}

fn sheet_edit(w: &mut Workspace, page: i64, e: SheetEdit) {
    w.doc.edit(page, |s| s.apply_sheet(&e).map(|_| ())).unwrap_or_else(|e| panic!("sheet edit: {e:?}"));
}

fn place(w: &mut Workspace, page: i64, symbol: &str, at: [f64; 2], tag: Option<&str>) -> Vec<ElementId> {
    edit(w, page, |sheet| Edit::Place { sheet, symbol: Symbol::Named(symbol.into()), at, tag: tag.map(String::from), turn: vec![], splice: Splice::default() })
}

/// A break point named `name` at the end of a conductor.
fn break_named(w: &mut Workspace, page: i64, at: [f64; 2], name: &str) {
    let new = place(w, page, "ET6003", at, None);
    let pin = w.doc.model(page).unwrap().devices.iter().find(|d| new.contains(&d.symbol)).expect("the break").pins[0].id;
    edit(w, page, |sheet| Edit::SetPinName { sheet, pin, name: name.into() });
}

fn tag_of_coil(w: &Workspace, page: i64) -> String {
    w.doc.model(page).unwrap().devices.iter().find(|d| d.text(&Field::Source).is_some()).map(|d| d.tag().trim().to_string()).expect("a coil with a mirror")
}

#[test]
fn two_potentials_on_one_net_are_a_clash() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-clash");
    let f = finds_one(&mut ewf, &mut k, RuleId::ConnPotentialClash, |w| {
        break_named(w, 104, [380.0, 784.0], "L1");
        break_named(w, 104, [380.0, 784.0], "N");
    });
    assert_eq!((f.page, f.text.as_str()), (104, "Verschiedene Potentiale verbunden: L1 und N"));
}

#[test]
fn a_pin_name_twice_on_one_symbol_is_shown_twice() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-pin");
    let f = finds_one(&mut ewf, &mut k, RuleId::DevShownTwice, |w| {
        let m = w.doc.model(102).unwrap();
        let pin = m.devices.iter().find(|d| d.tag().trim() == "-102Q2").expect("the contactor").pins[1].id;
        edit(w, 102, |sheet| Edit::SetPinName { sheet, pin, name: "1".into() });
    });
    assert_eq!((f.page, f.text.as_str()), (102, "-102Q2: Anschluss 1 ist am selben Symbol 2-mal gezeichnet (Blatt 102)."));
}

#[test]
fn a_tag_in_one_place_of_two_devices_is_a_tag_twice() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-tag");
    let f = finds_one(&mut ewf, &mut k, RuleId::DevTagTwice, |w| {
        // the same tag in another place is another device; moving the sheet makes both one place
        let other = w.doc.sheet_id(105).expect("sheet 105");
        sheet_edit(w, 105, SheetEdit::SetPlace { sheets: vec![other], plant: None, place: Some("XX".into()) });
        place(w, 102, "ET1002", [1400.0, 500.0], Some("-K99"));
        place(w, 105, "ET1002", [500.0, 500.0], Some("-K99"));
        sheet_edit(w, 105, SheetEdit::SetPlace { sheets: vec![other], plant: None, place: Some("TZ01".into()) });
    });
    assert_eq!((f.page, f.text.as_str()), (102, "Kennzeichen -K99=L01+TZ01 ist doppelt vergeben (Blatt 102, 105)."));
}

#[test]
fn a_contact_whose_coil_is_not_in_the_project_has_no_coil() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-coil");
    let f = finds_one(&mut ewf, &mut k, RuleId::DevContactNoCoil, |w| {
        place(w, 102, "ET1002", [1400.0, 500.0], Some("-K99"));
    });
    assert_eq!((f.page, f.text.as_str()), (102, "Kontakt -K99 (21, 22) auf Blatt 102 hat keine Spule."));
    // a contact of a device that has its main symbol elsewhere has its coil
    for w in [&mut ewf, &mut k] {
        place(w, 103, "ET1002", [1400.0, 300.0], Some("-102Q2"));
        assert_eq!(of(w, RuleId::DevContactNoCoil).len(), 1, "only the first contact is without a coil");
    }
}

#[test]
fn a_cross_reference_that_shows_the_wrong_place_is_a_finding() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-xref");
    let f = finds_one(&mut ewf, &mut k, RuleId::RefPlaceWrong, |w| {
        let devs = w.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::Break && p.master.and_then(|m| devs.placement(m)).is_some_and(|m| !m.location.is_empty())).expect("a paired break point");
        let m = w.doc.model(b.page).unwrap();
        let device = m.devices.iter().find(|d| d.placement == Some(b.id)).expect("its symbol").symbol;
        edit(w, b.page, |sheet| Edit::SetDeviceText { sheet, device, field: Field::Location, text: "/9.9".into() });
    });
    assert_eq!((f.page, f.text.as_str()), (101, "Querverweis von Unterbrechungsstelle auf Blatt 101 zeigt «/9.9», der Ort der Spule ist «/102.1»."));
}

#[test]
fn a_contact_mirror_that_shows_the_wrong_contact_is_a_finding() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-mirror");
    // a contactor with a coil on sheet 102 and one of its contacts on sheet 103; the mirror follows the contact
    let symbol = ewf.doc.book.search("schütz -11", false, 3).first().expect("a contactor symbol").id.clone();
    for w in [&mut ewf, &mut k] {
        place(w, 102, &symbol, [1400.0, 500.0], Some("-K50"));
        let tag = tag_of_coil(w, 102);
        place(w, 103, "ET1002", [1400.0, 500.0], Some(&tag));
    }
    for w in [&mut ewf, &mut k] {
        assert!(of(w, RuleId::RefMirrorWrong).is_empty(), "the mirror follows the contact");
        let m = w.doc.model(102).unwrap();
        let slot = m.devices.iter().find(|d| d.text(&Field::Source).is_some()).and_then(|d| d.texts.iter().rfind(|t| t.field == Field::Source)).map(|t| t.id).expect("the mirror line");
        edit(w, 102, |sheet| Edit::SetText { sheet, text: slot, to: "/9.9".into() });
        // the tag rule of a kloxy project may give the coil another tag than the one asked for
        let (found, tag) = (of(w, RuleId::RefMirrorWrong), tag_of_coil(w, 102));
        assert_eq!(said(&found), vec![(102, format!("Kontaktspiegel von {tag} auf Blatt 102 zeigt «/9.9», der Kontakt liegt bei «/103.7»."))]);
        assert!(!found[0].objs.is_empty());
    }
}

#[test]
fn an_empty_field_of_the_title_block_is_a_finding_of_its_sheet() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-title");
    let f = finds_one(&mut ewf, &mut k, RuleId::DocTitleField, |w| {
        let id = w.doc.sheet_id(103).expect("sheet 103");
        let head = w.doc.book().unwrap().head(id).unwrap();
        sheet_edit(w, 103, SheetEdit::SetHead { sheet: id, head: HeadData { title: String::new(), ..head } });
    });
    assert_eq!((f.page, f.text.as_str()), (103, "Blatt 103: Feld «Blatttitel» im Schriftfeld ist leer."));
}

/// The form of the sample has no document kind and no approval: one finding for all its sheets. A title block whose
/// revision index is turned into a free field lacks it too, and is a finding of its own.
#[test]
fn a_title_block_without_its_revision_index_is_a_finding_of_the_forms() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-iso7200");
    let sample = "Blatt 1 und 6 weitere: dem Schriftfeld fehlt Dokumentart (DCC), Freigabe (ISO 7200).".to_string();
    assert_eq!(said(&of(&mut ewf, RuleId::FormTitleMissing)), vec![(1, sample.clone())]);
    assert_eq!(said(&of(&mut k, RuleId::FormTitleMissing)), vec![(1, sample)]);
    for w in [&mut ewf, &mut k] {
        let m = w.doc.model(103).unwrap();
        let field =
            m.form_items.iter().find(|f| matches!(&f.kind, kxmodel::FormKind::Field(c) if kxmodel::form::FieldKey::parse(c) == kxmodel::form::FieldKey::RevisionIndex)).expect("a revision index").id;
        edit(w, 103, |sheet| Edit::FieldKey { sheet, field, key: kxmodel::form::FieldKey::parse(kxmodel::form::FREE_FIELD) });
    }
    let (a, b) = (of(&mut ewf, RuleId::FormTitleMissing), of(&mut k, RuleId::FormTitleMissing));
    assert_eq!(
        said(&a),
        vec![
            (1, "Blatt 1 und 5 weitere: dem Schriftfeld fehlt Dokumentart (DCC), Freigabe (ISO 7200).".to_string()),
            (103, "Blatt 103: dem Schriftfeld fehlt Dokumentart (DCC), Freigabe, Revisionsindex (ISO 7200).".to_string())
        ]
    );
    assert_eq!(said(&b), said(&a), "the kloxy copy finds the same");
    let r = exec(&mut k, "check.forms");
    assert!(r.ok && r.message.starts_with("Schriftfelder: 2 Befunde (0 Fehler, 2 Warnungen)."), "{}", r.message);
}

#[test]
fn a_cover_sheet_behind_the_diagrams_is_out_of_order() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-order");
    let f = finds_one(&mut ewf, &mut k, RuleId::DocOrder, |w| {
        let sheet = w.doc.sheet_id(104).expect("sheet 104");
        let form = w.doc.edit(104, |s| Ok(s.form_definition(sheet))).ok().and_then(|e| e.value).expect("the form of sheet 104");
        sheet_edit(w, 104, SheetEdit::Add { number: 106, title: "Deckblatt Zusatz".into(), form });
    });
    assert_eq!((f.page, f.text.as_str()), (106, "Blatt 106 (Deckblatt) steht nach dem Stromlaufplan: Deckblatt gehört davor."));
}

#[test]
fn a_project_without_a_cover_sheet_lacks_that_document_kind() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-cover");
    let f = finds_one(&mut ewf, &mut k, RuleId::DocKindMissing, |w| {
        let cover = w.doc.sheet_id(1).expect("the cover sheet");
        sheet_edit(w, 1, SheetEdit::Delete { sheet: cover });
    });
    assert_eq!((f.page, f.text.as_str()), (0, "Im Projekt fehlt ein Deckblatt (&BAA)."));
}

fn cable_named(w: &Workspace, tag: &str) -> kxmodel::CableId {
    w.doc.devices().cables().iter().find(|c| c.tag.trim().trim_start_matches('-') == tag).map(|c| c.id).expect("the cable")
}

#[test]
fn a_chosen_core_colour_against_its_potential_is_a_finding_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-core");
    for w in [&mut ewf, &mut k] {
        break_named(w, 104, [380.0, 784.0], "L1");
        assert!(of(w, RuleId::ConnColourPotential).is_empty(), "the colour the potential gives fits");
        let cable = cable_named(w, "104W2");
        assert_eq!(w.doc.set_core_colour(104, cable, "1", Some(CoreColor::Brown)), Ok(true));
        assert!(of(w, RuleId::ConnColourPotential).is_empty(), "the right colour is no finding");
        assert_eq!(w.doc.set_core_colour(104, cable, "1", Some(CoreColor::Blue)), Ok(true));
        let found = of(w, RuleId::ConnColourPotential);
        assert_eq!(said(&found), vec![(104, "Ader -104W2:1 auf L1 ist blau, nach Norm braun (BN).".to_string())]);
        assert!(!found[0].objs.is_empty());
        assert_eq!(w.doc.set_core_colour(104, cable, "1", Some(CoreColor::Blue)), Ok(false), "the same colour changes nothing");
        // one undo step takes the choice back, redo brings it again
        assert!(w.undo());
        assert!(of(w, RuleId::ConnColourPotential).is_empty());
        assert!(w.redo());
        assert_eq!(of(w, RuleId::ConnColourPotential).len(), 1);
        assert_eq!(w.doc.set_core_colour(104, cable, "1", None), Ok(true));
        assert!(of(w, RuleId::ConnColourPotential).is_empty(), "without a choice the potential gives the colour");
        assert!(w.doc.set_core_colour(104, cable, " ", None).is_err());
    }
}

#[test]
fn a_chosen_conductor_colour_against_its_potential_is_a_finding_on_a_kloxy_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-conductor");
    // a conductor on the L1 rail of sheet 102
    let on_rail = |w: &Workspace| {
        let m = w.doc.model(102).unwrap();
        m.conductors.iter().find(|c| m.nets.get(c.net).and_then(|n| n.potential.as_ref()).is_some_and(|p| p.name.value.trim() == "L1")).map(|c| c.wires[0]).expect("a conductor on L1")
    };
    let wire = on_rail(&k);
    let set = |w: &mut Workspace, color| w.doc.edit(102, |s| kxsdk::ops::apply(s, 102, |sheet| Edit::SetConductorColor { sheet, conductor: wire, color }).map(|_| ()));
    assert!(of(&mut k, RuleId::ConnColourPotential).is_empty());
    set(&mut k, Some(CoreColor::Brown)).expect("the right colour");
    assert!(of(&mut k, RuleId::ConnColourPotential).is_empty());
    set(&mut k, Some(CoreColor::Blue)).expect("a colour");
    let found = of(&mut k, RuleId::ConnColourPotential);
    assert_eq!(said(&found), vec![(102, "Leiter auf L1 ist blau, nach Norm braun (BN).".to_string())]);
    assert_eq!(found[0].objs.len(), 1);
    assert!(k.undo());
    assert!(of(&mut k, RuleId::ConnColourPotential).is_empty());
    assert!(k.redo());
    assert_eq!(of(&mut k, RuleId::ConnColourPotential).len(), 1);
    set(&mut k, None).expect("taken off");
    assert!(of(&mut k, RuleId::ConnColourPotential).is_empty());
    // an EWF project has no place for the colour of a conductor and says so
    let wire = on_rail(&ewf);
    let refused = ewf.doc.edit(102, |s| kxsdk::ops::apply(s, 102, |sheet| Edit::SetConductorColor { sheet, conductor: wire, color: Some(CoreColor::Blue) }).map(|_| ()));
    assert!(refused.is_err_and(|e| format!("{e:?}").contains("nur in kloxy-Projekten")));
    assert!(of(&mut ewf, RuleId::ConnColourPotential).is_empty());
}

/// The EWF project of a twin has no place for the colour of a conductor: the loss list names the conductor.
#[test]
fn a_chosen_conductor_colour_is_listed_among_what_the_ewf_twin_does_not_keep() {
    let _einst = kxcore::settings::SettingsHere::enter();
    super::twin::switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("rules-twin");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some() && w.doc.twin.is_some(), "{:?}", w.doc.error);
    let m = w.doc.model(102).unwrap();
    let wire = m.conductors.iter().find(|c| m.nets.get(c.net).and_then(|n| n.potential.as_ref()).is_some_and(|p| p.name.value.trim() == "L1")).map(|c| c.wires[0]).expect("a conductor on L1");
    assert!(w.doc.twin_losses().unwrap().entries.iter().all(|l| l.element != Some(wire)));
    w.doc.edit(102, |s| kxsdk::ops::apply(s, 102, |sheet| Edit::SetConductorColor { sheet, conductor: wire, color: Some(CoreColor::Blue) }).map(|_| ())).expect("a colour");
    let lost = w.doc.twin_losses().unwrap().entries;
    assert!(lost.iter().any(|l| l.element == Some(wire) && l.text.contains("Farbe der Ader")), "{lost:?}");
    let found = w.doc.run_group(Group::Devices).unwrap().findings;
    assert!(found.iter().any(|f| f.rule == RuleId::TwinOnlyHere && f.objs.contains(&wire)), "the check lists it too");
}

#[test]
fn the_check_commands_show_the_new_findings_of_their_groups() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-commands");
    for w in [&mut ewf, &mut k] {
        // designations: the document rules and the title blocks, beside the finding of the sample's form
        let id = w.doc.sheet_id(103).expect("sheet 103");
        let head = w.doc.book().unwrap().head(id).unwrap();
        sheet_edit(w, 103, SheetEdit::SetHead { sheet: id, head: HeadData { title: String::new(), ..head } });
        let r = exec_arg(w, "check.designations", None);
        assert!(r.ok && r.message.contains("Dokumente: 2 Befunde: ") && r.message.ends_with("; Blatt 103: Feld «Blatttitel» im Schriftfeld ist leer."), "{}", r.message);
        let listed = w.doc.designation_check(None);
        assert_eq!(listed.documents.iter().map(|f| (f.rule.as_str(), f.page)).collect::<Vec<_>>(), vec![("Schriftfeld unvollständig", 1), ("Schriftfeld", 103)]);
        // devices: a tag twice and a pin twice
        let m = w.doc.model(102).unwrap();
        let pin = m.devices.iter().find(|d| d.tag().trim() == "-102Q2").expect("the contactor").pins[1].id;
        edit(w, 102, |sheet| Edit::SetPinName { sheet, pin, name: "1".into() });
        let r = exec(w, "check.devices");
        assert_eq!(r.message, "Geräte: 5 Befunde (0 Fehler, 5 Warnungen).", "four loose parts of the sample and the pin");
        // texts: a wrong cross reference, listed as the window shows it
        let devs = w.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::Break && p.master.and_then(|m| devs.placement(m)).is_some_and(|m| !m.location.is_empty())).expect("a paired break point");
        let page = b.page;
        let device = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(b.id)).expect("its symbol").symbol;
        edit(w, page, |sheet| Edit::SetDeviceText { sheet, device, field: Field::Location, text: "/9.9".into() });
        // (an EWF project follows a stale reference up before the next command, so the list is read at once)
        let listed = w.doc.chan_check().expect("checked").items;
        assert_eq!(listed.iter().map(|f| (f.rule.as_str(), f.page)).collect::<Vec<_>>(), vec![("Querverweis", 101)]);
        // connections: two potentials on one net
        break_named(w, 104, [380.0, 784.0], "L1");
        break_named(w, 104, [380.0, 784.0], "N");
        let r = exec(w, "check.connections");
        assert!(r.message.starts_with("Verbindungen geprüft: 1 Fehler"), "{}", r.message);
    }
}

#[test]
fn the_sample_has_none_of_the_new_findings_on_either_store() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rules-sample");
    let new = [
        RuleId::ConnColourPotential,
        RuleId::DocOrder,
        RuleId::DocKindMissing,
        RuleId::DocTitleField,
        RuleId::RefPlaceWrong,
        RuleId::RefMirrorWrong,
        RuleId::DevTagTwice,
        RuleId::DevContactNoCoil,
        RuleId::DevChannelTwice,
        RuleId::DevShownTwice,
        RuleId::ConnPotentialClash,
    ];
    for w in [&mut ewf, &mut k] {
        for group in Group::ALL {
            let Ok(r) = w.doc.run_group(group) else { continue };
            let wrong: Vec<_> = r.findings.iter().filter(|f| new.contains(&f.rule)).map(|f| format!("{:?} {}", f.rule, f.text)).collect();
            assert!(wrong.is_empty(), "{group:?}: {wrong:?}");
        }
    }
}
