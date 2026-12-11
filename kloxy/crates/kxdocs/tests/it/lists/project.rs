//! Lists over the objects of the project file: plants with their trade and a company attribute, read next to the
//! schematic, an attribute the project does not define flagged.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, ListDef, Sources};
use kxewf::session::Session;
use kxproject::{AttributeDef, AttributeOf, Date, Edit, Holder, Object, ObjectId, ObjectKind, Plant, Progress, Project, Trade, Value, ValueType};

fn add(p: &mut Project, o: Object) -> ObjectId {
    p.apply(&Edit::Add(o)).unwrap().new.unwrap()
}

/// A project with two plants of the heating trade, one with a warranty date.
fn project() -> Project {
    let mut p = Project::new();
    let ObjectId::Trade(heating) = add(&mut p, Object::Trade(Trade { code: "H".into(), name: "Heizung".into(), bkp: "24".into() })) else { unreachable!() };
    let h12 = add(&mut p, Object::Plant(Plant { code: "H12".into(), name: "Heizgruppe Nord".into(), trade: Some(heating), progress: Progress::Commissioned, ..Plant::default() }));
    add(&mut p, Object::Plant(Plant { code: "H13".into(), name: "Heizgruppe Süd".into(), trade: Some(heating), ..Plant::default() }));
    let ObjectId::AttributeDef(warranty) = add(
        &mut p,
        Object::AttributeDef(AttributeDef {
            key: "warranty_until".into(),
            label: "Garantie bis".into(),
            applies_to: AttributeOf::Objects(ObjectKind::Plant),
            value_type: ValueType::Date,
            required: false,
        }),
    ) else {
        unreachable!()
    };
    p.apply(&Edit::SetValue { on: Holder::Object(h12), attribute: warranty, value: Some(Value::Date(Date::new(2028, 6, 30).unwrap())) }).unwrap();
    p
}

fn plants() -> ListDef {
    serde_json::from_value(serde_json::json!({
        "id": "anlagen_garantie", "title": "Anlagen mit Garantie", "subject": "plant",
        "sort": [{ "value": { "field": "code" }, "natural": true }],
        "columns": [
            { "header": "Anlage", "value": { "field": "code" }, "format": { "prefix": "=" } },
            { "header": "Name", "value": { "field": "name" } },
            { "header": "Gewerk", "value": { "field": "trade.name" } },
            { "header": "Stand", "value": { "lookup": { "path": "progress", "table": { "planned": "Geplant", "commissioned": "In Betrieb" } } } },
            { "header": "Garantie bis", "value": { "field": "attr.warranty_until" }, "format": { "empty": "–" } }
        ]
    }))
    .unwrap()
}

#[test]
fn a_list_over_plants_shows_their_trade_and_a_company_attribute() {
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-list-project");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-list-project");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let p = project();
    let def = plants();
    assert!(li::problems(&def).is_empty(), "{:?}", li::problems(&def));

    let pv = li::preview(&mut s, Sources { plant: None, articles: &paths, project: Some(&p) }, &def).unwrap();
    assert!(pv.problems.is_empty(), "{:?}", pv.problems);
    assert_eq!(pv.data.rows, vec![vec!["=H12", "Heizgruppe Nord", "Heizung", "In Betrieb", "30.06.2028"], vec!["=H13", "Heizgruppe Süd", "Heizung", "Geplant", "–"]]);
    assert!(pv.filled.iter().any(|(path, n)| path == "attr.warranty_until" && *n == 1), "{:?}", pv.filled);

    // the field picker offers the attribute of plants
    let plant_fields = li::subjects(Some(&p)).into_iter().find(|x| x.key == "plant").unwrap().fields;
    assert!(plant_fields.iter().any(|f| f.path == "attr.warranty_until" && f.label == "Merkmal: Garantie bis"));

    // an attribute the project does not define is flagged, the column stays
    let mut other = def.clone();
    other.columns[4].value = li::Value::Field("attr.service_contract".into());
    let pv = li::preview(&mut s, Sources { plant: None, articles: &paths, project: Some(&p) }, &other).unwrap();
    assert!(pv.problems.iter().any(|x| x.contains("attr.service_contract")), "{:?}", pv.problems);
    assert_eq!(pv.data.rows[0].len(), 5);

    // without a project file the list says why
    let err = li::preview(&mut s, Sources { plant: None, articles: &paths, project: None }, &def).unwrap_err();
    assert_eq!(err, li::NO_PROJECT_FILE);
}
