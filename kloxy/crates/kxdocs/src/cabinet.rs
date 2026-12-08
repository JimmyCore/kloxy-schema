//! Cabinet views: a sheet „Schaltkasten“ per place (`+place`) with housing, DIN rails and ducts; the devices of the place
//! stand on the rails. Adding a view, completing it with missing devices, moving a device to another position or rail,
//! planning a move on a snapshot (preview of the rails afterwards) and where devices and rails are on the sheet for
//! dragging with the mouse. The domain logic is `kxewf::session::{cabview_new, cabview_edit, cabview_update}`.

use kxewf::session::{CabMove, Session};
use serde::{Deserialize, Serialize};

pub const NOT_A_PROJECT: &str = "Die Schaltschrank-Ansicht gibt es nur in Projekten (.ewf).";

pub fn clean_ort(s: &str) -> String {
    s.trim().trim_start_matches('+').trim().to_string()
}

// ================================================================== data for the UI

/// A device (with its part devices) on a rail.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabGroupInfo {
    /// number of the main device
    pub sym: kxmodel::PlacementId,
    pub tag: String,
    pub typ: String,
    pub width_mm: f64,
}

/// A DIN rail.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabRailInfo {
    /// from 0
    pub index: usize,
    pub length_mm: f64,
    pub used_mm: f64,
    /// more devices than room
    pub over: bool,
    pub groups: Vec<CabGroupInfo>,
}

/// A cabinet view (one place).
#[derive(Serialize, Clone, Debug)]
pub struct CabViewInfo {
    pub ort: String,
    /// sheet with the view (0 = not found)
    pub page: i64,
    pub rails: Vec<CabRailInfo>,
    /// error reading the rails (empty: fine)
    pub error: String,
}

/// A housing to choose when adding a view.
#[derive(Serialize, Clone, Debug)]
pub struct HousingInfo {
    pub id: String,
    pub name: String,
    pub group: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct CabinetOverview {
    pub is_project: bool,
    pub views: Vec<CabViewInfo>,
    /// places of sheets and devices without a view yet (suggested when adding)
    pub free_orts: Vec<String>,
    /// a form for new sheets exists
    pub form_ok: bool,
}

/// Result of a change: message, changed sheets and the new state.
#[derive(Serialize, Clone, Debug)]
pub struct CabinetOut {
    pub message: String,
    pub changed: Vec<i64>,
    /// sheet of the new view (when adding)
    pub page: Option<i64>,
    pub overview: CabinetOverview,
}

fn rail_infos(rails: Vec<kxewf::session::CabRail>) -> Vec<CabRailInfo> {
    rails
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let used = r.used_mm();
            CabRailInfo {
                index: i,
                length_mm: r.length_mm,
                used_mm: used,
                over: used > r.length_mm + 0.01,
                groups: r.groups.into_iter().map(|g| CabGroupInfo { sym: g.sym, tag: g.tag, typ: g.typ, width_mm: g.width_mm }).collect(),
            }
        })
        .collect()
}

/// How a move is meant.
#[derive(Deserialize, Clone, Debug)]
pub struct MoveReq {
    pub ort: String,
    /// number of the device (or of one of its part devices)
    pub sym: kxmodel::PlacementId,
    /// `left`, `right`, `rail` (to the end of rail `rail`) or `at` (at position `index` of rail `rail`)
    pub mode: String,
    #[serde(default)]
    pub rail: usize,
    #[serde(default)]
    pub index: usize,
}

impl MoveReq {
    pub fn mv(&self) -> Result<CabMove, String> {
        Ok(match self.mode.trim().to_lowercase().as_str() {
            "left" | "links" => CabMove::Left,
            "right" | "rechts" => CabMove::Right,
            "rail" | "schiene" | "end" | "ende" => CabMove::ToRail(self.rail),
            "at" | "platz" | "stelle" => CabMove::ToRailAt(self.rail, self.index),
            other => return Err(format!("Unbekannte Art des Verschiebens „{other}“: left, right, rail, at.")),
        })
    }
}

/// How the rails would look after the move.
#[derive(Serialize, Clone, Debug)]
pub struct MovePlan {
    pub ok: bool,
    pub error: String,
    pub tag: String,
    /// rail before and after the move (from 0)
    pub from_rail: usize,
    pub to_rail: usize,
    /// position on the target rail (from 0)
    pub position: usize,
    /// nothing would change
    pub same: bool,
    /// the target rail would be too full
    pub overfull: bool,
    pub rails: Vec<CabRailInfo>,
}

// ================================================================== pointer (dragging with the mouse)

/// A device (or part device) on the sheet.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabDevBox {
    pub sym: kxmodel::PlacementId,
    pub master: kxmodel::PlacementId,
    pub tag: String,
    /// from 0
    pub rail: usize,
    /// `[x0, y0, x1, y1]` in sheet points
    pub rect: [f64; 4],
}

