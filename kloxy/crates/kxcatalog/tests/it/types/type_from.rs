//! Draft device types from manufacturer data: an article's ETIM features through the company's assignment, or its
//! terminal picture, give connections with roles and limits, all estimated until confirmed.

use kxcatalog::etim::{EtimMap, Rule};
use kxcatalog::type_from::{confirm, estimated, from_product, guess_role, parse_supply};
use kxcatalog::{ConnRole, Connection, Current, EtimFeature, Meta, Origin, Product, Status, Terminal};

fn feature(id: &str, value: &str, unit: &str) -> EtimFeature {
    EtimFeature { id: id.into(), value: value.into(), unit: unit.into() }
}

#[test]
fn an_actuator_from_its_etim_features_gives_supply_and_signal_connections() {
    // the company's assignment: supply voltage, kind of current and control signal of class EC000123
    let rule = |feature: &str, target: &str, values: &[(&str, &str)], with_unit: bool| Rule {
        class: "EC000123".into(),
        feature: feature.into(),
        target: target.into(),
        values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        with_unit,
    };
    let map = EtimMap { rules: vec![rule("EF000001", "supply", &[], true), rule("EF000002", "signal", &[("EV000999", "0–10 V")], false)] };
    let mut p = Product { meta: Meta::new("prod.muster-sm24"), maker: "Muster".into(), typ: "SM24".into(), name: "Klappenantrieb".into(), etim: "EC000123".into(), ..Default::default() };
    p.features = vec![feature("EF000001", "24", "VLT"), feature("EF000002", "EV000999", "")];
    assert!(p.fill_from_etim(&map) > 0, "{:?}", p.connection);
    let t = from_product(&p);
    assert_eq!((t.meta.id.as_str(), t.meta.status, t.typ.as_str(), t.name.as_str()), ("geraet.muster-sm24", Status::Draft, "SM24", "Klappenantrieb"));
    let names: Vec<(&str, ConnRole)> = t.connections.iter().map(|c| (c.name.as_str(), c.role)).collect();
    assert_eq!(names, [("+", ConnRole::Plus), ("-", ConnRole::Zero), ("S1", ConnRole::SignalOut), ("S2", ConnRole::SignalOut)]);
    assert_eq!(t.connections[0].limits.volts, Some(24.0));
    assert_eq!(t.connections[2].limits.signals, ["0–10 V"]);
    assert!(t.connections.iter().all(|c| c.origin == Origin::Estimated));
}

#[test]
fn a_pump_with_a_terminal_picture_keeps_its_terminals_in_order() {
    let terminal = |name: &str, function: &str| Terminal { name: name.into(), function: function.into() };
    let p = Product {
        meta: Meta::new("prod.muster-up25"),
        maker: "Muster".into(),
        typ: "UP 25".into(),
        connection: Some(Connection {
            supply: "230 V AC".into(),
            terminals: vec![terminal("L", ""), terminal("N", ""), terminal("PE", ""), terminal("11", "Störmeldung"), terminal("14", "")],
            ..Default::default()
        }),
        ..Default::default()
    };
    let t = from_product(&p);
    let got: Vec<(&str, ConnRole, Option<f64>)> = t.connections.iter().map(|c| (c.name.as_str(), c.role, c.limits.volts)).collect();
    assert_eq!(got, [("L", ConnRole::L, Some(230.0)), ("N", ConnRole::N, Some(230.0)), ("PE", ConnRole::Pe, None), ("11", ConnRole::Other, None), ("14", ConnRole::Other, None)]);
    assert_eq!(t.connections[0].limits.current, Some(Current::Ac));
    assert_eq!(t.connections[3].label, "Störmeldung");
}

#[test]
fn mains_without_terminals_give_l_n_pe() {
    let p = Product { meta: Meta::new("prod.x"), typ: "X".into(), connection: Some(Connection { supply: "230 V AC".into(), ..Default::default() }), ..Default::default() };
    assert_eq!(from_product(&p).connections.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["L", "N", "PE"]);
    let bare = Product { meta: Meta::new("prod.y"), typ: "Y".into(), ..Default::default() };
    assert!(from_product(&bare).connections.is_empty(), "nothing known, nothing made up");
    let long = Product { typ: "X".repeat(80), ..bare };
    assert!(kxcatalog::model::valid_id(&from_product(&long).meta.id));
}

#[test]
fn roles_and_supplies_are_read_as_drawers_write_them() {
    assert_eq!(guess_role("1", "⊥"), ConnRole::Zero);
    assert_eq!(guess_role("2", "~ G"), ConnRole::Other, "an unclear function stays open");
    assert_eq!(guess_role("2", "+24 V"), ConnRole::Plus);
    assert_eq!(guess_role("3", "Y"), ConnRole::SignalIn);
    assert_eq!(guess_role("5", "U"), ConnRole::SignalOut);
    assert_eq!(guess_role("D+", ""), ConnRole::Bus);
    assert_eq!(parse_supply("24 V AC/DC"), (Some(24.0), Some(Current::AcDc)));
    assert_eq!(parse_supply("230VAC"), (Some(230.0), Some(Current::Ac)));
    assert_eq!(parse_supply("24 V DC"), (Some(24.0), Some(Current::Dc)));
    assert_eq!(parse_supply(""), (None, None));
    assert_eq!(parse_supply(&"9".repeat(400)), (None, None));
}

#[test]
fn confirming_turns_estimates_into_entered_values() {
    let p = Product { meta: Meta::new("prod.x"), typ: "X".into(), connection: Some(Connection { supply: "230 V AC".into(), ..Default::default() }), ..Default::default() };
    let mut t = from_product(&p);
    assert_eq!(estimated(&t), 3);
    assert_eq!(confirm(&mut t, Some("PE")), 1);
    assert_eq!(t.connections.iter().map(|c| c.origin).collect::<Vec<_>>(), [Origin::Estimated, Origin::Estimated, Origin::Stored]);
    assert_eq!(confirm(&mut t, None), 2);
    assert_eq!(estimated(&t), 0);
}
