//! Feedback in the select tool: what is under the pointer and what a click would do with it (pointer), and the anchor points of the
//! selection (pins and frame corners of the selected devices). The core decides, the UI only draws.
//!
//! Pointer (`InputOut::cursor`), exactly after what a click there would do (`wire_grab`, `pick`): `move` over an object that
//! can be dragged as a whole; `grip` over an end or bend of a wire (dragging reroutes it); `slide-x` / `slide-y`
//! over a wire piece (dragging moves it sideways, a vertical piece horizontally and vice versa); `locked` over a
//! locked object. Without a value the ordinary arrow (also with Shift: the click then only adds or removes).

use crate::base::geometry::hit_near;
use crate::draw::tools::{InputEv, InputOut};
use crate::draw::wires::Grab;
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use std::cell::RefCell;

/// A field of the title block under the pointer (date, project, title, logo …): where it is, what it shows and which dialog changes it.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct FormField {
    /// frame (x0, y0, x1, y1) in page coordinates
    pub rect: [f64; 4],
    /// name of the field ("Projekt", "Blatttitel", "Erstellt" …)
    pub label: String,
    /// what the field shows
    pub value: String,
    /// command that opens the value: `sheet.props` (page), `proj.data` (project), `proj.company` (company, logo)
    pub cmd: &'static str,
    /// id of the field (`Pge_cre_dd.MM.yy`, `Pro_1`, `0` for a free field …); empty for the logo
    pub key: String,
    /// frame of the field object (x, y, width, height): a free field is found on all pages through it
    pub obj_rect: [f64; 4],
    /// can be changed directly at the field (`form.field`); else the click opens the dialog
    pub editable: bool,
}

/// Fields that can be changed directly on the title block (`form.field`).
fn editable_key(k: &str) -> bool {
    let k = k.trim();
    k == "0" || k.starts_with("Pge_cre") || matches!(k, "Pge_tit_0" | "Pge_idx" | "Pge_anl" | "Pge_ort" | "Pro_0" | "Pro_1" | "Pro_2")
}

/// Date from the input: `22.09.14`, `22.9.2014`, `2014-09-22`. Returns yyyy-mm-dd.
fn parse_date(s: &str) -> Option<String> {
    let s = s.trim();
    let (y, m, d) = if let Some((y, rest)) = s.split_once('-') {
        let (m, d) = rest.split_once('-')?;
        (y.trim().parse::<i32>().ok()?, m.trim().parse::<u32>().ok()?, d.trim().parse::<u32>().ok()?)
    } else {
        let v: Vec<&str> = s.split('.').map(str::trim).filter(|x| !x.is_empty()).collect();
        if v.len() != 3 {
            return None;
        }
        let y: i32 = v[2].parse().ok()?;
        (if v[2].len() <= 2 { 2000 + y } else { y }, v[1].parse().ok()?, v[0].parse().ok()?)
    };
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (1900..=2200).contains(&y)).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// `form.field` on a kloxy schematic: the title and the index of a sheet go through its head. The other fields need
/// the EWF session: plant and place move the tags of the devices, created date and project texts have no operation
/// in the model, free fields are found by their frame in the EWF objects.
fn form_field_kloxy(w: &mut Workspace, num: i64, key: &str, value: &str) -> crate::commands::CommandOut {
    use crate::out::out;
    use kxmodel::edit::{EditError, SheetEdit};
    let patch = match key {
        "Pge_tit_0" => kxplant::structure::PagePatch { title: Some(value.to_string()), ..Default::default() },
        "Pge_idx" => kxplant::structure::PagePatch { idx: Some(value.to_string()), ..Default::default() },
        _ => return out(w, false, "Das lässt sich in einem kloxy-Projekt bisher nur für den Titel und den Index ändern.", vec![]),
    };
    let done = w.doc.edit(num, |s| {
        let sheet = s.open_sheet(num).ok_or_else(|| EditError::Refused(format!("Blatt {num} gibt es nicht.")))?;
        let cur = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
        let Some(head) = kxplant::structure::plan_head(&cur, &patch).map_err(EditError::Refused)? else { return Ok(false) };
        s.apply_sheet(&SheetEdit::SetHead { sheet, head })?;
        Ok(true)
    });
    match done {
        Ok(d) if d.value => {
            let all = w.doc.page_nums();
            out(w, true, format!("Blatt {num} geändert."), all)
        }
        Ok(_) => out(w, true, "Blatt unverändert.", vec![]),
        Err(e) => out(w, false, e.to_string(), vec![]),
    }
}