/// Where rails and devices of a view are on the sheet.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CabGeo {
    pub ort: String,
    pub bounds: [f64; 4],
    pub rails: Vec<[f64; 4]>,
    pub devices: Vec<CabDevBox>,
}

/// The device under the pointer.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabHit {
    pub ort: String,
    pub master: kxmodel::PlacementId,
    pub tag: String,
    /// outline of the device with its part devices
    pub rect: [f64; 4],
}

/// Where a dragged device would drop.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CabTarget {
    /// rail from 0
    pub rail: usize,
    /// this many other devices stand before it
    pub index: usize,
    /// x of the insert mark
    pub x: f64,
    /// frame of the target rail
    pub rail_rect: [f64; 4],
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn contains(r: [f64; 4], p: [f64; 2], pad: f64) -> bool {
    p[0] >= r[0] - pad && p[0] <= r[2] + pad && p[1] >= r[1] - pad && p[1] <= r[3] + pad
}

fn group_rect(g: &CabGeo, master: kxmodel::PlacementId) -> Option<[f64; 4]> {
    g.devices.iter().filter(|d| d.master == master).map(|d| d.rect).reduce(union)
}

/// Device (main device) under a point.
pub fn device_at(geo: &[CabGeo], p: [f64; 2]) -> Option<CabHit> {
    for g in geo {
        // part devices stand beside their main device: check the single entries
        if let Some(d) = g.devices.iter().find(|d| contains(d.rect, p, 0.5)) {
            let rect = group_rect(g, d.master).unwrap_or(d.rect);
            let tag = g.devices.iter().find(|x| x.sym == d.master).map(|x| x.tag.clone()).unwrap_or_else(|| d.tag.clone());
            return Some(CabHit { ort: g.ort.clone(), master: d.master, tag, rect });
        }
    }
    None
}

/// Rail and position for a point: the rail whose middle is closest in height, and how many other devices are
/// left of the point. `None` when the point is too far from every rail.
pub fn target_at(g: &CabGeo, master: kxmodel::PlacementId, p: [f64; 2]) -> Option<CabTarget> {
    let (ri, r) = g.rails.iter().enumerate().min_by(|a, b| {
        let da = ((a.1[1] + a.1[3]) / 2.0 - p[1]).abs();
        let db = ((b.1[1] + b.1[3]) / 2.0 - p[1]).abs();
        da.total_cmp(&db)
    })?;
    if p[1] < r[1] - 90.0 || p[1] > r[3] + 90.0 {
        return None;
    }
    let mut groups: Vec<(kxmodel::PlacementId, [f64; 4])> = Vec::new();
    for d in g.devices.iter().filter(|d| d.rail == ri && d.master != master) {
        match groups.iter_mut().find(|x| x.0 == d.master) {
            Some(x) => x.1 = union(x.1, d.rect),
            None => groups.push((d.master, d.rect)),
        }
    }
    groups.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let index = groups.iter().filter(|x| (x.1[0] + x.1[2]) / 2.0 < p[0]).count();
    let x = match groups.get(index) {
        Some(x) => x.1[0],
        None => groups.last().map(|x| x.1[2]).unwrap_or(r[0]),
    };
    Some(CabTarget { rail: ri, index, x, rail_rect: *r })
}

/// Sheet that carries the view of `ort`.
pub fn page_of(s: &Session, ort: &str) -> Option<i64> {
    let ort = clean_ort(ort);
    s.page_nums().into_iter().find(|n| s.model(*n).is_some_and(|m| m.works().any(|t| t.place == ort)))
}

/// Places with views and their rails, and places without a view yet. `form_ok`: a form for new sheets exists.
pub fn overview(s: &mut Session, form_ok: bool) -> CabinetOverview {
    if s.project().is_none() {
        return CabinetOverview { is_project: false, views: vec![], free_orts: vec![], form_ok: false };
    }
    let orts = s.cabinet_orts();
    let mut views = Vec::new();
    for ort in &orts {
        let page = page_of(s, ort).unwrap_or(0);
        let (rails, error) = match s.cabinet_layout(ort) {
            Ok(r) => (rail_infos(r), String::new()),
            Err(e) => (vec![], e),
        };
        views.push(CabViewInfo { ort: ort.clone(), page, rails, error });
    }
    // places of sheets that have no view yet
    let mut free: Vec<String> = Vec::new();
    for n in s.page_nums() {
        if let Some(ps) = s.page_settings(n) {
            let o = ps.ort.trim().trim_matches('-').trim_start_matches('+').to_string();
            if !o.is_empty() && !orts.contains(&o) && !free.contains(&o) {
                free.push(o);
            }
        }
    }
    free.sort();
    CabinetOverview { is_project: true, views, free_orts: free, form_ok }
}

