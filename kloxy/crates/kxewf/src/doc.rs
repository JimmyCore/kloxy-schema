//! Drawing documents: project pages (`0011.ewd`), standalone documents
//! (`.ewd` from EWF Light/Plan) and forms (`.ewp`). All use `xDocv100`.
//!
//! Sections: `PREVIEW`, `HEADER`, `LAYERS`, `EXTENSION`, `OBJECTS`.
//! `EXTENSION` holds the drawing streams of all symbols used on the page
//! (`Ext n`), objects reference them with `ext n`. Coordinates are points,
//! origin bottom left, y up.

use crate::num::{fmt_nums, key_nums, parse_nums};
use crate::raw::{Entry, Line, ParseError, RawFile, Record, Section};
use crate::style::{self, Style};
use crate::text::{self, Encoding};

/// One object of the OBJECTS section with its effective style.
#[derive(Clone, Debug)]
pub struct Obj {
    pub rec: Record,
    /// Style in effect for this object (after its own style lines).
    pub style: Style,
    /// Stable id on the sheet while it is open (not in the file; `kxmodel::ElementId`). 0 = none yet: the
    /// sheet gives it (`Doc::ids`, `Doc::fix_ids`), also to a copy whose id exists already.
    pub id: u32,
    /// Locked by the user (`Edit::SetLock`): not in the file, kept in the companion file of the project. A part of
    /// the form is locked by its nature and never carries it.
    pub user_lock: bool,
}

impl Obj {
    pub fn new(kind: &str, style: Style) -> Obj {
        Obj { rec: Record::new(format!("Obj {kind}")), style, id: 0, user_lock: false }
    }

    /// An object from a record, without id.
    pub fn from_record(rec: Record, style: Style) -> Obj {
        Obj { rec, style, id: 0, user_lock: false }
    }

    /// Sets start and end of a line (`line x1 y1 x2 y2`).
    pub fn set_line(&mut self, a: [f64; 2], b: [f64; 2]) {
        self.raw_set_nums("line", &[a[0], a[1], b[0], b[1]]);
    }

    /// Sets the frame (`rect x y w h`: lower left corner, width, height) of a text, field or area.
    pub fn set_rect(&mut self, at: [f64; 2], w: f64, h: f64) {
        self.raw_set_nums("rect", &[at[0], at[1], w, h]);
    }

    /// The key of a data field of the form (`Pge_num`, `kx:title`).
    pub fn set_field_key(&mut self, key: &str) {
        self.rec.set("kind", key);
    }

    /// Object kind as it stands in the file (`Symb`, `Line` …). Only for the format: domain logic asks `crate::model`.
    pub fn raw_kind(&self) -> String {
        self.rec.head_value()
    }

    /// Numbers of a key (`pt`, `line` …). Only for the format: domain logic asks `crate::model`.
    pub fn raw_nums(&self, key: &str) -> Option<Vec<f64>> {
        self.rec.get(key).map(|l| parse_nums(l.value()))
    }

    pub fn raw_set_nums(&mut self, key: &str, v: &[f64]) {
        self.rec.set(key, &fmt_nums(v));
    }

    /// Value of a key as text. Only for the format: domain logic asks `crate::model`.
    pub fn raw_get(&self, key: &str) -> Option<String> {
        self.rec.get_str(key)
    }

    pub fn raw_int(&self, key: &str) -> Option<i64> {
        self.raw_get(key).and_then(|s| s.trim().parse().ok())
    }

    /// Text payload (`text N`), lines separated by '\n' for display.
    pub fn text(&self) -> Option<String> {
        let l = self.rec.get("text")?;
        let p = l.payload.as_ref()?;
        Some(text::payload_to_display(&text::decode(p)))
    }

    pub fn set_text(&mut self, s: &str, enc: Encoding) {
        if s.is_empty() {
            self.rec.remove("text");
            return;
        }
        let payload = enc.encode(&text::display_to_payload(s));
        // keep position of existing text line, otherwise append
        self.rec.set_payload("text", payload);
    }

