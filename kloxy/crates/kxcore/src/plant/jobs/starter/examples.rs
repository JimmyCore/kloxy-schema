//! Original training assemblies for the other CH briefs. The short brief stays
//! in the project, independently of the illustrative choices on the sheets.
use super::super::{new_workspace, readings, Brief, Standard, DRAWING, STRUCTURE};
use super::*;
use kxproject::{Connection, IoKind};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Part {
    Fan,
    Pump,
    Valve,
    Damper,
    Sensor,
    Room,
}

struct Device {
    source: &'static str,
    code: &'static str,
    number: &'static str,
    title: &'static str,
    part: Part,
    at: P,
}

impl Device {
    fn tag(&self) -> String {
        format!("{}{}", self.code, self.number)
    }
    fn signals(&self) -> &'static [(&'static str, PointFunction, &'static str)] {
        use PointFunction::*;
        match self.part {
            Part::Fan | Part::Pump => &[("S", Switch, "Freigabe"), ("R", Feedback, "Betrieb")],
            Part::Valve | Part::Damper => &[("Y", Setpoint, "Stellbefehl")],
            Part::Sensor | Part::Room => &[("X", Measure, "Messwert")],
        }
    }
}

struct Assembly {
    code: &'static str,
    title: &'static str,
    devices: &'static [Device],
}

use Part::*;
const AIR: Assembly = Assembly {
    code: "L01",
    title: "Lüftung mit Wärmerückgewinnung",
    devices: &[
        Device { source: "L01.D01", code: "KL", number: "001", title: "Aussenluft", part: Damper, at: [180., 490.] },
        Device { source: "L01.D02", code: "KL", number: "002", title: "Fortluft", part: Damper, at: [180., 220.] },
        Device { source: "L01.D03", code: "KL", number: "003", title: "Bypass WRG", part: Damper, at: [440., 660.] },
        Device { source: "L01.F01", code: "VE", number: "001", title: "Zuluftventilator", part: Fan, at: [710., 490.] },
        Device { source: "L01.F02", code: "VE", number: "002", title: "Abluftventilator", part: Fan, at: [710., 220.] },
        Device { source: "L01.T01", code: "TF", number: "001", title: "Zuluft", part: Sensor, at: [940., 490.] },
        Device { source: "L01.T02", code: "TF", number: "002", title: "Abluft", part: Sensor, at: [940., 220.] },
    ],
};
const COLD: Assembly = Assembly {
    code: "K01",
    title: "Kaltwasserregister",
    devices: &[
        Device { source: "K01.V01", code: "RV", number: "001", title: "Durchgangsventil", part: Valve, at: [310., 510.] },
        Device { source: "K01.T01", code: "TF", number: "001", title: "Vorlauf Register", part: Sensor, at: [680., 510.] },
        Device { source: "K01.T02", code: "TF", number: "002", title: "Rücklauf Register", part: Sensor, at: [680., 250.] },
    ],
};
const HOT: Assembly = Assembly {
    code: "H02",
    title: "Heizregister · Wasser",
    devices: &[
        Device { source: "H02.PU001", code: "PU", number: "001", title: "Registerpumpe", part: Pump, at: [220., 510.] },
        Device { source: "H02.V01", code: "RV", number: "001", title: "Registerventil", part: Valve, at: [460., 510.] },
        Device { source: "H02.T01", code: "TF", number: "001", title: "Wasservorlauf", part: Sensor, at: [700., 510.] },
    ],
};
const SUPPLY: Assembly = Assembly {
    code: "L02",
    title: "Heizregister · Luft",
    devices: &[
        Device { source: "L02.F01", code: "VE", number: "001", title: "Zuluftventilator", part: Fan, at: [240., 430.] },
        Device { source: "L02.T01", code: "TF", number: "001", title: "Zuluft nach Register", part: Sensor, at: [830., 430.] },
    ],
};
const ROOMS: Assembly =
    Assembly { code: "R01", title: "Klassenzimmer · Raumtyp", devices: &[Device { source: "", code: "CO", number: "001", title: "CO₂ · Beispiel Raumtyp", part: Room, at: [510., 430.] }] };

