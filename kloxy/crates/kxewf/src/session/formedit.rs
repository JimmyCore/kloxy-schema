//! A form file (`.ewp`) opened to be edited like a sheet: its parts, which a form keeps locked, are free while it is
//! open and locked again in the file. Data fields are placed by their key, and the path grid is laid out anew with the
//! strip that shows it (dividers, the `Pge_path` fields above, the numbers below).

use super::{Container, Session};
use crate::doc::{Doc, Obj};
use crate::drawimport::{Drawing, Prim};
use crate::raw::Line;
use crate::style::{base_kind, Attr, Style};
use crate::text::Encoding;
use kxmodel::ElementId;

/// Kinds a form keeps locked (`…_lck`).
const LOCKABLE: [&str; 8] = ["Line", "Text", "Rect", "Oval", "Poly", "Feld", "Pict", "Logo"];

/// Locks or frees one object of a form.
fn set_locked(o: &mut Obj, on: bool) {
    let k = o.raw_kind();
    let base = base_kind(&k).to_string();
    if !LOCKABLE.contains(&base.as_str()) || k.ends_with("_arr") {
        return;
    }
    let nk = if on { format!("{base}_lck") } else { base };
    if nk != k {
        o.rec.head = Line::new(format!("Obj {nk}"));
    }
}

/// The form `doc` as its file keeps it: every part locked.
pub fn locked(doc: &Doc) -> Doc {
    let mut d = doc.clone();
    for o in d.objects.iter_mut() {
        set_locked(o, true);
    }
    d
}

/// What laying out the path grid anew did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathGrid {
    pub first: i64,
    pub count: i64,
    /// was there a strip of paths to draw anew (else only the grid of the header changed)
    pub strip: bool,
}

/// The style of a data field or a text of a form.
fn text_style(size: f64) -> Style {
    let mut st = Style::initial();
    st.set(Attr::Tfont, "Helvetica");
    st.set(Attr::Tsize, &crate::num::fmt_num(size));
    st.set(Attr::Tjust, "0");
    st.set(Attr::Tline, "1");
    st
}

/// x0, y0, x1, y1 of the frame (`rect`) or line of an object.
fn extent(o: &Obj) -> Option<[f64; 4]> {
    if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
        return Some([v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])]);
    }
    o.raw_nums("rect").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]])
}

