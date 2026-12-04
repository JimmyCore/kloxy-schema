//! Rohr im Prinzipschema: Medien, Anschlusspunkte, Rohrplan, `pr.pipe` und das Rohr-Werkzeug. Gehört zu
//! `principle.rs` (Aggregat, Katalog, Datenpunkte); alle öffentlichen Namen gibt `principle` weiter aus.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::principle::*;
use crate::workspace::Workspace;
use msformat::session::Session;
use msproject::linemode::LineMode;
use msproject::media::{self, MediaTable, Medium};
use serde::Serialize;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ Rohr

/// Ein Medium für die Auswahl des Rohrs (Medientabelle der Firma, sonst die eingebaute Liste).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MediumInfo {
    /// 1-based, 0 ist die gewöhnliche Leitung
    pub index: usize,
    pub name: String,
    pub short: String,
    pub group: String,
    /// `#RRGGBB`
    pub color: String,
    pub size: f64,
    pub dash: String,
}

/// Die Medien für die Auswahl am Rohr-Werkzeug. `firma`: Firmenordner mit `Medien.json` (`None` = Standardordner).
pub fn media(firma: Option<&Path>) -> Vec<MediumInfo> {
    let dir = firma.map(Path::to_path_buf).unwrap_or_else(crate::base::settings::media_dir);
    MediaTable::load(&dir).media.iter().enumerate().map(|(i, m)| MediumInfo { index: i + 1, name: m.name.to_string(), short: m.short.to_string(), group: m.group.to_string(), color: format!("#{:06X}", m.rgb), size: m.size, dash: m.dash.to_string() }).collect()
}

pub(crate) fn pick_medium(table: &MediaTable, key: &str) -> Result<Option<Medium>, String> {
    let k = key.trim();
    if k.is_empty() || matches!(k.to_lowercase().as_str(), "leitung" | "elektro" | "0") {
        return Ok(None);
    }
    let found = table.media.iter().find(|m| m.name.eq_ignore_ascii_case(k)).or_else(|| table.media.iter().find(|m| m.short.eq_ignore_ascii_case(k))).or_else(|| k.parse::<usize>().ok().and_then(|i| i.checked_sub(1)).and_then(|i| table.media.get(i)));
    match found {
        Some(m) => Ok(Some(m.clone())),
        None => Err(format!("Medium „{k}“ gibt es nicht. Vorhanden: {}.", table.media.iter().map(|m| m.name.as_ref()).collect::<Vec<_>>().join(", "))),
    }
}

/// Ein Rohranschluss auf dem Blatt (`sPnt` eines Prinzip-Symbols): Punkt und Symbolnummer.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PipePort {
    pub pt: P,
    pub sym: i64,
}

/// Rohranschlüsse der Prinzip-Symbole auf einem Blatt (das Rohr rastet hier ein).
pub fn pipe_ports(w: &Workspace, page: i64) -> Vec<PipePort> {
    w.session.as_ref().map(|s| s.port_points(page).into_iter().map(|(pt, sym)| PipePort { pt, sym }).collect()).unwrap_or_default()
}

/// Rahmen `[x0 y0 x1 y1]` des Symbols `sym` auf dem Blatt.
fn sym_frame(s: &Session, page: i64, sym: i64) -> Option<[f64; 4]> {
    let doc = s.doc(page)?;
    let o = doc.objects.iter().find(|o| o.kind() == "Symb" && o.int("sym") == Some(sym))?;
    let r = o.nums("rect").filter(|v| v.len() >= 4)?;
    Some([r[0], r[1], r[0] + r[2], r[1] + r[3]])
}

/// Der Weg eines Rohrs, bevor es gezeichnet wird.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PipePlan {
    pub page: i64,
    /// Name des Mediums (`None` = gewöhnliche Leitung)
    pub medium: Option<String>,
    /// Knickpunkte von Anfang bis Ende (aufs Raster gelegt, an Anschlüssen eingerastet)
    pub path: Vec<P>,
    pub from_port: bool,
    pub to_port: bool,
}

