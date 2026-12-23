//! Native project entry point. Only the selecting host has the paths.
use crate::jobs::{NativeJob, ProjectDraft};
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
    plant: {propose: actions => invoke({op:"plan", actions}), draw: (drawing,family,title)=>invoke({op:"draw",drawing,family,title})},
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

pub struct Preview<'a> {
    job: NativeJob,
    allowed: &'a dyn Fn() -> bool,
    stop: Arc<AtomicBool>,
    pub value: Value,
}
impl Preview<'_> {
    pub fn staged_text(&self) -> String {
        self.job.staged_text()
    }
    pub fn info(&self) -> Value {
        self.job.info()
    }
    /// Keep cancellation and the host permission check alive until publication.
    pub fn publish(self, target: &std::path::Path, history: bool) -> Result<std::path::PathBuf, String> {
        let allowed = self.allowed;
        let stop = self.stop.clone();
        self.accept()?.publish_guarded(target, history, || allowed() && !stop.load(Ordering::Acquire))
    }
    pub fn accept(self) -> Result<ProjectDraft, String> {
        if !(self.allowed)() || self.stop.load(Ordering::Acquire) {
            return Err("Auftrag abgebrochen.".into());
        }
        self.job.validate()?;
        Ok(self.job.finish())
    }
}

/// An exception caught by JavaScript cannot make a failed transaction valid.
pub fn stage<'a>(mut job: NativeJob, body: &str, stop: Arc<AtomicBool>, allowed: &'a dyn Fn() -> bool) -> Result<Preview<'a>, String> {
    if !allowed() || stop.load(Ordering::Acquire) {
        return Err("Auftrag nicht erlaubt.".into());
    }
    job.validate()?;
    let mut failed = false;
    let limits = kxscript::Limits::default();
    let request = host::Request { modules: false, body, sdk: TYPES, bridge: BRIDGE, tools: &[COMMAND], limits: &limits, check_only: false };
    let result = host::execute(request, stop.clone(), |name, input| {
        if failed || name != COMMAND || !allowed() || stop.load(Ordering::Acquire) {
            failed = true;
            return Err("Auftrag nicht erlaubt.".into());
        }
        let result = job.operation(input);
        failed = result.is_err() || !allowed() || stop.load(Ordering::Acquire);
        if failed {
            Err("Projektoperation abgelehnt.".into())
        } else {
            result
        }
    })
    .map_err(|e| e.message)?;
    if failed || !allowed() || stop.load(Ordering::Acquire) {
        return Err("Auftrag abgebrochen.".into());
    }
    job.validate()?;
    Ok(Preview { job, value: result.value, allowed, stop })
}
