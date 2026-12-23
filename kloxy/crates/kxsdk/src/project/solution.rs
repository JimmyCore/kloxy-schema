//! A schematic in its project: which project facts the schematic shows, what it received from the project last time,
//! and how the two are reconciled. The project (`kxproject`, `<Name>.kxp`) is the source; the sidecar keeps the copy
//! the schematic shows (so it opens complete on its own) and the values it last received. A fact whose copy differs
//! from what it received was changed in the schematic: that is a deviation, and kloxy asks what to do with it. Nothing
//! is applied silently.

use super::sidecar::{Attribute, KProject, Target};
use kxmodel::edit::Book;
use kxproject::{Applied, AttributeDef, AttributeOf, Edit, EditError, Holder, Id, Location, LocationLevel, Object, ObjectId, Plant, PlantScope, Project, Schematic, SchematicFormat, Value, ValueType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A project fact a schematic shows.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    /// a project attribute, by its label (`Projektnummer`, `Bauherr`)
    Attribute(String),
    /// the name of the plant with this code; the plant exists when the fact has a value
    PlantName(String),
    /// the higher-level function of the plant
    PlantFunction(String),
    /// the higher location (`++`) the place with this code lies in; the place exists when the fact has a value
    PlaceWithin(String),
}

impl Fact {
    /// German, for the dialog.
    pub fn label(&self) -> String {
        match self {
            Fact::Attribute(l) => l.clone(),
            Fact::PlantName(c) => format!("Anlage ={c}: Bezeichnung"),
            Fact::PlantFunction(c) => format!("Anlage ={c}: Funktion (==)"),
            Fact::PlaceWithin(c) => format!("Ort +{c}: liegt in (++)"),
        }
    }
}

/// What the schematic last received from its project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Received {
    /// the state of the project the values came from
    pub stamp: String,
    pub values: Vec<(Fact, String)>,
}

impl Received {
    pub fn is_empty(&self) -> bool {
        self.stamp.is_empty() && self.values.is_empty()
    }

    pub fn get(&self, f: &Fact) -> Option<&str> {
        self.values.iter().find(|(x, _)| x == f).map(|(_, v)| v.as_str())
    }

    fn set(&mut self, f: &Fact, v: &str) {
        match self.values.iter_mut().find(|(x, _)| x == f) {
            Some(e) => e.1 = v.to_string(),
            None => {
                self.values.push((f.clone(), v.to_string()));
                self.values.sort();
            }
        }
    }
}

