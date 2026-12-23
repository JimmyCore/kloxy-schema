//! Stage the reviewed heating inputs with the project's own planning writer.
use super::*;
use crate::jobs::{HeatingJob, Preview};

struct Heating<'a> {
    job: &'a HeatingJob,
    revision: &'a str,
    allowed: &'a dyn Fn() -> bool,
    group: Option<PlantRef>,
    preview: Option<Preview>,
}

impl PrivateDraft for Heating<'_> {
    fn authorize(&self, _: &str, _: &str, group: Option<&PlantRef>) -> Result<EditScope<'_>, Failure> {
        if !(self.allowed)() {
            return Err(Failure::Denied);
        }
        if self.job.revision() != self.revision {
            return Err(JobError::StaleRevision {}.into());
        }
        if let Some(target) = group {
            let own = self.group.as_ref().ok_or(Failure::Denied)?;
            if own.plant != target.plant {
                return Err(Failure::Denied);
            }
        }
        Ok(EditScope { project: &self.job.project().head().number, revision: self.revision, protected: false })
    }

    fn context(&self, request: context::Query) -> Result<context::Context, Failure> {
        Ok(self.job.context(self.revision, request, self.preview.as_ref())?)
    }

    fn source(&self, input: &str, version: &str) -> Result<Source, Failure> {
        // The job checks its manifest against both fields and supplies the actual evidence.
        Ok(Source { input: input.into(), version: version.into(), confirmed: false })
    }

    fn ensure_plant(&mut self, request: EnsurePlant) -> Result<PlantRef, Failure> {
        if self.group.is_some() {
            return Err(Failure::Denied);
        }
        let group = self.job.ensure_plant(&request)?;
        self.group = Some(group.clone());
        Ok(group)
    }

    fn ensure_pump(&mut self, request: EnsurePump) -> Result<PumpRef, Failure> {
        if self.preview.is_some() {
            return Err(Failure::Denied);
        }
        let staged = self.job.preview_pump(&request)?;
        let pump = PumpRef { group: staged.pump().group.clone(), pump: staged.pump().pump.clone() };
        self.preview = Some(staged);
        Ok(pump)
    }
}

/// A host may discard this token by dropping it. It cannot be serialised back to a script.
pub struct HeatingPreview<'a> {
    job: &'a mut HeatingJob,
    staged: Preview,
    allowed: &'a dyn Fn() -> bool,
    stop: Arc<AtomicBool>,
    pub calls: usize,
    pub repairs: Value,
}

impl HeatingPreview<'_> {
    pub fn pump(&self) -> &PumpRef {
        self.staged.pump()
    }
    pub fn affected(&self) -> &[String] {
        &self.staged.affected
    }

    pub fn apply(self) -> Result<PumpRef, Failure> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        if !(self.allowed)() {
            return Err(Failure::Denied);
        }
        self.job.apply_guarded(self.staged, || (self.allowed)() && !self.stop.load(Ordering::Acquire)).map_err(Failure::Worker)
    }
}

pub const EXAMPLE: &str = include_str!("heating.ts");

/// The authoring interface keeps project references out of the script's argument lists.
const BRIDGE: &str = r#"
const api = (host) => ({
    context: {query: (request) => host["kx.context.query"](request)},
    inputs: {require: (input, {version}) => ({input, version, confirmed:false})},
    plant: {ensure: (request) => {
        const group = host["kx.plant.ensure"](request);
        const pump = (args) => ({ref:host["kx.plant.pump"]({...args, group})});
        const assembly = (args) => {
            const equipment = pump(args);
            const plan = host["kx.context.query"]({op:"assembly", key:group.plant});
            return {ref:equipment.ref, plan};
        };
        return {ref:group, pump, assembly};
    }}
});
"#;

/// Only the selecting host can retain and apply the returned draft.
pub fn stage<'a>(job: &'a mut HeatingJob, base: &str, code: &str, stop: Arc<AtomicBool>, allowed: &'a dyn Fn() -> bool) -> Result<HeatingPreview<'a>, Failure> {
    stage_source(job, base, code, false, stop, allowed)
}

pub fn stage_source<'a>(job: &'a mut HeatingJob, base: &str, code: &str, modules: bool, stop: Arc<AtomicBool>, allowed: &'a dyn Fn() -> bool) -> Result<HeatingPreview<'a>, Failure> {
    if modules && !host::installed() {
        return Err(Failure::Denied);
    }
    if !allowed() {
        return Err(Failure::Denied);
    }
    if job.revision() != base {
        return Err(JobError::StaleRevision {}.into());
    }
    let draft = Heating { job, revision: base, allowed, group: None, preview: None };
    let (draft, outcome) = if host::installed() {
        let limits = kxscript::Limits::default();
        let mut tx = Transaction::new(draft, 1, stop.clone(), &limits)?;
        let sdk = crate::ai::catalogue::declarations().map_err(Failure::Worker)?;
        let request = host::Request { modules, body: code, sdk: &sdk, bridge: BRIDGE, tools: &[EnsurePlant::ID, EnsurePump::ID, context::QUERY], limits: &limits, check_only: false };
        let result = host::execute(request, stop.clone(), |name, args| tx.dispatch(name, args));
        (tx.finish()?, result.map_err(|e| Failure::Worker(e.message))?)
    } else {
        let entry = format!("{BRIDGE}\nreturn ((kx)=>{{\n{code}\n}})(api(globalThis.kx));");
        preview(draft, 1, &entry, stop.clone())?
    };
    let staged = draft.preview.ok_or(Failure::Denied)?;
    Ok(HeatingPreview { job, staged, allowed, stop, repairs: if modules { outcome.value } else { serde_json::json!([]) }, calls: outcome.calls })
}
