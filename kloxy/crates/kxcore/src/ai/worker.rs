//! A worker owns a disposable draft. Only the host can retain the successful result.
pub mod heating;
use kxsdk::api::tools::engineering::{EditScope, EnsurePlant, EnsurePump, JobError, Operation, PlantRef, Power, PumpRef, Source};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Debug, PartialEq)]
pub enum Failure {
    Contract(JobError),
    Denied,
    Cancelled,
    Worker(String),
}

impl From<JobError> for Failure {
    fn from(error: JobError) -> Self {
        Self::Contract(error)
    }
}

/// Implementations operate on a private project copy and discard unpublished changes on drop.
/// Authorisation also checks the selected job, source revision and current rights.
pub trait PrivateDraft {
    fn authorize(&self, operation: &str, key: &str, group: Option<&PlantRef>) -> Result<EditScope<'_>, Failure>;
    fn source(&self, input: &str, version: &str) -> Result<Source, Failure>;
    fn ensure_plant(&mut self, request: EnsurePlant) -> Result<PlantRef, Failure>;
    fn ensure_pump(&mut self, request: EnsurePump) -> Result<PumpRef, Failure>;
}

fn resolve(draft: &impl PrivateDraft, source: &mut Source) -> Result<(), Failure> {
    let known = draft.source(&source.input, &source.version)?;
    if known.input != source.input || known.version != source.version {
        return Err(Failure::Denied);
    }
    *source = known;
    Ok(())
}

fn call(draft: &mut impl PrivateDraft, id: &str, input: Value) -> Result<Value, Failure> {
    let invalid = |_| Failure::Contract(JobError::InvalidInput {});
    match id {
        EnsurePlant::ID => {
            let mut request = EnsurePlant::decode(1, input)?;
            resolve(draft, &mut request.source)?;
            if draft.authorize(id, &request.key, None)?.protected {
                return Err(JobError::ProtectedEdit {}.into());
            }
            let key = request.key.clone();
            let result = draft.ensure_plant(request)?;
            draft.authorize(id, &key, None)?.check(&result)?;
            serde_json::to_value(result).map_err(invalid)
        }
        EnsurePump::ID => {
            let mut request = EnsurePump::decode(1, input)?;
            resolve(draft, &mut request.source)?;
            if let Power::Conflicting { sources } = &mut request.power {
                for source in sources {
                    resolve(draft, source)?;
                }
            }
            draft.authorize(id, &request.key, Some(&request.group))?.check(&request.group)?;
            let key = request.key.clone();
            let group = request.group.clone();
            let result = draft.ensure_pump(request)?;
            if result.group.plant != group.plant {
                return Err(Failure::Denied);
            }
            draft.authorize(id, &key, Some(&group))?.check(&result.group)?;
            serde_json::to_value(result).map_err(invalid)
        }
        _ => Err(Failure::Denied),
    }
}

/// Job selection and the cancellation handle never cross the script boundary.
pub fn preview<D: PrivateDraft>(mut draft: D, version: u32, code: &str, stop: Arc<AtomicBool>) -> Result<(D, kxscript::Outcome), Failure> {
    if version != 1 {
        return Err(JobError::IncompatibleVersion {}.into());
    }
    let mut failure = None;
    let result = kxscript::run_until(code, &[EnsurePlant::ID, EnsurePump::ID], &kxscript::Limits::default(), stop.clone(), |name, input| {
        if failure.is_some() {
            return Err("Auftrag abgebrochen.".into());
        }
        call(&mut draft, name, input).map_err(|e| {
            failure = Some(e);
            "Operation verweigert.".into()
        })
    });
    if stop.load(Ordering::Relaxed) {
        return Err(Failure::Cancelled);
    }
    if let Some(e) = failure {
        return Err(e);
    }
    let outcome = result.map_err(|e| Failure::Worker(e.to_string()))?;
    Ok((draft, outcome))
}

#[cfg(test)]
mod tests;
