//! A host-selected native draft. Scripts never supply a file path or approve evidence.
pub(crate) mod advice;
mod exchange;
pub use exchange::{exchange, exchange_file};
mod membership;
pub(crate) use membership::verified_mappings;
mod starter;
use super::pages::{create_workspace, ProjectFormat};
use crate::{
    base::settings::{admin::fingerprint, Scope, GENERATION_SHEET_STRUCTURE},
    docs::readings,
    Workspace,
};
use kxproject::{
    planning::{Action, Authority, Kind, Property, Request, Target, Value},
    Edit, Project,
};
use kxsdk::api::{
    standard::{drawing::Standard, sheet_structure::SheetStructure},
    tools::engineering::{EditScope, EnsurePlant, EnsurePump, JobError, Operation, PlantRef, Power, PumpRef},
};
pub use membership::{product_pack, ModulePreview, NativeAccess, NativeJob, ProjectDraft, StudioModule};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const DRAWING: &str = "Project.kxs";
const PROJECT: &str = "Project.kxp";
const INPUTS: &str = "job.json";
const STRUCTURE: &str = "generation.sheet_structure";

/// Only a host can explicitly choose a training example. A partial brief alone draws nothing.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Starter {
    MixedHeatingV1,
}

/// Keys and document identity are bound by the host, independently of script arguments.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatingInput {
    pub project: String,
    pub input: String,
    pub version: String,
    pub group_key: String,
    pub group_id: String,
    pub pump_key: String,
    pub pump_id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    starter: Option<Starter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restored_from: Option<String>,
    binding: HeatingInput,
    profile: Standard,
    brief: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    target: Target,
    rows: Vec<readings::Reading>,
}

impl Manifest {
    fn read(&self) -> Result<(SheetStructure, Vec<Action>), String> {
        let b = &self.binding;
        if self.format != 1
            || self.profile.version == 0
            || self.profile.name.trim().is_empty()
            || self.profile.new_schematic_format != "kloxy"
            || [&b.project, &b.input, &b.version, &b.group_key, &b.group_id, &b.pump_key, &b.pump_id].iter().any(|v| v.trim().is_empty() || v.len() > 128 || v.chars().any(char::is_control))
        {
            return Err("Ungültiges Projekt oder Profil.".into());
        }
        let structure = serde_json::from_value(self.profile.values.get(STRUCTURE).ok_or("Blattstruktur fehlt.")?.clone()).map_err(|e| e.to_string())?;
        let brief: Brief = serde_json::from_value(self.brief.clone()).map_err(|e| e.to_string())?;
        if brief.target != Target::Brief {
            return Err("Anlagenauftrag erwartet.".into());
        }
        let actions = readings::actions(brief.rows)?;
        let mut ids = std::collections::BTreeSet::new();
        let mut wired = false;
        for a in &actions {
            match a {
                Action::Add { id, kind, parent, source, .. } if ids.insert(id) && source.version == b.version => {
                    let valid = if id == &b.group_id {
                        *kind == Kind::Plant && parent.is_none()
                    } else {
                        parent.as_ref() == Some(&b.group_id)
                            && match kind {
                                Kind::Pump => id == &b.pump_id,
                                Kind::Valve | Kind::Sensor => id != &b.pump_id,
                                _ => false,
                            }
                    };
                    if !valid {
                        return Err("Anlage oder Gerätezuordnung widersprüchlich.".into());
                    }
                }
                Action::Set { id, key, evidence, .. } if ids.contains(id) && evidence.source.version == b.version => {
                    if id == &b.pump_id && *key == Property::Communication {
                        if evidence.value != Some(Value::Text("wired".into())) {
                            return Err("Anbindung widersprüchlich.".into());
                        }
                        wired = true;
                    }
                }
                _ => return Err("Quelle oder Kennung widersprüchlich.".into()),
            }
        }
        if !wired || !ids.contains(&b.group_id) || !ids.contains(&b.pump_id) {
            return Err("Anlage oder Pumpe fehlt.".into());
        }
        Ok((structure, actions))
    }
}

// The private example owns one small drawing. Include saved sheet edits even
// when the linked project and its planning revision have not changed.
fn drawing_revision(root: &Path) -> std::io::Result<u64> {
    membership::validate_files(&root.join(DRAWING)).map_err(std::io::Error::other)?;
    drawing_digest(&root.join(DRAWING))
}

fn drawing_digest(dir: &Path) -> std::io::Result<u64> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    kxkxp::io::folder_files(dir)?.hash(&mut hash);
    Ok(hash.finish())
}

