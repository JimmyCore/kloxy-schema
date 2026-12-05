//! Rückmeldung im Auswahl-Werkzeug: was unter dem Zeiger liegt und was ein Klick damit täte (Zeiger), und die Anhaltspunkte der
//! Auswahl (Anschlüsse und Rahmenecken der gewählten Geräte). Der Kern entscheidet, die Oberfläche zeichnet nur.
//!
//! Zeiger (`InputOut::cursor`), genau nach dem, was ein Klick dort täte (`wire_grab`, `pick`): `move` über einem Objekt, das
//! sich als Ganzes ziehen lässt; `grip` über einem Ende oder Knick einer Leitung (Ziehen verlegt es neu); `slide-x` / `slide-y`
//! über einem Leitungsstück (Ziehen verschiebt es seitlich, senkrechtes Stück waagrecht und umgekehrt); `locked` über einem
//! gesperrten Objekt. Ohne Angabe der gewöhnliche Pfeil (auch mit Umschalt: der Klick wählt dann nur dazu oder ab).

use crate::base::geometry::hit;
use crate::draw::tools::{InputEv, InputOut};
use crate::draw::wires::Grab;
use crate::workspace::Workspace;
use msformat::draw::P;
use msformat::model::Slot;
use std::cell::RefCell;

/// Ein Feld des Schriftfelds unter dem Zeiger (Datum, Projekt, Titel, Logo …): wo es steht, was es zeigt und welcher Dialog es ändert.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct FormField {
    /// Rahmen (x0, y0, x1, y1) in Blattkoordinaten
    pub rect: [f64; 4],
    /// Name des Felds („Projekt“, „Blatttitel“, „Erstellt“ …)
    pub label: String,
    /// was im Feld steht
    pub value: String,
    /// Befehl, der die Angabe öffnet: `sheet.props` (Blatt), `proj.data` (Projekt), `proj.company` (Firma, Logo)
    pub cmd: &'static str,
    /// Kennung des Felds (`Pge_cre_dd.MM.yy`, `Pro_1`, `0` für ein freies Feld …); leer beim Logo
    pub key: String,
    /// Rahmen des Feldobjekts (x, y, Breite, Höhe): ein freies Feld wird über ihn auf allen Blättern gefunden
    pub obj_rect: [f64; 4],
    /// lässt sich direkt am Feld ändern (`form.field`); sonst öffnet der Klick den Dialog
    pub editable: bool,
}

/// Felder, die sich direkt am Schriftfeld ändern lassen (`form.field`).
fn editable_key(k: &str) -> bool {
    let k = k.trim();
    k == "0" || k.starts_with("Pge_cre") || matches!(k, "Pge_tit_0" | "Pge_idx" | "Pge_anl" | "Pge_ort" | "Pro_0" | "Pro_1" | "Pro_2")
}

/// Datum aus der Eingabe: `22.09.14`, `22.9.2014`, `2014-09-22`. Liefert yyyy-mm-dd.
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

/// Befehl `form.field`: ein Feld des Schriftfelds direkt ändern. Argument `blatt=N;feld=<Kennung>;rect=x,y,b,h;wert=…`.
/// Freie Felder (Kennung 0) gelten auf allen Blättern mit diesem Feld, Blattangaben für das Blatt, Projektangaben für das Projekt.
pub fn form_field_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    use crate::out::out;
    let a = crate::base::args::parse_args(arg);
    let get = |k: &str| a.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
    let Some(key) = get("feld") else { return out(w, false, "Kein Feld angegeben.", vec![]) };
    let value = get("wert").unwrap_or_default().trim().to_string();
    let num = get("blatt").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(w.sel_page);
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return out(w, false, "Felder des Schriftfelds gibt es nur in einem Projekt.", vec![]);
    }
    let key = key.trim().to_string();
    // Blattangaben über die Blatt-Eigenschaften (dieselben Prüfungen)
    let patch = |t: Option<String>, anl: Option<String>, ort: Option<String>, idx: Option<String>| crate::plant::structure::PagePatch { title: t, anl, ort, idx };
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
    let all: Vec<i64> = w.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default();
    w.checkpoint();
    let s = w.session.as_mut().expect("Projekt offen: oben geprüft");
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
                w.touch(*p);
            }
            out(w, true, format!("Schriftfeld geändert: {}", if value.is_empty() { "(leer)" } else { &value }), all)
        }
        Ok(false) => {
            w.drop_checkpoint();
            out(w, true, "Schriftfeld unverändert.", vec![])
        }
        Err(e) => {
            w.drop_checkpoint();
            out(w, false, e, vec![])
        }
    }
}

