//! Fixed company cases are selected by the host. Scripts cannot replace the expected paths.
use super::{heating, training, Evidence, Status};
use crate::Workspace;
use kxproject::planning::{Property, Value as Fact};
use serde::Serialize;
use serde_json::{json, Value};

struct Function {
    description: &'static str,
    reference: &'static str,
    measured: &'static str,
    outputs: &'static [&'static str],
    observations: &'static [&'static str],
    open: &'static [&'static str],
    sensors: &'static [(&'static str, &'static str)],
}

fn contract(kind: &str) -> Option<Function> {
    Some(match kind {
        "h01" => Function {
            description: "Vorlauf nach Mischung regeln",
            reference: "Vorlaufsollwert",
            measured: "H01.TF001.X01",
            outputs: &["H01.MV001.Y01", "H01.PU001.S01"],
            observations: &["H01.TF002.X01", "H01.PU001.R01", "H01.MV001.X01"],
            open: &["setpoint", "pumpRating", "operatingModes"],
            sensors: &[("H01.T01", "TF001"), ("H01.T02", "TF002")],
        },
        "l01" => Function {
            description: "Wärmerückgewinnung nach Zulufttemperatur anfordern",
            reference: "WRG-Anforderung",
            measured: "L01.TF001.X01",
            outputs: &["L01.KL003.Y01", "L01.VE001.S01", "L01.VE002.S01"],
            observations: &["L01.TF002.X01", "L01.VE001.R01", "L01.VE002.R01"],
            open: &["stageOrder", "bypassFeedback", "operatingModes"],
            sensors: &[("L01.T01", "TF001"), ("L01.T02", "TF002")],
        },
        "k01" => Function {
            description: "Kühlregister mit Durchgangsventil",
            reference: "Kühlbedarf",
            measured: "K01.TF001.X01",
            outputs: &["K01.RV001.Y01"],
            observations: &["K01.TF002.X01"],
            open: &["demandSource", "valveAuthority", "operatingModes"],
            sensors: &[("K01.T01", "TF001"), ("K01.T02", "TF002")],
        },
        "r01" => Function {
            description: "Raumluft erfassen, Zimmer 07 ohne Kühlung",
            reference: "Raumbelegung",
            measured: "R01.CO001.X01",
            outputs: &[],
            observations: &[],
            open: &["zoneAllocation", "roomIdentities", "operatingModes"],
            sensors: &[],
        },
        "combined" => Function {
            description: "Heizregister mit getrennter Wasser- und Luftmessung",
            reference: "Heizbedarf",
            measured: "L02.TF001.X01",
            outputs: &["H02.RV001.Y01", "H02.PU001.S01", "L02.VE001.S01"],
            observations: &["H02.TF001.X01", "H02.PU001.R01", "L02.VE001.R01"],
            open: &["busAddress", "operatingModes"],
            sensors: &[("H02.T01", "TF001"), ("L02.T01", "TF001")],
        },
        _ => return None,
    })
}

#[derive(Serialize)]
pub struct Check {
    rule: &'static str,
    source: &'static str,
    object: String,
    field: &'static str,
    status: Status,
    expected: Value,
    observed: Value,
}

impl Check {
    fn compare(rule: &'static str, object: &str, field: &'static str, expected: Value, observed: Value) -> Self {
        let status = if observed.is_null() {
            Status::Unverified
        } else if observed == expected {
            Status::Verified
        } else {
            Status::Failed
        };
        Self { rule, source: "company", object: object.into(), field, status, expected, observed }
    }
}