pub struct HeatingJob {
    drawing: u64,
    root: PathBuf,
    workspace: Workspace,
    binding: HeatingInput,
    actions: Vec<Action>,
    inputs: Vec<u8>,
    protected: bool,
    fresh: bool,
}

/// Dropping the preview cancels it. Only the host can submit it to the private workspace.
pub struct Preview {
    projected: Project,
    request: Request,
    token: String,
    pump: PumpRef,
    pub affected: Vec<String>,
}

impl Preview {
    pub(crate) fn mixed_inputs(&self) -> Result<u32, Vec<&'static str>> {
        use kxproject::planning::Status;
        let plan = self.projected.planning();
        let mut gaps = Vec::new();
        let fields = [
            ("H01", Kind::Plant, Property::Medium, "Wasser"),
            ("H01.PU001", Kind::Pump, Property::Communication, "wired"),
            ("H01.V01", Kind::Valve, Property::Actuation, "2-10V"),
            ("H01.T01", Kind::Sensor, Property::Communication, "wired"),
            ("H01.T02", Kind::Sensor, Property::Communication, "wired"),
        ];
        if plan.items().len() != fields.len() {
            gaps.push("H01.scope");
        }
        let selected = |id: &str, key| {
            plan.effective(id, key)
                .filter(|(owner, d)| *owner == id && matches!(d.status, Status::Proposed | Status::Confirmed) && !d.deferred && d.alternatives.is_empty())
                .and_then(|(_, d)| d.selected.value.as_ref())
        };
        for (id, kind, key, value) in fields {
            let single = plan.items().get(id).is_some_and(|item| item.kind == kind && item.binding.is_none() && item.quantity.unwrap_or(1) == 1);
            if !single || !matches!(selected(id, key), Some(Value::Text(s)) if s == value) {
                gaps.push(id);
            }
        }
        let power = match selected("H01.PU001", Property::Power) {
            Some(Value::Number(n)) if *n > 0. && n.fract() == 0. && *n <= u32::MAX as f64 => *n as u32,
            _ => {
                gaps.push("H01.PU001.power");
                0
            }
        };
        if gaps.is_empty() {
            Ok(power)
        } else {
            Err(gaps)
        }
    }
    pub fn pump(&self) -> &PumpRef {
        &self.pump
    }
}

fn new_workspace(root: &Path, name: &str, profile: &Standard, structure: SheetStructure) -> Result<Workspace, String> {
    let empty = Path::new("");
    let mut w = create_workspace("Project", root, empty, empty, name, ProjectFormat::Kloxy, true)?;
    let result = w.setting_set(STRUCTURE, Scope::Project, Some(serde_json::to_value(structure).map_err(|e| e.to_string())?), "Projektvorlage");
    if !result.ok {
        return Err(result.message);
    }
    w.doc.objects_commit(|project, _| {
        let mut head = project.head().clone();
        head.number = name.into();
        head.standard_profile = profile.name.clone();
        head.standard_version = profile.version.to_string();
        let edit = project.apply(&Edit::SetHead(head)).map_err(|e| e.to_string())?;
        Ok((vec![edit.delta], "Projektprofil übernommen.".into()))
    })?;

    Ok(w)
}

/// Create an independent native example inside a new, named subdirectory.
pub fn open_training_copy(folder: &Path, name: &str, preset: &str) -> Result<Workspace, String> {
    let stem = super::pages::schematic_name(name)?;
    if stem.len() > 128 || stem.chars().any(char::is_control) || !folder.is_dir() || stem.ends_with(['.', ' ']) || stem.contains(['<', '>', '"', '|', '?', '*']) {
        return Err("Ungültiger Projektordner.".into());
    }
    let mut profile: Standard = serde_json::from_str(include_str!("jobs/starter/standard.json")).map_err(|e| e.to_string())?;
    let (kind, layout) = preset.split_once('-').ok_or("Unbekannte Übungsvorlage.")?;
    match layout {
        "ch" => {}
        "compact" => {
            let layout = serde_json::from_str(include_str!("jobs/starter/compact.json")).map_err(|e| e.to_string())?;
            profile.values.insert(STRUCTURE.into(), layout);
        }
        _ => return Err("Unbekannte Übungsvorlage.".into()),
    }
    if kind != "h01" {
        return starter::examples::create(&folder.join(stem), stem, profile, kind);
    }
    let starter = Starter::MixedHeatingV1;
    let (mut binding, brief) = starter::inputs(starter);
    binding.project = stem.into();
    let manifest = Manifest { format: 1, restored_from: None, binding, profile, brief, starter: Some(starter) };
    Ok(HeatingJob::create_private(&folder.join(stem), manifest)?.workspace)
}

