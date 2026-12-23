//! Stage the reviewed heating inputs with the project's own planning writer.
use super::*;
use crate::jobs::{HeatingJob, Preview};

type DrawingPlan = (String, Result<u32, Vec<&'static str>>);
pub(super) const DRAW: &str = "kx.plant.drawMixed";
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawingRequest {
    title: String,
    feedback: String,
    input: String,
}

struct Heating<'a> {
    operations: Vec<String>,
    drawing: Option<DrawingPlan>,
    job: &'a HeatingJob,
    revision: &'a str,
    allowed: &'a dyn Fn() -> bool,
    group: Option<PlantRef>,
    preview: Option<Preview>,
}

impl PrivateDraft for Heating<'_> {
    fn record(&mut self, operation: &str) {
        self.operations.push(operation.to_owned());
    }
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

    fn request_drawing(&mut self, input: Value) -> Result<Value, Failure> {
        let req: DrawingRequest = serde_json::from_value(input).map_err(|_| Failure::Denied)?;
        if !self.job.is_fresh()
            || self.drawing.is_some()
            || req.feedback != "independentContact"
            || req.input != "E0"
            || req.title.trim().is_empty()
            || req.title.chars().count() > 32
            || req.title.chars().any(char::is_control)
        {
            return Err(Failure::Denied);
        }
        let inputs = self.preview.as_ref().ok_or(Failure::Denied)?.mixed_inputs();
        let status = serde_json::json!({"ready":inputs.is_ok(),"missing":inputs.as_ref().err().cloned().unwrap_or_default()});
        self.drawing = Some((req.title, inputs));
        Ok(status)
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
    drawing: Option<DrawingPlan>,
    allowed: &'a dyn Fn() -> bool,
    stop: Arc<AtomicBool>,
    operations: Vec<String>,
    pub calls: usize,
    pub repairs: Value,
}

impl HeatingPreview<'_> {
    pub fn operations(&self) -> &[String] {
        &self.operations
    }
    pub fn pump(&self) -> &PumpRef {
        self.staged.pump()
    }
    pub fn affected(&self) -> &[String] {
        &self.staged.affected
    }

    pub fn drawing_requested(&self) -> bool {
        self.drawing.is_some()
    }
    pub fn draw_private(mut self) -> Result<Value, Failure> {
        let (title, inputs) = self.drawing.take().ok_or(Failure::Denied)?;
        let power = match inputs {
            Ok(n) => n,
            Err(missing) => return Ok(serde_json::json!({"ready":false,"missing":missing})),
        };
        self.check_apply()?;
        self.job.apply_guarded(self.staged, || (self.allowed)() && !self.stop.load(Ordering::Acquire)).map_err(Failure::Worker)?;
        let mut result = self.job.draw_mixed(&title, power).map_err(Failure::Worker)?;
        result["ready"] = true.into();
        Ok(result)
    }
    fn check_apply(&self) -> Result<(), Failure> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        if !(self.allowed)() {
            return Err(Failure::Denied);
        }
        Ok(())
    }
    pub fn apply(self) -> Result<PumpRef, Failure> {
        self.check_apply()?;
        if self.drawing_requested() {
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
    drawMixed: request => host["kx.plant.drawMixed"](request),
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
    stage_input(job, base, Input::Script { code, modules }, stop, allowed)
}

/// Batch entries use the same operation IDs, version and request types as worker callbacks.
pub fn stage_calls<'a>(job: &'a mut HeatingJob, base: &str, calls: Vec<(String, Value)>, stop: Arc<AtomicBool>, allowed: &'a dyn Fn() -> bool) -> Result<HeatingPreview<'a>, Failure> {
    stage_input(job, base, Input::Calls(calls), stop, allowed)
}

enum Input<'a> {
    Calls(Vec<(String, Value)>),
    Script { code: &'a str, modules: bool },
}

fn stage_input<'a>(job: &'a mut HeatingJob, base: &str, input: Input<'_>, stop: Arc<AtomicBool>, allowed: &'a dyn Fn() -> bool) -> Result<HeatingPreview<'a>, Failure> {
    if matches!(input, Input::Script { modules: true, .. }) && !host::installed() {
        return Err(Failure::Denied);
    }
    if !allowed() {
        return Err(Failure::Denied);
    }
    if job.revision() != base {
        return Err(JobError::StaleRevision {}.into());
    }
    let draft = Heating { operations: vec![], job, revision: base, allowed, group: None, preview: None, drawing: None };
    let (draft, repairs) = match input {
        Input::Calls(calls) => (preview_calls(draft, 1, calls, stop.clone())?.0, serde_json::json!([])),
        Input::Script { code, modules } => {
            let (draft, outcome) = run_script(draft, code, modules, stop.clone())?;
            (draft, if modules { outcome.value } else { serde_json::json!([]) })
        }
    };
    if !allowed() {
        return Err(Failure::Denied);
    }
    let Heating { preview, drawing, operations, .. } = draft;
    let staged = preview.ok_or(Failure::Denied)?;
    Ok(HeatingPreview { job, staged, drawing, allowed, stop, repairs, calls: operations.len(), operations })
}

fn run_script<'a>(draft: Heating<'a>, code: &str, modules: bool, stop: Arc<AtomicBool>) -> Result<(Heating<'a>, kxscript::Outcome), Failure> {
    Ok(if host::installed() {
        let limits = kxscript::Limits::default();
        let mut tx = Transaction::new(draft, 1, stop.clone(), &limits)?;
        let sdk = crate::ai::catalogue::declarations().map_err(Failure::Worker)?;
        let request = host::Request { modules, body: code, sdk: &sdk, bridge: BRIDGE, tools: &[EnsurePlant::ID, EnsurePump::ID, context::QUERY, DRAW], limits: &limits, check_only: false };
        let result = host::execute(request, stop.clone(), |name, args| tx.dispatch(name, args));
        (tx.finish()?, result.map_err(|e| Failure::Worker(e.message))?)
    } else {
        let entry = format!("{BRIDGE}\nreturn ((kx)=>{{\n{code}\n}})(api(globalThis.kx));");
        preview(draft, 1, &entry, stop.clone())?
    })
}