/// Plant ein Rohr zwischen zwei Punkten (Zeiger-Eingabe des Rohr-Werkzeugs, oder `von`/`nach` des Befehls): Enden nahe an
/// einem Rohranschluss (2 pt) rasten ein; zwischen zwei Anschlüssen verlässt und erreicht das Rohr die Symbole gerade
/// (`pipearrow::route_ports`), sonst gilt der Linienmodus des Kerns. Ändert nichts.
pub fn pipe_plan(w: &mut Workspace, page: i64, from: P, to: P, medium: Option<&str>, firma: Option<&Path>) -> Result<PipePlan, String> {
    let s = w.session.as_ref().ok_or("Kein Schema geöffnet.")?;
    if s.doc(page).is_none() {
        return Err(format!("Blatt {page} gibt es nicht."));
    }
    let table = w.media_table(firma);
    let m = pick_medium(&table, medium.unwrap_or(""))?;
    let ports = s.port_points(page);
    let snap = |p: P| ports.iter().find(|(q, _)| (q[0] - p[0]).abs() <= 2.0 && (q[1] - p[1]).abs() <= 2.0).map(|(q, sym)| (*q, *sym));
    let (a, sa) = snap(from).map(|(q, sym)| (q, Some(sym))).unwrap_or((from, None));
    let (c, sc) = snap(to).map(|(q, sym)| (q, Some(sym))).unwrap_or((to, None));
    if (a[0] - c[0]).abs() < 0.01 && (a[1] - c[1]).abs() < 0.01 {
        return Err("Anfang und Ende des Rohrs liegen übereinander.".into());
    }
    let mode = w.line_mode();
    let (grid, _) = w.grid_of(page);
    let s = w.session.as_ref().expect("Schema offen: weiter oben in dieser Funktion geprüft");
    let facing = |p: P, sym: Option<i64>| sym.and_then(|sy| sym_frame(s, page, sy)).and_then(|b| msproject::pipearrow::facing_of(b, p, 3.0));
    let path = match (facing(a, sa), facing(c, sc)) {
        (Some(da), Some(dc)) if mode != LineMode::Free => msproject::pipearrow::route_ports(a, da, c, dc, grid),
        _ => {
            let obstacles = if mode == LineMode::Auto {
                let items = w.page_items(page);
                w.session.as_ref().and_then(|s| s.doc(page)).map(|d| msproject::geom::device_frames(d, &items)).unwrap_or_default()
            } else {
                Vec::new()
            };
            msproject::linemode::route(mode, false, a, c, &obstacles, grid)
        }
    };
    Ok(PipePlan { page, medium: m.map(|m| m.name.to_string()), path, from_port: sa.is_some(), to_port: sc.is_some() })
}

/// Zeichnet ein geplantes Rohr: je Teilstück eine Linie im Stil des Mediums, Verbindungspunkte an Abzweigen. `arrow`:
/// `Some(true)` Fliesspfeil in Richtung Anfang → Ende auf dem längsten Stück, `Some(false)` in die Gegenrichtung;
/// `label`: Kürzel des Mediums daneben. Ein Rückgängig-Schritt.
pub fn apply_pipe(w: &mut Workspace, plan: &PipePlan, arrow: Option<bool>, label: bool, firma: Option<&Path>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if plan.path.len() < 2 {
        return out(w, false, "Das Rohr hat keinen Weg.", vec![]);
    }
    let table = w.media_table(firma);
    let medium = match pick_medium(&table, plan.medium.as_deref().unwrap_or("")) {
        Ok(m) => m,
        Err(e) => return out(w, false, e, vec![]),
    };
    if (arrow.is_some() || label) && medium.is_none() {
        return out(w, false, "Pfeil und Kürzel gehören zu einem Medium (medium=…).", vec![]);
    }
    let style = medium.as_ref().map(media::style).unwrap_or_else(msformat::session::default_line_style);
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft");
    let mut new = Vec::new();
    for seg in plan.path.windows(2) {
        if seg[0] != seg[1] {
            new.extend(s.add_line(plan.page, seg[0], seg[1], &style));
        }
    }
    if new.is_empty() {
        w.drop_checkpoint();
        return out(w, false, "Es konnte kein Rohr gezeichnet werden.", vec![]);
    }
    s.auto_junctions(plan.page, &new);
    // der längste gerade Abschnitt trägt Pfeil und Kürzel
    let (a, b) = plan.path.windows(2).max_by(|x, y| len2(x[0], x[1]).total_cmp(&len2(y[0], y[1]))).map(|x| (x[0], x[1])).expect("mindestens ein Abschnitt: new war oben nicht leer");
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut extra = Vec::new();
    if let (Some(m), Some(along)) = (medium.as_ref(), arrow) {
        if msproject::pipearrow::place_arrow(s, plan.page, m, a, b, mid, along).is_some() {
            extra.push("Fliesspfeil");
        }
    }
    if let (Some(m), true) = (medium.as_ref(), label) {
        if msproject::pipearrow::place_label(s, plan.page, m, a, b, mid).is_some() {
            extra.push("Kürzel");
        }
    }
    w.touch(plan.page);
    w.problems_cache = None;
    let what = plan.medium.clone().unwrap_or_else(|| "Leitung".into());
    out(w, true, format!("Rohr {what} gezeichnet ({} Teilstücke){}.", plan.path.len() - 1, if extra.is_empty() { String::new() } else { format!(", {}", extra.join(" und ")) }), vec![plan.page])
}

