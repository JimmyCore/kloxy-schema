//! Project articles (spare parts, glands, small material) and data points: objects no sheet draws, edited from the app,
//! its lists and the AI. A schematic in a project keeps them in its project file; one without a project keeps its own in
//! its store and hands them to the project file when it joins one. Every change is one undo step, and a channel bound to
//! a data point follows its key: renamed with it, set free when the point goes.

use crate::docs::listtable::CellsOut;
use crate::workspace::Document;
use kxdocs::lists::{CellRefusal, CellSet, ListField};
use kxproject::{Cabinet, DataPoint, Delta, Edit, Id, Object, ObjectId, ObjectKind, ObjectRef, Plant, Project, Schematic};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// A new project article or data point with the code of its plant (`H12`); none: an article without a plant, or the
/// plant the object already names.
pub struct NewObject {
    pub object: Object,
    pub plant: Option<String>,
}

/// One field of the properties of a project article or data point; it is set like the cell of a list.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct ObjectField {
    pub field: ListField,
    pub label: &'static str,
    pub value: String,
    /// the values to choose from; empty: free text
    pub choices: Vec<String>,
}

/// The properties of one project article or data point.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct ObjectForm {
    pub object: ObjectId,
    pub title: String,
    pub fields: Vec<ObjectField>,
}

/// A data point key whose channel has to follow: to the new key, or free when the point went.
pub(crate) struct MovedKey {
    pub old: String,
    pub new: Option<String>,
}

