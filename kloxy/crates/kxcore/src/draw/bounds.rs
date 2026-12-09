//! Die Vorschau sagt schon vor dem Klick, ob ein Schritt neben das Blatt reichte. Das Blatt ist die Seite (Regel
//! `OffSheet` in `kxsdk::rules`): was die Regel nach dem Loslassen ablehnte, zeigt die Vorschau rot, mit Sperrzeiger.
//! Dieselbe Grenze (`kxmodel::fits` an der Seite des Blatts), dieselben Umrisse (`Sheet::extent`).
//! Test: `tests/it/zeichnen/vorschau.rs` (am Beispielprojekt).

use crate::draw::tools::{InputOut, Tool};
use crate::workspace::Workspace;
use kxmodel::{fits, Rect};

fn pt(p: [f64; 2]) -> Rect {
    [p[0], p[1], p[0], p[1]]
}

impl Workspace {
    /// Reichte die Vorschau in `out` über die Seite hinaus (Ziehen, Leitungsgriff, Symbol setzen, Leitung)?
    pub(crate) fn preview_off_sheet(&self, out: &InputOut) -> bool {
        let Some(s) = self.doc.session.as_ref() else { return false };
        let Some(m) = s.model(out.page) else { return false };
        let Some(area) = m.header.page_area() else { return false };
        let off = |r: Rect| !fits(area, r);
        if let Some(dr) = &out.drag {
            // mitgezogene Objekte um den Versatz, umgelegte und neue Leitungsstücke, Punkte
            if !dr.wire && dr.d != [0.0, 0.0] {
                if let Some(drag) = &self.tool.drag {
                    let d = dr.d;
                    if drag.moved.iter().filter_map(|id| m.extent(*id)).any(|r| off([r[0] + d[0], r[1] + d[1], r[2] + d[0], r[3] + d[1]])) {
                        return true;
                    }
                }
            }
            if dr.change.iter().map(|c| c.1).chain(dr.add.iter().map(|a| a.0)).chain(dr.dots.iter().map(|p| pt(p.1))).any(off) {
                return true;
            }
        }
        if let (Some(plan), Some(g)) = (&out.place_plan, &self.tool.place_geom) {
            let (f, at) = (g.frame, plan.at);
            if off([at[0] + f[0], at[1] + f[1], at[0] + f[2], at[1] + f[3]]) || plan.pins.iter().any(|p| off(pt(p.p))) {
                return true;
            }
        }
        matches!(self.tool.tool, Tool::Line | Tool::Shape | Tool::Feeder | Tool::Pipe) && out.preview.iter().any(|s| off(*s))
    }
}
