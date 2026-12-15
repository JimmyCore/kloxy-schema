//! Terminals, cables and project numbering as commands (the domain logic is in `kxewf::session`). Every change is one
//! undo step; a command that changes nothing takes its step away again. Parameters come as text in `arg`:
//! `key=value` separated by `;` (keys per function), defaults as in the old dialog.

use crate::base::args::{get, norm_tag, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxewf::session::nets::Severity;
use kxmodel::edit::{EditError, Schematic};
use kxmodel::wirelist::{CableCore, Numbering};
use kxsdk::plant::numbering::{self, Numbered};
use std::collections::HashMap;

/// Common flow on the EWF session: undo point, change, roll back on error, take the point away when nothing changed.
fn run_change(w: &mut Workspace, nothing: &str, f: impl FnOnce(&mut Workspace) -> std::io::Result<(usize, String)>) -> CommandOut {
    if w.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    w.doc.checkpoint();
    match f(w) {
        Ok((0, _)) => {
            w.doc.drop_checkpoint();
            out(w, true, nothing, vec![])
        }
        Ok((_, msg)) => {
            w.doc.touch_all();
            let ch = w.doc.page_nums();
            out(w, true, msg, ch)
        }
        Err(e) => {
            w.rollback();
            out(w, false, format!("Fehlgeschlagen: {e}"), vec![])
        }
    }
}

/// Common flow on either store: the change is one undo step, none when it changed nothing. `f` gives the number of changes
/// and the message for them.
fn run_edit(w: &mut Workspace, nothing: &str, f: impl FnOnce(&mut dyn Schematic) -> Result<(usize, String), EditError>) -> CommandOut {
    if w.doc.session.as_ref().is_some_and(|s| s.project().is_none()) {
        return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    let Some(page) = w.doc.page_nums().first().copied() else { return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]) };
    match w.doc.edit(page, f) {
        Ok(e) if e.value.0 == 0 && e.changed == 0 => out(w, true, nothing, vec![]),
        Ok(e) => {
            w.doc.touch_all();
            let ch = w.doc.page_nums();
            out(w, true, e.value.1, ch)
        }
        Err(e) => out(w, false, format!("Fehlgeschlagen: {e}"), vec![]),
    }
}

// ------------------------------------------------------------------ numbering

fn number_family(w: &mut Workspace, arg: Option<&str>, what: Numbered, title: &str, strip_word: &str) -> CommandOut {
    let args = parse_args(arg);
    // `leiste=-X1`, `kabel=-W1` or a single part without key (number = start, else the strip); all = empty, `*`
    let mut strip_txt = get(&args, &["leiste", "kabel", "strip", "auswahl"]).map(str::to_string);
    let mut start_txt = get(&args, &["start", "startnummer", "von"]).map(str::to_string);
    for (k, v) in &args {
        if k.is_empty() {
            if v.parse::<i64>().is_ok() && start_txt.is_none() {
                start_txt = Some(v.clone());
            } else if strip_txt.is_none() {
                strip_txt = Some(v.clone());
            }
        }
    }
    let start = match start_txt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => 1,
        Some(s) => match s.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Startnummer „{s}“ ist keine Zahl."), vec![]),
        },
    };
    let only_num = get(&args, &["nur", "nurnummern", "only"]).map(yes).unwrap_or(true);
    let reserve = get(&args, &["reserve", "reservesymbol"]).unwrap_or("").to_string();
    let list = numbering::strips(&w.doc.devices(), what);
    let ken = match strip_txt.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "*" && !s.eq_ignore_ascii_case("alle")) {
        None => None,
        Some(t) => match list.iter().find(|(_, x)| norm_tag(x) == norm_tag(t)) {
            Some((k, _)) => Some(*k),
            None => {
                let names: Vec<&str> = list.iter().map(|(_, x)| x.trim()).collect();
                return out(w, false, format!("{strip_word} „{t}“ gibt es nicht. Vorhanden: {}.", if names.is_empty() { "keine".to_string() } else { names.join(", ") }), vec![]);
            }
        },
    };
    let scope = match ken {
        Some(k) => list.iter().find(|(i, _)| *i == k).map(|(_, x)| x.trim().to_string()).unwrap_or_default(),
        None => "alle".to_string(),
    };
    run_edit(w, &format!("{title}: nichts zu ändern ({scope}, ab {start})."), |s| {
        let n = numbering::number(s, what, ken, start, only_num, &reserve)?;
        Ok((n, format!("{n} Anschlüsse neu nummeriert ({scope}, ab {start}).")))
    })
}

