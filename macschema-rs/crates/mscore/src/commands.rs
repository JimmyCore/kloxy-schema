//! Befehle (Entscheid E5): eine Id, ein Ergebnis. Menüband, Befehlszeile, Tasten und später die KI rufen dasselbe auf.
//! Die Ids stimmen mit dem Register der Oberfläche überein (`desktop/src/commands/registry.ts`).

use crate::draw::tools::{follow_route, Tool};
pub use crate::out::CommandOut;
use crate::out::{no as failed, ok as done};
use crate::workspace::Workspace;
use msformat::session::Transform;
use msproject::arrange::{align_plan, arrange_units, distribute_plan, Align};
use msproject::linemode::LineMode;
use serde::Serialize;
use std::collections::BTreeSet;

/// Befehle, die der Kern ausführen kann. Alles andere zeigt die Oberfläche als gesperrt mit Etappe.
pub const IMPLEMENTED: &[&str] = &[
    "proj.plant.new",
    "proj.plant.change",
    "proj.levels",
    "sheet.props",
    "sheet.kind",
    "sheet.template",
    "sel.set",
    "obj.text",
    "obj.style",
    "obj.pos",
    "obj.size",
    "cab.new",
    "cab.update",
    "cab.move",
    "dev.type",
    "dev.article",
    "dev.aux",
    "eval.list",
    "insert.macro.save",
    "edit.copy",
    "edit.cut",
    "edit.paste",
    "edit.paste.orig",
    "edit.nudge",
    "edit.find",
    "edit.replace",
    "xlink.follow",
    "xlink.goto",
    "nav.back",
    "nav.forward",
    "file.save",
    "file.saveas",
    "edit.undo",
    "edit.redo",
    "tool.select",
    "tool.line",
    "tool.point",
    "mod.delete",
    "mod.copy",
    "arr.grid",
    "align.left",
    "align.hcenter",
    "align.right",
    "align.hdist",
    "align.top",
    "align.vcenter",
    "align.bottom",
    "align.vdist",
    "view.snap",
    "view.track",
    "tool.place",
    "tool.place.rotate",
    "tool.place.mirror",
    "tool.place.variant",
    "tool.place.variant.back",
    "tool.place.article",
    "tool.feeder",
    "tool.text",
    "tool.text.commit",
    "tool.terminal",
    "tool.multi",
    "mod.array",
    "text.set",
    "tool.shapes",
    "tool.rect",
    "tool.rrect",
    "tool.oval",
    "tool.arc",
    "tool.poly",
    "tool.curve",
    "tool.arrow",
    "dev.tag",
    "linemode.90",
    "linemode.auto",
    "linemode.45",
    "linemode.frei",
    "edit.selectall",
    "mod.rotate",
    "mod.rotate.left",
    "mod.rotate.180",
    "mod.mirror",
    "mod.flip",
    "mod.front",
    "mod.back",
    "arr.connect",
    "arr.wires",
    "arr.devices",
    "auto.accept",
    "auto.page",
    "form.field",
    "mod.lock",
    "mod.unlock",
    "mod.unlock.page",
    "mod.protect",
    "auto.accept",
    "term.number",
    "term.plan",
    "term.breaks",
    "cable.cable",
    "cable.number",
    "cable.wirenums",
    "proj.number",
    "sheet.refresh",
    "check.connections",
    "insert.net",
    "insert.kit",
    "insert.macro",
    "insert.date",
    "mod.swap",
    "proj.data",
    "proj.company",
    "proj.translate",
    "view.grid",
    "io.module",
    "io.assign",
    "io.sheets",
    "io.excel",
    "plc.station",
    "plc.module",
    "plc.assign",
    "plc.config",
    "plc.auto",
    "plc.setting",
    "plc.place",
    "plc.sheet",
    "plc.link",
    "plc.refresh",
    "plc.card",
    "plc.select",
    "plc.plug",
    "plc.unlink",
    "tpl.save",
    "mod.move",
    "pr.aggregate",
    "pr.pipe",
    "pr.datapoint",
    "pr.catalog",
    "pr.reconcile",
    "cat.edit",
    "sym.edit",
    "app.settings",
    "pr.typical",
    "tool.typical",
    "pr.rename",
    "proj.folders",
    "pr.assign",
    "pr.medium",
    "pr.arrow",
    "pr.label",
    "pr.link",
    "pr.chain",
    "proj.tagrule",
    "check.designations",
    "proj.designations.apply",
    "check.standard",
    "check.texts",
    "check.pipes",
    "sim.toggle",
    "sim.reset",
    "out.svg",
    "out.revpdf",
    "ver.save",
];

