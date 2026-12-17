//! Terminal tool: a click on a wire sets a terminal, the wire is split.

use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::workspace::{Document, Workspace};
use kxmodel::P;
use kxsdk::api::plant::numbering::{self, Numbered};

/// Point on the nearest wire within `reach`; along the wire snapped to the grid of the sheet (width, origin).
pub(crate) fn attach(segs: &[[f64; 4]], p: P, reach: f64, grid: Option<(f64, [f64; 2])>) -> Option<P> {
    let mut best: Option<(f64, P)> = None;
    for s in segs {
        let (a, b) = ([s[0], s[1]], [s[2], s[3]]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        if l2 < 1e-9 {
            continue;
        }
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
        let foot = [a[0] + t * dx, a[1] + t * dy];
        let gs = |v: f64, axis: usize| grid.map(|(g, z)| z[axis] + ((v - z[axis]) / g).round() * g).unwrap_or(v);
        let q = if dy.abs() < 1e-6 {
            [gs(p[0], 0).clamp(a[0].min(b[0]), a[0].max(b[0])), a[1]]
        } else if dx.abs() < 1e-6 {
            [a[0], gs(p[1], 1).clamp(a[1].min(b[1]), a[1].max(b[1]))]
        } else {
            foot
        };
        let d = ((p[0] - foot[0]).powi(2) + (p[1] - foot[1]).powi(2)).sqrt();
        if d <= reach && best.map(|x| d < x.0).unwrap_or(true) {
            best = Some((d, q));
        }
    }
    best.map(|b| b.1)
}

impl Document {
    /// The tags of the terminal strips or of the cables of the project, by tag, on either store.
    pub fn strip_tags(&self, what: Numbered) -> Vec<String> {
        numbering::strips(&self.devices(), what).into_iter().map(|(_, tag)| tag).collect()
    }
}

impl Workspace {
    // ---------------------------------------------------------------- Terminals

    /// Switches the terminal tool on. `arg`: the strip (`leiste=-X2` or just `-X2`; empty: as the sheet gives it). With a strip
    /// the first click starts a section of this strip (first terminal with tag), the others continue it.
    /// Returns the message and the symbol id for the shadow image.
    pub fn start_terminal(&mut self, arg: Option<&str>) -> Result<(String, String), String> {
        let (first, _) = self.doc.terminal_infos().ok_or("Kein Klemmensymbol (Kle_X) in der Bibliothek gefunden.")?;
        let strip = arg
            .map(|a| a.split(';').find_map(|kv| kv.split_once('=').filter(|(k, _)| k.trim() == "leiste").map(|(_, v)| v.to_string())).unwrap_or_else(|| a.to_string()))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.contains('='))
            .map(|s| if s.starts_with(['-', '=', '+']) { s } else { format!("-{s}") });
        self.tool.cancel();
        self.tool.tool = Tool::Terminal;
        self.tool.term_strip = strip.clone();
        self.tool.term_started = false;
        let leiste = strip.map(|s| format!("Leiste {s}, ")).unwrap_or_default();
        Ok((format!("KLEMME {leiste}auf eine Leitung klicken, weiter klicken = nächste Klemme, Umschalt+Klick = neue Leiste, Esc beendet"), first.0))
    }

    /// Choice for the terminal tool (dialog "Klemmenleiste"): first the strip chosen last, then the strips of the
    /// project, plus a new one with the typed name or the next free number. Per entry (argument, text, hint).
    pub fn terminal_strip_choices(&self, query: &str) -> Vec<(String, String, String)> {
        let norm = |s: &str| {
            let s = s.trim();
            if s.starts_with(['-', '=', '+']) {
                s.to_string()
            } else {
                format!("-{s}")
            }
        };
        let strips: Vec<String> = self.doc.strip_tags(Numbered::Terminals).iter().map(|t| norm(t)).filter(|t| t.len() > 1).collect();
        let q = query.trim().to_lowercase();
        let mut out: Vec<(String, String, String)> = Vec::new();
        if let Some(last) = &self.tool.term_strip {
            if q.is_empty() || last.to_lowercase().contains(&q) {
                out.push((last.clone(), last.clone(), "zuletzt gewählt, weiter".into()));
            }
        }
        for s in &strips {
            if out.iter().any(|o| &o.0 == s) || !(q.is_empty() || s.to_lowercase().contains(&q)) {
                continue;
            }
            out.push((s.clone(), s.clone(), "vorhandene Leiste".into()));
        }
        // new strip: the typed name, else the next free number (-X1, -X2 …)
        let new = if q.is_empty() { (1..1000).map(|n| format!("-X{n}")).find(|t| !strips.contains(t)).unwrap_or_else(|| "-X1".into()) } else { norm(query) };
        if !out.iter().any(|o| o.0 == new) {
            out.push((new.clone(), new, "neue Leiste".into()));
        }
        out
    }

    /// Where the terminal goes: symbol and insertion point, or the reason why it does not work there.
    #[allow(clippy::type_complexity)]
    fn terminal_plan(&mut self, page: i64, raw: P, tol: f64, new_strip: bool) -> Result<Option<(std::rc::Rc<kxmodel::symbol::SymbolDefinition>, P, Option<String>)>, String> {
        let (first, next) = self.doc.terminal_infos().ok_or("Kein Klemmensymbol (Kle_X) in der Bibliothek gefunden.")?;
        // chosen strip: first terminal with its tag, then continue; otherwise as the sheet gives it
        let (path, bmk) = match &self.tool.term_strip {
            Some(s) if new_strip || !self.tool.term_started => (first.1, Some(s.clone())),
            Some(_) => (next.1, None),
            None if new_strip || !self.doc.page_has_strip(page) => (first.1, None),
            None => (next.1, None),
        };
        let sym = self.doc.book.symbol(&path).ok_or("Das Klemmensymbol ist defekt.")?;
        let pins = sym.pin_list();
        if pins.is_empty() {
            return Err("Das Klemmensymbol hat keine Anschlüsse.".into());
        }
        let (a, b) = if pins.len() >= 2 { (pins[0].1, pins[1].1) } else { (pins[0].1, pins[0].1) };
        let single = pins.len() < 2;
        let vertical = (b[0] - a[0]).abs() < 1e-6;
        let (grid, zero) = self.doc.grid_of(page);
        let segs = self.doc.wire_segments(page);
        let Some(on) = attach(&segs, raw, tol * 8.0, Some((grid, zero))) else { return Ok(None) };
        let wire_vertical = segs.iter().any(|s| (s[0] - s[2]).abs() < 1e-6 && (s[0] - on[0]).abs() < 0.05 && on[1] >= s[1].min(s[3]) - 0.05 && on[1] <= s[1].max(s[3]) + 0.05);
        if !single && wire_vertical != vertical {
            return Err("Die Klemme passt nur auf eine Leitung in Richtung ihrer Anschlüsse. Erst die Klemme drehen ist noch nicht möglich.".into());
        }
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        // along the wire onto the grid of the sheet (with origin; `attach` has done that already)
        let at = [on[0] - mid[0], on[1] - mid[1]];
        Ok(Some((sym, at, bmk)))
    }

    pub(crate) fn input_terminal(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" => match self.terminal_plan(ev.page, raw, ev.tol, ev.shift) {
                Ok(Some((_, at, bmk))) => {
                    out.snap = Some(at);
                    self.tool.snap_kind.set(crate::draw::snap::SnapKind::OnLine);
                    out.hint = Some(match (&bmk, &self.tool.term_strip) {
                        (Some(b), _) => format!("neue Leiste {b}"),
                        (None, Some(s)) => format!("Leiste {s} fortsetzen"),
                        (None, None) => "Klemme in die Leitung".to_string(),
                    });
                }
                Ok(None) => {}
                Err(e) => self.set_message(e),
            },
            "down" => match self.terminal_plan(ev.page, raw, ev.tol, ev.shift) {
                Ok(Some((sym, at, bmk))) => {
                    let page = ev.page;
                    match self.doc.edit(page, |s| kxsdk::api::ops::place(s, page, &sym, at, bmk.as_deref())) {
                        Ok(done) => {
                            let range = done.value;
                            let tag = self.doc.model(page).and_then(|m| m.device_of(*range.first()?).and_then(|d| d.text(&kxmodel::Field::Tag).map(|t| t.text.clone()))).unwrap_or_default();
                            self.select_ids(page, range);
                            self.tool.term_started = true;
                            out.committed = Some(self.doc.gen);
                            out.snap = Some(at);
                            self.set_message(format!("Klemme {} gesetzt. Weiter klicken = nächste Klemme, Umschalt+Klick = neue Leiste, Esc beendet.", tag.trim()));
                        }
                        Err(_) => self.set_message("Klemme konnte nicht gesetzt werden."),
                    }
                }
                Ok(None) => self.set_message("Die Klemme braucht eine Leitung: auf eine Leitung klicken."),
                Err(e) => self.set_message(e),
            },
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
    /// The wire pieces of page `page`: both ends of every wire.
    pub(crate) fn wire_segments(&self, page: i64) -> Vec<[f64; 4]> {
        self.model(page).map(|m| m.wires.iter().map(|w| [w.a[0], w.a[1], w.b[0], w.b[1]]).collect()).unwrap_or_default()
    }

    /// Symbol of the first terminal of a strip (`MKle_X`) and of the following ones (`mKle_X`): the roles `klemme.erste` and
    /// `klemme.folgende` of the company standard. Terminal tool, net, kits and field feeder set the same family this way.
    /// If the following one is missing, the first one counts.
    pub(crate) fn terminal_infos(&mut self) -> Option<((String, std::path::PathBuf), (String, std::path::PathBuf))> {
        let first = self.book.role("klemme.erste")?;
        let next = self.book.role("klemme.folgende").unwrap_or_else(|| first.clone());
        Some(((first.id, first.path), (next.id, next.path)))
    }

    fn page_has_strip(&self, page: i64) -> bool {
        self.model(page).is_some_and(|m| m.devices.iter().any(|d| d.class == kxmodel::Class::Terminal))
    }
}