pub(super) fn pump_bus(w: &Workspace, p: &kxproject::Project) -> Option<Value> {
    use kxproject::{bus::BusProblem, ObjectId};
    let t = p.objects();
    let code = "H02";
    let (plant, _) = t.plants.iter().find(|(_, v)| v.code == code)?;
    let mut points = t.data_points.iter().filter(|(_, point)| point.plant == plant && point.aggregate == "PU001");
    let (_, first) = points.next()?;
    let (_, second) = points.next()?;
    let device = first.device?;
    let bus = t.bus_devices.get(device)?;
    let aggregate = t.aggregates.get(bus.aggregate?)?;
    if aggregate.plant != plant
        || aggregate.tag() != "PU001"
        || points.next().is_some()
        || bus.address.trim().is_empty()
        || bus.segment.is_none()
        || [first, second].into_iter().any(|point| point.io != kxproject::IoKind::Bus || point.device != Some(device) || point.address.trim().is_empty())
        || !matches!((first.code().as_str(), second.code().as_str()), ("S01", "R01") | ("R01", "S01"))
        || first.address.trim() == second.address.trim()
    {
        return None;
    }
    if w.doc
        .engineering_bus_check()
        .ok()?
        .iter()
        .any(|b| b.object == ObjectId::BusDevice(device) && matches!(b.problem, BusProblem::BadAddress | BusProblem::NoAddress | BusProblem::DuplicateAddress | BusProblem::WrongProfile))
    {
        return None;
    }
    Some(json!([first, second].map(|d| json!({"device":device,"station":bus.address,"point":d.key(code),"address":d.address}))))
}
fn room_scope(w: &Workspace) -> Option<Value> {
    let plan = w.doc.project.as_ref()?.project.planning();
    let rooms = plan.items().get("R01")?;
    let excluded = plan.items().get("R01.07")?;
    let cooling = |id| plan.effective(id, Property::Cooling).and_then(|(_, d)| (!d.deferred && d.alternatives.is_empty()).then_some(d.selected.value.as_ref()).flatten());
    let count = rooms.quantity?;
    let ok = excluded.parent.as_deref() == Some("R01")
        && cooling("R01") == Some(&Fact::Flag(true))
        && cooling("R01.07") == Some(&Fact::Flag(false))
        && (plan.items().iter().filter(|(_, i)| i.parent.as_deref() == Some("R01")).count() == 1
            || super::obligations::resolve(w, &w.doc.project.as_ref()?.project, "R01", "roomIdentities").is_some());
    Some(json!({"planned":count,"coolingDemands":if ok{count.checked_sub(1)}else{None},"exception":"R01.07"}))
}

/// Compare the two actual port identities within one sheet. A label or crossing cannot satisfy a path.
fn port(w: &Workspace, key: &str, name: &str) -> Option<(String, i64, u32, u32)> {
    let binding = w.doc.project.as_ref()?.project.planning().items().get(key)?.binding?;
    let trace = w.equipment_trace(binding).ok()?;
    if trace.candidates != [binding.code()] {
        return None;
    }
    let mut ports = trace.facts.iter().filter_map(|fact| match fact {
        Evidence::Port { page, pin, name: n, peers, connected: true, .. } if n == name && peers.len() == 1 => Some((*page, *pin, peers[0])),
        _ => None,
    });
    let (page, pin, peer) = ports.next()?;
    ports.next().is_none().then_some((trace.tag, page, pin, peer))
}

fn process(w: &Workspace, f: &Function, checks: &mut Vec<Check>) -> Result<(), String> {
    for &(key, tag) in f.sensors {
        let (name, anchor, other) = match key {
            "H01.T01" => ("P1", "H01.PU001", "P2"),
            "H01.T02" => ("P1", "H01.V01", "P3"),
            "L01.T01" => ("P1", "L01.F01", "P2"),
            "L01.T02" => ("P1", "L01.F02", "P2"),
            "K01.T01" => ("P1", "K01.V01", "P2"),
            "K01.T02" => ("P2", "K01.T01", "P2"),
            "H02.T01" => ("P1", "H02.V01", "P2"),
            "L02.T01" => ("P1", "L02.F01", "P2"),
            _ => return Err("Unbekannte Messstelle.".into()),
        };
        let mut check = Check::compare("CH-PATH", key, "principle.branch", json!({"tag":tag,"port":name,"anchor":anchor,"peerPort":other}), Value::Null);
        if let (Some((actual, page, pin, peer)), Some((_, other_page, other_pin, back))) = (port(w, key, name), port(w, anchor, other)) {
            let linked = if key == "L02.T01" {
                let sheet = w.doc.model(page).ok_or("Register fehlt.")?;
                let ports = kxsdk::api::principle::ports::points_of(&sheet);
                let owner = |item| ports.iter().find(|(id, _, _)| id.as_u32() == item).and_then(|(_, _, p)| *p);
                owner(peer).is_some_and(|p| owner(back) == Some(p) && back != peer && sheet.placement(p).is_some_and(|s| s.master.is_none()))
            } else {
                peer == other_pin && back == pin
            };
            check.status = if actual == tag && page == other_page && linked { Status::Verified } else { Status::Failed };
            check.observed = json!({"tag":actual,"page":page,"pin":pin,"peer":peer,"anchorPage":other_page,"anchorPin":other_pin,"back":back});
        }
        checks.push(check);
    }
    Ok(())
}

