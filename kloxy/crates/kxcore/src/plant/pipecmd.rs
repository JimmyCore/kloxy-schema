//! Pipes in the principle schematic: media, connection points, pipe plan, `pr.pipe` and the pipe tool. Belongs to
//! `principle.rs` (unit, catalog, data points); `principle` passes on all public names.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::principle::*;
use crate::workspace::Workspace;
use kxewf::session::Session;
use kxsdk::principle::media::{self, MediaTable, Medium};
use kxsdk::wiring::linemode::LineMode;
use serde::Serialize;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

// ------------------------------------------------------------------ Pipe

/// A medium to choose for the pipe (media table of the company, else the built-in list).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MediumInfo {
    /// 1-based, 0 is the plain line
    pub index: usize,
    pub name: String,
    pub short: String,
    pub group: String,
    /// `#RRGGBB`
    pub color: String,
    pub size: f64,
    pub dash: String,
}

/// The media to choose at the pipe tool. `firma`: company folder with `Medien.json` (`None` = default folder).
pub fn media(firma: Option<&Path>) -> Vec<MediumInfo> {
    let dir = firma.map(Path::to_path_buf).unwrap_or_else(crate::base::settings::media_dir);
    MediaTable::load(&dir)
        .media
        .iter()
        .enumerate()
        .map(|(i, m)| MediumInfo {
            index: i + 1,
            name: m.name.to_string(),
            short: m.short.to_string(),
            group: m.group.to_string(),
            color: format!("#{:06X}", m.rgb),
            size: m.size,
            dash: m.dash.to_string(),
        })
        .collect()
}

pub(crate) fn pick_medium(table: &MediaTable, key: &str) -> Result<Option<Medium>, String> {
    let k = key.trim();
    if k.is_empty() || matches!(k.to_lowercase().as_str(), "leitung" | "elektro" | "0") {
        return Ok(None);
    }
    let found = table
        .media
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(k))
        .or_else(|| table.media.iter().find(|m| m.short.eq_ignore_ascii_case(k)))
        .or_else(|| k.parse::<usize>().ok().and_then(|i| i.checked_sub(1)).and_then(|i| table.media.get(i)));
    match found {
        Some(m) => Ok(Some(m.clone())),
        None => Err(format!("Medium „{k}“ gibt es nicht. Vorhanden: {}.", table.media.iter().map(|m| m.name.as_ref()).collect::<Vec<_>>().join(", "))),
    }
}

/// A pipe connection on the page (`sPnt` of a principle symbol): point and symbol number.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PipePort {
    pub pt: P,
    /// representation the connection belongs to (none: not found)
    pub sym: Option<kxmodel::PlacementId>,
}

/// Pipe connections of the principle symbols on a page (the pipe snaps to them).
pub fn pipe_ports(w: &Workspace, page: i64) -> Vec<PipePort> {
    w.doc.session.as_ref().map(|s| s.port_points(page).into_iter().map(|(pt, sym)| PipePort { pt, sym }).collect()).unwrap_or_default()
}

/// Frame `[x0 y0 x1 y1]` of symbol `sym` on the page.
fn sym_frame(s: &Session, page: i64, sym: kxmodel::PlacementId) -> Option<[f64; 4]> {
    s.model(page)?.placement(sym)?.frame
}

/// The route of a pipe before it is drawn.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PipePlan {
    pub page: i64,
    /// name of the medium (`None` = plain line)
    pub medium: Option<String>,
    /// corner points from start to end (on the grid, snapped to connections)
    pub path: Vec<P>,
    pub from_port: bool,
    pub to_port: bool,
}

