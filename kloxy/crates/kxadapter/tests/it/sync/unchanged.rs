//! A project that was not changed syncs without a single operation, and a sheet the edit did not touch keeps its bytes.

use super::rig::{bytes, Rig, PAGE};
use kxmodel::edit::{Book, Edit, Store};
use kxsdk::api::sync::{differences, Counts, DifferenceKind};

#[test]
fn an_unchanged_kloxy_project_syncs_into_its_ewf_original_without_an_operation() {
    let mut r = Rig::up("same-up");
    let before = bytes(&mut r.t);
    let report = r.sync();
    assert_eq!(report.counts, Counts::default());
    assert!(report.touched.is_empty());
    assert_eq!(bytes(&mut r.t), before, "every sheet keeps its bytes");
}

#[test]
fn an_unchanged_ewf_project_syncs_into_its_kloxy_copy_without_an_operation() {
    let mut r = Rig::down("same-down");
    let report = r.sync();
    assert_eq!(report.counts, Counts::default());
    assert!(report.touched.is_empty());
}

#[test]
fn only_the_sheet_that_was_edited_is_touched_and_the_others_keep_their_bytes() {
    let mut r = Rig::up("untouched");
    let before = bytes(&mut r.t);
    let sheet = r.sheet(PAGE);
    let o = kxmodel::edit::Store::sheet(&r.a, sheet).unwrap().header.frame;
    let at = [(o[0] + 40.0).round(), (o[1] + 40.0).round()];
    r.step(Edit::AddText { sheet, at, text: "nur dieses Blatt".into(), size: 3.5 });
    let report = r.sync();
    assert_eq!(report.touched.len(), 1, "one sheet touched: {:?}", report.touched);
    assert_eq!(report.counts.created, 1);
    let after = bytes(&mut r.t);
    for ((page, x), (_, y)) in before.iter().zip(&after) {
        assert_eq!(*page == PAGE, x != y, "sheet {page}: changed exactly when it is the edited one");
    }
}

#[test]
fn what_differs_is_named_before_the_sync_and_gone_after_it() {
    let mut r = Rig::up("named");
    let sheet = r.sheet(PAGE);
    let m = Store::sheet(&r.a, sheet).unwrap();
    let dev = m.devices.iter().find(|d| d.placement.is_some()).expect("a device").id;
    let at = [m.header.frame[0] + 100.0, m.header.frame[1] + 100.0];
    r.step(Edit::Delete { sheet, ids: vec![dev] });
    r.step(Edit::AddText { sheet, at, text: "neu".into(), size: 3.5 });
    let kinds: std::collections::BTreeSet<String> = differences(&mut r.a, &mut r.t, &r.map).iter().map(|d| format!("{:?}", d.kind)).collect();
    // the device only the target has, the text only the source has, the views that lost their main symbol
    assert_eq!(kinds, ["Extra", "Master", "Missing"].map(String::from).into());
    assert_eq!(differences(&mut r.direct, &mut r.t, &r.map).len(), differences(&mut r.a, &mut r.t, &r.map).len());
    r.sync();
    assert!(differences(&mut r.a, &mut r.t, &r.map).is_empty());
}

#[test]
fn an_attribute_the_ewf_original_cannot_keep_is_listed_and_the_rest_is_synced() {
    let mut r = Rig::up("attribute");
    let sheet = r.sheet(PAGE);
    let at = [Store::sheet(&r.a, sheet).unwrap().header.frame[0] + 100.0, 100.0];
    r.step(Edit::AddText { sheet, at, text: "daneben".into(), size: 3.5 });
    // a terminal kind the person set in the kloxy project
    let p = r.a.folder.data.placements.iter_mut().find(|p| p.terminal.is_some()).expect("a terminal");
    p.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    let report = r.run();
    assert!(report.refused.is_empty());
    assert_eq!(report.counts.created, 1, "the text is synced");
    let kinds: Vec<DifferenceKind> = report.remaining.iter().map(|d| d.kind).collect();
    assert_eq!(kinds, vec![DifferenceKind::Attribute], "{:?}", report.remaining);
    assert!(!report.is_exact());
}

#[test]
fn without_a_map_the_sheets_pair_by_number_and_the_elements_are_made_again() {
    let mut r = Rig::up("nomap");
    r.map = kxsdk::api::sync::IdMap::default();
    let report = r.run();
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(report.counts.deleted >= 1 && report.counts.created >= 100, "{:?}", report.counts);
    assert_eq!(r.map.sheets.len(), r.a.sheets().len(), "every sheet is paired now");
    // terminals without a main symbol in the source are hung on the nearest one when they are placed: no operation
    // takes them off again
    let kinds: Vec<DifferenceKind> = report.remaining.iter().map(|d| d.kind).collect();
    assert_eq!(kinds, vec![DifferenceKind::Master; 4], "{:?}", report.remaining);
}
