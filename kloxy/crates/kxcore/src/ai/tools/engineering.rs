//! The engineering model for the agents: plant types, plants made and derived from them, what a plant lacks, and the
//! tables of plants, aggregates, data points, bus segments, bus devices and stations. Every tool calls the operation the
//! dialogs and tables of the program call; a change goes into the task's proposal. Answers carry the revision they read,
//! objects by their stable ids (`plant:3`) and what is missing as open boundaries.

use crate::docs::engineering_plants::{MissingOut, NewPlantIn, PlantTypeOut};
use crate::docs::engineering_tables::CellIn;
use crate::workspace::Workspace;
use kxagents::answer::{Answer, Boundary, BoundaryKind, Ref, Stale};
use kxproject::{ObjectId, ObjectKind};
use kxsdk::api::tools::registry::ToolResult;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A table of the engineering model.
#[derive(Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Table {
    Plant,
    Aggregate,
    DataPoint,
    BusSegment,
    BusDevice,
    Station,
}

impl Table {
    fn kind(self) -> ObjectKind {
        match self {
            Table::Plant => ObjectKind::Plant,
            Table::Aggregate => ObjectKind::Aggregate,
            Table::DataPoint => ObjectKind::DataPoint,
            Table::BusSegment => ObjectKind::BusSegment,
            Table::BusDevice => ObjectKind::BusDevice,
            Table::Station => ObjectKind::Station,
        }
    }
}

/// Input of `engineering_plant_make`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlantMake {
    /// Anlagentyp des Firmenkatalogs ('id' aus engineering_plant_types)
    pub plant_type: String,
    /// Kennzeichen der neuen Anlage ohne '=', z. B. H01
    pub code: String,
    /// Bezeichnung, z. B. Heizgruppe Halle
    #[serde(default)]
    pub name: String,
    /// Optionen des Typs (Schlüssel und Wahl aus engineering_plant_types), z. B. {"pump": "bus"}; fehlende = Vorgabe
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}

/// A reviewed group of plants read from a schedule or a data sheet.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    /// Anlagen mit den Optionen des Firmenkatalogs. Keine fehlenden Angaben erfinden.
    pub plants: Vec<PlantMake>,
    /// Herkunft, zum Beispiel Dateiname und Seite der Anlageliste.
    pub source: String,
    /// Weitere Belege je Anlage und Option. Widersprüche vor der Übernahme klären.
    #[serde(default)]
    evidence: Vec<OptionEvidence>,
    /// Nur Quellen, Optionen und Katalogvorgaben prüfen, ohne eine Anlage anzulegen.
    #[serde(default)]
    preview: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct OptionEvidence {
    /// Kennzeichen der Anlage aus plants.
    code: String,
    /// Optionsschlüssel des Anlagentyps.
    key: String,
    /// Belegter Wert in der Einheit des Katalogs.
    value: String,
    /// Dokument und Fundstelle.
    source: String,
}

#[derive(Default, Serialize)]
struct CaptureReview {
    code: String,
    options: BTreeMap<String, String>,
    sources: BTreeMap<String, Vec<String>>,
    defaults: BTreeMap<String, String>,
    unspecified: Vec<String>,
}

fn plant_code(code: &str) -> &str {
    code.trim().trim_start_matches('=').trim()
}

impl CaptureReview {
    fn record(&mut self, key: &str, value: &str, source: &str) -> Result<(), String> {
        let (value, source) = (value.trim(), source.trim());
        if key.trim().is_empty() || value.is_empty() || source.is_empty() {
            return Err(format!("{} · {key} · Option, Wert und Quelle vollständig angeben.", self.code));
        }
        let sources = self.sources.entry(key.into()).or_default();
        let current = self.options.entry(key.into()).or_insert_with(|| value.into());
        if current != value {
            return Err(format!("{} · {key} · {current} ({}) oder {value} ({source})? Bitte den gültigen Wert klären.", self.code, sources.join(", ")));
        }
        if !sources.iter().any(|s| s == source) {
            sources.push(source.into());
        }
        Ok(())
    }
}