fn verify_functions(w: &Workspace, project: &kxproject::Project, checks: &mut Vec<Check>) -> Vec<Value> {
    let mut results = vec![];
    for (id, plant) in project.objects().plants.iter() {
        let key = format!("{}-control", plant.code);
        let mut matches = plant.description.functions.iter().filter(|f| f.key == key);
        let Some(f) = matches.next().filter(|_| matches.next().is_none()) else {
            checks.push(Check::compare("CH-CONTROL", &plant.code, "description.function", json!(key), Value::Null));
            continue;
        };
        let point_key = |signal| project.objects().data_points.get(signal).filter(|p| p.plant == id).map(|p| p.key(&plant.code));
        let measured = format!("{}.{}.X01", plant.code, if plant.code == "R01" { "CO001" } else { "TF001" });
        checks.push(Check::compare("CH-CONTROL", &key, "description.point", json!(measured), json!(f.point.and_then(point_key))));
        for (signal, p) in project.objects().data_points.iter().filter(|(_, p)| p.plant == id) {
            let object = p.key(&plant.code);
            let mut clauses = f.clauses.iter().filter(|c| c.signal == Some(signal));
            let actual = clauses
                .next()
                .filter(|_| clauses.next().is_none())
                .filter(|c| !c.source.trim().is_empty() && !c.expected.trim().is_empty())
                .map(|c| json!({"kind":c.kind,"inputs":c.depends_on.iter().map(|p|point_key(*p)).collect::<Vec<_>>()}));
            let dependency = match p.code().as_str() {
                "R01" if p.aggregate == "KL003" => Some(format!("{}.KL003.Y01", plant.code)),
                "R01" => Some(format!("{}.{}.S01", plant.code, p.aggregate)),
                "Y01" if !matches!(p.aggregate.as_str(), "KL001" | "KL002") => Some(measured.clone()),
                _ => None,
            };
            let expected = json!({"kind":if dependency.is_some(){"dependency"}else{"state"},"inputs":dependency.into_iter().collect::<Vec<_>>()});
            checks.push(Check::compare("CH-CONTROL", &object, "description.clauses", expected, json!(actual)));
        }
        let test = project.protocol_with_connections(id, &w.ga_connections(id)).ok().and_then(|p| p.tests.into_iter().find(|t| t.id == format!("fn-{key}")));
        checks.push(Check::compare("CH-CONTROL", &key, "protocol.outdated", json!(false), json!(test.as_ref().map(|t| t.outdated))));
        results.push(json!({"plant":plant.code,"test":test,"overrides":plant.description.edits,"controllerTested":false}));
    }
    results
}

/// The independently observed DI is traced through the controller by the run-contact check.
fn field_paths(w: &mut Workspace, page: i64, checks: &mut Vec<Check>) {
    use kxsdk::api::tools::Endpoint;
    for (tag, pin, index, point) in [("PU001", "S", 1, "S01"), ("MV001", "Y", 3, "Y01"), ("MV001", "U", 4, "X01"), ("TF001", "X", 5, "X01"), ("TF002", "X", 6, "X01")] {
        let endpoint = |tag: String, pin: &str| Endpoint { page, tag, pin: pin.into() };
        let terminal = format!("X{index}");
        let path = [endpoint(tag.into(), pin), endpoint(terminal.clone(), "1a"), endpoint(terminal, "1b"), endpoint(format!("A{index}"), &format!("P{index}"))];
        let mut check = Check::compare("CH-PATH", &format!("H01.{tag}.{point}"), "field.terminals", json!(path), Value::Null);
        match super::path::inspect(w, &path, false) {
            Ok((actual, issues)) => {
                check.status = if issues.is_empty() { Status::Verified } else { Status::Failed };
                check.observed = json!({"path":actual,"issues":issues});
            }
            Err(reason) => check.observed = json!({"missing":reason}),
        }
        checks.push(check);
    }
}

