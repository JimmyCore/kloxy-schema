//! Typicals: saved with the catalog, parts switched by options, placeholders, the company files of the first format,
//! the check.

use crate::common::{params, seeded, who};
use kxcatalog::typical::{builtin, find, id_from_name, placeholders};
use kxcatalog::{Bind, Catalog, Condition, Meta, ParamDef, PartKind, Severity, Typical, TypicalPart};

fn part(key: &str, what: PartKind) -> TypicalPart {
    TypicalPart { key: key.into(), what, when: None, texts: Default::default(), article: String::new(), channel: None, signal: String::new() }
}

fn option(key: &str, default: &str, choices: &[&str]) -> ParamDef {
    ParamDef { key: key.into(), label: key.into(), unit: String::new(), default: Some(default.into()), choices: choices.iter().map(|c| c.to_string()).collect() }
}

/// A pump feeder: package, field device with texts from the model, a service switch only when asked for.
fn pump_feeder() -> Typical {
    let mut motor = part("motor", PartKind::Kit { name: "Motorabgang 3~".into() });
    motor.texts.insert("description".into(), "{aggregate.name} {param.power_kw} kW".into());
    let mut device = part("field", PartKind::Feeder { device: "Drehstrom-Motor".into() });
    device.texts.insert("tag".into(), "{aggregate.tag}".into());
    device.article = "{aggregate.article}".into();
    let mut service = part("service", PartKind::Macro { file: "Reparaturschalter".into() });
    service.when = Some(Condition { param: "service".into(), equals: vec!["yes".into()] });
    Typical {
        meta: Meta::new("pump-feeder"),
        name: "Pumpenabgang".into(),
        aliases: vec!["Umwälzpumpe Abgang".into()],
        description: "Motorabgang mit Feldmotor".into(),
        binds: vec![Bind { aggregate_type: "aggr.pu".into(), variant: String::new() }],
        options: vec![option("service", "no", &["yes", "no"])],
        parts: vec![motor, device, service],
        pipes: vec![],
        notes: vec![],
        note: String::new(),
    }
}

#[test]
fn a_typical_is_saved_with_the_catalog_and_read_again() {
    let (t, mut c) = seeded("typical-save");
    let v = c.save_typical(pump_feeder(), None, &who(), "neu").unwrap();
    assert_eq!(v, 1);
    let again = Catalog::open(t.path());
    assert_eq!(again.typical("pump-feeder"), Some(&pump_feeder_saved(&c)));
    assert_eq!(again.offered_typicals().len(), 1, "a draft is offered while nothing is released");
    assert!(c.save_typical(pump_feeder(), None, &who(), "doppelt").is_err(), "a second save needs the version the editor started from");
}

fn pump_feeder_saved(c: &Catalog) -> Typical {
    c.typical("pump-feeder").unwrap().clone()
}

#[test]
fn an_option_switches_a_part() {
    let t = pump_feeder();
    let keys = |given| t.parts_for(&given).unwrap().iter().map(|p| p.key.clone()).collect::<Vec<_>>();
    assert_eq!(keys(params(&[])), ["motor", "field"], "the default is no service switch");
    assert_eq!(keys(params(&[("service", "yes")])), ["motor", "field", "service"]);
    assert!(t.parts_for(&params(&[("service", "maybe")])).unwrap_err().contains("nicht möglich"));
    assert!(t.parts_for(&params(&[("colour", "red")])).unwrap_err().contains("keine Option"));
}

#[test]
fn placeholders_are_the_names_between_braces() {
    assert_eq!(placeholders("Pumpe {aggregate.tag} ({param.power_kw} kW) {aggregate.tag}"), ["aggregate.tag", "param.power_kw"]);
    assert!(placeholders("ohne").is_empty());
    assert!(placeholders("offen {nie zu").is_empty());
    let all: Vec<_> = pump_feeder().all_placeholders().into_iter().map(|(k, n)| format!("{k}:{n}")).collect();
    assert_eq!(all, ["motor:aggregate.name", "motor:param.power_kw", "field:aggregate.tag", "field:aggregate.article"]);
}

#[test]
fn a_typical_is_found_by_name_alias_or_part_of_it() {
    let list = builtin();
    assert_eq!(find(&list, "pumpe 3~").unwrap().name, "Pumpe 3~");
    assert_eq!(find(&list, "Umwälzpumpe-3~").unwrap().name, "Pumpe 3~", "alias, dashes and case ignored");
    assert_eq!(find(&list, "Motor 3~ mit Kabel").unwrap().name, "Pumpe 3~", "an alias contained in the wish");
    assert!(find(&list, "Rolltor").is_none());
}

#[test]
fn the_builtin_typicals_are_the_four_packages() {
    let list = builtin();
    let kits: Vec<&str> = list.iter().flat_map(|t| t.parts.iter().map(|p| p.what.target())).collect();
    assert_eq!(kits, ["Motorabgang 3~", "Heizung 3~", "Abgang 3~", "Abgang 1~"]);
    assert_eq!(list[0].meta.id, "pumpe-3");
    assert_eq!(id_from_name("Abgang 1~"), "abgang-1");
    assert_eq!(id_from_name("Lüftungsgerät mit WRG"), "lueftungsgeraet-mit-wrg");
}

