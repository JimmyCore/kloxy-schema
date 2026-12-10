//! Company branding with EWF's own means:
//!
//! * Logo: pages show `Obj Logo_lck sign <ID>`; the drawing of `<ID>` lives
//!   once in main.ewm (`EXTENSION`, `Ext n` with `symbol <ID>`, HEADER
//!   `logo <ID>`), so replacing that stream brands every page.
//! * Company macros: standalone `.ewd` documents with the selected objects;
//!   inserting one is a normal paste (devices are registered).

use super::{pages::clip_from, Clipboard, Session};
use crate::doc::{write_atomic, Doc};
use crate::draw::text_width;
use crate::num::{fmt_num, fmt_nums};
use crate::raw::{Entry, Line, Record};
use std::collections::HashMap;
use std::path::Path;

/// Subject of a logo picture written by kloxy.ai: "kloxy-logo x y w h id" with the original area.
const LOGO_SUBJECT: &str = "kloxy-logo";
/// The same subject in pictures written under the former product name.
const FORMER_LOGO_SUBJECT: &str = "schemagpt-logo";

/// Logo places of a page: (object index, logo area, ext of a kloxy.ai picture).
/// `Logo_lck` objects, and `Pict_lck` pictures written by kloxy.ai (their PDF subject carries the original area).
fn logo_targets(doc: &Doc) -> Vec<(usize, [f64; 4], Option<i64>)> {
    let mut v = Vec::new();
    for (i, o) in doc.objects.iter().enumerate() {
        let k = o.raw_kind();
        if k == "Logo_lck" {
            if let Some(r) = o.raw_nums("rect").filter(|r| r.len() >= 4) {
                v.push((i, [r[0], r[1], r[2], r[3]], None));
            }
        } else if k == "Pict_lck" {
            let Some(e) = o.raw_int("ext") else { continue };
            let subj = doc.ext(e).and_then(|r| r.get("data")).and_then(|l| l.payload.as_ref()).and_then(|p| crate::image::pdf_subject(p));
            if let Some(s) = subj.filter(|s| [LOGO_SUBJECT, FORMER_LOGO_SUBJECT].iter().any(|p| s.strip_prefix(p).is_some_and(|r| r.starts_with(' ')))) {
                let n: Vec<f64> = s.split_whitespace().skip(1).take(4).filter_map(|x| x.parse().ok()).collect();
                if n.len() == 4 {
                    v.push((i, [n[0], n[1], n[2], n[3]], Some(e)));
                }
            }
        }
    }
    v
}

/// Text logo: one or more lines, size in pt, bold.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLogo {
    pub lines: Vec<String>,
    pub size: f64,
    pub bold: bool,
}

impl Session {
    /// Logo id used by the schema (HEADER `logo`, else the first Logo object).
    pub fn logo_id(&self) -> Option<String> {
        if let Some(l) = self.project().and_then(|p| p.header("logo")).filter(|s| !s.trim().is_empty()) {
            return Some(l.trim().to_string());
        }
        self.pages.values().flat_map(|st| st.doc.objects.iter()).find(|o| o.raw_kind().starts_with("Logo")).and_then(|o| o.raw_get("sign")).map(|s| s.trim().to_string())
    }

