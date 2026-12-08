//! Creates a cabinet view (page "Schaltkasten") for a project that has none:
//! a page, the housing as a device (`-A1`, e.g. `ESA003` "SK 800x600"), the
//! `Work` object with rails and cable ducts of the housing, the device list
//! (`CABINET` box) – then the devices of the cabinet are put on the rails.
//!
//! The `Work` object is written like EWF wrote the sample (page 18):
//! page coordinates `rect`/`pt`, components in a local frame (`x` from the
//! left edge of the housing frame, `y` = 1188 − distance from its top
//! edge, both scaled to pt), scale 0.8 pt/mm.

use super::Session;
use crate::draw::P;
use crate::library::SymbolFile;
use crate::num::{fmt_nums, parse_nums};
use crate::raw::{Line, Record};
use std::path::Path;

/// Page height constant of the local frame (measured on the sample).
const LOCAL_TOP: f64 = 1188.0;

impl Session {
    /// Creates the cabinet view for `ort` on page `num` (new page from `form`).
    /// Returns what `update_cabinet` placed.
    pub fn add_cabinet_view(&mut self, num: i64, form: &Path, title: &str, ort: &str, housing: &SymbolFile) -> Result<super::CabinetUpdate, String> {
        if self.project().is_none() {
            return Err("Das gibt es nur in Projekten.".into());
        }
        if !housing.objects.iter().any(|o| o.head_value() == "Work") {
            return Err("Dieses Symbol ist kein Schaltschrank-Gehäuse.".into());
        }
        if self.cabinet_orts().iter().any(|o| o == ort) {
            return Err(format!("Für +{ort} gibt es schon eine Schaltschrank-Ansicht."));
        }
        // the housing must fit on the sheet (frame of the form + title block)
        {
            let frame = housing.frame();
            let sym_scale: f64 = housing.graphic.iter().find(|l| l.key() == b"scale").and_then(|l| l.value_str().trim().parse().ok()).filter(|s: &f64| *s > 0.0).unwrap_or(0.1);
            let k = 0.8 * 0.25 / sym_scale;
            let h = crate::doc::Doc::load(form).map_err(|e| e.to_string())?.header();
            let (w_need, h_need) = (frame[2] * k, frame[3] * k);
            // the sheet has about 1560 x 1080 pt of drawing area at A3; the title block takes the lower 100
            let (w_have, h_have) = (h.frame[2] - 100.0, h.frame[3] - 180.0);
            if w_need > w_have || h_need > h_have {
                return Err(format!(
                    "Das Gehäuse „{}“ ist mit {:.0} × {:.0} pt zu gross für dieses Blatt ({:.0} × {:.0} pt frei). Dafür braucht es ein grösseres Formular.",
                    housing.name(),
                    w_need,
                    h_need,
                    w_have,
                    h_have
                ));
            }
        }
        self.add_page(num, form, title).map_err(|e| e.to_string())?;
        if let Some(mut ps) = self.page_settings(num) {
            ps.ort = ort.to_string();
            self.set_page_settings(num, &ps);
        }
        self.ensure_loaded(num).map_err(|e| e.to_string())?;
        let at: P = [240.0, 200.0];
        let letter_no = self.next_tag_number(num, "A");
        let tag = self.tag_text(&format!("A{letter_no}"));
        let range = self.place_symbol_range(num, housing, at, Some(&tag)).ok_or("Das Gehäuse konnte nicht platziert werden.")?;
        // the Sym of the housing
        let sym_id = {
            let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
            doc.objects[range.clone()].iter().filter_map(|o| o.raw_int("sym")).find(|s| *s > 0).ok_or("Das Gehäuse hat keine Gerätenummer bekommen.")?
        };
        // box number = position of the new box in the CABINET section
        let box_no = {
            let p = self.project_mut().ok_or("kein Projekt")?;
            if p.main.section("CABINET").is_none() {
                return Err("Das Projekt hat keine Schaltschrank-Liste (Abschnitt CABINET).".into());
            }
            let sec = p.main_mut().section_mut("CABINET").ok_or("keine Liste")?;
            let mut r = Record::new(format!("Box {ort}"));
            r.lines.push(Line::new("cnt 0"));
            sec.entries.push(crate::raw::Entry::Record(r));
            let n = sec.records().count();
            sec.set_count(n);
            if let Some(mut s) = p.sym(sym_id).cloned() {
                s.set("box", &n.to_string());
                p.put_sym(s);
            }
            p.mark_modified();
            n
        };
        let _ = box_no;
        // the Work object
        let ext_n = {
            let doc = self.doc_mut(num).ok_or("Blatt nicht geladen")?;
            Some(doc.intern_ext(super::xref::ext_with_pins(housing)))
        };
        let wi = {
            let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
            range.clone().find(|i| doc.objects[*i].raw_kind() == "Work").ok_or("Das Gehäuse hat kein Work-Objekt.")?
        };
        let frame = housing.frame();
        let sym_scale: f64 = housing.graphic.iter().find(|l| l.key() == b"scale").and_then(|l| l.value_str().trim().parse().ok()).filter(|s: &f64| *s > 0.0).unwrap_or(0.1);
        let pt_per_mm = 0.8;
        let k = pt_per_mm * 0.25 / sym_scale;
        // template components: `rect` followed by `Comp rail|cond` in the drawing
        let mut comps: Vec<(String, [f64; 4])> = Vec::new();
        let mut rect: Option<[f64; 4]> = None;
        for l in &housing.graphic {
            if l.key() == b"rect" {
                let v = parse_nums(l.value());
                if v.len() >= 4 {
                    rect = Some([v[0], v[1], v[2], v[3]]);
                }
            } else if l.key() == b"Comp" {
                if let Some(r) = rect {
                    comps.push((l.value_str().trim().to_string(), r));
                }
            }
        }
        let local = |r: [f64; 4]| [r[0] * k - frame[0] * k, LOCAL_TOP + r[1] * k - (frame[1] + frame[3]) * k, r[2] * k, r[3] * k];
        let mut lines: Vec<Line> = Vec::new();
        let mut add = |s: String| lines.push(Line::new(s));
        add("tface 0".into());
        add("tsize 10".into());
        add("tcolor &000000FF".into());
        add(format!("pt {}", fmt_nums(&at)));
        add(format!("rect {}", fmt_nums(&[at[0] + frame[0] * k, at[1] + frame[1] * k, frame[2] * k, frame[3] * k])));
        add(format!("kind {}", housing.kind()));
        add(format!("sym {sym_id}"));
        if let Some(e) = ext_n {
            add(format!("ext {e}"));
        }
        add(format!("ort {ort}"));
        add("label ken".into());
        add(format!("scale {}", fmt_nums(&[pt_per_mm])));
        add("width 0".into());
        add(format!("comps {}", comps.len()));
        add("end".into());
        for (kind, r) in &comps {
            add(format!("comp {kind}"));
            add(format!("rect {}", fmt_nums(&local(*r))));
            if kind == "rail" {
                add("color &00FFFFFF".into());
                add(format!("ort {ort}"));
                add("first 1".into());
                add("count 0".into());
                add("label 35".into());
                add("turn 0".into());
                add("space 17.5".into());
                add("width 35".into());
            } else {
                add("color &00919089".into());
                add("label 40".into());
                add(format!("turn {}", if r[3] > r[2] { 1 } else { 0 }));
                add("width 40".into());
            }
            add("end".into());
        }
        let doc = self.doc_mut(num).ok_or("Blatt nicht geladen")?;
        let o = &mut doc.objects[wi];
        o.rec.lines = lines;
        self.update_cabinet(ort)
    }
}
