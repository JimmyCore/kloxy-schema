//! Klemmen-Werkzeug (Klick auf eine Leitung setzt eine Klemme, die Leitung wird geteilt) und
//! Mehrfachleitung (mehrere Anschlüsse markieren, alle Leitungen laufen parallel zum Ziel).
//! Logik aus `msedit` (terminaltool.rs, multiwire.rs).

use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::workspace::Workspace;
use msformat::draw::P;
use msformat::session::default_line_style;
use msproject::geom::same;

/// Punkt auf der nächsten Leitung innerhalb `reach`; längs der Leitung aufs Raster des Blatts gerastet (Weite, Nullpunkt).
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

/// Die parallelen Leitungen von den markierten Punkten zum Ziel.
fn multi_paths(pts: &[P], target: P) -> Vec<(P, P)> {
    if pts.is_empty() {
        return vec![];
    }
    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // eine Reihe von Punkten bekommt Leitungen quer dazu, ein einzelner Punkt folgt dem Zeiger
    let vertical = if (x1 - x0) > (y1 - y0) + 0.01 {
        true
    } else if (y1 - y0) > (x1 - x0) + 0.01 {
        false
    } else {
        (target[1] - cy).abs() >= (target[0] - cx).abs()
    };
    pts.iter().map(|p| if vertical { (*p, [p[0], target[1]]) } else { (*p, [target[0], p[1]]) }).filter(|(a, b)| !same(*a, *b)).collect()
}

impl Workspace {
    // ---------------------------------------------------------------- Klemmen

