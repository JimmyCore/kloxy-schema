//! A channel of a PLC card taken twice is a finding of the catalogue, the same on an EWF project and on its kloxy copy.

use super::station::{open_sample, put_on};
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::edit::Edit;
use kxmodel::norm::{Finding, Group, RuleId};
use kxmodel::{Class, Field, Role};

fn twice(w: &mut Workspace) -> Vec<Finding> {
    w.doc.run_group(Group::Devices).expect("checked").findings.into_iter().filter(|f| f.rule == RuleId::DevChannelTwice).collect()
}

#[test]
fn two_channel_rows_with_one_address_are_a_channel_taken_twice_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, p, _firm, page, form) = open_sample("channel-twice");
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut ewf, page, &cpu, 300.0, 600.0);
    assert!(exec_arg(&mut ewf, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    assert!(exec(&mut ewf, "file.save").ok);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    for w in [&mut ewf, &mut k] {
        assert!(twice(w).is_empty(), "a card with its own address on every channel has none");
    }
    // the second row takes the address of the first
    let rows: Vec<_> = {
        let devs = ewf.doc.devices();
        devs.placements()
            .iter()
            .filter(|x| x.class == Class::PlcModule && x.role == Role::LinkedPart && x.card.is_some())
            .map(|x| (x.id, x.channel.as_ref().and_then(|c| c.address.as_ref()).map(|a| a.value.clone()).unwrap_or_default()))
            .collect()
    };
    let ((_, address), (second, _)) = (rows[0].clone(), rows[1].clone());
    assert!(!address.is_empty());
    for w in [&mut ewf, &mut k] {
        let m = w.doc.model(990).expect("the card sheet");
        let view = m.devices.iter().chain(&m.locked_devices).find(|d| d.placement == Some(second)).map(|d| d.symbol).expect("the row on the sheet");
        let r = w.doc.edit(990, |s| kxsdk::ops::apply(s, 990, |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Desc, text: address.clone() }).map(|_| ()));
        assert!(r.is_ok(), "{:?}", r.err());
    }
    let (a, b) = (twice(&mut ewf), twice(&mut k));
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].page, a[0].text.as_str()), (990, format!("Kanal {address} ist mehrfach belegt (Blatt 990).").as_str()));
    assert_eq!(a[0].objs.len(), 2, "both rows are named");
    assert_eq!(b.iter().map(|f| (f.page, &f.text)).collect::<Vec<_>>(), a.iter().map(|f| (f.page, &f.text)).collect::<Vec<_>>());
}
