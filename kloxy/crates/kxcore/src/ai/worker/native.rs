//! Native project entry point. Only the selecting host has the paths.
use crate::jobs::{NativeAccess, NativeJob};
use kxscript::host;
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub const TYPES: &str = concat!(include_str!("context.d.ts"), include_str!("native.d.ts"));
const COMMAND: &str = "kx.project.operation";
const BRIDGE: &str = r#"
const api = (host) => {
  const invoke = host["kx.project.operation"];
  return {
    context: {query: request => invoke({op:"query", request})},
    plant: {propose: actions => invoke({op:"plan", actions}), assess: (family,intent=[])=>invoke({op:"assess",family,intent}),
      advice: request=>invoke({op:"advice",request}),
      pumpCandidates: request=>invoke({op:"pumpCandidates",request}),
      compare: request=>invoke({op:"compare",request}),
      draw: (drawing,family,title,labels=[],intent=[])=>invoke({op:"draw",drawing,family,title,labels,intent})},
    project: {
      history: () => invoke({op:"history"}),
      attach: name => invoke({op:"attach",name}),
      info: () => invoke({op:"info"}),
      rename: (drawing,name) => invoke({op:"rename",drawing,name}),
      detach: drawing => invoke({op:"detach",drawing}),
      undo: () => invoke({op:"undo"}),
      redo: () => invoke({op:"redo"})
    }
  };
};
"#;

struct Permissions<'a> {
    check: Box<dyn Fn(NativeAccess) -> bool + 'a>,
    used: std::collections::BTreeSet<NativeAccess>,
    stop: Arc<AtomicBool>,
}
impl Permissions<'_> {
    fn valid(&self) -> bool {
        !self.stop.load(Ordering::Acquire) && self.used.iter().copied().all(&self.check)
    }
    fn require(&mut self, access: NativeAccess) -> bool {
        self.used.insert(access);
        self.valid()
    }
}

pub struct Preview<'a> {
    job: NativeJob,
    permissions: Permissions<'a>,
    archive: bool,
    pub value: Value,
    calls: Vec<NativeAccess>,
}
impl Preview<'_> {
    pub fn calls(&self) -> &[NativeAccess] {
        &self.calls
    }
    pub fn review_archive(&mut self) -> Result<Vec<String>, String> {
        if !self.permissions.require(NativeAccess::History) || !self.permissions.require(NativeAccess::Archive) {
            return Err("Archiv nicht erlaubt.".into());
        }
        let ids = self.job.pin_history()?;
        if !self.permissions.valid() {
            return Err("Archiv nicht mehr erlaubt.".into());
        }
        self.archive = true;
        Ok(ids)
    }
    pub fn staged_text(&self) -> String {
        self.job.staged_text()
    }
    pub fn info(&self) -> Value {
        self.job.info()
    }
    /// Keep cancellation and the host permission check alive until publication.
    pub fn publish(mut self, target: &std::path::Path, history: bool) -> Result<std::path::PathBuf, String> {
        if self.archive != history {
            return Err("Ausgabeart weicht von Vorschau ab.".into());
        }
        if !self.permissions.require(NativeAccess::Publish) {
            return Err("Auftrag abgebrochen.".into());
        }
        self.job.validate()?;
        let permissions = self.permissions;
        self.job.publish(target, history, || permissions.valid())
    }
}

/// An exception caught by JavaScript cannot make a failed transaction valid.
pub fn stage<'a>(job: NativeJob, body: &str, stop: Arc<AtomicBool>, allowed: &'a dyn Fn() -> bool) -> Result<Preview<'a>, String> {
    stage_scoped(job, body, stop, move |_| allowed())
}

pub fn stage_scoped<'a>(job: NativeJob, body: &str, stop: Arc<AtomicBool>, check: impl Fn(NativeAccess) -> bool + 'a) -> Result<Preview<'a>, String> {
    transaction(job, stop.clone(), check, |call, limits| {
        let request = host::Request { modules: false, body, sdk: TYPES, bridge: BRIDGE, tools: &[COMMAND], limits, check_only: false };
        host::execute(request, stop, call).map(|out| out.value).map_err(|e| e.message)
    })
}

/// Execute an ordered host batch with the same dispatch and publication checks as scripts.
pub fn stage_batch<'a>(job: NativeJob, operations: Vec<Value>, stop: Arc<AtomicBool>, check: impl Fn(NativeAccess) -> bool + 'a) -> Result<Preview<'a>, String> {
    transaction(job, stop, check, |call, limits| {
        if operations.is_empty() || operations.len() > limits.calls {
            return Err("Ungültige Anzahl Projektoperationen.".into());
        }
        let mut last = Value::Null;
        for op in operations {
            last = call(COMMAND, op)?;
        }
        Ok(last)
    })
}

type Dispatch<'a> = dyn FnMut(&str, Value) -> Result<Value, String> + 'a;

fn transaction<'a>(
    mut job: NativeJob,
    stop: Arc<AtomicBool>,
    check: impl Fn(NativeAccess) -> bool + 'a,
    run: impl FnOnce(&mut Dispatch<'_>, &kxscript::Limits) -> Result<Value, String>,
) -> Result<Preview<'a>, String> {
    let mut permissions = Permissions { check: Box::new(check), used: Default::default(), stop };
    if !permissions.require(NativeAccess::Inspect) {
        return Err("Auftrag nicht erlaubt.".into());
    }
    job.validate()?;
    let mut failed = false;
    let limits = kxscript::Limits::default();
    let start = std::time::Instant::now();
    let mut calls = Vec::new();
    let value = run(
        &mut |name, input| {
            if failed || name != COMMAND || !permissions.valid() || start.elapsed() >= limits.time {
                failed = true;
                return Err("Auftrag nicht erlaubt.".into());
            }
            let result = job.operation(input, |access| {
                calls.push(access);
                permissions.require(access)
            });
            failed = result.is_err() || !permissions.valid();
            if failed {
                Err("Projektoperation abgelehnt.".into())
            } else {
                result
            }
        },
        &limits,
    )?;
    if failed || !permissions.valid() || start.elapsed() >= limits.time {
        return Err("Auftrag abgebrochen.".into());
    }
    job.validate()?;
    job.review_drawing(|| permissions.valid())?;
    if !permissions.valid() {
        return Err("Auftrag abgebrochen.".into());
    }
    Ok(Preview { calls, archive: false, job, value, permissions })
}