/// Plans a pipe between two points (pointer input of the pipe tool, or `von`/`nach` of the command): ends close to
/// a pipe connection (2 pt) snap to it; between two connections the pipe leaves and reaches the symbols straight
/// (`pipearrow::route_ports`), else the line mode of the core applies. Changes nothing.
pub fn pipe_plan(w: &mut Workspace, page: i64, from: P, to: P, medium: Option<&str>, firma: Option<&Path>) -> Result<PipePlan, String> {
    let s = w.doc.session.as_ref().ok_or("Kein Schema geöffnet.")?;
    if s.doc(page).is_none() {
        return Err(format!("Blatt {page} gibt es nicht."));
    }
    let table = w.tool.media.table(firma);
    let m = pick_medium(&table, medium.unwrap_or(""))?;
    let ports = s.port_points(page);
    let snap = |p: P| ports.iter().find(|(q, _)| (q[0] - p[0]).abs() <= 2.0 && (q[1] - p[1]).abs() <= 2.0).map(|(q, sym)| (*q, *sym));
    let (a, sa) = snap(from).unwrap_or((from, None));
    let (c, sc) = snap(to).unwrap_or((to, None));
    if (a[0] - c[0]).abs() < 0.01 && (a[1] - c[1]).abs() < 0.01 {
        return Err("Anfang und Ende des Rohrs liegen übereinander.".into());
    }
    let mode = w.line_mode();
    let (grid, _) = w.grid_of(page);
    let s = w.doc.session.as_ref().expect("Schema offen: weiter oben in dieser Funktion geprüft");
    let facing = |p: P, sym: Option<kxmodel::PlacementId>| sym.and_then(|sy| sym_frame(s, page, sy)).and_then(|b| kxsdk::principle::arrows::facing_of(b, p, 3.0));
    let path = match (facing(a, sa), facing(c, sc)) {
        (Some(da), Some(dc)) if mode != LineMode::Free => kxsdk::principle::arrows::route_ports(a, da, c, dc, grid),
        _ => {
            let obstacles = if mode == LineMode::Auto {
                let items = w.doc.page_items(page);
                w.doc.session.as_ref().and_then(|s| s.model(page)).map(|m| kxsdk::geom::device_frames(&m, &items)).unwrap_or_default()
            } else {
                Vec::new()
            };
            kxsdk::wiring::linemode::route(mode, false, a, c, &obstacles, grid)
        }
    };
    Ok(PipePlan { page, medium: m.map(|m| m.name.to_string()), path, from_port: sa.is_some(), to_port: sc.is_some() })
}

/// Draws a planned pipe: one line per segment in the style of the medium, junctions at branches. `arrow`:
/// `Some(true)` flow arrow from start → end on the longest segment, `Some(false)` the other way;
/// `label`: short name of the medium beside it. One undo step.
pub fn apply_pipe(w: &mut Workspace, plan: &PipePlan, arrow: Option<bool>, label: bool, firma: Option<&Path>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if plan.path.len() < 2 {
        return out(w, false, "Das Rohr hat keinen Weg.", vec![]);
    }
    let table = w.tool.media.table(firma);
    let medium = match pick_medium(&table, plan.medium.as_deref().unwrap_or("")) {
        Ok(m) => m,
        Err(e) => return out(w, false, e, vec![]),
    };
    if (arrow.is_some() || label) && medium.is_none() {
        return out(w, false, "Pfeil und Kürzel gehören zu einem Medium (medium=…).", vec![]);
    }
    let style = medium.as_ref().map(media::style).unwrap_or_else(kxewf::session::default_line_style);
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft");
    let mut new = Vec::new();
    for seg in plan.path.windows(2) {
        if seg[0] != seg[1] {
            new.extend(s.add_line(plan.page, seg[0], seg[1], &style));
        }
    }
    if new.is_empty() {
        w.doc.drop_checkpoint();
        return out(w, false, "Es konnte kein Rohr gezeichnet werden.", vec![]);
    }
    s.auto_junctions(plan.page, &new);
    // the longest straight segment carries arrow and short name
    let (a, b) = plan.path.windows(2).max_by(|x, y| len2(x[0], x[1]).total_cmp(&len2(y[0], y[1]))).map(|x| (x[0], x[1])).expect("mindestens ein Abschnitt: new war oben nicht leer");
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut extra = Vec::new();
    if let (Some(m), Some(along)) = (medium.as_ref(), arrow) {
        if kxsdk::principle::arrows::place_arrow(s, plan.page, m, a, b, mid, along).is_some() {
            extra.push("Fliesspfeil");
        }
    }
    if let (Some(m), true) = (medium.as_ref(), label) {
        if kxsdk::principle::arrows::place_label(s, plan.page, m, a, b, mid).is_some() {
            extra.push("Kürzel");
        }
    }
    w.doc.touch(plan.page);
    w.doc.lists.problems = None;
    let what = plan.medium.clone().unwrap_or_else(|| "Leitung".into());
    out(w, true, format!("Rohr {what} gezeichnet ({} Teilstücke){}.", plan.path.len() - 1, if extra.is_empty() { String::new() } else { format!(", {}", extra.join(" und ")) }), vec![plan.page])
}

