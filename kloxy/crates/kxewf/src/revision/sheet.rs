//! The generated change sheet: a table of all revisions.

use crate::draw::text_width;
use crate::session::Session;
use crate::style::Attr;
use std::path::Path;

/// One revision as shown on the change sheet.
#[derive(Clone, Debug, Default)]
pub struct SheetRevision {
    pub index: String,
    pub date: String,
    pub author: String,
    pub title: String,
    /// "Blatt 12: Schütz -K11 neu" …
    pub lines: Vec<String>,
}

fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        let t = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if text_width(&t, size) > width && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            cur = w.to_string();
        } else {
            cur = t;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Session {
    /// Creates (from `form`) or refreshes the change sheet `num`: a table of
    /// all revisions, newest first. Returns how many revisions did not fit.
    pub fn write_revision_sheet(&mut self, num: i64, title: &str, revs: &[SheetRevision], form: &Path) -> std::io::Result<usize> {
        if self.project().and_then(|p| p.page_by_num(num)).is_none() {
            self.add_page(num, form, title)?;
        }
        self.ensure_loaded(num)?;
        let doc = self.doc(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let stale: Vec<usize> = doc.objects.iter().enumerate().filter(|(_, o)| !o.is_locked()).map(|(i, _)| i).collect();
        let h = doc.header();
        self.delete_objects_slots(num, &stale);
        let (x0, x1) = (h.frame[0] + 30.0, h.frame[0] + h.frame[2] - 30.0);
        let top = h.frame[1] + h.frame[3];
        let y_min = h.frame[1] + 140.0;
        let cols = [x0, x0 + 55.0, x0 + 135.0, x0 + 235.0];
        let width = x1 - cols[3];
        let mut y = top - 70.0;
        let head = |s: &mut Session, y: f64| {
            for (x, t) in cols.iter().zip(["Index", "Datum", "Bearbeiter", "Änderung"]) {
                if let Some(i) = s.add_text(num, [*x, y], t, 11.0) {
                    s.set_obj_style(num, i, Attr::Tface, "2");
                }
            }
            s.add_line(num, [x0, y - 4.0], [x1, y - 4.0], &crate::session::default_line_style());
        };
        head(self, y);
        y -= 22.0;
        let mut shown = 0;
        'outer: for r in revs {
            let desc = wrap(&r.title, 10.0, width);
            let mut lines: Vec<(f64, String, bool)> = Vec::new();
            for (k, d) in desc.iter().enumerate() {
                lines.push((10.0, d.clone(), k == 0));
            }
            for l in &r.lines {
                for (k, w) in wrap(l, 9.0, width - 10.0).into_iter().enumerate() {
                    lines.push((9.0, if k == 0 { format!("– {w}") } else { format!("  {w}") }, false));
                }
            }
            let need = lines.len() as f64 * 12.5 + 8.0;
            if y - need < y_min {
                break 'outer;
            }
            if let Some(i) = self.add_text(num, [cols[0], y], &r.index, 11.0) {
                self.set_obj_style(num, i, Attr::Tface, "2");
            }
            self.add_text(num, [cols[1], y], &r.date, 10.0);
            self.add_text(num, [cols[2], y], &r.author, 10.0);
            for (size, t, first) in lines {
                if let Some(i) = self.add_text(num, [cols[3], y], &t, size) {
                    if first {
                        self.set_obj_style(num, i, Attr::Tface, "2");
                    }
                }
                y -= 12.5;
            }
            y -= 8.0;
            shown += 1;
        }
        let hidden = revs.len().saturating_sub(shown);
        if hidden > 0 {
            self.add_text(num, [cols[3], y_min - 12.0], &format!("… {hidden} ältere Revision{} im Revisionsverlauf von kloxy.ai", if hidden == 1 { "" } else { "en" }), 9.0);
        }
        self.set_page_title(num, title);
        Ok(hidden)
    }
}
