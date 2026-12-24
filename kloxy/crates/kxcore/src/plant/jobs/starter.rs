//! Sheet construction for fresh private drafts and original training examples.
mod connections;
mod descriptions;
pub(super) mod examples;
mod symbols;
use super::{HeatingInput, Starter, GENERATION_SHEET_STRUCTURE};
use crate::Workspace;
use connections::{electrical, hydraulic};
use kxmodel::{
    edit::{Book, Edit, HeadData, SheetEdit, Store},
    ElementId, Field, PlacementId, SheetKind, P,
};
use kxproject::{
    planning::{Action, Authority, Request, Target},
    Aggregate, DataPoint, Edit as ProjectEdit, Object, ObjectId, Plant, PointFunction,
};
use kxsdk::api::{
    ops,
    plant::sheet_plan::{default_width, plan_sheets},
    standard::sheet_structure::SheetRole,
};
use serde_json::{json, Value};

type Drawing = kxkxp::store::Project;

struct Equipment {
    id: &'static str,
    code: &'static str,
    number: &'static str,
    name: &'static str,
    kind: &'static str,
}

const MIXED: [Equipment; 4] = [
    Equipment { id: "H01.PU001", code: "PU", number: "001", name: "Heizkreispumpe", kind: "pump" },
    Equipment { id: "H01.V01", code: "MV", number: "001", name: "Dreiweg-Mischventil", kind: "valve" },
    Equipment { id: "H01.T01", code: "TF", number: "001", name: "Vorlauftemperatur nach Mischung", kind: "sensor" },
    Equipment { id: "H01.T02", code: "TF", number: "002", name: "Rücklauftemperatur", kind: "sensor" },
];

pub(super) fn inputs(Starter::MixedHeatingV1: Starter) -> (HeatingInput, Value) {
    let binding = HeatingInput {
        project: "school".into(),
        input: "heating".into(),
        version: "1".into(),
        group_key: "heating/main".into(),
        group_id: "H01".into(),
        pump_key: "circulation".into(),
        pump_id: MIXED[0].id.into(),
    };
    let mut rows = vec![json!({"id":"H01","kind":"plant","name":"Heizgruppe gemischt","key":"medium","value":"Wasser"})];
    for item in &MIXED {
        let mut row = json!({"id":item.id,"parent":"H01","name":item.name,"kind":item.kind});
        let (key, value) = if item.kind == "valve" { ("actuation", "2-10V") } else { ("communication", "wired") };
        row["key"] = json!(key);
        row["value"] = json!(value);
        rows.push(row);
    }
    for row in &mut rows {
        row["input"] = json!("brief");
        row["document"] = json!("Kloxy CH · Übungsanlage");
        row["version"] = json!(binding.version);
        row["location"] = row["id"].clone();
        row["author"] = json!("Kloxy");
    }
    (binding, json!({"target":"brief","rows":rows}))
}

fn register(w: &mut Workspace, plant_name: &str, names: &[String; 4]) -> Result<Vec<String>, String> {
    let mut points = Vec::new();
    let mut links = Vec::new();
    w.doc.objects_commit(|p, schematic| {
        let mut changes = Vec::new();
        let mut add = |obj| -> Result<ObjectId, String> {
            let a = p.apply(&ProjectEdit::Add(obj)).map_err(|e| e.to_string())?;
            changes.push(a.delta);
            a.new.ok_or_else(|| "Kennung fehlt.".into())
        };
        let group = add(Object::Plant(Plant { code: "H01".into(), name: plant_name.into(), schematic, ..Default::default() }))?;
        let ObjectId::Plant(plant) = group else { return Err("Anlage fehlt.".into()) };
        links.push(Action::Bind { id: "H01".into(), object: group });
        for (item, name) in MIXED.iter().zip(names) {
            let obj = add(Object::Aggregate(Aggregate { plant, code: item.code.into(), number: item.number.into(), name: name.clone(), ..Default::default() }))?;
            links.push(Action::Bind { id: item.id.into(), object: obj });
        }
        use PointFunction::*;
        for (aggregate, function, text, signal) in [
            ("PU001", Switch, "Freigabe", ""),
            ("PU001", Feedback, "Betrieb", ""),
            ("MV001", Setpoint, "Stellbefehl", "2-10V"),
            ("MV001", Measure, "Stellung", "2-10V"),
            ("TF001", Measure, "Vorlauf", ""),
            ("TF002", Measure, "Rücklauf", ""),
        ] {
            let point = DataPoint { plant, aggregate: aggregate.into(), function, io: function.io(), number: 1, signal: signal.into(), text: text.into(), ..Default::default() };
            points.push(point.key("H01"));
            add(Object::DataPoint(point))?;
        }
        changes.push(descriptions::propose(p, plant)?);
        Ok((changes, "Heizgruppe erstellt.".into()))
    })?;
    bind(w, links)?;
    Ok(points)
}

fn bind(w: &mut Workspace, links: Vec<Action>) -> Result<(), String> {
    let request = Request { revision: w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project.planning_revision(), target: Target::Brief, actions: links };
    let view = w.planning_preview(&request, Authority::Planner)?;
    w.planning_commit(&request, Authority::Planner, view["token"].as_str().ok_or("Vorschau fehlt.")?)?;
    Ok(())
}