/// The state of a project as a short text: equal states give equal stamps.
pub fn stamp(p: &Project) -> String {
    // FNV-1a over the canonical text of the project file
    let mut h: u64 = 0xcbf29ce484222325;
    for b in p.to_text().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn clean(code: &str) -> String {
    code.trim().trim_matches(|c| c == '=' || c == '+' || c == '-').trim().to_string()
}

/// The facts as the project holds them for `schematic`: the plants it sees by their code. A plant or place that does
/// not exist has no facts.
pub fn project_values(p: &Project, schematic: Option<Id<Schematic>>) -> BTreeMap<Fact, String> {
    let mut out = BTreeMap::new();
    let o = p.objects();
    for (id, a) in o.attributes.iter() {
        if a.applies_to == AttributeOf::Project {
            let v = p.value(Holder::Project, id).map(value_text).unwrap_or_default();
            out.insert(Fact::Attribute(a.label.clone()), v);
        }
    }
    // its own plant of a code before one of the whole project
    let mut plants: Vec<&Plant> = p.plants_of(schematic).map(|(_, pl)| pl).filter(|pl| !pl.code.is_empty()).collect();
    plants.sort_by_key(|pl| pl.schematic.is_some());
    for pl in plants {
        out.insert(Fact::PlantName(pl.code.clone()), pl.name.clone());
        out.insert(Fact::PlantFunction(pl.code.clone()), pl.function.clone());
    }
    for (_, l) in o.locations.iter().filter(|(_, l)| l.level == LocationLevel::Place && !l.code.is_empty()) {
        let within = l.within.and_then(|w| o.locations.get(w)).map(|w| w.code.clone()).unwrap_or_default();
        out.insert(Fact::PlaceWithin(l.code.clone()), within);
    }
    out
}

fn value_text(v: &Value) -> String {
    match v {
        Value::Text(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => if *b { "ja" } else { "nein" }.to_string(),
        other => format!("{other:?}"),
    }
}

/// What a schematic shows of the values its project keeps: its three project texts (`None`: it has none of its own)
/// and the plants and places of its sheets and devices. Read the same from either store.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub header: Option<[String; 3]>,
    pub plants: Vec<String>,
    pub places: Vec<String>,
}

impl Shown {
    /// What the book `b` shows; `header`: its project texts, if it keeps any.
    pub fn of(b: &mut dyn Book, header: Option<[String; 3]>) -> Shown {
        let mut out = Shown { header, ..Shown::default() };
        for s in b.sheets() {
            if let Some(h) = b.open_sheet(s.number).and_then(|id| b.head(id)) {
                out.plants.push(h.plant);
                out.places.push(h.place);
            }
        }
        for d in b.devices().devices() {
            out.plants.push(d.plant.clone());
            out.places.push(d.place.clone());
        }
        out
    }
}

/// The facts as the schematic shows them: the attributes and names of the sidecar (a header text as the schematic
/// holds it, so an edit by another program counts too), and every plant and place drawn, even without a name.
pub fn schematic_values(k: &KProject, s: Option<&Shown>) -> BTreeMap<Fact, String> {
    let mut out = BTreeMap::new();
    let header = s.and_then(|s| s.header.clone());
    for a in &k.attributes {
        let v = match (&a.target, &header) {
            (Target::Header(i), Some(h)) => h.get(*i).cloned().unwrap_or_default(),
            _ => a.value.clone(),
        };
        out.insert(Fact::Attribute(a.label.trim().to_string()), v.trim().to_string());
    }
    let (mut plants, mut places): (Vec<String>, Vec<String>) = (k.anlagen.keys().chain(k.functions.keys()).cloned().collect(), k.locations.keys().cloned().collect());
    if let Some(s) = s {
        plants.extend(s.plants.iter().cloned());
        places.extend(s.places.iter().cloned());
    }
    for code in plants.iter().map(|c| clean(c)).filter(|c| !c.is_empty()) {
        out.insert(Fact::PlantName(code.clone()), k.anlagen.get(&code).map(|n| n.trim().to_string()).unwrap_or_default());
        out.insert(Fact::PlantFunction(code.clone()), k.functions.get(&code).map(|f| clean(f)).unwrap_or_default());
    }
    for code in places.iter().map(|c| clean(c)).filter(|c| !c.is_empty()) {
        out.insert(Fact::PlaceWithin(code.clone()), k.locations.get(&code).map(|l| clean(l)).unwrap_or_default());
    }
    out
}

/// A fact the schematic and its project disagree on, because the schematic changed it (or drew it new).
#[derive(Clone, Debug, PartialEq)]
pub struct Deviation {
    pub fact: Fact,
    /// the value in the schematic
    pub schematic: String,
    /// the value in the project; `None`: the project does not know the plant or place yet
    pub project: Option<String>,
    /// what the schematic received last; differs from `project` when the project changed too
    pub received: Option<String>,
}

/// A project change the schematic has not seen and did not change itself: it reaches the schematic without asking.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub fact: Fact,
    pub value: String,
}

/// How the schematic stands to its project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reconcile {
    pub deviations: Vec<Deviation>,
    pub updates: Vec<Update>,
}