impl Capture {
    fn prepare(self, doc: &crate::workspace::Document) -> Result<(Vec<NewPlantIn>, Vec<CaptureReview>), String> {
        if self.source.trim().is_empty() || self.plants.is_empty() || self.plants.len() > 100 {
            return Err("Quelle und 1 bis 100 Anlagen angeben.".into());
        }
        let mut evidence = BTreeMap::<String, Vec<OptionEvidence>>::new();
        for e in self.evidence {
            evidence.entry(plant_code(&e.code).to_lowercase()).or_default().push(e);
        }
        let mut codes = std::collections::BTreeSet::new();
        let mut rows = Vec::new();
        let mut reviews = Vec::new();
        for p in self.plants {
            let code = plant_code(&p.code).to_string();
            if code.is_empty() || !codes.insert(code.to_lowercase()) {
                return Err(format!("Fehlendes oder doppeltes Kennzeichen: {code}"));
            }
            let mut review = CaptureReview { code: code.clone(), ..Default::default() };
            for (key, value) in p.options {
                review.record(&key, &value, &self.source)?;
            }
            for e in evidence.remove(&code.to_lowercase()).unwrap_or_default() {
                review.record(&e.key, &e.value, &e.source)?;
            }
            rows.push(NewPlantIn { code, plant_type: p.plant_type, name: p.name, options: review.options.clone() });
            reviews.push(review);
        }
        if let Some(code) = evidence.keys().next() {
            return Err(format!("Beleg für Anlage {code} ausserhalb des Auftrags."));
        }
        for (review, options) in reviews.iter_mut().zip(doc.capture_options(&rows)?) {
            for opt in options {
                if !review.options.contains_key(&opt.key) {
                    if let Some(value) = opt.default.filter(|v| !v.is_empty()) {
                        review.defaults.insert(opt.key, value);
                    } else {
                        review.unspecified.push(opt.key);
                    }
                }
            }
        }
        Ok((rows, reviews))
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Generate {
    /// Variante aus engineering_comparable. Bei Übernahme den Token der Vorschau angeben.
    #[serde(default)]
    pub example: Option<crate::ai::variants::Selection>,
    /// Genaue Kennzeichen aus der Anlagentabelle, z. B. H01. Bestehende Blätter werden abgeglichen.
    pub codes: Vec<String>,
    /// Bei verknüpfter Planung je Anlage die planning_revision der Vorschau mitgeben.
    #[serde(default)]
    pub planning: BTreeMap<String, String>,
    #[serde(default)]
    /// Signalvorgaben nach Anlage, Aggregat-ID und Teilschlüssel aus der Vorschau.
    pub choices: Vec<kxagents::evidence::Choice>,
    #[serde(default)]
    /// Prüfbare Vorgaben aus dem Auftrag mit Quelle, Anschlüssen und Zuweisungen.
    pub expected: Vec<kxsdk::api::tools::ExpectedDevice>,
    /// Nur den Plan und fehlende Angaben zeigen.
    #[serde(default)]
    pub preview: bool,
}

/// Input of the tools on one plant.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct OnPlant {
    /// die Anlage, z. B. plant:3
    pub plant: Ref,
}

/// Input of `engineering_table`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ReadTable {
    pub kind: Table,
}

/// One cell of `engineering_cells_set`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct CellSet {
    /// die Zeile, z. B. data_point:12
    pub object: Ref,
    /// Spalte ('key' aus engineering_table)
    pub key: String,
    /// der neue Text
    pub text: String,
    /// der Text, den du gelesen hast: hat er sich seither geändert, wird nichts gesetzt und die Antwort nennt die Felder
    #[serde(default)]
    pub was: Option<String>,
}

/// Input of `engineering_cells_set`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct CellsSet {
    /// 'revision.project' der Antwort, aus der du gelesen hast; stimmt sie noch, wird nichts verglichen
    #[serde(default)]
    pub base: Option<u64>,
    #[schemars(length(min = 1))]
    pub cells: Vec<CellSet>,
    /// Geänderte Felder nach dem Schreiben erneut lesen (benötigt engineering_table).
    #[serde(default)]
    pub read_back: bool,
}

/// Input of `engineering_rows_add`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct RowsAdd {
    pub kind: Table,
    /// je Zeile Spalte ('key') → Text
    #[schemars(length(min = 1))]
    pub rows: Vec<BTreeMap<String, String>>,
}

/// Input of `engineering_rows_remove`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct RowsRemove {
    #[schemars(length(min = 1))]
    pub objects: Vec<Ref>,
}

/// Input of `engineering_plant_copy`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct PlantCopy {
    pub plant: Ref,
    /// Kennzeichen der Kopie ohne '='
    pub code: String,
    #[serde(default)]
    pub name: String,
}

/// A plant a tool made, copied or derived.
#[derive(Serialize)]
struct PlantDone {
    plant: Ref,
    /// where it comes from: the plant type of the catalogue or the plant it copies
    source: String,
    message: String,
}

/// A row of a table: its object and the text of each column.
#[derive(Serialize)]
struct Row {
    id: Ref,
    cells: BTreeMap<String, String>,
}

fn object(r: &Ref) -> Result<ObjectId, String> {
    match r {
        Ref::Object(o) => Ok(*o),
        other => Err(format!("{other} ist kein Objekt des Projekts (erwartet z. B. plant:3).")),
    }
}

fn missing(m: MissingOut) -> Boundary {
    Boundary { at: Ref::Object(m.object), what: m.text, kind: BoundaryKind::Missing }
}

pub(super) fn answered<T: Serialize>(a: &Answer<T>, line: String) -> ToolResult {
    Ok((serde_json::to_value(a).map_err(|e| e.to_string())?, line))
}

/// Why `engineering_cells_set` set nothing.
pub(crate) enum CellsRefused {
    /// cells changed since they were read
    Stale(Stale),
    Refused(String),
}

impl Workspace {
    fn model_answer<T>(&self) -> Answer<T> {
        Answer::new(self.doc.revision_of(&[]))
    }

    /// `engineering_plant_types`: the plant types of the company catalogue with their options.
    pub(crate) fn ai_engineering_plant_types(&mut self) -> ToolResult {
        let mut a: Answer<PlantTypeOut> = self.model_answer();
        a.items = self.doc.engineering_plant_types();
        let n = a.items.len();
        answered(&a, format!("{n} Anlagentypen"))
    }