fn len2(a: P, b: P) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// Zustand des Rohr-Werkzeugs (`Tool::Pipe`): Medium, Optionen und der gesetzte Anfang.
#[derive(Clone, Debug, PartialEq)]
pub struct PipeTool {
    /// Name, Kürzel oder Nummer des Mediums (leer = gewöhnliche Leitung)
    pub medium: String,
    pub arrow: Option<bool>,
    pub label: bool,
    pub firma: Option<PathBuf>,
    /// gesetzter Anfang: Blatt und Punkt
    pub from: Option<(i64, P)>,
}

fn arrow_arg(args: &[(String, String)]) -> Result<Option<bool>, String> {
    match get(args, &["pfeil", "arrow"]).map(|v| v.trim().to_lowercase()) {
        None => Ok(None),
        Some(v) if matches!(v.as_str(), "vor" | "vorwaerts" | "vorwärts" | "ja") => Ok(Some(true)),
        Some(v) if matches!(v.as_str(), "rueck" | "rück" | "rueckwaerts" | "rückwärts") => Ok(Some(false)),
        Some(v) if matches!(v.as_str(), "" | "nein" | "aus") => Ok(None),
        Some(v) => Err(format!("Pfeil „{v}“: erwartet vor oder rueck.")),
    }
}

/// `pr.pipe` (Rohr): zeichnet ein Rohr im Stil eines Mediums von Punkt zu Punkt.
///
/// `arg`: `medium=Heizung Vorlauf` (Name, Kürzel `HV` oder Nummer der Auswahl; leer = gewöhnliche Leitung), `blatt=24`,
/// `von=x,y`, `nach=x,y` (Anschlüsse in 2 pt Nähe rasten ein), `pfeil=vor|rueck` (Fliesspfeil), `kuerzel=ja`,
/// `firma=<Ordner>` (Medientabelle). Ein Rückgängig-Schritt.
///
/// * Mit `von` und `nach`: das Rohr wird sofort gezeichnet (KI, Befehlszeile).
/// * Mit `medium=…` aber ohne `von`/`nach`: schaltet das Zeigerwerkzeug ein (`Tool::Pipe`, siehe `input_pipe`): Zeiger
///   bewegen zeigt den Weg, erster Klick setzt den Anfang, zweiter zeichnet, Esc beendet. `pfeil` und `kuerzel` gelten
///   für jedes Rohr des Werkzeugs.
/// * Ohne beides kommt eine Meldung statt eines Rohrs.
pub fn pipe(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let page = match page_arg(w, &args) {
        Ok(p) => p.unwrap_or(w.sel_page),
        Err(e) => return out(w, false, e, vec![]),
    };
    let firma = get(&args, &["firma", "company"]).map(str::trim).filter(|f| !f.is_empty()).map(PathBuf::from);
    let arrow = match arrow_arg(&args) {
        Ok(a) => a,
        Err(e) => return out(w, false, e, vec![]),
    };
    let label = get(&args, &["kuerzel", "kürzel", "label"]).map(crate::base::args::yes).unwrap_or(false);
    let (has_from, has_to) = (get(&args, &["von", "from", "start"]).is_some(), get(&args, &["nach", "to", "ende"]).is_some());
    if !has_from && !has_to {
        if let Some(medium) = get(&args, &["medium"]) {
            // Zeigerwerkzeug einschalten
            let table = w.media_table(firma.as_deref());
            let picked = match pick_medium(&table, medium) {
                Ok(m) => m,
                Err(e) => return out(w, false, e, vec![]),
            };
            if (arrow.is_some() || label) && picked.is_none() {
                return out(w, false, "Pfeil und Kürzel gehören zu einem Medium (medium=…).", vec![]);
            }
            let what = picked.map(|m| m.name.to_string()).unwrap_or_else(|| "Leitung".into());
            w.set_tool(crate::draw::tools::Tool::Pipe);
            w.tool.pipe = Some(PipeTool { medium: medium.trim().to_string(), arrow, label, firma, from: None });
            return out(w, true, format!("Rohr {what}: Anfang klicken, dann Ende klicken, weiter klicken zeichnet das nächste, Esc beendet."), vec![]);
        }
    }
    if w.session.as_ref().map(|s| !s.is_principle_sheet(page)).unwrap_or(true) {
        return out(w, false, format!("Blatt {page} ist kein Prinzipschema: Rohre gehören auf ein Prinzip-Blatt."), vec![]);
    }
    let (from, to) = match (xy(&args, &["von", "from", "start"]), xy(&args, &["nach", "to", "ende"])) {
        (Ok(Some(a)), Ok(Some(b))) => (a, b),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
        _ => return out(w, false, "ROHR braucht Anfang und Ende (von=x,y;nach=x,y) und ein Medium (medium=…).", vec![]),
    };
    let plan = match pipe_plan(w, page, from, to, get(&args, &["medium"]), firma.as_deref()) {
        Ok(p) => p,
        Err(e) => return out(w, false, e, vec![]),
    };
    apply_pipe(w, &plan, arrow, label, firma.as_deref())
}

