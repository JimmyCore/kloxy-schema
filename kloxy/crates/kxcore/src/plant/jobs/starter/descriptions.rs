//! Create editable functions on new plants. A signal dependency is a proposal, never a proof of operation.
use kxproject::{
    feedback::{Clause, Requirement},
    functions::{Function, Kind},
    Delta, Edit, Id, Object, Plant, Project,
};

pub(super) fn propose(project: &mut Project, id: Id<Plant>) -> Result<Delta, String> {
    let mut plant = project.objects().plants.get(id).ok_or("Anlage fehlt.")?.clone();
    if !plant.description.is_empty() {
        return Err("Lokaler Funktionsbeschrieb geschützt.".into());
    }
    let (measurement, description) = match plant.code.as_str() {
        "H01" => ("TF001.X01", "Gemischter Heizkreis · Vorlauf nach Mischung regeln, Rücklauf beobachten"),
        "L01" => ("TF001.X01", "Wärmerückgewinnung nach Zuluft anfordern, Stufenfolge und Bypassrückmeldung offen"),
        "K01" => ("TF001.X01", "Vorlauf Kühlregister und Rücklauf messen, Kühlbedarf separat klären"),
        "R01" => ("CO001.X01", "CO₂ erfassen, Kühlung gemäss Raumzuordnung und Ausnahmen"),
        "H02" => ("TF001.X01", "Heizregister · Wasser, Zuluft separat in L02, Busadresse offen"),
        "L02" => ("TF001.X01", "Heizregister · Zuluft, Wasservorlauf separat in H02"),
        _ => return Err("Funktionsvorlage fehlt.".into()),
    };
    let points = project.objects().data_points.iter().filter(|(_, p)| p.plant == id).collect::<Vec<_>>();
    let find = |name: &str| {
        let mut hits = points.iter().filter(|(_, p)| format!("{}.{}", p.aggregate, p.code()) == name);
        let (id, _) = hits.next().ok_or("Funktionssignal fehlt.")?;
        if hits.next().is_some() {
            return Err("Funktionssignal mehrdeutig.");
        }
        Ok(*id)
    };
    let measured = find(measurement)?;
    let source = format!("Kloxy Schema CH · {} · Vorschlag v1", plant.code);
    let mut clauses = vec![];
    for &(signal, p) in &points {
        let (kind, depends_on) = match p.function {
            kxproject::PointFunction::Feedback => (Requirement::Dependency, vec![find(&format!("{}.S01", p.aggregate))?]),
            kxproject::PointFunction::Setpoint if matches!(p.aggregate.as_str(), "MV001" | "RV001" | "KL003") => (Requirement::Dependency, vec![measured]),
            _ => (Requirement::State, vec![]),
        };
        clauses.push(Clause { kind, signal: Some(signal), depends_on, expected: p.text.clone(), source: source.clone(), delay: None });
    }
    plant.description.functions.push(Function {
        key: format!("{}-control", plant.code),
        kind: Kind::Loop,
        point: Some(measured),
        clauses,
        text: format!("Vorschlag · {description}. Betriebsarten und Freigaben offen."),
        ..Default::default()
    });
    project.apply(&Edit::Set(id.into(), Object::Plant(plant))).map(|a| a.delta).map_err(|e| e.to_string())
}