impl HeatingJob {
    /// Reserve a new private directory under a trusted parent. Existing folders are never adopted.
    pub fn create(root: &Path, binding: HeatingInput, profile: Standard, brief: serde_json::Value) -> Result<Self, String> {
        Self::create_private(root, Manifest { format: 1, restored_from: None, binding, profile, brief, starter: None })
    }

    pub fn create_example(root: &Path, profile: Standard, starter: Starter) -> Result<Self, String> {
        let (binding, brief) = starter::inputs(starter);
        Self::create_private(root, Manifest { format: 1, restored_from: None, binding, profile, brief, starter: Some(starter) })
    }

    /// Heating-only entry point for hosts that verify a pump feedback circuit.
    pub fn open_example_copy(folder: &Path, name: &str, preset: &str) -> Result<Workspace, String> {
        if !matches!(preset, "h01-ch" | "h01-compact") {
            return Err("Heizungsprofil erwartet.".into());
        }
        open_training_copy(folder, name, preset)
    }

    /// Keep the initial project private through execution and cold verification.
    pub fn build<T>(root: &Path, binding: HeatingInput, profile: Standard, brief: serde_json::Value, publish: bool, execute: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
        Self::build_guarded(root, binding, profile, brief, publish, |stage, _| execute(stage), || Ok(()))
    }

    pub fn build_guarded<T>(
        root: &Path,
        binding: HeatingInput,
        profile: Standard,
        brief: serde_json::Value,
        publish: bool,
        execute: impl FnOnce(&Path, Self) -> Result<T, String>,
        validate: impl FnMut() -> Result<(), String>,
    ) -> Result<T, String> {
        let manifest = Manifest { format: 1, restored_from: None, binding, profile, brief, starter: None };
        let (structure, actions) = manifest.read()?;
        kxadapter::native::stage_import_guarded(
            root,
            publish,
            |staged| {
                Self::initialise(staged, manifest, structure, actions)?;
                let mut job = Self::open(staged, false)?;
                job.fresh = true;
                execute(staged, job)
            },
            validate,
        )
    }

    fn create_private(root: &Path, manifest: Manifest) -> Result<Self, String> {
        if root.try_exists().map_err(|e| e.to_string())? {
            return Err("Auftragsordner bereits vorhanden.".into());
        }
        let (structure, actions) = manifest.read()?;
        kxadapter::native::publish_import(root, |staged| Self::initialise(staged, manifest, structure, actions))?;
        Self::open(root, false)
    }

    fn initialise(root: &Path, manifest: Manifest, structure: SheetStructure, actions: Vec<Action>) -> Result<(), String> {
        let inputs = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let mut w = new_workspace(root, &manifest.binding.project, &manifest.profile, structure)?;
        let project = &w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project;
        let request = Request { revision: project.planning_revision(), actions, target: Target::Brief };
        let preview = w.planning_preview(&request, Authority::Proposal)?;
        if let Some(template) = manifest.starter {
            w.planning_commit(&request, Authority::Proposal, preview["token"].as_str().ok_or("Vorschau fehlt.")?)?;
            starter::draw(&mut w, template)?;
        }
        w.save()?;
        drop(w);
        fs::write(root.join(INPUTS), inputs).map_err(|e| e.to_string())?;
        Self::open(root, true).map(drop)
    }

