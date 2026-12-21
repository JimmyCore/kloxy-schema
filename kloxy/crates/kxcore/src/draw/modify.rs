//! Modify and arrange commands: turn, mirror, front/back, connect, tidy wires, tidy devices.
//! Each command is one undo step; if it does nothing the step is taken back.

use crate::commands::CommandOut;
use crate::out::{no, out};
use crate::workspace::{Document, Workspace};
use kxmodel::edit::{Edit, Turn};
use kxsdk::api::geom::same;
use kxsdk::api::wiring::autolayout::{connect_path, connect_units, plan_arrange_devices, plan_connections, route_selection, ConnUnit, ConnectIssue, End};
use kxsdk::api::wiring::linemode::LineMode;
use std::collections::BTreeSet;

type P = [f64; 2];

fn ok(w: &Workspace, message: impl Into<String>, page: i64) -> CommandOut {
    out(w, true, message, vec![page])
}

impl Document {
    fn grid_size(&self, page: i64) -> f64 {
        let (g, _) = self.grid_of(page);
        if g > 0.0 {
            g
        } else {
            10.0
        }
    }

    /// Connection points of the sheet, with whether something is already attached: pins of devices (attached when a
    /// wire or a second pin is in their net) and connection points (attached when a wire touches them).
    pub fn pin_marks(&self, page: i64) -> Vec<(P, bool)> {
        let (Some(m), Some(mut g)) = (self.model(page), self.wire_geometry(page)) else { return vec![] };
        g.build_nets();
        let mut v = Vec::new();
        for net in &g.nets {
            let connected = !net.wires.is_empty() || net.pins.len() > 1;
            v.extend(net.pins.iter().map(|p| (p.pt, connected)));
        }
        let segs = self.wire_segments(page);
        let on = |p: P, w: &[f64; 4]| {
            let (dx, dy) = (w[2] - w[0], w[3] - w[1]);
            let l2 = dx * dx + dy * dy;
            let t = if l2 < 1e-9 { 0.0 } else { (((p[0] - w[0]) * dx + (p[1] - w[1]) * dy) / l2).clamp(0.0, 1.0) };
            ((w[0] + t * dx - p[0]).powi(2) + (w[1] + t * dy - p[1]).powi(2)).sqrt() < 0.6
        };
        let texts = m.devices.iter().chain(&m.locked_devices).flat_map(|d| &d.texts).chain(&m.loose_texts);
        for pt in texts.filter(|t| t.field == kxmodel::Field::Point).filter_map(|t| t.at) {
            v.push((pt, segs.iter().any(|w| on(pt, w))));
        }
        v
    }
}

/// Turns (90° left, 90° right, 180°) and mirrors (left-right, top-bottom) the selection.
/// Symbols turn about their insertion point, free drawing objects about the middle of their frame.
pub fn transform(w: &mut Workspace, turn: Turn, what: &str) -> CommandOut {
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let sel = w.sel_ids();
    match w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, |sheet| Edit::Turn { sheet, ids: sel, turn })) {
        Err(e) => no(w, e.to_string()),
        Ok(done) if done.changed == 0 => no(w, "Die Auswahl lässt sich nicht so ändern."),
        Ok(done) => ok(w, format!("{what}: {} Objekte.", done.changed), page),
    }
}

/// The size in percent a device is drawn at by the company standard: the entry of the first role its symbol serves, 100
/// without one.
pub(crate) fn standard_size(w: &mut Workspace, symbol: &str) -> u32 {
    let scales = crate::base::settings::STANDARD_SYMBOL_SCALES.value();
    w.doc.book.roles_served_by(symbol).iter().find_map(|r| scales.get(&r.key).copied()).unwrap_or(100)
}

