//! The fix blocks: each repairs the findings of its rules as a proposal that changes nothing until it is applied, in one
//! undo step, on the EWF project and on its kloxy copy.

use super::norm::pair;
use kxcore::fixes::{fix_cmd, FixBlock};
use kxcore::{exec, Workspace};
use kxmodel::edit::{Edit, HeadData, SheetEdit, Splice, Symbol};
use kxmodel::norm::{Finding, RuleId};
use kxmodel::{CoreColor, ElementId, Field};

/// The findings of `rule`, whatever group runs them.
fn of(w: &mut Workspace, rule: RuleId) -> Vec<Finding> {
    w.doc.run_group(rule.rule().group).unwrap_or_else(|e| panic!("{:?}: {e}", rule.rule().group)).findings.into_iter().filter(|f| f.rule == rule).collect()
}

fn edit(w: &mut Workspace, page: i64, make: impl FnOnce(kxmodel::SheetId) -> Edit) -> Vec<ElementId> {
    w.doc.edit(page, |s| kxsdk::ops::apply(s, page, make)).unwrap_or_else(|e| panic!("edit on sheet {page}: {e:?}")).value.new
}

fn sheet_edit(w: &mut Workspace, page: i64, e: SheetEdit) {
    w.doc.edit(page, |s| s.apply_sheet(&e).map(|_| ())).unwrap_or_else(|e| panic!("sheet edit: {e:?}"));
}

fn place(w: &mut Workspace, page: i64, symbol: &str, at: [f64; 2], tag: Option<&str>) {
    edit(w, page, |sheet| Edit::Place { sheet, symbol: Symbol::Named(symbol.into()), at, tag: tag.map(String::from), turn: vec![], splice: Splice::default() });
}

/// The block in a proposal: the preview lists what it would do and changes nothing, applying repairs the findings in
/// one undo step, and undoing that one step brings the findings back.
///
/// The block runs itself, not through `exec`: a command follows cross references and contact mirrors after it, which would
/// repair the faults of these tests on its own.
fn repaired_in_one_step(w: &mut Workspace, rule: RuleId, block: FixBlock) {
    let before = of(w, rule);
    assert!(!before.is_empty(), "{rule:?} has something to repair");
    let (dirty, undo) = (w.flags().dirty, w.doc.can_undo());
    let preview = fix_cmd(w, block, Some("vorschau"));
    assert!(preview.ok && preview.message.contains("würde ändern"), "{}", preview.message);
    assert_eq!((of(w, rule).len(), w.flags().dirty, w.doc.can_undo()), (before.len(), dirty, undo), "the proposal changes nothing");

    let applied = fix_cmd(w, block, None);
    assert!(applied.ok && applied.message.contains("ein Rückgängig-Schritt"), "{}", applied.message);
    assert!(of(w, rule).is_empty(), "{rule:?} is green after the fix: {:?}", of(w, rule));

    assert!(w.undo());
    assert_eq!(of(w, rule).len(), before.len(), "one undo step brings the findings of {rule:?} back");
    assert!(w.redo());
    assert!(of(w, rule).is_empty(), "redo repairs again");
}

#[test]
fn a_tag_two_devices_share_is_renumbered_for_the_later_one() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-tag");
    for w in [&mut ewf, &mut k] {
        let other = w.doc.sheet_id(105).expect("sheet 105");
        sheet_edit(w, 105, SheetEdit::SetPlace { sheets: vec![other], plant: None, place: Some("XX".into()) });
        place(w, 102, "ET1002", [1400.0, 500.0], Some("-K99"));
        place(w, 105, "ET1002", [500.0, 500.0], Some("-K99"));
        sheet_edit(w, 105, SheetEdit::SetPlace { sheets: vec![other], plant: None, place: Some("TZ01".into()) });
        repaired_in_one_step(w, RuleId::DevTagTwice, FixBlock::Renumber);
    }
}

/// Sets the colour of the first conductor on L1 of sheet 102 (kloxy only); gives its first piece.
fn colour_l1_conductor(w: &mut Workspace, color: CoreColor) -> Result<ElementId, String> {
    let m = w.doc.model(102).unwrap();
    let c = m.conductors.iter().find(|c| m.nets.get(c.net).and_then(|n| n.potential.as_ref()).is_some_and(|p| p.name.value.trim() == "L1")).expect("a conductor on L1");
    let (piece, sheet) = (c.wires[0], w.doc.sheet_id(102).unwrap());
    w.doc.edit(102, |s| kxsdk::ops::apply(s, 102, |_| Edit::SetConductorColor { sheet, conductor: piece, color: Some(color) }).map(|_| ())).map_err(|e| format!("{e:?}"))?;
    Ok(piece)
}