fn len2(a: P, b: P) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// State of the pipe tool (`Tool::Pipe`): medium, options and the start set.
#[derive(Clone, Debug, PartialEq)]
pub struct PipeTool {
    /// name, short name or number of the medium (empty = plain line)
    pub medium: String,
    pub arrow: Option<bool>,
    pub label: bool,
    pub firma: Option<PathBuf>,
    /// start set: page and point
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

/// `pr.pipe` (pipe): draws a pipe in the style of a medium from point to point.
///
/// `arg`: `medium=Heizung Vorlauf` (name, short name `HV` or number in the choice; empty = plain line), `blatt=24`,
/// `von=x,y`, `nach=x,y` (connections within 2 pt snap), `pfeil=vor|rueck` (flow arrow), `kuerzel=ja`,
/// `firma=<folder>` (media table). One undo step.
///
/// * With `von` and `nach`: the pipe is drawn at once (AI, command line).
/// * With `medium=…` but without `von`/`nach`: switches the pointer tool on (`Tool::Pipe`, see `input_pipe`): moving the
///   pointer shows the route, the first click sets the start, the second draws, Esc ends. `pfeil` and `kuerzel` apply
///   to every pipe of the tool.
/// * Without both a message comes instead of a pipe.
pub fn pipe(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let page = match page_arg(w, &args) {
        Ok(p) => p.unwrap_or(w.view.sel_page()),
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
            // switch the pointer tool on
            let table = w.tool.media.table(firma.as_deref());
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
    if w.doc.session.as_ref().map(|s| !s.is_principle_sheet(page)).unwrap_or(true) {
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
    /// Pointer onto a pipe connection within reach (`tol` × 2), else snap and grid of the page.
    fn pipe_point(&self, page: i64, raw: P, tol: f64) -> P {
        let reach = tol * 2.0;
        let near = self
            .doc
            .session
            .as_ref()
            .map(|s| s.port_points(page))
            .unwrap_or_default()
            .into_iter()
            .map(|(q, _)| (len2(q, raw), q))
            .filter(|(d, _)| *d <= reach * reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((_, q)) => q,
            None => self.snap_point(page, raw, tol).0,
        }
    }

    /// Pipe tool: preview of the route under the pointer, the first click sets the start, the second draws the pipe
    /// (one undo step), Esc ends.
    pub(crate) fn input_pipe(&mut self, ev: &crate::draw::tools::InputEv, out: &mut crate::draw::tools::InputOut) {
        let Some(tool) = self.tool.pipe.clone() else { return };
        let on_principle = self.doc.session.as_ref().map(|s| s.is_principle_sheet(ev.page)).unwrap_or(false);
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
                                out.committed = Some(self.doc.gen);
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

/// State of a file: modification time and size.
type FileStamp = Option<(std::time::SystemTime, u64)>;

/// Media table of the pipe tool, read again only when `Medien.json` changes (the tool asks on every mouse move).
#[derive(Default)]
pub(crate) struct MediaCache {
    /// folder, state of its media file and the table
    held: RefCell<Option<(PathBuf, FileStamp, Rc<MediaTable>)>>,
    /// real reads from disk (check hook for tests)
    loads: Cell<u32>,
}

impl MediaCache {
    /// Media table of the company folder `firma` (`None` = default folder).
    pub(crate) fn table(&self, firma: Option<&Path>) -> Rc<MediaTable> {
        let dir = firma.map(Path::to_path_buf).unwrap_or_else(crate::base::settings::media_dir);
        let stamp = std::fs::metadata(media::table_path(&dir)).ok().and_then(|m| m.modified().ok().map(|t| (t, m.len())));
        if let Some((d, s, table)) = self.held.borrow().as_ref() {
            if *d == dir && *s == stamp {
                return table.clone();
            }
        }
        self.loads.set(self.loads.get() + 1);
        let table = Rc::new(MediaTable::load(&dir));
        *self.held.borrow_mut() = Some((dir, stamp, table.clone()));
        table
    }

    pub(crate) fn loads(&self) -> u32 {
        self.loads.get()
    }
}