    /// Replaces the logo drawing of the project (all pages) with a text logo.
    /// Returns false for documents without project (logo lives in main.ewm).
    pub fn set_text_logo(&mut self, logo: &TextLogo) -> bool {
        let id = self.logo_id().unwrap_or_else(|| "KLX001".into());
        let Some(p) = self.project_mut() else { return false };
        let size = logo.size.max(4.0);
        let lines: Vec<&str> = logo.lines.iter().map(|s| s.as_str()).filter(|s| !s.trim().is_empty()).collect();
        if lines.is_empty() {
            return false;
        }
        let w = lines.iter().map(|l| text_width(l, size) * if logo.bold { 1.08 } else { 1.0 }).fold(0.0, f64::max).ceil() + 2.0;
        let h = (size * lines.len() as f64).ceil();
        let (x0, y0) = (-(w / 2.0).round(), -(h / 2.0).round());
        let mut r = Record::new("Ext 0");
        for (k, v) in [("cnt", "1".to_string()), ("symbol", id.clone()), ("secs", "0".into()), ("unit", "pt".into()), ("scale", "0".into())] {
            r.lines.push(Line::new(format!("{k} {v}")));
        }
        r.lines.push(Line::new(format!("frame {}", fmt_nums(&[x0, y0, w, h]))));
        r.lines.push(Line::new("name Logo"));
        r.lines.push(Line::new("stream"));
        r.lines.push(Line::new("pt 0 0"));
        r.lines.push(Line::new("tfont Helvetica"));
        r.lines.push(Line::new(format!("tface {}", if logo.bold { 1 } else { 0 })));
        r.lines.push(Line::new(format!("tsize {}", fmt_num(size))));
        r.lines.push(Line::new("tjust 1"));
        r.lines.push(Line::new("tline 1"));
        r.lines.push(Line::new(format!("rect {}", fmt_nums(&[x0, y0, w, h]))));
        let text = lines.join("\r");
        r.lines.push(Line::with_payload("Text", text.into_bytes()));
        // keep the existing record position/number and its secs/cnt if present
        let sec = p.main_mut().section_or_insert("EXTENSION", None);
        let mut done = false;
        let n = sec.records().count();
        for e in sec.entries.iter_mut() {
            if let Entry::Record(old) = e {
                if old.get_str("symbol").map(|s| s.trim() == id).unwrap_or(false) {
                    let mut nr = r.clone();
                    nr.head = old.head.clone();
                    if let Some(c) = old.get_str("cnt") {
                        nr.set("cnt", &c);
                    }
                    *old = nr;
                    done = true;
                    break;
                }
            }
        }
        if !done {
            r.head = Line::new(format!("Ext {}", n + 1));
            sec.entries.push(Entry::Record(r));
            let c = sec.records().count();
            sec.set_count(c);
            if let Some(hd) = p.main_mut().section_mut("HEADER") {
                hd.set("logo", &id);
            }
        }
        p.mark_modified();
        true
    }

    /// Picture logo (PNG): on every page the logo object (`Logo_lck`) is
    /// replaced by a picture (`Pict_lck`, `Ext image pdf`), fitted into the
    /// logo area. The original area and logo id are kept in the picture PDF,
    /// so [`Session::remove_image_logo`] can restore the text logo.
    /// Returns the number of changed pages.
    pub fn set_image_logo(&mut self, png: &[u8]) -> std::io::Result<usize> {
        let raster = crate::image::decode_png(png)?;
        let id = self.logo_id().unwrap_or_else(|| "KLX001".into());
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let targets = logo_targets(&self.pages[&n].doc);
            if targets.is_empty() {
                continue;
            }
            let mut page_changed = false;
            for (i, area, ext) in targets {
                // fit keeping the aspect ratio, 3 pt margin
                let (aw, ah) = ((area[2] - 6.0).max(1.0), (area[3] - 6.0).max(1.0));
                let s = (aw / raster.w as f64).min(ah / raster.h as f64);
                let (w, h) = ((raster.w as f64 * s).round(), (raster.h as f64 * s).round());
                let rect = [area[0] + (area[2] - w) / 2.0, area[1] + (area[3] - h) / 2.0, w, h];
                let subject = format!("{LOGO_SUBJECT} {} {} {} {} {}", fmt_num(area[0]), fmt_num(area[1]), fmt_num(area[2]), fmt_num(area[3]), id);
                let pdf = crate::image::raster_to_pdf(&raster, w, h, &subject);
                let doc = &self.pages[&n].doc;
                let same = ext.and_then(|e| doc.ext(e)).and_then(|r| r.get("data")).and_then(|l| l.payload.as_ref()).map(|p| *p == pdf).unwrap_or(false)
                    && doc.objects[i].raw_nums("rect").map(|r| r.iter().zip(rect.iter()).all(|(a, b)| (a - b).abs() < 0.01)).unwrap_or(false);
                if same {
                    continue;
                }
                let doc = self.doc_mut(n).unwrap();
                let mut rec = Record::new("Ext 0");
                rec.lines.push(Line::new("cnt 1"));
                rec.lines.push(Line::new("image pdf"));
                rec.lines.push(Line::new("rect 0 0 0-0"));
                rec.lines.push(Line::with_payload("data", pdf));
                let en = match ext {
                    Some(e) if e >= 1 && (e as usize) <= doc.exts.len() => {
                        rec.head = doc.exts[e as usize - 1].head.clone();
                        doc.exts[e as usize - 1] = rec;
                        e
                    }
                    _ => {
                        rec.head = Line::new(format!("Ext {}", doc.exts.len() + 1));
                        doc.exts.push(rec);
                        doc.exts.len() as i64
                    }
                };
                let mut o = crate::doc::Obj::new("Pict_lck", crate::style::Style::initial());
                o.rec.lines.push(Line::new(format!("rect {}", fmt_nums(&rect))));
                o.rec.lines.push(Line::new("type pdf"));
                o.rec.lines.push(Line::new(format!("ext {en}")));
                doc.objects[i] = o;
                page_changed = true;
            }
            if page_changed {
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Puts the text logo object back where a kloxy.ai picture logo is.
    pub fn remove_image_logo(&mut self) -> std::io::Result<usize> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let found: Vec<(usize, [f64; 4], String)> = logo_targets(&self.pages[&n].doc)
                .into_iter()
                .filter(|(i, _, _)| self.pages[&n].doc.objects[*i].raw_kind() == "Pict_lck")
                .filter_map(|(i, area, ext)| {
                    let subj = ext.and_then(|e| self.pages[&n].doc.ext(e)).and_then(|r| r.get("data")).and_then(|l| l.payload.as_ref()).and_then(|p| crate::image::pdf_subject(p))?;
                    Some((i, area, subj.split_whitespace().nth(5).unwrap_or("KLX001").to_string()))
                })
                .collect();
            if found.is_empty() {
                continue;
            }
            let doc = self.doc_mut(n).unwrap();
            for (i, area, id) in found {
                let mut o = crate::doc::Obj::new("Logo_lck", crate::style::Style::initial());
                o.rec.lines.push(Line::new(format!("rect {}", fmt_nums(&area))));
                o.rec.lines.push(Line::new(format!("sign {id}")));
                o.rec.lines.push(Line::new("align 85"));
                o.rec.lines.push(Line::new("logo 1"));
                doc.objects[i] = o;
            }
            changed += 1;
        }
        Ok(changed)
    }