/// `term.number` (Leiste nummerieren): numbers the terminals of one strip or of all strips from top to bottom, left to
/// right. `arg`: `leiste=-X1;start=1;nur=ja;reserve=R` (all optional; without a strip all strips; `nur=ja` keeps N,
/// PE …; names equal to `reserve` are counted and kept). Short form: `-X1;5`.
pub fn term_number(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    number_family(w, arg, Numbered::Terminals, "Klemmen nummerieren", "Klemmenleiste")
}

/// `cable.number` (Kabel nummerieren): like `term_number`, for the cores of cables. `arg`: `kabel=-W1;start=1;nur=ja;reserve=`.
pub fn cable_number(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    number_family(w, arg, Numbered::Cores, "Kabel nummerieren", "Kabel")
}

/// `proj.number` (Nummerieren): renumbers all switching devices per letter (-K1, -K2 …), in the order page → path →
/// top to bottom. Terminals, cables and breaks stay. No argument. As the old program warned: in existing plants the
/// labels on site no longer match afterwards (one undo step).
pub fn proj_number(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    // the rule would name the devices by path again after the step
    if w.doc.tag_rule_live() {
        return out(w, true, "Die Kennzeichen folgen der Pfadregel: zum fortlaufenden Nummerieren die Kennzeichnung erst auf «nummer» stellen.", vec![]);
    }
    let per_plant = w.doc.tags_per_plant();
    run_edit(w, "Alle Kennzeichen sind schon fortlaufend nummeriert.", |s| {
        let n = numbering::renumber_tags(s, per_plant)?;
        Ok((n, format!("{n} Kennzeichen neu nummeriert.")))
    })
}

// ------------------------------------------------------------------ terminal plan, breaks, company standard

/// `term.plan` (Klemmenplan aufbauen): determines the inner/outer targets and cable cores of all terminals from the
/// wiring, then updates the list pages. No argument.
pub fn term_plan(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return term_plan_kloxy(w);
    }
    run_change(w, "Klemmenplan ist schon aktuell.", |w| {
        let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let n = s.rebuild_terminal_plan()?;
        let l = s.refresh_lists()?;
        Ok((n + l, format!("Klemmenplan neu aufgebaut: {n} Klemmen geändert{}.", if l > 0 { format!(", {l} Listen nachgezogen") } else { String::new() })))
    })
}

