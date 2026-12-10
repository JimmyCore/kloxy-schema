//! Moving as a command (AutoCAD "M"): selection made, click the base point, click the target. The preview and the
//! following wires are those of dragging with the mouse (`input_select`); the second click acts like the release.
//! Afterwards the select tool is active again.

use crate::draw::tools::{Drag, InputEv, InputOut, Tool};
use crate::out::{no, out};
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;

impl Workspace {
    /// Command `mod.move`: refused without a selection, else the tool is switched on.
    pub fn start_move(&mut self) -> Result<String, String> {
        if self.view.selection().is_empty() {
            return Err("Verschieben: erst die Objekte wählen.".into());
        }
        let sel = self.sel_ids();
        let page = self.view.sel_page();
        self.tool.cancel();
        self.tool.tool = Tool::Move;
        self.select_ids(page, sel);
        Ok("VERSCHIEBEN Basispunkt angeben (Esc bricht ab)".into())
    }

    pub(crate) fn input_move(&mut self, ev: &InputEv, out: &mut InputOut) {
        match ev.kind.as_str() {
            "move" => {
                if self.tool.drag.is_some() {
                    let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
                    out.snap = Some(c);
                    // the preview runs over the snapped target, the same the second click takes
                    let mv = InputEv { kind: "move".into(), page: ev.page, x: c[0], y: c[1], tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
                    self.input_select(&mv, out);
                } else {
                    out.snap = Some(self.snap_point(ev.page, [ev.x, ev.y], ev.tol).0);
                }
            }
            "down" => {
                let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
                out.snap = Some(c);
                if self.view.sel_page() != ev.page {
                    self.set_message("Verschieben: auf dem Blatt der Auswahl klicken.");
                    return;
                }
                match self.tool.drag.is_some() {
                    false => {
                        let sel = self.sel_ids();
                        let (pins, frame) = self.doc.drag_pins(ev.page, &sel);
                        self.tool.drag = Some(Drag { page: ev.page, start: c, moved: sel, d: [0.0, 0.0], anchor: None, active: true, exact: true, pins, frame });
                        self.set_message("Zielpunkt angeben (Esc bricht ab)");
                    }
                    true => {
                        // like the release: the target gives the distance
                        let mv = InputEv { kind: "move".into(), page: ev.page, x: c[0], y: c[1], tol: ev.tol, shift: false, alt: false, ctrl: false };
                        let mut tmp = InputOut::default();
                        self.input_select(&mv, &mut tmp);
                        let up = InputEv { kind: "up".into(), page: ev.page, x: c[0], y: c[1], tol: ev.tol, shift: false, alt: false, ctrl: false };
                        self.input_select(&up, out);
                        self.tool.tool = Tool::Select;
                    }
                }
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = Tool::Select;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}

impl Document {
    /// Reference point of a selection dragged with the mouse: the first connection (as the devices sit on the grid), else
    /// the lower left corner of the outlines; `None` when the objects have no geometry. This point lands on the grid.
    pub(crate) fn drag_anchor(&self, page: i64, ids: &[kxmodel::ElementId]) -> Option<P> {
        let m = self.model(page)?;
        let mut ids = ids.to_vec();
        m.sort_by_order(&mut ids);
        let mut lo: Option<P> = None;
        let mut grow = |x: f64, y: f64| {
            if x.is_finite() && y.is_finite() {
                lo = Some(lo.map_or([x, y], |l| [l[0].min(x), l[1].min(y)]));
            }
        };
        // the first connection of the selection lands on the grid
        for &i in &ids {
            if let Some(p) = m.pin_at(i).map(|p| p.at).filter(|p| p[0].is_finite() && p[1].is_finite()) {
                return Some(p);
            }
        }
        // else the lower left corner: lines with their ends, everything else with its outline
        for &i in &ids {
            if let Some((a, b)) = m.line_ends(i) {
                grow(a[0], a[1]);
                grow(b[0], b[1]);
            } else if let Some(b) = self.session.as_ref().map_or_else(|| m.extent(i), |s| s.obj_bbox(page, i)) {
                grow(b[0], b[1]);
                grow(b[2], b[3]);
            }
        }
        lo
    }
}

/// Command `edit.nudge` (arrow keys): moves the selection by `dx` and `dy` grid steps, wires follow. Argument `dx=-1;dy=0`
/// (Shift+arrow: 5 steps). One undo step; several steps in a row on the same selection (key held, at most 0.8 s apart)
/// stay one step as long as the sheet has no locks.
pub fn nudge(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    let fail = |w: &Workspace, m: &str| no(w, m);
    let (mut sx, mut sy) = (0.0f64, 0.0f64);
    for part in arg.unwrap_or("").split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let Some((k, v)) = part.split_once('=') else { return fail(w, "Ungültiges Argument.") };
        let n: f64 = match v.trim().replace(',', ".").parse() {
            Ok(n) if f64::is_finite(n) && n.abs() <= 1000.0 => n,
            _ => return fail(w, "Ungültige Schrittzahl."),
        };
        match k.trim() {
            "dx" => sx = n,
            "dy" => sy = n,
            _ => return fail(w, "Unbekannte Angabe."),
        }
    }
    if sx == 0.0 && sy == 0.0 {
        return fail(w, "Kein Schritt angegeben.");
    }
    if w.view.selection().is_empty() {
        return fail(w, "Nichts gewählt.");
    }
    let page = w.view.sel_page();
    let (grid, _) = w.doc.grid_of(page);
    let d = [sx * grid, sy * grid];
    let sel = w.sel_ids();
    let locks = w.doc.has_locks(page);
    let merge = !locks && w.view.nudged().map(|(g, p, s, t)| *g == w.doc.gen && *p == page && *s == sel && t.elapsed() <= crate::workspace::NUDGE_WINDOW).unwrap_or(false);
    if !merge {
        w.doc.checkpoint();
    }
    w.doc.move_following(page, &sel, d);
    w.select_ids(page, sel.iter().copied());
    w.doc.touch(page);
    w.view.set_nudged((w.doc.gen, page, w.sel_ids(), std::time::Instant::now()));
    let n = (sx.abs() + sy.abs()).round() as i64;
    out(w, true, format!("Um {n} Rasterschritt(e) verschoben."), vec![page])
}
