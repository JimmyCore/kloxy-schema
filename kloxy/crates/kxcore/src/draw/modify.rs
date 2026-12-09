//! Ändern und Ordnen als Befehle: Drehen, Spiegeln, Vorne/Hinten, Verbinden, Leitungen ordnen, Geräte ordnen.
//! Jeder Befehl ist ein Rückgängig-Schritt. Bewirkt er nichts, wird der Schritt wieder weggenommen.

use crate::commands::CommandOut;
use crate::out::{no, out};
use crate::workspace::{Document, Workspace};
use kxewf::session::default_line_style;
use kxmodel::edit::{Edit, Turn};
use kxsdk::geom::same;
use kxsdk::wiring::autolayout::{connect_path, connect_units, plan_arrange_devices, plan_connections, ConnectIssue};
use kxsdk::wiring::linemode::LineMode;
use std::collections::BTreeSet;

type P = [f64; 2];

fn ok(w: &Workspace, message: impl Into<String>, page: i64) -> CommandOut {
    out(w, true, message, vec![page])
}

impl Document {
    fn grid_size(&self, page: i64) -> f64 {
        let g = self.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header().grid).unwrap_or(0.0);
        if g > 0.0 {
            g
        } else {
            10.0
        }
    }

    /// Anschlusspunkte des Blatts mit der Angabe, ob schon etwas daran hängt.
    pub fn pin_marks(&self, page: i64) -> Vec<(P, bool)> {
        let mut v = Vec::new();
        let Some(s) = self.session.as_ref() else { return v };
        if let Some(doc) = s.doc(page) {
            let g = kxewf::session::nets::page_graph(doc);
            for net in &g.nets {
                let connected = !net.wires.is_empty() || net.pins.len() > 1;
                for p in &net.pins {
                    v.push((p.pt, connected));
                }
            }
        }
        let segs = s.wire_segments(page);
        let on = |p: P, w: &[f64; 4]| {
            let (dx, dy) = (w[2] - w[0], w[3] - w[1]);
            let l2 = dx * dx + dy * dy;
            let t = if l2 < 1e-9 { 0.0 } else { (((p[0] - w[0]) * dx + (p[1] - w[1]) * dy) / l2).clamp(0.0, 1.0) };
            ((w[0] + t * dx - p[0]).powi(2) + (w[1] + t * dy - p[1]).powi(2)).sqrt() < 0.6
        };
        for (pt, _) in s.port_points(page) {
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
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let tx = s.begin();
    let done = kxsdk::ops::apply(s, page, |sheet| Edit::Turn { sheet, ids: sel, turn });
    let n = tx.page_ops(s, page).len();
    if let Err(e) = done {
        w.doc.drop_checkpoint();
        return no(w, e.to_string());
    }
    if n == 0 {
        w.doc.drop_checkpoint();
        return no(w, "Die Auswahl lässt sich nicht so ändern.");
    }
    w.doc.touch(page);
    ok(w, format!("{what}: {n} Objekte."), page)
}

/// Brings the selection to the front or sends it to the back of the drawing order.
pub fn order(w: &mut Workspace, front: bool) -> CommandOut {
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let sel = w.sel_ids();
    w.doc.checkpoint();
    // the ids stay, only the places in the drawing order change: the selection still holds
    let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    if let Err(e) = kxsdk::ops::apply(s, page, |sheet| Edit::Order { sheet, ids: sel, front }) {
        w.doc.drop_checkpoint();
        return no(w, e.to_string());
    }
    w.doc.touch(page);
    ok(w, if front { "Nach vorne gebracht." } else { "Nach hinten gestellt." }, page)
}

/// Verbinden: die gewählten Dinge mit der kürzesten Leitung im aktuellen Linienmodus.
pub fn connect(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let marks = w.doc.pin_marks(page);
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    let connected = |p: P| marks.iter().any(|(pt, c)| same(*pt, p) && *c);
    let units = w.doc.session.as_ref().map(|s| connect_units(s, page, &sel, &connected)).unwrap_or_default();
    let pairs = match plan_connections(&units) {
        Ok(p) => p,
        // keine passende Auswahl für ein direktes Verbinden: Vorschläge zeigen (für die gewählten Geräte, sonst das ganze Blatt);
        // Enter zieht sie, Esc verwirft
        Err(issue) => {
            let (n, wo) = if w.view.selection().is_empty() {
                let page = if w.doc.session.as_ref().and_then(|s| s.doc(w.view.page())).is_some() { w.view.page() } else { page };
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
        w.doc.session.as_ref().and_then(|s| s.model(page)).map(|m| kxsdk::geom::device_frames(&m, &items)).unwrap_or_default()
    } else {
        vec![]
    };
    let paths: Vec<Vec<P>> = pairs.iter().map(|(a, b)| connect_path(mode, grid, *a, *b, &obstacles)).collect();
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let mut new = Vec::new();
    for path in &paths {
        for seg in path.windows(2) {
            if !same(seg[0], seg[1]) {
                new.extend(s.add_line(page, seg[0], seg[1], &default_line_style()));
            }
        }
    }
    s.auto_junctions(page, &new);
    w.select_ids(page, new);
    w.doc.touch(page);
    let n = paths.len();
    let m = if n == 1 { "Verbunden.".to_string() } else { format!("{n} Verbindungen gezogen.") };
    ok(w, m, page)
}

/// Leitungen ordnen: die gewählten Leitungen, sonst alle Leitungen des Blatts.
pub fn tidy_wires(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let locked = w.doc.locked_set(page);
    let mut lines: Vec<kxmodel::ElementId> = {
        let m = w.doc.session.as_ref().and_then(|s| s.model(page));
        m.map(|m| w.sel_ids().into_iter().filter(|i| m.is_line(*i)).collect()).unwrap_or_default()
    };
    // gesperrte Leitungen bleiben, wie sie sind; ohne Auswahl gelten nur die echten Leitungen des Blatts
    if lines.is_empty() && !locked.is_empty() {
        lines = w
            .doc
            .session
            .as_ref()
            .and_then(|s| s.doc(page))
            .map(|d| kxewf::session::nets::page_graph(d).nets.iter().filter(|n| !n.pins.is_empty()).flat_map(|n| n.wires.iter().copied()).collect())
            .unwrap_or_default();
    }
    lines.retain(|i| !locked.contains(i));
    let scope = if lines.is_empty() && locked.is_empty() { None } else { Some(lines.as_slice()) };
    let tol = (w.doc.grid_size(page) * 0.8).max(4.0);
    w.doc.checkpoint();
    let r = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").tidy_wires(page, scope, tol);
    if r.total() == 0 {
        w.doc.drop_checkpoint();
        return no(w, "Leitungen ordnen: alles schon sauber.");
    }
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

/// Geräte ordnen: aufs Raster, fast gleiche Reihen ausrichten; Leitungen folgen.
pub fn arrange_devices(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    let Some(plan) = w.doc.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| plan_arrange_devices(d, &sel)) else {
        return no(w, "Geräte ordnen: keine Geräte auf dem Blatt.");
    };
    let (mut moves, from_sel) = (plan.moves, plan.from_selection);
    // gesperrte Geräte bleiben, wo sie sind
    let locked = w.doc.locked_set(page);
    moves.retain(|m| !locked.contains(&m.0));
    if moves.is_empty() {
        return no(w, "Geräte ordnen: liegt schon sauber.");
    }
    w.doc.checkpoint();
    let n = moves.len();
    // die Kennungen der Geräte bleiben, auch wenn davor Leitungen neu gelegt werden
    for (dev, d) in &moves {
        let Some(ids) = w.doc.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.device_of(*dev).map(|x| x.members.clone())) else { continue };
        w.move_following(page, &ids, *d);
    }
    w.view.clear_selection();
    w.doc.touch(page);
    ok(w, format!("Geräte geordnet: {n} verschoben{}.", if from_sel { " (Auswahl)" } else { "" }), page)
}
