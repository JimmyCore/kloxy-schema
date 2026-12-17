//! The edits of PLC channels (texts of a row or box, linking a box with a row) change the register and the sheets the
//! same way from both sides, with undo and redo.

use super::station::{element_of, open_sample, put_cpu, put_on, select_placement};
use kxcore::{exec_arg, Workspace};
use kxmodel::edit::Edit;
use kxmodel::{Class, Field, PlacementId, Role};

/// What the register says of every channel row and box, and what its views show on the sheets.
pub(super) type Channels = Vec<(PlacementId, Option<kxmodel::DeviceId>, Option<PlacementId>, Option<PlacementId>, Vec<(u8, String)>, Vec<String>, String, String)>;

/// What the views of the channels show: placement, symbol, and the texts by field.
pub(super) type Shown = Vec<(i64, String, Vec<(String, String)>)>;

pub(super) fn channels(w: &Workspace, pages: &[i64]) -> (Channels, Shown) {
    let devs = w.doc.devices();
    let is_channel = |p: &&kxmodel::PlacementInfo| p.class == Class::PlcChannel || (p.class == Class::PlcModule && p.role == Role::LinkedPart);
    let reg = devs
        .placements()
        .iter()
        .filter(is_channel)
        .map(|p| {
            let address = p.channel.as_ref().and_then(|c| c.address.as_ref()).map(|a| a.value.clone()).unwrap_or_default();
            let class = p.channel.as_ref().and_then(|c| c.class.as_ref()).map(|c| c.value.code().to_string()).unwrap_or_default();
            (p.id, p.device, p.master, p.card, p.texts.clone(), p.pins.clone(), address, class)
        })
        .collect();
    let mut shown = Vec::new();
    for page in pages {
        // a sheet that is not there (yet) shows nothing
        if let Some(m) = w.doc.model(*page) {
            for g in m.devices.iter().chain(&m.locked_devices).filter(|g| g.placement.is_some_and(|p| devs.placement(p).is_some_and(|i| is_channel(&i)))) {
                let texts = g.texts.iter().map(|t| (format!("{:?}", t.field), t.text.trim().to_string())).collect();
                shown.push((g.placement.unwrap().as_i64(), g.symbol_name.clone(), texts));
            }
        }
    }
    shown.sort();
    (reg, shown)
}

fn apply(w: &mut Workspace, page: i64, edit: impl FnOnce(kxmodel::SheetId) -> Edit) {
    let r = w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, edit).map(|_| ()));
    assert!(r.is_ok(), "{:?}", r.err());
}

#[test]
fn channel_texts_and_links_follow_each_other_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, page, form) = open_sample("channels");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let one = kxsdk::api::library::plc::BOX_ONE;
    let (b1, b2) = (put_on(&mut w, page, one, 800.0, 400.0), put_on(&mut w, page, one, 800.0, 200.0));
    // the first box shows channel E0 as the command links it
    select_placement(&mut w, page, b1);
    assert!(exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    let pages = [page, 990];
    let start = channels(&w, &pages);
    let devs = w.doc.devices();
    let rows: Vec<PlacementId> = devs.placements().iter().filter(|x| x.class == Class::PlcModule && x.role == Role::LinkedPart && x.card.is_some()).map(|x| x.id).collect();
    let (e0, e1) = (rows[0], rows[1]);
    assert_eq!(devs.placement(b1).and_then(|x| x.master), Some(e0));

    // what a step must have done: the texts and links of the rows and boxes as the register reads them
    type Check = Box<dyn Fn(&Workspace)>;
    type Maker = Box<dyn Fn(&Workspace) -> Box<dyn FnOnce(kxmodel::SheetId) -> Edit>>;
    type Step = (&'static str, i64, Maker, Check);
    let master = move |w: &Workspace, p: PlacementId| w.doc.devices().placement(p).and_then(|x| x.master);
    let text = move |w: &Workspace, p: PlacementId, n: u8| w.doc.devices().placement(p).map(|x| x.text(n).trim().to_string()).unwrap_or_default();
    let address = move |w: &Workspace, p: PlacementId| channels(w, &[page, 990]).0.into_iter().find(|c| c.0 == p).map(|c| c.6).unwrap_or_default();
    let steps: Vec<Step> = vec![
        (
            "a data point on a row",
            990,
            Box::new(move |w| {
                let view = element_of(w, 990, e1);
                Box::new(move |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Text(1), text: "L01.VE21.SM01".into() })
            }),
            Box::new(move |w| assert_eq!(text(w, e1, 1), "L01.VE21.SM01")),
        ),
        (
            "the function on a box shows on its row",
            page,
            Box::new(move |w| {
                let view = element_of(w, page, b1);
                Box::new(move |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Text(3), text: "Stoerung".into() })
            }),
            Box::new(move |w| assert_eq!((text(w, e0, 3), text(w, b1, 3)), ("Stoerung".into(), "Stoerung".into()))),
        ),
        (
            "a new address on a row shows on its box",
            990,
            Box::new(move |w| {
                let view = element_of(w, 990, e0);
                Box::new(move |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Desc, text: "AS1.Slot03.DI00".into() })
            }),
            Box::new(move |w| assert_eq!((address(w, e0), address(w, b1)), ("AS1.Slot03.DI00".into(), "AS1.Slot03.DI00".into()))),
        ),
        (
            "a box takes a row",
            page,
            Box::new(move |w| {
                let view = element_of(w, page, b2);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: Some(e1) })
            }),
            Box::new(move |w| assert_eq!((master(w, b2), master(w, e1)), (Some(e1), Some(b2)))),
        ),
        (
            "a box takes a row that has another box",
            page,
            Box::new(move |w| {
                let view = element_of(w, page, b2);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: Some(e0) })
            }),
            Box::new(move |w| assert_eq!((master(w, b2), master(w, e0), master(w, b1)), (Some(e0), Some(b2), None), "the first box is let go")),
        ),
        (
            "a row lets go of its box",
            990,
            Box::new(move |w| {
                let view = element_of(w, 990, e0);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: None })
            }),
            Box::new(move |w| assert_eq!((master(w, e0), master(w, b2)), (None, None))),
        ),
        (
            "a box takes the freed row",
            page,
            Box::new(move |w| {
                let view = element_of(w, page, b1);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: Some(e0) })
            }),
            Box::new(move |w| assert_eq!((master(w, b1), master(w, e0)), (Some(e0), Some(b1)))),
        ),
        (
            "a box lets go",
            page,
            Box::new(move |w| {
                let view = element_of(w, page, b1);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: None })
            }),
            Box::new(move |w| assert_eq!((master(w, b1), master(w, e0)), (None, None))),
        ),
    ];
    let mut states = vec![start];
    for (what, at, make, check) in &steps {
        let edit = make(&w);
        apply(&mut w, *at, edit);
        check(&w);
        let a = channels(&w, &pages);
        assert_ne!(Some(&a), states.last(), "{what} changed something");
        states.push(a);
    }
    // undo takes the steps back one by one, redo brings them again
    for back in (0..steps.len()).rev() {
        assert!(w.undo(), "undo of {}", steps[back].0);
        assert_eq!(channels(&w, &pages), states[back], "after undoing {}", steps[back].0);
    }
    for (n, (what, ..)) in steps.iter().enumerate() {
        assert!(w.redo(), "redo of {what}");
        assert_eq!(channels(&w, &pages), states[n + 1], "after redoing {what}");
    }
}