/// Compares the schematic with its project, three ways: schematic, project and what the schematic received.
pub fn reconcile(p: &Project, schematic: Option<Id<Schematic>>, k: &KProject, s: Option<&Shown>) -> Reconcile {
    let proj = project_values(p, schematic);
    let mine = schematic_values(k, s);
    let mut out = Reconcile::default();
    for (fact, value) in &mine {
        let theirs = proj.get(fact);
        if theirs == Some(value) {
            continue;
        }
        let received = k.received.get(fact);
        // a missing function of a plant the project does not know yet comes with the plant
        if theirs.is_none() && value.is_empty() && matches!(fact, Fact::PlantFunction(_)) {
            continue;
        }
        match (received, theirs) {
            (Some(r), Some(t)) if r == value => out.updates.push(Update { fact: fact.clone(), value: t.clone() }),
            // never received and nothing of its own: a schematic that joins the project takes the project value
            (None, Some(t)) if value.is_empty() => out.updates.push(Update { fact: fact.clone(), value: t.clone() }),
            _ => out.deviations.push(Deviation { fact: fact.clone(), schematic: value.clone(), project: theirs.cloned(), received: received.map(str::to_string) }),
        }
    }
    out
}

/// What the drafter chose for a deviation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// the schematic's value goes into the project and so to every schematic
    IntoProject,
    /// the schematic takes the project's value
    UseProject,
    /// stays a deviation; the check reports it
    Later,
}

/// Carries out a choice. The project changes only through its operations; their deltas are returned for undo. The
/// schematic side changes in the sidecar; writing header texts into the schematic is `KProject::apply`.
pub fn resolve(p: &mut Project, schematic: Option<Id<Schematic>>, k: &mut KProject, d: &Deviation, choice: Choice) -> Result<Vec<Applied>, EditError> {
    match choice {
        Choice::Later => Ok(Vec::new()),
        Choice::IntoProject => {
            let done = into_project(p, schematic, &d.fact, &d.schematic)?;
            k.received.set(&d.fact, &d.schematic);
            k.received.stamp = stamp(p);
            Ok(done)
        }
        Choice::UseProject => {
            let v = d.project.clone().unwrap_or_default();
            set_in_schematic(k, &d.fact, &v);
            k.received.set(&d.fact, &v);
            Ok(Vec::new())
        }
    }
}

/// Lets the project changes reach the schematic.
pub fn take_updates(p: &Project, k: &mut KProject, updates: &[Update]) {
    for u in updates {
        set_in_schematic(k, &u.fact, &u.value);
        k.received.set(&u.fact, &u.value);
    }
    k.received.stamp = stamp(p);
}

fn set_in_schematic(k: &mut KProject, f: &Fact, v: &str) {
    match f {
        Fact::Attribute(label) => match k.attributes.iter_mut().find(|a| a.label.trim() == label) {
            Some(a) => a.value = v.to_string(),
            None => k.attributes.push(Attribute { label: label.clone(), value: v.to_string(), target: Target::None }),
        },
        Fact::PlantName(c) => set_or_remove(&mut k.anlagen, c, v),
        Fact::PlantFunction(c) => set_or_remove(&mut k.functions, c, v),
        Fact::PlaceWithin(c) => set_or_remove(&mut k.locations, c, v),
    }
}

fn set_or_remove(m: &mut BTreeMap<String, String>, key: &str, v: &str) {
    if v.is_empty() {
        m.remove(key);
    } else {
        m.insert(key.to_string(), v.to_string());
    }
}