pub fn implemented() -> Vec<&'static str> {
    IMPLEMENTED.to_vec()
}

pub fn exec(w: &mut Workspace, id: &str) -> CommandOut {
    exec_arg(w, id, None)
}

/// Befehl mit Argument: `tool.place` (Symbol-Id), `dev.tag` (neues Kennzeichen des gewählten Geräts). Danach läuft der
/// Nachlauf (`plant::follow`): was der Befehl an verknüpften Texten falsch gemacht hat, folgt im selben Schritt. Ein
/// ausstehender Nachlauf einer Eingabe läuft vorher und bleibt in deren Schritt.
pub fn exec_arg(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    w.settle_follow();
    let mut out = exec_core(w, id, arg);
    let f = w.follow_after();
    if !f.pages.is_empty() {
        for p in f.pages {
            if !out.changed.contains(&p) {
                out.changed.push(p);
            }
        }
        out.gen = w.gen;
        out.flags = Some(w.flags());
    }
    if !f.message.is_empty() {
        out.message = if out.message.is_empty() { f.message } else { format!("{} {}", out.message, f.message) };
    }
    out
}

fn exec_core(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    // Einstellungen des Programms gehören keinem Schema: auch ohne offenes Schema
    if id == "app.settings" {
        return crate::base::settings::command(w, arg);
    }
    if !w.is_open() {
        return failed(w, "Kein Schema geöffnet.");
    }
    let page = w.sel_page;
    // ein offener KI-Vorschlag hat den Vorrang: erst übernehmen oder verwerfen
    const BLOCKED: &[&str] = &[
        "edit.cut",
        "edit.paste",
        "edit.paste.orig",
        "edit.nudge",
        "edit.replace",
        "file.save",
        "file.saveas",
        "edit.undo",
        "edit.redo",
        "mod.delete",
        "mod.copy",
        "arr.grid",
        "tool.line",
        "tool.point",
        "tool.place",
        "tool.place.rotate",
        "tool.place.mirror",
        "tool.place.variant",
        "tool.place.variant.back",
        "tool.place.article",
        "tool.feeder",
        "tool.text",
        "tool.text.commit",
        "tool.terminal",
        "tool.multi",
        "mod.array",
        "text.set",
        "tool.shapes",
        "tool.rect",
        "tool.rrect",
        "tool.oval",
        "tool.arc",
        "tool.poly",
        "tool.curve",
        "tool.arrow",
        "dev.tag",
        "align.left",
        "align.hcenter",
        "align.right",
        "align.hdist",
        "align.top",
        "align.vcenter",
        "align.bottom",
        "align.vdist",
        "mod.rotate",
        "mod.rotate.left",
        "mod.rotate.180",
        "mod.mirror",
        "mod.flip",
        "mod.front",
        "mod.back",
        "arr.connect",
        "arr.wires",
        "arr.devices",
        "auto.accept",
        "term.number",
        "term.plan",
        "term.breaks",
        "cable.number",
        "cable.wirenums",
        "proj.number",
        "sheet.refresh",
        "insert.net",
        "insert.kit",
        "insert.macro",
        "insert.date",
        "mod.swap",
        "proj.data",
        "proj.company",
        "proj.translate",
        "io.module",
        "io.assign",
        "io.sheets",
        "pr.aggregate",
        "pr.pipe",
        "pr.datapoint",
        "pr.reconcile",
        "mod.move",
        "proj.designations.apply",
        "pr.typical",
        "tool.typical",
        "pr.rename",
        "pr.assign",
        "pr.medium",
        "pr.arrow",
        "pr.label",
        "pr.link",
        "pr.chain",
        "proj.tagrule",
    ];
    if w.proposal_open() && !w.ai_command && (BLOCKED.contains(&id) || matches!(id, "cab.new" | "cab.update" | "cab.move" | "dev.type" | "dev.article" | "dev.aux")) {
        return failed(w, "Erst den Vorschlag der KI übernehmen oder verwerfen.");
    }
    // Anlage, Blatt und Inspektor: Änderungen am Schema warten ebenfalls auf die Entscheidung
    if w.proposal_open() && !w.ai_command && matches!(id, "proj.plant.new" | "proj.plant.change" | "sheet.props" | "sheet.kind" | "obj.text" | "obj.style" | "obj.pos" | "obj.size") {
        return failed(w, "Erst den Vorschlag der KI übernehmen oder verwerfen.");
    }
    // page-wide commands act on the page the user sees, not on where the selection happens to be
    if matches!(id, "insert.net" | "insert.kit" | "insert.macro" | "insert.date" | "io.sheets") && w.view_page != 0 && w.sel_page != w.view_page {
        w.selection.clear();
        w.sel_page = w.view_page;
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
                let ghost = w.tool.place.clone();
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
        "file.saveas" => match arg.filter(|a| !a.trim().is_empty()).map(|a| crate::docs::projdata::path_guard(w, a).and_then(|_| w.save_as(std::path::Path::new(a)))) {
            Some(Ok(p)) => {
                let warn = w.take_message();
                let m = if warn.is_empty() { format!("Gespeichert unter {}", p.display()) } else { format!("Gespeichert unter {}. {warn}", p.display()) };
                done(w, m, vec![])
            }
            Some(Err(e)) => failed(w, format!("Speichern unter fehlgeschlagen: {e}")),
            None => failed(w, "Kein Ziel angegeben."),
        },
        "ver.save" => crate::docs::versions::ver_save_cmd(w, arg),
        "file.save" => match w.save() {
            Ok(Some(b)) => done(w, format!("Gespeichert. Sicherungskopie des Originals: {}", b.display()), vec![]),
            Ok(None) => done(w, "Gespeichert.", vec![]),
            Err(e) => failed(w, format!("Speichern fehlgeschlagen: {e}")),
        },
        "edit.undo" => {
            // mitten im Leitungzeichnen: wie Backspace, das letzte Stück zurück und von dessen Anfang weiter (sonst liefe die
            // Leitung vom zurückgenommenen Punkt aus weiter und hinge frei in der Luft)
            if w.tool.line_from.is_some() {
                let mut tmp = crate::draw::tools::InputOut::default();
                w.line_back(&mut tmp);
                let pages = all_pages(w);
                // die genauere Meldung von line_back („Letztes Stück zurückgenommen“, „Startpunkt entfernt“ …)
                let msg = w.take_message();
                return done(w, if msg.is_empty() { "Rückgängig." } else { &msg }, pages);
            }
            if w.undo() {
                let pages = all_pages(w);
                done(w, "Rückgängig.", pages)
            } else {
                failed(w, "Nichts zum Rückgängigmachen.")
            }
        }
        "edit.redo" => {
            // Wiederholen beendet eine laufende Leitung (ihr Startpunkt passte sonst nicht mehr zum Blatt)
            if w.tool.line_from.is_some() {
                w.end_line();
            }
            if w.redo() {
                let pages = all_pages(w);
                done(w, "Wiederholt.", pages)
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
            // die Wahl gilt auch beim nächsten Start (nur im Programm: ohne `settings::init` schreibt der Kern keine Datei)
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
            let page = if page > 0 { page } else { w.session.as_ref().and_then(|s| s.page_list().first().map(|p| p.0)).unwrap_or(0) };
            let items = w.page_items(page);
            let ids = {
                let ok = w.selectable(page);
                crate::base::geometry::in_rect(&items, [f64::MIN / 4.0, f64::MIN / 4.0, f64::MAX / 4.0, f64::MAX / 4.0], false, &ok)
            };
            w.selection = ids;
            w.sel_page = page;
            // gezählt wie in Menüband und Eigenschaften: ein Gerät mit seinen Texten ist ein Objekt
            let n = w.sel_units();
            done(w, format!("{n} {} gewählt", if n == 1 { "Objekt" } else { "Objekte" }), vec![])
        }
        "mod.delete" => {
            if w.selection.is_empty() {
                return failed(w, "Nichts gewählt.");
            }
            let sel = w.selection.clone();
            w.checkpoint();
            w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").delete_objects(page, &sel);
            w.selection.clear();
            w.touch(page);
            done(w, format!("{} Objekte gelöscht.", sel.len()), vec![page])
        }
        "mod.copy" => {
            if w.selection.is_empty() {
                return failed(w, "Nichts gewählt.");
            }
            let sel = w.selection.clone();
            let clip = w.session.as_ref().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").copy(page, &sel);
            let Some(clip) = clip else { return failed(w, "Kopieren nicht möglich.") };
            w.checkpoint();
            match w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").paste(page, &clip, 20.0, -20.0) {
                Some(range) => {
                    w.selection = range.collect();
                    w.touch(page);
                    done(w, "Kopie eingefügt (20 pt versetzt).", vec![page])
                }
                None => {
                    w.drop_checkpoint();
                    failed(w, "Einfügen nicht möglich.")
                }
            }
        }
        "align.left" => align(w, Align::Left, "Linke Kanten bündig"),
        "align.hcenter" => align(w, Align::CenterH, "Mittig senkrecht ausgerichtet"),
        "align.right" => align(w, Align::Right, "Rechte Kanten bündig"),
        "align.top" => align(w, Align::Top, "Oberkanten bündig"),
        "align.vcenter" => align(w, Align::CenterV, "Mittig waagrecht ausgerichtet"),
        "align.bottom" => align(w, Align::Bottom, "Unterkanten bündig"),
        "align.hdist" => distribute(w, true),
        "align.vdist" => distribute(w, false),
        "arr.grid" => to_grid(w),
        "mod.rotate" => crate::draw::modify::transform(w, Transform::Rot90, "Gedreht (90° rechts)"),
        "mod.rotate.left" => crate::draw::modify::transform(w, Transform::Rot270, "Gedreht (90° links)"),
        "mod.rotate.180" => crate::draw::modify::transform(w, Transform::Rot180, "Gedreht (180°)"),
        "mod.mirror" => crate::draw::modify::transform(w, Transform::FlipH, "Waagrecht gespiegelt"),
        "mod.flip" => crate::draw::modify::transform(w, Transform::FlipV, "Senkrecht gespiegelt"),
        "mod.front" => crate::draw::modify::order(w, true),
        "mod.back" => crate::draw::modify::order(w, false),
        "arr.connect" => crate::draw::modify::connect(w),
        "arr.wires" => crate::draw::modify::tidy_wires(w),
        "arr.devices" => crate::draw::modify::arrange_devices(w),
        "auto.accept" => crate::draw::autoconnect::accept(w),
        "auto.page" => crate::draw::autoconnect::propose_page_cmd(w),
        "form.field" => crate::draw::feedback::form_field_cmd(w, arg),
        "term.number" => crate::docs::terms::term_number(w, arg),
        "term.plan" => crate::docs::terms::term_plan(w, arg),
        "term.breaks" => crate::docs::terms::term_breaks(w, arg),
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
        "plc.plug" => crate::plant::plcdraw::plug_selected(w, arg),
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
        "check.designations" => crate::check::checks::check_designations_cmd(w, arg),
        "proj.designations.apply" => crate::check::checks::designations_apply_cmd(w, arg),
        "check.standard" => crate::check::standard::check_standard_cmd(w, arg),
        "check.texts" => crate::check::checks::check_texts_cmd(w, arg),
        "check.pipes" => crate::check::checks::check_pipes_cmd(w),
        "sim.toggle" | "sim.reset" => crate::check::sim::command(w, id, arg),
        "out.svg" => crate::docs::revview::out_svg_cmd(w, arg),
        "out.revpdf" => crate::docs::revview::out_revpdf_cmd(w, arg),
        "mod.move" => match w.start_move() {
            Ok(m) => done(w, m, vec![]),
            Err(e) => failed(w, e),
        },
        "insert.net" => crate::draw::insert::insert_net(w, arg),
        "insert.kit" => crate::draw::insert::insert_kit(w, arg),
        "insert.macro" => crate::draw::insert::insert_macro(w, arg),
        "insert.date" => crate::draw::insert::insert_date(w, arg),
        "mod.swap" => crate::draw::insert::swap(w, arg),
        "mod.lock" => crate::draw::protect::protect(w, true),
        "mod.unlock" => crate::draw::protect::protect(w, false),
        "mod.unlock.page" => crate::draw::protect::unlock_page(w),
        "mod.protect" => crate::draw::protect::toggle(w),
        "proj.plant.new" => crate::plant::structure::plant_new_cmd(w, arg),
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
        "pr.assign" | "pr.medium" | "pr.arrow" | "pr.label" | "pr.link" => crate::plant::context::action(w, id, arg),
        "pr.chain" => crate::plant::chain::command(w, arg),
        _ => failed(w, format!("Befehl „{id}“ gibt es im Kern noch nicht.")),
    }
}