    /// `engineering_plant_make`: a plant of a type with its aggregates and data points, in the proposal; the answer names
    /// what it still lacks.
    pub(crate) fn ai_engineering_plant_make(&mut self, si: usize, a: PlantMake) -> ToolResult {
        let input = NewPlantIn { plant_type: a.plant_type.trim().into(), code: a.code.trim().into(), name: a.name.trim().into(), options: a.options };
        let (plant, message) = self.ai_in_proposal(si, "Anlage anlegen", |w| w.doc.engineering_plant_make(&input))?;
        self.plant_answer(plant, input.plant_type, message)
    }

    /// `engineering_plant_derive`: what the aggregates of a plant need and the project lacks, in the proposal.
    pub(crate) fn ai_engineering_plant_derive(&mut self, si: usize, a: OnPlant) -> ToolResult {
        let plant = object(&a.plant)?;
        let message = self.ai_in_proposal(si, "Anlage ableiten", |w| w.doc.engineering_plant_derive(plant))?;
        self.plant_answer(plant, String::new(), message)
    }

    /// `engineering_plant_copy`: a copy of a plant with its aggregates, bus devices and data points, in the proposal.
    pub(crate) fn ai_engineering_plant_copy(&mut self, si: usize, a: PlantCopy) -> ToolResult {
        let from = object(&a.plant)?;
        let (plant, message) = self.ai_in_proposal(si, "Anlage kopieren", |w| w.doc.engineering_plant_copy(from, &a.code, &a.name))?;
        self.plant_answer(plant, from.code(), message)
    }

    pub(crate) fn ai_capture(&mut self, si: usize, input: Capture) -> ToolResult {
        let source = input.source.trim().to_owned();
        let preview = input.preview;
        let (rows, review) = input.prepare(&self.doc)?;
        let n = rows.len();
        let results = if preview { Vec::new() } else { self.ai_in_proposal(si, "Anlagen aus Liste übernehmen", |w| w.doc.engineering_plants_make(&rows))? };
        let mut answer: Answer<PlantDone> = self.model_answer();
        for (id, message) in results {
            answer.open.extend(self.doc.engineering_missing(id)?.into_iter().map(missing));
            answer.items.push(PlantDone { plant: Ref::Object(id), source: source.clone(), message });
        }
        let verb = if preview { "geprüft" } else { "übernommen" };
        let (mut value, line) = answered(&answer, format!("{n} Anlagen {verb}"))?;
        value["review"] = json!(review);
        value["preview"] = json!(preview);
        Ok((value, line))
    }

