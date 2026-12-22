//! Internal planner contracts. The catalogue cannot grant a dispatch permission.
use crate::commands::CommandSpec;
use serde_json::{json, Value};

fn effect(id: &str) -> &'static str {
    match id {
        "edit.undo" => "undo",
        "edit.redo" => "redo",
        "file.save" | "file.saveas" | "file.tokloxy" | "ver.save" | "tpl.save" | "insert.macro.save" => "persist",
        "out.svg" | "out.revpdf" | "tpl.export" | "io.excel" => "export",
        "sel.set" | "edit.selectall" | "plc.select" | "tool.select" => "selection",
        "edit.copy" => "clipboard",
        "edit.cut" => "editAndClipboard",
        "edit.paste" | "edit.paste.orig" => "paste",
        "edit.find" | "eval.list" | "xlink.goto" | "xlink.follow" => "inspect",
        "app.settings" | "cat.edit" | "sym.edit" | "proj.company" => "configuration",
        _ if id.starts_with("check.") => "check",
        _ if id.starts_with("view.") || id.starts_with("nav.") || id.starts_with("linemode.") => "view",
        _ if id.starts_with("tool.") => "drawingTool",
        _ => "edit",
    }
}

pub(super) fn command(c: &CommandSpec) -> Value {
    let agent = c.ai.is_some();
    let callers = if agent { vec!["planner", "agentViaRunCommand", "legacyViaRunCommand"] } else { vec!["planner"] };
    json!({"version":1,"input":"string | null","result":"CommandOut","error":"CommandOut.message",
        "plannerOnly":!agent,"external":false,"caller":c.caller,"callers":callers,"scope":c.scope,
        "onView":c.on_view,"native":c.kloxy,"numbering":c.ai.map(|a|a.numbering),"arguments":c.ai.map(|a|a.doc),
        "effect":effect(c.id),"units":"commandArguments","limits":super::limits(agent),
        "mode":if agent{"plannerOrProposal"}else{"planner"}})
}

pub(super) fn workflow() -> impl Iterator<Item = (&'static str, Value)> {
    [
        ("ai_draft_review", "{ session: number; brief: string; approval: string | null }", "string", "review", "task"),
        ("decide_reviewed_proposal", "{ revision: string; accept: boolean; force: boolean }", "string", "acceptOrDiscard", "proposal"),
        ("repair_reviewed_proposal", "{ revision: string; reference: string }", "string", "repair", "proposal"),
        ("release_revision", "{ reason: string | null; workshop: boolean }", "RevOut", "issue", "project"),
        ("export_workshop", "{ id: string; path: string }", "void", "export", "project"),
        ("studio_run", "{ agent: number; code: string; page: number; proposal: boolean }", super::results::host_result("run_script").expect("registered script result"), "script", "task"),
    ]
    .into_iter()
    .map(|(id, input, result, effect, scope)| {
        (
            id,
            json!({
                "version":1,"input":input,"result":result,"error":"message","plannerOnly":id!="studio_run","external":false,
                "callers":if id=="studio_run"{vec!["planner","automation"]}else{vec!["planner"]},"scope":scope,"mode":if id=="studio_run"{"plannerOrAutomation"}else{"planner"},"effect":effect,"units":"none","limits":super::limits(id=="studio_run")
            }),
        )
    })
}
