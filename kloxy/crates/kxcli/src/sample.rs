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
    let (binding, profile, brief) = inputs(input)?;
    HeatingJob::create(root, binding, profile, brief).map_err(|_| (2, "invalidDraft"))
}

pub(super) fn inputs(input: impl Read) -> Result<(HeatingInput, Standard, Value), (u8, &'static str)> {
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
    Ok((binding, profile, envelope["brief"].take()))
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

pub(super) fn query(path: &str, base: &str, input: impl Read) -> Response {
    let request = super::read_json(input)?;
    let _settings = kxcore::settings::SettingsHere::enter();
    let job = HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"))?;
    let view = job.context(base, request, None).map_err(|e| match e {
        kxsdk::api::tools::engineering::JobError::StaleRevision {} => (4, "draftChanged"),
        _ => (2, "invalidQuery"),
    })?;
    Ok(json!(view))
}

pub(super) fn restore(path: &str, base: &str, target: &str) -> Response {
    let _settings = kxcore::settings::SettingsHere::enter();
    let job = HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"))?;
    if job.revision() != base {
        return Err((4, "draftChanged"));
    }
    let dest = std::path::absolute(target).map_err(|_| (2, "invalidTarget"))?;
    if dest.try_exists().map_err(|_| (3, "inaccessibleTarget"))? {
        return Err((4, "targetExists"));
    }
    let revision = job.restore(base, &dest).map_err(|_| (4, "restoreFailed"))?;
    Ok(json!({"version":1,"status":"completed","verdict":"incomplete","base":base,"revision":revision,"job":dest,"executed":false}))
}

/// Reopen the saved base without rerunning an entry or restoring previous authority.
pub(super) fn resume(path: &str, base: &str) -> Response {
    let _settings = kxcore::settings::SettingsHere::enter();
    let job = HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"))?;
    let view = job.context(base, kxsdk::api::tools::context::Query::Overview { offset: 0 }, None).map_err(|_| (4, "draftChanged"))?;
    let mut report = overview(&job);
    report["context"] = json!(view);
    report["executed"] = false.into();
    Ok(report)
}

pub(super) fn render(path: &str, base: &str, page: &str) -> Response {
    use sha2::{Digest, Sha256};
    let page: i64 = page.parse().map_err(|_| (2, "invalidPage"))?;
    let _settings = kxcore::settings::SettingsHere::enter();
    let mut job = HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"))?;
    let svg = job.render_sheet(base, page).map_err(|e| match e {
        kxsdk::api::tools::engineering::JobError::StaleRevision {} => (4, "draftChanged"),
        _ => (2, "invalidPage"),
    })?;
    if svg.len() > 8 * 1024 * 1024 {
        return Err((6, "assetLimit"));
    }
    let digest = format!("{:x}", Sha256::digest(svg.as_bytes()));
    Ok(json!({"version":1,"status":"completed","operation":"render","revision":base,"page":page,
        "verdict":"incomplete","omitted":["otherPages","engineeringRelease"],
        "asset":{"mime":"image/svg+xml","sha256":digest,"bytes":svg.len(),"svg":svg}}))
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
    let operations = trial.operations().to_vec();
    let calls = trial.calls;
    let pump = trial.apply().map_err(|_| (4, "draftChanged"))?;
    drop(job);
    let reopened = HeatingJob::open(root, true).map_err(|_| (5, "reopenFailed"))?;
    if reopened.revision() != pump.group.revision || !reopened.project().planning().items().contains_key(&pump.pump) {
        return Err((5, "missingEvidence"));
    }
    Ok(json!({"version":1,"status":"completed","verdict":"incomplete","operation":"example.heating","base":base,
        "revision":pump.group.revision,"pump":pump,"affected":affected,"calls":calls,"operations":operations,"reopened":true}))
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
    let interfaces = kxcore::ai::evidence::training::interfaces(&reopened).map_err(|_| (5, "missingInterfaces"))?;
    if interfaces["conflicts"] != 0 {
        return Err((5, "interfaceConflict"));
    }
    if !preset.starts_with("h01-") {
        let review = kxcore::ai::evidence::training::review(&mut reopened, preset).map_err(|_| (5, "verificationFailed"))?;
        return Ok(json!({"version":1,"operation":"example.drawing","interfaces":interfaces,"preset":preset,"status":"completed","verdict":"incomplete","reopened":true,"drawing":review}));
    }
    let report = kxcore::ai::evidence::heating::review(&mut reopened, preset).map_err(|_| (5, "missingEvidence"))?;
    if !report.verified {
        return Err((5, "verificationFailed"));
    }
    Ok(json!({"version":1,"operation":"example.drawing","interfaces":interfaces,"preset":preset,"status":"completed","verdict":"incomplete","reopened":true,"feedback":report}))
}

pub(super) fn check(root: &str, entry: &str) -> Response {
    let body = entry_source(root, entry)?;
    check_source(&body, false, Arc::default())
}

pub(super) fn check_source(body: &str, modules: bool, stop: Arc<std::sync::atomic::AtomicBool>) -> Response {
    use kxcore::ai::worker::host;
    let sdk = kxcore::ai::catalogue::declarations().map_err(|_| (1, "schemaError"))?;
    let request = host::Request { modules, body, sdk: &sdk, tools: &[], limits: &Default::default(), bridge: "", check_only: true };
    match host::execute(request, stop, |_, _| Err("denied".into())) {
        Ok(result) => Ok(json!({"version":1,"status":"completed","executed":false,"checked":true,"repairs":result.value})),
        Err(e) if e.message == "workerIsolationUnavailable" => Err((3, "workerIsolationUnavailable")),
        Err(e) if e.message.starts_with("worker") => Err((3, "workerProtocol")),
        Err(e) => Ok(json!({"status":"invalid","code":"typeError","message":e.message,"executed":false})),
    }
}

fn entry_source(root: &str, entry: &str) -> Result<String, (u8, &'static str)> {
    use std::path::Component;
    let relative = Path::new(entry);
    let invalid = (2, "invalidEntry");
    if root.is_empty() || entry.contains(':') || relative.extension().is_none_or(|ext| ext != "ts") || relative.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(invalid);
    }
    let root = Path::new(root).canonicalize().map_err(|_| invalid)?;
    let path = root.join(relative);
    let mut body = String::new();
    kxcore::ai::worker::host::open_input(&path).map_err(|_| invalid)?.take(65537).read_to_string(&mut body).map_err(|_| invalid)?;
    if body.len() > 65536 {
        return Err((6, "inputLimit"));
    }
    Ok(body)
}