impl Session {
    /// Is the open file a form (`.ewp`)?
    pub fn is_form_file(&self) -> bool {
        matches!(&self.container, Container::Single(p) if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewp")))
    }

    /// The path of the open form file.
    pub fn form_path(&self) -> Option<std::path::PathBuf> {
        match &self.container {
            Container::Single(p) if self.is_form_file() => Some(p.clone()),
            _ => None,
        }
    }

    /// Frees the parts of the opened form file for editing; nothing counts as changed.
    pub(super) fn free_form_parts(&mut self) {
        if let Some(st) = self.pages.get_mut(&0) {
            let doc = crate::doc::edit_doc(&mut st.doc);
            for o in doc.objects.iter_mut() {
                set_locked(o, false);
            }
        }
    }

    /// The form of sheet `num` as its file would keep it: every part locked.
    pub fn form_doc(&self, num: i64) -> Option<Doc> {
        self.doc(num).map(locked)
    }

    /// Puts a data field showing `key` (its code, `Pge_num`, `kx:project.name|upper`) into the box `rect` (x0, y0, x1,
    /// y1) in text size `size`. On a form file it is free like the other parts; on a sheet it belongs to the form.
    pub fn add_field(&mut self, num: i64, key: &str, rect: [f64; 4], size: f64) -> Option<ElementId> {
        let kind = if self.is_form_file() { "Feld" } else { "Feld_lck" };
        let doc = self.doc_mut(num)?;
        let mut o = Obj::new(kind, text_style(size));
        o.set_field_key(key);
        o.set_rect([rect[0], rect[1]], (rect[2] - rect[0]).max(1.0), (rect[3] - rect[1]).max(1.0));
        Some(doc.push_obj(o))
    }

    /// Lays out `count` paths numbered from `first` over the width of the frame of sheet `num`: the grid of the header,
    /// and the strip that shows it where the form has one (found by its `Pge_path` fields and the numbers of the old
    /// paths): its dividers, fields and numbers are drawn anew in the look of the old ones.
    pub fn set_path_grid(&mut self, num: i64, first: i64, count: i64) -> std::io::Result<PathGrid> {
        if !(1..=40).contains(&count) || !(0..=1).contains(&first) {
            return Err(std::io::Error::other("Pfade: 1 bis 40, gezählt ab 0 oder 1."));
        }
        self.ensure_loaded(num)?;
        let doc = self.doc(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let h = doc.header();
        let (fx, fw) = (h.frame[0], h.frame[2]);
        let (old_first, old_dx) = (h.first_path(), h.path_width());
        let old_count = ((fw / old_dx).round() as i64).max(1);
        let old_bounds: Vec<f64> = (1..old_count).map(|k| fx + k as f64 * old_dx).collect();
        let numbers: Vec<String> = (0..old_count).map(|k| (old_first + k).to_string()).collect();
        let field_of = |o: &Obj| base_kind(&o.raw_kind()) == "Feld" && o.raw_get("kind").is_some_and(|k| k.trim() == "Pge_path");
        let number_of = |o: &Obj| base_kind(&o.raw_kind()) == "Text" && o.text().is_some_and(|t| numbers.contains(&t.trim().to_string()));
        // the rows of the strip: where the fields stand, where the numbers stand
        let row = |pick: &dyn Fn(&Obj) -> bool| doc.objects.iter().filter(|o| pick(o)).filter_map(extent).map(|r| (r[1], r[3])).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        let (top, bottom) = (row(&field_of), row(&number_of));
        let frame_top = h.frame[1] + h.frame[3];
        let strips: Vec<(f64, f64)> = [top.map(|(y0, _)| (y0 - 6.0, frame_top + 1.0)), bottom.map(|(_, y1)| (h.frame[1] - 1.0, y1 + 6.0))].into_iter().flatten().collect();
        let in_strip = |r: [f64; 4]| strips.iter().any(|(a, b)| r[1] >= *a && r[3] <= *b);
        let divider = |o: &Obj| base_kind(&o.raw_kind()) == "Line" && extent(o).is_some_and(|r| (r[2] - r[0]).abs() < 0.5 && in_strip(r) && old_bounds.iter().any(|x| (x - r[0]).abs() < 0.5));
        let gone: Vec<usize> = (0..doc.objects.len()).filter(|i| field_of(&doc.objects[*i]) || number_of(&doc.objects[*i]) || divider(&doc.objects[*i])).collect();
        let sample = |pick: &dyn Fn(&Obj) -> bool| doc.objects.iter().find(|o| pick(o)).cloned();
        let (field, number, line) = (sample(&field_of), sample(&number_of), sample(&divider));
        let dividers: Vec<[f64; 4]> = doc.objects.iter().filter(|o| divider(o)).filter_map(extent).collect();
        let spans: Vec<(f64, f64)> = {
            let mut s: Vec<(f64, f64)> = dividers.iter().map(|r| (r[1], r[3])).collect();
            s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            s.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5);
            s
        };
        let dx = fw / count as f64;
        let zero = h.zero[0];
        let paths = [zero - first as f64 * dx, h.paths[1], dx, dx];
        let strip = !gone.is_empty();
        let doc = self.doc_mut(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        doc.set_header("paths", &paths.iter().map(|v| crate::num::fmt_num(*v)).collect::<Vec<_>>().join(" "));
        for i in gone.into_iter().rev() {
            doc.objects.remove(i);
        }
        for k in 0..count {
            let x0 = fx + k as f64 * dx;
            if k > 0 {
                if let Some(l) = &line {
                    for (y0, y1) in &spans {
                        let mut o = l.clone();
                        o.set_line([x0, *y0], [x0, *y1]);
                        doc.push_obj(o);
                    }
                }
            }
            if let Some(f) = &field {
                let r = extent(f).unwrap_or_default();
                let mut o = f.clone();
                o.set_rect([x0 + 4.0, r[1]], dx - 8.0, r[3] - r[1]);
                doc.push_obj(o);
            }
            if let Some(t) = &number {
                let r = extent(t).unwrap_or_default();
                let mut o = t.clone();
                o.set_rect([x0 + 4.0, r[1]], dx - 8.0, r[3] - r[1]);
                o.set_text(&(first + k).to_string(), Encoding::Utf8);
                doc.push_obj(o);
            }
        }
        Ok(PathGrid { first, count, strip })
    }
}

impl Session {
    /// Draws the frame `drawing` (a DXF or SVG read in pt, y up, its origin at the corner of the paper) into sheet
    /// `num` in the units of the sheet, as free lines, shapes and texts; arcs become polylines. Gives how many parts
    /// came in.
    pub fn import_frame(&mut self, num: i64, drawing: &Drawing) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        // units of the sheet per inch (`res`, 101.6 = 4 per mm) over the 72 pt of the drawing
        let res = doc.raw.section("HEADER").and_then(|h| h.get_str("res")).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v > 0.0).unwrap_or(101.6);
        let k = res / 72.0;
        let at = |p: [f64; 2]| [(p[0] * k * 100.0).round() / 100.0, (p[1] * k * 100.0).round() / 100.0];
        let mut line = Style::initial();
        line.set(Attr::Lsize, "0.5");
        let mut n = 0;
        for prim in &drawing.prims {
            let done = match prim {
                Prim::Line(a, b) => {
                    let mut o = Obj::new("Line", line.clone());
                    o.set_line(at(*a), at(*b));
                    self.doc_mut(num).map(|d| d.push_obj(o))
                }
                Prim::Poly(pts, closed) => {
                    let mut pts: Vec<[f64; 2]> = pts.iter().map(|p| at(*p)).collect();
                    if *closed && pts.first() != pts.last() {
                        pts.push(pts[0]);
                    }
                    self.add_shape(num, "Poly", &pts, &line)
                }
                Prim::Oval(c, rx, ry) => self.add_shape(num, "Oval", &[at([c[0] - rx, c[1] - ry]), at([c[0] + rx, c[1] + ry])], &line),
                Prim::Arc(c, r, start, sweep) => {
                    // 0 = top, clockwise
                    let steps = ((sweep.abs() / 10.0).ceil() as usize).max(2);
                    let pts: Vec<[f64; 2]> = (0..=steps)
                        .map(|i| {
                            let a = (start + sweep * i as f64 / steps as f64).to_radians();
                            at([c[0] + r * a.sin(), c[1] + r * a.cos()])
                        })
                        .collect();
                    self.add_shape(num, "Poly", &pts, &line)
                }
                Prim::Text(p, t, size) => {
                    let size = (size * k * 10.0).round() / 10.0;
                    let mut o = Obj::new("Text", text_style(size));
                    o.set_rect(at(*p), t.chars().count() as f64 * size * 0.6, size.ceil());
                    o.set_text(t, Encoding::Utf8);
                    self.doc_mut(num).map(|d| d.push_obj(o))
                }
            };
            n += usize::from(done.is_some());
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_file(dir: &std::path::Path) -> std::path::PathBuf {
        let path = dir.join("Test.ewp");
        let mut doc = Doc::parse(&std::fs::read(kxtest_form()).unwrap()).unwrap();
        doc.objects.retain(|o| o.is_locked());
        std::fs::write(&path, doc.to_bytes()).unwrap();
        path
    }

    /// A form of the sample project: the locked parts of one of its sheets.
    fn kxtest_form() -> std::path::PathBuf {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf/0102.ewd");
        assert!(p.is_file(), "the sample project is missing: {}", p.display());
        p
    }

    #[test]
    fn a_form_file_opens_free_and_is_written_locked_with_a_new_field() {
        let dir = std::env::temp_dir().join(format!("kx-formedit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = form_file(&dir);
        let mut s = Session::open(&path).unwrap();
        assert!(s.is_form_file());
        assert!(s.doc(0).unwrap().objects.iter().all(|o| !o.is_locked()), "every part is free while the form is open");
        let id = s.add_field(0, "kx:document.dcc", [1300.0, 70.0, 1380.0, 84.0], 12.0).expect("a field");
        assert!(s.doc(0).unwrap().obj(id).is_some());
        let frame = crate::drawimport::read_dxf(b"0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n420\n21\n0\n0\nENDSEC\n0\nEOF\n").unwrap();
        assert_eq!(s.import_frame(0, &frame), 1);
        let line = s.doc(0).unwrap().objects.last().unwrap().raw_nums("line").unwrap();
        assert!((line[2] - 1680.0).abs() < 0.5, "420 mm are the 1680 units of an A3 sheet: {line:?}");
        s.save().unwrap();
        let back = Doc::parse(&std::fs::read(&path).unwrap()).unwrap();
        assert!(back.objects.iter().all(|o| o.is_locked()), "the file keeps the form locked");
        assert!(back.objects.iter().any(|o| o.raw_get("kind").is_some_and(|k| k == "kx:document.dcc")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_path_grid_is_laid_out_anew_with_its_strip() {
        let dir = std::env::temp_dir().join(format!("kx-formpaths-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = form_file(&dir);
        let mut s = Session::open(&path).unwrap();
        let before = s.doc(0).unwrap().header();
        let g = s.set_path_grid(0, 0, 10).unwrap();
        assert!(g.strip, "the sample form has a strip of paths");
        let h = s.doc(0).unwrap().header();
        assert_eq!((h.first_path(), h.path_width()), (0, before.frame[2] / 10.0));
        let kinds: Vec<String> = s.doc(0).unwrap().objects.iter().filter_map(|o| o.raw_get("kind")).collect();
        let paths = kinds.iter().filter(|k| k.trim() == "Pge_path").count();
        assert_eq!(paths, 10, "one field per path");
        assert!(s.set_path_grid(0, 2, 10).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