/// Reconcile the reopened model, both views and the handover projection.
pub fn inspect(w: &mut Workspace, preset: &str, revision: &str) -> Result<Value, String> {
    let (kind, layout) = preset.split_once('-').ok_or("Profil fehlt.")?;
    let f = contract(kind).ok_or("Anlage nicht unterstützt.")?;
    if !training::PRESETS.contains(&preset) || revision.is_empty() {
        return Err("Unbekannter Prüfauftrag.".into());
    }
    let mut checks = vec![];
    let interfaces = training::interfaces(w)?;
    let mut links = vec![];
    let mut points = std::collections::BTreeMap::new();
    let p = &w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project;
    let protocols = verify_functions(w, p, &mut checks);
    let functions = p.functional_evidence();
    for (id, point) in p.objects().data_points.iter() {
        let plant = p.objects().plants.get(point.plant).ok_or("Anlage fehlt.")?;
        let key = point.key(&plant.code);
        let io = if key.starts_with("H02.PU001.") { kxproject::IoKind::Bus } else { point.function.io() };
        checks.push(Check::compare("CH-SIGNAL", &key, "point.io", json!(io), json!(point.io)));
        if points.insert(key, json!({"id":id,"function":point.code(),"io":point.io,"signal":point.signal})).is_some() {
            return Err("Doppelter Datenpunkt.".into());
        }
    }
    for key in std::iter::once(f.measured).chain(f.outputs.iter().chain(f.observations).copied()) {
        checks.push(Check::compare("CH-ID", key, "point.key", json!(key), points.get(key).map_or(Value::Null, |_| json!(key))));
        links.push(json!({"key":key,"point":points.get(key)}));
    }
    if kind == "r01" {
        checks.push(Check::compare("CH-SCOPE", "R01", "requirements.cooling", json!({"planned":24,"coolingDemands":23,"exception":"R01.07"}), room_scope(w).unwrap_or_default()));
    }
    process(w, &f, &mut checks)?;
    let mut roles = std::collections::BTreeMap::new();
    for row in interfaces["roles"].as_array().ok_or("Schnittstellen fehlen.")? {
        let id = row["role"].as_str().ok_or("Kennung fehlt.")?;
        roles.insert(id, row);
        if row["range"] != "notRequired" {
            checks.push(Check::compare("CH-SIGNAL", id, "signal.range", json!("matched"), if row["range"] == "missing" { Value::Null } else { row["range"].clone() }));
        }
        let mut product = Check::compare("CH-ID", id, "article.variant", json!(1), row["bindings"].as_array().filter(|b| !b.is_empty()).map_or(Value::Null, |b| json!(b.len())));
        product.source = "manufacturer";
        checks.push(product);
    }
    let mut open = Vec::new();
    for &key in f.open {
        let observed = match key {
            "pumpRating" => p
                .planning()
                .effective("H01.PU001", Property::Power)
                .filter(|(_, d)| d.status == kxproject::planning::Status::Confirmed && d.alternatives.is_empty() && !d.deferred && d.selected.power_kw().is_some_and(|n| n > 0.))
                .map(|(_, d)| json!(d.selected)),
            "busAddress" => pump_bus(w, p),
            _ => super::obligations::resolve(w, p, kind, key),
        };
        let mut obligation = Check::compare("CH-CONTROL", key, "function.evidence", json!("reviewed"), Value::Null);
        if let Some(evidence) = observed {
            obligation.observed = evidence;
            obligation.status = Status::Verified;
        } else {
            open.push(key);
        }
        checks.push(obligation);
    }
    let result = if kind == "h01" {
        field_paths(w, if layout == "compact" { 503 } else { 103 }, &mut checks);
        heating::review(w, preset).and_then(|r| if r.verified { Ok(json!(r)) } else { Err(format!("H01.PU001.R01 / X2 / E0: {}", r.control.field)) })
    } else {
        training::review(w, preset).map(|r| json!(r))
    };
    let (path, records) = match result {
        Ok(v) => (json!(true), v),
        Err(e) => (json!(e), Value::Null),
    };
    checks.push(Check::compare("CH-CONTROL", preset, "physical.paths", json!(true), path));
    checks.push(Check::compare("CH-ISSUE", preset, "handover.points", json!(true), records.get("records").filter(|v| !v.is_null()).map_or(Value::Null, |_| json!(true))));
    for page in w.doc.page_nums() {
        let items = w.doc.page_items(page);
        let warnings = w.doc.model(page).filter(|_| !items.is_empty()).map(|sheet| crate::check::readability::print_warnings(&w.doc.devices(), &sheet, &items, 1., 4.));
        checks.push(Check::compare("CH-SHEET", &page.to_string(), "print.warnings", json!([]), json!(warnings)));
    }
    let mut scope = Check::compare("CH-SCOPE", preset, "normative.clause", json!("reviewed"), Value::Null);
    scope.source = "reviewedClause";
    checks.push(scope);
    let complete = !checks.is_empty() && checks.iter().all(|c| c.status == Status::Verified);
    let failed = checks.iter().any(|c| c.status == Status::Failed);
    let checks = checks
        .into_iter()
        .map(|c| {
            let mut v = json!(c);
            if c.status != Status::Verified {
                if let Some(requirement) = super::requirements::requirement(c.field, &c.object, preset, roles.get(c.object.as_str()).copied()) {
                    v["requiredEvidence"] = requirement;
                }
            }
            v["revision"] = json!(revision);
            v["appliesTo"] = json!(preset);
            v["severity"] = json!(if c.status == Status::Verified { "info" } else { "blocker" });
            v
        })
        .collect::<Vec<_>>();
    Ok(json!({"version":1,"revision":revision,"preset":preset,"layout":layout,"interfaces":interfaces,"functions":functions,"protocols":protocols,"checks":checks,"records":records,
        "function":{"description":f.description,"request":f.reference,"measured":f.measured,"outputs":f.outputs,"observations":f.observations,"open":open,"links":links},
        "operation":"native.verify","status":if complete{"completed"}else{"blocked"},"verdict":if failed{"failed"}else if complete{"verified"}else{"incomplete"},"issued":false,"engineeringRelease":false}))
}