    /// Moves all coordinates by (dx, dy).
    pub fn translate(&mut self, dx: f64, dy: f64) {
        for l in self.rec.lines.iter_mut() {
            let k = l.key_str().to_string();
            let shift: &[bool] = match k.as_str() {
                "pt" => &[true, true],
                "rect" | "bound" => &[true, true, false, false],
                "line" => &[true, true, true, true],
                _ => continue,
            };
            let mut v = parse_nums(l.value());
            if v.len() < shift.len() {
                continue;
            }
            for (i, s) in shift.iter().enumerate() {
                if *s {
                    v[i] += if i % 2 == 0 { dx } else { dy };
                }
            }
            l.text = key_nums(&k, &v).into_bytes();
        }
    }

    /// Applies a point transform to all coordinates (pt, line, rect, bound).
    /// Rects become the bounding box of their transformed corners.
    pub fn map_points(&mut self, f: &dyn Fn([f64; 2]) -> [f64; 2]) {
        for l in self.rec.lines.iter_mut() {
            let k = l.key_str().to_string();
            let v = parse_nums(l.value());
            let nv: Vec<f64> = match k.as_str() {
                "pt" if v.len() >= 2 => {
                    let p = f([v[0], v[1]]);
                    vec![p[0], p[1]]
                }
                "line" if v.len() >= 4 => {
                    let (a, b) = (f([v[0], v[1]]), f([v[2], v[3]]));
                    vec![a[0], a[1], b[0], b[1]]
                }
                "rect" | "bound" if v.len() >= 4 => {
                    let cs = [f([v[0], v[1]]), f([v[0] + v[2], v[1]]), f([v[0], v[1] + v[3]]), f([v[0] + v[2], v[1] + v[3]])];
                    let x0 = cs.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
                    let y0 = cs.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
                    let x1 = cs.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
                    let y1 = cs.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
                    vec![x0, y0, x1 - x0, y1 - y0]
                }
                _ => continue,
            };
            let t = key_nums(&k, &nv).into_bytes();
            if l.text != t {
                l.text = t;
            }
        }
    }

    /// Bounding box (x0, y0, x1, y1).
    pub fn bbox(&self) -> Option<[f64; 4]> {
        let mut bb: Option<[f64; 4]> = None;
        let mut add = |x: f64, y: f64| {
            bb = Some(match bb {
                None => [x, y, x, y],
                Some(b) => [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)],
            })
        };
        for l in &self.rec.lines {
            let v = parse_nums(l.value());
            match l.key() {
                b"pt" if v.len() >= 2 => add(v[0], v[1]),
                b"rect" | b"bound" if v.len() >= 4 => {
                    add(v[0], v[1]);
                    add(v[0] + v[2], v[1] + v[3]);
                }
                b"line" if v.len() >= 4 => {
                    add(v[0], v[1]);
                    add(v[2], v[3]);
                }
                _ => {}
            }
        }
        bb
    }

    pub fn is_locked(&self) -> bool {
        self.raw_kind().ends_with("_lck")
    }
}

/// Parsed HEADER values used for drawing (the type belongs to the model, `kxmodel`).
pub use kxmodel::PageHeader;

#[derive(Clone, Debug)]
pub struct Doc {
    pub raw: RawFile,
    pub objects: Vec<Obj>,
    /// `Ext n` records, index n-1.
    pub exts: Vec<Record>,
    pub enc: Encoding,
    /// Original object/ext snapshot to detect changes.
    orig_bytes_len: usize,
    modified: bool,
    /// State of the content: a new, never recurring value on every change (key of the model in the cache of
    /// the session). A copy keeps it until it is changed itself.
    gen: u64,
    /// next free id (`Obj::id`); ids are never given again on the sheet
    next_id: u32,
    /// the sheet in its session (EWF stores none: the session gives it when the page enters it); not written
    sheet: kxmodel::SheetId,
}

