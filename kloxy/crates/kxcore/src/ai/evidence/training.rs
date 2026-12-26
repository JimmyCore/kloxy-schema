//! Independent signal and drawing checks on the original public training briefs.
use crate::Workspace;
use kxproject::{IoKind, ObjectId};
use serde::Serialize;
use serde_json::json;
use serde_json::Value;
use std::collections::BTreeMap;

pub const PRESETS: &[&str] = &["h01-ch", "h01-compact", "l01-ch", "l01-compact", "k01-ch", "k01-compact", "r01-ch", "r01-compact", "combined-ch", "combined-compact"];

fn expected(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "l01" => &["L01.KL001.Y01", "L01.KL002.Y01", "L01.KL003.Y01", "L01.VE001.S01", "L01.VE001.R01", "L01.VE002.S01", "L01.VE002.R01", "L01.TF001.X01", "L01.TF002.X01"],
        "k01" => &["K01.RV001.Y01", "K01.TF001.X01", "K01.TF002.X01"],
        "r01" => &["R01.CO001.X01"],
        "combined" => &["H02.PU001.R01", "H02.PU001.S01", "H02.RV001.Y01", "H02.TF001.X01", "L02.TF001.X01", "L02.VE001.R01", "L02.VE001.S01"],
        _ => return None,
    })
}

#[derive(Serialize)]
pub struct DrawingReview {
    pub revision: String,
    pub paths: Vec<SignalPath>,
    pub records: Value,
    pub issued: bool,
}

#[derive(Serialize)]
pub struct SignalPath {
    pub point: String,
    pub key: String,
    pub principle: i64,
    pub field: i64,
    pub pin: String,
    pub endpoint: String,
    pub assignment: &'static str,
}

fn unique<T>(mut choices: impl Iterator<Item = T>) -> Option<T> {
    let value = choices.next()?;
    choices.next().is_none().then_some(value)
}

fn observe(w: &Workspace, sheets: &[(i64, std::sync::Arc<kxmodel::Sheet>)], key: &str, bus: bool, point: ObjectId) -> Option<SignalPath> {
    let (equipment, function) = key.rsplit_once('.')?;
    let (_, tag) = equipment.split_once('.')?;
    let pin = if bus { "BUS" } else { function.get(..1)? };
    let devices = w.doc.devices();
    let (field, sheet, device) = unique(
        sheets
            .iter()
            .flat_map(|(page, sheet)| sheet.devices.iter().map(move |d| (*page, sheet, d)))
            .filter(|(_, _, d)| d.tag() == tag && d.texts.iter().any(|t| t.field == kxmodel::Field::Text(3) && t.text == equipment)),
    )?;
    let source = device.placement?;
    let view = unique(devices.placements().iter().filter(|p| p.master == Some(source) && w.doc.is_principle_sheet(p.page)))?;
    let terminal = unique(device.pins.iter().filter(|p| p.name == pin))?;
    let net = sheet.net_of(terminal.id)?;
    let section = sheet.nets.get(net)?;
    if section.pins.len() != 2 || section.wires.is_empty() {
        return None;
    }
    let port = if bus { "BUS" } else { "IO" };
    let endpoint = unique(sheet.devices.iter().filter(|d| d.id != device.id && d.pins.iter().any(|p| p.name == port && sheet.net_of(p.id) == Some(net))))?;
    let text = unique(endpoint.texts.iter().filter(|t| t.field == kxmodel::Field::Text(3)))?.text.as_str();
    if text != if bus { "Bus offen" } else { key } {
        return None;
    }
    Some(SignalPath { point: point.code(), key: key.to_owned(), principle: view.page, field, pin: pin.into(), endpoint: endpoint.tag(), assignment: if bus { "busOpen" } else { "channelOpen" } })
}

