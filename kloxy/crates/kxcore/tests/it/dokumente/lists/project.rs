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

    let pv = super::preview(&mut s, Sources { plant: None, articles: &paths, project: Some(&p), channels: None, schematic: None }, &def).unwrap();
    assert!(pv.problems.is_empty(), "{:?}", pv.problems);
    assert_eq!(pv.data.rows, vec![vec!["=H12", "Heizgruppe Nord", "Heizung", "In Betrieb", "30.06.2028"], vec!["=H13", "Heizgruppe Süd", "Heizung", "Geplant", "–"]]);
    assert!(pv.filled.iter().any(|(path, n)| path == "attr.warranty_until" && *n == 1), "{:?}", pv.filled);

    // the field picker offers the attribute of plants
    let plant_fields = li::subjects(Some(&p)).into_iter().find(|x| x.key == "plant").unwrap().fields;
    assert!(plant_fields.iter().any(|f| f.path == "attr.warranty_until" && f.label == "Merkmal: Garantie bis"));

    // an attribute the project does not define is flagged, the column stays
    let mut other = def.clone();
    other.columns[4].value = li::Value::Field("attr.service_contract".into());
    let pv = super::preview(&mut s, Sources { plant: None, articles: &paths, project: Some(&p), channels: None, schematic: None }, &other).unwrap();
    assert!(pv.problems.iter().any(|x| x.contains("attr.service_contract")), "{:?}", pv.problems);
    assert_eq!(pv.data.rows[0].len(), 5);

    // without a project file the list says why
    let err = super::preview(&mut s, Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None }, &def).unwrap_err();
    assert_eq!(err, li::NO_PROJECT_FILE);
}

#[test]
fn the_interface_list_shows_who_takes_the_work_on_each_device_and_has_the_rows_of_the_device_list() {
    use kxproject::{Assignment, Company, DeviceScopes, Party, PartyRole, Scope};
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-list-interfaces");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-list-interfaces");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };

    // a device of the sample with a plant, from the device list
    let devices = super::preview(&mut s, Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None }, li::shipped_def("geraete").unwrap()).unwrap().data;
    let col = |h: &str| devices.headers.iter().position(|x| x == h).unwrap();
    let row = devices.rows.iter().find(|r| !r[col("Anlage")].trim_start_matches('=').is_empty()).expect("a device with a plant");
    let (code, tag) = (row[col("Anlage")].trim_start_matches('=').to_string(), row[col("Kennzeichen")].trim_start_matches('-').to_string());

    // the project: the plant of that device; the installer supplies and wires, the client supplies this one device
    let mut p = Project::new();
    let company = |p: &mut Project, name: &str| match add(p, Object::Company(Company { name: name.into(), ..Company::default() })) {
        ObjectId::Company(c) => c,
        _ => unreachable!(),
    };
    let (muster, client_co) = (company(&mut p, "Elektro Muster AG"), company(&mut p, "Gemeinde Nord"));
    let ObjectId::Trade(heating) = add(&mut p, Object::Trade(Trade { code: "H".into(), name: "Heizung".into(), bkp: "24".into() })) else { unreachable!() };
    let ObjectId::Party(installer) = add(&mut p, Object::Party(Party { role: PartyRole::Installer, company: muster, contacts: vec![], trade: None })) else { unreachable!() };
    let ObjectId::Party(client) = add(&mut p, Object::Party(Party { role: PartyRole::Client, company: client_co, contacts: vec![], trade: None })) else { unreachable!() };
    add(
        &mut p,
        Object::Plant(Plant {
            code: code.clone(),
            name: "Heizgruppe".into(),
            trade: Some(heating),
            scopes: vec![Assignment { scope: Scope::Supply, party: installer }, Assignment { scope: Scope::Wiring, party: installer }],
            devices: vec![DeviceScopes { tag: tag.clone(), scopes: vec![Assignment { scope: Scope::Supply, party: client }] }],
            ..Plant::default()
        }),
    );

    let def = li::presets().iter().find(|d| d.id == "schnittstellen").expect("the interface list");
    assert!(li::problems(def).is_empty(), "{:?}", li::problems(def));
    let list = super::preview(&mut s, Sources { plant: None, articles: &paths, project: Some(&p), channels: None, schematic: None }, def).unwrap().data;
    assert_eq!(list.rows.len(), devices.rows.len(), "one row per device, as the device list");
    let col = |h: &str| list.headers.iter().position(|x| x == h).unwrap();
    let get = |tag_of: &str| list.rows.iter().find(|r| r[col("Anlage")] == format!("={code}") && r[col("Kennzeichen")] == format!("-{tag_of}")).unwrap();
    let own = get(&tag);
    assert_eq!((own[col("Gewerk")].as_str(), own[col("Lieferung")].as_str(), own[col("Verdrahtung")].as_str(), own[col("Montage")].as_str()), ("Heizung", "Gemeinde Nord", "Elektro Muster AG", "–"));
    if let Some(other) = list.rows.iter().find(|r| r[col("Anlage")] == format!("={code}") && r[col("Kennzeichen")] != format!("-{tag}")) {
        assert_eq!(other[col("Lieferung")], "Elektro Muster AG", "the rest as the plant");
    }
    // a device of a plant the project does not know shows that it has no trade
    assert!(list.rows.iter().all(|r| !r[col("Gewerk")].is_empty()));
}

