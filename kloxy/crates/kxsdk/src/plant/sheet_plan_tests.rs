//! The plan is data: same model, same plan, in the order of the standard and without overlap.

use super::*;
use kxcatalog::{AggregateType, Bind, Catalog, Meta, PlantType, TypeAggregate, TypicalPart};
use kxproject::derive::{DeriveRules, NewPlant};

fn aggregate_type(code: &str) -> AggregateType {
    AggregateType {
        meta: Meta::new(&format!("aggr.{}", code.to_lowercase())),
        code: code.into(),
        name: code.into(),
        trades: vec![],
        category: String::new(),
        symbol: None,
        electrical: None,
        params: vec![],
        datapoints: vec![],
        note: String::new(),
    }
}

pub(crate) fn catalog(pumps: u32) -> Catalog {
    let mut c = Catalog::open(std::path::Path::new("no such catalog folder"));
    c.types = vec![aggregate_type("PU"), aggregate_type("MV")];
    let agg = |code: &str, count: u32| TypeAggregate {
        interface: None,
        code: code.into(),
        name: String::new(),
        aggregate_type: format!("aggr.{}", code.to_lowercase()),
        count,
        params: BTreeMap::new(),
        from_options: BTreeMap::new(),
        article: String::new(),
        bus_article: String::new(),
        connection_option: None,
        when: None,
    };
    c.plant_types = vec![PlantType { meta: Meta::new("plant.pumps"), name: "Pumpen".into(), trades: vec![], options: vec![], aggregates: vec![agg("PU", pumps), agg("MV", 1)], note: String::new() }];
    c
}

pub(crate) fn pump_typical() -> Typical {
    let part = |key: &str, what: PartKind| TypicalPart { key: key.into(), what, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() };
    Typical {
        meta: Meta::new("pump"),
        name: "Pumpe".into(),
        aliases: vec![],
        description: String::new(),
        binds: vec![Bind { aggregate_type: "aggr.pu".into(), variant: String::new() }],
        options: vec![],
        parts: vec![part("motor", PartKind::Kit { name: "Motorabgang 3~".into() }), part("field", PartKind::Feeder { device: "Drehstrom-Motor".into() })],
        pipes: vec![],
        notes: vec![],
        note: String::new(),
    }
}

pub(crate) fn project(cat: &Catalog, codes: &[&str]) -> Project {
    let mut p = Project::new();
    for code in codes {
        p.make_plant(cat, &NewPlant { schematic: None, plant_type: "plant.pumps", code, name: "", options: &BTreeMap::new() }, &DeriveRules::default()).unwrap();
    }
    p
}

fn shape(plan: &Plan) -> Vec<(i64, String, SheetRole, usize)> {
    plan.sheets.iter().map(|s| (s.number, s.title.clone(), s.role, s.slots.len())).collect()
}

#[test]
fn the_sheets_come_in_the_order_of_the_standard_whatever_order_the_model_was_made_in() {
    let cat = catalog(2);
    let st = SheetStructure::default();
    let a = plan_sheets(&project(&cat, &["H12", "H2"]), &[pump_typical()], &st, &[], &default_width).unwrap();
    let b = plan_sheets(&project(&cat, &["H2", "H12"]), &[pump_typical()], &st, &[], &default_width).unwrap();
    assert_eq!(shape(&a), shape(&b), "the order of creation does not matter");
    assert_eq!(shape(&a), shape(&plan_sheets(&project(&cat, &["H2", "H12"]), &[pump_typical()], &st, &[], &default_width).unwrap()), "the same model gives the same plan");
    let numbers: Vec<i64> = a.sheets.iter().map(|s| s.number).collect();
    assert!(numbers.windows(2).all(|w| w[0] < w[1]), "{numbers:?}");
    let titles: Vec<&str> = a.sheets.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(&titles[..2], ["Deckblatt", "Inhaltsverzeichnis"]);
    assert!(titles[2].starts_with("H2 ") && titles[2].ends_with("Anlagedeckblatt"), "H2 before H12: {titles:?}");
    assert_eq!(numbers[2], 100, "the first plant starts at the first plant sheet");
    assert_eq!(a.sheets.iter().find(|s| s.plant == "H12").unwrap().number, 200, "one block per plant");
    // the kit goes on the power sheet, the field feeder on the field sheet
    let power = a.sheets.iter().find(|s| s.plant == "H2" && s.role == SheetRole::Power).unwrap();
    assert_eq!(power.slots.len(), 2, "two pumps");
    assert!(a.sheets.iter().any(|s| s.plant == "H2" && s.role == SheetRole::Field && s.slots.len() == 2));
}