/// Reconcile every expected point with its immutable identity, list projection and real wire.
/// The examples stop at unassigned I/O. No field signal is evidence of commissioned hardware.
pub fn review(w: &mut Workspace, preset: &str) -> Result<DrawingReview, String> {
    let (kind, layout) = preset.split_once('-').ok_or("Vorlage fehlt.")?;
    let keys = expected(kind).ok_or("Unbekannte Vorlage.")?;
    let base = match layout {
        "ch" => 100,
        "compact" => 500,
        _ => return Err("Unbekannte Blattstruktur.".into()),
    };
    if !w.doc.is_principle_sheet(base + 1) {
        return Err("Blattstruktur stimmt nicht.".into());
    }
    let revision = format!("{}/{}", w.doc.project_revision(), w.doc.gen);
    let table = w.doc.table_data("datenpunkte")?;
    let project = &w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project;
    if kind == "r01" && project.planning().items().get("R01").and_then(|i| i.quantity) != Some(24) {
        return Err("Raumanzahl fehlt.".into());
    }
    let objects = project.objects();
    let mut points = BTreeMap::new();
    for (id, p) in objects.data_points.iter() {
        let plant = objects.plants.get(p.plant).ok_or("Anlage fehlt.")?;
        if points.insert(p.key(&plant.code), (ObjectId::from(id), p)).is_some() {
            return Err("Mehrdeutiger Datenpunkt.".into());
        }
    }
    if points.len() != keys.len() || table.rows.len() != keys.len() {
        return Err("Datenpunktanzahl stimmt nicht.".into());
    }
    let pages = w.doc.page_nums();
    if pages.len() != if kind == "combined" { 5 } else { 3 } {
        return Err("Blattanzahl stimmt nicht.".into());
    }
    let sheets = pages.into_iter().filter(|n| *n != 1 && !w.doc.is_principle_sheet(*n)).filter_map(|n| Some((n, w.doc.model(n)?))).collect::<Vec<_>>();
    let mut paths = Vec::new();
    for &key in keys {
        let &(id, p) = points.get(key).ok_or_else(|| format!("{key} fehlt."))?;
        let bus = key.starts_with("H02.PU001.");
        if p.io != if bus { IoKind::Bus } else { p.function.io() } {
            return Err(format!("{key} hat einen falschen Signaltyp."));
        }
        let row = unique(table.refs.iter().zip(&table.rows).filter(|(r, _)| r.objects == [id])).ok_or_else(|| format!("{key} ohne eindeutigen Listeneintrag."))?.1;
        for (name, want) in ["Anlage", "Aggregat", "Datenpunkt"].into_iter().zip(key.split('.')) {
            let actual = table.headers.iter().position(|h| h == name).and_then(|i| row.get(i));
            if actual.map(String::as_str) != Some(want) {
                return Err(format!("{key} fehlt in {name}."));
            }
        }
        paths.push(observe(w, &sheets, key, bus, id).ok_or_else(|| format!("{key} ohne eindeutigen Anschlusspfad."))?);
    }
    let records = kxdocs::revisions::issue::list_evidence(&revision, "datenpunkte", &table)?;
    Ok(DrawingReview { revision, paths, records, issued: false })
}

// A controller output must drive the reviewed device input, including the offset.
fn command_matches(facts: &[kxcatalog::equipment::evidence::Fact], range: Option<&str>) -> bool {
    use kxcatalog::{equipment::evidence::Fact, ConnRole};
    let Some(function) = unique(facts.iter().filter_map(|f| match f {
        Fact::Endpoint { name, function, role: ConnRole::SignalIn, .. } if name == "Y" => Some(function),
        _ => None,
    })) else {
        return false;
    };
    facts.iter().any(|f| matches!(f, Fact::Signal{function: name,code} if name == function && Some(code.as_str()) == range))
}

