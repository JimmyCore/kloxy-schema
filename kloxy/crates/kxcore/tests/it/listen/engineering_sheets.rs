//! The sheets of the sample project are planned in the standard order, without overlap, the same on every run.

use super::engineering_plants::{new_plant, write_catalog};
use kxcatalog::{Author, Bind, Catalog, Meta, PartKind, Typical, TypicalPart};
use std::collections::BTreeMap;

fn typical(id: &str, aggregate_type: &str, what: PartKind) -> Typical {
    let part = TypicalPart { key: "main".into(), what, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() };
    Typical {
        meta: Meta::new(id),
        name: id.into(),
        aliases: vec![],
        description: String::new(),
        binds: vec![Bind { aggregate_type: aggregate_type.into(), variant: String::new() }],
        options: vec![],
        parts: vec![part],
        pipes: vec![],
        notes: vec![],
        note: String::new(),
    }
}

#[test]
fn the_sheets_of_the_sample_project_follow_the_standard_order() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("sheet-plan");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let catalog = p.firma().join("Katalog");
    write_catalog(&catalog);
    let who = Author("Test".into());
    let mut c = Catalog::open(&catalog);
    c.save_typical(typical("pump", "aggr.pu", PartKind::Kit { name: "Motorabgang 3~".into() }), None, &who, "").unwrap();
    c.save_typical(typical("sensor", "aggr.tf", PartKind::Feeder { device: "Fühler".into() }), None, &who, "").unwrap();

    let mut w = crate::projekt::kxs_of(p.path());
    // made in reverse order: the plan must not follow the order the model holds them in
    w.doc.engineering_plant_make(&new_plant("H12", "wired")).unwrap();
    w.doc.engineering_plant_make(&new_plant("H2", "wired")).unwrap();

    let plan = w.doc.engineering_sheet_plan().unwrap();
    assert_eq!(plan, w.doc.engineering_sheet_plan().unwrap(), "the same on every run");
    assert!(plan.unplaced.is_empty(), "{:?}", plan.unplaced);

    let taken = w.doc.page_nums();
    let numbers: Vec<i64> = plan.sheets.iter().map(|s| s.number).collect();
    assert!(numbers.iter().all(|n| !taken.contains(n)), "{numbers:?} against {taken:?}");
    let mut sorted = numbers.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), numbers.len(), "every number once");

    // H2 before H12, and the sheets of each plant in rising numbers
    let plants: Vec<&str> = plan.sheets.iter().filter(|s| !s.plant.is_empty()).map(|s| s.plant.as_str()).fold(Vec::new(), |mut v, p| {
        if v.last() != Some(&p) {
            v.push(p);
        }
        v
    });
    assert_eq!(plants, ["H2", "H12"]);
    assert_eq!(numbers, sorted, "the plan lists the sheets in number order");

    // parts of one sheet never overlap
    for sheet in &plan.sheets {
        let mut slots: Vec<_> = sheet.slots.iter().collect();
        slots.sort_by(|a, b| a.x.total_cmp(&b.x));
        for pair in slots.windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x, "{}: {pair:?}", sheet.number);
        }
    }
    assert!(plan.sheets.iter().map(|s| s.slots.len()).sum::<usize>() >= 4, "the pumps and sensors of both plants are placed");
}
