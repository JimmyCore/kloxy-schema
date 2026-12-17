//! Array: pastes the selection several times at the same distance (plan in `kxsdk::api::editing::array`).
//! Dragging the pointer away from the selection shows the copies, the distance gives their number, a typed number fixes
//! it, Shift frees the distance (the pointer is the step), a click or Enter pastes. Devices get new tags, terminals the
//! next numbers of their strip.

use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::workspace::Workspace;
use kxmodel::P;
use kxsdk::api::editing::array::array_plan;

/// A running array.
pub struct ArrayState {
    pub page: i64,
    /// box of the selection at the start
    pub bbox: [f64; 4],
    /// typed count (two digits at most)
    pub typed: String,
    /// the plan shown last (for Enter)
    pub last: Option<(P, usize)>,
    /// last pointer position (to plan again after a typed number)
    pub hover: P,
    pub free: bool,
}

impl Workspace {
    /// Starts an array of the current selection.
    pub fn start_array(&mut self) -> Result<String, String> {
        let Ok((page, clip)) = self.clip_of_selection() else { return Err("Reihe: zuerst Geräte oder Leitungen auswählen.".into()) };
        self.tool.cancel();
        self.tool.tool = Tool::Array;
        self.tool.array = Some(ArrayState { page, bbox: clip.bbox, typed: String::new(), last: None, hover: [0.0, 0.0], free: false });
        Ok("REIHE Zeiger vom Objekt wegziehen, Zahl tippen = Anzahl, Umschalt = Abstand frei, Klick oder Enter fügt ein, Esc".into())
    }

    fn array_plan_at(&self, a: &ArrayState, hover: P, free: bool) -> (P, usize) {
        let (grid, zero) = self.doc.grid_of(a.page);
        let snap = |p: P| if self.tool.grid_snap { crate::base::geometry::snap_grid(p, zero, grid) } else { p };
        let c = snap([(a.bbox[0] + a.bbox[2]) / 2.0, (a.bbox[1] + a.bbox[3]) / 2.0]);
        let h = snap(hover);
        let count = a.typed.parse::<usize>().ok().filter(|n| *n > 0);
        array_plan(a.bbox, [h[0] - c[0], h[1] - c[1]], grid, count, free)
    }

    /// Pastes `n` copies of the selection at step `step`, as one undo step on either store.
    fn place_array(&mut self, page: i64, step: P, n: usize, out: &mut InputOut) {
        let clip = match self.clip_of_selection() {
            Ok((from, clip)) if from == page && n > 0 => clip,
            _ => return,
        };
        let steps: Vec<P> = (1..=n).map(|k| [step[0] * k as f64, step[1] * k as f64]).collect();
        let (new, tags, terms) = match crate::draw::clipboard::paste_clip(self, page, &clip, &steps, true) {
            Ok(made) => made,
            Err(_) => {
                self.set_message("Reihe: Einfügen nicht möglich.");
                return;
            }
        };
        self.select_ids(page, new);
        self.doc.touch_all();
        out.committed = Some(self.doc.gen);
        let mut m = format!("Reihe: {n} Kopie(n) eingefügt");
        if tags > 0 {
            m += &format!(", {tags} Gerät(e) mit neuem Kennzeichen");
        }
        if terms > 0 {
            m += &format!(", {terms} Klemme(n) weiter nummeriert");
        }
        self.set_message(m + ".");
    }

    pub(crate) fn input_array(&mut self, ev: &InputEv, out: &mut InputOut) {
        let Some(mut a) = self.tool.array.take() else {
            self.tool.tool = Tool::Select;
            return;
        };
        let at = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" if ev.page == a.page => {
                a.hover = at;
                a.free = ev.shift;
                a.last = Some(self.array_plan_at(&a, at, ev.shift));
            }
            "digit" => {
                // the digit is in `x`
                if a.typed.len() >= 2 {
                    a.typed.clear();
                }
                a.typed.push((b'0' + (ev.x as u8).min(9)) as char);
                a.last = Some(self.array_plan_at(&a, a.hover, a.free));
            }
            "down" | "finish" => {
                let plan = if ev.kind == "down" && ev.page == a.page { Some(self.array_plan_at(&a, at, ev.shift)) } else { a.last };
                if let Some((step, n)) = plan.filter(|p| p.1 > 0) {
                    let page = a.page;
                    self.tool.tool = Tool::Select;
                    self.place_array(page, step, n, out);
                    return;
                }
            }
            "cancel" => {
                self.tool.tool = Tool::Select;
                self.set_message("Reihe abgebrochen.");
                return;
            }
            _ => {}
        }
        if let Some((step, n)) = a.last {
            out.array = Some((step, n));
            if ev.kind == "move" {
                let len = (step[0] * step[0] + step[1] * step[1]).sqrt();
                self.set_message(format!("{n} × {}{}", kxmodel::num::fmt_num(len), if a.typed.is_empty() { "" } else { " (getippt)" }));
            }
        }
        out.page = a.page;
        self.tool.array = Some(a);
    }
}
