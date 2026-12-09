//! Skripte der KI: `run_script` führt ein TypeScript-Skript aus (`kxscript`). Jedes Werkzeug, das der
//! Agent hat und das im Vorschlag bleibt (`Reach::Sheet`), ist darin `kx.<name>(args)` und geht denselben Weg wie ein
//! einzelner Aufruf (`run_ruled`: Modus, Bereich, Regeln). Das ganze Skript ist ein Schritt des Vorschlags: bricht es
//! ab, ist nichts geändert, und die Meldung nennt die Zeile.
//!
//! Wozu: Was über viele Blätter, Geräte oder Verbindungen gleich geht, kostet über das Modell eine Runde je Aufruf;
//! im Skript ist es eine Schleife.

use super::register;
use crate::workspace::Workspace;
use kxsdk::tools::registry::{Reach, ToolResult};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// Wie viele Zeilen der einzelnen Aufrufe das Ergebnis nennt.
const STEP_LINES: usize = 60;

/// Eingabe von `run_script`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunScript {
    /// TypeScript. Jedes deiner Werkzeuge ist kx.<name>(args) mit denselben Argumenten und liefert sein Ergebnis als
    /// Objekt; ein Fehler wirft eine Ausnahme. Das Ergebnis des Skripts gibst du mit return zurück, Zwischenstände mit
    /// console.log.
    pub code: String,
}

/// Darf ein Skript das Werkzeug `name` nehmen? Nur was im Vorschlag bleibt; Skripte verschachteln sich nicht.
pub(crate) fn in_scripts(name: &str) -> bool {
    name != "run_script" && register::info(name).is_some_and(|i| i.reach == Reach::Sheet)
}

/// Die Typdatei der Skripte (`docs/reference/kloxy.d.ts`) für alle Werkzeuge, die ein Skript nehmen kann.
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
    /// Namen der Werkzeuge, die ein Skript dieses Auftrags aufrufen kann: die des Agenten, die im Vorschlag bleiben.
    fn script_tools(&self, si: usize) -> Vec<String> {
        let Some(a) = self.ai.agents.get(self.ai.sessions[si].agent) else { return vec![] };
        super::prompt::tool_specs(&a.perms, super::prompt::Role::Solo).into_iter().map(|t| t.name).filter(|n| in_scripts(n)).collect()
    }

    /// `run_script`: das Skript als ein Schritt; bricht es ab, nimmt es alles zurück.
    pub(crate) fn ai_run_script(&mut self, si: usize, a: RunScript) -> ToolResult {
        let names = self.script_tools(si);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let tx = self.doc.session.as_ref().map(|s| s.begin());
        let had_proposal = self.doc.proposal.current.is_some();
        // ein abgebrochenes Skript lässt den Auftrag auch auf seinem Blatt (open_page, add_page)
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