#[cfg(windows)]
fn writer(root: &Path) -> Result<std::fs::File, (u8, &'static str)> {
    use std::os::windows::fs::OpenOptionsExt;
    let path = root.join("job.json");
    let denied = (3, "invalidBinding");
    if path.canonicalize().map_err(|_| denied)? != path {
        return Err(denied);
    }
    // Allow readers while excluding competing writers for the entire reopen/apply cycle.
    std::fs::OpenOptions::new().read(true).write(true).share_mode(1).open(path).map_err(|_| (4, "jobBusy"))
}

pub(super) fn isolated() -> bool {
    use kxcore::ai::worker::host;
    host::installed() && host::verify().is_ok_and(|probe| ["childDenied", "readDenied", "writeDenied", "loopbackDenied"].iter().all(|key| probe[*key] == true))
}
pub(super) fn run(root: &str, entry: &str, apply: bool) -> Response {
    let denied = (3, "workerIsolationUnavailable");
    if !isolated() {
        return Err(denied);
    }
    let body = entry_source(root, entry)?;
    let allowed = || entry_source(root, entry).is_ok_and(|current| current == body);
    execute(Path::new(root), &body, None, apply, &allowed)
}

pub(super) fn execute(root: &Path, body: &str, review: Option<&super::manifest::Review<'_>>, apply: bool, allowed: &dyn Fn() -> bool) -> Response {
    let dir = root.canonicalize().map_err(|_| (2, "invalidJob"))?;
    #[cfg(windows)]
    let _writer = if apply { Some(writer(&dir)?) } else { None };
    let _settings = kxcore::settings::SettingsHere::enter();
    let job = HeatingJob::open(&dir, false).map_err(|_| (2, "invalidJob"))?;
    execute_job(&dir, job, body, review, apply, allowed)
}
pub(super) fn execute_job(dir: &Path, mut job: HeatingJob, body: &str, review: Option<&super::manifest::Review<'_>>, apply: bool, allowed: &dyn Fn() -> bool) -> Response {
    use kxcore::ai::worker::Failure;
    let base = job.revision();
    let stop = review.and_then(|r| r.control).map(|c| c.stop.clone()).unwrap_or_default();
    let permitted = || kxcore::users::may(kxcore::users::Role::Draw) && allowed();
    let trial = match kxcore::ai::worker::heating::stage_source(&mut job, &base, body, review.is_some(), stop, &permitted) {
        Ok(trial) => trial,
        Err(Failure::Worker(reason)) if reason.starts_with("TS") => return Err((2, "typeError")),
        Err(Failure::Worker(reason)) if reason.starts_with("worker") => return Err((3, "workerFailed")),
        Err(Failure::Denied) => return Err((3, "operationDenied")),
        Err(_) => return Err((5, "previewFailed")),
    };
    let affected = trial.affected().to_vec();
    let repairs = trial.repairs.clone();
    let calls = trial.calls;
    let mut preview = json!({"status":"completed","verdict":"incomplete","repairs":repairs,"mode":"preview","base":base,"pump":trial.pump(),"affected":affected,"calls":calls});
    if trial.drawing_requested() {
        let review = review.ok_or((3, "operationDenied"))?;
        let trial_pump = trial.pump().pump.clone();
        let drawing = trial.draw_private().map_err(|_| (5, "drawingFailed"))?;
        let ready = drawing["ready"] == true;
        preview["drawing"] = drawing;
        if !ready {
            if apply {
                return Err((5, "drawingIncomplete"));
            }
            return Ok(preview);
        }
        let revision = job.revision();
        drop(job);
        let cold = HeatingJob::open(dir, true).map_err(|_| (5, "reopenFailed"))?;
        if cold.revision() != revision {
            return Err((5, "missingEvidence"));
        }
        let trace = cold.context(&revision, kxsdk::api::tools::context::Query::Trace { key: trial_pump }, None).map_err(|_| (5, "missingEvidence"))?;
        if !trace.items.iter().flat_map(|item| &item.points).any(|p| p.key == "H01.PU001.R01" && p.channels.iter().any(|ch| ch.ends_with("/E0"))) {
            return Err((5, "missingFeedback"));
        }
        preview["drawing"]["revision"] = revision.clone().into();
        if apply && review.control.is_none() && review.expected.is_none() {
            return Err((4, "previewRequired"));
        }
        preview["previewId"] = review.compare(&preview)?.into();
        if apply {
            preview["mode"] = "draft".into();
            preview["revision"] = revision.into();
            preview["reopened"] = true.into();
        }
        return Ok(preview);
    }
    let preview_id = review.map(|guard| guard.compare(&preview)).transpose()?;
    if !apply {
        preview["previewId"] = json!(preview_id);
        return Ok(preview);
    }
    let pump = trial.apply().map_err(|_| (4, "draftChanged"))?;
    drop(job);
    let cold = HeatingJob::open(dir, true).map_err(|_| (5, "reopenFailed"))?;
    if cold.revision() != pump.group.revision || !cold.project().planning().items().contains_key(&pump.pump) {
        return Err((5, "missingEvidence"));
    }
    Ok(
        json!({"status":"completed","verdict":"incomplete","previewId":preview_id,"repairs":repairs,"mode":"draft","base":base,"revision":cold.revision(),"pump":pump,"affected":affected,"calls":calls,"reopened":true}),
    )
}
