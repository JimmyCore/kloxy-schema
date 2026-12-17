//! The script of a plant is data: same input, same steps, every piece with its origin.

use super::*;
use crate::plant::sheet_plan::tests::{catalog, project, pump_typical};
use crate::plant::sheet_plan::{default_width, plan_sheets};
use crate::standard::sheet_structure::SheetStructure;

fn typical_with_texts() -> Typical {
    let mut t = pump_typical();
    t.meta.version = 3;
    t.parts[0].texts.insert("tag".into(), "{aggregate.tag}".into());
    t.parts[0].texts.insert("name".into(), "{aggregate.nope}".into());
    t.parts[0].article = "{aggregate.tag}-A".into();
    t
}

#[test]
fn a_plant_gives_its_sheets_and_parts_with_filled_texts_and_the_origin() {
    let cat = catalog(2);
    let typicals = [typical_with_texts()];
    let p = project(&cat, &["H2", "H12"]);
    let plan = plan_sheets(&p, &typicals, &SheetStructure::default(), &[], &default_width).unwrap();
    let s = script(&p, &cat, &typicals, &plan, "H2", &[]).unwrap();
    assert_eq!(s, script(&p, &cat, &typicals, &plan, "H2", &[]).unwrap(), "the same input gives the same script");

    // sheets come first in their order, each followed by its parts
    let sheets: Vec<i64> = s.steps.iter().filter_map(|x| if let Step::Sheet { number, .. } = x { Some(*number) } else { None }).collect();
    assert_eq!(sheets, plan.sheets.iter().filter(|x| x.plant == "H2").map(|x| x.number).collect::<Vec<_>>());
    let kits: Vec<_> = s.steps.iter().filter_map(|x| if let Step::Part { what: PartKind::Kit { .. }, texts, article, origin, .. } = x { Some((texts, article, origin)) } else { None }).collect();
    assert_eq!(kits.len(), 2, "two pumps");
    assert_eq!(kits[0].0["tag"], "PU001");
    assert_eq!(kits[0].1, "PU001-A");
    assert_eq!((kits[0].2.typical.as_str(), kits[0].2.version, kits[0].2.part.as_str()), ("pump", 3, "motor"));
    assert!(!kits[0].0.contains_key("name"), "a text with an unfilled placeholder is not drawn");
    assert!(s.gaps.iter().any(|g| g.field == "texts.name" && g.part == "motor"), "{:?}", s.gaps);

    // only the plant asked for, and existing sheets are not made again
    assert!(s.steps.iter().all(|x| match x {
        Step::Sheet { plant, .. } => plant == "H2",
        Step::Part { sheet, .. } => *sheet < 200,
    }));
    let again = script(&p, &cat, &typicals, &plan, "H2", &sheets).unwrap();
    assert!(again.steps.iter().all(|x| matches!(x, Step::Part { .. })));
    assert_eq!(again.steps.len(), s.steps.len() - sheets.len());
}