/// The issue list is a definition over the documents of the issues: which party holds which revision of each sheet, and
/// whether a newer one exists since.
#[test]
fn the_issue_list_shows_which_party_holds_which_revision() {
    use kxproject::{Company, Document, Issue, IssuePurpose, IssuedDoc, Party, PartyRole};
    let mut p = Project::new();
    let ObjectId::Company(c) = add(&mut p, Object::Company(Company { name: "Elektro Muster AG".into(), ..Company::default() })) else { unreachable!() };
    let ObjectId::Party(to) = add(&mut p, Object::Party(Party { role: PartyRole::Installer, company: c, contacts: vec![], trade: None })) else { unreachable!() };
    let doc = |n: &str, rev: &str| Object::Document(Document { number: n.into(), title: format!("Blatt {n}"), dcc: "EFS".into(), revision: rev.into(), ..Document::default() });
    let ObjectId::Document(a) = add(&mut p, doc("104", "B")) else { unreachable!() };
    let ObjectId::Document(b) = add(&mut p, doc("102", "A")) else { unreachable!() };
    let items = vec![IssuedDoc { document: a, revision: "A".into() }, IssuedDoc { document: b, revision: "A".into() }];
    add(&mut p, Object::Issue(Issue { date: Date::new(2026, 12, 1), to, purpose: IssuePurpose::Execution, items }));

    let def = li::presets().iter().find(|d| d.id == "ausgabeliste").expect("the issue list preset").clone();
    assert!(li::problems(&def).is_empty(), "{:?}", li::problems(&def));
    let recs = li::project_subject_records(&p, kxproject::fields::Subject::IssuedDoc, None).unwrap();
    let out = li::run(&def, &recs);
    let col = |h: &str| out.headers.iter().position(|x| x == h).unwrap();
    let rows: Vec<(String, String, String, String, String)> =
        out.rows.iter().map(|r| (r[col("Dokument")].clone(), r[col("Empfänger")].clone(), r[col("Index versandt")].clone(), r[col("Index aktuell")].clone(), r[col("Stand")].clone())).collect();
    assert_eq!(
        rows,
        vec![("102".into(), "Elektro Muster AG".into(), "A".into(), "A".into(), "aktuell".into()), ("104".into(), "Elektro Muster AG".into(), "A".into(), "B".into(), "überholt".into()),]
    );
    assert_eq!(out.rows[0][col("Zweck")], "Zur Ausführung");
    assert!(li::project_subject_records(&p, kxproject::fields::Subject::OfferPosition, None).unwrap().is_empty());
}

/// The room list reads the rooms of an IFC model with the area and height the model gave them.
#[test]
fn the_room_list_shows_area_and_height_from_the_ifc_model() {
    let mut p = Project::new();
    let model = kxproject::ifc::read(include_str!("../../../../../kxproject/tests/it/project/mehrzweckhalle.ifc")).unwrap();
    kxproject::ifc::import(&mut p, &model).unwrap();
    let def = li::presets().iter().find(|d| d.id == "raumliste").expect("the room list preset").clone();
    assert!(li::problems(&def).is_empty(), "{:?}", li::problems(&def));
    let recs = li::project_subject_records(&p, kxproject::fields::Subject::Object(ObjectKind::Space), None).unwrap();
    let out = li::run(&def, &recs);
    assert_eq!(out.rows.len(), 7, "rooms only");
    let row = |code: &str| out.rows.iter().find(|r| r[0] == code).unwrap().clone();
    assert_eq!(row("E.01"), vec!["E.01", "Halle", "EG", "Sport", "612.5", "7"]);
    assert_eq!(row("E.03")[4..], ["21.5", "–"]);
}