impl Workspace {
    /// Zeiger auf einen Rohranschluss in Reichweite (`tol` × 2), sonst Fang und Raster des Blatts.
    fn pipe_point(&self, page: i64, raw: P, tol: f64) -> P {
        let reach = tol * 2.0;
        let near = self.session.as_ref().map(|s| s.port_points(page)).unwrap_or_default().into_iter().map(|(q, _)| (len2(q, raw), q)).filter(|(d, _)| *d <= reach * reach).min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((_, q)) => q,
            None => self.snap_point(page, raw, tol).0,
        }
    }

    /// Rohr-Werkzeug: Vorschau des Wegs unter dem Zeiger, erster Klick setzt den Anfang, zweiter zeichnet das Rohr
    /// (ein Rückgängig-Schritt), Esc beendet.
    pub(crate) fn input_pipe(&mut self, ev: &crate::draw::tools::InputEv, out: &mut crate::draw::tools::InputOut) {
        let Some(tool) = self.tool.pipe.clone() else { return };
        let on_principle = self.session.as_ref().map(|s| s.is_principle_sheet(ev.page)).unwrap_or(false);
        match ev.kind.as_str() {
            "move" => {
                if !on_principle {
                    out.hint = Some("Rohre gehören auf ein Prinzip-Blatt.".into());
                    return;
                }
                let at = self.pipe_point(ev.page, [ev.x, ev.y], ev.tol);
                out.snap = Some(at);
                if let Some((_, from)) = tool.from.filter(|f| f.0 == ev.page) {
                    match pipe_plan(self, ev.page, from, at, Some(&tool.medium), tool.firma.as_deref()) {
                        Ok(plan) => out.preview = plan.path.windows(2).filter(|s| s[0] != s[1]).map(|s| [s[0][0], s[0][1], s[1][0], s[1][1]]).collect(),
                        Err(e) => out.hint = Some(e),
                    }
                }
            }
            "down" => {
                if !on_principle {
                    self.set_message(format!("Blatt {} ist kein Prinzipschema: Rohre gehören auf ein Prinzip-Blatt.", ev.page));
                    return;
                }
                let at = self.pipe_point(ev.page, [ev.x, ev.y], ev.tol);
                out.snap = Some(at);
                match tool.from {
                    Some((pg, from)) if pg == ev.page => match pipe_plan(self, ev.page, from, at, Some(&tool.medium), tool.firma.as_deref()) {
                        Ok(plan) => {
                            let r = apply_pipe(self, &plan, tool.arrow, tool.label, tool.firma.as_deref());
                            if r.ok {
                                out.committed = Some(self.gen);
                                if let Some(t) = self.tool.pipe.as_mut() {
                                    t.from = None;
                                }
                            }
                            self.set_message(r.message);
                        }
                        Err(e) => self.set_message(e),
                    },
                    _ => {
                        if let Some(t) = self.tool.pipe.as_mut() {
                            t.from = Some((ev.page, at));
                        }
                        self.set_message("Rohr: Ende klicken (Esc beendet).");
                    }
                }
            }
            "cancel" => {
                self.set_tool(crate::draw::tools::Tool::Select);
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}