impl Document {
    /// The project articles and data points the schematic shows: those of its project file, else its own. `None` only
    /// when there is neither (no store) or its own cannot be read.
    pub(crate) fn objects_project(&self) -> Option<Cow<'_, Project>> {
        match &self.project {
            Some(l) => Some(Cow::Borrowed(&l.project)),
            None => self.own_objects().ok().map(Cow::Owned),
        }
    }

    /// The own objects of a schematic without a project, as a project file of their own; an empty one without any.
    pub(crate) fn own_objects(&self) -> Result<Project, String> {
        let k = self.kloxy.as_ref().ok_or(NO_STORE)?;
        match k.own_objects().trim() {
            "" => Ok(Project::new()),
            t => Project::from_text(t).map_err(|e| format!("Die eigenen Projektartikel und Datenpunkte des Schemas lassen sich nicht lesen: {e}")),
        }
    }

    /// The properties of a project article or data point, for its form: what the list shows of it, every field.
    pub fn project_object_form(&self, id: ObjectId) -> Result<ObjectForm, String> {
        let p = self.objects_project().ok_or(NO_STORE)?;
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let t = p.objects();
        let mut plants: BTreeSet<String> = p.plants_of(schematic).map(|(_, x)| x.code.clone()).collect();
        plants.extend(self.schematic_plant_codes());
        let plants: Vec<String> = plants.into_iter().collect();
        let code_of = |x: Option<Id<Plant>>| x.and_then(|i| t.plants.get(i)).map(|x| x.code.clone()).unwrap_or_default();
        let field = |field: ListField, value: String, choices: Vec<String>| ObjectField { field, label: field.label(), value, choices };
        let labels = |all: &[&'static str]| all.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        match t.get(id) {
            Some(ObjectRef::ProjectArticle(a)) => {
                let cabinets = t.cabinets.iter().map(|(_, c)| c.name.clone()).collect();
                let cabinet = a.cabinet.and_then(|c| t.cabinets.get(c)).map(|c| c.name.clone()).unwrap_or_default();
                let purposes = labels(&kxproject::ArticlePurpose::ALL.iter().map(|x| x.label()).collect::<Vec<_>>());
                Ok(ObjectForm {
                    object: id,
                    title: format!("Projektartikel {}", p.label(id)),
                    fields: vec![
                        field(ListField::Purpose, a.purpose.label().into(), purposes),
                        field(ListField::Typ, a.article.clone(), vec![]),
                        field(ListField::Quantity, a.quantity.to_string(), vec![]),
                        field(ListField::Unit, a.unit.clone(), vec![]),
                        field(ListField::Text, a.text.clone(), vec![]),
                        field(ListField::Plant, code_of(a.plant), plants),
                        field(ListField::Cabinet, cabinet, cabinets),
                    ],
                })
            }
            Some(ObjectRef::DataPoint(d)) => {
                let key = d.key(&code_of(Some(d.plant)));
                let title = match self.point_channels().get(&key) {
                    Some(at) => format!("Datenpunkt {key} auf Kanal {at}"),
                    None => format!("Datenpunkt {key}"),
                };
                let functions = labels(&kxproject::PointFunction::ALL.iter().map(|x| x.label()).collect::<Vec<_>>());
                let bacnet = labels(&kxproject::BacnetObject::ALL.iter().map(|x| x.label()).collect::<Vec<_>>());
                let instance = if d.bacnet_instance == 0 { String::new() } else { d.bacnet_instance.to_string() };
                Ok(ObjectForm {
                    object: id,
                    title,
                    fields: vec![
                        field(ListField::Plant, code_of(Some(d.plant)), plants),
                        field(ListField::Aggregate, d.aggregate.clone(), vec![]),
                        field(ListField::Function, d.function.label().into(), functions),
                        field(ListField::PointCode, d.code(), vec![]),
                        field(ListField::Text, d.text.clone(), vec![]),
                        field(ListField::Signal, d.signal.clone(), vec![]),
                        field(ListField::AlarmClass, d.alarm_class.clone(), vec![]),
                        field(ListField::Bacnet, d.bacnet.label().into(), bacnet),
                        field(ListField::BacnetInstance, instance, vec![]),
                    ],
                })
            }
            Some(_) => Err(format!("{} ist kein Projektartikel und kein Datenpunkt.", id.code())),
            None => Err("Dieses Objekt gibt es nicht (mehr).".into()),
        }
    }

    /// The plant codes the schematic uses: in its sheet heads and at its devices and cables.
    pub(crate) fn schematic_plant_codes(&self) -> BTreeSet<String> {
        let devs = self.devices();
        let heads = self.page_nums().into_iter().map(|n| self.plant_and_place(n).0);
        let tagged = devs.devices().iter().map(|d| d.plant.clone()).chain(devs.cables().iter().map(|c| c.plant.clone()));
        heads.chain(tagged).map(|c| c.trim().trim_start_matches('=').to_string()).filter(|c| !c.is_empty()).collect()
    }

    /// Adds project articles and data points in one undo step. A plant the project does not have yet but the schematic
    /// uses is added with them; a data point with number 0 takes the next free number of its aggregate and function.
    /// Nothing is added when one is refused. Gives the new ids and the message.
    pub fn project_objects_add(&mut self, objects: Vec<NewObject>) -> Result<(Vec<ObjectId>, String), String> {
        if objects.iter().any(|o| !matches!(o.object.kind(), ObjectKind::ProjectArticle | ObjectKind::DataPoint)) {
            return Err("Hier entstehen nur Projektartikel und Datenpunkte.".into());
        }
        let known = self.schematic_plant_codes();
        let mut made = Vec::new();
        let catalog = objects.iter().any(|o| o.object.kind() == ObjectKind::ProjectArticle).then(article_source);
        let message = self.objects_commit(|p, schematic| {
            let mut deltas = Vec::new();
            let mut names = Vec::new();
            for NewObject { mut object, plant } in objects {
                let plant = match plant.as_deref().map(plant_code).filter(|c| !c.is_empty()) {
                    Some(code) => Some(plant_for(p, schematic, code, &known, &mut deltas)?),
                    None => None,
                };
                match &mut object {
                    Object::ProjectArticle(a) => {
                        a.plant = plant.or(a.plant);
                        if let Some(source) = &catalog {
                            a.bind_article(source);
                        }
                    }
                    Object::DataPoint(d) => {
                        d.plant = plant.or_else(|| p.objects().plants.contains(d.plant).then_some(d.plant)).ok_or("Ein Datenpunkt braucht seine Anlage (z. B. H12).")?;
                        if d.number == 0 {
                            d.number = p.next_point_number_except(d, None);
                        }
                    }
                    _ => {}
                }
                let a = p.apply(&Edit::Add(object)).map_err(|e| e.to_string())?;
                let id = a.new.ok_or("Das Objekt wurde nicht angelegt.")?;
                names.push(p.label(id));
                made.push(id);
                deltas.push(a.delta);
            }
            Ok((deltas, format!("Angelegt: {}.", names.join(", "))))
        })?;
        Ok((made, message))
    }

    /// Moves the aggregates the schematic itself still keeps (an older file) into the project, in one undo step. An
    /// aggregate the project already has by plant, code and number stays as the project holds it.
    pub fn project_aggregates_take(&mut self) -> Result<String, String> {
        let kept = self.kloxy.as_ref().ok_or(NO_STORE)?.plant().aggregates.len();
        if kept == 0 {
            return Ok("Das Schema hält keine eigenen Aggregate, sie stehen im Projekt.".into());
        }
        let page = self.page_nums().first().copied().unwrap_or(1);
        self.edit_plant_moving(page, false, true, |_, _| Ok(())).map_err(String::from)?;
        Ok(format!("{kept} Aggregate ins Projekt übernommen."))
    }

    /// Removes project articles and data points in one undo step; a channel bound to a data point that goes is set free.
    pub fn project_objects_remove(&mut self, ids: &[ObjectId]) -> Result<String, String> {
        if let Some(id) = ids.iter().find(|i| !matches!(i.kind(), ObjectKind::ProjectArticle | ObjectKind::DataPoint)) {
            return Err(format!("{} ist kein Projektartikel und kein Datenpunkt.", id.code()));
        }
        let n = ids.len();
        self.objects_commit(|p, _| {
            let mut deltas = Vec::new();
            for id in ids {
                deltas.push(p.apply(&Edit::Remove(*id)).map_err(|e| e.to_string())?.delta);
            }
            Ok((deltas, if n == 1 { "1 Objekt gelöscht.".into() } else { format!("{n} Objekte gelöscht.") }))
        })
    }

    /// Cells of a list on project articles and data points, in one undo step. A cell of a row without such an object is
    /// refused; when one is refused nothing changes, with `valid_only` the others are set.
    pub(crate) fn project_cells(&mut self, cells: &[CellSet], valid_only: bool) -> Result<CellsOut, String> {
        let known = self.schematic_plant_codes();
        let catalog = cells.iter().any(|c| c.field.project_key() == Some("article")).then(article_source);
        let mut result = CellsOut { message: String::new(), set: 0, refused: Vec::new() };
        let message = self.objects_commit(|p, schematic| {
            let mut deltas = Vec::new();
            let mut objects = BTreeSet::new();
            for (index, c) in cells.iter().enumerate() {
                // each cell on a copy: a refused one leaves nothing behind
                let mut trial = p.clone();
                match set_cell(&mut trial, schematic, &known, c, catalog.as_ref().map(|c| c as &dyn kxcatalog::repository::Articles)) {
                    Ok(ds) => {
                        *p = trial;
                        deltas.extend(ds);
                        objects.extend(c.objects.iter().copied());
                        result.set += 1;
                    }
                    Err(reason) => result.refused.push(CellRefusal { index, reason }),
                }
            }
            if result.set == 0 || !(result.refused.is_empty() || valid_only) {
                result.set = 0;
                let message = match result.refused.as_slice() {
                    [] => "Nichts zu setzen.".to_string(),
                    [one] => format!("{} Nichts geändert.", one.reason),
                    many => format!("{} Zellen lassen sich nicht setzen. Nichts geändert.", many.len()),
                };
                return Ok((Vec::new(), message));
            }
            let message = match cells {
                [one] => format!("{} bei {} {} auf „{}“ gesetzt.", one.field.label(), objects.len(), if objects.len() == 1 { "Objekt" } else { "Objekten" }, one.value.trim()),
                _ => format!("{} Zellen gesetzt.", result.set),
            };
            Ok((deltas, message))
        })?;
        result.message = message;
        Ok(result)
    }

    /// One change of project articles and data points as one undo step: on the project file of a schematic in a project,
    /// else on its own objects. A channel of the schematic bound to a data point whose key changes follows it; one bound
    /// to a data point that goes is set free. `f` gets the schematic in the project file, none for the own objects.
    pub(crate) fn objects_commit(&mut self, f: impl FnOnce(&mut Project, Option<Id<Schematic>>) -> Result<(Vec<Delta>, String), String>) -> Result<String, String> {
        let schematic = self.project.as_ref().map(|l| l.schematic);
        if schematic.is_some() {
            self.proposal.project_guard()?;
        }
        let original = match &self.project {
            Some(link) => Cow::Borrowed(&link.project),
            None => Cow::Owned(self.own_objects()?),
        };
        let mut p = original.as_ref().clone();
        let (mut deltas, message) = f(&mut p, schematic)?;
        if deltas.is_empty() {
            return Ok(message);
        }
        let points_affected = deltas.iter().flat_map(Delta::touched).any(|id| matches!(id, ObjectId::Plant(_) | ObjectId::Aggregate(_) | ObjectId::DataPoint(_)));
        let bindings = if points_affected { self.point_bindings() } else { Default::default() };
        let changes = if points_affected { kxproject::points::Request { schematic, before: &original, candidate: &p, bindings: &bindings }.plan().map_err(|e| e.to_string())? } else { Vec::new() };
        if !changes.is_empty() {
            if let Some(link) = &self.project {
                let disk = Project::read(&link.file).map_err(|e| e.to_string())?;
                if disk != link.project {
                    return Err("Projektdatei inzwischen geändert. Vor der Datenpunktänderung neu öffnen.".into());
                }
            }
        }
        let mut moved = Vec::new();
        for change in &changes {
            let ObjectId::DataPoint(id) = change.id else { unreachable!() };
            if let Some(next) = &change.next {
                if p.objects().data_points.get(id) != Some(&next.point) {
                    deltas.push(p.apply(&Edit::Set(change.id, Object::DataPoint(next.point.clone()))).map_err(|e| e.to_string())?.delta);
                }
            }
            if let (Some(old), Some(_)) = (&change.old, &change.channel) {
                let new = change.next.as_ref().map(|s| s.key.clone());
                if new.as_ref() != Some(old) {
                    moved.push(MovedKey { old: old.clone(), new });
                }
            }
        }
        drop(original);
        let bound = if moved.is_empty() { BTreeMap::new() } else { self.point_channels() };
        let page = self.page_nums().first().copied().unwrap_or(1);
        let joined = !moved.is_empty();
        if joined {
            let mark = self.step_mark();
            self.rebind_points(page, &moved)?;
            if self.step_mark() == mark {
                return Err("Kanalzuordnung konnte nicht aktualisiert werden.".into());
            }
        }
        match schematic {
            None => {
                let text = own_text(&p);
                if let Err(e) = self.edit_kloxy(page, joined, |k| Ok(k.set_own_objects(text))) {
                    if joined {
                        self.rollback_project_step();
                    }
                    return Err(e.to_string());
                }
            }
            Some(_) => self.install_project(p, deltas, joined)?,
        }
        if self.proposal.ai_command {
            if let Some(proposal) = self.proposal.current.as_mut() {
                proposal.point_edits.extend(changes);
            }
        }
        let said: Vec<String> = moved
            .iter()
            .filter_map(|m| {
                let at = bound.get(&m.old)?;
                Some(match &m.new {
                    Some(new) => format!("Kanal {at} folgt: {new}."),
                    None => format!("Kanal {at} ist frei."),
                })
            })
            .collect();
        Ok(if said.is_empty() { message } else { format!("{message} {}", said.join(" ")) })
    }
}