/// Draws the selected devices at another size. `arg` is a step in percent (50, 100, 150, 200), `standard` the size the
/// company standard gives the role of the symbol, none the next step the symbol offers. One undo step; a device that
/// cannot take the step refuses it for all.
pub fn scale(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let Some(m) = w.doc.model(page) else { return no(w, "Blatt nicht gefunden.") };
    let mut devices: Vec<kxmodel::Placement> = Vec::new();
    for id in w.sel_ids() {
        if let Some(d) = m.device_of(id).filter(|d| !devices.iter().any(|x| x.id == d.id)) {
            devices.push(d.clone());
        }
    }
    if devices.is_empty() {
        return no(w, "Die Auswahl hat kein Gerät.");
    }
    let wanted = match arg.map(str::trim).filter(|a| !a.is_empty()) {
        Some("standard") => None,
        Some(a) => match a.trim_end_matches('%').trim().parse::<u32>() {
            Ok(p) if kxmodel::scale::STEPS.contains(&p) => Some(Some(p)),
            _ => return no(w, format!("«{a}» ist keine Grösse. Möglich sind 50, 100, 150 und 200 %.")),
        },
        None => Some(None),
    };
    // a size for each device: the one asked for, the standard's, or the next step
    let sizes: Vec<(kxmodel::ElementId, u32)> = devices
        .iter()
        .filter_map(|d| {
            let percent = match wanted {
                Some(Some(p)) => p,
                Some(None) => {
                    let ends: Vec<P> = d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect();
                    kxmodel::scale::next_step(&kxmodel::scale::steps_placed(&ends, d.scale, kxmodel::scale::GRID), d.scale)?
                }
                None => standard_size(w, &d.symbol_name),
            };
            Some((d.symbol, percent)).filter(|_| percent != d.scale)
        })
        .collect();
    if sizes.is_empty() {
        return no(w, "Die Geräte haben diese Grösse schon.");
    }
    let done = w.doc.edit(page, |s| {
        for (device, percent) in &sizes {
            kxsdk::api::ops::apply(s, page, |sheet| Edit::Scale { sheet, device: *device, percent: *percent })?;
        }
        Ok(())
    });
    match done {
        Err(e) => no(w, e.to_string()),
        Ok(_) => {
            // select the devices again: undo and redo clear the selection
            let ids: Vec<kxmodel::ElementId> = sizes.iter().map(|(d, _)| *d).collect();
            w.select_ids(page, ids);
            let said = match (wanted, sizes.as_slice()) {
                (_, [(_, p)]) => format!("Grösse {p} %."),
                _ => format!("Grösse geändert: {} Geräte.", sizes.len()),
            };
            ok(w, said, page)
        }
    }
}

/// Brings the selection to the front or sends it to the back of the drawing order.
pub fn order(w: &mut Workspace, front: bool) -> CommandOut {
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let sel = w.sel_ids();
    // the ids stay, only the places in the drawing order change: the selection still holds
    if let Err(e) = w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, |sheet| Edit::Order { sheet, ids: sel, front })) {
        return no(w, e.to_string());
    }
    ok(w, if front { "Nach vorne gebracht." } else { "Nach hinten gestellt." }, page)
}

/// Connect: joins the selected things with the shortest wire in the current line mode.
pub fn connect(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let marks = w.doc.pin_marks(page);
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    let connected = |p: P| marks.iter().any(|(pt, c)| same(*pt, p) && *c);
    let units = w.doc.model(page).map(|m| connect_units(&m, &w.doc.appearances(page), &sel, &connected)).unwrap_or_default();
    let pairs = match plan_connections(&units) {
        Ok(p) => p,
        // no selection that fits a direct connection: show proposals (for the selected devices, else the whole sheet);
        // Enter draws them, Esc discards
        Err(issue) => {
            let (n, wo) = if w.view.selection().is_empty() {
                let page = if w.doc.model(w.view.page()).is_some() { w.view.page() } else { page };
                (w.propose_page(page), "auf dem Blatt")
            } else {
                w.propose_autoconnect(page);
                (w.auto_links().map(|(_, l)| l.len()).unwrap_or(0), "für die Auswahl")
            };
            if n > 0 {
                return crate::out::out(w, true, format!("Verbinden: {n} Verbindung(en) {wo} vorgeschlagen – Enter zieht sie, Esc verwirft."), vec![]);
            }
            return no(
                w,
                match issue {
                    ConnectIssue::Selection => "Verbinden: keine Verbindung in gerader Flucht gefunden. Für eine bestimmte Verbindung zwei Dinge wählen, etwa Leitung und Klemme oder zwei Geräte.",
                    ConnectIssue::NoFreePins => "Verbinden: keine freien Anschlüsse gefunden.",
                },
            );
        }
    };
    let mode = w.line_mode();
    let grid = w.doc.grid_size(page);
    let obstacles = if mode == LineMode::Auto {
        let items = w.doc.page_items(page);
        let mut obstacles = w.doc.model(page).map(|m| kxsdk::api::geom::device_frames(&m, &items)).unwrap_or_default();
        obstacles.extend(items.iter().filter(|it| matches!(&it.prim,kxmodel::draw::Prim::Text{text,..} if !text.trim().is_empty())).map(|it| kxsdk::api::geom::prim_bbox(&it.prim)));
        obstacles
    } else {
        vec![]
    };
    let paths: Vec<Vec<P>> = if mode == LineMode::Auto {
        let Some(sheet) = w.doc.model(page) else { return no(w, "Blatt fehlt.") };
        match route_selection(&sheet, &pairs, &obstacles, grid) {
            Ok(v) => v,
            Err(reason) => return no(w, reason),
        }
    } else {
        pairs.iter().map(|(a, b)| connect_path(mode, grid, *a, *b, &obstacles)).collect()
    };
    let pieces: Vec<(P, P)> = paths.iter().flat_map(|path| path.windows(2).filter(|seg| !same(seg[0], seg[1])).map(|seg| (seg[0], seg[1]))).collect();
    // the pieces come first, the junction dots after them
    let mut new = match w.doc.edit(page, |s| Ok(kxsdk::api::ops::add_wires(s, page, &pieces, None, true))) {
        Ok(done) => done.value,
        Err(e) => return no(w, e.to_string()),
    };
    new.truncate(pieces.len());
    w.select_ids(page, new);
    w.doc.touch(page);
    let n = paths.len();
    let mut m = if n == 1 { "Verbunden.".to_string() } else { format!("{n} Verbindungen gezogen.") };
    let left = free_pins_left(&units, &pairs);
    if left > 0 {
        m.push_str(&format!(" {left} freie Anschlüsse bleiben, «Alles anschliessen» schlägt sie vor."));
    }
    ok(w, m, page)
}

