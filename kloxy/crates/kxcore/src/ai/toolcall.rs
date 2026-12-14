//! One tool call of an agent: as a transaction, under the rules, recorded in the task's proposal.

use super::register::{self, tool_word};
use super::toolmark::ToolMark;
use crate::workspace::Workspace;
use kxagents::agents::Item;
use kxagents::flow::Mode;
use kxai::Part;
use kxsdk::tools::{self as tools, ToolCtx};

/// Grid for the coordinates of the tools
const GRID: f64 = 10.0;
/// At most this many `changes` lines per tool result (the rest as a count).
const CHANGE_LINES: usize = 25;

impl Workspace {
    /// One tool call: result for the model and a line for the chat.
    pub(crate) fn tool_step(&mut self, i: usize, id: String, name: &str, input: &serde_json::Value, results: &mut Vec<Part>, items: &mut Vec<Item>) {
        match self.run_logged(i, name, input) {
            Ok((v, line)) => {
                results.push(Part::ToolResult { id, content: v.to_string(), is_error: false });
                items.push(Item { warn: false, text: line });
            }
            Err(e) => {
                items.push(Item { warn: true, text: format!("{}: {e}", tool_word(name)) });
                results.push(Part::ToolResult { id, content: e, is_error: true });
            }
        }
    }

    /// Runs an agent tool without a model (tests, `--tool-script`). The same paths as in a run.
    pub fn ai_tool(&mut self, session_id: u64, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht.")?;
        let r = self.run_logged(i, name, input);
        self.ai.bump();
        r
    }

    /// A tool as a transaction: if it changed the schematic, the result lists under `changes` what it
    /// did, as operations with handles (new, deleted, moved, text changed). So the model also sees what
    /// happened on the side (wires that move along, tags that follow), and has the
    /// handles of new wires and junctions without reading the page again. The log of a task (`conversation`)
    /// is thus the list of its operations.
    pub(crate) fn run_logged(&mut self, si: usize, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        // the user's running step ends here: the AI's change does not belong in it
        let paused = if register::reads(name) { None } else { self.doc.pause_step() };
        let (r, mark) = self.run_ruled(si, name, input);
        // what the tool did belongs to this task's proposal (discarding takes back exactly that)
        if let Some(mark) = &mark {
            let sid = self.ai.sessions.get(si).map(|s| s.id);
            self.doc.tool_record(mark, sid);
        }
        self.doc.resume_step(paused);
        r
    }

    /// A tool with the rules: if it breaks one, it is taken back completely and reports the rule.
    /// If it changed the schematic, the result lists what under `changes`. Also returns the transaction when there
    /// was one and the tool stayed. A single call (`run_logged`) and every call in a script go through here.
    pub(crate) fn run_ruled(&mut self, si: usize, name: &str, input: &serde_json::Value) -> (Result<(serde_json::Value, String), String>, Option<ToolMark>) {
        let mark = if register::reads(name) { None } else { self.doc.tool_mark() };
        let (had_proposal, unsaved) = (self.doc.proposal.current.is_some(), self.doc.is_dirty());
        let mut r = self.run_tool(si, name, input);
        // rules in one place, as for the mouse: a tool that breaks one is taken back completely
        let refusal = mark.as_ref().and_then(|m| self.doc.tool_rules(m).err());
        if let Some(refusal) = refusal {
            if let Some(mark) = mark {
                self.doc.tool_rollback(mark);
            }
            // a proposal created just for this tool is empty again
            if !had_proposal {
                self.doc.proposal.current = None;
            }
            return (Err(refusal.text), None);
        }
        if !had_proposal && self.doc.proposal.current.is_some() {
            self.doc.proposal.started_unsaved = unsaved;
            self.doc.proposal.started_at = self.doc.kloxy_mark();
        }
        if let (Ok((serde_json::Value::Object(o), _)), Some(mark)) = (&mut r, &mark) {
            let changes = self.doc.tool_changes(mark);
            if !changes.is_empty() {
                o.insert("changes".into(), serde_json::json!(kxmodel::op::lines(&changes, CHANGE_LINES)));
            }
        }
        (r, mark)
    }