fn all_pages(w: &Workspace) -> Vec<i64> {
    w.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default()
}

/// Einheiten (Geräte, einzelne Objekte) mit ihren Verschiebungen ausführen; folgt Leitungen mit.
fn move_units(w: &mut Workspace, page: i64, moves: Vec<(Vec<usize>, f64, f64)>) -> usize {
    let mut moves = moves;
    let mut moved = 0;
    for k in 0..moves.len() {
        let (ids, dx, dy) = moves[k].clone();
        if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
            continue;
        }
        let map = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").move_with_wires(page, &ids, [dx, dy], &follow_route, true);
        moved += 1;
        // Nummern der übrigen Einheiten und der Auswahl nach dem Umbau der Leitungen nachführen
        for m in moves.iter_mut().skip(k + 1) {
            m.0 = m.0.iter().filter_map(|i| map.get(*i).copied().flatten()).collect();
        }
        w.selection = w.selection.iter().filter_map(|i| map.get(*i).copied().flatten()).collect();
    }
    moved
}

fn units_of(w: &mut Workspace, page: i64) -> Vec<msproject::arrange::Unit> {
    let items = w.page_items(page);
    let sel: BTreeSet<usize> = w.selection.iter().copied().collect();
    match w.session.as_ref().and_then(|s| s.doc(page)) {
        Some(d) => arrange_units(d, &items, &sel),
        None => vec![],
    }
}