/// Command `form.field`: change a field of the title block directly. Argument `blatt=N;feld=<id>;rect=x,y,b,h;wert=…`.
/// Free fields (id 0) apply on all pages with this field, page values to the page, project values to the project.
pub fn form_field_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    use crate::out::out;
    let a = crate::base::args::parse_args(arg);
    let get = |k: &str| a.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
    let Some(key) = get("feld") else { return out(w, false, "Kein Feld angegeben.", vec![]) };
    let value = get("wert").unwrap_or_default().trim().to_string();
    let num = get("blatt").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(w.view.sel_page());
    if w.doc.session.is_none() {
        return form_field_kloxy(w, num, key.trim(), &value);
    }
    if w.doc.session.as_ref().and_then(|s| s.project()).is_none() {
        return out(w, false, "Felder des Schriftfelds gibt es nur in einem Projekt.", vec![]);
    }
    let key = key.trim().to_string();
    // page values through the page properties (the same checks)
    let patch = |t: Option<String>, anl: Option<String>, ort: Option<String>, idx: Option<String>| kxplant::structure::PagePatch { title: t, anl, ort, idx };
    let page_patch = match key.as_str() {
        "Pge_tit_0" => Some(patch(Some(value.clone()), None, None, None)),
        "Pge_idx" => Some(patch(None, None, None, Some(value.clone()))),
        "Pge_anl" => Some(patch(None, Some(value.trim_start_matches('=').to_string()), None, None)),
        "Pge_ort" => Some(patch(None, None, Some(value.trim_start_matches('+').to_string()), None)),
        _ => None,
    };
    if let Some(p) = page_patch {
        return match w.page_props_set(num, &p) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    let all: Vec<i64> = w.doc.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default();
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("Projekt offen: oben geprüft");
    let r: Result<bool, String> = if key.starts_with("Pge_cre") {
        match parse_date(&value) {
            Some(iso) => Ok(s.set_page_created(num, &iso)),
            None => Err(format!("„{value}“ ist kein Datum (z. B. 22.09.14 oder 2014-09-22).")),
        }
    } else if let Some(i) = ["Pro_0", "Pro_1", "Pro_2"].iter().position(|k| *k == key) {
        s.set_project_header(i, &value).map_err(|e| e.to_string())
    } else if key == "0" {
        let v: Vec<f64> = get("rect").unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() < 4 {
            Err("Lage des Felds fehlt.".into())
        } else {
            s.apply_field_values(&[([v[0], v[1], v[2], v[3]], value.clone())]).map(|n| n > 0).map_err(|e| e.to_string())
        }
    } else {
        Err("Dieses Feld lässt sich hier nicht ändern; der Dialog öffnet es.".into())
    };
    match r {
        Ok(true) => {
            for p in &all {
                w.doc.touch(*p);
            }
            out(w, true, format!("Schriftfeld geändert: {}", if value.is_empty() { "(leer)" } else { &value }), all)
        }
        Ok(false) => {
            w.doc.drop_checkpoint();
            out(w, true, "Schriftfeld unverändert.", vec![])
        }
        Err(e) => {
            w.doc.drop_checkpoint();
            out(w, false, e, vec![])
        }
    }
}

/// Name and dialog for a field id of the form (`Pge_…` page, `Pro_…` project, `Fir_…` company).
fn field_meaning(key: &str) -> (String, &'static str) {
    let k = key.trim();
    let name = match k {
        "Pge_num" => "Blattnummer",
        "Pge_lst" => "Letztes Blatt",
        "Pge_idx" => "Index",
        "Pge_tit_0" => "Blatttitel",
        "Pge_tit_1" => "Blatttitel, 2. Zeile",
        "Pge_anl" => "=Anlage",
        "Pge_ort" => "+Ort",
        "Pro_0" => "Projektnummer",
        "Pro_1" => "Projekt",
        "Pro_2" => "Projekt, 3. Zeile",
        _ if k.starts_with("Pge_cre") => "Erstellt am",
        _ if k.starts_with("Pge_mod") || k.starts_with("Pge_chg") => "Geändert am",
        _ if k.starts_with("Pro_") => "Projektangabe",
        _ if k.starts_with("Fir") || k.starts_with("Com") => "Firma",
        "0" => "Freies Feld",
        _ => "Feld",
    };
    let cmd = if k.starts_with("Pge_") {
        "sheet.props"
    } else if k.starts_with("Fir") || k.starts_with("Com") {
        "proj.company"
    } else {
        "proj.data"
    };
    (if name == "Feld" { format!("Feld {k}") } else { name.to_string() }, cmd)
}

/// Cache of the anchor points: page, revision, selection, points.
pub(crate) type GripCache = RefCell<Option<(i64, u64, Vec<kxmodel::ElementId>, Vec<(P, u8)>)>>;

