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

/// The logo of a project as kloxy keeps it.
#[derive(Clone, Debug)]
pub enum Logo {
    Text(TextLogo),
    /// a PNG file as [`canonical_png`] writes it, shown on every sheet fitted into the logo area
    Picture(Vec<u8>),
    /// a drawing stream of the project (its `Ext` record), as EWF draws logos
    Drawing(Record),
}

impl Logo {
    /// Do both draw the same? A drawing stream is compared without the numbers EWF gives it.
    pub fn same(&self, other: &Logo) -> bool {
        self.bare() == other.bare()
    }

    /// What the logo draws as bytes: the same for logos that draw the same.
    pub fn bare(&self) -> Vec<u8> {
        match self {
            Logo::Text(t) => format!("text {:?} {} {}", t.lines, t.size, t.bold).into_bytes(),
            Logo::Picture(png) => [b"picture ".as_slice(), png].concat(),
            Logo::Drawing(r) => [b"drawing ".as_slice(), &bare_stream(r).to_bytes()].concat(),
        }
    }

    /// The text of the logo when it has the shape of a text logo: lines, size and weight, as [`Session::text_logo`] reads it.
    pub fn as_text(&self) -> Option<TextLogo> {
        match self {
            Logo::Text(t) => Some(t.clone()),
            Logo::Picture(_) => None,
            Logo::Drawing(r) => text_of_record(r),
        }
    }
}

/// A PNG as the logo keeps it: decoded and written again, so two files of the same picture are the same bytes.
pub fn canonical_png(png: &[u8]) -> std::io::Result<Vec<u8>> {
    Ok(crate::image::encode_png(&crate::image::decode_png(png)?))
}

/// The record without what only its place in the file gives it: the number, the count, the time and the logo id.
fn bare_stream(r: &Record) -> Record {
    let mut r = r.clone();
    r.head = Line::new("Ext 0");
    ["cnt", "secs", "symbol"].iter().for_each(|k| r.remove(k));
    r
}

fn same_stream(a: &Record, b: &Record) -> bool {
    bare_stream(a) == bare_stream(b)
}

fn text_of_record(r: &Record) -> Option<TextLogo> {
    let t = r.get("Text").and_then(|l| l.payload.as_ref()).map(|b| crate::text::decode(b))?;
    let size = r.get_str("tsize").and_then(|v| v.trim().parse().ok()).unwrap_or(24.0);
    let bold = r.get_str("tface").map(|v| v.trim() == "1").unwrap_or(false);
    Some(TextLogo { lines: t.split(['\r', '\n']).map(|s| s.to_string()).collect(), size, bold })
}

