//! Project attributes written into the schema with EWF's own means:
//!
//! * the project header texts `txt`/`tx1`/`tx2` of main.ewm, shown on every
//!   page by the form fields `Pro_0`/`Pro_1`/`Pro_2`;
//! * free form fields (`Feld… kind 0`, e.g. next to "Bearb.", "Gepr.").
//!   A field is identified by its rectangle; all pages that use the same
//!   form get the value. EWF sees ordinary field texts only.

use super::Session;

/// A free (user) field of a form.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeField {
    pub rect: [f64; 4],
    /// nearest form label (e.g. "Bearb."), empty if none
    pub label: String,
    pub text: String,
}

/// Same field position (forms are copied 1:1, small float noise allowed).
pub fn same_rect(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 0.6)
}

const HEADER_KEYS: [&str; 3] = ["txt", "tx1", "tx2"];

impl Session {
    /// Free form fields of a page with a guessed label: a form text left of
    /// the field in the same row, otherwise the nearest one above.
    pub fn free_fields(&self, num: i64) -> Vec<FreeField> {
        let Some(d) = self.doc(num) else { return vec![] };
        let labels: Vec<([f64; 4], String)> = d
            .objects
            .iter()
            .filter(|o| o.kind() == "Text_lck")
            .filter_map(|o| {
                let r = o.nums("rect").filter(|v| v.len() >= 4)?;
                let t = o.text()?.trim().to_string();
                (t.chars().count() > 1).then_some(([r[0], r[1], r[2], r[3]], t))
            })
            .collect();
        let mut out = Vec::new();
        for o in &d.objects {
            if !o.kind().starts_with("Feld") || o.get("kind").map(|k| k.trim() != "0").unwrap_or(true) {
                continue;
            }
            let Some(r) = o.nums("rect").filter(|v| v.len() >= 4) else { continue };
            let r = [r[0], r[1], r[2], r[3]];
            let cy = r[1] + r[3] / 2.0;
            let same_row = labels
                .iter()
                .filter(|(l, _)| (l[1] + l[3] / 2.0 - cy).abs() <= r[3].max(8.0) && l[0] + l[2] <= r[0] + 2.0 && r[0] - (l[0] + l[2]) < 120.0)
                .min_by(|a, b| (r[0] - a.0[0]).partial_cmp(&(r[0] - b.0[0])).unwrap());
            let above = || {
                labels
                    .iter()
                    .filter(|(l, _)| l[1] >= r[1] && l[1] - r[1] < 40.0 && (l[0] - r[0]).abs() < 60.0)
                    .min_by(|a, b| (a.0[1] - r[1]).partial_cmp(&(b.0[1] - r[1])).unwrap())
            };
            let label = same_row.or_else(above).map(|(_, t)| t.clone()).unwrap_or_default();
            out.push(FreeField { rect: r, label, text: o.text().unwrap_or_default() });
        }
        out
    }

    /// Writes field values on all pages that have a free field at the given
    /// position. Returns the number of changed fields.
    pub fn apply_field_values(&mut self, values: &[([f64; 4], String)]) -> std::io::Result<usize> {
        if values.is_empty() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let upd: Vec<(usize, String)> = self.pages[&n]
                .doc
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.kind().starts_with("Feld") && o.get("kind").map(|k| k.trim() == "0").unwrap_or(false))
                .filter_map(|(i, o)| {
                    let r = o.nums("rect").filter(|v| v.len() >= 4)?;
                    let r = [r[0], r[1], r[2], r[3]];
                    let (_, v) = values.iter().find(|(vr, _)| same_rect(vr, &r))?;
                    (o.text().unwrap_or_default() != *v).then(|| (i, v.clone()))
                })
                .collect();
            if upd.is_empty() {
                continue;
            }
            let doc = self.doc_mut(n).unwrap();
            let enc = doc.enc;
            for (i, v) in upd {
                // field rects belong to the form: keep them, only the text changes
                doc.objects[i].set_text(&v, enc);
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Project header texts (`Pro_0`, `Pro_1`, `Pro_2`).
    pub fn project_header(&self) -> [String; 3] {
        let p = self.project();
        HEADER_KEYS.map(|k| p.and_then(|p| p.header(k)).unwrap_or_default())
    }

    /// Sets project header text `i` (0..2) and updates the fields on all pages.
    pub fn set_project_header(&mut self, i: usize, value: &str) -> std::io::Result<bool> {
        let Some(key) = HEADER_KEYS.get(i) else { return Ok(false) };
        let Some(p) = self.project_mut() else { return Ok(false) };
        if p.header(key).unwrap_or_default() == value {
            return Ok(false);
        }
        if let Some(h) = p.main.section_mut("HEADER") {
            h.set(key, value);
        }
        p.mark_modified();
        self.update_fields()?;
        Ok(true)
    }
}
