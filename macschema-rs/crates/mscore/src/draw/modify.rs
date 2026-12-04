//! Ändern und Ordnen als Befehle: Drehen, Spiegeln, Vorne/Hinten, Verbinden, Leitungen ordnen, Geräte ordnen.
//! Jeder Befehl ist ein Rückgängig-Schritt. Bewirkt er nichts, wird der Schritt wieder weggenommen.

use crate::out::{no, out};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use msformat::session::{default_line_style, Transform};
use msproject::autolayout::{connect_path, connect_units, plan_arrange_devices, plan_connections, ConnectIssue};
use msproject::geom::same;
use msproject::linemode::LineMode;
use std::collections::BTreeSet;

type P = [f64; 2];

fn ok(w: &Workspace, message: impl Into<String>, page: i64) -> CommandOut {
    out(w, true, message, vec![page])
}

impl Workspace {
    /// Anschlusspunkte des Blatts mit der Angabe, ob schon etwas daran hängt.
    pub fn pin_marks(&self, page: i64) -> Vec<(P, bool)> {
        let mut v = Vec::new();
        let Some(s) = self.session.as_ref() else { return v };
        if let Some(doc) = s.doc(page) {
            let g = msformat::session::nets::page_graph(doc);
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

    fn grid_size(&self, page: i64) -> f64 {
        let g = self.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header().grid).unwrap_or(0.0);
        if g > 0.0 {
            g
        } else {
            10.0
        }
    }
}

/// Drehen (90° links, 90° rechts, 180°) und Spiegeln (waagrecht, senkrecht) der Auswahl.
/// Symbole drehen um ihren Einfügepunkt, freie Zeichnungsobjekte um die Mitte ihres Rahmens.
pub fn transform(w: &mut Workspace, op: Transform, what: &str) -> CommandOut {
    let page = w.sel_page;
    if w.selection.is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let sel = w.selection.clone();
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let symbols = s.symbol_objects(page, &sel);
    let rest: Vec<usize> = sel.iter().copied().filter(|i| !symbols.contains(i)).collect();
    let n = s.rotate_symbols(page, &sel, op);
    let m = s.transform_graphics(page, &rest, op);
    if n + m == 0 {
        w.drop_checkpoint();
        return no(w, "Die Auswahl lässt sich nicht so ändern.");
    }
    w.touch(page);
    ok(w, format!("{what}: {} Objekte.", n + m), page)
}

/// Auswahl nach vorne oder nach hinten in der Zeichenreihenfolge.
pub fn order(w: &mut Workspace, front: bool) -> CommandOut {
    let page = w.sel_page;
    if w.selection.is_empty() {
        return no(w, "Nichts gewählt.");
    }
    let sel = w.selection.clone();
    w.checkpoint();
    let new = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").reorder(page, &sel, front);
    w.selection = new.into_iter().collect();
    w.touch(page);
    ok(w, if front { "Nach vorne gebracht." } else { "Nach hinten gestellt." }, page)
}

/// Verbinden: die gewählten Dinge mit der kürzesten Leitung im aktuellen Linienmodus.
pub fn connect(w: &mut Workspace) -> CommandOut {
    let page = w.sel_page;
    let marks = w.pin_marks(page);
    let sel: BTreeSet<usize> = w.selection.iter().copied().collect();
    let connected = |p: P| marks.iter().any(|(pt, c)| same(*pt, p) && *c);
    let units = w.session.as_ref().map(|s| connect_units(s, page, &sel, &connected)).unwrap_or_default();
    let pairs = match plan_connections(&units) {
        Ok(p) => p,
        // keine passende Auswahl für ein direktes Verbinden: Vorschläge zeigen (für die gewählten Geräte, sonst das ganze Blatt);
        // Enter zieht sie, Esc verwirft
        Err(issue) => {
            let (n, wo) = if w.selection.is_empty() {
                let page = if w.session.as_ref().and_then(|s| s.doc(w.view_page)).is_some() { w.view_page } else { page };
                (w.propose_page(page), "auf dem Blatt")
            } else {
                w.propose_autoconnect(page);
                (w.auto_links().map(|(_, l)| l.len()).unwrap_or(0), "für die Auswahl")
            };
            if n > 0 {
                return crate::out::out(w, true, format!("Verbinden: {n} Verbindung(en) {wo} vorgeschlagen – Enter zieht sie, Esc verwirft."), vec![]);
            }
            return no(w, match issue {
                ConnectIssue::Selection => "Verbinden: keine Verbindung in gerader Flucht gefunden. Für eine bestimmte Verbindung zwei Dinge wählen, etwa Leitung und Klemme oder zwei Geräte.",
                ConnectIssue::NoFreePins => "Verbinden: keine freien Anschlüsse gefunden.",
            });
        }
    };
    let mode = w.line_mode();
    let grid = w.grid_size(page);
    let obstacles = if mode == LineMode::Auto {
        let items = w.page_items(page);
        w.session.as_ref().and_then(|s| s.doc(page)).map(|d| msproject::geom::device_frames(d, &items)).unwrap_or_default()
    } else {
        vec![]
    };
    let paths: Vec<Vec<P>> = pairs.iter().map(|(a, b)| connect_path(mode, grid, *a, *b, &obstacles)).collect();
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let mut new = Vec::new();
    for path in &paths {
        for seg in path.windows(2) {
            if !same(seg[0], seg[1]) {
                new.extend(s.add_line(page, seg[0], seg[1], &default_line_style()));
            }
        }
    }
    s.auto_junctions(page, &new);
    w.selection = new;
    w.touch(page);
    let n = paths.len();
    let m = if n == 1 { "Verbunden.".to_string() } else { format!("{n} Verbindungen gezogen.") };
    ok(w, m, page)
}

/// Leitungen ordnen: die gewählten Leitungen, sonst alle Leitungen des Blatts.
pub fn tidy_wires(w: &mut Workspace) -> CommandOut {
    let page = w.sel_page;
    let locked = w.locked_set(page);
    let mut lines: Vec<usize> = {
        let doc = w.session.as_ref().and_then(|s| s.doc(page));
        doc.map(|d| w.selection.iter().copied().filter(|i| d.objects.get(*i).map(|o| o.kind() == "Line").unwrap_or(false)).collect()).unwrap_or_default()
    };
    // gesperrte Leitungen bleiben, wie sie sind; ohne Auswahl gelten nur die echten Leitungen des Blatts
    if lines.is_empty() && !locked.is_empty() {
        lines = w.session.as_ref().and_then(|s| s.doc(page)).map(|d| msformat::session::nets::page_graph(d).nets.iter().filter(|n| !n.pins.is_empty()).flat_map(|n| n.wires.iter().copied()).collect()).unwrap_or_default();
    }
    lines.retain(|i| !locked.contains(i));
    let scope = if lines.is_empty() && locked.is_empty() { None } else { Some(lines.as_slice()) };
    let tol = (w.grid_size(page) * 0.8).max(4.0);
    let intact = w.locks_intact(page);
    w.checkpoint();
    let r = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").tidy_wires(page, scope, tol);
    if intact && !w.locks_intact(page) {
        w.rollback();
        return no(w, "Leitungen ordnen: eine gesperrte Leitung wäre mitverändert worden. Erst entsperren.");
    }
    if r.total() == 0 {
        w.drop_checkpoint();
        return no(w, "Leitungen ordnen: alles schon sauber.");
    }
    w.selection.clear();
    w.touch(page);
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
    let page = w.sel_page;
    let sel: BTreeSet<usize> = w.selection.iter().copied().collect();
    let Some(plan) = w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| plan_arrange_devices(d, &sel)) else {
        return no(w, "Geräte ordnen: keine Geräte auf dem Blatt.");
    };
    let (mut moves, from_sel) = (plan.moves, plan.from_selection);
    // gesperrte Geräte bleiben, wo sie sind
    let locked = w.locked_set(page);
    moves.retain(|m| !locked.contains(&m.0));
    if moves.is_empty() {
        return no(w, "Geräte ordnen: liegt schon sauber.");
    }
    let intact = w.locks_intact(page);
    w.checkpoint();
    let n = moves.len();
    // Gruppenanfänge verschieben sich, wenn davor Leitungen neu gelegt werden: mitführen
    let mut starts: Vec<Option<usize>> = moves.iter().map(|m| Some(m.0)).collect();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    for k in 0..moves.len() {
        let Some(st) = starts[k] else { continue };
        let Some(doc) = s.doc(page) else { break };
        let Some((a, b)) = doc.group_of(st) else { continue };
        let ids: Vec<usize> = (a..=b).collect();
        let map = s.move_with_wires(page, &ids, moves[k].1, &crate::draw::tools::follow_route, true);
        for x in starts.iter_mut() {
            if let Some(v) = *x {
                *x = map.get(v).copied().flatten();
            }
        }
    }
    if intact && !w.locks_intact(page) {
        w.rollback();
        return no(w, "Geräte ordnen: eine gesperrte Leitung wäre mitverändert worden. Erst entsperren.");
    }
    w.selection.clear();
    w.touch(page);
    ok(w, format!("Geräte geordnet: {n} verschoben{}.", if from_sel { " (Auswahl)" } else { "" }), page)
}