    pub(crate) fn ai_generate(&mut self, si: usize, mut input: Generate) -> ToolResult {
        let owner = self.owner_of(si);
        if owner != self.ai.sessions[si].id && self.ai.sessions.iter().any(|s| s.id == owner && s.intent.is_some()) {
            return Err("Freigegebenen Auftrag im Hauptgespräch ausführen.".into());
        }
        if let Some(intent) = &self.ai.sessions[si].intent {
            intent.reconcile(&input.codes, &self.requirement_revision(&intent.clauses)?, &mut input.expected)?;
        }
        if !input.preview && self.ai.sessions[si].selected_example.as_ref() != input.example.as_ref().and_then(|e| e.token.as_ref()) {
            return Err("Variante aus der letzten Vorschau angeben.".into());
        }
        let selected = input.example.as_ref().map(|v| self.generation_example(si, v, input.preview)).transpose()?;
        let rows = self.doc.engineering_plant_states();
        let mut seen = std::collections::BTreeSet::new();
        if input.codes.is_empty() || input.codes.len() > 100 {
            return Err("1 bis 100 Anlagen angeben.".into());
        }
        let mut answer: Answer<Value> = self.model_answer();
        let mut work = Vec::new();
        let mut required = BTreeMap::new();
        let mut frozen = BTreeMap::new();
        for expected in &input.expected {
            expected.validate()?;
        }
        // A later call cannot bypass a conflict by omitting or substituting its evidence.
        if self.ai.sessions[si].intent.is_some() {
            let mut retained = self.ai.sessions[si].signal_choices.clone();
            for choice in &input.choices {
                if !input.codes.contains(&choice.code) {
                    return Err(format!("Anlage {} ausserhalb des Auftrags.", choice.code));
                }
                let same = |c: &&kxagents::evidence::Choice| c.code == choice.code && c.aggregate == choice.aggregate && c.part == choice.part;
                match retained.iter().find(same) {
                    Some(previous) if previous != choice => return Err("Signalquellen geändert. Auftrag erneut prüfen.".into()),
                    Some(_) => {}
                    None => retained.push(choice.clone()),
                }
            }
            self.ai.sessions[si].signal_choices.clone_from(&retained);
            input.choices = retained;
        }
        let mut choices = BTreeMap::new();
        for c in &input.choices {
            if !input.codes.contains(&c.code) {
                return Err(format!("Anlage {} ausserhalb des Auftrags.", c.code));
            }
            let prefix = format!("{} {} {} = ", c.code, c.aggregate, c.part);
            let reply = self.ai.sessions[si].msgs.iter().rev().find(|m| m.who == kxagents::agents::Who::User && m.text.trim().starts_with(&prefix)).map(|m| m.text.as_str());
            if choices.insert((&c.code, &c.aggregate, &c.part), c.resolve(reply)?).is_some() {
                return Err("Signalvorgaben pro Teil zusammenfassen.".into());
            }
        }
        for code in &input.codes {
            let row = rows.iter().find(|r| r.code == *code).ok_or_else(|| format!("Anlage {code} fehlt."))?;
            if !seen.insert(code) {
                return Err(format!("Anlage {code} doppelt angegeben."));
            }
            answer.open.extend(self.doc.engineering_missing(row.plant)?.into_iter().map(missing));
            let keep = if row.parts > 0 { self.generated_numbers() } else { Vec::new() };
            let ObjectId::Plant(owner) = row.plant else { return Err("Anlage fehlt.".into()) };
            let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
            if self.doc.generation_owner(&project, code)? != owner {
                return Err("Anlagenzuordnung unklar.".into());
            }
            if let Some(guard) = self.drawing_guards.get(&self.ai.sessions[si].id) {
                if let Err(reason) = guard.check_plant(&project, owner, code) {
                    if !input.preview {
                        return Err(reason);
                    }
                    answer.items.push(json!({"plant":row.plant,"code":code,"skipped":reason,"pending_checks":["Planung klären"]}));
                    continue;
                }
            }
            let scope = project.planning_context(owner, None);
            if let Some(reason) = scope.as_ref().and_then(|p| p.blocked.as_ref()) {
                if !input.preview {
                    return Err(reason.clone());
                }
                answer.items.push(json!({"plant":row.plant,"code":code,"skipped":reason,"planning":scope,"pending_checks":["Planung klären"]}));
                continue;
            }
            let revision = scope.as_ref().and_then(|s| s.revision.clone());
            if !input.preview && input.planning.get(code) != revision.as_ref() {
                return Err(format!("{code}: Anlagenplanung erneut prüfen und Stand aus der Vorschau angeben."));
            }
            frozen.insert(code.clone(), (owner, revision.clone()));
            let script = self.doc.engineering_script_with(code, &keep)?;
            for ((plant, id, part), wanted) in &choices {
                if *plant != code {
                    continue;
                }
                let mut signals = script.steps.iter().filter_map(|step| match step {
                    kxsdk::api::plant::generate::Step::Part { origin, signal, .. } if origin.part == **part && Ref::Object(origin.aggregate).to_string() == **id => Some(signal),
                    _ => None,
                });
                let Some(actual) = signals.next() else {
                    return Err(format!("{code} {id} {part} fehlt im Plan."));
                };
                if signals.next().is_some() || actual != wanted {
                    return Err(format!("{code} {id} {part} · Plan {actual}, gefordert {wanted}. Zuordnung prüfen."));
                }
            }
            if !input.preview && (row.lacking > 0 || !script.gaps.is_empty()) {
                return Err(format!("Anlage {code} ist unvollständig. Zuerst fehlende Angaben klären."));
            }
            required.insert(
                code.clone(),
                script
                    .steps
                    .iter()
                    .filter_map(|step| match step {
                        kxsdk::api::plant::generate::Step::Part { origin, .. } => Some((origin.clone(), step.fingerprint())),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            );
            if input.preview {
                let review = self.doc.generation_review(row.plant, code, None);
                let mut entry = json!({"plant":row.plant,"code":code,"script":script,"review":review});
                if let Some(revision) = revision {
                    entry["planning_revision"] = json!(revision);
                    entry["planning"] = json!(scope);
                    entry["pending_checks"] = json!(["Generierung", "Funktionsprüfung", "Freigabe"]);
                }
                if let Some(intent) = &self.ai.sessions[si].intent {
                    entry["requirements"] = json!(intent.clauses);
                }
                answer.items.push(entry);
            }
            work.push((code, row.parts > 0, row.plant));
        }
        if !input.preview {
            answer.items = self.ai_in_proposal(si, "Anlagen erzeugen", |w| {
                let mut items = Vec::new();
                let mut batch = crate::insert::GenerationBatch::default();
                batch.pending.extend(work.iter().map(|(code, _, _)| code.to_string()));
                for (code, again, plant) in work {
                    batch.pending.remove(code.as_str());
                    let result = w.generate_run(code, again, &mut batch)?;
                    let review = w.doc.generation_review(plant, code, Some(&result));
                    let mut entry = json!({"code":code,"plant":plant,"result":result,"review":review});
                    if let Some((_, Some(rev))) = frozen.get(code) {
                        entry["planning_revision"] = json!(rev);
                        entry["pending_checks"] = json!(["Funktionsprüfung", "Freigabe"]);
                    }
                    items.push(entry);
                }
                Ok(items)
            })?;
        }
        if !input.preview {
            let proposal = self.doc.proposal.current.as_mut().ok_or("Kein Vorschlag.")?;
            proposal.planning.extend(frozen);
            proposal.required_parts.extend(required);
            for e in input.expected {
                if !proposal.expectations.contains(&e) {
                    proposal.expectations.push(e);
                }
            }
        }
        let line = if input.preview { "Blattplan" } else { "Anlagen erzeugt" };
        let (mut value, line) = answered(&answer, format!("{line}: {}", input.codes.join(", ")))?;
        if input.preview {
            if let Some(example) = &selected {
                self.ai.sessions[si].selected_example = example["token"].as_str().map(str::to_owned);
            }
        } else if let Some(intent) = &self.ai.sessions[si].intent {
            self.ai.sessions[si].repair_revision = self.requirement_revision(&intent.clauses).ok();
        }
        if let Some(example) = selected {
            value["example"] = example;
        }
        Ok((value, line))
    }

    fn plant_answer(&mut self, plant: ObjectId, source: String, message: String) -> ToolResult {
        let mut a: Answer<PlantDone> = self.model_answer();
        a.open = self.doc.engineering_missing(plant)?.into_iter().map(missing).collect();
        a.items.push(PlantDone { plant: Ref::Object(plant), source, message: message.clone() });
        answered(&a, message)
    }

    /// `engineering_missing`: what a plant still lacks, as open boundaries.
    pub(crate) fn ai_engineering_missing(&mut self, a: OnPlant) -> ToolResult {
        let plant = object(&a.plant)?;
        let mut ans: Answer<Ref> = self.model_answer();
        ans.open = self.doc.engineering_missing(plant)?.into_iter().map(missing).collect();
        let n = ans.open.len();
        answered(&ans, format!("{}: {n} offen", plant.code()))
    }

    /// `engineering_table`: the rows of a table by object, with the columns that can be set.
    pub(crate) fn ai_engineering_table(&mut self, a: ReadTable) -> ToolResult {
        let t = self.doc.engineering_table(a.kind.kind().code())?;
        let mut ans: Answer<Row> = self.model_answer();
        ans.items = t.rows.into_iter().map(|r| Row { id: Ref::Object(r.id), cells: t.columns.iter().map(|c| c.key.clone()).zip(r.cells).collect() }).collect();
        let mut v = serde_json::to_value(&ans).map_err(|e| e.to_string())?;
        v["columns"] = json!(t.columns.iter().map(|c| json!({ "key": c.key, "label": c.label, "type": c.ty, "choices": c.choices, "writable": c.writable })).collect::<Vec<Value>>());
        let line = format!("Tabelle {}: {} Zeilen", t.title, ans.items.len());
        Ok((v, line))
    }

    fn cell_values(&self, fields: &[(ObjectId, &str)]) -> Vec<Option<String>> {
        let Some(p) = self.doc.objects_project() else { return vec![None; fields.len()] };
        p.table_cells(self.doc.project.as_ref().map(|l| l.schematic), fields)
    }

    /// Sets cells as the table does; when `base` is missing or no longer the project's revision, every cell whose text
    /// differs from what was read refuses the whole set with the fields that changed, and so does a cell without `was`.
    fn engineering_cells_checked(&mut self, si: usize, a: &CellsSet, fields: &[(ObjectId, &str)]) -> Result<String, CellsRefused> {
        let mut cells = Vec::new();
        let mut changed: BTreeMap<ObjectId, Vec<String>> = BTreeMap::new();
        let mut blind = Vec::new();
        let fresh = a.base == Some(self.doc.project_revision());
        let values = self.cell_values(fields);
        for ((c, &(id, _)), value) in a.cells.iter().zip(fields).zip(values) {
            if fresh && value.is_none() {
                return Err(CellsRefused::Refused(format!("{} · Feld {} ist in diesem Schema nicht verfügbar.", id.code(), c.key)));
            }
            match (fresh, &c.was) {
                (true, _) => {}
                (false, Some(was)) if value.as_deref() != Some(was.as_str()) => changed.entry(id).or_default().push(c.key.clone()),
                (false, Some(_)) => {}
                // nothing to compare with: only on the revision it was read at
                (false, None) => blind.push(format!("{} ({})", Ref::Object(id), c.key)),
            }
            cells.push(CellIn { object: id, key: c.key.clone(), text: c.text.clone() });
        }
        if !blind.is_empty() {
            let why = if a.base.is_some() { "Seit deinem Lesen hat sich das Projekt geändert" } else { "Ohne 'base' ist unklar, was du gelesen hast" };
            return Err(CellsRefused::Refused(format!(
                "{why}, nichts gesetzt: {} ohne 'was'. Gib zu jeder Zelle 'was' an (der gelesene Text) oder lies die Tabelle neu (engineering_table) und setze mit ihrer 'revision'.",
                blind.join("; ")
            )));
        }
        if !changed.is_empty() {
            return Err(CellsRefused::Stale(Stale { changed: changed.into_iter().map(|(id, keys)| (Ref::Object(id), keys)).collect() }));
        }
        self.ai_in_proposal(si, "Zellen setzen", |w| w.doc.engineering_cells_set(cells)).map_err(CellsRefused::Refused)
    }

    /// `engineering_cells_set`.
    pub(crate) fn ai_engineering_cells_set(&mut self, si: usize, a: CellsSet) -> ToolResult {
        let fields = a.cells.iter().map(|c| Ok((object(&c.object)?, c.key.as_str()))).collect::<Result<Vec<_>, String>>()?;
        if a.read_back {
            for kind in fields.iter().map(|(id, _)| id.kind()).collect::<std::collections::BTreeSet<_>>() {
                self.may_call(si, "engineering_table", &json!({"kind":kind.code()}))?;
            }
        }
        match self.engineering_cells_checked(si, &a, &fields) {
            Ok(message) => {
                let ans: Answer<Ref> = self.model_answer();
                let mut v = serde_json::to_value(&ans).map_err(|e| e.to_string())?;
                v["message"] = json!(message);
                if a.read_back {
                    let values = self.cell_values(&fields);
                    v["read_back"] = Value::Array(fields.into_iter().zip(values).map(|((id, key), text)| json!({"object":Ref::Object(id),"key":key,"text":text})).collect());
                }
                Ok((v, message))
            }
            Err(CellsRefused::Refused(e)) => Err(e),
            Err(CellsRefused::Stale(s)) => {
                let fields: Vec<String> = s.changed.iter().map(|(r, keys)| format!("{r} ({})", keys.join(", "))).collect();
                Err(format!(
                    "Seit deinem Lesen geändert, nichts gesetzt: {}. Lies die Tabelle neu (engineering_table) und setze mit den neuen Werten. {}",
                    fields.join("; "),
                    serde_json::to_string(&json!({ "stale": s })).unwrap_or_default()
                ))
            }
        }
    }

    /// `engineering_rows_add`: one object per row, in the proposal.
    pub(crate) fn ai_engineering_rows_add(&mut self, si: usize, a: RowsAdd) -> ToolResult {
        let rows: Vec<Vec<(String, String)>> = a.rows.into_iter().map(|r| r.into_iter().collect()).collect();
        let code = a.kind.kind().code();
        let (ids, message) = self.ai_in_proposal(si, "Zeilen anlegen", |w| w.doc.engineering_rows_add(code, rows))?;
        let mut ans: Answer<Ref> = self.model_answer();
        ans.items = ids.into_iter().map(Ref::Object).collect();
        answered(&ans, message)
    }

    /// `engineering_rows_remove`: objects of the tables, in the proposal.
    pub(crate) fn ai_engineering_rows_remove(&mut self, si: usize, a: RowsRemove) -> ToolResult {
        let ids = a.objects.iter().map(object).collect::<Result<Vec<_>, _>>()?;
        let message = self.ai_in_proposal(si, "Zeilen löschen", |w| w.doc.engineering_rows_remove(&ids))?;
        let ans: Answer<Ref> = self.model_answer();
        answered(&ans, message)
    }
}

/// Search within one sheet. An article or signal constraint requires evidence on the actual device.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Comparable {
    /// Quellenverweis einer geprüften Punktzuordnung für den Vergleich von Anbindungen.
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub offset: usize,
    pub page: i64,
    /// Funktionsklasse des Geräts oder sein exakter Symbolname.
    pub role: String,
    #[serde(default)]
    pub article: String,
    /// Exakte Signalbezeichnung aus Gerätebeschriftung oder Artikel.
    #[serde(default)]
    pub signal: String,
    /// Erforderliche Anschlussnamen.
    #[serde(default)]
    pub pins: Vec<String>,
    /// Erwartete Nachbarn, je Anschluss ein Symbolname.
    #[serde(default)]
    pub neighbours: std::collections::BTreeMap<String, String>,
    /// Nur explizit belegte Ausführungen berücksichtigen.
    #[serde(default)]
    pub variant: Option<kxagents::fit::Variant>,
    /// Bevorzugte Zielanschlüsse je Quellanschluss. Fehlende Pfade werden ausgewiesen.
    #[serde(default)]
    pub target_pins: BTreeMap<String, String>,
}

// Keep units and range separators. PT100, PT1000 and the upper bound of a range are distinct.
fn signal_matches(value: &str, signal: &str) -> bool {
    let normalize = |s: &str| s.to_lowercase().replace(['–', '−'], "-").replace(',', ".");
    let value = normalize(value);
    let needle = normalize(signal);
    if needle.is_empty() {
        return false;
    }
    let boundary = |c: char| !c.is_alphanumeric() && !matches!(c, '-' | '.');
    value.match_indices(&needle).any(|(i, _)| value[..i].chars().next_back().is_none_or(boundary) && value[i + needle.len()..].chars().next().is_none_or(boundary))
}

#[cfg(test)]
mod comparable_tests {
    #[test]
    fn engineering_signal_requires_complete_value() {
        use super::signal_matches;
        assert!(signal_matches("Antrieb 0–10 V (stetig)", "0-10 V"));
        assert!(!signal_matches("PT1000", "pt100"));
        assert!(!signal_matches("0–10 V", "10 V"));
        assert!(signal_matches("Fühler PT100", "pt100"));
    }
}

impl Workspace {
    pub(crate) fn ai_comparable(&mut self, si: usize, a: Comparable) -> ToolResult {
        if let Some(reference) = &a.reference {
            let rows = self.point_examples(si, reference)?;
            let total = rows.len();
            let items = rows.into_iter().skip(a.offset).take(20).collect::<Vec<_>>();
            return Ok((json!({"items":items,"total":total}), format!("{total} Anbindungen")));
        }
        let role = a.role.trim();
        let signal = a.signal.trim();
        if (!a.signal.is_empty() && signal.is_empty()) || (!a.article.is_empty() && a.article.trim().is_empty()) || a.pins.iter().any(|s| s.trim().is_empty()) {
            return Err("Leere Suchkriterien entfernen.".into());
        }

        if role.is_empty() || !self.doc.have_page(a.page) {
            return Err("Blatt und Gerätefunktion angeben.".into());
        }
        let pots = self.doc.potentials()?;
        let revision = self.doc.sheet_revision(a.page).map(|(id, revision)| json!({"sheet":id.as_u32(),"revision":revision}));
        let graph = pots.graphs.get(&a.page).ok_or("Anschlüsse des Blattes fehlen.")?;
        let sheet = self.doc.model(a.page).ok_or("Blatt fehlt.")?;
        let mut rows = Vec::new();
        let mut tags = BTreeMap::new();
        let mut excluded = BTreeMap::<&str, usize>::new();
        if a.target_pins.iter().chain(&a.neighbours).any(|(p, t)| p.trim().is_empty() || t.trim().is_empty()) {
            return Err("Leere Anschlussvorgabe.".into());
        }
        for d in &sheet.devices {
            let Some(sym) = d.placement else { continue };
            let function = match d.class {
                kxmodel::Class::Field(kxmodel::FieldKind::Sensor) => Some(["Sensor", "Fühler"]),
                kxmodel::Class::Field(kxmodel::FieldKind::Actuator) => Some(["Actuator", "Stellantrieb"]),
                kxmodel::Class::Field(kxmodel::FieldKind::Motor) => Some(["Motor", "Motor"]),
                _ => None,
            };
            if !function.is_some_and(|names| names.iter().any(|n| n.eq_ignore_ascii_case(role))) && !role.eq_ignore_ascii_case(&format!("{:?}", d.class)) && !role.eq_ignore_ascii_case(&d.symbol_name)
            {
                continue;
            }
            if !a.article.is_empty() && !d.article.eq_ignore_ascii_case(a.article.trim()) {
                *excluded.entry("article").or_default() += 1;
                continue;
            }
            let matches = |s: &str| signal_matches(s, signal);
            if !signal.is_empty() && !matches(&d.article) && !matches(&d.symbol_name) && !d.texts.iter().any(|t| matches(&t.text)) {
                *excluded.entry("signal").or_default() += 1;
                continue;
            }
            if let Some(wanted) = a.variant {
                let mut variants = d.texts.iter().map(|t| t.text.as_str()).chain([d.symbol_name.as_str(), d.article.as_str()]).filter_map(kxagents::fit::Variant::in_words);
                if variants.next() != Some(wanted) || variants.any(|v| v != wanted) {
                    *excluded.entry("variant").or_default() += 1;
                    continue;
                }
            }
            use crate::ai::proposal::pin_key;
            let pins: Vec<_> = d.pins.iter().map(|p| pin_key(&p.name, p.id)).collect();
            if !a.pins.iter().all(|p| pins.contains(p)) {
                *excluded.entry("pins").or_default() += 1;
                continue;
            }
            let mut topology = std::collections::BTreeMap::<String, Vec<String>>::new();
            let mut free = Vec::new();
            let mut assembly = std::collections::BTreeSet::new();
            let mut endpoints = BTreeMap::<String, Vec<Value>>::new();
            for (pin, key) in d.pins.iter().zip(&pins) {
                let near = topology.entry(key.clone()).or_default();
                if let Some(net) = graph.net_of_obj.get(&pin.id).and_then(|index| graph.nets.get(*index)) {
                    for peer in net.pins.iter().filter(|p| p.sym != sym) {
                        if let Some(f) = pots.facts.get(&peer.sym) {
                            near.push(f.name.clone());
                        }
                        assembly.insert(peer.sym.as_i64());
                        let symbol = pots.facts.get(&peer.sym).map(|f| &f.name);
                        let tag = tags.entry(peer.sym).or_insert_with(|| self.doc.tag_of(peer.sym, a.page));
                        endpoints.entry(key.clone()).or_default().push(json!({"page":a.page,"tag":tag,"symbol":symbol,"pin":pin_key(&peer.name,peer.obj),"placement":peer.sym.as_i64()}));
                    }
                }
                near.sort();
                if near.is_empty() {
                    free.push(key.clone())
                }
            }
            if !a.neighbours.iter().all(|(pin, name)| topology.get(pin).is_some_and(|v| v.contains(name))) {
                *excluded.entry("neighbours").or_default() += 1;
                continue;
            }
            let mut matched = BTreeMap::new();
            let mut gaps = BTreeMap::new();
            for (pin, target) in &a.target_pins {
                let exact = matches_path(endpoints.get(pin).map(Vec::as_slice).unwrap_or_default(), target, a.neighbours.get(pin).map(String::as_str));
                if exact {
                    matched.insert(pin, target);
                } else {
                    gaps.insert(pin, target);
                }
            }
            let extra: Vec<_> = pins.iter().filter(|p| !a.pins.is_empty() && !a.pins.contains(p)).collect();
            let mut open = vec!["Neues Kennzeichen vergeben."];
            if !signal.is_empty() || function.is_some() {
                open.push("Kanal für das neue Gerät noch nicht zugewiesen.")
            }
            rows.push((
                path_rank(gaps.len(), extra.len(),free.len()),
                d.id.as_u32(),
                json!({"matched_paths":matched,"gaps":gaps,"placement":sym.as_i64(),"neighbours":assembly,"local_endpoints":endpoints,"page":a.page,"element":d.id.as_u32(),"tag":d.tag(),"article":d.article,"symbol":d.symbol_name,"pins":topology,"extra_pins":extra,"unconnected":free,"open":open}),
            ));
        }
        rows.sort_by_key(|r| (r.0, r.1));
        let count = rows.len();
        let items: Vec<_> = rows.into_iter().skip(a.offset).take(20).map(|r| r.2).collect();
        Ok((json!({"revision":revision,"items":items,"total":count,"excluded":excluded}), format!("{count} passende Vorlagen")))
    }
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct DraftChapter {
    /// Anlage aus function_book, z. B. plant:3
    pub plant: Ref,
    /// Ergänzung aus Kundenauftrag oder Anlage mit {{plant.name}} und {{function.key.value}}. Vorhandenen Text beibehalten.
    pub text: String,
}

impl Workspace {
    pub(crate) fn ai_function_book(&self) -> ToolResult {
        let book = self.function_book(None, None)?;
        let count = book.chapters.len();
        Ok((serde_json::to_value(book).map_err(|e| e.to_string())?, format!("{count} Funktionsbeschriebe")))
    }

