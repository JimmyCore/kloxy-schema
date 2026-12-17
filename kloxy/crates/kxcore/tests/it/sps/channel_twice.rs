//! A channel of a PLC card taken twice is a finding of the catalogue.

use super::station::{element_of, native, open_sample, put_cpu};
use kxcore::{exec_arg, Workspace};
use kxmodel::edit::Edit;
use kxmodel::norm::{Finding, Group, RuleId};
use kxmodel::{Field, PlacementId};

fn twice(w: &mut Workspace) -> Vec<Finding> {
    w.doc.run_group(Group::Devices).expect("checked").findings.into_iter().filter(|f| f.rule == RuleId::DevChannelTwice).collect()
}

#[test]
fn two_channel_rows_with_one_address_are_a_channel_taken_twice() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, page, form) = open_sample("channel-twice");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    assert!(twice(&mut w).is_empty(), "a card with its own address on every channel has none");
    // the second row takes the address of the first
    let rows: Vec<PlacementId> = native(&w).cards[0].channels.iter().map(|c| c.row).collect();
    let address = native(&w).cards[0].channels[0].address.clone();
    assert!(!address.is_empty());
    let view = element_of(&w, 990, rows[1]);
    let r = w.doc.edit(990, |s| kxsdk::api::ops::apply(s, 990, |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Desc, text: address.clone() }).map(|_| ()));
    assert!(r.is_ok(), "{:?}", r.err());
    let found = twice(&mut w);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].page, found[0].text.as_str()), (990, format!("Kanal {address} ist mehrfach belegt (Blatt 990).").as_str()));
    assert_eq!(found[0].objs.len(), 2, "both rows are named");
}