#[test]
fn circuits_do_not_overlap_and_wrap_to_a_new_sheet() {
    let cat = catalog(9);
    let st = SheetStructure::default();
    let plan = plan_sheets(&project(&cat, &["H1"]), &[pump_typical()], &st, &[], &default_width).unwrap();
    let field: Vec<&PlannedSheet> = plan.sheets.iter().filter(|s| s.role == SheetRole::Field).collect();
    assert!(field.len() > 1, "nine feeders do not fit one sheet: {}", field.len());
    assert!(field[0].title.ends_with("(1)") && field[1].title.ends_with("(2)"), "{:?}", field.iter().map(|s| &s.title).collect::<Vec<_>>());
    for s in &field {
        for w in s.slots.windows(2) {
            assert!(w[0].x + w[0].width <= w[1].x, "overlap on sheet {}: {w:?}", s.number);
        }
        assert!(s.slots.iter().all(|x| x.x >= st.paths.first_x && x.x % st.paths.grid == 0.0));
        assert!(s.slots.last().is_some_and(|x| x.x + x.width <= st.paths.right), "sheet {} reaches beyond the limit", s.number);
    }
    let all: usize = field.iter().map(|s| s.slots.len()).sum();
    assert_eq!(all, 9, "no feeder is lost");
}

#[test]
fn what_no_typical_draws_is_listed_and_numbers_of_existing_sheets_are_kept() {
    let cat = catalog(1);
    let st = SheetStructure::default();
    let plan = plan_sheets(&project(&cat, &["H3"]), &[pump_typical()], &st, &[1, 100, 101], &default_width).unwrap();
    assert_eq!(plan.unplaced.len(), 1);
    assert!(plan.unplaced[0].tag.starts_with("H3.MV") && plan.unplaced[0].why.contains("Kein Baustein"), "{:?}", plan.unplaced);
    let numbers: Vec<i64> = plan.sheets.iter().map(|s| s.number).collect();
    assert!(!numbers.contains(&1) && !numbers.contains(&100) && !numbers.contains(&101), "{numbers:?}");
    assert_eq!(plan.sheets[0].number, 2, "the cover takes the next free number");
}

#[test]
fn a_plant_that_needs_more_numbers_than_its_block_is_refused_and_a_structure_without_a_rule_too() {
    let cat = catalog(1);
    let st = SheetStructure { plant_block: 2, ..SheetStructure::default() };
    let e = plan_sheets(&project(&cat, &["H1"]), &[pump_typical()], &st, &[], &default_width).unwrap_err();
    assert!(e.contains("Die Anlage H1 braucht mehr Blattnummern"), "{e}");

    let mut broken = SheetStructure::default();
    broken.rules.retain(|r| r.role != SheetRole::Power);
    assert!(plan_sheets(&project(&cat, &["H1"]), &[pump_typical()], &broken, &[], &default_width).unwrap_err().contains("keine Regel"));

    let mut no_sheet = SheetStructure::default();
    no_sheet.parts.retain(|(t, _)| *t != PartTarget::Feeder);
    let plan = plan_sheets(&project(&cat, &["H1"]), &[pump_typical()], &no_sheet, &[], &default_width).unwrap();
    assert!(plan.unplaced.iter().any(|u| u.why.contains("kein Blatt")), "a half circuit is not planned: {:?}", plan.unplaced);
}

#[test]
fn text_with_numbers_is_in_natural_order() {
    let mut codes = vec!["H12", "H2", "L1", "H1"];
    codes.sort_by_key(|c| natural_key(c));
    assert_eq!(codes, ["H1", "H2", "H12", "L1"]);
}

#[test]
fn pages_keep_groups_aligned_and_reject_overflow() {
    let p = project(&catalog(4), &["H30"]);
    let mut st = SheetStructure::default();
    st.paths.first_x = 121.;
    st.paths.right = 340.;
    let mut typical = pump_typical();
    let mut part = typical.parts[1].clone();
    part.key = "second".into();
    typical.parts.push(part);
    let plan = plan_sheets(&p, &[typical], &st, &[], &|_| 50.).unwrap();
    let pages: Vec<_> = plan.sheets.iter().filter(|s| s.role == SheetRole::Field).collect();
    assert_eq!(pages.len(), 4);
    for page in pages {
        assert_eq!(page.slots.len(), 2);
        assert_eq!(page.slots[0].aggregate, page.slots[1].aggregate);
        assert_eq!(page.slots[0].x, 130.);
    }
    for width in [211., 0., f64::NAN] {
        assert!(plan_sheets(&p, &[pump_typical()], &st, &[], &|_| width).is_err())
    }
}