    pub(crate) fn ai_function_draft(&mut self, si: usize, input: DraftChapter) -> ToolResult {
        let plant = object(&input.plant)?;
        if input.text.trim().is_empty() {
            return Err("Text fehlt.".into());
        }
        let msg = self.ai_in_proposal(si, "Funktionsbeschreibung", move |w| {
            let c = w.function_book(None, None)?.chapters.into_iter().find(|c| c.id == plant).ok_or("Anlage fehlt.")?;
            let mut next = c.description.clone();
            if !next.chapter.is_empty() {
                next.chapter.push_str("\n\n");
            }
            next.chapter.push_str(input.text.trim());
            w.save_description(crate::functions::Draft { plant, previous: c.description, next })
        })?;
        Ok((json!({"plant":plant,"proposal":true}), msg))
    }
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct ReadSettings {
    /// Suchwort, leer für alle Projekteinstellungen
    #[serde(default)]
    pub query: String,
}
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ProposeSetting {
    /// Schlüssel aus settings_read mit proposable=true
    pub key: String,
    /// Bisheriger Wert aus settings_read. Bei Abweichung neu lesen.
    #[serde(default)]
    pub previous: Option<serde_json::Value>,
    /// Neuer Projektwert als JSON, z.B. "between" für numbering.terminal_insert
    pub value: serde_json::Value,
}
impl Workspace {
    pub(crate) fn ai_settings_read(&self, args: ReadSettings) -> ToolResult {
        use kxsdk::api::settings::SettingsHost;
        let rows = self.settings(&args.query)?;
        let count = rows.len();
        Ok((json!({"items":rows}), format!("{count} Projekteinstellungen")))
    }
    pub(crate) fn ai_settings_propose(&mut self, si: usize, args: ProposeSetting) -> ToolResult {
        use kxsdk::api::settings::SettingsHost;
        let proposal = self.propose_setting(&args.key, args.value)?;
        if args.previous.is_some_and(|v| v != proposal.previous) {
            return Err("Einstellung inzwischen geändert. Mit settings_read neu lesen.".into());
        }
        let data = json!({"proposal":proposal});
        let msg = self.ai_in_proposal(si, "Projekteinstellung", |w| w.stage_setting(proposal.clone()))?;
        let pending = &mut self.doc.proposal.current.as_mut().ok_or("Kein Vorschlag offen.")?.settings;
        pending.entry(proposal.key.clone()).and_modify(|change| change.value = proposal.value.clone()).or_insert(proposal);
        Ok((data, msg))
    }
}

fn matches_path(ends: &[Value], target: &str, neighbour: Option<&str>) -> bool {
    ends.iter().any(|e| e["pin"] == target && neighbour.is_none_or(|symbol| e["symbol"] == symbol))
}
fn path_rank(gaps: usize, extra: usize, free: usize) -> (usize, usize) {
    (gaps, extra + free)
}

#[test]
fn top_three_prefers_the_return_path_over_a_visual_match() {
    let mut hits = [0, 0];
    for (tag, page, x) in [("R2", 104, 120), ("R8", 240, 300)] {
        let mut rows = Vec::new();
        for (index, pin) in ["1", "2", "3", "4"].iter().enumerate() {
            let ends = [json!({"symbol":"terminal","pin":pin,"tag":tag,"page":page,"x":x}), json!({"symbol":"switch","pin":"4"})];
            let missing = usize::from(!matches_path(&ends, "4", Some("terminal")));
            rows.push((index, path_rank(missing, index, 0)));
        }
        rows.sort_by_key(|r| r.1 .1);
        hits[0] += usize::from(rows.iter().take(3).any(|r| r.0 == 3));
        rows.sort_by_key(|r| r.1);
        hits[1] += usize::from(rows.iter().take(3).any(|r| r.0 == 3));
    }
    assert_eq!(hits, [0, 2]);
}
