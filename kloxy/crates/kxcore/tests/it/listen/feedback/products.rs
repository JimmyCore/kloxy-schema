//! Public interface controls use disposable product records. They never enter the original projects.
use super::Workspace;
use kxcatalog::{
    equipment::evidence::{Contact, Fact, Observation, Variant},
    ConnRole, Connection, Current, Product,
};
use kxcore::{ai::evidence::training, jobs::ProjectDraft};
use kxmodel::{Placement, Signal};
use kxproject::{ArticleMapping, PrincipleView};

fn fixture(role: &str, master: &Placement, sheet: kxmodel::SheetId, principle: PrincipleView, command: Signal) -> (Product, ArticleMapping) {
    let order = role.replace('.', "-");
    let variant = Variant { maker: "Fixture".into(), series: "Synthetic".into(), order: order.clone(), market: "CH".into(), revision: "1".into() };
    let terminals = master.pins.iter().map(|p| format!("{}:{}", p.name, p.name)).collect::<Vec<_>>().join(", ");
    let mut product = Product {
        meta: kxcatalog::Meta::new(&format!("fixture.{}", order.to_ascii_lowercase())),
        maker: variant.maker.clone(),
        typ: if master.article.is_empty() { order.clone() } else { master.article.clone() },
        order_number: order,
        connection: Some(Connection { symbol: master.symbol_name.clone(), terminals: Connection::parse_terminals(&terminals), ..Default::default() }),
        ..Default::default()
    };
    product.meta.status = kxcatalog::Status::Released;
    let mut facts = vec![Fact::Supply { millivolts: 24000, current: Current::Dc }, Fact::Protocol { name: if role == "H02.PU001" { "modbus" } else { "wired" }.into() }];
    for pin in &master.pins {
        let name = pin.name.clone();
        let (direction, signal) = match name.as_str() {
            "BUS" => (ConnRole::Bus, None),
            "S" => (ConnRole::SignalIn, Some(Signal::Di24)),
            "R" => (ConnRole::SignalOut, Some(Signal::Do24)),
            "Y" => (ConnRole::SignalIn, Some(command)),
            "X" | "U" => (ConnRole::SignalOut, Some(Signal::V2to10)),
            _ => panic!("unexpected fixture contact {role} {name}"),
        };
        facts.push(Fact::Endpoint { kind: Contact::Pin, name: name.clone(), function: name.clone(), role: direction });
        if let Some(signal) = signal {
            facts.push(Fact::Signal { function: name.clone(), code: signal.code().into() });
            if !signal.is_binary() {
                facts.push(Fact::Scaling { function: name, low: 0, high: 100, unit: "%".into() });
            }
        }
    }
    for fact in facts.clone() {
        let observation = Observation { variant: variant.clone(), source: "Synthetic interface".into(), page: 1, fact };
        product.observe(vec![observation.clone()]).unwrap();
        product.review_observation(&observation, "Fixture").unwrap();
    }
    let mapping = ArticleMapping {
        sheet,
        placement: master.placement.unwrap(),
        principle: Some(principle),
        symbol: master.symbol_name.clone(),
        article: product.meta.id.clone(),
        version: product.meta.version,
        variant,
        facts,
        sources: vec![],
    };
    (product, mapping)
}

