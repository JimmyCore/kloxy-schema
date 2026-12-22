//! Run a bundled example only in a newly reserved project.
use super::Response;
use kxcore::{
    ai::worker::heating::stage,
    jobs::{HeatingInput, HeatingJob},
};
use kxsdk::api::standard::drawing::Standard;
use serde_json::{json, Value};
use std::{io::Read, path::Path, sync::Arc};

fn initialise(path: &str, input: impl Read) -> Result<HeatingJob, (u8, &'static str)> {
    let root = Path::new(path);
    if root.file_name().is_none() || root.try_exists().map_err(|_| (3, "inaccessibleTarget"))? {
        return Err((4, "targetExists"));
    }
    let mut bytes = Vec::new();
    input.take(65537).read_to_end(&mut bytes).map_err(|_| (2, "invalidInput"))?;
    if bytes.len() > 65536 {
        return Err((6, "inputLimit"));
    }
    let mut envelope: Value = serde_json::from_slice(&bytes).map_err(|_| (2, "invalidInput"))?;
    if envelope["version"] != 1 || envelope.as_object().is_none_or(|o| o.len() != 3) || !envelope["brief"].is_object() {
        return Err((2, "invalidInput"));
    }
    let profile: Standard = serde_json::from_value(envelope["profile"].take()).map_err(|_| (2, "invalidProfile"))?;
    if profile.name != "Kloxy Schema CH" || profile.version != 1 {
        return Err((2, "invalidProfile"));
    }
    let binding = HeatingInput {
        project: "school".into(),
        input: "heating".into(),
        version: "1".into(),
        group_key: "heating/main".into(),
        group_id: "H01".into(),
        pump_key: "circulation".into(),
        pump_id: "H01.PU001".into(),
    };
    HeatingJob::create(root, binding, profile, envelope["brief"].take()).map_err(|_| (2, "invalidDraft"))
}

fn overview(job: &HeatingJob) -> Value {
    let project = job.project();
    let ids = project.planning().items().keys().collect::<Vec<_>>();
    json!({"version":1,"status":"completed","verdict":"incomplete","project":project.head().number,"revision":job.revision(),"items":ids,"profile":project.head().standard_profile})
}

pub(super) fn init(path: &str, input: impl Read) -> Response {
    let _settings = kxcore::settings::SettingsHere::enter();
    initialise(path, input).map(|job| overview(&job))
}

pub(super) fn inspect(path: &str, validate: bool) -> Response {
    let _settings = kxcore::settings::SettingsHere::enter();
    let job = HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"))?;
    if validate {
        let mut result = overview(&job);
        let planning = job.project().planning();
        let mut fields = Vec::new();
        for (id, item) in planning.items() {
            for &key in item.kind.keys() {
                let decision = planning.effective(id, key).map(|(owner, d)| json!({"owner":owner,"status":d.status}));
                fields.push(json!({"id":id,"property":key,"decision":decision}));
            }
        }
        result["checks"] = json!({"nativeReopen":true,"engineeringRelease":false,"emptyPlan":planning.items().is_empty(),"fields":fields});
        result["reason"] = "releaseEvidenceIncomplete".into();
        result["status"] = "blocked".into();
        return Ok(result);
    }
    Ok(overview(&job))
}

pub(super) fn create(path: &str, input: impl Read) -> Response {
    let root = Path::new(path);
    let _settings = kxcore::settings::SettingsHere::enter();
    let mut job = initialise(path, input)?;
    let base = job.revision();
    let trial = stage(&mut job, &base, kxcore::ai::worker::heating::EXAMPLE, Arc::default(), &|| true).map_err(|_| (5, "previewFailed"))?;
    let affected = trial.affected().to_vec();
    let calls = trial.calls;
    let pump = trial.apply().map_err(|_| (4, "draftChanged"))?;
    drop(job);
    let reopened = HeatingJob::open(root, true).map_err(|_| (5, "reopenFailed"))?;
    if reopened.revision() != pump.group.revision || !reopened.project().planning().items().contains_key(&pump.pump) {
        return Err((5, "missingEvidence"));
    }
    Ok(json!({"version":1,"status":"completed","verdict":"incomplete","operation":"example.heating","base":base,
        "revision":pump.group.revision,"pump":pump,"affected":affected,"calls":calls,"reopened":true}))
}

/// Only bundled inputs can create a drawing. Never open a caller-supplied job here.
pub(super) fn drawing(path: &str, preset: &str) -> Response {
    let root = Path::new(path);
    let name = root.file_name().and_then(|s| s.to_str()).ok_or((2, "invalidTarget"))?;
    if name.trim() != name || [".kxs", ".kxp", ".ewf"].iter().any(|suffix| name.ends_with(suffix)) {
        return Err((2, "invalidTarget"));
    }
    let parent = root.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if root.try_exists().map_err(|_| (3, "inaccessibleTarget"))? {
        return Err((4, "targetExists"));
    }
    let _settings = kxcore::settings::SettingsHere::enter();
    let created = kxcore::jobs::open_training_copy(parent, name, preset).map_err(|_| (2, "invalidDraft"))?;
    drop(created);
    let mut reopened = kxcore::Workspace::open(&root.join("Project.kxs"));
    if !preset.starts_with("h01-") {
        let review = kxcore::ai::evidence::training::review(&mut reopened, preset).map_err(|_| (5, "verificationFailed"))?;
        return Ok(json!({"version":1,"operation":"example.drawing","preset":preset,"status":"completed","verdict":"incomplete","reopened":true,"drawing":review}));
    }
    let report = kxcore::ai::evidence::heating::review(&mut reopened, preset).map_err(|_| (5, "missingEvidence"))?;
    if !report.verified {
        return Err((5, "verificationFailed"));
    }
    Ok(json!({"version":1,"operation":"example.drawing","preset":preset,"status":"completed","verdict":"incomplete","reopened":true,"feedback":report}))
}
