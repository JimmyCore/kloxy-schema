//! Commands: one id, one result. Ribbon, command line, keys and the AI call the same code.
//! The ids match the UI's register (`desktop/src/commands/registry.ts`).

use crate::draw::tools::Tool;
pub use crate::out::CommandOut;
use crate::out::{no as failed, ok as done};
use crate::workspace::Workspace;
use kxmodel::edit::Turn;
use kxsdk::api::editing::arrange::Align;
use kxsdk::api::wiring::linemode::LineMode;
use serde::Serialize;

mod arrange;
pub(crate) mod devices;
mod inspect;
mod register;
mod tags;

use crate::workspace::PROPOSAL_OPEN;
use arrange::{align, distribute, to_grid};
pub(crate) use devices::{selected_register_device, view_placed};
pub use inspect::{inspect, DeviceInfo, Inspect};
pub use register::COMMANDS;
pub(crate) use tags::tag_command;
use tags::{set_tag, tag_rule};

/// Where a command acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Scope {
    /// on the page or the selection on it; also works next to an open AI proposal
    Page,
    /// on the whole project, the page list or project data next to the schematic, and saving (it would write the
    /// proposal too): waits while an AI proposal is open
    Project,
    /// program setting: belongs to no schematic, works without an open one
    App,
}

/// Who calls a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Caller {
    /// ribbon, command line, Ctrl+K and keys: listed in the UI's register (`registry.ts`)
    Menu,
    /// only panels, properties and context menu, with an argument (`core.execArg`); no menu entry
    Inner,
}

/// A command in the core's register: id as in `registry.ts`, scope and who calls it. It runs in `exec_core`; a test
/// checks that every command of the register arrives there and that the register matches `registry.ts`.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct CommandSpec {
    pub id: &'static str,
    pub scope: Scope,
    pub caller: Caller,
    /// acts on the page the user sees, not on the one where something was selected last
    pub on_view: bool,
    /// may the AI call it (`run_command`)?
    pub ai: Option<AiUse>,
    /// works on a kloxy project too (it uses only the store interfaces)
    pub kloxy: bool,
}

/// A command the AI may call with `run_command`. Never file, export, delete or settings commands.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AiUse {
    /// meaning and parameters, for the tool description
    pub doc: &'static str,
    /// name in the AI's history (as in the ribbon)
    pub word: &'static str,
    /// changes only numbers and references: also for agents that may set tags but not draw
    pub numbering: bool,
}

impl CommandSpec {
    const fn new(id: &'static str, scope: Scope) -> Self {
        CommandSpec { id, scope, caller: Caller::Menu, on_view: false, ai: None, kloxy: false }
    }
    const fn page(id: &'static str) -> Self {
        Self::new(id, Scope::Page)
    }
    const fn project(id: &'static str) -> Self {
        Self::new(id, Scope::Project)
    }
    const fn app(id: &'static str) -> Self {
        Self::new(id, Scope::App)
    }
    const fn inner(mut self) -> Self {
        self.caller = Caller::Inner;
        self
    }
    /// works on a kloxy project too
    const fn kloxy(mut self) -> Self {
        self.kloxy = true;
        self
    }
    const fn on_view(mut self) -> Self {
        self.on_view = true;
        self
    }
    /// the AI may call it when it may draw
    const fn ai(mut self, word: &'static str, doc: &'static str) -> Self {
        self.ai = Some(AiUse { doc, word, numbering: false });
        self
    }
    /// the AI may call it also when it may only set tags
    const fn ai_numbers(mut self, word: &'static str, doc: &'static str) -> Self {
        self.ai = Some(AiUse { doc, word, numbering: true });
        self
    }
}

/// A command of the register.
pub fn spec(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

pub fn implemented() -> Vec<&'static str> {
    COMMANDS.iter().map(|c| c.id).collect()
}

pub fn exec(w: &mut Workspace, id: &str) -> CommandOut {
    exec_arg(w, id, None)
}