/// Why the schematic has nowhere to keep its own objects. German, for the user.
const NO_STORE: &str = "Kein Schema geöffnet.";

/// A plant code without its prefix.
fn plant_code(code: &str) -> &str {
    code.trim().trim_start_matches('=').trim()
}

/// The plant `code` as the schematic sees it; one the project lacks but the schematic uses is added (its delta goes to
/// `deltas`).
fn plant_for(p: &mut Project, schematic: Option<Id<Schematic>>, code: &str, known: &BTreeSet<String>, deltas: &mut Vec<Delta>) -> Result<Id<Plant>, String> {
    if let Some(id) = p.point_plant(code, schematic).map_err(|e| e.to_string())? {
        return Ok(id);
    }
    if !known.contains(code) {
        return Err(format!("Die Anlage ={code} gibt es weder im Projekt noch im Schema."));
    }
    let plant = Plant { code: code.to_string(), schematic: p.plant_home(schematic), ..Plant::default() };
    let a = p.apply(&Edit::Add(Object::Plant(plant))).map_err(|e| e.to_string())?;
    deltas.push(a.delta);
    match a.new {
        Some(ObjectId::Plant(id)) => Ok(id),
        _ => Err(format!("Die Anlage ={code} wurde nicht angelegt.")),
    }
}