/// A key for an attribute from its label (`Zusatz / Web` → `zusatz_web`).
fn key_of(label: &str) -> String {
    let mut out = String::new();
    for c in label.trim().to_lowercase().chars() {
        let c = match c {
            'ä' => 'a',
            'ö' => 'o',
            'ü' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

fn apply(p: &mut Project, e: Edit, done: &mut Vec<Applied>) -> Result<Option<ObjectId>, EditError> {
    let a = p.apply(&e)?;
    let new = a.new;
    done.push(a);
    Ok(new)
}

fn location_id(p: &Project, level: LocationLevel, code: &str) -> Option<Id<Location>> {
    p.objects().locations.iter().find(|(_, x)| x.level == level && x.code == code).map(|(i, _)| i)
}

fn ensure_location(p: &mut Project, level: LocationLevel, code: &str, done: &mut Vec<Applied>) -> Result<Id<Location>, EditError> {
    if let Some(i) = location_id(p, level, code) {
        return Ok(i);
    }
    apply(p, Edit::Add(Object::Location(Location { level, code: code.to_string(), ..Default::default() })), done)?;
    Ok(location_id(p, level, code).expect("the location was just added"))
}

/// Puts a fact of `schematic` into the project: a plant it draws new belongs to it, or to the whole project when codes
/// are unique there.
fn into_project(p: &mut Project, schematic: Option<Id<Schematic>>, f: &Fact, v: &str) -> Result<Vec<Applied>, EditError> {
    let mut done = Vec::new();
    match f {
        Fact::Attribute(label) => {
            let found = p.objects().attributes.iter().find(|(_, a)| a.applies_to == AttributeOf::Project && a.label == *label).map(|(i, _)| i);
            let id = match found {
                Some(i) => i,
                None => {
                    let def = AttributeDef { key: key_of(label), label: label.clone(), applies_to: AttributeOf::Project, value_type: ValueType::Text, required: false };
                    match apply(p, Edit::Add(Object::AttributeDef(def)), &mut done)? {
                        Some(ObjectId::AttributeDef(i)) => i,
                        _ => unreachable!("adding an attribute gives an attribute"),
                    }
                }
            };
            let value = (!v.is_empty()).then(|| Value::Text(v.to_string()));
            apply(p, Edit::SetValue { on: Holder::Project, attribute: id, value }, &mut done)?;
        }
        Fact::PlantName(code) | Fact::PlantFunction(code) => {
            let found = p.plant_of(code, schematic);
            let mut plant = found.and_then(|i| p.objects().plants.get(i).cloned()).unwrap_or_else(|| Plant { code: code.clone(), schematic: p.plant_home(schematic), ..Default::default() });
            if matches!(f, Fact::PlantName(_)) {
                plant.name = v.to_string();
            } else {
                plant.function = v.to_string();
            }
            let e = match found {
                Some(i) => Edit::Set(i.into(), Object::Plant(plant)),
                None => Edit::Add(Object::Plant(plant)),
            };
            apply(p, e, &mut done)?;
        }
        Fact::PlaceWithin(code) => {
            let within = if v.is_empty() { None } else { Some(ensure_location(p, LocationLevel::Higher, v, &mut done)?) };
            let mut place = location_id(p, LocationLevel::Place, code).and_then(|i| p.objects().locations.get(i).cloned()).unwrap_or_else(|| Location {
                level: LocationLevel::Place,
                code: code.clone(),
                ..Default::default()
            });
            place.within = within;
            let e = match location_id(p, LocationLevel::Place, code) {
                Some(i) => Edit::Set(i.into(), Object::Location(place)),
                None => Edit::Add(Object::Location(place)),
            };
            apply(p, e, &mut done)?;
        }
    }
    Ok(done)
}

/// What the takeover moved into the new project. German, for the user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub attributes: usize,
    pub plants: usize,
    pub places: usize,
}

impl Report {
    pub fn text(&self) -> String {
        format!("Ins Projekt übernommen: {} Projektfelder, {} Anlagen, {} Orte.", self.attributes, self.plants, self.places)
    }
}

/// Makes a new project from the project data of one schematic: its attributes, plant names and functions, places and
/// higher locations, and every plant and place it draws. The schematic is listed at `path` (relative to the project
/// file, with `/`) and remembers what it received, so it starts without deviations.
pub fn take_over(k: &mut KProject, s: Option<&Shown>, name: &str, path: &str, scope: PlantScope) -> Result<(Project, Report), EditError> {
    take_over_standalone(Project::new(), k, s, name, path, scope)
}

/// Promote an entire standalone graph into a new project, retaining every internal object ID.
pub fn take_over_standalone(mut p: Project, k: &mut KProject, s: Option<&Shown>, name: &str, path: &str, scope: PlantScope) -> Result<(Project, Report), EditError> {
    if !p.objects().schematics.is_empty() {
        return Err(EditError::Broken("Das Schema gehört bereits zu einem Projekt.".into()));
    }
    let mut head = p.head().clone();
    head.name = name.to_string();
    head.plant_scope = scope;
    p.apply(&Edit::SetHead(head))?;
    let schematic = match p.apply(&Edit::Add(Object::Schematic(Schematic { name: name.to_string(), path: path.to_string(), format: format_of(path), ..Default::default() })))?.new {
        Some(ObjectId::Schematic(i)) => Some(i),
        _ => None,
    };
    let home = p.plant_home(schematic);
    let plants = p.objects().plants.iter().filter(|(_, plant)| plant.schematic != home).map(|(id, plant)| (id, plant.clone())).collect::<Vec<_>>();
    for (id, mut plant) in plants {
        plant.schematic = home;
        p.apply(&Edit::Set(id.into(), Object::Plant(plant)))?;
    }
    let mut report = Report::default();
    for (fact, value) in schematic_values(k, s) {
        if let Fact::PlantName(code) = &fact {
            if value.is_empty() && p.plant_of(code, schematic).is_some() {
                continue;
            }
        }
        if matches!(fact, Fact::PlantFunction(_)) && value.is_empty() {
            continue;
        }
        into_project(&mut p, schematic, &fact, &value)?;
        match fact {
            Fact::Attribute(_) => report.attributes += 1,
            Fact::PlantName(_) => report.plants += 1,
            Fact::PlantFunction(_) => {}
            Fact::PlaceWithin(_) => report.places += 1,
        }
    }
    mark_received(&p, schematic, k, s);
    Ok((p, report))
}

/// Remembers the project values of every fact the schematic shows as received.
pub fn mark_received(p: &Project, schematic: Option<Id<Schematic>>, k: &mut KProject, s: Option<&Shown>) {
    let proj = project_values(p, schematic);
    let facts: Vec<Fact> = schematic_values(k, s).into_keys().collect();
    k.received = Received { stamp: stamp(p), values: facts.into_iter().filter_map(|f| proj.get(&f).map(|v| (f, v.clone()))).collect() };
    k.received.values.sort();
}

/// What a schematic brings along when it joins: the plants and places the project does not know yet go in at once,
/// so only real differences are asked for. Project fields stay with the project.
pub fn join_new(p: &mut Project, schematic: Option<Id<Schematic>>, k: &KProject, s: Option<&Shown>) -> Result<(Vec<Applied>, Report), EditError> {
    let known = project_values(p, schematic);
    let mut done = Vec::new();
    let mut report = Report::default();
    for (fact, value) in schematic_values(k, s) {
        if matches!(fact, Fact::Attribute(_)) || known.contains_key(&fact) || (matches!(fact, Fact::PlantFunction(_)) && value.is_empty()) {
            continue;
        }
        done.extend(into_project(p, schematic, &fact, &value)?);
        match fact {
            Fact::PlantName(_) => report.plants += 1,
            Fact::PlaceWithin(_) => report.places += 1,
            Fact::Attribute(_) | Fact::PlantFunction(_) => {}
        }
    }
    Ok((done, report))
}

/// The format of the schematic at `path`: a `.kxs` folder is kloxy, everything else EWF.
fn format_of(path: &str) -> SchematicFormat {
    if path.trim().trim_end_matches('/').to_lowercase().ends_with(".kxs") {
        SchematicFormat::Kloxy
    } else {
        SchematicFormat::Ewf
    }
}

/// Lists another schematic in the project at `path` (relative to the project file, with `/`).
pub fn add_schematic(p: &mut Project, name: &str, path: &str) -> Result<Applied, EditError> {
    p.apply(&Edit::Add(Object::Schematic(Schematic { name: name.to_string(), path: path.to_string(), format: format_of(path), ..Default::default() })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_gives_a_plain_key() {
        assert_eq!(key_of("Zusatz / Web"), "zusatz_web");
        assert_eq!(key_of(" Geprüft "), "gepruft");
    }
}