/// `term.plan` on a kloxy schematic: the terminal plan is not kept apart from the wiring (the lists read it from there),
/// so it is always current. What EWF keeps of it is rebuilt when the project is written back to EWF.
fn term_plan_kloxy(w: &mut Workspace) -> CommandOut {
    if !w.doc.has_project() {
        return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    if !w.twin_plan_due() {
        return out(w, true, "Klemmenplan ist schon aktuell.", vec![]);
    }
    out(w, true, "Klemmenplan wird beim Speichern ins EWF-Schema neu aufgebaut.", vec![])
}

/// `term.breaks` (Abbruchstellen): assigns the references of the breaks (counterparts of the same potential) anew. No argument.
pub fn term_breaks(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    run_edit(w, "Die Verweise der Abbruchstellen stimmen schon.", |s| {
        let n = numbering::link_breaks(s)?;
        Ok((n, if n == 0 { "Verweise der Abbruchstellen aufgefrischt.".to_string() } else { format!("{n} Abbruchstellen-Verweise geändert.") }))
    })
}

/// A terminal to redraw: page, the terminal, how the message names it, the symbol it gets.
type Restyle = (i64, kxmodel::ElementId, String, std::rc::Rc<kxewf::library::SymbolFile>);

/// Terminal roles of the company standard for the following terminals of a strip.
const FOLLOWING_ROLES: [&str; 5] = ["klemme.folgende", "klemme.n", "klemme.pe", "klemme.trenn", "klemme.sicherung"];

/// Terminals of all pages that are not drawn with a terminal symbol of the company standard, each with the symbol of
/// its role (`kxsdk::symbols::roles::terminal_role`).
fn foreign_terminals(w: &mut Workspace) -> std::io::Result<Vec<Restyle>> {
    let first_id = w.doc.book.role("klemme.erste").map(|i| i.id.to_uppercase());
    let following_ids: Vec<String> = FOLLOWING_ROLES.iter().filter_map(|r| w.doc.book.role(r).map(|i| i.id.to_uppercase())).collect();
    let pages = w.doc.page_nums();
    if let Some(s) = w.doc.session.as_mut() {
        for page in &pages {
            s.ensure_loaded(*page)?;
        }
    }
    let devs = w.doc.devices();
    // (placement, page, first of its strip, library symbol, terminal kind, terminal name, tag of the strip)
    let found: Vec<(kxmodel::PlacementId, i64, bool, String, kxmodel::TerminalKind, String, String)> = devs
        .placements()
        .iter()
        .filter(|p| p.class == kxmodel::Class::Terminal)
        .map(|p| {
            let tag = devs.device_of(p.id).map(|d| d.tag.clone()).unwrap_or_default();
            let kind = p.terminal.map(|k| k.value).unwrap_or_default();
            (p.id, p.page, p.role == kxmodel::Role::Main, p.symbol.clone(), kind, p.pins.first().cloned().unwrap_or_default(), tag)
        })
        .collect();
    let mut wanted: HashMap<&'static str, Option<(String, std::rc::Rc<kxewf::library::SymbolFile>)>> = HashMap::new();
    let mut out = Vec::new();
    for (placement, page, first, symbol, kind, number, tag) in found {
        // already a terminal of the standard (a PE terminal numbered 4 stays the PE terminal)
        let have = symbol.trim().to_uppercase();
        if (first && first_id.as_deref() == Some(have.as_str())) || (!first && following_ids.contains(&have)) {
            continue;
        }
        let mut role = kxsdk::symbols::roles::terminal_role(first, &symbol, kind);
        if !wanted.contains_key(role) {
            let sym = w.doc.book.role(role).and_then(|i| w.doc.book.symbol(&i.path).map(|f| (i.id, f)));
            wanted.insert(role, sym);
        }
        // no symbol for N or a special terminal: the following one
        if wanted[role].is_none() && role != "klemme.erste" && role != "klemme.folgende" {
            role = "klemme.folgende";
            if !wanted.contains_key(role) {
                let sym = w.doc.book.role(role).and_then(|i| w.doc.book.symbol(&i.path).map(|f| (i.id, f)));
                wanted.insert(role, sym);
            }
        }
        let Some((want, file)) = &wanted[role] else { continue };
        if want.eq_ignore_ascii_case(symbol.trim()) {
            continue;
        }
        let Some(id) = w.doc.model(page).and_then(|m| m.placement(placement).map(|d| d.symbol)) else { continue };
        let label = if tag.trim().is_empty() { format!("Klemme {number}") } else { format!("-{} {number}", tag.trim()) };
        out.push((page, id, format!("{label} (Blatt {page})"), file.clone()));
    }
    Ok(out)
}

/// `term.standard` (Klemmen auf Firmenstandard): draws the terminals of all pages with the company standard's
/// terminal symbols (first of a strip, following, N, PE, disconnect, fuse). Strip, number, tag and wires stay; a
/// terminal whose new symbol has its pin elsewhere stays as it is and is named in the message. No argument.
pub fn term_standard(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    let todo = match foreign_terminals(w) {
        Ok(t) => t,
        Err(e) => return out(w, false, format!("Fehlgeschlagen: {e}"), vec![]),
    };
    run_edit(w, "Alle Klemmen sind schon im Firmenstandard gezeichnet.", |s| {
        let mut done = 0;
        let mut kept: Vec<String> = Vec::new();
        for (page, device, label, sym) in &todo {
            match kxsdk::ops::apply(s, *page, |sheet| kxmodel::edit::Edit::Redraw { sheet, device: *device, symbol: kxsdk::ops::symbol(sym) }) {
                Ok(_) => done += 1,
                Err(e) => kept.push(format!("{label}: {e}")),
            }
        }
        let tail = match kept.len() {
            0 => String::new(),
            n => format!(" {n} unverändert: {}{}", kept.iter().take(3).cloned().collect::<Vec<_>>().join("; "), if n > 3 { " …" } else { "" }),
        };
        Ok((done, format!("{done} Klemmen auf den Firmenstandard umgestellt.{tail}")))
    })
}

// ------------------------------------------------------------------ cables, wire numbers

/// All cable cores of the project with colour, from/to and potential (colours set by hand in the sidecar count).
pub fn cable_cores(w: &mut Workspace) -> Vec<CableCore> {
    let ov = w.doc.core_overrides();
    w.doc.cable_cores(&ov)
}

/// `cable.cable` (Kabel): cable overview as a message (changes nothing): type, cross-section and core count per
/// cable. The core list itself (cable, type, cross-section, core, colour, from, to, potential, page) comes from
/// `cable_cores`; the UI shows it as a table. `arg`: optional filter text (cable name, type, from/to).
pub fn cable_cable(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.has_project() {
        return out(w, false, "Die Kabelliste braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    let q = arg.unwrap_or("").trim().to_lowercase();
    let cores: Vec<CableCore> = cable_cores(w).into_iter().filter(|c| q.is_empty() || format!("{} {} {} {} {}", c.cable, c.typ, c.from, c.to, c.color).to_lowercase().contains(&q)).collect();
    if cores.is_empty() {
        return out(w, true, if q.is_empty() { "Keine Kabel im Projekt." } else { "Keine Kabeladern zum Filter." }, vec![]);
    }
    let mut cables: Vec<(String, String, String, usize, bool)> = Vec::new(); // cable, type, cross-section, cores, all cores connected
    for c in &cores {
        let done = !c.from.is_empty() && !c.to.is_empty();
        match cables.iter_mut().find(|k| k.0 == c.cable) {
            Some(k) => {
                k.3 += 1;
                k.4 &= done;
            }
            None => cables.push((c.cable.clone(), c.typ.clone(), c.section.clone(), 1, done)),
        }
    }
    let open = cables.iter().filter(|k| !k.4).count();
    let list: Vec<String> = cables
        .iter()
        .take(8)
        .map(|(n, t, s, k, _)| {
            let extra: Vec<&str> = [t.as_str(), s.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
            format!("{n} ({k} Adern{}{})", if extra.is_empty() { "" } else { ", " }, extra.join(" "))
        })
        .collect();
    let more = if cables.len() > 8 { format!(" … und {} weitere", cables.len() - 8) } else { String::new() };
    let tail = if open > 0 { format!(" {open} Kabel mit Adern ohne beide Enden.") } else { String::new() };
    out(w, true, format!("{} Kabel, {} Adern: {}{more}{tail}", cables.len(), cores.len(), list.join("; ")), vec![])
}

/// `cable.wirenums` (Leiternummern): writes numbers as blue texts (size 7) next to the wires, one per wire and page;
/// old numbers are replaced. `arg`: `setzen` (default) or `entfernen`, plus `vorsatz=W;start=1;namen=ja`
/// (`namen=ja`: potentials like L1, N, PE keep their name). Missing values come from the project settings (sidecar),
/// else no prefix, start 1. The chosen settings are kept in the sidecar.
pub fn cable_wirenums(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let remove = args.iter().any(|(k, v)| k.is_empty() && matches!(v.to_lowercase().as_str(), "entfernen" | "löschen" | "loeschen" | "remove"))
        || get(&args, &["aktion"]).map(|v| v.to_lowercase().starts_with("entf")).unwrap_or(false);
    let base = match w.doc.kp.as_ref().map(|k| &k.numbering) {
        Some(n) if n.start > 0 => Numbering { prefix: n.prefix.clone(), start: n.start, keep_names: !n.no_names },
        _ => Numbering::default(),
    };
    let prefix = get(&args, &["vorsatz", "prefix"]).map(str::to_string).unwrap_or(base.prefix);
    let start = match get(&args, &["start", "erste"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => base.start,
        Some(s) => match s.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Erste Nummer „{s}“ ist keine Zahl."), vec![]),
        },
    };
    let keep_names = get(&args, &["namen", "benannte", "keep"]).map(yes).unwrap_or(base.keep_names);
    let num = Numbering { prefix, start, keep_names };
    if !remove {
        if let Some(kp) = w.doc.kp.as_mut() {
            kp.numbering = kxsdk::project::sidecar::NumberingCfg { prefix: num.prefix.clone(), start: num.start, no_names: !num.keep_names };
        }
        crate::docs::projdata::sidecar_changed(&w.doc);
    }
    let nothing = if remove { "Es gibt keine Leiternummern zu entfernen." } else { "Keine Leitung bekam eine Nummer." };
    if w.doc.session.is_none() {
        return wire_numbers_in_kloxy(w, &num, remove, nothing);
    }
    run_change(w, nothing, |w| {
        let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let n = if remove { s.remove_wire_numbers()? } else { s.place_wire_numbers(&num)? };
        Ok((n, if remove { format!("{n} Leiternummern entfernt.") } else { format!("{n} Leiternummern gesetzt (Vorsatz „{}“, ab {}).", num.prefix, num.start) }))
    })
}

/// The wire numbers of a kloxy project: the old ones (blue, size 7, free texts) go, the new ones are written next to the
/// wires, in one step.
fn wire_numbers_in_kloxy(w: &mut Workspace, num: &Numbering, remove: bool, nothing: &str) -> CommandOut {
    use kxmodel::edit::{Edit, Look, Rgb};
    use kxmodel::wirelist::{wire_number_places, WIRE_NUMBER_COLOR, WIRE_NUMBER_SIZE};
    let color = Rgb(WIRE_NUMBER_COLOR[0], WIRE_NUMBER_COLOR[1], WIRE_NUMBER_COLOR[2]);
    let places = if remove {
        Vec::new()
    } else {
        match w.doc.potentials() {
            Ok(pot) => wire_number_places(&pot, num),
            Err(e) => return out(w, false, e, vec![]),
        }
    };
    let mut old: Vec<(i64, Vec<kxmodel::ElementId>)> = Vec::new();
    for page in w.doc.page_nums() {
        let (Some(m), looks) = (w.doc.model(page), w.doc.appearances(page)) else { continue };
        let ids: Vec<kxmodel::ElementId> = m
            .texts
            .iter()
            .filter(|t| t.placement.is_none() && looks.get(&t.id).and_then(|a| a.text.as_ref()).is_some_and(|l| l.color == color && (l.size - WIRE_NUMBER_SIZE).abs() < 0.01))
            .map(|t| t.id)
            .collect();
        if !ids.is_empty() {
            old.push((page, ids));
        }
    }
    let Some(first) = w.doc.page_nums().first().copied() else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
    let removed: usize = old.iter().map(|o| o.1.len()).sum();
    let done = w.doc.edit(first, |s| {
        for (page, ids) in &old {
            kxsdk::ops::delete(s, *page, ids)?;
        }
        for (page, at, label) in &places {
            let new = kxsdk::ops::apply(s, *page, |sheet| Edit::AddText { sheet, at: *at, text: label.clone(), size: WIRE_NUMBER_SIZE })?.new;
            kxsdk::ops::apply(s, *page, |sheet| Edit::Restyle { sheet, ids: new.clone(), look: Look::TextColor(color) })?;
        }
        Ok(())
    });
    match done {
        Ok(e) if e.changed == 0 => out(w, true, nothing, vec![]),
        Ok(_) => {
            w.doc.touch_all();
            let ch = w.doc.page_nums();
            let msg = if remove { format!("{removed} Leiternummern entfernt.") } else { format!("{} Leiternummern gesetzt (Vorsatz „{}“, ab {}).", places.len(), num.prefix, num.start) };
            out(w, true, msg, ch)
        }
        Err(e) => out(w, false, format!("Fehlgeschlagen: {e}"), vec![]),
    }
}

// ------------------------------------------------------------------ refresh, check

/// `sheet.refresh` (Aktualisieren): recomputes fields (title block …), cross references, contact mirrors, break
/// numbers and list pages. No argument.
pub fn sheet_refresh(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    w.sync_field_data();
    if w.doc.session.is_none() {
        return refresh_kloxy(w);
    }
    run_change(w, "Alles ist schon aktuell.", |w| {
        let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let a = s.update_fields()?;
        let r = s.refresh_cross_refs()?;
        let m = s.refresh_contact_mirror()?;
        let q = s.renumber_que()?;
        let l = s.refresh_lists()?;
        let n = a + r + m + q + l;
        Ok((n, format!("{a} Felder, {} Verweise und {l} Listen aktualisiert.", r + m + q)))
    })
}

/// `sheet.refresh` on a kloxy schematic: form fields, cross reference texts of the break points and contact mirrors. A
/// kloxy schematic has no list objects and no slot numbers of its own, so those parts of the EWF command do not exist.
fn refresh_kloxy(w: &mut Workspace) -> CommandOut {
    let Some(page) = w.doc.page_nums().first().copied() else { return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]) };
    match w.doc.edit_kloxy(page, false, |k| k.refresh_texts()) {
        Ok(e) if e.value == kxkxp::store::Refreshed::default() => out(w, true, "Alles ist schon aktuell.", vec![]),
        Ok(e) => {
            let ch = w.doc.page_nums();
            out(w, true, format!("{} Felder, {} Verweise und 0 Listen aktualisiert.", e.value.fields, e.value.references), ch)
        }
        Err(e) => out(w, false, format!("Fehlgeschlagen: {e}"), vec![]),
    }
}

/// `check.connections` (Verbindungen prüfen): checks all pages (open wire ends, branches without junction, bridged
/// contacts, overlapping wires, breaks without counterpart, unconnected pins). Changes nothing; the result is a
/// message (counts and the first findings). The full list with places comes from `Workspace::problems`.
pub fn check_connections(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let found = match w.doc.connection_findings() {
        Ok(f) => f,
        Err(e) => return out(w, false, e, vec![]),
    };
    let count = |sev: Severity| found.iter().filter(|f| f.severity == sev).count();
    let (e, wa, i) = (count(Severity::Error), count(Severity::Warning), count(Severity::Info));
    if found.is_empty() {
        return out(w, true, "Verbindungen geprüft: keine Befunde.", vec![]);
    }
    let first: Vec<String> = found.iter().filter(|f| f.severity != Severity::Info).take(3).map(|f| format!("Blatt {}: {}", f.page, f.text)).collect();
    let tail = if first.is_empty() { String::new() } else { format!(": {}", first.join("; ")) };
    out(w, true, format!("Verbindungen geprüft: {e} Fehler, {wa} Warnungen, {i} Hinweise{tail}"), vec![])
}