/// The cabinet named `name` (its name or the code of its place, `+SGK01`).
fn cabinet_named(p: &Project, name: &str) -> Result<Id<Cabinet>, String> {
    let t = p.objects();
    let place = name.trim_start_matches('+');
    t.cabinets
        .iter()
        .find(|(_, c)| c.name.trim().eq_ignore_ascii_case(name) || t.locations.get(c.location).is_some_and(|l| l.code.eq_ignore_ascii_case(place)))
        .map(|(id, _)| id)
        .ok_or_else(|| format!("Den Schrank «{name}» gibt es im Projekt nicht."))
}

/// Writes one cell into the objects of its row; the deltas, with a plant it adds first.
fn set_cell(p: &mut Project, schematic: Option<Id<Schematic>>, known: &BTreeSet<String>, c: &CellSet, catalog: Option<&dyn kxcatalog::repository::Articles>) -> Result<Vec<Delta>, String> {
    let label = c.field.label();
    let key = c.field.project_key().ok_or_else(|| format!("{label}: diese Spalte steht nicht in der Projektdatei."))?;
    if c.objects.is_empty() {
        return Err(format!("{label}: diese Zeile ist nur gezeichnet; nur Datenpunkte und Artikel des Projekts lassen sich hier ändern."));
    }
    let value = c.value.trim();
    let mut deltas = Vec::new();
    for id in &c.objects {
        let mut o = match p.objects().get(*id) {
            Some(ObjectRef::ProjectArticle(a)) => Object::ProjectArticle(a.clone()),
            Some(ObjectRef::DataPoint(d)) => Object::DataPoint(d.clone()),
            Some(_) => return Err(format!("{label}: diese Zeile ist kein Projektartikel und kein Datenpunkt.")),
            None => return Err("Dieses Objekt gibt es nicht (mehr).".into()),
        };
        match (&mut o, key) {
            (Object::ProjectArticle(a), "plant") => a.plant = if value.is_empty() { None } else { Some(plant_for(p, schematic, plant_code(value), known, &mut deltas)?) },
            (Object::DataPoint(_), "plant") if value.is_empty() => return Err("Ein Datenpunkt braucht seine Anlage.".into()),
            (Object::DataPoint(d), "plant") => d.plant = plant_for(p, schematic, plant_code(value), known, &mut deltas)?,
            (Object::ProjectArticle(a), "cabinet") => a.cabinet = if value.is_empty() { None } else { Some(cabinet_named(p, value)?) },
            (Object::ProjectArticle(a), k) => {
                a.set(k, value)?;
                if k == "article" {
                    if let Some(source) = catalog {
                        a.bind_article(source);
                    }
                }
            }
            (Object::DataPoint(d), k) => {
                d.set(k, value)?;
                // a new key without a number takes the next free one
                if d.number == 0 {
                    d.number = p.next_point_number_except(d, Some(*id));
                }
            }
            _ => return Err(format!("{label}: diese Zeile ist kein Projektartikel und kein Datenpunkt.")),
        }
        deltas.push(p.apply(&Edit::Set(*id, o)).map_err(|e| format!("{label}: {e}"))?.delta);
    }
    Ok(deltas)
}