#[test]
fn a_conductor_with_the_wrong_colour_gets_the_colour_of_its_potential() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-colour");
    // EWF keeps no colour at a conductor: nothing to set there, nothing to repair
    let refused = colour_l1_conductor(&mut ewf, CoreColor::Blue).expect_err("EWF refuses");
    assert!(refused.contains("keine Farbe am Leiter"), "{refused}");
    assert!(fix_cmd(&mut ewf, FixBlock::Colours, None).message.contains("nichts zu korrigieren"));

    assert!(of(&mut k, RuleId::ConnColourPotential).is_empty());
    let piece = colour_l1_conductor(&mut k, CoreColor::Blue).expect("kloxy keeps it");
    repaired_in_one_step(&mut k, RuleId::ConnColourPotential, FixBlock::Colours);
    let m = k.doc.model(102).unwrap();
    let c = m.conductor_of(piece).expect("the conductor");
    assert_eq!(c.attrs.color.as_ref().map(|x| x.value), Some(CoreColor::Brown), "L1 is brown");
}

#[test]
fn an_empty_sheet_title_is_filled_with_the_name_of_the_document_kind() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-title");
    for w in [&mut ewf, &mut k] {
        let id = w.doc.sheet_id(103).expect("sheet 103");
        let head = w.doc.book().unwrap().head(id).unwrap();
        sheet_edit(w, 103, SheetEdit::SetHead { sheet: id, head: HeadData { title: String::new(), ..head } });
        repaired_in_one_step(w, RuleId::DocTitleField, FixBlock::TitleBlock);
        let head = w.doc.book().unwrap().head(id).unwrap();
        assert_eq!(head.title, "Stromlaufplan");
    }
}

#[test]
fn a_cross_reference_that_shows_the_wrong_place_is_set_to_the_register() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-xref");
    for w in [&mut ewf, &mut k] {
        let devs = w.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::Break && p.master.and_then(|m| devs.placement(m)).is_some_and(|m| !m.location.is_empty())).expect("a paired break point");
        let device = w.doc.model(b.page).unwrap().devices.iter().find(|d| d.placement == Some(b.id)).expect("its symbol").symbol;
        edit(w, b.page, |sheet| Edit::SetDeviceText { sheet, device, field: Field::Location, text: "/9.9".into() });
    }
    for w in [&mut ewf, &mut k] {
        repaired_in_one_step(w, RuleId::RefPlaceWrong, FixBlock::References);
    }
}

#[test]
fn a_contact_mirror_that_shows_the_wrong_contact_is_set_to_the_register() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-mirror");
    let symbol = ewf.doc.book.search("schütz -11", false, 3).first().expect("a contactor symbol").id.clone();
    for w in [&mut ewf, &mut k] {
        // a contactor with a contact on another sheet, whose mirror shows something else
        place(w, 102, &symbol, [1400.0, 500.0], Some("-K50"));
        let tag = w.doc.model(102).unwrap().devices.iter().find(|d| d.text(&Field::Source).is_some()).map(|d| d.tag().trim().to_string()).expect("a coil with a mirror");
        place(w, 103, "ET1002", [1400.0, 500.0], Some(&tag));
        let m = w.doc.model(102).unwrap();
        let slot = m.devices.iter().find(|d| d.text(&Field::Source).is_some()).and_then(|d| d.texts.iter().rfind(|t| t.field == Field::Source)).map(|t| t.id).expect("the mirror line");
        edit(w, 102, |sheet| Edit::SetText { sheet, text: slot, to: "/9.9".into() });
    }
    for w in [&mut ewf, &mut k] {
        repaired_in_one_step(w, RuleId::RefMirrorWrong, FixBlock::References);
    }
}

#[test]
fn on_the_sample_no_block_has_anything_to_repair_and_makes_no_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-sample");
    for w in [&mut ewf, &mut k] {
        for block in FixBlock::ALL {
            let undo = w.doc.can_undo();
            let r = exec(w, block.command());
            assert!(r.ok && r.message.contains("nichts zu korrigieren"), "{}: {}", block.command(), r.message);
            assert_eq!(w.doc.can_undo(), undo, "{} leaves no step", block.command());
            assert!(w.doc.fix_proposal(block).unwrap().steps.is_empty());
        }
    }
}