/// Name und Dialog zu einer Feldkennung des Formulars (`Pge_…` Blatt, `Pro_…` Projekt, `Fir_…` Firma).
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

/// Zwischenspeicher der Anhaltspunkte: Blatt, Stand, Auswahl, Punkte.
pub(crate) type GripCache = RefCell<Option<(i64, u64, Vec<usize>, Vec<(P, u8)>)>>;

/// Höchstens so viele Geräte bekommen Anhaltspunkte (eine riesige Auswahl wäre nur Lärm).
const MAX_GROUPS: usize = 60;

/// Zeiger für einen Leitungsgriff: Ende oder Knick `grip`, ein Stück `slide-x` (senkrecht, zieht waagrecht) oder `slide-y`.
fn grab_cursor(grab: Grab, l: [f64; 4]) -> &'static str {
    match grab {
        Grab::End(_) => "grip",
        Grab::Mid if (l[0] - l[2]).abs() < 1e-6 => "slide-x",
        Grab::Mid if (l[1] - l[3]).abs() < 1e-6 => "slide-y",
        Grab::Mid => "move",
    }
}

impl Workspace {
    /// Hover im Auswahl-Werkzeug ohne laufendes Ziehen: Griff einer gewählten Leitung, sonst das Objekt, das ein Klick packte
    /// (`pick`), sonst ein gesperrtes Objekt.
    pub(crate) fn select_hover(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        let editing = !ev.shift && !self.proposal_open();
        // ein Griff der gewählten Leitungen geht vor (so greift ihn auch der Klick, `wire_grab`)
        if editing && self.sel_page == ev.page {
            if let Some((idx, grab)) = self.wire_handle_at(p, ev.tol) {
                if let Some(l) = self.line_geom(ev.page, idx) {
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
        if let Some((o, wire)) = self.pick(ev.page, p, ev.tol) {
            out.hover = if wire { self.session.as_ref().map(|s| s.wire_chain(ev.page, o)).unwrap_or_else(|| vec![o]) } else { self.expand(ev.page, &[o]) };
            (out.hover_marks, out.hover_text) = self.hover_info(ev.page, &out.hover);
            out.cursor = if !editing {
                None
            } else if wire && !(self.selection.contains(&o) && self.sel_page == ev.page && self.selected_lines().is_empty()) {
                // eine Leitung: der Klick packt ein Ende (neu verlegen) oder das Stück (seitlich), wie `wire_grab`
                let grab = self.grab_on_line(ev.page, o, p, ev.tol);
                if let (Grab::End(e), Some(l)) = (grab, self.line_geom(ev.page, o)) {
                    out.grip_hover = Some(if e == 0 { [l[0], l[1]] } else { [l[2], l[3]] });
                }
                self.line_geom(ev.page, o).map(|l| grab_cursor(grab, l))
            } else {
                Some("move")
            };
            return;
        }
        // ein Feld des Schriftfelds (Datum, Projekt, Titel, Logo): hervorheben, ein Klick öffnet die Angabe
        if let Some(f) = self.form_field_at(ev.page, p, ev.tol) {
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
        // gesperrt (vom Nutzer): kein Ziehen möglich, das sagt der Zeiger und eine Zeile Auskunft
        let locked = self.locked_set(ev.page);
        if !locked.is_empty() {
            let items = self.page_items(ev.page);
            if hit(&items, p, ev.tol, |o| locked.contains(&o)).is_some() {
                out.cursor = Some("locked");
                out.hover_text = Some("Gesperrt, Entsperren: Strg+Umschalt+L".into());
            }
        }
    }

    /// Das Feld des Schriftfelds unter `p` (Datenfelder des Formulars mit Kennung, dazu Bilder des Formulars wie das Logo): das
    /// kleinste, das den Punkt enthält.
    pub(crate) fn form_field_at(&mut self, page: i64, p: P, tol: f64) -> Option<FormField> {
        let items = self.page_items(page);
        let (m, x) = self.session.as_ref().and_then(|s| Some((s.model(page)?, s.ewf(page)?)))?;
        let forms: std::collections::HashMap<usize, &kxmodel::FormItem> = m.form_items.iter().map(|f| (f.id.slot_in(&m), f)).collect();
        let mut best: Option<(f64, FormField)> = None;
        for it in items.iter() {
            let Some(o) = it.obj else { continue };
            let Some(obj) = forms.get(&o) else { continue };
            // das Firmenlogo (Objekt `Logo`, gezeichnet als Bild oder als Symbol mit Text wie „Firma AG“)
            let logo = obj.kind == kxmodel::FormKind::Logo;
            let image = logo || matches!(it.prim, msformat::draw::Prim::Image { .. });
            let key = match &obj.kind {
                kxmodel::FormKind::Field(k) => k.clone(),
                _ => String::new(),
            };
            // Datenfelder mit Kennung, dazu freie Felder (Kennung 0, z.B. der Bearbeiter): sie stehen in den Projektdaten
            let field = matches!(obj.kind, kxmodel::FormKind::Field(_)) && !key.is_empty();
            if !(field || image) {
                continue;
            }
            // das Logo als Ganzes (sein Rahmen), nicht jeder Strich darin
            let r = match x.rect(obj.id).filter(|_| logo) {
                Some(v) => [v[0], v[1], v[0] + v[2], v[1] + v[3]],
                None => msproject::geom::prim_bbox(&it.prim),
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

    /// Nach dem Loslassen oder Abbrechen: Hover und Zeiger an der Stelle gleich neu (sonst stünde bis zur nächsten Bewegung
    /// der Pfeil über einem Objekt, das sich ziehen lässt).
    pub(crate) fn hover_after(&mut self, ev: &InputEv, out: &mut InputOut) {
        if self.tool.drag.is_none() && self.tool.wdrag.is_none() && out.hover.is_empty() {
            let mv = InputEv { kind: "move".into(), page: ev.page, x: ev.x, y: ev.y, tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
            self.select_hover(&mv, out);
        }
    }

    /// Anhaltspunkte der Auswahl auf `page`: je gewähltem Gerät (Gruppe mit Anschlüssen) seine Anschlüsse (Art 0) und die vier
    /// Ecken seines Rahmens (Art 1). Leitungen zeigen ihre Griffe (`wire_handles`), keine Anhaltspunkte.
    pub(crate) fn selection_grips(&mut self, page: i64) -> Vec<(P, u8)> {
        if self.sel_page != page || self.selection.is_empty() {
            return vec![];
        }
        let gen = self.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((pg, g, sel, grips)) = self.grip_cache.borrow().as_ref() {
            if *pg == page && *g == gen && *sel == self.selection {
                return grips.clone();
            }
        }
        let grips = self.grips_compute(page);
        *self.grip_cache.borrow_mut() = Some((page, gen, self.selection.clone(), grips.clone()));
        grips
    }

    fn grips_compute(&mut self, page: i64) -> Vec<(P, u8)> {
        let items = self.page_items(page);
        let Some(m) = self.session.as_ref().and_then(|s| s.model(page)) else { return vec![] };
        let sel: std::collections::HashSet<usize> = self.selection.iter().copied().collect();
        let groups: Vec<(usize, usize)> =
            m.devices.iter().filter(|d| d.members.iter().any(|i| sel.contains(&i.slot_in(&m)))).map(|d| (d.id.slot_in(&m), d.last().slot_in(&m))).take(MAX_GROUPS).collect();
        let mut out: Vec<(P, u8)> = Vec::new();
        for (a, b) in groups {
            let pins: Vec<P> = m.device_of(a.eid(&m)).map(|d| d.pins.iter().map(|p| p.at).filter(|p| p[0].is_finite() && p[1].is_finite()).collect()).unwrap_or_default();
            if pins.is_empty() {
                continue;
            }
            // Rahmen: was das Gerät zeichnet (Striche und Flächen, ohne Texte), damit die Ecken am Bild sitzen
            let mut f = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for it in items.iter().filter(|it| it.obj.is_some_and(|o| o >= a && o <= b) && matches!(it.prim, msformat::draw::Prim::Path { .. })) {
                let r = msproject::geom::prim_bbox(&it.prim);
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