/// The text the store keeps of the own objects: none once no article, data point, aggregate or automation object (station,
/// bus, network, consumer, field cable) is left.
pub(crate) fn own_text(p: &Project) -> String {
    let t = p.objects();
    let automation = t.stations.iter().next().is_some()
        || t.bus_segments.iter().next().is_some()
        || t.bus_devices.iter().next().is_some()
        || t.networks.iter().next().is_some()
        || t.consumers.iter().next().is_some()
        || t.field_cables.iter().next().is_some();
    if p.planning().empty() && t.articles.is_empty() && t.data_points.is_empty() && t.aggregates.is_empty() && !automation {
        String::new()
    } else {
        p.to_text()
    }
}

/// `proj.aggregates.take`: the aggregates of the schematic go into the project.
pub fn aggregates_take(w: &mut crate::workspace::Workspace) -> crate::commands::CommandOut {
    if !w.doc.is_open() {
        return crate::out::out_plain(w, false, "Kein Schema geöffnet.");
    }
    match w.doc.project_aggregates_take() {
        Ok(said) => crate::out::out_plain(w, true, said),
        Err(e) => crate::out::out_plain(w, false, e),
    }
}

pub(super) fn article_source() -> impl kxcatalog::repository::Articles {
    kxcatalog::store::company(&crate::base::settings::catalog_dir())
}