#[test]
fn the_company_files_of_the_first_format_read_into_typicals() {
    let one = r#"{"name":"Hauspumpe","beschreibung":"mit Fühler","alias":["Pumpe Haus"],"teile":[{"paket":"Motorabgang 3~"},{"feldgeraet":"Fühler PT1000"}]}"#;
    let t = Typical::from_legacy(one).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].meta.id, "hauspumpe");
    assert_eq!(t[0].aliases, ["Pumpe Haus"]);
    assert_eq!(t[0].parts[0].what, PartKind::Kit { name: "Motorabgang 3~".into() });
    assert_eq!(t[0].parts[1].what, PartKind::Feeder { device: "Fühler PT1000".into() });
    assert_eq!(t[0].parts.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), ["t1", "t2"]);

    let list = format!("[{one},{}]", r#"{"name":"Zweite","teile":[{"paket":"Abgang 1~"}]}"#);
    assert_eq!(Typical::from_legacy(&list).unwrap().len(), 2);

    assert!(Typical::from_legacy("{\"name\":\"Leer\",\"teile\":[]}").unwrap_err().contains("keine Teile"));
    assert!(Typical::from_legacy("{\"name\":\"\",\"teile\":[{\"paket\":\"x\"}]}").unwrap_err().contains("keinen Namen"));
    assert!(Typical::from_legacy("{\"name\":\"X\",\"teile\":[{\"paket\":\"a\",\"feldgeraet\":\"b\"}]}").unwrap_err().contains("nur eines"));
    assert!(Typical::from_legacy("{\"name\":\"X\",\"teile\":[{}]}").unwrap_err().contains("weder Paket noch Feldgerät"));
    assert!(Typical::from_legacy("kein json").is_err(), "a broken file is an error, not an empty list");
}

#[test]
fn the_check_finds_a_typical_that_cannot_work() {
    let (_t, mut c) = seeded("typical-check");
    let mut bad = pump_feeder();
    bad.meta.id = "typ.bad".into();
    bad.binds.push(Bind { aggregate_type: "aggr.gibtsnicht".into(), variant: String::new() });
    bad.parts[0].key = "field".into();
    bad.parts[1].what = PartKind::Feeder { device: " ".into() };
    bad.parts[2].when = Some(Condition { param: "keine-option".into(), equals: vec![] });
    bad.parts[0].texts.insert("description".into(), "{option.gibtsnicht} {offen".into());
    bad.parts[0].article = "000-nie".into();
    bad.options.push(option("service", "yes", &["yes"]));
    c.save_typical(bad, None, &who(), "").unwrap();
    let issues = c.check();
    let texts: Vec<&str> = issues.iter().filter(|i| i.id == "typ.bad").map(|i| i.text.as_str()).collect();
    for part in [
        "Aggregattyp „aggr.gibtsnicht“ gibt es nicht",
        "Schlüssel leer oder doppelt",
        "es steht nicht, was gezeichnet wird",
        "die Option «keine-option» gibt es nicht",
        "die Option «gibtsnicht» gibt es nicht",
        "Klammern in",
        "den Artikel «000-nie» gibt es im Katalog nicht",
    ] {
        assert!(texts.iter().any(|t| t.contains(part)), "{part}: {texts:#?}");
    }
    assert!(issues.iter().filter(|i| i.id == "typ.bad").any(|i| i.severity == Severity::Warning), "an unknown article is a warning");
}

#[test]
fn a_good_typical_has_no_findings() {
    let (_t, mut c) = seeded("typical-good");
    c.save_typical(pump_feeder(), None, &who(), "").unwrap();
    assert!(c.check().iter().all(|i| i.id != "pump-feeder"), "{:#?}", c.check());
}

#[test]
fn a_principle_typical_with_pipes_is_checked_and_read_again() {
    use kxcatalog::{Note, Pipe, PipeEnd};
    let (t, mut c) = seeded("typical-pipes");
    let symbol = |key: &str| part(key, PartKind::Symbol { symbol: "FHP001".into(), at: [10.0, 20.0], aggregate_code: "PU".into(), aggregate_name: "Pumpe".into(), side: "oben".into() });
    let pipe = |from: PipeEnd, to: PipeEnd| Pipe { from, to, medium: "Heizung Vorlauf".into(), arrow: true, label: false };
    let mut p = pump_feeder();
    p.meta.id = "pipes".into();
    p.parts = vec![symbol("p")];
    p.options.clear();
    p.binds.clear();
    p.pipes = vec![pipe(PipeEnd::At { at: [0.0, 20.0] }, PipeEnd::Port { part: "p".into(), port: 0 })];
    p.notes = vec![Note { at: [0.0, 6.0], text: "Vorlauf".into() }];
    c.save_typical(p.clone(), None, &who(), "").unwrap();
    assert_eq!(Catalog::open(t.path()).typical("pipes"), c.typical("pipes"));
    assert_eq!(c.typical("pipes").unwrap().pipes.len(), 1);
    assert!(c.check().iter().all(|i| i.id != "pipes"), "{:?}", c.check());

    let mut bad = p;
    bad.meta.id = "pipes-bad".into();
    bad.pipes = vec![Pipe { medium: " ".into(), ..pipe(PipeEnd::Port { part: "nirgends".into(), port: 0 }, PipeEnd::At { at: [0.0, 0.0] }) }];
    c.save_typical(bad, None, &who(), "").unwrap();
    let texts: Vec<String> = c.check().into_iter().filter(|i| i.id == "pipes-bad").map(|i| i.text).collect();
    assert!(texts.iter().any(|t| t.contains("das Medium fehlt")) && texts.iter().any(|t| t.contains("«nirgends» gibt es im Baustein nicht")), "{texts:?}");
}
