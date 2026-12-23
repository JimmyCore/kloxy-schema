//! The launcher owns the output directory. Manifests declare inputs and no authority.
use super::{sample, Response};
use kxcore::jobs::HeatingJob;
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

type Error = (u8, &'static str);
const INVALID: Error = (2, "invalidManifest");
const LIMIT: Error = (6, "inputLimit");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    profile: String,
    entry: String,
    files: Vec<String>,
    inputs: Option<String>,
    #[serde(default)]
    repair: bool,
}

#[derive(PartialEq)]
struct Snapshot {
    manifest: String,
    body: String,
    inputs: Option<String>,
}

fn read(path: &Path) -> Result<String, Error> {
    let mut text = String::new();
    let file = File::open(path).map_err(|_| INVALID)?;
    if !file.metadata().map_err(|_| INVALID)?.is_file() {
        return Err(INVALID);
    }
    file.take(65537).read_to_string(&mut text).map_err(|_| INVALID)?;
    if text.len() > 65536 {
        return Err(LIMIT);
    }
    Ok(text)
}

fn relative(root: &Path, name: &str, suffix: &str) -> Result<String, Error> {
    if !name.ends_with(suffix) || name.len() > 240 || name.split('/').any(|p| p.is_empty() || p.starts_with('.') || p.ends_with([' ', '.']) || p.contains([':', '\\'])) {
        return Err(INVALID);
    }
    let path = root.join(name);
    if path.canonicalize().map_err(|_| INVALID)? != path {
        return Err(INVALID);
    }
    read(&path)
}

fn snapshot(path: &Path) -> Result<Snapshot, Error> {
    let root = path.parent().ok_or(INVALID)?;
    let manifest = read(path)?;
    let spec: Manifest = serde_json::from_str(&manifest).map_err(|_| INVALID)?;
    if spec.version != 1 || spec.profile != "Kloxy-CH" || spec.files.is_empty() || spec.files.len() > 32 {
        return Err(INVALID);
    }
    let mut files = BTreeMap::new();
    let mut remaining = 65536usize;
    for name in spec.files {
        if name.ends_with(".d.ts") || files.keys().any(|key: &String| key.eq_ignore_ascii_case(&name)) {
            return Err(INVALID);
        }
        let source = relative(root, &name, ".ts")?;
        remaining = remaining.checked_sub(source.len()).ok_or(LIMIT)?;
        files.insert(name, source);
    }
    if !files.contains_key(&spec.entry) {
        return Err(INVALID);
    }
    let inputs = spec.inputs.map(|name| relative(root, &name, ".json")).transpose()?;
    let body = json!({"files":files,"entry":spec.entry,"repair":spec.repair}).to_string();
    if body.len() > 65536 {
        return Err(LIMIT);
    }
    Ok(Snapshot { manifest, body, inputs })
}

pub(super) struct Review<'a> {
    frozen: &'a Snapshot,
    target: &'a Path,
    pub(super) expected: Option<&'a str>,
    pub control: Option<&'a super::control::Control>,
}

impl Review<'_> {
    pub(super) fn compare(&self, preview: &serde_json::Value) -> Result<String, Error> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        for part in [self.target.to_str().ok_or(INVALID)?, &self.frozen.manifest, &self.frozen.body, self.frozen.inputs.as_deref().unwrap_or(""), &preview.to_string()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part.as_bytes());
        }
        let id = format!("{:x}", hash.finalize());
        if self.expected.is_some_and(|expected| expected != id) {
            return Err((4, "stalePreview"));
        }
        if let Some(control) = self.control {
            control.confirm(preview, &id)?;
        }
        Ok(id)
    }
}

pub(super) fn dispatch(file: &str, job: Option<&str>, mode: Option<bool>, expected: Option<&str>, control: Option<&super::control::Control>) -> Response {
    let path = Path::new(file).canonicalize().map_err(|_| INVALID)?;
    if path.extension().is_none_or(|ext| ext != "json") {
        return Err(INVALID);
    }
    let frozen = snapshot(&path)?;
    let data = frozen.inputs.as_ref().map(|s| sample::inputs(s.as_bytes())).transpose()?;
    if !sample::isolated() {
        return Err((3, "workerIsolationUnavailable"));
    }
    let checked = sample::check_source(&frozen.body, true, control.map(|c| c.stop.clone()).unwrap_or_default())?;
    if mode.is_none() || checked["checked"] != true {
        return Ok(checked);
    }
    let apply = mode == Some(true);
    let unchanged = || snapshot(&path).is_ok_and(|now| now == frozen);
    let destination = match job {
        Some(root) => Path::new(root).canonicalize().map_err(|_| (2, "invalidJob"))?,
        None => path.with_extension("draft"),
    };
    let review = Review { frozen: &frozen, target: &destination, expected, control };
    let execute = |root: &Path| sample::execute(root, &frozen.body, Some(&review), apply, &unchanged);
    match (data, job) {
        (None, Some(_)) => execute(&destination),
        (Some((binding, profile, brief)), None) => {
            let target = path.with_extension("draft");
            if apply && target.try_exists().map_err(|_| INVALID)? {
                return Err((4, "targetExists"));
            }
            let _settings = kxcore::settings::SettingsHere::enter();
            let failure = std::cell::Cell::new((4, "publicationFailed"));
            let mut result = HeatingJob::build_guarded(
                &target,
                binding,
                profile,
                brief,
                apply,
                |stage, job| {
                    sample::execute_job(stage, job, &frozen.body, Some(&review), apply, &unchanged).map_err(|err| {
                        failure.set(err);
                        "Run failed".to_string()
                    })
                },
                || {
                    if !kxcore::users::may(kxcore::users::Role::Draw) {
                        failure.set((3, "operationDenied"));
                        return Err("Permission revoked".into());
                    }
                    if control.is_some_and(|c| c.stop.load(std::sync::atomic::Ordering::Acquire)) {
                        failure.set(super::control::CANCELLED);
                        return Err("Cancelled".into());
                    }
                    if !unchanged() {
                        failure.set((4, "staleInput"));
                        return Err("Input changed".into());
                    }
                    Ok(())
                },
            )
            .map_err(|_| failure.get())?;
            if apply {
                result["job"] = json!(target);
            }
            Ok(result)
        }
        _ => Err((2, "ambiguousJob")),
    }
}