/// At most this many devices get anchor points (a huge selection would only be noise).
const MAX_GROUPS: usize = 60;

/// Pointer for a wire grip: end or bend `grip`, a piece `slide-x` (vertical, drags horizontally) or `slide-y`.
fn grab_cursor(grab: Grab, l: [f64; 4]) -> &'static str {
    match grab {
        Grab::End(_) => "grip",
        Grab::Mid if (l[0] - l[2]).abs() < 1e-6 => "slide-x",
        Grab::Mid if (l[1] - l[3]).abs() < 1e-6 => "slide-y",
        Grab::Mid => "move",
    }
}

impl Workspace {
    /// Hover in the select tool without a running drag: grip of a selected wire, else the object a click would grab
    /// (`pick`), else a locked object.
    pub(crate) fn select_hover(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        let editing = !ev.shift;
        // a grip of the selected wires comes first (the click grabs it too, `wire_grab`)
        if editing && self.view.sel_page() == ev.page {
            if let Some((idx, grab)) = self.wire_handle_at(p, ev.tol) {
                if let Some(l) = self.doc.line_geom(ev.page, idx) {
                    out.grip_hover = Some(match grab {
                        Grab::End(0) => [l[0], l[1]],
                        Grab::End(_) => [l[2], l[3]],
                        Grab::Mid => [(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0],
                    });
                    out.cursor = Some(grab_cursor(grab, l));
                    out.hover_text = Some(if matches!(grab, Grab::Mid) { "Stück ziehen: seitlich verschieben".into() } else { "Ende oder Knick ziehen, Doppelklick: Knick umlegen".into() });
                    return;
                }
            }
        }
        if let Some((o, wire)) = self.doc.pick(ev.page, p, ev.tol) {
            out.hover = if wire { self.doc.wire_chain(ev.page, o) } else { self.expand(ev.page, &[o]) };
            (out.hover_marks, out.hover_text) = self.hover_info(ev.page, &out.hover);
            out.cursor = if !editing {
                None
            } else if wire && !(self.view.selection().contains(&o) && self.view.sel_page() == ev.page && self.selected_lines().is_empty()) {
                // a wire: the click grabs an end (reroute) or the piece (sideways), like `wire_grab`
                let grab = self.doc.grab_on_line(ev.page, o, p, ev.tol);
                if let (Grab::End(e), Some(l)) = (grab, self.doc.line_geom(ev.page, o)) {
                    out.grip_hover = Some(if e == 0 { [l[0], l[1]] } else { [l[2], l[3]] });
                }
                self.doc.line_geom(ev.page, o).map(|l| grab_cursor(grab, l))
            } else {
                Some("move")
            };
            return;
        }
        // a field of the title block (date, project, title, logo): highlight, a click opens the value
        if let Some(f) = self.doc.form_field_at(ev.page, p, ev.tol) {
            out.cursor = Some("link");
            let dialog = match f.cmd {
                "sheet.props" => "Blatt-Eigenschaften",
                "proj.company" => "Firmenprofil",
                _ => "Projektdaten",
            };
            let action = if f.editable { "Klick: ändern".to_string() } else { format!("Klick: {dialog}") };
            out.hover_text = Some(if f.value.is_empty() { format!("{}, {action}", f.label) } else { format!("{}: {}, {action}", f.label, f.value) });
            out.field = Some(f);
            return;
        }
        // locked (by the user): no dragging, the pointer and one line of info say so
        let locked = self.doc.locked_set(ev.page);
        if !locked.is_empty() {
            let (items, grid) = self.doc.page_hits(ev.page);
            if hit_near(&items, &grid, p, ev.tol, |o| locked.contains(&o)).is_some() {
                out.cursor = Some("locked");
                out.hover_text = Some("Gesperrt, Entsperren: Strg+Umschalt+L".into());
            }
        }
    }

    /// After release or cancel: hover and pointer at the spot right away (else until the next move
    /// the arrow would stand over an object that can be dragged).
    pub(crate) fn hover_after(&mut self, ev: &InputEv, out: &mut InputOut) {
        if self.tool.drag.is_none() && self.tool.wdrag.is_none() && out.hover.is_empty() {
            let mv = InputEv { kind: "move".into(), page: ev.page, x: ev.x, y: ev.y, tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
            self.select_hover(&mv, out);
        }
    }

    /// Anchor points of the selection on `page`: per selected device (group with pins) its pins (kind 0) and the four
    /// corners of its frame (kind 1). Wires show their grips (`wire_handles`), no anchor points.
    pub(crate) fn selection_grips(&mut self, page: i64) -> Vec<(P, u8)> {
        if self.view.sel_page() != page || self.view.selection().is_empty() {
            return vec![];
        }
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((pg, g, sel, grips)) = self.tool.caches.grip.borrow().as_ref() {
            if *pg == page && *g == gen && *sel == self.view.selection() {
                return grips.clone();
            }
        }
        let grips = self.grips_compute(page);
        *self.tool.caches.grip.borrow_mut() = Some((page, gen, self.view.selection().to_vec(), grips.clone()));
        grips
    }

    fn grips_compute(&mut self, page: i64) -> Vec<(P, u8)> {
        let items = self.doc.page_items(page);
        let Some(m) = self.doc.model(page) else { return vec![] };
        let sel: std::collections::HashSet<kxmodel::ElementId> = self.sel_ids().into_iter().collect();
        let mut out: Vec<(P, u8)> = Vec::new();
        for d in m.devices.iter().filter(|d| d.members.iter().any(|i| sel.contains(i))).take(MAX_GROUPS) {
            let pins: Vec<P> = d.pins.iter().map(|p| p.at).filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
            if pins.is_empty() {
                continue;
            }
            // frame: what the device draws (strokes and areas, without texts), so the corners sit on the picture
            let mut f = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for it in items.iter().filter(|it| it.obj.is_some_and(|o| d.contains(o)) && matches!(it.prim, kxewf::draw::Prim::Path { .. })) {
                let r = kxsdk::geom::prim_bbox(&it.prim);
                if r.iter().all(|v| v.is_finite()) && r[0] <= r[2] {
                    f = [f[0].min(r[0]), f[1].min(r[1]), f[2].max(r[2]), f[3].max(r[3])];
                }
            }
            if f[0] <= f[2] {
                out.extend([([f[0], f[1]], 1), ([f[2], f[1]], 1), ([f[2], f[3]], 1), ([f[0], f[3]], 1)]);
            }
            out.extend(pins.into_iter().map(|p| (p, 0)));
        }
        out
    }
}

impl Document {
    /// The field of the title block under `p` (data fields of the form with an id, plus pictures of the form like the logo): the
    /// smallest that holds the point.
    pub(crate) fn form_field_at(&mut self, page: i64, p: P, tol: f64) -> Option<FormField> {
        let items = self.page_items(page);
        let (m, x) = self.session.as_ref().and_then(|s| Some((s.model(page)?, s.ewf(page)?)))?;
        let forms: std::collections::HashMap<kxmodel::ElementId, &kxmodel::FormItem> = m.form_items.iter().map(|f| (f.id, f)).collect();
        let mut best: Option<(f64, FormField)> = None;
        for it in items.iter() {
            let Some(o) = it.obj else { continue };
            let Some(obj) = forms.get(&o) else { continue };
            // the company logo (object `Logo`, drawn as a picture or as a symbol with text like "Firma AG")
            let logo = obj.kind == kxmodel::FormKind::Logo;
            let image = logo || matches!(it.prim, kxewf::draw::Prim::Image { .. });
            let key = match &obj.kind {
                kxmodel::FormKind::Field(k) => k.clone(),
                _ => String::new(),
            };
            // data fields with an id, plus free fields (id 0, e.g. the editor): they are in the project data
            let field = matches!(obj.kind, kxmodel::FormKind::Field(_)) && !key.is_empty();
            if !(field || image) {
                continue;
            }
            // the logo as a whole (its frame), not every stroke in it
            let r = match x.rect(obj.id).filter(|_| logo) {
                Some(v) => [v[0], v[1], v[0] + v[2], v[1] + v[3]],
                None => kxsdk::geom::prim_bbox(&it.prim),
            };
            if !r.iter().all(|v| v.is_finite()) || p[0] < r[0] - tol || p[0] > r[2] + tol || p[1] < r[1] - tol || p[1] > r[3] + tol {
                continue;
            }
            let area = (r[2] - r[0]).abs() * (r[3] - r[1]).abs();
            if best.as_ref().is_some_and(|b| b.0 <= area) {
                continue;
            }
            let (label, cmd) = if image && !field { ("Logo".to_string(), "proj.company") } else { field_meaning(&key) };
            let value = if image && !field { String::new() } else { obj.text.clone().unwrap_or_default().replace('\n', " ").trim().to_string() };
            let obj_rect = x.rect(obj.id).unwrap_or(r);
            let editable = field && editable_key(&key);
            best = Some((area, FormField { rect: r, label, value, cmd, key: if field { key.trim().to_string() } else { String::new() }, obj_rect, editable }));
        }
        best.map(|b| b.1)
    }
}