pub(super) fn draw(w: &mut Workspace, Starter::MixedHeatingV1: Starter) -> Result<(), String> {
    draw_mixed(w, "Heizgruppe gemischt", None).map(drop)
}

pub(super) fn draw_mixed(w: &mut Workspace, title: &str, power_w: Option<u32>) -> Result<Value, String> {
    let plan = w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project.planning();
    let mut names = [String::new(), String::new(), String::new(), String::new()];
    for (slot, item) in names.iter_mut().zip(&MIXED) {
        *slot = plan.items().get(item.id).ok_or("Gerät fehlt.")?.name.clone();
    }
    let plant_name = plan.items().get("H01").ok_or("Heizgruppe fehlt.")?.name.clone();
    let points = register(w, &plant_name, &names)?;
    let mut layout = GENERATION_SHEET_STRUCTURE.value_in(&w.doc);
    for rule in &mut layout.rules {
        if matches!(rule.role, SheetRole::Field | SheetRole::Control) {
            rule.always = true;
        }
    }
    let plan = plan_sheets(&w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project, &[], &layout, &[], &default_width)?;
    let page = |role| plan.sheets.iter().find(|s| s.role == role && s.plant == "H01").map(|s| s.number).ok_or("Blattrolle fehlt.");
    let control = page(SheetRole::Control)?;
    let (principle, field) = (page(SheetRole::Principle)?, page(SheetRole::Field)?);
    let k = w.doc.kloxy.as_mut().ok_or("KXS fehlt.")?;
    let original = k.open_sheet(1).ok_or("Startblatt fehlt.")?;
    for n in [principle, control, field] {
        let title = if n == principle {
            "Heizgruppe · Prinzip"
        } else if n == control {
            "Heizgruppe · Eingänge"
        } else {
            "Heizgruppe · Feldanschlüsse"
        };
        add_page(k, original, n, title, "H01", if n == principle { SheetKind::Principle } else { SheetKind::Electrical })?;
    }
    label(k, 1, [80., 670.], &format!("H01    /    {title}"), 26.)?;
    label(k, 1, [80., 580.], &format!("{principle}     Prinzipschema Wasser"), 16.)?;
    label(k, 1, [80., 530.], &format!("{field}     Elektro und I/O"), 16.)?;
    let note = power_w.map_or_else(|| "Kloxy Schema CH    ·    Übungsentwurf    /    Version 1".to_string(), |watts| format!("Entwurf    ·    Pumpenleistung {watts} W    ·    Ventil 2–10 V"));
    label(k, 1, [80., 390.], &note, 13.)?;
    label(k, 1, [80., 480.], &format!("{control}     Betriebsrückmeldung · Eingänge"), 16.)?;
    let masters = electrical(k, field, control, &points, &names)?;
    hydraulic(k, principle, &masters, &names)?;
    Ok(
        json!({"plant":"H01","title":title,"sheets":{"principle":principle,"control":control,"field":field},"points":points,"devices":masters,"input":{"point":points[1],"address":"E0"},"verified":false}),
    )
}

fn label(k: &mut Drawing, page: i64, at: P, text: &str, size: f64) -> Result<(), String> {
    ops::apply(k, page, |sheet| Edit::AddText { sheet, at, text: text.into(), size }).map(|_| ()).map_err(|e| e.to_string())
}

fn put(k: &mut Drawing, page: i64, def: &kxmodel::symbol::SymbolDefinition, at: P, tag: Option<&str>) -> Result<(ElementId, PlacementId), String> {
    let ids = ops::place(k, page, def, at, tag).map_err(|e| format!("{} · {e}", def.name))?;
    let sheet = k.open_sheet(page).ok_or("Blatt fehlt.")?;
    let model = Store::sheet(k, sheet).ok_or("Blatt fehlt.")?;
    let device = model.devices.iter().find(|d| ids.contains(&d.id)).ok_or("Gerät fehlt.")?;
    Ok((device.id, device.placement.ok_or("Platzierung fehlt.")?))
}

fn path(k: &mut Drawing, page: i64, points: &[P]) -> Result<(), String> {
    let pieces: Vec<_> = points.windows(2).map(|p| (p[0], p[1])).collect();
    if ops::add_wires(k, page, &pieces, None, true).is_empty() {
        return Err("Verbindung fehlt.".into());
    }
    Ok(())
}

fn add_page(k: &mut Drawing, original: kxmodel::SheetId, n: i64, title: &str, plant: &str, kind: SheetKind) -> Result<(), String> {
    k.apply_sheet(&SheetEdit::Copy { sheet: original, number: n, title: title.into(), swaps: vec![], along: vec![] }).map_err(String::from)?;
    let sheet = k.open_sheet(n).ok_or("Blatt fehlt.")?;
    k.apply_sheet(&SheetEdit::SetHead { sheet, head: HeadData { title: title.into(), plant: plant.into(), place: String::new(), index: String::new(), created: String::new() } })
        .map_err(String::from)?;
    k.set_sheet_kind(sheet, Some(kind)).map_err(|e| e.to_string())?;
    label(k, n, [70., 770.], title, 23.)?;
    label(k, n, [70., 60.], "Entwurf    ·    Antrieb und Schutz prüfen    ·    Keine Ausführungsfreigabe", 12.)?;

    Ok(())
}
