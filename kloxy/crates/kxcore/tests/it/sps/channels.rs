//! The edits of PLC channels (texts of a row or box, linking a box with a row) give the same register and the same
//! sheets on an EWF project and on its kloxy copy, with undo and redo.

use super::station::{open_sample, put_on};
use kxcore::{exec, exec_arg, Workspace};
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

/// A step: what it is, the sheet it is applied on, and how to make its edit.
type Step = (&'static str, i64, Box<dyn Fn(&Workspace) -> Box<dyn FnOnce(kxmodel::SheetId) -> Edit>>);

fn element(w: &Workspace, page: i64, p: PlacementId) -> kxmodel::ElementId {
    let m = w.doc.model(page).expect("model");
    m.devices.iter().chain(&m.locked_devices).find(|d| d.placement == Some(p)).map(|d| d.symbol).expect("on the sheet")
}

fn apply(w: &mut Workspace, page: i64, edit: impl FnOnce(kxmodel::SheetId) -> Edit) {
    let r = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, edit).map(|_| ()));
    assert!(r.is_ok(), "{:?}", r.err());
}

#[test]
fn channel_texts_and_links_are_the_same_on_both_stores_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, p, _firm, page, form) = open_sample("channels");
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut ewf, page, &cpu, 300.0, 600.0);
    assert!(exec_arg(&mut ewf, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let one = kxsdk::library::plc::BOX_ONE;
    let (b1, b2) = (put_on(&mut ewf, page, one, 800.0, 400.0), put_on(&mut ewf, page, one, 800.0, 200.0));
    // the first box shows channel E0 as the command links it
    {
        let m = ewf.doc.model(page).unwrap();
        let sym = m.devices.iter().find(|d| d.placement == Some(b1)).unwrap().symbol;
        ewf.select_ids(page, [sym]);
    }
    assert!(exec_arg(&mut ewf, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    assert!(exec(&mut ewf, "file.save").ok);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    let pages = [page, 990];
    let start = channels(&ewf, &pages);
    assert_eq!(start, channels(&k, &pages), "the copy starts the same");
    let devs = ewf.doc.devices();
    let rows: Vec<PlacementId> = devs.placements().iter().filter(|x| x.class == Class::PlcModule && x.role == Role::LinkedPart && x.card.is_some()).map(|x| x.id).collect();
    let (e0, e1) = (rows[0], rows[1]);
    assert_eq!(devs.placement(b1).and_then(|x| x.master), Some(e0));

    let steps: Vec<Step> = vec![
        (
            "a data point on a row",
            990,
            Box::new(move |w| {
                let view = element(w, 990, e1);
                Box::new(move |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Text(1), text: "L01.VE21.SM01".into() })
            }),
        ),
        (
            "the function on a box shows on its row",
            page,
            Box::new(move |w| {
                let view = element(w, page, b1);
                Box::new(move |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Text(3), text: "Stoerung".into() })
            }),
        ),
        (
            "a new address on a row shows on its box",
            990,
            Box::new(move |w| {
                let view = element(w, 990, e0);
                Box::new(move |sheet| Edit::SetDeviceText { sheet, device: view, field: Field::Desc, text: "AS1.Slot03.DI00".into() })
            }),
        ),
        (
            "a box takes a row",
            page,
            Box::new(move |w| {
                let view = element(w, page, b2);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: Some(e1) })
            }),
        ),
        (
            "a box takes a row that has another box",
            page,
            Box::new(move |w| {
                let view = element(w, page, b2);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: Some(e0) })
            }),
        ),
        (
            "a row lets go of its box",
            990,
            Box::new(move |w| {
                let view = element(w, 990, e0);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: None })
            }),
        ),
        (
            "a box takes the freed row",
            page,
            Box::new(move |w| {
                let view = element(w, page, b1);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: Some(e0) })
            }),
        ),
        (
            "a box lets go",
            page,
            Box::new(move |w| {
                let view = element(w, page, b1);
                Box::new(move |sheet| Edit::LinkChannel { sheet, view, row: None })
            }),
        ),
    ];
    let mut states = vec![start];
    for (what, at, make) in &steps {
        for w in [&mut ewf, &mut k] {
            let edit = make(w);
            apply(w, *at, edit);
        }
        let (a, b) = (channels(&ewf, &pages), channels(&k, &pages));
        assert_eq!(a, b, "after {what}");
        assert_ne!(Some(&a), states.last(), "{what} changed something");
        states.push(a);
    }
    // undo takes the steps back one by one, redo brings them again
    for back in (0..steps.len()).rev() {
        assert!(ewf.undo() && k.undo(), "undo of {}", steps[back].0);
        assert_eq!(channels(&ewf, &pages), states[back], "ewf after undoing {}", steps[back].0);
        assert_eq!(channels(&k, &pages), states[back], "kloxy after undoing {}", steps[back].0);
    }
    for (n, (what, ..)) in steps.iter().enumerate() {
        assert!(ewf.redo() && k.redo(), "redo of {what}");
        assert_eq!(channels(&ewf, &pages), states[n + 1], "ewf after redoing {what}");
        assert_eq!(channels(&k, &pages), states[n + 1], "kloxy after redoing {what}");
    }
}