fn align(w: &mut Workspace, a: Align, what: &str) -> CommandOut {
    let page = w.sel_page;
    let units = units_of(w, page);
    if units.len() < 2 {
        return failed(w, "Ausrichten: mindestens zwei Geräte oder Objekte wählen.");
    }
    let boxes: Vec<[f64; 4]> = units.iter().map(|u| u.b).collect();
    let plan = align_plan(&boxes, a);
    let moves = units.into_iter().zip(plan).map(|(u, (dx, dy))| (u.ids, dx, dy)).collect();
    w.checkpoint();
    let n = move_units(w, page, moves);
    w.touch(page);
    done(w, format!("{what}: {n} verschoben."), vec![page])
}

fn distribute(w: &mut Workspace, horizontal: bool) -> CommandOut {
    let page = w.sel_page;
    let units = units_of(w, page);
    if units.len() < 3 {
        return failed(w, "Verteilen: mindestens drei Geräte oder Objekte wählen.");
    }
    let boxes: Vec<[f64; 4]> = units.iter().map(|u| u.b).collect();
    let plan = distribute_plan(&boxes, horizontal);
    let moves = units.into_iter().zip(plan).map(|(u, (dx, dy))| (u.ids, dx, dy)).collect();
    w.checkpoint();
    let n = move_units(w, page, moves);
    w.touch(page);
    done(w, format!("Gleichmässig verteilt: {n} verschoben."), vec![page])
}

