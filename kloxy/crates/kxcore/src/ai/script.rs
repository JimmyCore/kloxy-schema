//! AI scripts: `run_script` runs a TypeScript script (`kxscript`). Every tool the
//! agent has and that stays in the proposal (`Reach::Sheet`) is `kx.<name>(args)` in it and takes the same way as a
//! single call (`run_ruled`: mode, area, rules). The whole script is one step of the proposal: if it aborts,
//! nothing is changed, and the message names the line.
//!
//! Why: what is the same over many sheets, devices or connections costs one round per call through the model;
//! in the script it is a loop.

use super::register;
use crate::workspace::Workspace;
use kxsdk::tools::registry::{Reach, ToolResult};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// How many lines of the single calls the result names.
const STEP_LINES: usize = 60;

/// Input of `run_script`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunScript {
    /// TypeScript. Jedes deiner Werkzeuge ist kx.<name>(args) mit denselben Argumenten und liefert sein Ergebnis als
    /// Objekt; ein Fehler wirft eine Ausnahme. Das Ergebnis des Skripts gibst du mit return zurück, Zwischenstände mit
    /// console.log.
    pub code: String,
}

/// May a script take the tool `name`? Only what stays in the proposal; scripts do not nest.
pub(crate) fn in_scripts(name: &str) -> bool {
    name != "run_script" && register::info(name).is_some_and(|i| i.reach == Reach::Sheet)
}

/// The type file of the scripts for all tools a script can take.
pub fn script_types() -> String {
    let specs: Vec<(&'static str, String, Value)> = kxsdk::tools::tools()
        .iter()
        .map(|t| (t.name, t.doc.clone(), t.schema()))
        .chain(register::tools().iter().map(|t| (t.name, t.doc.clone(), t.schema())))
        .filter(|(n, _, _)| in_scripts(n))
        .collect();
    let docs: Vec<kxscript::ToolDoc> = specs.iter().map(|(name, doc, schema)| kxscript::ToolDoc { name, doc, schema }).collect();
    kxscript::dts(&docs)
}

impl Workspace {
    /// Names of the tools a script of this task can call: the agent's, those that stay in the proposal.
    fn script_tools(&self, si: usize) -> Vec<String> {
        let Some(a) = self.ai.agents.get(self.ai.sessions[si].agent) else { return vec![] };
        super::prompt::tool_specs(&a.perms, super::prompt::Role::Solo).into_iter().map(|t| t.name).filter(|n| in_scripts(n)).collect()
    }

    /// `run_script`: the script as one step; if it aborts, it takes everything back.
    pub(crate) fn ai_run_script(&mut self, si: usize, a: RunScript) -> ToolResult {
        let names = self.script_tools(si);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let tx = self.doc.session.as_ref().map(|s| s.begin());
        let had_proposal = self.doc.proposal.current.is_some();
        // an aborted script also leaves the task on its sheet (open_page, add_page)
        let page = self.ai.sessions[si].ctx_page;
        let mut steps: Vec<String> = Vec::new();
        let r = kxscript::run(&a.code, &refs, &kxscript::Limits::default(), |name, args| {
            let (r, _) = self.run_ruled(si, name, &args);
            r.map(|(v, line)| {
                steps.push(line);
                v
            })
        });
        match r {
            Ok(o) => {
                let n = o.calls;
                let more = steps.len().saturating_sub(STEP_LINES);
                steps.truncate(STEP_LINES);
                if more > 0 {
                    steps.push(format!("… und {more} weitere"));
                }
                Ok((json!({ "result": o.value, "log": o.log, "calls": n, "steps": steps }), format!("Skript mit {n} Aufrufen")))
            }
            Err(f) => {
                if let (Some(tx), Some(s)) = (tx, self.doc.session.as_mut()) {
                    tx.rollback(s);
                }
                if !had_proposal {
                    self.doc.proposal.current = None;
                }
                self.ai.sessions[si].ctx_page = page;
                self.doc.touch_all();
                let log = if f.log.is_empty() { String::new() } else { format!(" Ausgaben bis dahin: {}", f.log.join(" | ")) };
                Err(format!("Skript abgebrochen, nichts geändert. {f}.{log}"))
            }
        }
    }
}