/// What a sheet has besides its objects (head, preview, symbol drawings, state); for `session::delta`.
#[derive(Clone)]
pub(crate) struct DocRest {
    raw: RawFile,
    exts: Vec<Record>,
    enc: Encoding,
    orig_bytes_len: usize,
    modified: bool,
}

/// Next state for [`Doc::gen`] (and the state of the session's project file), unique over all sheets.
pub(crate) fn next_gen() -> u64 {
    static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Takes a shared sheet for changing (copy-on-write) and counts its state on. Objects the last change
/// inserted new or as a copy get their id here (`Doc::fix_ids`); until then `Doc::ids` already gives
/// the same.
pub fn edit_doc(doc: &mut std::sync::Arc<Doc>) -> &mut Doc {
    let d = std::sync::Arc::make_mut(doc);
    d.gen = next_gen();
    d.fix_ids();
    d
}

impl Doc {
    pub fn parse(data: &[u8]) -> Result<Doc, ParseError> {
        let raw = RawFile::parse(data)?;
        let enc = match raw.section("HEADER").and_then(|h| h.get_str("coding")) {
            Some(c) if c.trim().eq_ignore_ascii_case("UTF8") => Encoding::Utf8,
            Some(_) => Encoding::MacRoman,
            // Files without coding line: UTF-8 if their text is valid UTF-8
            None => {
                if std::str::from_utf8(data).is_ok() {
                    Encoding::Utf8
                } else {
                    Encoding::MacRoman
                }
            }
        };
        let mut objects = Vec::new();
        if let Some(sec) = raw.section("OBJECTS") {
            let mut st = Style::initial();
            for r in sec.records() {
                let kind = r.head_value();
                style::apply(r, &kind, &mut st);
                objects.push(Obj { rec: r.clone(), style: st.clone(), id: objects.len() as u32 + 1, user_lock: false });
                // styles set inside tables carry on to later objects
                style::apply_inner(r, &kind, &mut st);
            }
        }
        let exts = raw.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
        let next_id = objects.len() as u32 + 1;
        Ok(Doc { raw, objects, exts, enc, orig_bytes_len: data.len(), modified: false, gen: next_gen(), next_id, sheet: kxmodel::SheetId::default() })
    }

    /// An empty sheet without head, in UTF-8.
    pub fn blank() -> Doc {
        let raw = RawFile { header: Vec::new(), items: Vec::new(), eof: true, tail: Vec::new() };
        Doc { raw, objects: Vec::new(), exts: Vec::new(), enc: Encoding::Utf8, orig_bytes_len: 0, modified: false, gen: next_gen(), next_id: 1, sheet: kxmodel::SheetId::default() }
    }

    /// The sheet this page is in its session (`Session::sheet_id`); 0 outside a session.
    pub fn sheet_id(&self) -> kxmodel::SheetId {
        self.sheet
    }

    /// Only for the session: a page entering it (opened, new, copied) gets its sheet id.
    pub(crate) fn set_sheet_id(&mut self, id: kxmodel::SheetId) {
        self.sheet = id;
    }

    /// Ids of all objects in list order, the way `fix_ids` gives them: an object without id, with a foreign one
    /// (from another sheet) or one that stands further up already (copy) gets the next free one.
    pub fn ids(&self) -> Vec<u32> {
        let mut seen = vec![false; self.next_id as usize];
        let mut next = self.next_id;
        self.objects
            .iter()
            .map(|o| match seen.get_mut(o.id as usize) {
                Some(s) if o.id != 0 && !*s => {
                    *s = true;
                    o.id
                }
                _ => {
                    next += 1;
                    next - 1
                }
            })
            .collect()
    }

    /// Gives every object its id (see `ids`). Runs before every edit (`edit_doc`); in between `ids` gives the
    /// same ids from the same state, so model and tools see them before.
    pub fn fix_ids(&mut self) {
        let ids = self.ids();
        for (o, id) in self.objects.iter_mut().zip(&ids) {
            o.id = *id;
        }
        self.next_id = ids.iter().copied().max().map_or(self.next_id, |m| self.next_id.max(m + 1));
    }

    /// Everything except the objects.
    pub(crate) fn rest(&self) -> DocRest {
        DocRest { raw: self.raw.clone(), exts: self.exts.clone(), enc: self.enc, orig_bytes_len: self.orig_bytes_len, modified: self.modified }
    }

    /// Equal except for the objects?
    pub(crate) fn same_rest(&self, o: &Doc) -> bool {
        self.modified == o.modified && self.enc == o.enc && self.orig_bytes_len == o.orig_bytes_len && self.exts == o.exts && self.raw == o.raw
    }

    /// Is everything except the objects as in `r`?
    pub(crate) fn same_rest_as(&self, r: &DocRest) -> bool {
        self.modified == r.modified && self.enc == r.enc && self.orig_bytes_len == r.orig_bytes_len && self.exts == r.exts && self.raw == r.raw
    }

    /// Sets everything except the objects (ids and state stay).
    pub(crate) fn set_rest(&mut self, r: DocRest) {
        self.raw = r.raw;
        self.exts = r.exts;
        self.enc = r.enc;
        self.orig_bytes_len = r.orig_bytes_len;
        self.modified = r.modified;
    }

    /// Appends a new object (on top) and gives it the next free id.
    pub(crate) fn push_obj(&mut self, mut o: Obj) -> kxmodel::ElementId {
        o.id = self.next_free_id();
        self.next_id = o.id + 1;
        self.objects.push(o);
        kxmodel::ElementId::from_u32(self.next_id - 1)
    }

    /// Inserts a new object at place `at` (e.g. into a group) and gives it the next free id.
    pub(crate) fn insert_obj(&mut self, at: usize, mut o: Obj) -> kxmodel::ElementId {
        o.id = self.next_free_id();
        self.next_id = o.id + 1;
        self.objects.insert(at.min(self.objects.len()), o);
        kxmodel::ElementId::from_u32(self.next_id - 1)
    }

    /// The next id the sheet gives: all objects have smaller ones, every new one gets at least this one.
    pub fn next_free_id(&self) -> u32 {
        self.ids().into_iter().max().map_or(self.next_id, |m| self.next_id.max(m + 1))
    }

    /// The object with id `id`.
    pub fn obj(&self, id: kxmodel::ElementId) -> Option<&Obj> {
        self.objects.get(self.slot_of(id.as_u32())?)
    }

    /// The objects with ids `ids`, in the same order; what does not exist (any more) drops out.
    pub fn objs(&self, ids: &[kxmodel::ElementId]) -> Vec<&Obj> {
        self.slots_of(ids).into_iter().map(|i| &self.objects[i]).collect()
    }

    /// Places of the objects with ids `ids`, in the same order; what does not exist (any more) drops out.
    pub(crate) fn slots_of(&self, ids: &[kxmodel::ElementId]) -> Vec<usize> {
        if ids.len() <= 4 {
            return ids.iter().filter_map(|id| self.slot_of(id.as_u32())).collect();
        }
        let at: std::collections::HashMap<u32, usize> = self.ids().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        ids.iter().filter_map(|id| at.get(&id.as_u32()).copied()).collect()
    }

    /// Ids of the objects at places `slots` (what does not exist drops out).
    pub(crate) fn ids_at(&self, slots: &[usize]) -> Vec<kxmodel::ElementId> {
        let ids = self.ids();
        slots.iter().filter_map(|i| ids.get(*i).map(|id| kxmodel::ElementId::from_u32(*id))).collect()
    }

    /// Place of the object with id `id` in the object list.
    pub fn slot_of(&self, id: u32) -> Option<usize> {
        if id == 0 {
            return None;
        }
        if id < self.next_id {
            // the first with this id (a later one is a copy and gets a new one)
            return self.objects.iter().position(|o| o.id == id);
        }
        // new since the last change: no id in the object yet
        self.ids().iter().position(|x| *x == id)
    }

    pub fn load(path: &std::path::Path) -> std::io::Result<Doc> {
        let data = crate::raw::read_limited(path)?;
        Doc::parse(&data).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// Marks the document as changed (header modify date, preview, tail).
    pub fn touch(&mut self) {
        self.modified = true;
        self.gen = next_gen();
    }

    /// State of the content (see field `gen`).
    pub fn gen(&self) -> u64 {
        self.gen
    }

    /// Replaces the embedded preview (`PREVIEW pdf` / `data N` / bytes), as
    /// EWF stores it for Finder/QuickLook and its page overview.
    pub fn set_preview_pdf(&mut self, pdf: Vec<u8>) {
        let sec = self.raw.section_or_insert("PREVIEW", Some("HEADER"));
        sec.head = Line::new("PREVIEW pdf");
        sec.entries.retain(|e| !matches!(e, Entry::Line(l) if l.key() == b"data"));
        sec.entries.insert(0, Entry::Line(Line::with_payload("data", pdf)));
        self.modified = true;
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn header(&self) -> PageHeader {
        let mut h = PageHeader { grid: 10.0, ..Default::default() };
        let Some(s) = self.raw.section("HEADER") else { return h };
        let arr4 = |k: &str| -> [f64; 4] {
            let v = s.get(k).map(|l| parse_nums(l.value())).unwrap_or_default();
            [v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0), v.get(3).copied().unwrap_or(0.0)]
        };
        h.number = s.get_str("number").unwrap_or_default();
        h.format = s.get_str("format").unwrap_or_default();
        h.paper = arr4("paper");
        h.frame = arr4("frame");
        h.paths = arr4("paths");
        let z = arr4("zero");
        h.zero = [z[0], z[1]];
        if let Some(g) = s.get("grid") {
            if let Some(v) = parse_nums(g.value()).first() {
                h.grid = *v;
            }
        }
        if h.paper[2] <= 0.0 {
            h.paper = [0.0, 0.0, 1680.0, 1188.0];
        }
        h
    }

    pub fn set_header(&mut self, key: &str, value: &str) {
        if let Some(s) = self.raw.section_mut("HEADER") {
            s.set(key, value);
        }
        self.modified = true;
    }

    pub fn ext(&self, n: i64) -> Option<&Record> {
        if n < 1 {
            return None;
        }
        self.exts.get((n - 1) as usize)
    }

    /// Finds an Ext by symbol name and frame, or adds `rec` and returns its number.
    pub fn intern_ext(&mut self, rec: Record) -> i64 {
        let sym = rec.get_str("symbol");
        let frame = rec.get_str("frame");
        let stream_of = |r: &Record| -> Vec<Vec<u8>> { r.lines.iter().filter(|l| l.key() != b"cnt" && l.key() != b"secs").map(|l| l.text.clone()).collect() };
        let want = stream_of(&rec);
        for (i, e) in self.exts.iter().enumerate() {
            if sym.is_some() && e.get_str("symbol") == sym && e.get_str("frame") == frame && stream_of(e) == want {
                return i as i64 + 1;
            }
        }
        let mut rec = rec;
        rec.head = Line::new(format!("Ext {}", self.exts.len() + 1));
        self.exts.push(rec);
        self.exts.len() as i64
    }

    /// Indices of device groups: (SBeg index, SEnd index).
    pub fn groups(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut start = None;
        for (i, o) in self.objects.iter().enumerate() {
            match o.rec.head.value() {
                b"SBeg" => start = Some(i),
                b"SEnd" => {
                    if let Some(s) = start.take() {
                        out.push((s, i));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Like [`Doc::groups`], plus the locked groups (`SBeg_lck` … `SEnd`). For evaluations that also concern
    /// locked devices (references, nets), never for editing.
    pub fn all_groups(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut start = None;
        for (i, o) in self.objects.iter().enumerate() {
            match o.rec.head.value() {
                b"SBeg" | b"SBeg_lck" => start = Some(i),
                b"SEnd" | b"SEnd_lck" => {
                    if let Some(s) = start.take() {
                        out.push((s, i));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Group containing object `i`, if any.
    pub fn group_of(&self, i: usize) -> Option<(usize, usize)> {
        self.groups().into_iter().find(|(s, e)| *s <= i && i <= *e)
    }

    /// Widens the bound of the group holding object `i` to cover its rect (a text that grew).
    pub fn grow_group_bound(&mut self, i: usize) {
        let Some((beg, _)) = self.group_of(i) else { return };
        let (Some(r), Some(b)) = (self.objects[i].raw_nums("rect").filter(|v| v.len() >= 4), self.objects[beg].raw_nums("bound").filter(|v| v.len() >= 4)) else { return };
        let (x0, y0) = (b[0].min(r[0]), b[1].min(r[1]));
        let (x1, y1) = ((b[0] + b[2]).max(r[0] + r[2]), (b[1] + b[3]).max(r[1] + r[3]));
        let grown = [x0.floor(), y0.floor(), (x1 - x0).ceil(), (y1 - y0).ceil()];
        if grown != [b[0], b[1], b[2], b[3]] {
            self.objects[beg].raw_set_nums("bound", &grown);
        }
    }

    /// Lasting keys of all objects (see `object_key`) with their id, in drawing order.
    pub fn object_keys(&self) -> Vec<(kxmodel::ElementId, String)> {
        let groups = self.groups();
        self.ids().into_iter().enumerate().filter_map(|(i, id)| Some((kxmodel::ElementId::from_u32(id), self.object_key(i, &groups)?))).collect()
    }

    /// The lasting keys of the objects the user locked (see `object_key`); a form part never counts.
    pub fn lock_keys(&self) -> std::collections::BTreeSet<String> {
        if !self.objects.iter().any(|o| o.user_lock) {
            return Default::default();
        }
        let ids: std::collections::HashSet<u32> = self.ids().into_iter().zip(&self.objects).filter(|(_, o)| o.user_lock && !o.is_locked()).map(|(id, _)| id).collect();
        self.object_keys().into_iter().filter(|(id, _)| ids.contains(&id.as_u32())).map(|(_, k)| k).collect()
    }

    /// Locks every object whose key is in `keys` (a form part is left); returns how many it locked.
    pub fn lock_by_keys(&mut self, keys: &std::collections::BTreeSet<String>) -> usize {
        let hit: std::collections::HashSet<u32> = self.object_keys().into_iter().filter(|(_, k)| keys.contains(k)).map(|(id, _)| id.as_u32()).collect();
        let mut n = 0;
        for (id, o) in self.ids().into_iter().zip(self.objects.iter_mut()) {
            if hit.contains(&id) && !o.is_locked() && !o.user_lock {
                o.user_lock = true;
                n += 1;
            }
        }
        n
    }

    /// Lasting key of object `idx` as it stands in the file: a device (from `groups`) by symbol kind and
    /// insertion point (`dev|MGer_M|x|y`), otherwise object kind, outline and text (`obj|Line|x0|y0|x1|y1|`).
    /// Stored (the locks of the objects), so leave it unchanged.
    pub fn object_key(&self, idx: usize, groups: &[(usize, usize)]) -> Option<String> {
        fn r(v: f64) -> String {
            let t = (v * 10.0).round() / 10.0;
            // "-0.0" and "0.0" are the same position
            format!("{:.1}", if t == 0.0 { 0.0 } else { t })
        }
        let o = self.objects.get(idx)?;
        if let Some((a, b)) = groups.iter().find(|(a, b)| (*a..=*b).contains(&idx)) {
            let s = self.objects[*a..=*b].iter().find(|x| x.raw_kind() == "Symb")?;
            let pt = s.raw_nums("pt").filter(|v| v.len() >= 2)?;
            let kind = s.raw_get("kind").unwrap_or_default().trim().to_string();
            return Some(format!("dev|{kind}|{}|{}", r(pt[0]), r(pt[1])));
        }
        let bb = o.bbox()?;
        let text = o.text().unwrap_or_default().trim().to_string();
        Some(format!("obj|{}|{}|{}|{}|{}|{text}", o.raw_kind(), r(bb[0]), r(bb[1]), r(bb[2]), r(bb[3])))
    }

    /// Serialises the document. Untouched documents are byte identical
    /// to the input.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut raw = self.raw.clone();
        // OBJECTS with style fix-ups
        let mut running = Style::initial();
        let mut entries = Vec::with_capacity(self.objects.len());
        for o in &self.objects {
            let mut rec = o.rec.clone();
            let kind = o.raw_kind();
            style::fix_up(&mut rec, &kind, &o.style, &mut running);
            entries.push(Entry::Record(rec));
        }
        let n_obj = entries.len();
        {
            let sec = raw.section_or_insert("OBJECTS", None);
            // keep non-record lines (none in practice) after the records
            let extra: Vec<Entry> = sec.entries.iter().filter(|e| matches!(e, Entry::Line(_))).cloned().collect();
            sec.entries = entries;
            sec.entries.extend(extra);
            sec.set_count(n_obj);
        }
        // EXTENSION with usage counts
        let mut counts = vec![0usize; self.exts.len()];
        for o in &self.objects {
            if let Some(n) = o.raw_int("ext") {
                if n >= 1 && (n as usize) <= counts.len() {
                    counts[n as usize - 1] += 1;
                }
            }
        }
        if !self.exts.is_empty() || raw.section("EXTENSION").is_some() {
            let sec = raw.section_or_insert("EXTENSION", Some("OBJECTS"));
            let mut ents = Vec::new();
            for (i, e) in self.exts.iter().enumerate() {
                let mut e = e.clone();
                // Only touch cnt of streams whose usage changed, so that
                // unchanged files keep their original value.
                if self.orig_usage(i + 1).unwrap_or(0) != counts[i] {
                    e.set("cnt", &counts[i].to_string());
                }
                ents.push(Entry::Record(e));
            }
            sec.entries = ents;
            sec.set_count(self.exts.len());
        }
        // single layer: `used` counts its objects. Some files carry a stale
        // value, so only shift it by the change in object count.
        let orig_n = self.raw.section("OBJECTS").map(|s| s.records().count()).unwrap_or(0);
        if n_obj != orig_n {
            if let Some(l) = raw.section_mut("LAYERS") {
                if l.records().count() == 1 {
                    if let Some(r) = l.records_mut().next() {
                        if let Some(u) = r.get_str("used").and_then(|s| s.trim().parse::<i64>().ok()) {
                            let nu = (u + n_obj as i64 - orig_n as i64).max(0);
                            r.set("used", &nu.to_string());
                        }
                    }
                }
            }
        }
        if self.modified {
            raw.clear_tail();
        }
        raw.to_bytes()
    }

    /// How often ext `n` was referenced in the file as read.
    fn orig_usage(&self, n: usize) -> Option<usize> {
        let sec = self.raw.section("OBJECTS")?;
        Some(sec.records().filter(|r| r.get_str("ext").and_then(|s| s.trim().parse::<usize>().ok()) == Some(n)).count())
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        write_atomic(path, &self.to_bytes())
    }

    pub fn orig_len(&self) -> usize {
        self.orig_bytes_len
    }
}

/// Writes via temp file + rename, so a crash never leaves a half file.
/// Backups are the caller's job (they must not land inside a `.ewf`).
pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp~");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    // Windows: a virus scanner or the indexing service often holds a freshly written file open for a moment
    // (error 32, "used by another process"). Then wait briefly and try again, at most about three seconds
    // (under load, e.g. during the full test run, one second was not enough).
    let mut tries = 0;
    loop {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if tries < 60 && (e.raw_os_error() == Some(32) || e.raw_os_error() == Some(5)) => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
}

/// Builds an empty section helper for new documents.
pub fn empty_section(name: &str) -> Section {
    Section::new(name)
}