/// Message after adding a view.
pub fn added_message(ort: &str, num: i64, u: &kxewf::session::CabinetUpdate) -> String {
    format!(
        "Schaltschrank-Ansicht für +{ort} als Blatt {num} angelegt, {} Geräte auf den Schienen{}.",
        u.added.len(),
        if u.too_wide.is_empty() { String::new() } else { format!(" (zu breit für die Schiene: {})", u.too_wide.join(", ")) }
    )
}

/// Completes the views of `orts` with missing devices. Returns the number of devices added and a message per place.
pub fn update(s: &mut Session, orts: &[String]) -> Result<(usize, String), String> {
    let mut parts: Vec<String> = Vec::new();
    let mut added = 0;
    for ort in orts {
        let u = s.update_cabinet(ort)?;
        if u.added.is_empty() {
            parts.push(format!("+{ort}: nichts zu ergänzen"));
            continue;
        }
        added += u.added.len();
        let list: Vec<String> = u.added.iter().take(6).map(|(t, _, r)| format!("-{t} auf Schiene {r}")).collect();
        let more = if u.added.len() > 6 { format!(" und {} weitere", u.added.len() - 6) } else { String::new() };
        let full = if u.too_wide.is_empty() { String::new() } else { format!(" (zu breit für die Schiene: {})", u.too_wide.join(", ")) };
        parts.push(format!("+{ort}: {}{more}{full}", list.join(", ")));
    }
    Ok((added, parts.join(", ")))
}

/// Tag of a device of the view (empty when it is not there).
pub fn tag_of(s: &mut Session, ort: &str, sym: kxmodel::PlacementId) -> String {
    match s.cabinet_layout(ort) {
        Ok(rails) => rails.iter().flat_map(|r| r.groups.iter()).find(|g| g.sym == sym).map(|g| g.tag.clone()).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// Message after moving a device.
pub fn moved_message(tag: &str, mv: CabMove) -> String {
    let what = match mv {
        CabMove::Left => "nach links gesetzt".to_string(),
        CabMove::Right => "nach rechts gesetzt".to_string(),
        CabMove::ToRail(t) | CabMove::ToRailAt(t, _) => format!("auf Schiene {} gesetzt", t + 1),
    };
    format!("-{tag} {what}.")
}

/// Works the move through and restores the state: preview of the rails afterwards. Neither the schema nor the undo
/// history change.
pub fn plan_move(s: &mut Session, req: &MoveReq) -> MovePlan {
    let fail = |e: String| MovePlan { ok: false, error: e, tag: String::new(), from_rail: 0, to_rail: 0, position: 0, same: false, overfull: false, rails: vec![] };
    let ort = clean_ort(&req.ort);
    let mv = match req.mv() {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let before = match s.cabinet_layout(&ort) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let find = |rails: &[kxewf::session::CabRail], sym: kxmodel::PlacementId| -> Option<(usize, usize, String)> {
        rails.iter().enumerate().find_map(|(ri, r)| r.groups.iter().position(|g| g.sym == sym).map(|gi| (ri, gi, r.groups[gi].tag.clone())))
    };
    // the device may be named by a part device: the main device stands in the view
    let Some((from_rail, from_pos, tag)) = find(&before, req.sym) else { return fail("Das Gerät steht auf keiner Schiene (oder hat keine Maße).".into()) };
    let main_sym = before[from_rail].groups[from_pos].sym;
    let snap = s.snapshot();
    let r = s.move_cabinet_device(&ort, main_sym, mv);
    let after = s.cabinet_layout(&ort);
    s.restore_exact(snap);
    if let Err(e) = r {
        return MovePlan { ok: false, error: e, tag, from_rail, to_rail: from_rail, position: from_pos, same: false, overfull: false, rails: rail_infos(before) };
    }
    let after = match after {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let (to_rail, position, _) = find(&after, main_sym).unwrap_or((from_rail, from_pos, String::new()));
    let overfull = after.get(to_rail).map(|r| r.used_mm() > r.length_mm + 0.01).unwrap_or(false);
    let same = after == before;
    MovePlan { ok: true, error: String::new(), tag, from_rail, to_rail, position, same, overfull, rails: rail_infos(after) }
}

/// Rails and devices of a sheet in sheet points (for dragging with the mouse).
pub fn geometry(s: &Session, page: i64) -> Vec<CabGeo> {
    s.cabinet_geometry(page)
        .into_iter()
        .map(|g| CabGeo {
            ort: g.ort,
            bounds: g.bounds,
            rails: g.rails,
            devices: g.devices.into_iter().map(|d| CabDevBox { sym: d.sym, master: d.master, tag: d.tag, rail: d.rail, rect: d.rect }).collect(),
        })
        .collect()
}