#[test]
fn scoped_product_bindings_survive_copy_without_crossing_plant_boundaries() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("scoped-bindings");
    let mut total = 0;
    for &preset in training::PRESETS {
        let _company = kxcore::projdata::CompanyDirHere::enter(temp.join(format!("Company-{preset}")));
        let w = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let view = training::interfaces(&w).unwrap();
        let link = w.doc.project.as_ref().unwrap();
        let mut draft = ProjectDraft::open(&link.file).unwrap();
        let mut catalog = kxcatalog::Catalog::open(&kxcore::projdata::company_dir().join("Katalog"));
        let sheets: Vec<_> = w.doc.page_nums().into_iter().map(|n| (w.doc.plant_and_place(n).0, w.doc.model(n).unwrap())).collect();
        for role in view["roles"].as_array().unwrap() {
            let key = role["role"].as_str().unwrap();
            let (plant, tag) = role["device"].as_str().unwrap().split_once('.').unwrap();
            let (field, master) = sheets
                .iter()
                .filter(|(code, s)| code.trim_start_matches('=') == plant && s.kind.value == kxmodel::SheetKind::Electrical)
                .find_map(|(_, s)| s.devices.iter().find(|d| d.tag() == tag && d.master.is_none()).map(|d| (s, d)))
                .unwrap_or_else(|| panic!("{preset} {key}"));
            let principle = sheets
                .iter()
                .find_map(|(_, s)| {
                    s.devices.iter().find(|d| d.master.is_some() && d.master == master.placement && s.kind.value == kxmodel::SheetKind::Principle).map(|d| PrincipleView {
                        sheet: s.id,
                        placement: d.placement.unwrap(),
                        symbol: d.symbol_name.clone(),
                    })
                })
                .unwrap();
            // One layout has a reviewed input that contradicts the saved company decision.
            let command = if preset == "h01-compact" { Signal::V0to10 } else { Signal::V2to10 };
            let (product, mapping) = fixture(key, master, field.id, principle, command);
            catalog.save_product(product, None, &kxcatalog::Author("Fixture".into()), "Test").unwrap();
            draft.pin_article(link.schematic, mapping, &catalog).unwrap();
            total += 1;
        }
        let path = draft.publish(&temp.join(format!("published-{preset}"))).unwrap();
        let cold = Workspace::open(&path.with_extension("kxs"));
        let report = training::interfaces(&cold).unwrap();
        for role in report["roles"].as_array().unwrap() {
            let key = role["role"].as_str().unwrap();
            let rows = role["bindings"].as_array().unwrap();
            assert_eq!(rows.len(), 1, "{preset} {key}: {rows:?}");
            assert_eq!(rows[0]["variant"]["order"], key.replace('.', "-"));
            if key == "H01.V01" {
                assert_eq!(role["range"], if preset == "h01-compact" { "conflict" } else { "matched" });
            }
        }
        assert_eq!(training::interfaces(&w).unwrap(), view);
    }
    assert_eq!(total, 40);
}

#[test]
fn signal_ranges_require_the_saved_command_span_in_both_profiles() {
    use kxproject::{Edit, Object, Project};
    use serde_json::json;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("signal-ranges");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    let mut count = 0;
    for &preset in training::PRESETS {
        if preset.starts_with("h01") || preset.starts_with("r01") {
            continue;
        }
        let mut w = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let before = training::interfaces(&w).unwrap();
        let roles = before["roles"].as_array().unwrap().iter().filter(|r| r["range"] == "missing").collect::<Vec<_>>();
        assert_eq!(roles.len(), if preset.starts_with("l01") { 3 } else { 1 });
        let mut actions = vec![];
        for role in &roles {
            let id = &role["role"];
            actions.push(json!({"op":"set","id":id,"key":"actuation","status":"proposed","evidence":{"source":{"document":"Fixture","location":id,"author":"Test","version":"1"},"value":"2-10V"}}));
            actions.push(json!({"op":"review","id":id,"key":"actuation","choice":{"accept":0}}));
        }
        super::school::apply(&mut w, actions).unwrap();
        w.save().unwrap();
        let file = w.doc.project.as_ref().unwrap().file.clone();
        drop(w);
        for (span, expected) in [("0-10V", "failed"), ("2-10V", "verified")] {
            let mut p = Project::read(&file).unwrap();
            let points = p.objects().data_points.iter().filter(|(_, point)| point.code() == "Y01").map(|(id, v)| (id, v.clone())).collect::<Vec<_>>();
            assert_eq!(points.len(), roles.len());
            for (id, mut point) in points {
                point.signal = span.into();
                p.apply(&Edit::Set(id.into(), Object::DataPoint(point))).unwrap();
            }
            p.save(&file).unwrap();
            let mut cold = Workspace::open(&file.with_extension("kxs"));
            let revision = format!("{}/{}", cold.doc.project_revision(), cold.doc.gen);
            let inspection = kxcore::ai::evidence::functions::inspect(&mut cold, preset, &revision).unwrap();
            for role in &roles {
                let check = inspection["checks"].as_array().unwrap().iter().find(|r| r["object"] == role["role"] && r["field"] == "signal.range").unwrap();
                assert_eq!(check["status"], expected, "{preset} {check}");
                if expected == "failed" {
                    assert_eq!(check["requiredEvidence"]["commandPin"], "Y");
                    assert_eq!(check["requiredEvidence"]["device"], role["device"]);
                } else {
                    assert!(check.get("requiredEvidence").is_none());
                }
            }
            assert_eq!(inspection["engineeringRelease"], false);
        }
        count += roles.len();
    }
    assert_eq!(count, 10);
}