/// The import keeps the native PLC seats and point bindings. Ambiguous evidence stays visible.
#[derive(serde::Serialize, Default)]
pub struct Takeover {
    pub wired: usize,
    pub stations: usize,
    pub channels: usize,
    pub bus_devices: usize,
    pub bus_points: usize,
    pub plants: usize,
    pub open: Vec<String>,
    pub message: String,
}

impl crate::Workspace {
    pub fn engineering_takeover(&mut self) -> Result<Takeover, String> {
        self.doc.proposal.guard()?;
        let mark = self.doc.step_mark();
        match self.takeover_model() {
            Ok(report) => {
                self.doc.group_engineering_steps(mark);
                Ok(report)
            }
            Err(e) => {
                self.take_back_since(mark);
                Err(e)
            }
        }
    }

    fn takeover_model(&mut self) -> Result<Takeover, String> {
        use kxsdk::api::plant::aggregates::{adopt, parse_title, plant_key, scan};
        let wired = self.doc.data_points(&crate::plant::io::patterns(self))?;
        let mut report = Takeover::default();
        let labels = super::bus_takeover::scan(&self.doc, &mut report);
        let bus_rules = crate::base::settings::GENERATION_BUS_RULES.value_in(&self.doc);
        let hardware = crate::plant::plc::plc_catalog();
        let view = crate::plant::plc::derived(self, &hardware).ok_or("Kein Schema geöffnet.")?;
        let rules = self.doc.derive_rules();
        let cat = kxcatalog::store::company(&crate::plant::principle::catalog_dir());
        let first = self.doc.page_nums().first().copied().ok_or("Kein Blatt geöffnet.")?;
        self.doc
            .edit_plant_moving(first, false, true, |s, model| {
                let proposed = scan(s, model, Some(&cat));
                for a in &proposed {
                    if a.type_id.is_none() || a.anl.is_empty() {
                        report.open.push(format!("{} {}{} · Anlage oder Aggregattyp fehlt auf Blatt {:?}.", a.anl, a.code, a.num, a.pages));
                    }
                }
                let known: Vec<_> = proposed.into_iter().filter(|a| !a.anl.is_empty() && a.type_id.is_some()).collect();
                let count = adopt(model, Some(&cat), &known);
                report.message = format!("{count} neue Aggregate aus Blattfunktionen übernommen.");
                Ok(())
            })
            .map_err(String::from)?;
        self.doc.objects_commit(|p, schematic| {
            let mut changes = Vec::new();
            let cabinet = schematic.and_then(|id| p.objects().schematics.get(id)).and_then(|s| s.cabinet);
            let mut bindings = BTreeMap::new();
            let mut unresolved = BTreeSet::new();
            let checks: Vec<_> = view.proj.stations.iter().map(|st| kxplc::assign::StationChecks::new(&hardware, st)).collect();
            for (plc, check) in view.proj.stations.iter().zip(&checks) {
                let cpu = plc.sym;
                let candidates: Vec<_> = p
                    .objects()
                    .stations
                    .iter()
                    .filter(|(_, s)| {
                        (s.schematic.is_none() || s.schematic == schematic) && (s.cabinet.is_none() || s.cabinet == cabinet) && (cpu.is_some() && s.cpu == cpu || s.cpu.is_none() && s.tag == plc.tag)
                    })
                    .map(|(id, s)| (id, s.clone()))
                    .collect();
                let duplicate =
                    view.proj.stations.iter().any(|other| !std::ptr::eq(other, plc) && (cpu.is_some() && cpu == other.sym || (cpu.is_none() || other.sym.is_none()) && other.tag == plc.tag));
                if duplicate || candidates.len() > 1 {
                    unresolved.extend(plc.uses.iter().map(|u| u.dp.as_str()));
                    report.open.push(format!("{}: Station nicht eindeutig.", plc.tag));
                    continue;
                }
                let mut station = candidates.first().map(|(_, s)| s.clone()).unwrap_or_default();
                station.cpu = cpu;
                station.schematic = schematic;
                station.cabinet = cabinet;
                station.tag.clone_from(&plc.tag);
                if station.name.is_empty() {
                    station.name.clone_from(&plc.name);
                }
                station.head.clone_from(&plc.head);
                station.family.clone_from(&plc.family);
                let id = match candidates.first() {
                    Some((id, old)) => {
                        if *old != station {
                            changes.push(p.apply(&Edit::Set(ObjectId::Station(*id), Object::Station(station))).map_err(|e| e.to_string())?.delta);
                        }
                        *id
                    }
                    None => {
                        let added = p.apply(&Edit::Add(Object::Station(station))).map_err(|e| e.to_string())?;
                        changes.push(added.delta);
                        let Some(ObjectId::Station(id)) = added.new else { return Err("Station fehlt.".into()) };
                        id
                    }
                };
                report.stations += 1;
                for usage in &plc.uses {
                    if !usage.dp.is_empty() {
                        bindings.entry(usage.dp.as_str()).or_insert_with(Vec::new).push((id, check, usage));
                    }
                }
            }
            let in_scope = |plant: &Plant| crate::plant::plc::in_plc_scope(plant, schematic, cabinet);
            for wire in &wired {
                let code = plant_key(&wire.anl);
                let unmatched = || format!("Blatt {} · {} {} {} · kein eindeutiges Aggregat oder Signal.", wire.page, wire.device, wire.aggregate, wire.code);
                let Some((letter, num, _)) = parse_title(&wire.aggregate) else {
                    report.open.push(unmatched());
                    continue;
                };
                let Ok(Some(plant)) = p.point_plant(&code, schematic) else {
                    report.open.push(unmatched());
                    continue;
                };
                if !p.objects().plants.get(plant).is_some_and(in_scope) {
                    report.open.push(unmatched());
                    continue;
                }
                let tag = format!("{letter}{num}");
                if p.objects().aggregates.iter().filter(|(_, a)| a.plant == plant && a.tag() == tag).take(2).count() != 1 {
                    report.open.push(unmatched());
                    continue;
                }
                let Some(function) = wire.code.get(..1).and_then(kxproject::PointFunction::from_code) else {
                    report.open.push(unmatched());
                    continue;
                };
                let Some(number) = wire.code.get(1..).and_then(|v| v.parse::<u32>().ok()).filter(|n| *n > 0) else {
                    report.open.push(unmatched());
                    continue;
                };
                if function.io().class() != Some(wire.channel) {
                    report.open.push(unmatched());
                    continue;
                }
                let existing: Vec<_> = p.objects().data_points.iter().filter(|(_, d)| d.plant == plant && d.aggregate == tag && d.function == function && d.number == number).take(2).collect();
                if existing.len() > 1 {
                    report.open.push(unmatched());
                    continue;
                }
                if let Some((_, existing)) = existing.first() {
                    if existing.io != function.io() {
                        report.open.push(format!("{} · Signal im Schema weicht vom Modell ab.", existing.key(&code)));
                    }
                    continue;
                }
                let point = DataPoint { plant, aggregate: tag, function, number, io: function.io(), text: wire.device_name.clone(), ..Default::default() };
                match p.apply(&Edit::Add(Object::DataPoint(point))) {
                    Ok(added) => {
                        changes.push(added.delta);
                        report.wired += 1;
                    }
                    Err(e) => report.open.push(format!("{} · {e}", wire.device)),
                }
            }
            let plants: Vec<_> = p.objects().plants.iter().filter(|(_, x)| in_scope(x)).map(|(id, x)| (id, x.clone())).collect();
            for (id, mut plant) in plants {
                report.plants += 1;
                match p.derive_plant(&cat, id, &rules) {
                    Ok(derived) => changes.extend(derived.deltas),
                    Err(e) => report.open.push(format!("{}: {e}", plant.code)),
                }
                if p.point_plant(&plant.code, schematic).ok().flatten() != Some(id) {
                    report.open.push(format!("{}: Anlage nicht eindeutig.", plant.code));
                    report.open.extend(p.missing(&cat, id).into_iter().map(|m| m.text));
                    continue;
                }
                let mut stations = BTreeSet::new();
                let mut ambiguous = false;
                let mut points = BTreeMap::new();
                for (_, point) in p.objects().data_points.iter().filter(|(_, d)| d.plant == id) {
                    points.entry(point.key(&plant.code)).and_modify(|v| *v = None).or_insert(Some(point));
                }
                for (key, point) in points {
                    let channels = bindings.remove(key.as_str());
                    if unresolved.contains(key.as_str()) {
                        ambiguous = true;
                        report.open.push(format!("{key}: Station nicht eindeutig."));
                        continue;
                    }
                    let Some(point) = point else {
                        ambiguous = true;
                        report.open.push(format!("{key}: Datenpunkt nicht eindeutig."));
                        continue;
                    };
                    match channels.as_deref() {
                        Some([(station, check, usage)]) => {
                            let Some((class, signal)) = crate::plant::plc::point_requirements(point) else {
                                report.open.push(format!("{key}: Datenpunkt ohne Hardwareanschluss."));
                                continue;
                            };
                            let mut errors = check.errors(usage.slot, &usage.channel, class, signal.or(usage.signal)).peekable();
                            if errors.peek().is_some() {
                                report.open.extend(errors.map(|f| format!("{key}: {}", f.message)));
                                continue;
                            }
                            stations.insert(*station);
                            report.channels += 1;
                        }
                        Some(_) => {
                            ambiguous = true;
                            report.open.push(format!("{key}: Mehrere Kanäle."));
                        }
                        None if point.io.class().is_some() => report.open.push(format!("{key}: Kanal fehlt.")),
                        None => {}
                    }
                }
                if !ambiguous && stations.len() == 1 && plant.station.is_none() {
                    plant.station = stations.first().copied();
                    changes.push(p.apply(&Edit::Set(ObjectId::Plant(id), Object::Plant(plant))).map_err(|e| e.to_string())?.delta);
                } else if plant.station.is_some_and(|id| !stations.is_empty() && !stations.contains(&id)) {
                    report.open.push(format!("{}: Kanäle gehören zu einer anderen Station.", plant.code));
                } else if stations.len() > 1 {
                    report.open.push(format!("{}: Mehrere Stationen.", plant.code));
                }
                report.open.extend(p.missing(&cat, id).into_iter().map(|m| m.text));
            }
            super::bus_takeover::recover(p, schematic, &labels, &bus_rules, &mut changes, &mut report)?;
            report.open.extend(bindings.into_keys().map(|key| format!("{key}: Kein passender Datenpunkt.")));
            Ok((changes, "Stationen und Datenpunkte abgeglichen.".into()))
        })?;
        report.open.extend(self.doc.engineering_bus_check()?.into_iter().map(|f| f.text));
        Ok(report)
    }
}