/// Compare the current editable drawing with its bound planning evidence.
/// Missing project decisions are reported separately from contradictory signals.
pub fn interfaces(w: &Workspace) -> Result<Value, String> {
    use kxproject::planning::{Kind, Property, Value as Fact};
    let link = w.doc.project.as_ref().ok_or("Projekt fehlt.")?;
    let p = &link.project;
    let store = w.doc.kloxy.as_ref().ok_or("Zeichnung fehlt.")?;
    let drawing = p.objects().schematics.get(link.schematic).ok_or("Projektzeichnung fehlt.")?;
    use kxmodel::edit::{Book, Store};
    let mut by_device = BTreeMap::<String, Vec<_>>::new();
    for mapping in crate::jobs::verified_mappings(store, drawing) {
        let Some(view) = &mapping.principle else { continue };
        let (Some(field), Some(process), Some(sheet)) = (store.head(mapping.sheet), store.head(view.sheet), store.sheet(mapping.sheet)) else { continue };
        let plant = field.plant.trim_start_matches('=');
        if plant.is_empty() || plant != process.plant.trim_start_matches('=') {
            continue;
        }
        let Some(device) = sheet.placement(mapping.placement) else { continue };
        by_device.entry(format!("{plant}.{}", device.tag())).or_default().push(mapping);
    }
    let bindings_for = |key: &str| {
        by_device.get(key).into_iter().flatten().map(|m| json!({"article":m.article,"version":m.version,"variant":m.variant,"pack":drawing.product_pack,"placement":m.placement})).collect::<Vec<_>>()
    };
    let mut rows = Vec::new();
    let mut conflicts = 0;
    for (source, item) in p.planning().items() {
        if item.kind == Kind::RoomType {
            let prefix = format!("{source}.");
            let signals = p
                .objects()
                .data_points
                .iter()
                .filter_map(|(id, d)| {
                    let plant = p.objects().plants.get(d.plant)?;
                    let key = d.key(&plant.code);
                    key.starts_with(&prefix).then(|| (key, json!({"id":id,"signal":d.signal})))
                })
                .collect::<BTreeMap<_, _>>();
            let bindings = if signals.contains_key(&format!("{source}.CO001.X01")) && p.objects().plants.iter().any(|(_, plant)| plant.code == *source && plant.schematic == Some(link.schematic)) {
                bindings_for(&format!("{source}.CO001"))
            } else {
                vec![]
            };
            rows.push(json!({"role":source,"source":item.origin,"quantity":item.quantity,"device":format!("{source}.CO001"),"signals":signals,"range":"notRequired","bindings":bindings}));
            continue;
        }
        let Some(ObjectId::Aggregate(id)) = item.binding else { continue };
        let a = p.objects().aggregates.get(id).ok_or("Gebundenes Gerät fehlt.")?;
        let plant = p.objects().plants.get(a.plant).ok_or("Anlage fehlt.")?;
        let tag = a.tag();
        let key = format!("{}.{}", plant.code, tag);
        let signals = p
            .objects()
            .data_points
            .iter()
            .filter(|(_, d)| d.plant == a.plant && d.aggregate == tag)
            .map(|(id, d)| (d.key(&plant.code), json!({"id":id,"signal":d.signal})))
            .collect::<BTreeMap<_, _>>();
        let mut state = "notRequired";
        let mut requested = None;
        if matches!(item.kind, Kind::Valve | Kind::Damper) {
            state = "missing";
            if let Some(choice) = item.fields.get(&Property::Actuation) {
                if !choice.alternatives.is_empty() {
                    state = "conflict";
                } else if !choice.deferred && matches!(choice.status, kxproject::planning::Status::Proposed | kxproject::planning::Status::Confirmed) {
                    if let Some(Fact::Text(code)) = &choice.selected.value {
                        requested = Some(code.as_str());
                        state = if !matches!(code.as_str(), "0-10V" | "2-10V") {
                            "unsupported"
                        } else if !signals.contains_key(&format!("{key}.Y01")) || signals.values().any(|v| v["signal"].as_str() != Some(code.as_str())) {
                            "conflict"
                        } else {
                            "matched"
                        };
                    }
                }
            }
        }
        if state == "matched" && by_device.get(&key).is_some_and(|mappings| mappings.iter().any(|m| !command_matches(&m.facts, requested))) {
            state = "conflict";
        }
        if matches!(state, "conflict" | "unsupported") {
            conflicts += 1;
        }
        let bindings = if plant.schematic == Some(link.schematic) { bindings_for(&key) } else { vec![] };
        rows.push(json!({"role":source,"source":item.origin,"device":key,"signals":signals,"requested":requested,"range":state,"bindings":bindings}));
    }
    let uncovered = rows.iter().filter(|r| r["bindings"].as_array().is_some_and(Vec::is_empty)).map(|r| r["role"].clone()).collect::<Vec<_>>();
    Ok(json!({"revision":w.doc.project_revision(),"profile":p.head().standard_profile,"version":p.head().standard_version,"uncovered":uncovered,"roles":rows,"conflicts":conflicts,"issued":false}))
}

/// Replay an interpreted public brief in an isolated editor without contacting a provider.
pub fn replay(path: &std::path::Path, preset: &str, base: &str, brief: &str, requests: &[Value]) -> Result<(Vec<Value>, Value), String> {
    let _settings = crate::settings::SettingsHere::enter();
    let mut w = Workspace::open(path);
    let task = w.ai_new_task(1).ok_or("Auftrag fehlt.")?;
    let session = w.ai.sessions.iter_mut().find(|s| s.id == task).ok_or("Sitzung fehlt.")?;
    session.ctx_page = *w.doc.page_nums().first().ok_or("Blatt fehlt.")?;
    session.push(kxagents::agents::Who::User, brief, vec![]);
    let revision = w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project.planning_revision();
    let mut decisions = Vec::new();
    for request in requests {
        let study = json!({"kind":"advice","data":{"revision":revision,"request":request}});
        let (value, _) = w.ai_tool(task, "engineering_planning", &json!({"study":study.to_string()}))?;
        let card = w.ai_snapshot().sessions.into_iter().find(|s| s.id == task).and_then(|s| s.planning).ok_or("Entscheid fehlt.")?;
        if card["revision"] != revision || card["next"] != value["next"] || card["available"] != value["available"] || w.proposal_open() {
            return Err("Planungsentscheid weicht ab.".into());
        }
        decisions.push(value);
    }
    Ok((decisions, super::functions::inspect(&mut w, preset, base)?))
}