/// Command with argument: `tool.place` (symbol id), `dev.tag` (new tag of the selected device). Afterwards the
/// follow-up runs (`plant::follow`): linked texts the command left wrong follow in the same step. A pending follow-up
/// of an input runs before and stays in that input's step.
pub fn exec_arg(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    // These two switches only reset tool state. Leave pending work with the preceding edit.
    if matches!(id, "tool.line" | "tool.select") && matches!(w.tool(), Tool::Line | Tool::Select) && !w.tool.dragging() {
        return exec_core(w, id, arg);
    }
    // Explicit refresh owns the pending references and reports them as a separate
    // undo step. Its regular post-command follow-up settles dependent labels.
    if id == "sheet.refresh" {
        w.follow_device_scopes();
    } else {
        w.settle_follow();
    }
    let mut out = exec_core(w, id, arg);
    let f = w.follow_after();
    if !f.pages.is_empty() {
        for p in f.pages {
            if !out.changed.contains(&p) {
                out.changed.push(p);
            }
        }
        out.gen = w.doc.gen;
        out.flags = Some(w.flags());
    }
    if !f.message.is_empty() {
        out.message = if out.message.is_empty() { f.message } else { format!("{} {}", out.message, f.message) };
    }
    out
}

fn exec_core(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    let spec = spec(id);
    // program settings and the company folder belong to no schematic: also without an open one
    if spec.is_some_and(|c| c.scope == Scope::App) {
        return match id {
            "tpl.convert" => crate::plant::templates::convert_cmd(w, arg),
            "tpl.export" => crate::plant::templates::export_cmd(w, arg),
            _ => crate::base::settings::command(w, arg),
        };
    }
    if !w.doc.is_open() {
        return failed(w, "Kein Schema geöffnet.");
    }
    let page = w.view.sel_page();
    // an open AI proposal lies next to the user's work: drawing and changing on the pages go on, discarding takes back
    // only the AI's changes. Only commands for the whole project wait.
    if w.doc.proposal.project_work_waits() && spec.is_some_and(|c| c.scope == Scope::Project) {
        return failed(w, PROPOSAL_OPEN);
    }
    // page-wide commands act on the page the user sees, not on where the selection happens to be
    if spec.is_some_and(|c| c.on_view) && w.view.page() != 0 && w.view.sel_page() != w.view.page() {
        w.view.clear_selection();
        w.view.set_sel_page(w.view.page());
    }
    match id {
        "edit.copy" => crate::draw::clipboard::copy(w),
        "edit.cut" => crate::draw::clipboard::cut(w),
        "edit.paste" => crate::draw::clipboard::paste(w, arg, false),
        "edit.paste.orig" => crate::draw::clipboard::paste(w, arg, true),
        "edit.nudge" => crate::draw::moving::nudge(w, arg),
        "edit.find" => crate::draw::search::find(w, arg),
        "edit.replace" => crate::draw::search::replace(w, arg),
        "xlink.follow" => crate::draw::xlink::follow_selection(w),
        "xlink.goto" => crate::draw::xlink::goto_sym(w, arg),
        "nav.back" => crate::draw::xlink::navigate(w, true),
        "nav.forward" => crate::draw::xlink::navigate(w, false),
        "tool.place" => match arg.map(|a| w.start_place(a)) {
            Some(Ok(m)) => done(w, m, vec![]),
            Some(Err(e)) => failed(w, e),
            None => failed(w, "Kein Symbol angegeben."),
        },
        "tool.place.article" => match arg.map(|a| w.start_place_article(a, &crate::articles::ArtSources::default())) {
            Some(Ok(m)) => {
                let ghost = w.tool.ghost_symbol();
                let mut r = done(w, m, vec![]);
                r.ghost = ghost;
                r
            }
            Some(Err(e)) => failed(w, e),
            None => failed(w, "Kein Artikel angegeben."),
        },
        "tool.place.rotate" => crate::draw::place::turn(w, false),
        "tool.place.mirror" => crate::draw::place::turn(w, true),
        "tool.place.variant" => crate::draw::place::variant(w, false),
        "tool.place.variant.back" => crate::draw::place::variant(w, true),
        "tool.feeder" => match arg.map(|a| w.start_feeder(a)) {
            Some(Ok((m, ghost))) => {
                let mut r = done(w, m, vec![]);
                r.ghost = Some(ghost);
                r
            }
            Some(Err(e)) => failed(w, e),
            None => failed(w, "Kein Feldgerät angegeben. Links unter „Zu platzieren“ ein Gerät wählen."),
        },
        "dev.tag" => set_tag(w, arg.unwrap_or("")),
        "dev.foreign" => devices::set_foreign(w, arg),
        "dev.option" => devices::set_option(w, arg),
        "dev.addon" => devices::set_addon(w, arg),
        "dev.seat" => devices::set_seat(w, arg),
        "dev.link" => devices::link(w, arg),
        "dev.view" => devices::add_view(w, arg),
        "dev.frame" => devices::frame(w),
        "file.saveas" => match arg.filter(|a| !a.trim().is_empty()).map(|a| crate::docs::projdata::path_guard(w, a).and_then(|_| w.save_as(std::path::Path::new(a)))) {
            Some(Ok(p)) => {
                let warn = w.take_message();
                let m = if warn.is_empty() { format!("Gespeichert unter {}", p.display()) } else { format!("Gespeichert unter {}. {warn}", p.display()) };
                done(w, m, vec![])
            }
            Some(Err(e)) => failed(w, format!("Speichern unter fehlgeschlagen: {e}")),
            None => failed(w, "Kein Ziel angegeben."),
        },
        "twin.resolve" => crate::workspace::twin::resolve_cmd(w, arg),
        "ver.save" => crate::docs::versions::ver_save_cmd(w, arg),
        "file.save" => match w.save_with(arg) {
            Ok(backup) => {
                // what the write-back to an EWF project and the run on saving have to say
                let notes: Vec<String> = w.doc.notes.drain(..).collect();
                let copy = backup.map(|b| format!(" Sicherungskopie des Originals: {}", b.display())).unwrap_or_default();
                done(w, format!("Gespeichert.{copy} {}", notes.join(" ")).trim_end().to_string(), vec![])
            }
            Err(e) => failed(w, format!("Speichern fehlgeschlagen: {e}")),
        },
        "edit.undo" => {
            // while drawing a wire: like Backspace, take the last piece back and go on from its start (else the wire would
            // go on from the point taken back and hang in the air)
            if w.tool.wire_running() {
                let mut tmp = crate::draw::tools::InputOut::default();
                w.line_back(&mut tmp);
                let pages = w.doc.loaded_pages();
                // the more precise message of line_back ("Letztes Stück zurückgenommen", "Startpunkt entfernt" …)
                let msg = w.take_message();
                return done(w, if msg.is_empty() { "Rückgängig." } else { &msg }, pages);
            }
            if w.undo() {
                let pages = w.doc.loaded_pages();
                let note = w.doc.take_step_note();
                done(w, if note.is_empty() { "Rückgängig.".to_string() } else { format!("Rückgängig: {note}.") }, pages)
            } else {
                failed(w, "Nichts zum Rückgängigmachen.")
            }
        }
        "edit.redo" => {
            // redo ends a running wire (its start would no longer fit the page)
            if w.tool.wire_running() {
                w.end_line();
            }
            if w.redo() {
                let pages = w.doc.loaded_pages();
                let note = w.doc.take_step_note();
                done(w, if note.is_empty() { "Wiederholt.".to_string() } else { format!("Wiederholt: {note}.") }, pages)
            } else {
                failed(w, "Nichts zum Wiederholen.")
            }
        }
        "tool.select" => {
            w.set_tool(Tool::Select);
            done(w, "Auswahl", vec![])
        }
        "tool.line" => {
            w.set_tool(Tool::Line);
            done(w, "LEITUNG Startpunkt angeben", vec![])
        }
        "tool.text" => {
            w.set_tool(Tool::Text);
            done(w, "TEXT Stelle auf dem Blatt wählen", vec![])
        }
        "tool.field" => {
            if !w.form_state().open {
                return failed(w, "Felder setzt der Formular-Editor: eine Formulardatei (.ewp) öffnen.");
            }
            w.set_tool(Tool::Field);
            done(w, "FELD Stelle im Formular wählen", vec![])
        }
        "tool.terminal" => match w.start_terminal(arg) {
            Ok((m, ghost)) => {
                let mut r = done(w, m, vec![]);
                r.ghost = Some(ghost);
                r
            }
            Err(e) => failed(w, e),
        },
        "tool.shapes" | "tool.rect" | "tool.rrect" | "tool.oval" | "tool.arc" | "tool.poly" | "tool.curve" | "tool.arrow" => {
            let kind = match id {
                "tool.rrect" => "RRect",
                "tool.oval" => "Oval",
                "tool.arc" => "Arc",
                "tool.poly" => "Poly",
                "tool.curve" => "Curve",
                "tool.arrow" => "Line_arr",
                _ => "Rect",
            };
            match w.start_shape(kind) {
                Ok(m) => done(w, m, vec![]),
                Err(e) => failed(w, e),
            }
        }
        "text.set" => match w.commit_text_edit(arg.unwrap_or("")) {
            Ok(page) => done(w, "Text geändert.", vec![page]),
            Err(e) => failed(w, e),
        },
        "mod.array" => match w.start_array() {
            Ok(m) => done(w, m, vec![]),
            Err(e) => failed(w, e),
        },
        "tool.multi" => {
            let m = w.start_multi();
            done(w, m, vec![])
        }
        "tool.text.commit" => match w.commit_text(arg.unwrap_or("")) {
            Ok(page) => done(w, "Text eingefügt.", vec![page]),
            Err(e) => failed(w, e),
        },
        "tool.point" => {
            w.set_tool(Tool::Point);
            done(w, "PUNKT Position angeben", vec![])
        }
        "view.snap" => {
            let on = !w.grid_snap();
            w.set_grid_snap(on);
            done(w, format!("Fangen: {}", if on { "an" } else { "aus" }), vec![])
        }
        "view.track" => {
            let on = !w.track();
            w.set_track(on);
            // the choice also holds at the next start (only in the program: without `settings::init` the core writes no file)
            crate::base::settings::remember_track(on);
            done(w, format!("Fang-Spur: {}", if on { "an" } else { "aus" }), vec![])
        }
        "linemode.90" | "linemode.auto" | "linemode.45" | "linemode.frei" => {
            let (m, name) = match id {
                "linemode.90" => (LineMode::Ortho, "90°"),
                "linemode.auto" => (LineMode::Auto, "Auto"),
                "linemode.45" => (LineMode::Deg45, "45°"),
                _ => (LineMode::Free, "Frei"),
            };
            w.set_line_mode(m);
            done(w, format!("Linienmodus {name}"), vec![])
        }
        "edit.selectall" => {
            let page = if page > 0 { page } else { w.doc.page_nums().first().copied().unwrap_or(0) };
            let items = w.doc.page_items(page);
            let ids = {
                let ok = w.doc.selectable(page);
                crate::base::geometry::in_rect(&items, [f64::MIN / 4.0, f64::MIN / 4.0, f64::MAX / 4.0, f64::MAX / 4.0], false, &ok)
            };
            w.select_ids(page, ids);
            // counted as in ribbon and properties: a device with its texts is one object
            let n = w.sel_units();
            done(w, format!("{n} {} gewählt", if n == 1 { "Objekt" } else { "Objekte" }), vec![])
        }
        "mod.delete" => {
            if w.view.selection().is_empty() {
                return failed(w, "Nichts gewählt.");
            }
            let sel = w.sel_ids();
            if let Err(e) = w.doc.edit(page, |s| kxsdk::api::ops::delete(s, page, &sel)) {
                return failed(w, e.to_string());
            }
            w.view.clear_selection();
            done(w, format!("{} Objekte gelöscht.", sel.len()), vec![page])
        }
        "mod.copy" => crate::draw::clipboard::duplicate(w),
        "align.left" => align(w, Align::Left, "Linke Kanten bündig"),
        "align.hcenter" => align(w, Align::CenterH, "Mittig senkrecht ausgerichtet"),
        "align.right" => align(w, Align::Right, "Rechte Kanten bündig"),
        "align.top" => align(w, Align::Top, "Oberkanten bündig"),
        "align.vcenter" => align(w, Align::CenterV, "Mittig waagrecht ausgerichtet"),
        "align.bottom" => align(w, Align::Bottom, "Unterkanten bündig"),
        "align.hdist" => distribute(w, true),
        "align.vdist" => distribute(w, false),
        "arr.grid" => to_grid(w),
        "mod.rotate" => crate::draw::modify::transform(w, Turn::Right, "Gedreht (90° rechts)"),
        "mod.rotate.left" => crate::draw::modify::transform(w, Turn::Left, "Gedreht (90° links)"),
        "mod.rotate.180" => crate::draw::modify::transform(w, Turn::Half, "Gedreht (180°)"),
        "mod.mirror" => crate::draw::modify::transform(w, Turn::MirrorX, "Waagrecht gespiegelt"),
        "mod.flip" => crate::draw::modify::transform(w, Turn::MirrorY, "Senkrecht gespiegelt"),
        "mod.front" => crate::draw::modify::order(w, true),
        "mod.back" => crate::draw::modify::order(w, false),
        "arr.scale" => crate::draw::modify::scale(w, arg),
        "arr.scale.default" => crate::draw::modify::scale(w, Some("standard")),
        "arr.connect" => crate::draw::modify::connect(w),
        "arr.wires" => crate::draw::modify::tidy_wires(w),
        "arr.devices" => crate::draw::modify::arrange_devices(w),
        "auto.accept" => crate::draw::autoconnect::accept(w),
        "auto.page" => crate::draw::autoconnect::propose_page_cmd(w),
        "form.field" => crate::draw::feedback::form_field_cmd(w, arg),
        "term.number" => crate::docs::terms::term_number(w, arg),
        "term.plan" => crate::docs::terms::term_plan(w, arg),
        "term.breaks" => crate::docs::terms::term_breaks(w, arg),
        "term.standard" => crate::docs::terms::term_standard(w, arg),
        "cable.cable" => crate::docs::terms::cable_cable(w, arg),
        "cable.number" => crate::docs::terms::cable_number(w, arg),
        "cable.wirenums" => crate::docs::terms::cable_wirenums(w, arg),
        "proj.number" => crate::docs::terms::proj_number(w, arg),
        "proj.tagrule" => tag_rule(w, arg.unwrap_or("")),
        "sheet.refresh" => crate::docs::terms::sheet_refresh(w, arg),
        "check.connections" => crate::docs::terms::check_connections(w, arg),
        "proj.data" => crate::docs::projdata::proj_data(w, arg),
        "proj.company" => crate::docs::projdata::proj_company(w, arg),
        "proj.translate" => crate::docs::projdata::proj_translate(w, arg),
        "view.grid" => {
            let (on, msg) = crate::docs::projdata::grid_toggle(w.show_grid(), arg);
            w.set_show_grid(on);
            done(w, msg, vec![])
        }
        "io.module" => crate::plant::io::io_module(w, arg),
        "plc.station" => crate::plant::plc::station(w, arg),
        "plc.module" => crate::plant::plc::module(w, arg),
        "plc.assign" => crate::plant::plc::assign(w, arg),
        "plc.config" => crate::plant::plc::config(w, arg),
        "plc.auto" => crate::plant::plc::auto(w, arg),
        "plc.setting" => crate::plant::plc::setting(w, arg),
        "plc.place" => crate::plant::plc::place(w, arg),
        "plc.sheet" => crate::plant::plc::sheet(w, arg),
        "plc.link" => crate::plant::plc::link(w, arg),
        "plc.refresh" => crate::plant::plc::refresh(w, arg),
        "plc.card" => crate::plant::plcdraw::card(w, arg),
        "plc.select" => crate::plant::plcdraw::select(w, arg),
        "plc.unlink" => crate::plant::plcdraw::unlink_selected(w, arg),
        "tpl.save" => crate::plant::templates::save(w, arg),
        "io.assign" => crate::plant::io::io_assign(w, arg),
        "io.sheets" => crate::plant::io::io_sheets(w, arg),
        "io.excel" => crate::plant::io::io_excel(w, arg),
        "pr.aggregate" => crate::plant::principle::aggregate(w, arg),
        "pr.pipe" => crate::plant::principle::pipe(w, arg),
        "pr.datapoint" => crate::plant::principle::datapoint(w, arg),
        "pr.catalog" => crate::plant::principle::catalog(w, arg),
        "pr.reconcile" => crate::plant::principle::reconcile(w, arg),
        "cat.edit" => crate::edit::catalog_edit::command(w, arg),
        "sym.edit" => crate::edit::symbol_edit::command(w, arg),
        "sym.convert" => crate::edit::symbol_edit::convert_command(w, arg),
        "check.designations" => crate::check::checks::check_designations_cmd(w, arg),
        "proj.designations.apply" => crate::check::checks::designations_apply_cmd(w, arg),
        "check.standard" => crate::check::standard::check_standard_cmd(w, arg),
        "check.texts" => crate::check::checks::check_texts_cmd(w, arg),
        "check.pipes" => crate::check::checks::check_pipes_cmd(w),
        "check.attributes" => crate::check::checks::check_attributes_cmd(w),
        "check.forms" => crate::check::checks::check_forms_cmd(w),
        "check.devices" => crate::check::checks::check_devices_cmd(w),
        "check.pipeline" => crate::check::pipeline::check_pipeline_cmd(w),
        "fix.renumber" | "fix.colours" | "fix.titleblock" | "fix.references" => match crate::check::fixes::FixBlock::of_command(id) {
            Some(block) => crate::check::fixes::fix_cmd(w, block, arg),
            None => failed(w, "Unbekannter Befehl"),
        },
        "sim.toggle" | "sim.reset" => crate::check::sim::command(w, id, arg),
        "out.svg" => crate::docs::revview::out_svg_cmd(w, arg),
        "out.revpdf" => crate::docs::revview::out_revpdf_cmd(w, arg),
        "file.tokloxy" => crate::docs::kloxy::to_kloxy(w),
        "mod.move" => match w.start_move() {
            Ok(m) => done(w, m, vec![]),
            Err(e) => failed(w, e),
        },
        "insert.net" => crate::draw::insert::insert_net(w, arg),
        "insert.kit" => crate::draw::insert::insert_kit(w, arg),
        "insert.macro" => crate::draw::insert::insert_macro(w, arg),
        "insert.date" => crate::draw::insert::insert_date(w, arg),
        "mod.redraw" => crate::draw::insert::redraw(w, arg),
        "mod.swap" => crate::draw::insert::swap(w, arg),
        "mod.lock" => crate::draw::protect::protect(w, true),
        "mod.unlock" => crate::draw::protect::protect(w, false),
        "mod.unlock.page" => crate::draw::protect::unlock_page(w),
        "mod.protect" => crate::draw::protect::toggle(w),
        "proj.plant.new" => crate::plant::structure::plant_new_cmd(w, arg),
        "proj.aggregates.take" => crate::docs::engineering::aggregates_take(w),
        "proj.plant.change" => crate::plant::structure::plant_change_cmd(w, arg),
        "proj.levels" => crate::plant::structure::levels_cmd(w, arg),
        "sheet.props" => crate::plant::structure::sheet_props_cmd(w, arg),
        "sheet.kind" => crate::plant::structure::sheet_kind_cmd(w, arg),
        "sheet.template" => crate::plant::structure::sheet_template_cmd(w, arg),
        "sel.set" => crate::plant::inspector::sel_set(w, arg),
        "obj.text" => crate::plant::inspector::obj_text(w, arg),
        "obj.style" => crate::plant::inspector::obj_style(w, arg),
        "obj.pos" => crate::plant::inspector::obj_pos(w, arg),
        "obj.size" => crate::plant::inspector::obj_size(w, arg),
        "cab.new" => crate::docs::cabinet::cab_new(w, arg),
        "cab.update" => crate::docs::cabinet::cab_update(w, arg),
        "cab.move" => crate::docs::cabinet::cab_move(w, arg),
        "dev.type" => crate::docs::articles::dev_type(w, arg),
        "dev.article" => crate::docs::articles::dev_article(w, arg),
        "dev.aux" => crate::docs::articles::dev_aux(w, arg),
        "eval.list" => crate::docs::evaluations::eval_command(w, arg),
        "insert.macro.save" => crate::docs::macros::command(w, arg),
        "pr.typical" => crate::plant::plantcmd::typical_cmd(w, arg),
        "tool.typical" => crate::plant::plantcmd::tool_typical(w, arg),
        "pr.rename" => crate::plant::plantcmd::rename_cmd(w, arg),
        "proj.folders" => crate::plant::plantcmd::folders_cmd(w, arg),
        "pr.assign" | "pr.medium" | "pr.arrow" | "pr.label" | "pr.link" => crate::plant::principle_marks::action(w, id, arg),
        "pr.chain" => crate::plant::chain::command(w, arg),
        _ => failed(w, format!("Befehl „{id}“ gibt es im Kern noch nicht.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The ids in the UI's register (`registry.ts`, list `COMMANDS`).
    fn ui_ids() -> BTreeSet<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../desktop/src/commands/registry.ts");
        let ts = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let list = &ts[ts.find("export const COMMANDS").expect("COMMANDS in registry.ts")..];
        list.split("{ id: \"").skip(1).filter_map(|r| r.split('"').next()).map(str::to_string).collect()
    }

    #[test]
    fn the_register_matches_the_one_of_the_ui() {
        let ui = ui_ids();
        assert!(ui.len() > 150, "registry.ts not read: {}", ui.len());
        let mut seen = BTreeSet::new();
        for c in COMMANDS {
            assert!(seen.insert(c.id), "{} twice in the register", c.id);
            match c.caller {
                Caller::Menu => assert!(ui.contains(c.id), "{}: in the menu, but not in registry.ts (else .inner())", c.id),
                Caller::Inner => assert!(!ui.contains(c.id), "{}: in registry.ts, so not an inner command", c.id),
            }
        }
        // what changes the whole waits for the proposal; settings work without a schematic
        assert_eq!(spec("term.number").map(|c| c.scope), Some(Scope::Project));
        assert_eq!(spec("file.save").map(|c| c.scope), Some(Scope::Project));
        assert_eq!(spec("mod.delete").map(|c| c.scope), Some(Scope::Page));
        assert_eq!(spec("app.settings").map(|c| c.scope), Some(Scope::App));
        assert!(spec("insert.kit").is_some_and(|c| c.on_view) && spec("obj.text").is_some_and(|c| c.caller == Caller::Inner));
        assert!(spec("gibt.es.nicht").is_none());
    }
}
