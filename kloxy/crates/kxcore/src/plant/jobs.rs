//! A host-selected native draft. Scripts never supply a file path or approve evidence.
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
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const DRAWING: &str = "Project.kxs";
const PROJECT: &str = "Project.kxp";
const INPUTS: &str = "job.json";
const STRUCTURE: &str = "generation.sheet_structure";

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

pub struct HeatingJob {
    root: PathBuf,
    workspace: Workspace,
    binding: HeatingInput,
    actions: Vec<Action>,
    inputs: Vec<u8>,
    protected: bool,
}

/// Dropping the preview cancels it. Only the host can submit it to the private workspace.
pub struct Preview {
    request: Request,
    token: String,
    pump: PumpRef,
    pub affected: Vec<String>,
}

impl Preview {
    pub fn pump(&self) -> &PumpRef {
        &self.pump
    }
}

impl HeatingJob {
    /// Reserve a new private directory under a trusted parent. Existing folders are never adopted.
    pub fn create(root: &Path, binding: HeatingInput, profile: Standard, brief: serde_json::Value) -> Result<Self, String> {
        let manifest = Manifest { format: 1, binding, profile, brief };
        if root.try_exists().map_err(|e| e.to_string())? {
            return Err("Auftragsordner bereits vorhanden.".into());
        }
        let (structure, actions) = manifest.read()?;
        kxadapter::native::publish_import(root, |staged| Self::initialise(staged, manifest, structure, actions))?;
        Self::open(root, false)
    }

    fn initialise(root: &Path, manifest: Manifest, structure: SheetStructure, actions: Vec<Action>) -> Result<(), String> {
        let inputs = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let empty = Path::new("");
        let mut w = create_workspace("Project", root, empty, empty, &manifest.binding.project, ProjectFormat::Kloxy, true)?;
        let result = w.setting_set(STRUCTURE, Scope::Project, Some(serde_json::to_value(structure).map_err(|e| e.to_string())?), "Projektvorlage");
        if !result.ok {
            return Err(result.message);
        }
        w.doc.objects_commit(|project, _| {
            let mut head = project.head().clone();
            head.number = manifest.binding.project.clone();
            head.standard_profile = manifest.profile.name.clone();
            head.standard_version = manifest.profile.version.to_string();
            let edit = project.apply(&Edit::SetHead(head)).map_err(|e| e.to_string())?;
            Ok((vec![edit.delta], "Projektprofil übernommen.".into()))
        })?;
        let project = &w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project;
        let request = Request { revision: project.planning_revision(), actions, target: Target::Brief };
        w.planning_preview(&request, Authority::Proposal)?;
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
        let inputs = fs::read(root.join(INPUTS)).map_err(|e| e.to_string())?;
        let manifest: Manifest = serde_json::from_slice(&inputs).map_err(|e| e.to_string())?;
        let (structure, actions) = manifest.read()?;
        let project = Project::read(&root.join(PROJECT)).map_err(|e| e.to_string())?;
        let mut members = project.objects().schematics.iter();
        if !matches!(members.next(),Some((_,sheet)) if sheet.path==DRAWING) || members.next().is_some() {
            return Err("Unerwartete Schema-Zuordnung.".into());
        }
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
        Ok(Self { root, workspace, binding: manifest.binding, actions, inputs, protected })
    }

    pub fn project(&self) -> &Project {
        &self.workspace.doc.project.as_ref().expect("validated native project").project
    }

    pub fn revision(&self) -> String {
        format!("{}/{}", fingerprint(&self.inputs), self.project().planning_revision())
    }

    fn check(&self, group: &PlantRef) -> Result<(), JobError> {
        let revision = self.revision();
        EditScope { project: &self.binding.project, revision: &revision, protected: self.protected }.check(group)?;
        if group.plant != self.binding.group_id {
            return Err(JobError::InvalidInput {});
        }
        if fs::read(self.root.join(INPUTS)).ok().as_ref() != Some(&self.inputs) || Project::read(&self.root.join(PROJECT)).ok().as_ref() != Some(self.project()) {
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
        let view = self.workspace.planning_preview(&request, Authority::Proposal).map_err(|_| JobError::InvalidInput {})?;
        let token = view["token"].as_str().ok_or(JobError::InvalidInput {})?.into();
        let affected = serde_json::from_value(view["impact"]["affected"].clone()).map_err(|_| JobError::InvalidInput {})?;
        let pump = PumpRef { group: op.group.clone(), pump: b.pump_id.clone() };
        Ok(Preview { request, token, pump, affected })
    }

    pub fn apply(&mut self, preview: Preview) -> Result<PumpRef, String> {
        self.check(&preview.pump.group).map_err(|e| format!("{e:?}"))?;
        self.workspace.planning_commit(&preview.request, Authority::Proposal, &preview.token)?;
        let mut pump = preview.pump;
        pump.group.revision = self.revision();
        Ok(pump)
    }
}
