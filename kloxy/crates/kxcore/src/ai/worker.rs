//! A worker owns a disposable draft. Only the host can retain the successful result.
pub mod heating;
pub mod native;
pub use kxscript::host;
use kxsdk::api::tools::context;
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
    /// Record successful operations without retaining arguments or source content.
    fn record(&mut self, _operation: &str) {}
    fn request_drawing(&mut self, _input: Value) -> Result<Value, Failure> {
        Err(Failure::Denied)
    }
    fn context(&self, _request: context::Query) -> Result<context::Context, Failure> {
        Err(Failure::Denied)
    }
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
        heating::DRAW => {
            draft.authorize(id, "", None)?;
            draft.request_drawing(input)
        }
        context::QUERY => {
            draft.authorize(id, "", None)?;
            let request = serde_json::from_value(input).map_err(invalid)?;
            let result = draft.context(request)?;
            draft.authorize(id, "", None)?;
            serde_json::to_value(result).map_err(invalid)
        }
        EnsurePlant::ID => {
            let mut request = EnsurePlant::decode(1, input)?;
            if draft.authorize(id, &request.key, None)?.protected {
                return Err(JobError::ProtectedEdit {}.into());
            }
            resolve(draft, &mut request.source)?;
            let key = request.key.clone();
            let result = draft.ensure_plant(request)?;
            draft.authorize(id, &key, None)?.check(&result)?;
            serde_json::to_value(result).map_err(invalid)
        }
        EnsurePump::ID => {
            let mut request = EnsurePump::decode(1, input)?;
            draft.authorize(id, &request.key, Some(&request.group))?.check(&request.group)?;
            resolve(draft, &mut request.source)?;
            if let Power::Conflicting { sources } = &mut request.power {
                for source in sources {
                    resolve(draft, source)?;
                }
            }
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

/// Host-owned transaction shared by structured calls and script callbacks.
/// A failed operation consumes the draft, even when its caller catches the error.
struct Transaction<D> {
    draft: Result<D, Failure>,
    stop: Arc<AtomicBool>,
    remaining: usize,
    deadline: std::time::Instant,
}

impl<D: PrivateDraft> Transaction<D> {
    fn new(draft: D, version: u32, stop: Arc<AtomicBool>, limits: &kxscript::Limits) -> Result<Self, Failure> {
        if version != 1 {
            return Err(JobError::IncompatibleVersion {}.into());
        }
        Ok(Self { draft: Ok(draft), stop, remaining: limits.calls, deadline: std::time::Instant::now() + limits.time })
    }

    fn check(&self) -> Result<(), Failure> {
        if self.stop.load(Ordering::Acquire) {
            return Err(Failure::Cancelled);
        }
        if std::time::Instant::now() >= self.deadline {
            return Err(Failure::Worker("Zeitlimit erreicht.".into()));
        }
        Ok(())
    }

    fn dispatch(&mut self, id: &str, input: Value) -> Result<Value, String> {
        if self.draft.is_err() {
            return Err("Auftrag abgebrochen.".into());
        }
        self.check()
            .and_then(|()| {
                self.remaining = self.remaining.checked_sub(1).ok_or_else(|| Failure::Worker("Aufruflimit erreicht.".into()))?;
                let draft = self.draft.as_mut().map_err(|_| Failure::Denied)?;
                let value = call(draft, id, input)?;
                draft.record(id);
                self.check()?;
                Ok(value)
            })
            .map_err(|e| {
                self.draft = Err(e);
                "Operation verweigert.".into()
            })
    }

    fn finish(self) -> Result<D, Failure> {
        self.check()?;
        self.draft
    }
}

/// Run a host-selected batch on a disposable copy. No intermediate result can publish the draft.
pub fn preview_calls<D: PrivateDraft>(draft: D, version: u32, calls: Vec<(String, Value)>, stop: Arc<AtomicBool>) -> Result<(D, Vec<Value>), Failure> {
    let limits = kxscript::Limits::default();
    let mut tx = Transaction::new(draft, version, stop, &limits)?;
    if calls.is_empty() || calls.len() > limits.calls {
        return Err(JobError::InvalidInput {}.into());
    }
    let values = calls.into_iter().map(|(id, input)| tx.dispatch(&id, input)).collect::<Result<Vec<_>, _>>();
    Ok((tx.finish()?, values.map_err(Failure::Worker)?))
}

/// Job selection and the cancellation handle never cross the script boundary.
pub fn preview<D: PrivateDraft>(draft: D, version: u32, code: &str, stop: Arc<AtomicBool>) -> Result<(D, kxscript::Outcome), Failure> {
    let limits = kxscript::Limits::default();
    let mut tx = Transaction::new(draft, version, stop.clone(), &limits)?;
    let result = kxscript::run_until(code, &[EnsurePlant::ID, EnsurePump::ID, context::QUERY], &limits, stop, |name, input| tx.dispatch(name, input));
    Ok((tx.finish()?, result.map_err(|e| Failure::Worker(e.to_string()))?))
}

#[cfg(test)]
mod tests;