    pub(crate) fn run_tool(&mut self, si: usize, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        if super::dispatch::is_tool(name) {
            let may = self.ai.agents.get(self.ai.sessions[si].agent).is_some_and(|a| a.perms.dispatch);
            if !may {
                return Err("Dieses Werkzeug hat nur die Zentrale.".into());
            }
            return self.dispatch_tool(si, name, input);
        }
        // flow (question, plan, reading typicals): in every mode and every area
        if register::info(name).is_some_and(|i| i.need == kxsdk::tools::registry::Need::Any) {
            if let Some(r) = register::run(self, si, name, input) {
                return r;
            }
        }
        // asking and planning change nothing in the schematic
        let mode = self.ai.sessions[si].mode;
        if !mode.draws() && !register::reads(name) {
            let hint = if mode == Mode::Plan { "Schreibe den Plan mit make_plan; nach der Freigabe darfst du zeichnen." } else { "Antworte nur; der Nutzer kann den Modus umstellen." };
            return Err(format!("Im Modus „{}“ wird nichts gezeichnet. {hint}", mode.label()));
        }
        if let (Some(area), Some(_)) = (self.ai.sessions[si].area, self.ai.sessions[si].parent) {
            super::team::check_area_call(area, name, input)?;
        }
        // runtime tools (typicals, libraries, articles, lists), else those on the schematic
        if let Some(r) = register::run(self, si, name, input) {
            return r;
        }
        let session_id = self.owner_of(si);
        let s = &self.ai.sessions[si];
        let page = s.ctx_page;
        let agent = self.ai.agents.get(s.agent).map(|a| a.name.clone()).unwrap_or_default();
        // company standard: bands of the field feeder, check_standard/fix_standard and the base state of the check gate
        let standard = self.doc.std_load();
        // page layout: the tools put terminals, cables, field devices, protection and contactors at the height of their kind
        let layout = matches!(name, "place_symbol" | "place_field_feeder" | "check_consistency").then(|| self.sheet_layout(page));
        // a kloxy project is checked here, not by the tool: the gate at the start of a new proposal and the findings of a
        // consistency check
        let kloxy_only = self.doc.session.is_none() && self.doc.kloxy.is_some();
        let gate = (kloxy_only && !register::reads(name) && self.doc.proposal.current.is_none()).then(|| self.doc.gate(standard.as_ref()));
        let checked = (kloxy_only && name == "check_consistency").then(|| self.doc.consistency());
        let rails = crate::base::settings::ELECTRICAL_RAIL_SETS.value_in(&self.doc);
        let sheet_forms = if name == "add_page" { self.doc.assigned_forms() } else { Vec::new() };
        let mut ctx = ToolCtx {
            session: &mut self.doc.session,
            kloxy: &mut self.doc.kloxy,
            gate,
            checked,
            libs: &self.doc.book.libs,
            symbols: &mut self.doc.book.cache,
            index: &mut self.doc.book.index,
            proposal: &mut self.doc.proposal.current,
            session_id,
            agent,
            page,
            grid: GRID,
            rails,
            changed: false,
            clear_selection: false,
            switched_page: None,
            hand_tags: Vec::new(),
            standard,
            layout,
            sheet_forms,
        };
        let aim = match ctx.session.as_ref() {
            Some(s) => {
                let doc = s.doc(page);
                kxagents::pointer::target(|h| doc.and_then(|d| d.obj(kxewf::model::from_handle(h as u64)?)).and_then(|o| o.bbox()), name, input)
            }
            None => {
                let sheet = ctx.kloxy.as_ref().and_then(|k| kxmodel::edit::Store::sheet(k, k.sheet_numbered(page)?));
                kxagents::pointer::target(|h| sheet.as_ref().and_then(|m| m.extent(kxewf::model::from_handle(h as u64)?)), name, input)
            }
        };
        let r = tools::run_tool(&mut ctx, name, input);
        let (changed, clear, switched, hand) = (ctx.changed, ctx.clear_selection, ctx.switched_page, std::mem::take(&mut ctx.hand_tags));
        if r.is_ok() && matches!(name, "add_page" | "copy_pages" | "delete_pages") {
            self.ai.pages_dirty = true;
        }
        if clear {
            self.view.clear_selection();
        }
        // a tag the agent typed stays as typed; discarding the proposal gives it back to the rule
        if r.is_ok() && !hand.is_empty() && self.doc.fix_tags(&hand, true) {
            self.doc.proposal.fixed.extend(hand);
            crate::plant::io::kp_changed(self);
        }
        if changed {
            self.doc.touch(page);
            self.ai.changed_pages.insert(page);
        }
        // matching styles can change several pages: redraw all
        if changed && name == "match_style" {
            let pages: Vec<i64> = self.doc.page_nums();
            self.doc.touch_all();
            self.ai.changed_pages.extend(pages);
        }
        // agent pointer: where the successful tool acted
        if let (Some(mut t), Ok((v, _))) = (aim, &r) {
            kxagents::pointer::refine(&mut t, name, v);
            self.ai.sessions[si].pointer.push(page, t, name);
        }
        if let Some(p) = switched {
            self.ai.sessions[si].ctx_page = p;
            self.view.clear_selection();
            self.doc.touch(p);
            self.ai.changed_pages.insert(p);
        }
        r
    }
}
