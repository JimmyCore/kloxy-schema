//! The fix blocks: each repairs the findings of its rules as a proposal that changes nothing until it is applied, in one
//! undo step, on the EWF project and on its kloxy copy.

use super::norm::pair;
use kxcore::fixes::{fix_cmd, FixBlock};
use kxcore::{exec, Workspace};
use kxmodel::edit::{Edit, HeadData, SheetEdit, Splice, Symbol};
use kxmodel::norm::{Finding, RuleId};
use kxmodel::wirelist::color_name;
use kxmodel::{CoreColor, ElementId, Field, Role};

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

/// A break point named `name` at the end of a conductor.
fn break_named(w: &mut Workspace, page: i64, at: [f64; 2], name: &str) {
    let new = edit(w, page, |sheet| Edit::Place { sheet, symbol: Symbol::Named("ET6003".into()), at, tag: None, turn: vec![], splice: Splice::default() });
    let pin = w.doc.model(page).unwrap().devices.iter().find(|d| new.contains(&d.symbol)).expect("the break").pins[0].id;
    edit(w, page, |sheet| Edit::SetPinName { sheet, pin, name: name.into() });
}

fn cable_named(w: &Workspace, tag: &str) -> kxmodel::CableId {
    w.doc.devices().cables().iter().find(|c| c.tag.trim().trim_start_matches('-') == tag).map(|c| c.id).expect("the cable")
}

#[test]
fn a_core_with_the_wrong_colour_gets_the_colour_of_its_potential_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-core");
    for w in [&mut ewf, &mut k] {
        break_named(w, 104, [380.0, 784.0], "L1");
        let cable = cable_named(w, "104W2");
        assert_eq!(w.doc.set_core_colour(104, cable, "1", Some(CoreColor::Blue)), Ok(true));
        repaired_in_one_step(w, RuleId::ConnColourPotential, FixBlock::Colours);
        assert_eq!(w.doc.core_overrides().get("-104W2:1").map(String::as_str), Some(color_name(CoreColor::Brown)), "L1 is brown");
    }
}

#[test]
fn a_conductor_and_a_core_with_the_wrong_colour_are_one_undo_step_on_a_kloxy_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-colour");
    // EWF keeps no colour at a conductor: nothing to set there, nothing to repair
    let refused = colour_l1_conductor(&mut ewf, CoreColor::Blue).expect_err("EWF refuses");
    assert!(refused.contains("Leiterfarbe"), "{refused}");
    assert!(fix_cmd(&mut ewf, FixBlock::Colours, None).message.contains("nichts zu korrigieren"));

    assert!(of(&mut k, RuleId::ConnColourPotential).is_empty());
    break_named(&mut k, 104, [380.0, 784.0], "L1");
    let cable = cable_named(&k, "104W2");
    assert_eq!(k.doc.set_core_colour(104, cable, "1", Some(CoreColor::Blue)), Ok(true));
    let piece = colour_l1_conductor(&mut k, CoreColor::Blue).expect("kloxy keeps it");
    assert_eq!(of(&mut k, RuleId::ConnColourPotential).len(), 2, "the conductor and the core");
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
fn an_empty_project_text_is_filled_from_the_project_data_together_with_the_sheet_title() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, _k, _p) = pair("fix-text");
    // the project data keep the text, the head of the project lost it, and a sheet lost its title as well
    let kept = ewf.doc.ensure_kp().expect("project data").attributes[0].value.clone();
    assert!(!kept.trim().is_empty());
    ewf.doc.session.as_mut().unwrap().set_project_header(0, "").expect("emptied");
    let id = ewf.doc.sheet_id(103).expect("sheet 103");
    let head = ewf.doc.book().unwrap().head(id).unwrap();
    sheet_edit(&mut ewf, 103, SheetEdit::SetHead { sheet: id, head: HeadData { title: String::new(), ..head } });
    assert!(of(&mut ewf, RuleId::DocTitleField).len() > 2, "the text on every sheet and the title");
    repaired_in_one_step(&mut ewf, RuleId::DocTitleField, FixBlock::TitleBlock);
    assert_eq!(ewf.doc.session.as_ref().unwrap().project_header()[0], kept);
}

#[test]
fn a_project_text_nothing_knows_stays_empty_and_is_listed() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (_ewf, mut k, _p) = pair("fix-unknown");
    let mut texts = k.doc.kloxy.as_ref().unwrap().project_texts().clone();
    texts[0].clear();
    k.doc.edit_kloxy(0, false, |p| p.set_project_texts(texts)).expect("emptied");
    let (found, undo) = (of(&mut k, RuleId::DocTitleField).len(), k.doc.can_undo());
    assert!(found > 0);
    let r = fix_cmd(&mut k, FixBlock::TitleBlock, None);
    assert!(r.message.contains("bleiben") && r.message.contains("noch kein Wert"), "{}", r.message);
    assert_eq!((of(&mut k, RuleId::DocTitleField).len(), k.doc.can_undo()), (found, undo), "nothing guessed, no step");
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

#[test]
fn a_cable_that_shares_its_tag_is_renumbered_like_a_device_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("fix-cable-tag");
    for w in [&mut ewf, &mut k] {
        // a kloxy project that numbers by path renames the second cable itself: with the rule off the tag stays
        w.doc.edit_kloxy(0, false, |k| Ok(k.set_path_rule_on(false))).ok();
        let cable = cable_named(w, "104W2");
        let symbol = w.doc.devices().placements_of_cable(cable).find(|p| p.role == Role::Main).map(|p| p.symbol.clone()).expect("the symbol of the cable");
        let other = w.doc.sheet_id(105).expect("sheet 105");
        sheet_edit(w, 105, SheetEdit::SetPlace { sheets: vec![other], plant: None, place: Some("XX".into()) });
        place(w, 105, &symbol, [500.0, 500.0], Some("-104W2"));
        sheet_edit(w, 105, SheetEdit::SetPlace { sheets: vec![other], plant: None, place: Some("TZ01".into()) });
        repaired_in_one_step(w, RuleId::DevTagTwice, FixBlock::Renumber);
        let tags: Vec<String> = w.doc.devices().cables().iter().map(|c| c.tag.clone()).collect();
        assert!(tags.contains(&"104W2".to_string()) && tags.len() == 3, "{tags:?}");
    }
}
