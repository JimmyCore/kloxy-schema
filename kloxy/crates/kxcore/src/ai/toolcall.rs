//! One tool call of an agent: as a transaction, under the rules, recorded in the task's proposal.

use super::register::{self, tool_word};
use super::toolmark::ToolMark;
use crate::workspace::Workspace;
use kxagents::agents::Item;
use kxai::Part;
use kxsdk::api::tools::{self as tools, Author, ToolCtx};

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
    ///
    /// The only place a change enters the proposal: once per call of the model, with what the tool ran inside (commands,
    /// script calls). A subtask's change goes into its lead's proposal and keeps the subtask as its author.
    pub(crate) fn run_logged(&mut self, si: usize, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        let article_edit = name == "set_list_cells" && input["field"] == "typ" && input.get("cells").is_none() && input["syms"].as_array().is_some_and(|ids| ids.len() == 1);
        let current = if matches!(name, "draw_wire" | "place_symbol") || article_edit {
            let session = &self.ai.sessions[si];
            session.intent.as_ref().is_some_and(|intent| self.requirement_revision(&intent.clauses).as_ref().ok() == Some(session.repair_revision.as_ref().unwrap_or(&intent.revision)))
        } else {
            false
        };
        let (r, mark) = self.run_ruled(si, name, input);
        if current && r.is_ok() && mark.is_some() {
            let revision = self.ai.sessions[si].intent.as_ref().and_then(|i| self.requirement_revision(&i.clauses).ok());
            self.ai.sessions[si].repair_revision = revision;
        }
        if let (Some(mark), Some(s)) = (&mark, self.ai.sessions.get(si)) {
            let agent = self.ai.agents.get(s.agent).map(|a| a.name.clone()).unwrap_or_default();
            let by = Author { task: s.id, agent, tool: name.to_string() };
            let owner = self.owner_of(si);
            self.doc.tool_record(mark, owner, by);
        }
        let direct_draft = current
            && self.ai.sessions[si].intent.as_ref().is_some_and(|intent| {
                intent.clauses.iter().any(|c| {
                    c.origin == kxagents::intent::Origin::Request
                        && matches!((&c.requirement, name), (kxagents::intent::Requirement::Circuit(_), "draw_wire") | (kxagents::intent::Requirement::Placement(_), "place_symbol"))
                })
            });
        if direct_draft || name == "engineering_generate" && input["preview"] != true {
            let owner = self.owner_of(si);
            if let Some(i) = self.session_index(owner) {
                let ok = r.is_ok() && self.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == owner) && self.gate_state().is_ok();
                self.ai.sessions[i].draft.submit(ok);
            }
        }
        r
    }

    /// A tool with the rules: if it breaks one, it is taken back completely and reports the rule.
    /// If it changed the schematic, the result lists what under `changes`. Also returns the transaction when there
    /// was one and the tool stayed. A single call (`run_logged`) and every call in a script go through here.
    pub(crate) fn run_ruled(&mut self, si: usize, name: &str, input: &serde_json::Value) -> (Result<(serde_json::Value, String), String>, Option<ToolMark>) {
        let ticket = match self.drawing_request(si, name, input) {
            Ok(ticket) => ticket,
            Err(e) => return (Err(e), None),
        };
        let preview = if name == "engineering_planning" { input["token"].is_null() } else { input["preview"] == true };
        if let Some(key) = &ticket {
            let prior = self.ai.sessions[si].drawing_preview.take();
            if !preview && prior.as_ref() != Some(key) {
                return (Err("Anfrage oder Projektstand geändert. Dieselbe Anfrage zuerst mit preview=true prüfen.".into()), None);
            }
        }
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
        if preview && r.is_ok() && ticket.is_some() {
            self.ai.sessions[si].drawing_preview = ticket;
        }
        if !had_proposal && self.doc.proposal.current.is_some() {
            self.doc.proposal_began(unsaved);
        }
        if let (Ok((result, _)), Some(mark)) = (&mut r, &mark) {
            let changes = self.doc.tool_changes(mark);
            let project_changed = self.doc.proposal.project.len() > mark.project;
            let owner = self.owner_of(si);
            if let Some(p) = self.doc.proposal.current.as_mut().filter(|p| p.session_id == owner) {
                let points = &p.point_edits[mark.points.min(p.point_edits.len())..];
                if !points.is_empty() || !changes.is_empty() || project_changed || p.settings != mark.settings {
                    let s = &self.ai.sessions[si];
                    let authority = kxsdk::api::tools::EditAuthority {
                        task: s.id,
                        agent: s.agent,
                        parent: s.parent,
                        area: s.area,
                        tool: name.into(),
                        command: (name == "run_command").then(|| input["id"].as_str().unwrap_or_default().trim().to_owned()),
                    };
                    if !p.authorities.contains(&authority) {
                        p.authorities.push(authority);
                    }
                }
                if !points.is_empty() {
                    if let Some(o) = result.as_object_mut() {
                        o.insert("point_changes".into(), serde_json::json!(points));
                    }
                }
            }
            if let Some(o) = result.as_object_mut().filter(|_| !changes.is_empty()) {
                o.insert("changes".into(), serde_json::json!(kxmodel::op::lines(&changes, CHANGE_LINES)));
            }
        }
        (r, mark)
    }

    pub(crate) fn run_tool(&mut self, si: usize, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        // rights, mode and area in one place, for direct calls, scripts and subtasks alike
        self.may_call(si, name, input)?;
        if name == "run_agents" {
            return Err("Unteraufträge vergibst du nur direkt mit run_agents, nicht in einem Skript.".into());
        }
        if super::dispatch::is_tool(name) {
            return self.dispatch_tool(si, name, input);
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
        // the project is checked here, not by the tool: the gate at the start of a new proposal and the findings of a
        // consistency check
        let open = self.doc.kloxy.is_some();
        let gate = (open && !register::reads(name) && self.doc.proposal.current.is_none()).then(|| self.doc.gate(standard.as_ref()));
        let checked = (open && name == "check_consistency").then(|| self.doc.consistency());
        let rails = crate::base::settings::ELECTRICAL_RAIL_SETS.value_in(&self.doc);
        let sheet_forms = if name == "add_page" { self.doc.assigned_form_defs() } else { Vec::new() };
        let mut ctx = ToolCtx {
            kloxy: &mut self.doc.kloxy,
            gate,
            checked,
            libs: &self.doc.book.libs,
            read: crate::base::symbols::SymbolBook::READ,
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
            standard,
            layout,
            sheet_forms,
        };
        let aim = {
            let sheet = ctx.kloxy.as_ref().and_then(|k| kxmodel::edit::Store::sheet(k, k.sheet_numbered(page)?));
            kxagents::pointer::target(|h| sheet.as_ref().and_then(|m| m.extent(kxmodel::from_handle(h as u64)?)), name, input)
        };
        let r = tools::run_tool(&mut ctx, name, input);
        let (changed, clear, switched) = (ctx.changed, ctx.clear_selection, ctx.switched_page);
        if r.is_ok() && matches!(name, "add_page" | "copy_pages" | "delete_pages") {
            self.ai.pages_dirty = true;
        }
        if clear {
            self.view.clear_selection();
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