/// Free pins of the selected devices that the new connections did not use.
fn free_pins_left(units: &[ConnUnit], pairs: &[(End, End)]) -> usize {
    let used = |p: &P| pairs.iter().any(|(a, b)| same(a.p, *p) || same(b.p, *p));
    units.iter().map(|u| if let ConnUnit::Device { free, .. } = u { free.iter().filter(|p| !used(p)).count() } else { 0 }).sum()
}

/// Tidy wires: the selected wires, else all wires of the sheet.
pub fn tidy_wires(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let locked = w.doc.locked_set(page);
    let Some(m) = w.doc.model(page) else { return no(w, "Leitungen ordnen: das Blatt gibt es nicht.") };
    let mut lines: Vec<kxmodel::ElementId> = w.sel_ids().into_iter().filter(|i| m.is_line(*i)).collect();
    // locked wires stay as they are; without a selection only the real wires of the sheet count
    if lines.is_empty() && !locked.is_empty() {
        lines = m.nets.iter().filter(|n| !n.pins.is_empty()).flat_map(|n| n.wires.iter().copied()).collect();
    }
    lines.retain(|i| !locked.contains(i));
    let scope = if lines.is_empty() && locked.is_empty() { None } else { Some(lines.as_slice()) };
    let tol = (w.doc.grid_size(page) * 0.8).max(4.0);
    let done = w.doc.edit(page, |s| {
        let sheet = s.open_sheet(page).ok_or(kxmodel::edit::EditError::Refused(format!("Blatt {page} gibt es nicht.")))?;
        kxmodel::tidy::tidy_wires(s, sheet, scope, tol)
    });
    let r = match done {
        Ok(e) if e.value.total() == 0 => return no(w, "Leitungen ordnen: alles schon sauber."),
        Ok(e) => e.value,
        Err(e) => return no(w, format!("Leitungen ordnen: {e}")),
    };
    w.view.clear_selection();
    w.doc.touch(page);
    let mut parts = Vec::new();
    if r.straightened > 0 {
        parts.push(format!("{} gerade gerichtet", r.straightened));
    }
    if r.merged > 0 {
        parts.push(format!("{} zusammengefügt", r.merged));
    }
    if r.removed > 0 {
        parts.push(format!("{} doppelt oder leer entfernt", r.removed));
    }
    if r.dots_removed + r.dots_added > 0 {
        parts.push(format!("Verbindungspunkte −{} / +{}", r.dots_removed, r.dots_added));
    }
    ok(w, format!("Leitungen geordnet: {}.", parts.join(", ")), page)
}

/// Tidy devices: onto the grid, align nearly equal rows; wires follow.
pub fn arrange_devices(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    let Some(m) = w.doc.model(page) else { return no(w, "Geräte ordnen: keine Geräte auf dem Blatt.") };
    let Some(plan) = plan_arrange_devices(&m, &w.doc.appearances(page), &sel) else {
        return no(w, "Geräte ordnen: keine Geräte auf dem Blatt.");
    };
    let (mut moves, from_sel) = (plan.moves, plan.from_selection);
    // locked devices stay where they are
    let locked = w.doc.locked_set(page);
    moves.retain(|m| !locked.contains(&m.0));
    if moves.is_empty() {
        return no(w, "Geräte ordnen: liegt schon sauber.");
    }
    // the ids of the devices stay, even when wires before them are laid again
    let units: Vec<(Vec<kxmodel::ElementId>, P)> = moves.iter().filter_map(|(dev, d)| m.device_of(*dev).map(|x| (x.members.clone(), *d))).collect();
    let n = match w.doc.move_units(page, &units) {
        Ok(n) => n,
        Err(e) => return no(w, e.to_string()),
    };
    w.view.clear_selection();
    w.doc.touch(page);
    ok(w, format!("Geräte geordnet: {n} verschoben{}.", if from_sel { " (Auswahl)" } else { "" }), page)
}