/// Auswahl aufs Raster: jede Einheit mit ihrer linken unteren Ecke.
fn to_grid(w: &mut Workspace) -> CommandOut {
    let page = w.sel_page;
    let units = units_of(w, page);
    if units.is_empty() {
        return failed(w, "Am Raster: Objekte wählen.");
    }
    let h = w.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).unwrap_or_default();
    let grid = if h.grid > 0.0 { h.grid } else { 10.0 };
    let moves = units
        .into_iter()
        .map(|u| {
            let x = h.zero[0] + ((u.b[0] - h.zero[0]) / grid).round() * grid;
            let y = h.zero[1] + ((u.b[1] - h.zero[1]) / grid).round() * grid;
            (u.ids, x - u.b[0], y - u.b[1])
        })
        .collect();
    w.checkpoint();
    let n = move_units(w, page, moves);
    w.touch(page);
    done(w, format!("Am Raster: {n} verschoben."), vec![page])
}

/// Was der Eigenschaften-Kopf zur Auswahl zeigt.
#[derive(Serialize, Default)]
pub struct Inspect {
    pub count: usize,
    pub page: i64,
    pub device: Option<DeviceInfo>,
    /// Abschnitte des Inspektors (nur von `inspector::inspect_full` gefüllt)
    pub detail: Option<crate::plant::inspector::InspectDetail>,
}

