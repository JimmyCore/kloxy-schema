//! Reihe: die Auswahl mehrfach im gleichen Abstand einfügen (Logik aus `msedit::sheet::array`, Plan in `msproject::array`).
//! Zeiger vom Gerät wegziehen zeigt die Kopien, die Entfernung bestimmt die Anzahl, eine getippte Zahl legt sie fest,
//! Umschalt macht den Abstand frei (der Zeiger ist der Schritt), Klick oder Enter fügt ein. Geräte bekommen neue Kennzeichen,
//! Klemmen die nächsten Nummern ihrer Leiste.

use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::workspace::Workspace;
use msformat::draw::P;
use msproject::array::array_plan;

/// Laufende Reihe.
pub struct ArrayState {
    pub page: i64,
    /// Rahmen der Auswahl beim Start
    pub bbox: [f64; 4],
    /// getippte Anzahl (höchstens zwei Ziffern)
    pub typed: String,
    /// zuletzt gezeigter Plan (für Enter)
    pub last: Option<(P, usize)>,
    /// letzte Zeigerstelle (für die Neuberechnung nach einer getippten Zahl)
    pub hover: P,
    pub free: bool,
}

impl Workspace {
    /// Reihe für die aktuelle Auswahl starten.
    pub fn start_array(&mut self) -> Result<String, String> {
        let page = self.sel_page;
        let sel = self.selection.clone();
        let clip = if sel.is_empty() { None } else { self.session.as_ref().and_then(|s| s.copy(page, &sel)) };
        let Some(clip) = clip else { return Err("Reihe: zuerst Geräte oder Leitungen auswählen.".into()) };
        self.tool.cancel();
        self.tool.tool = Tool::Array;
        self.tool.array = Some(ArrayState { page, bbox: clip.bbox, typed: String::new(), last: None, hover: [0.0, 0.0], free: false });
        Ok("REIHE Zeiger vom Objekt wegziehen, Zahl tippen = Anzahl, Umschalt = Abstand frei, Klick oder Enter fügt ein, Esc".into())
    }

    fn array_plan_at(&self, a: &ArrayState, hover: P, free: bool) -> (P, usize) {
        let (grid, zero) = self.grid_of(a.page);
        let snap = |p: P| if self.tool.grid_snap { crate::base::geometry::snap_grid(p, zero, grid) } else { p };
        let c = snap([(a.bbox[0] + a.bbox[2]) / 2.0, (a.bbox[1] + a.bbox[3]) / 2.0]);
        let h = snap(hover);
        let count = a.typed.parse::<usize>().ok().filter(|n| *n > 0);
        array_plan(a.bbox, [h[0] - c[0], h[1] - c[1]], grid, count, free)
    }

    /// `n` Kopien der Auswahl im Schritt `step` einfügen (ein Rückgängig-Schritt).
    fn place_array(&mut self, page: i64, step: P, n: usize, out: &mut InputOut) {
        let sel = self.selection.clone();
        let clip = if sel.is_empty() || n == 0 { None } else { self.session.as_ref().and_then(|s| s.copy(page, &sel)) };
        let Some(clip) = clip else { return };
        self.checkpoint();
        let mut new = Vec::new();
        let (mut tags, mut terms) = (0, 0);
        for k in 1..=n {
            let s = self.session.as_mut().expect("Schema offen: die Zwischenablage kam oben aus derselben Sitzung");
            let Some(r) = s.paste(page, &clip, step[0] * k as f64, step[1] * k as f64) else { break };
            tags += s.retag_pasted(page, r.clone());
            terms += s.number_pasted_terminals(page, r.clone());
            new.extend(r);
        }
        if new.is_empty() {
            self.drop_checkpoint();
            self.set_message("Reihe: Einfügen nicht möglich.");
            return;
        }
        self.selection = new;
        self.sel_page = page;
        self.touch(page);
        out.committed = Some(self.gen);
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
                // die Ziffer steht in `x`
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
                self.set_message(format!("{n} × {}{}", msformat::num::fmt_num(len), if a.typed.is_empty() { "" } else { " (getippt)" }));
            }
        }
        out.page = a.page;
        self.tool.array = Some(a);
    }
}
