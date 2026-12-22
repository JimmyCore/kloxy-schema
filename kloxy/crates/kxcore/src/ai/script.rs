//! AI scripts: `run_script` runs a TypeScript script (`kxscript`). Every tool the
//! agent has and that stays in the proposal (`Reach::Sheet`) is `kx.<name>(args)` in it and takes the same way as a
//! single call (`run_ruled`: mode, area, rules). The whole script is one step of the proposal: if it aborts,
//! nothing is changed, and the message names the line.
//!
//! Why: what is the same over many sheets, devices or connections costs one round per call through the model;
//! in the script it is a loop.

use super::register;
use crate::workspace::Workspace;
use kxsdk::api::tools::registry::{Reach, ToolResult};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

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
    /// Bei Auftrag für eine Automation deren Namen angeben. Der erfolgreiche Probelauf kommt als Entwurf in den Skripteditor. Nur der Nutzer kann speichern und aktivieren.
    #[serde(default)]
    pub automation: Option<String>,
}

/// May a script take the tool `name`? Only what stays in the proposal; scripts do not nest.
pub(crate) fn in_scripts(name: &str) -> bool {
    super::catalogue::script_result(name).is_some() && register::info(name).is_some_and(|i| i.reach == Reach::Sheet)
}

/// The type file of the scripts for all tools a script can take.
pub fn script_types() -> String {
    let specs = kxsdk::api::script_specs(&register::tools());
    let docs: Vec<kxscript::ToolDoc> = specs.iter().filter_map(|(name, doc, schema)| Some(kxscript::ToolDoc { name, doc, schema, result: super::catalogue::script_result(name)? })).collect();
    let mut declarations = kxscript::dts(&docs);
    declarations.push_str(include_str!("catalogue/legacy.d.ts"));
    declarations.replace('\r', "")
}

impl Workspace {
    /// Names of the tools a script can call: those that stay in the proposal. Whether this task may take one is decided per
    /// call, as for a direct call (`may_call`).
    fn script_tools(&self, si: usize) -> Vec<&'static str> {
        register::infos().iter().map(|i| i.name).filter(|n| in_scripts(n) && self.declared(si, n, false)).collect()
    }

    /// `run_script`: the script as one step; if it aborts, it takes everything back.
    pub(crate) fn ai_run_script(&mut self, si: usize, a: RunScript) -> ToolResult {
        if a.automation.is_some() && (self.mode_of(si) != kxagents::flow::Mode::Approve || self.ai.sessions[si].parent.is_some()) {
            return Err("Automationen im Vorschlagsmodus des Hauptauftrags entwerfen.".into());
        }
        let refs = self.script_tools(si);
        let tx = self.doc.tool_mark();
        let had_proposal = self.doc.proposal.current.is_some();
        // an aborted script also leaves the task on its sheet (open_page, add_page)
        let page = self.ai.sessions[si].ctx_page;
        let mut steps: Vec<String> = Vec::new();
        // A caught host rejection must not turn a partially applied batch into a proposal.
        let mut rejected = None;
        let r = kxscript::host::application(&a.code, &script_types(), &refs, &kxscript::Limits::default(), |name, args| {
            if rejected.is_some() {
                return Err("Auftrag abgebrochen.".into());
            }
            let (r, _) = self.run_ruled(si, name, &args);
            if let Err(reason) = &r {
                rejected = Some(format!("{name}: {reason}"));
            }
            r.map(|(v, line)| {
                steps.push(line);
                v
            })
        });
        let r = r.and_then(|outcome| match rejected {
            Some(message) => Err(kxscript::Failure { message, line: None, calls: outcome.calls, log: outcome.log }),
            None => Ok(outcome),
        });
        match r {
            Ok(o) => {
                if let Some(name) = a.automation {
                    self.automations.draft = Some((self.ai.sessions[si].agent, name, a.code, o.log.join("\n")));
                }
                let n = o.calls;
                let more = steps.len().saturating_sub(STEP_LINES);
                steps.truncate(STEP_LINES);
                if more > 0 {
                    steps.push(format!("… und {more} weitere"));
                }
                Ok((json!({ "result": o.value, "log": o.log, "calls": n, "steps": steps }), format!("Skript mit {n} Aufrufen")))
            }
            Err(f) => {
                if let Some(tx) = tx {
                    self.doc.tool_rollback(tx);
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