    pub fn open(root: &Path, protected: bool) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        for name in [INPUTS, PROJECT, DRAWING] {
            let path = root.join(name);
            if path.canonicalize().map_err(|e| e.to_string())? != path {
                return Err("Projektverweis ausserhalb des Auftrags.".into());
            }
        }
        for name in [INPUTS, PROJECT] {
            kxscript::host::open_input(&root.join(name)).map_err(|e| e.to_string())?;
        }
        let inputs = kxkxp::io::read_limited(&root.join(INPUTS)).map_err(|e| e.to_string())?;
        let manifest: Manifest = serde_json::from_slice(&inputs).map_err(|e| e.to_string())?;
        let (structure, actions) = manifest.read()?;
        let project = Project::read(&root.join(PROJECT)).map_err(|e| e.to_string())?;
        let mut members = project.objects().schematics.iter();
        if !matches!(members.next(),Some((_,sheet)) if sheet.path==DRAWING) || members.next().is_some() {
            return Err("Unerwartete Schema-Zuordnung.".into());
        }
        let drawing = drawing_revision(&root).map_err(|e| e.to_string())?;
        let workspace = Workspace::open(&root.join(DRAWING));
        if workspace.doc.kloxy.is_none() || workspace.doc.error.is_some() {
            return Err("Schema kann nicht geöffnet werden.".into());
        }
        let link = workspace.doc.project.as_ref().ok_or("Projekt fehlt.")?;
        let head = link.project.head();
        if link.project != project
            || link.file.canonicalize().map_err(|e| e.to_string())? != root.join(PROJECT)
            || head.number != manifest.binding.project
            || head.standard_profile != manifest.profile.name
            || head.standard_version != manifest.profile.version.to_string()
            || GENERATION_SHEET_STRUCTURE.value_in(&workspace.doc) != structure
        {
            return Err("Projekt oder Blattprofil geändert.".into());
        }
        Ok(Self { drawing, root, workspace, binding: manifest.binding, actions, inputs, protected, fresh: false })
    }

    /// Fork a retained draft. Only the host metadata changes, never the native files.
    pub fn restore(&self, base: &str, target: &Path) -> Result<String, String> {
        if self.revision() != base {
            return Err("Veralteter Entwurf.".into());
        }
        let mut manifest: Manifest = serde_json::from_slice(&self.inputs).map_err(|e| e.to_string())?;
        manifest.restored_from = Some(base.to_owned());
        let inputs = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let mut revision = String::new();
        let source = ProjectDraft::open(&self.root.join(PROJECT))?;
        source.publish_checked(target, |stage| {
            fs::write(stage.join(INPUTS), inputs).map_err(|e| e.to_string())?;
            let cold = Self::open(stage, true)?;
            revision = cold.revision();
            if revision == base || cold.drawing != self.drawing || cold.project() != self.project() {
                return Err("Entwurf konnte nicht wiederhergestellt werden.".into());
            }
            self.current_source().map_err(|_| "Quelle geändert.".to_string())
        })?;
        Ok(revision)
    }

    pub(crate) fn is_fresh(&self) -> bool {
        self.fresh
    }
    /// Only the outer import can publish this workspace. Failure discards it as a unit.
    pub(crate) fn draw_mixed(&mut self, title: &str, power: u32) -> Result<serde_json::Value, String> {
        if !self.fresh || self.protected {
            return Err("Neuer privater Auftrag erforderlich.".into());
        }
        self.fresh = false;
        self.current_source().map_err(|_| "Auftrag geändert.")?;
        let result = starter::draw_mixed(&mut self.workspace, title, Some(power))?;
        self.workspace.save()?;
        self.drawing = drawing_revision(&self.root).map_err(|e| e.to_string())?;
        Ok(result)
    }
    /// Hand the private session to the editor with its undo history intact.
    pub fn into_workspace(self) -> Result<Workspace, JobError> {
        if self.protected {
            return Err(JobError::ProtectedEdit {});
        }
        self.current_source()?;
        Ok(self.workspace)
    }
    pub fn project(&self) -> &Project {
        &self.workspace.doc.project.as_ref().expect("validated native project").project
    }

    pub fn revision(&self) -> String {
        format!("{}/{}/{:016x}", fingerprint(&self.inputs), self.project().planning_revision(), self.drawing)
    }

    /// List sheets only while the selected saved draft is still current.
    pub fn snapshot_pages(&self, base: &str) -> Result<std::collections::BTreeSet<i64>, JobError> {
        if base != self.revision() {
            return Err(JobError::StaleRevision {});
        }
        self.current_source()?;
        Ok(self.workspace.doc.book_pages().into_iter().map(|(page, _)| page).collect())
    }

    /// Check the backing files once per batch and retain only one SVG at a time.
    pub fn visit_sheets(&mut self, base: &str, mut visit: impl FnMut(i64, &str)) -> Result<(), JobError> {
        for page in self.snapshot_pages(base)? {
            let svg = self.workspace.doc.sheet_svg(page).map_err(|_| JobError::InvalidInput {})?;
            visit(page, &svg);
        }
        self.current_source()
    }

    /// Render one page of a pinned snapshot without opening an output path.
    pub fn render_sheet(&mut self, base: &str, page: i64) -> Result<String, JobError> {
        if base != self.revision() {
            return Err(JobError::StaleRevision {});
        }
        self.current_source()?;
        let svg = self.workspace.doc.sheet_svg(page).map_err(|_| JobError::InvalidInput {})?;
        self.current_source()?;
        Ok(svg)
    }

    /// Host-selected job only. Reads are permitted on protected copies.
    pub fn context(&self, base: &str, request: kxsdk::api::tools::context::Query, preview: Option<&Preview>) -> Result<kxsdk::api::tools::context::Context, JobError> {
        if base != self.revision() {
            return Err(JobError::StaleRevision {});
        }
        self.current_source()?;
        if let Some(staged) = preview {
            self.check(&staged.pump.group)?;
        }
        let trace = matches!(&request, kxsdk::api::tools::context::Query::Trace { .. });
        let project = preview.map_or_else(|| self.project(), |p| &p.projected);
        let mut result = kxsdk::api::tools::context::query(project, base, request, |_| true, preview.map(|p| p.affected.as_slice()))?;
        if trace {
            for item in &mut result.items {
                self.workspace.engineering_trace(project, item).map_err(|_| JobError::InvalidInput {})?;
            }
        }
        Ok(result)
    }

    fn check(&self, group: &PlantRef) -> Result<(), JobError> {
        let revision = self.revision();
        EditScope { project: &self.binding.project, revision: &revision, protected: self.protected }.check(group)?;
        if group.plant != self.binding.group_id {
            return Err(JobError::InvalidInput {});
        }
        self.current_source()
    }

    fn current_source(&self) -> Result<(), JobError> {
        if drawing_revision(&self.root).ok() != Some(self.drawing)
            || [INPUTS, PROJECT].iter().any(|name| kxscript::host::open_input(&self.root.join(name)).is_err())
            || kxkxp::io::read_limited(&self.root.join(INPUTS)).ok().as_ref() != Some(&self.inputs)
            || Project::read(&self.root.join(PROJECT)).ok().as_ref() != Some(self.project())
        {
            return Err(JobError::StaleRevision {});
        }
        Ok(())
    }

    pub fn ensure_plant(&self, op: &EnsurePlant) -> Result<PlantRef, JobError> {
        let b = &self.binding;
        if !op.validate() || op.source.input != b.input || op.source.version != b.version || op.key != b.group_key || op.label != b.group_id {
            return Err(JobError::InvalidInput {});
        }
        let group = PlantRef { project: b.project.clone(), revision: self.revision(), plant: b.group_id.clone() };
        self.check(&group)?;
        Ok(group)
    }

    pub fn preview_pump(&self, op: &EnsurePump) -> Result<Preview, JobError> {
        self.check(&op.group)?;
        let b = &self.binding;
        if !op.validate() || op.key != b.pump_key || op.source.input != b.input || op.source.version != b.version {
            return Err(JobError::InvalidInput {});
        }
        let power: Vec<_> = self
            .actions
            .iter()
            .filter_map(|a| match a {
                Action::Set { id, key: Property::Power, evidence, .. } if id == &b.pump_id => Some(evidence),
                _ => None,
            })
            .collect();
        match (&op.power, power.as_slice()) {
            (Power::Unknown {}, []) => (),
            (Power::Known { value, .. }, [reading]) if reading.unit == "W" && reading.value == Some(Value::Number(value.get().into())) => (),
            _ => return Err(JobError::InvalidInput {}),
        }
        let request = Request { revision: self.project().planning_revision(), actions: self.actions.clone(), target: Target::Brief };
        let (view, projected) = self.workspace.planning_draft(&request, Authority::Proposal).map_err(|_| JobError::InvalidInput {})?;
        let token = view["token"].as_str().ok_or(JobError::InvalidInput {})?.into();
        let affected = serde_json::from_value(view["impact"]["affected"].clone()).map_err(|_| JobError::InvalidInput {})?;
        let pump = PumpRef { group: op.group.clone(), pump: b.pump_id.clone() };
        Ok(Preview { projected, request, token, pump, affected })
    }

    pub fn apply(&mut self, preview: Preview) -> Result<PumpRef, String> {
        self.apply_guarded(preview, || true)
    }

    pub(crate) fn apply_guarded(&mut self, preview: Preview, allowed: impl Fn() -> bool) -> Result<PumpRef, String> {
        self.check(&preview.pump.group).map_err(|e| format!("{e:?}"))?;
        self.workspace.planning_commit_guarded(&preview.request, Authority::Proposal, &preview.token, allowed)?;
        let mut pump = preview.pump;
        pump.group.revision = self.revision();
        Ok(pump)
    }
}