/// The drawing stream of a text logo for the logo `id`; `None` without a line.
fn text_logo_record(id: &str, logo: &TextLogo) -> Option<Record> {
    let size = logo.size.max(4.0);
    let lines: Vec<&str> = logo.lines.iter().map(|s| s.as_str()).filter(|s| !s.trim().is_empty()).collect();
    if lines.is_empty() {
        return None;
    }
    let w = lines.iter().map(|l| text_width(l, size) * if logo.bold { 1.08 } else { 1.0 }).fold(0.0, f64::max).ceil() + 2.0;
    let h = (size * lines.len() as f64).ceil();
    let (x0, y0) = (-(w / 2.0).round(), -(h / 2.0).round());
    let mut r = Record::new("Ext 0");
    for (k, v) in [("cnt", "1".to_string()), ("symbol", id.to_string()), ("secs", "0".into()), ("unit", "pt".into()), ("scale", "0".into())] {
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
    r.lines.push(Line::with_payload("Text", lines.join("\r").into_bytes()));
    Some(r)
}

/// The picture logos of a page: object index, logo area and the logo id the picture was made for.
fn picture_places(doc: &Doc) -> Vec<(usize, [f64; 4], String)> {
    logo_targets(doc)
        .into_iter()
        .filter(|(i, _, _)| doc.objects[*i].raw_kind() == "Pict_lck")
        .filter_map(|(i, area, ext)| {
            let subj = ext.and_then(|e| doc.ext(e)).and_then(|r| r.get("data")).and_then(|l| l.payload.as_ref()).and_then(|p| crate::image::pdf_subject(p))?;
            Some((i, area, subj.split_whitespace().nth(5).unwrap_or("KLX001").to_string()))
        })
        .collect()
}

/// Puts the logo objects back in place of the picture logos of `doc`; the pictures nothing shows any more go.
pub(crate) fn logo_objects_back(doc: &mut Doc) -> usize {
    let found = picture_places(doc);
    let mut pictures: Vec<i64> = found.iter().filter_map(|(i, _, _)| doc.objects[*i].raw_int("ext")).collect();
    for (i, area, _) in &found {
        let mut o = crate::doc::Obj::new("Logo_lck", crate::style::Style::initial());
        o.rec.lines.push(Line::new(format!("rect {}", fmt_nums(area))));
        // as a form names it: the logo of the project
        o.rec.lines.push(Line::new(format!("sign {}", crate::draw::PROJECT_LOGO)));
        o.rec.lines.push(Line::new("align 85"));
        o.rec.lines.push(Line::new("logo 1"));
        doc.objects[*i] = o;
    }
    // from the last: a number that goes shifts the ones after it
    pictures.sort_unstable_by(|a, b| b.cmp(a));
    pictures.dedup();
    for n in pictures {
        if !doc.objects.iter().any(|o| o.raw_int("ext") == Some(n)) {
            drop_ext(doc, n);
        }
    }
    found.len()
}

/// Takes drawing stream `n` out of `doc`; the streams after it and the objects that name them are numbered anew.
fn drop_ext(doc: &mut Doc, n: i64) {
    if n < 1 || n as usize > doc.exts.len() {
        return;
    }
    doc.exts.remove(n as usize - 1);
    for (k, e) in doc.exts.iter_mut().enumerate().skip(n as usize - 1) {
        e.head = Line::new(format!("Ext {}", k + 1));
    }
    for o in doc.objects.iter_mut() {
        if let Some(e) = o.raw_int("ext").filter(|e| *e > n) {
            o.rec.set("ext", &(e - 1).to_string());
        }
    }
}

/// One logo place of a page that has to change to show a picture.
struct PictureEdit {
    index: usize,
    rect: [f64; 4],
    pdf: Vec<u8>,
    ext: Option<i64>,
}

/// The logo places of `doc` that do not show `raster` yet, fitted into their area (3 pt margin, aspect kept).
fn picture_edits(doc: &Doc, raster: &crate::image::Raster, id: &str) -> Vec<PictureEdit> {
    let mut out = Vec::new();
    for (index, area, ext) in logo_targets(doc) {
        let (aw, ah) = ((area[2] - 6.0).max(1.0), (area[3] - 6.0).max(1.0));
        let s = (aw / raster.w as f64).min(ah / raster.h as f64);
        let (w, h) = ((raster.w as f64 * s).round(), (raster.h as f64 * s).round());
        let rect = [area[0] + (area[2] - w) / 2.0, area[1] + (area[3] - h) / 2.0, w, h];
        let subject = format!("{LOGO_SUBJECT} {} {} {} {} {}", fmt_num(area[0]), fmt_num(area[1]), fmt_num(area[2]), fmt_num(area[3]), id);
        let pdf = crate::image::raster_to_pdf(raster, w, h, &subject);
        let same = ext.and_then(|e| doc.ext(e)).and_then(|r| r.get("data")).and_then(|l| l.payload.as_ref()).map(|p| *p == pdf).unwrap_or(false)
            && doc.objects[index].raw_nums("rect").map(|r| r.iter().zip(rect.iter()).all(|(a, b)| (a - b).abs() < 0.01)).unwrap_or(false);
        if !same {
            out.push(PictureEdit { index, rect, pdf, ext });
        }
    }
    out
}

/// Puts the picture of `e` in place of the logo object.
fn apply_picture(doc: &mut Doc, e: PictureEdit) {
    let mut rec = Record::new("Ext 0");
    rec.lines.push(Line::new("cnt 1"));
    rec.lines.push(Line::new("image pdf"));
    rec.lines.push(Line::new("rect 0 0 0-0"));
    rec.lines.push(Line::with_payload("data", e.pdf));
    let en = match e.ext {
        Some(n) if n >= 1 && (n as usize) <= doc.exts.len() => {
            rec.head = doc.exts[n as usize - 1].head.clone();
            doc.exts[n as usize - 1] = rec;
            n
        }
        _ => {
            rec.head = Line::new(format!("Ext {}", doc.exts.len() + 1));
            doc.exts.push(rec);
            doc.exts.len() as i64
        }
    };
    let mut o = crate::doc::Obj::new("Pict_lck", crate::style::Style::initial());
    o.rec.lines.push(Line::new(format!("rect {}", fmt_nums(&e.rect))));
    o.rec.lines.push(Line::new("type pdf"));
    o.rec.lines.push(Line::new(format!("ext {en}")));
    doc.objects[e.index] = o;
}

/// Makes the logo places of `doc` (a form) show `logo`: a picture replaces the logo objects; a drawing stream is
/// returned for the objects to draw.
pub fn show_logo(doc: &mut Doc, logo: &Logo) -> Option<OneLogo> {
    match logo {
        Logo::Picture(png) => {
            if let Ok(raster) = crate::image::decode_png(png) {
                for e in picture_edits(doc, &raster, "KLX001") {
                    apply_picture(doc, e);
                }
            }
            None
        }
        Logo::Text(t) => text_logo_record("", t).map(OneLogo),
        Logo::Drawing(r) => Some(OneLogo(r.clone())),
    }
}

/// The one logo drawing a form has, whatever the sign of its logo object says.
pub struct OneLogo(pub Record);

impl crate::draw::LogoResolver for OneLogo {
    fn logo(&self, _: &str) -> Option<&Record> {
        Some(&self.0)
    }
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
        let Some(r) = text_logo_record(&id, logo) else { return false };
        self.put_logo_record(&id, r)
    }

    /// Puts the drawing stream `r` of the logo `id` into the project: in place of the one it has, else as a new one.
    fn put_logo_record(&mut self, id: &str, mut r: Record) -> bool {
        let Some(p) = self.project_mut() else { return false };
        r.set("symbol", id);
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
                hd.set("logo", id);
            }
        }
        p.mark_modified();
        true
    }

    /// The logo of the project as it is drawn: a picture on the pages, else the drawing stream of the project, which is a
    /// text logo when it is exactly what [`Session::set_text_logo`] makes.
    pub fn logo(&mut self) -> Option<Logo> {
        if let Some(png) = self.picture_logo() {
            return Some(Logo::Picture(png));
        }
        let id = self.logo_id()?;
        let rec = self.project()?.main.section("EXTENSION")?.records().find(|r| r.get_str("symbol").map(|s| s.trim() == id).unwrap_or(false))?.clone();
        if let Some(t) = self.text_logo() {
            if text_logo_record("", &t).is_some_and(|g| same_stream(&g, &rec)) {
                return Some(Logo::Text(t));
            }
        }
        Some(Logo::Drawing(rec))
    }

    /// The picture logo of the pages (PNG as [`canonical_png`] writes it), when they have one.
    fn picture_logo(&mut self) -> Option<Vec<u8>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in nums {
            self.ensure_loaded(n).ok()?;
            let doc = &self.pages[&n].doc;
            let targets = logo_targets(doc);
            if targets.is_empty() {
                continue;
            }
            let pdf = targets.iter().find_map(|(_, _, ext)| ext.and_then(|e| doc.ext(e)).and_then(|r| r.get("data")).and_then(|l| l.payload.clone()))?;
            return crate::image::pdf_raster(&pdf).map(|r| crate::image::encode_png(&r));
        }
        None
    }

    /// Makes the project show `logo`. Returns the number of changes, 0 when it shows it already.
    pub fn set_logo(&mut self, logo: &Logo) -> std::io::Result<usize> {
        if self.logo().is_some_and(|now| now.same(logo)) {
            return Ok(0);
        }
        match logo {
            Logo::Picture(png) => self.set_image_logo(png),
            Logo::Text(t) => {
                let n = self.remove_image_logo()?;
                Ok(n + usize::from(self.set_text_logo(t)))
            }
            Logo::Drawing(rec) => {
                let n = self.remove_image_logo()?;
                let id = self.logo_id().unwrap_or_else(|| "KLX001".into());
                Ok(n + usize::from(self.put_logo_record(&id, rec.clone())))
            }
        }
    }

    /// Takes the logo away: the picture on the pages and the drawing stream of the project. Returns the number of changes.
    pub fn clear_logo(&mut self) -> std::io::Result<usize> {
        let mut n = self.remove_image_logo()?;
        let Some(id) = self.logo_id() else { return Ok(n) };
        let Some(p) = self.project_mut() else { return Ok(n) };
        let sec = p.main_mut().section_or_insert("EXTENSION", None);
        let before = sec.entries.len();
        sec.entries.retain(|e| !matches!(e, Entry::Record(r) if r.get_str("symbol").is_some_and(|s| s.trim() == id)));
        if sec.entries.len() < before {
            let mut k = 0;
            for r in sec.records_mut() {
                k += 1;
                r.head = Line::new(format!("Ext {k}"));
            }
            sec.set_count(k);
            n += 1;
        }
        if let Some(h) = p.main_mut().section_mut("HEADER") {
            h.entries.retain(|e| !matches!(e, Entry::Line(l) if l.key() == b"logo"));
        }
        p.mark_modified();
        Ok(n)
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
            let edits = picture_edits(&self.pages[&n].doc, &raster, &id);
            if edits.is_empty() {
                continue;
            }
            let doc = self.doc_mut(n).unwrap();
            edits.into_iter().for_each(|e| apply_picture(doc, e));
            changed += 1;
        }
        Ok(changed)
    }

    /// Puts the text logo object back where a kloxy.ai picture logo is.
    pub fn remove_image_logo(&mut self) -> std::io::Result<usize> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            if !picture_places(&self.pages[&n].doc).is_empty() {
                logo_objects_back(self.doc_mut(n).unwrap());
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Current text logo lines of the project (for display/editing).
    pub fn text_logo(&self) -> Option<TextLogo> {
        let id = self.logo_id()?;
        let p = self.project()?;
        let r = p.main.section("EXTENSION")?.records().find(|r| r.get_str("symbol").map(|s| s.trim() == id).unwrap_or(false))?;
        text_of_record(r)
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