pub(in super::super) fn create(root: &std::path::Path, name: &str, profile: Standard, kind: &str) -> Result<Workspace, String> {
    let (raw, groups): (&str, &[Assembly]) = match kind {
        "l01" => (include_str!("ventilation.json"), &[AIR]),
        "k01" => (include_str!("cooling.json"), &[COLD]),
        "r01" => (include_str!("rooms.json"), &[ROOMS]),
        "combined" => (include_str!("combined.json"), &[HOT, SUPPLY]),
        _ => return Err("Unbekannte Übungsanlage.".into()),
    };
    if root.try_exists().map_err(|e| e.to_string())? {
        return Err("Auftragsordner bereits vorhanden.".into());
    }
    let brief: Brief = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    if brief.target != Target::Brief {
        return Err("Anlagenauftrag erwartet.".into());
    }
    let actions = readings::actions(brief.rows)?;
    let layout = serde_json::from_value(profile.values.get(STRUCTURE).ok_or("Blattstruktur fehlt.")?.clone()).map_err(|e| e.to_string())?;
    kxadapter::native::publish_import(root, |stage| {
        let mut w = new_workspace(stage, name, &profile, layout)?;
        let request = Request { revision: w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project.planning_revision(), target: Target::Brief, actions };
        let view = w.planning_preview(&request, Authority::Proposal)?;
        w.planning_commit(&request, Authority::Proposal, view["token"].as_str().ok_or("Vorschau fehlt.")?)?;
        let points = register_assemblies(&mut w, groups)?;
        draw_assemblies(&mut w, groups, &points)?;
        w.save()?;
        drop(w);
        let brief: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let snapshot = json!({"version":1,"template":kind,"profile":profile,"brief":brief});
        std::fs::write(stage.join("template.json"), serde_json::to_vec_pretty(&snapshot).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        reopen(stage).map(drop)
    })?;
    reopen(root)
}

fn reopen(root: &std::path::Path) -> Result<Workspace, String> {
    let w = Workspace::open(&root.join(DRAWING));
    if w.doc.kloxy.is_none() || w.doc.project.is_none() || w.doc.error.is_some() {
        return Err("Übungsanlage kann nicht geöffnet werden.".into());
    }
    Ok(w)
}

type Points = BTreeMap<&'static str, Vec<String>>;

fn register_assemblies(w: &mut Workspace, groups: &[Assembly]) -> Result<Points, String> {
    let mut points = Points::new();
    let mut links = vec![];
    w.doc.objects_commit(|p, schematic| {
        let mut changes = vec![];
        let mut add = |object| -> Result<ObjectId, String> {
            let a = p.apply(&ProjectEdit::Add(object)).map_err(|e| e.to_string())?;
            changes.push(a.delta);
            a.new.ok_or_else(|| "Kennung fehlt.".into())
        };
        for g in groups {
            let obj = add(Object::Plant(Plant { code: g.code.into(), name: g.title.into(), schematic, ..Default::default() }))?;
            let ObjectId::Plant(plant) = obj else { return Err("Anlage fehlt.".into()) };
            if g.code != "R01" {
                links.push(Action::Bind { id: g.code.into(), object: obj });
            }
            for d in g.devices {
                let bus = matches!(d.part, Pump);
                let connection = if bus { Connection::Bus } else { Connection::Wired };
                let object = add(Object::Aggregate(Aggregate { plant, code: d.code.into(), number: d.number.into(), name: d.title.into(), connection, ..Default::default() }))?;
                if !d.source.is_empty() {
                    links.push(Action::Bind { id: d.source.into(), object });
                }
                for &(_, function, text) in d.signals() {
                    let io = if bus { IoKind::Bus } else { function.io() };
                    let point = DataPoint { plant, aggregate: d.tag(), function, io, number: 1, text: format!("{} · {text}", d.title), ..Default::default() };
                    points.entry(g.code).or_default().push(point.key(g.code));
                    add(Object::DataPoint(point))?;
                }
            }
        }
        Ok((changes, "Übungsanlage erstellt.".into()))
    })?;
    if !links.is_empty() {
        bind(w, links)?;
    }
    Ok(points)
}

fn draw_assemblies(w: &mut Workspace, groups: &[Assembly], points: &Points) -> Result<(), String> {
    let mut layout = GENERATION_SHEET_STRUCTURE.value_in(&w.doc);
    for rule in &mut layout.rules {
        if rule.role == SheetRole::Field {
            rule.always = true;
        }
    }
    let plan = plan_sheets(&w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project, &[], &layout, &[], &default_width)?;
    let k = w.doc.kloxy.as_mut().ok_or("KXS fehlt.")?;
    let original = k.open_sheet(1).ok_or("Startblatt fehlt.")?;
    label(k, 1, [80., 670.], "Kloxy Schema CH · Übungsanlage", 26.)?;
    label(k, 1, [80., 330.], "Version 1   /   Schnittstellen sind Beispiele. Antriebe, Schutz, Kanäle und Adressen prüfen.", 14.)?;
    for (i, g) in groups.iter().enumerate() {
        let page = |role| plan.sheets.iter().find(|s| s.role == role && s.plant == g.code).map(|s| s.number).ok_or("Blattrolle fehlt.");
        let principle = page(SheetRole::Principle)?;
        let field = page(SheetRole::Field)?;
        label(k, 1, [80., 570. - 80. * i as f64], &format!("{}    {}    /    Prinzip {principle}    /    Feld {field}", g.code, g.title), 17.)?;
        for (n, role, kind) in [(principle, "Prinzip", SheetKind::Principle), (field, "Feldanschlüsse", SheetKind::Electrical)] {
            let title = format!("{}   /   {} · {role}", g.code, g.title);
            add_page(k, original, n, &title, g.code, kind)?;
        }
        let mut x = 110.;
        let mut ids = points.get(g.code).ok_or("Datenpunkte fehlen.")?.iter();
        for d in g.devices {
            let bus = matches!(d.part, Pump);
            let mut pins: Vec<_> = d.signals().iter().map(|s| s.0).collect();
            if bus {
                pins = vec!["BUS"];
            }
            let centre = x + 60. * (pins.len() - 1) as f64;
            let tag = d.tag();
            let def = symbols::field(&format!("KCF{}", d.code), "Ger_M", &pins, false);
            let (device, master) = put(k, field, &def, [centre, 200.], Some(&tag))?;
            let key = format!("{}.{tag}", g.code);
            ops::apply(k, field, |sheet| Edit::SetDeviceText { sheet, device, field: Field::Text(3), text: key }).map_err(|e| e.to_string())?;
            label(k, field, [centre - 50., 150.], d.title, 10.)?;
            for (i, _) in d.signals().iter().enumerate() {
                let point = ids.next().ok_or("Datenpunkt fehlt.")?;
                if !bus || i == 0 {
                    let from = connections::position(k, field, device, i)?;
                    let (input, _) =
                        put(k, field, &symbols::field(if bus { "KCFBUS" } else { "KCFIO" }, "Ger_A", &[if bus { "BUS" } else { "IO" }], true), [from[0], 620.], Some(&format!("A{tag}{}", i + 1)))?;
                    let to = connections::position(k, field, input, 0)?;
                    let text = if bus { "Bus offen".into() } else { point.clone() };
                    ops::apply(k, field, |sheet| Edit::SetDeviceText { sheet, device: input, field: Field::Text(3), text }).map_err(|e| e.to_string())?;
                    path(k, field, &[from, to])?;
                }
                if bus {
                    label(k, field, [centre - 50., 655. + i as f64 * 22.], point, 11.)?;
                }
            }
            x += 120. * pins.len() as f64;
            let (view, _) = put(k, principle, &symbols::process(d.code), d.at, None)?;
            ops::apply(k, principle, |sheet| Edit::LinkPrinciple { sheet, view, master }).map_err(|e| e.to_string())?;
            label(k, principle, [d.at[0] - 60., d.at[1] + 62.], d.title, 12.)?;
        }
        if ids.next().is_some() {
            return Err("Nicht zugeordneter Datenpunkt.".into());
        }
        process(k, principle, g)?;
        if g.code == "R01" {
            for n in [field, principle] {
                label(k, n, [120., 700.], "24 Räume geplant · Zimmer 07 ohne Kühlung · Raumliste und Einzelzuordnung offen", 15.)?;
                label(k, n, [120., 105.], "Heizung, Lüftung und CO₂ · Kühlung für 23 Räume vorgesehen · keine Mengenermittlung", 12.)?;
            }
        }
    }
    Ok(())
}

/// The open ends are deliberate boundaries of the illustrative circuit.
fn process(k: &mut Drawing, n: i64, g: &Assembly) -> Result<(), String> {
    let run = |k: &mut Drawing, y: f64, start: f64, end: f64| -> Result<(), String> {
        let mut xs: Vec<_> = g.devices.iter().filter(|d| d.at[1] == y && d.at[0] > start && d.at[0] < end).map(|d| d.at[0]).collect();
        xs.sort_by(f64::total_cmp);
        let mut at = start;
        for x in xs {
            path(k, n, &[[at, y], [x - 30., y]])?;
            at = x + 30.;
        }
        path(k, n, &[[at, y], [end, y]])
    };
    match g.code {
        "K01" | "H02" => {
            run(k, 510., 100., 940.)?;
            run(k, 250., 100., 940.)?;
            path(k, n, &[[940., 510.], [940., 460.], [990., 410.], [890., 350.], [940., 300.], [940., 250.]])?;
            label(k, n, [800., 580.], if g.code == "K01" { "Kühlregister" } else { "Heizregister · siehe L02" }, 13.)?;
        }
        "L01" => {
            for y in [490., 220.] {
                run(k, y, 80., 300.)?;
                run(k, y, 300., 410.)?;
                run(k, y, 470., 580.)?;
                run(k, y, 580., 1080.)?;
                put(k, n, &symbols::process("WR"), [440., y], None)?;
            }
            run(k, 660., 300., 580.)?;
            for x in [300., 580.] {
                path(k, n, &[[x, 490.], [x, 660.]])?;
            }
            label(k, n, [342., 355.], "Wärmerückgewinnung", 15.)?;
            label(k, n, [805., 380.], "Zuluft →    /    ← Abluft", 13.)?;
        }
        "L02" => {
            run(k, 430., 90., 480.)?;
            run(k, 430., 540., 1060.)?;
            put(k, n, &symbols::process("WR"), [510., 430.], None)?;
            label(k, n, [420., 512.], "Heizregister · siehe H02", 14.)?;
        }
        "R01" => {
            label(k, n, [400., 280.], "Raumtyp · keine Einzelraumadresse", 14.)?;
        }
        _ => return Err("Prinzip fehlt.".into()),
    }
    Ok(())
}
