//! Plugging cards into stations and planning where a placed card goes.

use kxplant::plc::drawn::takes;
use kxplant::plc::plug::{plan_plug, plug, plug_auto, station_errors, PLUG_CHECKS};
use kxplant::plc::texts::{card_texts, channel_texts};
use kxplc::{Catalog, Placed, PlcProject, Station};

fn pcd3(id: u32, tag: &str) -> Station {
    Station { id, tag: tag.into(), family: "saia.pcd3".into(), head: "PCD3.M5540".into(), ..Default::default() }
}

fn project(stations: Vec<Station>) -> PlcProject {
    PlcProject { stations }
}

#[test]
fn plug_takes_the_first_free_slot_and_rejects_a_used_one() {
    let cat = Catalog::bundled();
    let mut p = project(vec![pcd3(1, "-A1")]);
    let (slot, msg) = plug(cat, &mut p, 1, "PCD3.E110", None, "", false).unwrap();
    assert!(msg.contains("PCD3.E110"), "{msg}");
    let (next, _) = plug(cat, &mut p, 1, "PCD3.E110", None, "", false).unwrap();
    assert_ne!(slot, next);
    let err = plug(cat, &mut p, 1, "PCD3.E110", Some(slot), "", false).unwrap_err();
    assert!(err.contains("belegt"), "{err}");
    assert!(plug(cat, &mut p, 1, "GIBT.ES.NICHT", None, "", false).unwrap_err().contains("nicht bekannt"));
    assert!(plug(cat, &mut p, 9, "PCD3.E110", None, "", false).is_err(), "unknown station");
    assert!(station_errors(cat, &p, 1, &PLUG_CHECKS).is_empty());
}

#[test]
fn plug_auto_adds_a_module_holder_when_the_station_is_full() {
    let cat = Catalog::bundled();
    let mut p = project(vec![pcd3(1, "-A1")]);
    let mut added = None;
    for _ in 0..40 {
        let (_, holder) = plug_auto(cat, &mut p, 1, "PCD3.E110").unwrap();
        if holder.is_some() {
            added = holder;
            break;
        }
    }
    let holder = added.expect("a full station gets a module holder");
    assert!(p.station(1).unwrap().holders.contains(&holder));
}

#[test]
fn plan_plug_never_creates_a_plc_and_checks_on_a_copy() {
    let cat = Catalog::bundled();
    let empty = project(vec![]);
    assert!(plan_plug(cat, &empty, "PCD3.E110", None).unwrap_err().contains("Keine passende SPS"));
    assert!(plan_plug(cat, &empty, "PCD3.M5540", None).is_err(), "a CPU is no card");
    let p = project(vec![pcd3(1, "-A1"), pcd3(2, "-A2")]);
    let (st, msg) = plan_plug(cat, &p, "PCD3.E110", Some(2)).unwrap();
    assert_eq!(st, Some(2));
    assert!(msg.contains("-A2"), "{msg}");
    assert!(p.station(2).unwrap().modules.is_empty(), "planning plugs nothing");
}

#[test]
fn takes_accepts_the_family_and_the_io_it_takes_over() {
    let cat = Catalog::bundled();
    let m3 = cat.get("PCD3.E110").unwrap();
    assert!(takes(&pcd3(1, "-A1"), m3));
    let pcd1 = Station { family: "saia.pcd1".into(), ..pcd3(1, "-A1") };
    assert!(!takes(&pcd1, m3));
    let m2 = cat.get("PCD2.W340").unwrap();
    assert!(takes(&pcd1, m2), "PCD1 takes PCD2 modules");
}

#[test]
fn card_and_channel_texts_show_slot_address_and_use() {
    let cat = Catalog::bundled();
    let mut st = pcd3(1, "-A1");
    st.modules.push(Placed { slot: 0, typ: "PCD3.E110".into(), ..Default::default() });
    let m = cat.get("PCD3.E110").unwrap();
    let (head, _) = card_texts(cat, &st, 0, m);
    assert!(head.starts_with("Stpl. 0"), "{head}");
    let ch = &m.channels[0];
    st.uses.push(kxplc::ChannelUse { slot: 0, channel: ch.name.clone(), dp: "L01.TF21.X01".into(), text: "Aussentemperatur".into(), ..Default::default() });
    let [_, addr, dp, text] = channel_texts(cat, &st, 0, ch);
    assert!(addr.starts_with("Adr "), "{addr}");
    assert_eq!(dp, "L01.TF21.X01");
    assert_eq!(text, "Aussentemperatur");
}