    /// Klemmen-Werkzeug einschalten. `arg`: die Leiste (`leiste=-X2` oder nur `-X2`; leer: wie das Blatt es ergibt). Mit Leiste
    /// beginnt der erste Klick einen Abschnitt dieser Leiste (erste Klemme mit Kennzeichen), die weiteren setzen sie fort.
    /// Liefert Meldung und Symbol-Id für das Schattenbild.
    pub fn start_terminal(&mut self, arg: Option<&str>) -> Result<(String, String), String> {
        let (first, _) = self.terminal_infos().ok_or("Kein Klemmensymbol (Kle_X) in der Bibliothek gefunden.")?;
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

    /// Auswahl für das Klemmen-Werkzeug (Dialog „Klemmenleiste“): zuerst die zuletzt gewählte Leiste, dann die Leisten des
    /// Projekts, dazu eine neue mit dem getippten Namen oder der nächsten freien Nummer. Je Eintrag (Argument, Text, Hinweis).
    pub fn terminal_strip_choices(&self, query: &str) -> Vec<(String, String, String)> {
        let norm = |s: &str| {
            let s = s.trim();
            if s.starts_with(['-', '=', '+']) {
                s.to_string()
            } else {
                format!("-{s}")
            }
        };
        let strips: Vec<String> = self.session.as_ref().map(|s| s.strips("Kle_X")).unwrap_or_default().into_iter().map(|(_, t)| norm(&t)).filter(|t| t.len() > 1).collect();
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
        // neue Leiste: der getippte Name, sonst die nächste freie Nummer (-X1, -X2 …)
        let new = if q.is_empty() { (1..1000).map(|n| format!("-X{n}")).find(|t| !strips.contains(t)).unwrap_or_else(|| "-X1".into()) } else { norm(query) };
        if !out.iter().any(|o| o.0 == new) {
            out.push((new.clone(), new, "neue Leiste".into()));
        }
        out
    }

    /// Symbol der ersten Klemme einer Leiste (`MKle_X`) und der folgenden (`mKle_X`), möglichst aus derselben Gruppe.
    fn terminal_infos(&mut self) -> Option<((String, std::path::PathBuf), (String, std::path::PathBuf))> {
        let idx = self.book.index();
        let company = |s: &&msproject::agent_tools::SymInfo| s.path.to_string_lossy().contains(&format!("{}.ewl", msproject::kastenlib::LIB_NAME));
        let named = |s: &&msproject::agent_tools::SymInfo| s.kind.trim() == "MKle_X" && s.name.to_lowercase().contains("klemme");
        let first = idx.iter().filter(company).find(named).or_else(|| idx.iter().find(named)).or_else(|| idx.iter().find(|s| s.kind.trim() == "MKle_X"))?;
        let next = idx.iter().find(|s| s.kind.trim() == "mKle_X" && s.group == first.group).or_else(|| idx.iter().find(|s| s.kind.trim() == "mKle_X")).unwrap_or(first);
        Some(((first.id.clone(), first.path.clone()), (next.id.clone(), next.path.clone())))
    }

    fn page_has_strip(&self, page: i64) -> bool {
        self.session
            .as_ref()
            .and_then(|s| s.doc(page))
            .map(|d| d.objects.iter().any(|o| o.raw_kind() == "Symb" && o.raw_get("kind").map(|k| k.trim().ends_with("Kle_X")).unwrap_or(false)))
            .unwrap_or(false)
    }

    /// Wohin die Klemme kommt: Symbol und Einfügepunkt, oder der Grund, warum es dort nicht geht.
    #[allow(clippy::type_complexity)]
    fn terminal_plan(&mut self, page: i64, raw: P, tol: f64, new_strip: bool) -> Result<Option<(std::rc::Rc<msformat::library::SymbolFile>, P, Option<String>)>, String> {
        let (first, next) = self.terminal_infos().ok_or("Kein Klemmensymbol (Kle_X) in der Bibliothek gefunden.")?;
        // gewählte Leiste: erste Klemme mit ihrem Kennzeichen, danach fortsetzen; sonst wie das Blatt es ergibt
        let (path, bmk) = match &self.tool.term_strip {
            Some(s) if new_strip || !self.tool.term_started => (first.1, Some(s.clone())),
            Some(_) => (next.1, None),
            None if new_strip || !self.page_has_strip(page) => (first.1, None),
            None => (next.1, None),
        };
        let sym = self.book.symbol(&path).ok_or("Das Klemmensymbol ist defekt.")?;
        let pins = sym.pins();
        if pins.is_empty() {
            return Err("Das Klemmensymbol hat keine Anschlüsse.".into());
        }
        let (a, b) = if pins.len() >= 2 { (pins[0].1, pins[1].1) } else { (pins[0].1, pins[0].1) };
        let single = pins.len() < 2;
        let vertical = (b[0] - a[0]).abs() < 1e-6;
        let (grid, zero) = self.grid_of(page);
        let segs = self.session.as_ref().map(|s| s.wire_segments(page)).unwrap_or_default();
        let Some(on) = attach(&segs, raw, tol * 8.0, Some((grid, zero))) else { return Ok(None) };
        let wire_vertical = segs.iter().any(|s| (s[0] - s[2]).abs() < 1e-6 && (s[0] - on[0]).abs() < 0.05 && on[1] >= s[1].min(s[3]) - 0.05 && on[1] <= s[1].max(s[3]) + 0.05);
        if !single && wire_vertical != vertical {
            return Err("Die Klemme passt nur auf eine Leitung in Richtung ihrer Anschlüsse. Erst die Klemme drehen ist noch nicht möglich.".into());
        }
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        // entlang der Leitung auf das Raster des Blatts (mit Nullpunkt; `attach` hat das schon getan)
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
                    self.checkpoint();
                    match self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug").place_symbol(ev.page, &sym, at, bmk.as_deref()) {
                        Some(range) => {
                            let tag = self
                                .session
                                .as_ref()
                                .and_then(|s| s.doc(ev.page))
                                .and_then(|d| d.objects[range.clone()].iter().find(|o| o.raw_kind() == "sKen").and_then(|o| o.text()))
                                .unwrap_or_default();
                            self.selection = range.collect();
                            self.sel_page = ev.page;
                            self.touch(ev.page);
                            self.tool.term_started = true;
                            out.committed = Some(self.gen);
                            out.snap = Some(at);
                            self.set_message(format!("Klemme {} gesetzt. Weiter klicken = nächste Klemme, Umschalt+Klick = neue Leiste, Esc beendet.", tag.trim()));
                        }
                        None => {
                            self.drop_checkpoint();
                            self.set_message("Klemme konnte nicht gesetzt werden.");
                        }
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

    // ---------------------------------------------------------------- Mehrfachleitung

    /// Freie Anschlüsse und offene Leitungsenden im Rechteck `r`.
    fn multi_points_in(&self, page: i64, r: [f64; 4]) -> Vec<P> {
        let inside = |p: P| p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3];
        let marks = self.pin_marks(page);
        let segs = self.session.as_ref().map(|s| s.wire_segments(page)).unwrap_or_default();
        let mut free: Vec<P> = marks.iter().filter(|m| !m.1 && inside(m.0)).map(|m| m.0).collect();
        for s in &segs {
            for p in [[s[0], s[1]], [s[2], s[3]]] {
                if !inside(p) {
                    continue;
                }
                let n = segs.iter().filter(|w| same([w[0], w[1]], p) || same([w[2], w[3]], p)).count();
                if n == 1 && !marks.iter().any(|m| same(m.0, p)) {
                    free.push(p);
                }
            }
        }
        if free.is_empty() {
            free = marks.iter().filter(|m| inside(m.0)).map(|m| m.0).collect();
        }
        free.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        free.dedup_by(|a, b| same(*a, *b));
        free
    }

    pub fn start_multi(&mut self) -> String {
        self.tool.cancel();
        self.tool.multi.clear();
        self.tool.tool = Tool::Multi;
        "MEHRFACHLEITUNG Rahmen über die Anschlüsse ziehen (Umschalt+Klick fügt einzelne hinzu)".into()
    }

    fn multi_target(&self, page: i64, raw: P, tol: f64) -> P {
        let (grid, zero) = self.grid_of(page);
        let segs = self.session.as_ref().map(|s| s.wire_segments(page)).unwrap_or_default();
        if self.tool.snap_free.get() {
            return raw;
        }
        attach(&segs, raw, tol * 3.0, self.tool.grid_snap.then_some((grid, zero))).unwrap_or_else(|| if self.tool.grid_snap { crate::base::geometry::snap_grid(raw, zero, grid) } else { raw })
    }

    pub(crate) fn input_multi(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" => {
                if let Some((page, a)) = self.tool.multi_band {
                    out.page = page;
                    out.rubber = Some(([a[0], a[1], raw[0], raw[1]], raw[0] < a[0]));
                } else if !self.tool.multi.is_empty() {
                    let target = self.multi_target(ev.page, raw, ev.tol);
                    out.snap = Some(target);
                    out.preview = multi_paths(&self.tool.multi, target).iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
                }
            }
            "down" => {
                if self.tool.multi.is_empty() {
                    self.tool.multi_band = Some((ev.page, raw));
                    return;
                }
                if ev.shift {
                    // einzelnen Anschluss hinzunehmen oder wieder wegnehmen
                    let near = self
                        .pin_marks(ev.page)
                        .iter()
                        .map(|m| m.0)
                        .chain(self.tool.multi.iter().copied())
                        .min_by(|a, b| (a[0] - raw[0]).hypot(a[1] - raw[1]).total_cmp(&(b[0] - raw[0]).hypot(b[1] - raw[1])));
                    if let Some(q) = near.filter(|q| (q[0] - raw[0]).hypot(q[1] - raw[1]) <= ev.tol * 3.0) {
                        match self.tool.multi.iter().position(|x| same(*x, q)) {
                            Some(i) => {
                                self.tool.multi.remove(i);
                            }
                            None => self.tool.multi.push(q),
                        }
                        self.set_message(format!("{} Anschlüsse markiert.", self.tool.multi.len()));
                    }
                    return;
                }
                let target = self.multi_target(ev.page, raw, ev.tol);
                let paths = multi_paths(&self.tool.multi, target);
                if paths.is_empty() {
                    return;
                }
                self.checkpoint();
                let s = self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                let mut new = Vec::new();
                for (a, b) in &paths {
                    new.extend(s.add_line(ev.page, *a, *b, &default_line_style()));
                }
                s.auto_junctions(ev.page, &new);
                self.tool.multi.clear();
                self.touch(ev.page);
                out.committed = Some(self.gen);
                self.set_message(format!("{} Leitungen parallel gezogen.", new.len()));
            }
            "up" => {
                if let Some((page, a)) = self.tool.multi_band.take() {
                    out.page = page;
                    let r = [a[0].min(raw[0]), a[1].min(raw[1]), a[0].max(raw[0]), a[1].max(raw[1])];
                    if r[2] - r[0] <= ev.tol && r[3] - r[1] <= ev.tol {
                        return;
                    }
                    let found = self.multi_points_in(page, r);
                    if found.is_empty() {
                        self.set_message("Im Rahmen liegen keine Anschlüsse.");
                    } else {
                        for p in found {
                            if !self.tool.multi.iter().any(|q| same(*q, p)) {
                                self.tool.multi.push(p);
                            }
                        }
                        self.set_message(format!("{} Anschlüsse markiert. Dorthin klicken, wo die Leitungen hin sollen, Esc bricht ab.", self.tool.multi.len()));
                    }
                }
            }
            "cancel" => {
                if self.tool.multi.is_empty() && self.tool.multi_band.is_none() {
                    self.tool.tool = Tool::Select;
                }
                self.tool.multi.clear();
                self.tool.multi_band = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}
