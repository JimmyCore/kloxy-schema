//! These host operations bypass the sheet tool register and require separate rights.
use super::script_result;
use serde_json::{json, Value};

fn contract(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "start_task"=>("task","{ ok: true; task_id: number; agent: string; title: string; page: number; continued?: true; next: string }"),
        "list_tasks"=>("read","{ tasks: { task_id: number; agent: string; title: string; status: string; last: string; proposal_page?: number }[]; open_proposal: { task_id: number; agent: string; page: number } | null }"),
        "task_detail"=>("read","{ task_id: number; agent: string; title: string; status: string; report: string; notes: string[]; errors: string[]; card: KloxyRecord | null; proposal_page: number | null; gate_findings: string[] | null }"),
        "answer_task"=>("task","{ ok: true; next: string }"),
        "decide_proposal"=>("acceptOrDiscard","{ ok: true; message: string; page: number } | { ok: false; blocked: true; findings: string[]; count: number; next: string }"),
        "show_page"=>("view","{ ok: true; page: number }"),
        "typicals"=>("read",script_result("list_typicals")?),
        "project_pages"=>("read",script_result("list_pages")?),
        "plants"=>("read","{ plants: { plant: string; name: string; pages: number[] }[] }"),
        "copy_plant"|"copy_sheets"=>("immediate","{ ok: true; copied: { from: number; to: number }[]; message: string; plc_boxes_without_channel: number; next: string }"),
        "delete_sheets"=>("immediate","{ ok: true; deleted: string[]; message: string; undo: string } | { ok: false; needs_confirmation: true; pages: string[]; next: string }"),
        "page_devices"=>("read",script_result("get_page")?),
        "search_articles"=>("read","{ catalog: KloxyRecord[]; maker_data: string[]; hint: string }"),
        "set_article"=>("immediate","{ ok: true; message: string; from_catalog: boolean }"),
        "report_problem"=>("persist","{ ok: true; file: string; next: string }"),
        "run_agents"=>("delegate","{ done: true; reports: {agent: string; title: string; status: string; report: string; problems: string[]; area: KloxyJson}[]; gate_findings: string[]; next: string }"),
        _=>return None,
    })
}

pub(super) fn entries() -> impl Iterator<Item = (String, Value)> {
    let lead = super::super::prompt::delegation();
    super::super::dispatch::tool_specs().into_iter().chain([lead]).map(|spec| {
        let (effect, result) = contract(&spec.name).unzip();
        let delegate = spec.name == "run_agents";
        let caller = if delegate { "lead" } else { "dispatcher" };
        let limits = if delegate { json!({"minTasks":1,"maxTasks":4}) } else { super::limits(false) };
        (
            format!("dispatch.{}", spec.name),
            json!({"version":1,"input":spec.parameters,"result":result,"error":"message","scope":"project",
            "effect":effect,"mode":caller,"callers":[caller],"plannerOnly":false,"script":false,"external":false,
            "units":"schema","permission":if delegate{"delegate"}else{"dispatch"},"limits":limits}),
        )
    })
}