    /// Current text logo lines of the project (for display/editing).
    pub fn text_logo(&self) -> Option<TextLogo> {
        let id = self.logo_id()?;
        let p = self.project()?;
        let r = p.main.section("EXTENSION")?.records().find(|r| r.get_str("symbol").map(|s| s.trim() == id).unwrap_or(false))?;
        let t = r.get("Text").and_then(|l| l.payload.as_ref()).map(|b| crate::text::decode(b))?;
        let size = r.get_str("tsize").and_then(|v| v.trim().parse().ok()).unwrap_or(24.0);
        let bold = r.get_str("tface").map(|v| v.trim() == "1").unwrap_or(false);
        Some(TextLogo { lines: t.split(['\r', '\n']).map(|s| s.to_string()).collect(), size, bold })
    }

    /// Saves objects of a page as company macro (standalone `.ewd`).
    pub fn save_macro(&self, num: i64, idx: &[kxmodel::ElementId], path: &Path) -> std::io::Result<usize> {
        let clip = self.copy(num, idx).ok_or_else(|| std::io::Error::other("nichts ausgewählt"))?;
        let doc = self.doc(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let mut m: Doc = doc.clone();
        // only the needed drawing streams, renumbered 1..n
        let mut olds: Vec<i64> = clip.exts.keys().copied().collect();
        olds.sort();
        let map: HashMap<i64, i64> = olds.iter().enumerate().map(|(i, o)| (*o, i as i64 + 1)).collect();
        m.exts = olds
            .iter()
            .map(|o| {
                let mut r = clip.exts[o].clone();
                r.head = Line::new(format!("Ext {}", map[o]));
                r
            })
            .collect();
        m.objects = clip
            .objs
            .iter()
            .map(|o| {
                let mut o = o.clone();
                if let Some(e) = o.raw_int("ext") {
                    if let Some(n) = map.get(&e) {
                        o.rec.set("ext", &n.to_string());
                    }
                }
                o
            })
            .collect();
        m.touch();
        write_atomic(path, &m.to_bytes())?;
        Ok(clip.objs.len())
    }

    /// Loads a macro (or any document) as clipboard content.
    pub fn macro_clipboard(path: &Path) -> std::io::Result<Clipboard> {
        let d = Doc::load(path)?;
        let idx: Vec<usize> = (0..d.objects.len()).filter(|i| !d.objects[*i].is_locked()).collect();
        Ok(clip_from(&d, &idx, &HashMap::new()))
    }
}
