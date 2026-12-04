//! Verschieben als Befehl (AutoCAD „M“): Auswahl getroffen, Basispunkt klicken, Zielpunkt klicken. Die Vorschau und
//! das Mitziehen der Leitungen sind dieselben wie beim Ziehen mit der Maus (`input_select`); der zweite Klick wirkt
//! wie das Loslassen. Danach ist wieder das Auswahlwerkzeug aktiv.

use crate::draw::tools::{Drag, InputEv, InputOut, Tool};
use crate::out::{no, out};
use crate::workspace::Workspace;
use msformat::draw::P;

impl Workspace {
    /// Bezugspunkt einer Auswahl beim Ziehen mit der Maus: der erste Anschluss (so wie die Geräte im Raster sitzen), sonst die
    /// linke untere Ecke der Umrisse; `None`, wenn die Objekte keine Geometrie haben. Dieser Punkt landet beim Ziehen auf dem Raster.
    pub(crate) fn drag_anchor(&self, page: i64, ids: &[usize]) -> Option<P> {
        let doc = self.session.as_ref()?.doc(page)?;
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        let mut lo: Option<P> = None;
        let mut grow = |x: f64, y: f64| {
            if x.is_finite() && y.is_finite() {
                lo = Some(lo.map_or([x, y], |l| [l[0].min(x), l[1].min(y)]));
            }
        };
        for &i in &ids {
            let Some(o) = doc.objects.get(i) else { continue };
            if o.raw_kind() == "sAns" {
                if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2 && v[0].is_finite() && v[1].is_finite()) {
                    return Some([v[0], v[1]]);
                }
            }
        }
        for &i in &ids {
            let Some(o) = doc.objects.get(i) else { continue };
            if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                grow(v[0], v[1]);
                grow(v[2], v[3]);
            } else if let Some(v) = o.raw_nums("rect").filter(|v| v.len() >= 4) {
                grow(v[0], v[1]);
                grow(v[0] + v[2], v[1] + v[3]);
            } else if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                grow(v[0], v[1]);
            }
        }
        lo
    }

    /// Befehl `mod.move`: ohne Auswahl abgelehnt, sonst Werkzeug einschalten.
    pub fn start_move(&mut self) -> Result<String, String> {
        if self.selection.is_empty() {
            return Err("Verschieben: erst die Objekte wählen.".into());
        }
        let sel = self.selection.clone();
        let page = self.sel_page;
        self.tool.cancel();
        self.tool.tool = Tool::Move;
        self.selection = sel;
        self.sel_page = page;
        Ok("VERSCHIEBEN Basispunkt angeben (Esc bricht ab)".into())
    }

    pub(crate) fn input_move(&mut self, ev: &InputEv, out: &mut InputOut) {
        match ev.kind.as_str() {
            "move" => {
                if self.tool.drag.is_some() {
                    let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
                    out.snap = Some(c);
                    // die Vorschau läuft über den gefangenen Zielpunkt, derselbe, den der zweite Klick nimmt
                    let mv = InputEv { kind: "move".into(), page: ev.page, x: c[0], y: c[1], tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
                    self.input_select(&mv, out);
                } else {
                    out.snap = Some(self.snap_point(ev.page, [ev.x, ev.y], ev.tol).0);
                }
            }
            "down" => {
                let (c, _) = self.snap_point(ev.page, [ev.x, ev.y], ev.tol);
                out.snap = Some(c);
                if self.sel_page != ev.page {
                    self.set_message("Verschieben: auf dem Blatt der Auswahl klicken.");
                    return;
                }
                match self.tool.drag.is_some() {
                    false => {
                        let sel = self.selection.clone();
                        let (pins, frame) = self.drag_pins(ev.page, &sel);
                        self.tool.drag = Some(Drag { page: ev.page, start: c, moved: sel, d: [0.0, 0.0], anchor: None, active: true, exact: true, pins, frame });
                        self.set_message("Zielpunkt angeben (Esc bricht ab)");
                    }
                    true => {
                        // wie Loslassen: der Zielpunkt gibt den Abstand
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

/// Befehl `edit.nudge` (Pfeiltasten): Auswahl um `dx` und `dy` Rasterschritte verschieben, Leitungen folgen. Argument
/// `dx=-1;dy=0` (Umschalt+Pfeil: 5 Schritte). Ein Rückgängig-Schritt; mehrere Schritte nacheinander an derselben Auswahl
/// (Taste gehalten, höchstens 0,8 s Abstand) bleiben ein Schritt, solange das Blatt keine Sperren hat.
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
    if w.selection.is_empty() {
        return fail(w, "Nichts gewählt.");
    }
    let page = w.sel_page;
    let (grid, _) = w.grid_of(page);
    let d = [sx * grid, sy * grid];
    let sel = w.selection.clone();
    let locks = w.has_locks(page);
    let merge = !locks && w.nudged.as_ref().map(|(g, p, s, t)| *g == w.gen && *p == page && *s == sel && t.elapsed() <= crate::workspace::NUDGE_WINDOW).unwrap_or(false);
    let intact = w.locks_intact(page);
    if !merge {
        w.checkpoint();
    }
    let map = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").move_with_wires(page, &sel, d, &crate::draw::tools::follow_route, true);
    if !merge && intact && !w.locks_intact(page) {
        w.rollback();
        return fail(w, "Verschieben nicht möglich: eine gesperrte Leitung hängt daran. Erst entsperren.");
    }
    w.selection = sel.iter().filter_map(|i| map.get(*i).copied().flatten()).collect();
    w.touch(page);
    w.nudged = Some((w.gen, page, w.selection.clone(), std::time::Instant::now()));
    let n = (sx.abs() + sy.abs()).round() as i64;
    out(w, true, format!("Um {n} Rasterschritt(e) verschoben."), vec![page])
}
