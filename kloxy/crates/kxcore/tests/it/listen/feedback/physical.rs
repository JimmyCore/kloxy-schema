//! Public handover drawings. Inputs use native symbol pins, independent of the comparison manifest.
use kxcore::Workspace;
use serde_json::{json, Value};
use std::collections::BTreeMap;
const PAGE: i64 = 989;
type Part = (&'static str, &'static str, &'static str, &'static [(&'static str, usize)]);
fn devices(family: &str) -> &'static [Part] {
    match family {
        "combined" => &[("-989X2", "A2.X1", "Ger_X", &[("spare", 0)])],
        "ventilation" => &[
            ("-989M1", "L30.fan", "Ger_M", &[("out", 0), ("command", 3)]),
            ("-989Y1", "L30.damper", "Ger_Y", &[("in", 0), ("out", 1)]),
            ("-989B1", "L30.supply", "Ger_B", &[("sensor", 1), ("value", 2)]),
            ("-989B2", "L30.return", "Ger_B", &[("value", 4), ("spare", 5)]),
            ("-989D1", "L30.plc", "Ger_D", &[("AI1", 2), ("feedback", 6)]),
        ],
        "cooling" => &[
            ("-989Q1", "K01.supply", "Ger_Q", &[("out", 0)]),
            ("-989Q2", "K01.return", "Ger_Q", &[("out", 1), ("sensor", 2)]),
            ("-989Q3", "K02.return", "Ger_Q", &[("out", 3)]),
            ("-989Y1", "K01.mixer", "Ger_Y", &[("A", 0), ("B", 1), ("service", 4)]),
            ("-989B1", "K01.sensor", "Ger_B", &[("in", 2)]),
        ],
        "heating" => &[
            ("-989K1", "H01.contact", "Ger_K", &[("14", 0), ("13", 2)]),
            ("-989K2", "H01.coil", "Ger_K", &[("A1", 0)]),
            ("-989M1", "H01.pump", "Ger_M", &[("feedback", 1), ("spare", 4)]),
            ("-989M2", "H01.neighbour", "Ger_M", &[("feedback", 5)]),
            ("-989D1", "H01.plc", "Ger_D", &[("DI1", 1), ("DO1", 2), ("fault", 3)]),
            ("-989P1", "H01.alarm", "Ger_P", &[("input", 3)]),
            ("-989F1", "H01.protection", "Ger_F", &[("aux", 6)]),
        ],
        _ => unreachable!(),
    }
}

pub(super) fn install(w: &mut Workspace, family: &str) {
    use kxsdk::api::ops;
    w.page_new(PAGE, "Prüfschaltung", &w.doc.structure_info().default_form).unwrap();
    let mut ports: BTreeMap<usize, Vec<_>> = BTreeMap::new();
    for (i, &(tag, role, group, pins)) in devices(family).iter().enumerate() {
        let x = 220. + 210. * i as f64;
        let at = [x, 220.];
        let pins = pins
            .iter()
            .map(|&(key, lane)| {
                let dy = 100. + 100. * lane as f64;
                ports.entry(lane).or_default().push([x, at[1] + dy]);
                (key, [0., dy])
            })
            .collect::<Vec<_>>();
        let mut def = crate::projekt::test_symbol(&format!("TEST{i:03}"), kxmodel::Role::Main, group, &pins);
        def.fields[2].field = kxmodel::Field::Type;
        let placed = w.doc.edit(PAGE, |s| ops::place(s, PAGE, &def, at, Some(tag))).unwrap().value;
        let device = w.doc.model(PAGE).unwrap().devices.iter().find(|d| placed.contains(&d.id)).unwrap().id;
        crate::projekt::apply_edit(w, PAGE, |sheet| kxmodel::edit::Edit::SetDeviceText { sheet, device, field: kxmodel::Field::Desc, text: role.to_owned() });
        crate::projekt::apply_edit(w, PAGE, |sheet| kxmodel::edit::Edit::SetArticle { sheet, device, article: format!("TEST-{role}") });
    }
    for lane in ports.values().filter(|p| p.len() == 2) {
        let pieces = [(lane[0], lane[1])];
        assert!(!w.doc.edit(PAGE, |s| Ok(ops::add_wires(s, PAGE, &pieces, None, false))).unwrap().value.is_empty());
    }
}
pub(super) fn observe(w: &Workspace, family: &str) -> Value {
    let model = w.doc.model(PAGE).unwrap();
    let mut roles = vec![];
    let mut devices_at = json!({});
    let mut nets = BTreeMap::<usize, Vec<String>>::new();
    let mut open = vec![];
    for &(tag, role, _, pins) in devices(family) {
        let mut found = model.devices.iter().filter(|d| d.text(&kxmodel::Field::Desc).is_some_and(|t| t.text == role));
        let d = found.next().unwrap_or_else(|| panic!("{tag}: {:?}", model.devices.iter().map(|d| d.tag()).collect::<Vec<_>>()));
        assert!(found.next().is_none());
        assert_eq!(d.pins.len(), pins.len());
        assert_eq!(d.article, format!("TEST-{role}"));
        devices_at[role] = json!([d.id.as_u32(), d.tag(), d.at, d.article]);
        roles.push(role);
        for &(name, _) in pins {
            let pin = d.pins.iter().find(|p| p.name == name).unwrap();
            let key = format!("{role}.{name}");
            match model.net_of(pin.id) {
                Some(n) if !model.nets[n].wires.is_empty() => {
                    assert_eq!(model.nets[n].pins.len(), 2);
                    nets.entry(n).or_default().push(key);
                }
                _ => open.push(key),
            }
        }
    }
    let mut edges = nets.into_values().collect::<Vec<_>>();
    for pair in &mut edges {
        assert_eq!(pair.len(), 2);
        if pair[0] == "H01.contact.13" {
            pair.reverse();
        }
    }
    edges.sort();
    json!({"devices":devices_at,"roles":roles,"links":edges,"open":open})
}