#[derive(Serialize)]
pub struct DeviceInfo {
    pub tag: String,
    pub handle: usize,
    pub parts: usize,
}

/// Erstes gewähltes Gerät (Gruppe mit Kennzeichenfeld) und sein Kennzeichen.
fn selected_device(w: &Workspace) -> Option<(i64, usize, usize, usize, String)> {
    let page = w.sel_page;
    let m = w.session.as_ref()?.model(page)?;
    for &i in &w.selection {
        if let Some(d) = m.device_of(i) {
            if let Some(t) = d.text(&kxmodel::Field::Tag) {
                return Some((page, d.first, d.last, t.obj, t.text.replace('\n', " ")));
            }
        }
    }
    None
}

pub fn inspect(w: &Workspace) -> Inspect {
    let device = selected_device(w).map(|(_, a, b, _, tag)| DeviceInfo { tag, handle: a, parts: b - a + 1 });
    Inspect { count: w.selection.len(), page: w.sel_page, device, detail: None }
}

/// `proj.tagrule` (Kennzeichnung): `pfad` = Kennzeichen aus Blatt, Kennbuchstabe und Pfad (`-101M2`, mehrere im Pfad
/// `-101X2.1`, `.2`), live nachgeführt, auch Klemmenleisten (eine Leiste je Pfad); `nummer` = fortlaufend wie bisher (die
/// Kennzeichen bleiben, wie sie sind); `muster=…` stellt das Muster ein (`{blatt}`, `{bk}`, `{pfad}`; leer = Standard).
/// Einschalten oder ein neues Muster benennt sofort um, ein Rückgängig-Schritt.
fn tag_rule(w: &mut Workspace, arg: &str) -> CommandOut {
    if let Some(p) = arg.trim().strip_prefix("muster=") {
        return tag_pattern(w, p.trim());
    }
    if let Some((k, v)) = arg.trim().split_once('=') {
        return tag_option(w, k.trim(), v.trim());
    }
    let want = match arg.trim().to_lowercase().as_str() {
        "pfad" | "nach pfad" | "path" => "pfad",
        "nummer" | "fortlaufend" | "" => "",
        other => return failed(w, format!("Regel „{other}“ unbekannt: pfad oder nummer.")),
    };
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if !crate::plant::io::ensure_kp(w) {
        return failed(w, "Kein Schema geöffnet.");
    }
    if w.tag_rule_on() == (want == "pfad") {
        return done(w, if want.is_empty() { "Kennzeichnung ist schon fortlaufend." } else { "Kennzeichnung ist schon nach Pfad." }, vec![]);
    }
    w.checkpoint();
    w.mark_side();
    if let Some(k) = w.kp.as_mut() {
        k.tag_rule = want.to_string();
    }
    // im Kopf wie EWF: bks (Blatt vorne, 101M2) oder kbs (M1012); aus = fortlaufend
    let mode = if want.is_empty() {
        "knn"
    } else if w.kp.as_ref().is_some_and(|k| k.tag_pattern.trim().starts_with("{bk}")) {
        "kbs"
    } else {
        "bks"
    };
    set_tag_mode_header(w, mode);
    let mut msg = if want.is_empty() { "Kennzeichnung fortlaufend: die Kennzeichen bleiben, wie sie sind.".to_string() } else { "Kennzeichnung nach Blatt und Pfad eingeschaltet.".to_string() };
    if want == "pfad" {
        if w.tags_frozen() {
            msg.push_str(" Ein Stand ist schon freigegeben: bestehende Kennzeichen bleiben, bis die Regel nach einer neuen Revision gilt.");
        } else if let Some(rep) = w.apply_tag_rule() {
            let shown: Vec<String> = rep.renamed.iter().take(3).map(|(a, b)| format!("{a} → {b}")).collect();
            msg = format!(
                "Kennzeichnung nach Blatt und Pfad: {} Kennzeichen umbenannt ({}{}), {} Klemmen neu nummeriert. Rückgängig mit Strg+Z.",
                rep.renamed.len(),
                shown.join(", "),
                if rep.renamed.len() > 3 { " …" } else { "" },
                rep.terminals
            );
        }
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.touch_all();
    let pages = all_pages(w);
    done(w, msg, pages)
}

/// `proj.tagrule muster=…`: Muster der Pfadregel setzen; läuft die Regel, gilt es sofort.
fn tag_pattern(w: &mut Workspace, pattern: &str) -> CommandOut {
    let std = msformat::session::pathtags::DEFAULT_PATTERN;
    let value = if pattern == std { "" } else { pattern };
    if !value.is_empty() {
        if let Err(e) = msformat::session::pathtags::check_pattern(value) {
            return failed(w, e);
        }
    }
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if !crate::plant::io::ensure_kp(w) {
        return failed(w, "Kein Schema geöffnet.");
    }
    if w.kp.as_ref().is_some_and(|k| k.tag_pattern == value) {
        return done(w, format!("Muster ist schon {}.", w.tag_pattern()), vec![]);
    }
    w.checkpoint();
    w.mark_side();
    if let Some(k) = w.kp.as_mut() {
        k.tag_pattern = value.to_string();
    }
    if w.tag_rule_on() {
        set_tag_mode_header(w, if value.starts_with("{bk}") { "kbs" } else { "bks" });
    }
    let example = msformat::session::pathtags::path_base(&w.tag_pattern(), "M", 101, 2);
    let mut msg = format!("Muster der Kennzeichnung nach Pfad: {} (Motor auf Blatt 101, Pfad 2: -{example}).", w.tag_pattern());
    if let Some(rep) = w.apply_tag_rule() {
        msg.push_str(&format!(" {} Kennzeichen umbenannt. Rückgängig mit Strg+Z.", rep.renamed.len()));
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.touch_all();
    let pages = all_pages(w);
    done(w, msg, pages)
}

/// Nummerierungsart im Kopf `bmk` setzen (erster Teil; Zusätze wie `_pre_upr` bleiben). `false`: nichts geändert.
pub(crate) fn set_tag_mode_header(w: &mut Workspace, mode: &str) -> bool {
    let Some(p) = w.session.as_mut().and_then(|s| s.project_mut()) else { return false };
    let cur = p.header("bmk").unwrap_or_else(|| "knn_pre_upr".into());
    let mut parts: Vec<&str> = cur.trim().split('_').collect();
    if parts.first() == Some(&mode) {
        return false;
    }
    if parts.is_empty() || parts[0].is_empty() {
        parts = vec!["knn", "pre", "upr"];
    }
    parts[0] = mode;
    let v = parts.join("_");
    if let Some(h) = p.main_mut().section_mut("HEADER") {
        h.set("bmk", &v);
    }
    p.mark_modified();
    true
}

/// `proj.tagrule index=stabil|neu`, `leisten=ganz|aufteilen`, `kabel=pfad|fortlaufend`: wie die Pfadregel arbeitet
/// (Projekt-Einstellungen). Läuft die Regel, gilt es sofort, ein Rückgängig-Schritt.
fn tag_option(w: &mut Workspace, key: &str, val: &str) -> CommandOut {
    let v = val.to_lowercase();
    let (field, on): (u8, bool) = match (key.to_lowercase().as_str(), v.as_str()) {
        ("index", "stabil" | "bleibt") => (0, false),
        ("index", "neu" | "lesereihenfolge" | "ordnen") => (0, true),
        ("leisten", "ganz" | "eine") => (1, false),
        ("leisten", "aufteilen" | "pfad") => (1, true),
        ("kabel", "pfad" | "nach pfad") => (2, false),
        ("kabel", "fortlaufend" | "nummer") => (2, true),
        _ => return failed(w, format!("„{key}={val}“ unbekannt: index=stabil|neu, leisten=ganz|aufteilen, kabel=pfad|fortlaufend.")),
    };
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if !crate::plant::io::ensure_kp(w) {
        return failed(w, "Kein Schema geöffnet.");
    }
    let cur = w.kp.as_ref().map(|k| [k.tag_reorder, k.tag_split_strips, k.tag_cables_serial][field as usize]).unwrap_or(false);
    if cur == on {
        return done(w, "Kennzeichnung: schon so eingestellt.", vec![]);
    }
    w.checkpoint();
    w.mark_side();
    if let Some(k) = w.kp.as_mut() {
        match field {
            0 => k.tag_reorder = on,
            1 => k.tag_split_strips = on,
            _ => k.tag_cables_serial = on,
        }
    }
    let what = match (field, on) {
        (0, false) => "Index stabil: passende Kennzeichen bleiben, neue bekommen den nächsten freien Index",
        (0, true) => "Index neu ordnen: je Pfad .1, .2 in Lesereihenfolge",
        (1, false) => "Klemmenleisten bleiben ganz",
        (1, true) => "abgesetzte Klemmen werden eine eigene Leiste",
        (_, false) => "Kabel nach Pfad",
        _ => "Kabel fortlaufend",
    };
    let mut msg = format!("Kennzeichnung: {what}.");
    if let Some(rep) = w.apply_tag_rule() {
        if !rep.renamed.is_empty() {
            msg.push_str(&format!(" {} Kennzeichen umbenannt. Rückgängig mit Strg+Z.", rep.renamed.len()));
        }
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.touch_all();
    let pages = all_pages(w);
    done(w, msg, pages)
}

fn set_tag(w: &mut Workspace, tag: &str) -> CommandOut {
    let tag = tag.trim().to_string();
    if tag.is_empty() {
        return failed(w, "Kennzeichen darf nicht leer sein.");
    }
    let Some((page, _, _, k, _)) = selected_device(w) else { return failed(w, "Kein Gerät gewählt.") };
    // mit der Pfadregel: ein von Hand gesetztes Kennzeichen bleibt (fixiert); „auto“ gibt es der Regel zurück
    if w.tag_rule_on() {
        let sym = w.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.device_of(k).and_then(|d| d.sym));
        let ken = sym.and_then(|s| msproject::xrefs::ken_of_sym(w.session.as_ref()?, s));
        if tag.eq_ignore_ascii_case("auto") {
            let Some(ken) = ken else { return failed(w, "Das Gerät hat kein Kennzeichen.") };
            w.checkpoint();
            w.mark_side();
            if let Some(kp) = w.kp.as_mut() {
                kp.fixed_tags.retain(|x| *x != ken);
            }
            let _ = crate::plant::io::save_kp(w);
            // ein kleiner Stand-Sprung, damit der Nachlauf die Regel gleich anwendet
            w.touch(page);
            return done(w, "Kennzeichen wieder automatisch (nach Pfad).", vec![page]);
        }
        w.checkpoint();
        w.mark_side();
        let tagtxt = if tag.starts_with(['-', '=', '+']) { tag.clone() } else { w.session.as_ref().expect("Schema offen").tag_text(&tag) };
        w.session.as_mut().expect("Schema offen").set_object_text(page, k, &tagtxt);
        // der Datensatz nach dem Setzen (das Gerät kann einem anderen Kennzeichen zugeordnet worden sein)
        let ken = sym.and_then(|s| msproject::xrefs::ken_of_sym(w.session.as_ref()?, s)).or(ken);
        if let (Some(ken), Some(kp)) = (ken, w.kp.as_mut()) {
            if !kp.fixed_tags.contains(&ken) {
                kp.fixed_tags.push(ken);
            }
        }
        let _ = crate::plant::io::save_kp(w);
        w.touch(page);
        return done(w, format!("Kennzeichen {tagtxt} (von Hand, bleibt fest; „auto“ gibt es der Pfadregel zurück)"), vec![page]);
    }
    let tag = if tag.starts_with(['-', '=', '+']) { tag } else { w.session.as_ref().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").tag_text(&tag) };
    w.checkpoint();
    w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_object_text(page, k, &tag);
    w.touch(page);
    done(w, format!("Kennzeichen {tag}"), vec![page])
}
