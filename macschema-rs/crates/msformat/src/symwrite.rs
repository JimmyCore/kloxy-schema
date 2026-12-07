//! Writing symbols (`.ews`) and symbol libraries (`.ewl` folders) in EWF's own format
//! (plan `docs/cad-kern-plan.md` C6).
//!
//! Format as read from EWF's libraries (EWF 6):
//! * 256 byte header: `\0\0\x01\0xSymv100STRP\n` + date, number, author, program, copyright,
//!   system, user lines, padded with `\0`; then `PREVIEW pdf` / `END` (empty preview).
//! * `GRAPHIC`: `symbol <id>`, `secs` (seconds since 1904), `kind`, `unit pt`, `scale 0`, `frame`,
//!   `name`, `stream` + drawing (`pt 0 0`, `Line`, `Rect`, `Oval`, texts with `rect` + `Text N`), `End`.
//! * `OBJECTS n`: `Obj Symb` (kind, rect = frame, `typ <group>`), then the text fields (`sKen`,
//!   `sOrt`, `sTyp`, `sBez`, `sTx1` …, `sLge`) and the connections `sAns` (`pt`, `kind` = running
//!   index, label `text N`). Style values in the list are sticky; every object here states its own.
//! * `TYPES n` with the article group placeholder.
//! * Library folder: `_index.txt` with `SECTORS`, per sector `GROUPS`, per group `SYMBOLS` (`item`).
//!   Symbol id = sector code + group code + item (`FHB001`).
//!
//! Symbols written here have not been opened in a real EWF yet (Mac test list).

use crate::library::SymbolFile;
use crate::num::{fmt_nums, parse_nums};
use crate::raw::{Line, Record};
use crate::style::{Attr, Style};
use std::path::{Path, PathBuf};

/// A text field of a symbol.
#[derive(Clone, Debug)]
pub struct FieldSpec {
    /// `sKen`, `sOrt`, `sTyp`, `sBez`, `sTx1` …, `sLge`
    pub kind: String,
    pub rect: [f64; 4],
    pub size: f64,
    /// 0 left, 1 centre, 2 right
    pub just: i32,
    /// sample text shown until the field is filled (empty: none)
    pub sample: String,
    /// text style the field had in the file (font, face, line, colour); sizes and alignment above win
    pub style: Option<Style>,
}

impl Default for FieldSpec {
    fn default() -> Self {
        FieldSpec { kind: "sTx1".into(), rect: [0.0, 0.0, 60.0, 12.0], size: 12.0, just: 0, sample: String::new(), style: None }
    }
}

/// A connection.
#[derive(Clone, Debug)]
pub struct PinSpec {
    pub name: String,
    pub pt: [f64; 2],
    /// rectangle of the connection label
    pub rect: [f64; 4],
    /// label size and alignment (0 left, 1 centre, 2 right)
    pub size: f64,
    pub just: i32,
    /// text style the label had in the file
    pub style: Option<Style>,
}

impl Default for PinSpec {
    fn default() -> Self {
        PinSpec { name: String::new(), pt: [0.0, 0.0], rect: [0.0, 0.0, 15.0, 12.0], size: 12.0, just: 0, style: None }
    }
}

/// A text of the drawing (not a field), e.g. `ϑ` or `M`.
#[derive(Clone, Debug)]
pub struct DrawText {
    pub rect: [f64; 4],
    pub size: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct SymbolSpec {
    /// `FHB001`
    pub id: String,
    pub name: String,
    /// `MGer_B`, `lMod_000` …
    pub kind: String,
    pub frame: [f64; 4],
    /// drawing: `Line x1 y1 x2 y2`, `Rect x y w h`, `Oval x y w h`, `lsize 1` … (one per entry)
    pub stream: Vec<String>,
    pub texts: Vec<DrawText>,
    /// article group placeholder (`<B-AKTIV>`), empty: none
    pub typ: String,
    pub fields: Vec<FieldSpec>,
    pub pins: Vec<PinSpec>,
    /// drawing lines taken over verbatim from an existing symbol (written after `stream`)
    pub raw_stream: Vec<Line>,
    /// the drawing as editable shapes; when set it is written instead of `raw_stream`
    pub shapes: Option<Vec<crate::symdraw::Shape>>,
    /// other objects taken over verbatim (contact slots …)
    pub extra: Vec<Record>,
    /// pipe/duct connection points (`Obj sPnt`, principle symbols); names are kept apart
    /// (`msproject::ports`), the format has no text for them
    pub ports: Vec<[f64; 2]>,
}

fn nums(key: &str, v: &[f64]) -> String {
    // EWF writes negative numbers without a space before the sign ("Rect -20-50 60 50")
    format!("{key} {}", fmt_nums(v))
}

fn payload(out: &mut Vec<u8>, key: &str, text: &str) {
    let b = crate::text::display_to_payload(text).into_bytes();
    out.extend_from_slice(format!("{key} {}\n", b.len()).as_bytes());
    out.extend_from_slice(&b);
    out.push(b'\n');
}

fn line(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(b'\n');
}

/// The 256 byte header.
pub(crate) fn header(date: &str) -> Vec<u8> {
    let mut h = vec![0u8, 0, 1, 0];
    let text = format!("xSymv100STRP\n{date}\n0000-P01\nkloxy.ai\nkloxy.ai\nkloxy.ai\n\nkloxy.ai\n\n");
    h.extend_from_slice(text.as_bytes());
    h.resize(256, 0);
    h
}

/// Seconds since 1904-01-01 (EWF's `secs`) and `dd.mm.yyyy hh:mm:ss` of now (UTC).
pub(crate) fn now() -> (u64, String) {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = unix / 86400;
    let rem = unix % 86400;
    // civil date from days since 1970-01-01 (Howard Hinnant)
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (unix + 2_082_844_800, format!("{d:02}.{m:02}.{y} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60))
}

/// The bytes of a symbol file.
pub fn symbol_bytes(s: &SymbolSpec) -> Vec<u8> {
    let (secs, date) = now();
    let mut out = header(&date);
    line(&mut out, "PREVIEW pdf");
    line(&mut out, "END");
    line(&mut out, "GRAPHIC");
    line(&mut out, &format!("symbol {}", s.id));
    line(&mut out, &format!("secs {secs}"));
    if !s.kind.is_empty() {
        line(&mut out, &format!("kind {}", s.kind));
    }
    line(&mut out, "unit pt");
    line(&mut out, "scale 0");
    line(&mut out, &nums("frame", &s.frame));
    line(&mut out, &format!("name {}", s.name));
    line(&mut out, "stream");
    line(&mut out, "pt 0 0");
    // a drawing taken from a file or edited is written as it is (it sets its own style lines);
    // a drawing made of the simple `stream` lines gets the usual defaults
    let drawn: Option<Vec<Line>> = match &s.shapes {
        Some(sh) => Some(crate::symdraw::shape_lines(sh)),
        None if !s.raw_stream.is_empty() => Some(s.raw_stream.clone()),
        None => None,
    };
    match drawn {
        Some(lines) => {
            for l in &lines {
                l.write(&mut out);
            }
        }
        None => {
            for l in ["lcaps 1", "ljoin 1", "lsize 1"] {
                line(&mut out, l);
            }
            for l in &s.stream {
                line(&mut out, l);
            }
            for t in &s.texts {
                line(&mut out, "tfont Helvetica");
                line(&mut out, &format!("tsize {}", crate::num::fmt_num(t.size)));
                line(&mut out, &nums("rect", &t.rect));
                payload(&mut out, "Text", &t.text);
            }
        }
    }
    line(&mut out, "End");
    line(&mut out, "END");
    line(&mut out, &format!("OBJECTS {}", 1 + s.ports.len() + s.fields.len() + s.pins.len() + s.extra.len()));
    line(&mut out, "Obj Symb");
    line(&mut out, "pt 0 0");
    if !s.kind.is_empty() {
        line(&mut out, &format!("kind {}", s.kind));
    }
    line(&mut out, &nums("rect", &s.frame));
    if !s.typ.is_empty() {
        line(&mut out, &format!("typ {}", s.typ));
    }
    line(&mut out, "End");
    for p in &s.ports {
        line(&mut out, "Obj sPnt");
        line(&mut out, &nums("pt", p));
        line(&mut out, "End");
    }
    // text style lines of an object: font, size, alignment, face, line, colour (the file's own
    // values when the object came from a file)
    let text_style = |out: &mut Vec<u8>, st: &Option<Style>, size: f64, just: i32, tline: Option<&str>| {
        let get = |a: Attr| st.as_ref().and_then(|s| s.get(a)).map(|v| v.to_string());
        line(out, &format!("tfont {}", get(Attr::Tfont).unwrap_or_else(|| "ArialNarrow".into())));
        line(out, &format!("tsize {}", crate::num::fmt_num(size)));
        line(out, &format!("tjust {just}"));
        line(out, &format!("tface {}", get(Attr::Tface).unwrap_or_else(|| "0".into())));
        if let Some(l) = get(Attr::Tline).or_else(|| tline.map(|v| v.to_string())) {
            line(out, &format!("tline {l}"));
        }
        if let Some(c) = get(Attr::Tcolor) {
            line(out, &format!("tcolor {c}"));
        }
        if let Some(r) = get(Attr::Rotate) {
            line(out, &format!("rotate {r}"));
        }
    };
    let field = |out: &mut Vec<u8>, f: &FieldSpec| {
        line(out, &format!("Obj {}", f.kind));
        text_style(out, &f.style, f.size, f.just, Some("1"));
        if f.kind == "sTyp" {
            line(out, "kind typ");
        } else if f.kind != "sKen" && f.kind != "sOrt" && f.kind != "sLge" {
            line(out, "kind 0");
        }
        line(out, &nums("rect", &f.rect));
        if !f.sample.is_empty() {
            payload(out, "text", &f.sample);
        }
        line(out, "End");
    };
    // the tag first (EWF's order), then the other fields, the connections, the rest
    for f in s.fields.iter().filter(|f| f.kind == "sKen" || f.kind == "sOrt") {
        field(&mut out, f);
    }
    for (k, p) in s.pins.iter().enumerate() {
        line(&mut out, "Obj sAns");
        text_style(&mut out, &p.style, p.size, p.just, None);
        line(&mut out, &nums("pt", &p.pt));
        line(&mut out, &format!("kind {k}"));
        line(&mut out, &nums("rect", &p.rect));
        if !p.name.is_empty() {
            payload(&mut out, "text", &p.name);
        }
        line(&mut out, "End");
    }
    for f in s.fields.iter().filter(|f| f.kind != "sKen" && f.kind != "sOrt") {
        field(&mut out, f);
    }
    for r in &s.extra {
        r.write(&mut out);
    }
    line(&mut out, "END");
    if s.typ.is_empty() {
        line(&mut out, "TYPES 0");
    } else {
        line(&mut out, "TYPES 1");
        line(&mut out, &format!("typ {}", s.typ));
    }
    line(&mut out, "END");
    line(&mut out, "EOF");
    out
}

/// A group of a library: code (`B`), name, symbols (item number `001`, spec).
pub struct GroupSpec {
    pub code: String,
    pub name: String,
    pub symbols: Vec<(String, SymbolSpec)>,
}

/// File in a library folder that remembers what [`write_library`] wrote: one line `<id> <hash>` per symbol, the hash
/// over the file as written. A file whose hash no longer matches was changed by someone (symbol editor, by hand) and is
/// never replaced again.
pub const MANIFEST: &str = "_kloxy.txt";

/// FNV-1a over the bytes (stable across program versions, unlike the std hasher).
pub(crate) fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x0100_0000_01b3))
}

/// A symbol file without what changes on every write: the header (date) and the `secs` line.
pub(crate) fn timeless(b: &[u8]) -> Vec<u8> {
    let body = b.get(256..).unwrap_or(b);
    body.split(|c| *c == b'\n').filter(|l| !l.starts_with(b"secs ")).flat_map(|l| l.iter().copied().chain(std::iter::once(b'\n'))).collect()
}

fn read_manifest(root: &Path) -> Vec<(String, u64)> {
    read_text(&root.join(MANIFEST))
        .map(|t| {
            t.lines()
                .filter_map(|l| {
                    let (id, h) = l.trim().split_once(' ')?;
                    Some((id.to_string(), u64::from_str_radix(h.trim(), 16).ok()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn write_manifest(root: &Path, m: &[(String, u64)]) -> std::io::Result<()> {
    let mut m = m.to_vec();
    m.sort();
    std::fs::write(root.join(MANIFEST), m.iter().map(|(id, h)| format!("{id} {h:016x}\n")).collect::<String>())
}

/// Text of an index file: UTF-8, else MacRoman (like [`crate::library::Library::open`]); `None` if it is missing.
pub(crate) fn read_text(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| crate::text::decode(&b))
}

/// Writes a library folder `<dir>/<name>.ewl` with the sector `sector` (other sectors of the folder stay).
/// The symbols of `groups` are written when they are missing or when the program brings a new version of them, but
/// only as long as nobody changed the file since it was written (see [`MANIFEST`]): a symbol adapted in the symbol
/// editor stays as it is. Other files in the folder are left alone. Returns the library folder.
pub fn write_library(dir: &Path, name: &str, sector: (&str, &str), groups: &[GroupSpec]) -> std::io::Result<PathBuf> {
    let root = dir.join(format!("{name}.ewl"));
    let sec = root.join(sector.0);
    std::fs::create_dir_all(&sec)?;
    let index = |p: &Path, body: String| std::fs::write(p.join("_index.txt"), format!("{body}END\nEOF\n"));
    // sectors someone added are kept
    let mut sectors: Vec<(String, String)> = read_text(&root.join("_index.txt"))
        .map(|t| {
            t.lines()
                .filter_map(|l| l.trim().strip_prefix("name "))
                .map(|n| n.split_once(' ').map(|(c, n)| (c.to_string(), n.trim().to_string())).unwrap_or((n.to_string(), String::new())))
                .filter(|(c, _)| !c.is_empty())
                .collect()
        })
        .unwrap_or_default();
    match sectors.iter_mut().find(|s| s.0 == sector.0) {
        Some(s) => s.1 = sector.1.to_string(),
        None => sectors.insert(0, (sector.0.to_string(), sector.1.to_string())),
    }
    index(&root, format!("SECTORS {}\n{}", sectors.len(), sectors.iter().map(|s| format!("name {} {}\n", s.0, s.1)).collect::<String>()))?;
    // groups someone added (symbol editor) are read before the index is written again
    let mut all = read_groups(&root, sector.0);
    for gr in groups {
        if !all.iter().any(|g| g.0 == gr.code) {
            all.push((gr.code.clone(), gr.name.clone()));
        }
    }
    let mut manifest = read_manifest(&root);
    for gr in groups {
        let gd = sec.join(&gr.code);
        std::fs::create_dir_all(&gd)?;
        for (item, spec) in &gr.symbols {
            let file = gd.join(format!("{item}.ews"));
            let id = format!("{}{}{item}", sector.0, gr.code);
            let known = manifest.iter().position(|(i, _)| *i == id);
            let new = symbol_bytes(spec);
            if let Ok(old) = std::fs::read(&file) {
                match known {
                    // changed since it was written: someone's symbol now
                    Some(k) if manifest[k].1 != fnv(&old) => continue,
                    // the same drawing, only the time differs: nothing to do
                    _ if timeless(&old) == timeless(&new) => {
                        if known.is_none() {
                            manifest.push((id, fnv(&old)));
                        }
                        continue;
                    }
                    // written by an older version without a manifest, or unchanged since: replaced below
                    _ => {}
                }
            }
            let tmp = gd.join(format!("{item}.ews.tmp"));
            std::fs::write(&tmp, &new)?;
            std::fs::rename(&tmp, &file)?;
            match known {
                Some(k) => manifest[k].1 = fnv(&new),
                None => manifest.push((id, fnv(&new))),
            }
        }
        // keep symbols someone added to the group (symbol editor)
        let mut items = read_items(&gd);
        for (item, _) in &gr.symbols {
            if !items.contains(item) {
                items.push(item.clone());
            }
        }
        items.sort();
        index(&gd, format!("SYMBOLS {}\n{}", items.len(), items.iter().map(|i| format!("item {i}\n")).collect::<String>()))?;
    }
    index(&sec, format!("GROUPS {}\n{}", all.len(), all.iter().map(|g| format!("name {} {}\n", g.0, g.1)).collect::<String>()))?;
    write_manifest(&root, &manifest)?;
    Ok(root)
}

fn write_symbol(gd: &Path, item: &str, spec: &SymbolSpec) -> std::io::Result<()> {
    let tmp = gd.join(format!("{item}.ews.tmp"));
    std::fs::write(&tmp, symbol_bytes(spec))?;
    std::fs::rename(&tmp, gd.join(format!("{item}.ews")))
}

/// Item numbers listed in a group's `_index.txt`.
pub fn read_items(gd: &Path) -> Vec<String> {
    read_text(&gd.join("_index.txt")).map(|t| t.lines().filter_map(|l| l.trim().strip_prefix("item ").map(|s| s.trim().to_string())).collect()).unwrap_or_default()
}

/// Groups (code, name) of a library's sector.
pub fn read_groups(root: &Path, sector: &str) -> Vec<(String, String)> {
    read_text(&root.join(sector).join("_index.txt"))
        .map(|t| {
            t.lines()
                .filter_map(|l| l.trim().strip_prefix("name "))
                .map(|n| {
                    let mut it = n.splitn(2, ' ');
                    (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").trim().to_string())
                })
                .filter(|(c, _)| !c.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Saves one symbol into a library (the sector folder must exist). `item: None` takes the next free
/// number from 101 on (the built-in symbols use the low numbers); a missing group is created.
/// The symbol id becomes sector + group + item. Returns the id.
pub fn save_symbol(root: &Path, sector: &str, group: (&str, &str), item: Option<&str>, spec: &SymbolSpec) -> std::io::Result<String> {
    let sec = root.join(sector);
    let mut groups = read_groups(root, sector);
    if !groups.iter().any(|g| g.0 == group.0) {
        groups.push((group.0.to_string(), group.1.to_string()));
        let body = format!("GROUPS {}\n{}", groups.len(), groups.iter().map(|g| format!("name {} {}\n", g.0, g.1)).collect::<String>());
        std::fs::write(sec.join("_index.txt"), format!("{body}END\nEOF\n"))?;
    }
    let gd = sec.join(group.0);
    std::fs::create_dir_all(&gd)?;
    let mut items = read_items(&gd);
    let item = match item {
        Some(i) => i.to_string(),
        None => (101..).map(|n| format!("{n:03}")).find(|i| !items.contains(i) && !gd.join(format!("{i}.ews")).exists()).unwrap(),
    };
    let mut spec = spec.clone();
    spec.id = format!("{sector}{}{item}", group.0);
    write_symbol(&gd, &item, &spec)?;
    if !items.contains(&item) {
        items.push(item.clone());
        items.sort();
    }
    std::fs::write(gd.join("_index.txt"), format!("SYMBOLS {}\n{}END\nEOF\n", items.len(), items.iter().map(|i| format!("item {i}\n")).collect::<String>()))?;
    Ok(spec.id)
}

pub(crate) const FIELD_KINDS: &[&str] = &["sKen", "sOrt", "sTyp", "sBez", "sTx1", "sTx2", "sTx3", "sTx4", "sBem", "sLge"];

/// An existing symbol in editable form: fields and connections with their resolved sizes (style
/// values are sticky in the object list), the drawing and any other objects taken over verbatim.
pub fn spec_from_file(sym: &SymbolFile) -> SymbolSpec {
    // drawing: everything after `stream` (the default style lines are written again anyway)
    let mut raw_stream = Vec::new();
    let mut in_stream = false;
    for l in &sym.graphic {
        if in_stream {
            // the origin line is written by `symbol_bytes`
            if raw_stream.is_empty() && l.is("pt 0 0") {
                continue;
            }
            raw_stream.push(l.clone());
        } else if l.is("stream") {
            in_stream = true;
        }
    }
    let mut st = Style::initial();
    let (mut fields, mut pins, mut extra, mut ports) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut typ = String::new();
    for r in &sym.objects {
        let k = r.head_value();
        crate::style::apply(r, &k, &mut st);
        let rect = r.get("rect").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]);
        let text = r.get("text").and_then(|l| l.payload.as_ref()).map(|p| crate::text::payload_to_display(&crate::text::decode(p))).unwrap_or_default();
        let size = st.get(Attr::Tsize).and_then(|v| v.trim().parse().ok()).unwrap_or(12.0);
        let just = st.get(Attr::Tjust).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        match k.as_str() {
            "Symb" => typ = r.get_str("typ").map(|t| t.trim().to_string()).unwrap_or_default(),
            "sPnt" => {
                if let Some(pt) = r.get("pt").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2) {
                    ports.push([pt[0], pt[1]]);
                }
            }
            "sAns" => {
                let pt = r.get("pt").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).unwrap_or([0.0, 0.0]);
                pins.push(PinSpec { name: text, pt, rect: rect.unwrap_or([pt[0] + 2.0, pt[1] - 13.0, 15.0, 12.0]), size, just, style: Some(st.clone()) });
            }
            k if FIELD_KINDS.contains(&k) => fields.push(FieldSpec { kind: k.to_string(), rect: rect.unwrap_or([0.0, 0.0, 60.0, size]), size, just, sample: text, style: Some(st.clone()) }),
            _ => extra.push(r.clone()),
        }
    }
    SymbolSpec { id: sym.id(), name: sym.name(), kind: sym.kind(), frame: sym.frame(), stream: Vec::new(), texts: Vec::new(), typ, fields, pins, raw_stream, shapes: None, extra, ports }
}

impl SymbolSpec {
    /// Connections as (name, point relative to the insertion point), like `SymbolFile::pins`.
    pub fn pins(&self) -> Vec<(String, [f64; 2])> {
        self.pins.iter().map(|p| (p.name.clone(), p.pt)).collect()
    }

    /// Frame around the drawing's frame and the connections.
    pub fn fit_frame(&mut self, drawing: [f64; 4]) {
        let mut bb = [drawing[0], drawing[1], drawing[0] + drawing[2], drawing[1] + drawing[3]];
        for p in self.pins.iter().map(|p| p.pt).chain(self.ports.iter().copied()) {
            bb = [bb[0].min(p[0] - 2.0), bb[1].min(p[1] - 2.0), bb[2].max(p[0] + 2.0), bb[3].max(p[1] + 2.0)];
        }
        self.frame = [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::SymbolFile;

    #[test]
    fn written_symbol_reads_back() {
        let spec = SymbolSpec {
            id: "FHB001".into(),
            name: "Fühler passiv".into(),
            kind: "MGer_B".into(),
            frame: [-12.0, -42.0, 44.0, 44.0],
            stream: vec!["Rect -10-40 40 30".into(), "Line 0 0 0-10".into(), "Line 20 0 20-10".into()],
            texts: vec![DrawText { rect: [0.0, -32.0, 12.0, 12.0], size: 12.0, text: "ϑ".into() }],
            typ: "<B-PASSIV>".into(),
            fields: vec![
                FieldSpec { kind: "sKen".into(), rect: [-120.0, -18.0, 108.0, 18.0], size: 18.0, just: 2, ..Default::default() },
                FieldSpec { kind: "sTx1".into(), rect: [-120.0, -33.0, 108.0, 15.0], size: 15.0, just: 2, ..Default::default() },
                FieldSpec { kind: "sBez".into(), rect: [-120.0, -48.0, 108.0, 15.0], size: 15.0, just: 2, ..Default::default() },
            ],
            pins: vec![
                PinSpec { name: "1".into(), pt: [0.0, 0.0], rect: [3.0, -12.0, 15.0, 12.0], ..Default::default() },
                PinSpec { name: "2".into(), pt: [20.0, 0.0], rect: [23.0, -12.0, 15.0, 12.0], ..Default::default() },
            ],
            ..Default::default()
        };
        let b = symbol_bytes(&spec);
        assert_eq!(&b[4..12], b"xSymv100");
        let s = SymbolFile::parse(&b).unwrap();
        assert_eq!(s.id(), "FHB001");
        assert_eq!(s.name(), "Fühler passiv");
        assert_eq!(s.kind(), "MGer_B");
        assert!(s.is_device());
        assert_eq!(s.frame(), [-12.0, -42.0, 44.0, 44.0]);
        let pins = s.pins();
        assert_eq!(pins, vec![("1".to_string(), [0.0, 0.0]), ("2".to_string(), [20.0, 0.0])]);
        let kinds: Vec<String> = s.objects.iter().map(|r| r.head_value()).collect();
        assert_eq!(kinds, ["Symb", "sKen", "sAns", "sAns", "sTx1", "sBez"]);
        // byte-exact round trip through the raw reader
        assert_eq!(s.raw.to_bytes(), b);
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    use crate::library::{Library, SymbolFile};

    #[test]
    fn ewf_symbol_gets_a_field_and_is_saved_as_company_symbol() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/Elektrotechnik.ewl/ET/B/005.ews");
        if !src.exists() {
            return;
        }
        let orig = SymbolFile::load(&src).unwrap();
        let mut spec = spec_from_file(&orig);
        assert_eq!(spec.kind, "MGer_B");
        assert_eq!(spec.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["1", "2", "4"]);
        assert_eq!(spec.fields.iter().find(|f| f.kind == "sOrt").unwrap().size, 15.0, "sticky size resolved");
        spec.fields.push(FieldSpec { kind: "sBez".into(), rect: [-85.0, -62.0, 50.0, 15.0], size: 15.0, just: 2, ..Default::default() });
        spec.name = "Temperaturschalter mit Bezeichnung".into();
        // a library to save into
        let dir = std::env::temp_dir().join(format!("msformat-symed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = write_library(&dir, "Firma", ("FH", "Firma HLK"), &[GroupSpec { code: "B".into(), name: "Fühler".into(), symbols: vec![] }]).unwrap();
        let id = save_symbol(&root, "FH", ("E", "Eigene Symbole"), None, &spec).unwrap();
        assert_eq!(id, "FHE101");
        let id2 = save_symbol(&root, "FH", ("E", "Eigene Symbole"), None, &spec).unwrap();
        assert_eq!(id2, "FHE102", "next free number");
        let lib = Library::open(&root);
        let s = SymbolFile::load(&lib.find("FHE101").unwrap()).unwrap();
        assert_eq!(s.name(), "Temperaturschalter mit Bezeichnung");
        assert!(s.objects.iter().any(|r| r.head_value() == "sBez"));
        assert_eq!(s.pins(), orig.pins());
        assert_eq!(crate::draw::symbol_prims(&s, [0.0, 0.0]).len(), crate::draw::symbol_prims(&orig, [0.0, 0.0]).len(), "same drawing (empty sBez draws nothing)");
        // the library renewed by the built-in writer keeps the group and symbols saved here
        write_library(&dir, "Firma", ("FH", "Firma HLK"), &[GroupSpec { code: "B".into(), name: "Fühler".into(), symbols: vec![] }]).unwrap();
        assert!(Library::open(&root).find("FHE102").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn built_in(name: &str) -> Vec<GroupSpec> {
        let spec = SymbolSpec { id: "FHB001".into(), name: name.into(), kind: "MGer_B".into(), frame: [-12.0, -12.0, 24.0, 24.0], stream: vec!["Line 0 0 0-10".into()], ..Default::default() };
        vec![GroupSpec { code: "B".into(), name: "Fühler".into(), symbols: vec![("001".into(), spec)] }]
    }

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("msformat-symlib-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// B2: der Programmstart schreibt die mitgelieferten Symbole neu, aber nie eines, das jemand geändert hat.
    #[test]
    fn built_in_symbols_are_renewed_but_edited_ones_stay() {
        let dir = temp("renew");
        let root = write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("Fühler")).unwrap();
        let file = root.join("FH/B/001.ews");
        let first = std::fs::read(&file).unwrap();
        // gleiche Fassung: die Datei bleibt Byte für Byte, wie sie ist (kein neuer Zeitstempel)
        write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("Fühler")).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), first);
        // neue Fassung im Programm, Datei unverändert: wird ersetzt
        write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("Fühler neu")).unwrap();
        assert_eq!(SymbolFile::load(&file).unwrap().name(), "Fühler neu");
        // im Symbol-Editor geändert: bleibt bei jeder weiteren Fassung
        let mut mine = spec_from_file(&SymbolFile::load(&file).unwrap());
        mine.name = "Fühler der Firma".into();
        save_symbol(&root, "FH", ("B", "Fühler"), Some("001"), &mine).unwrap();
        write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("Fühler noch neuer")).unwrap();
        assert_eq!(SymbolFile::load(&file).unwrap().name(), "Fühler der Firma");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Eine Bibliothek einer älteren Fassung (ohne Liste der geschriebenen Symbole) wird wie bisher erneuert.
    #[test]
    fn library_without_manifest_is_renewed() {
        let dir = temp("old");
        let root = write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("alt")).unwrap();
        std::fs::remove_file(root.join(MANIFEST)).unwrap();
        write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("neu")).unwrap();
        assert_eq!(SymbolFile::load(&root.join("FH/B/001.ews")).unwrap().name(), "neu");
        assert!(read_manifest(&root).iter().any(|(id, _)| id == "FHB001"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// B15: ein zweiter Sektor der Bibliothek bleibt; B14: Indexdateien in MacRoman lesen sich.
    #[test]
    fn other_sectors_and_macroman_indexes_stay() {
        let dir = temp("sectors");
        let root = write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("Fühler")).unwrap();
        std::fs::write(root.join("_index.txt"), "SECTORS 2\nname FH Firma HLK\nname XY Eigenes\nEND\nEOF\n").unwrap();
        std::fs::create_dir_all(root.join("XY")).unwrap();
        // „Fühler“ in MacRoman (ü = 0x9F)
        std::fs::write(root.join("FH/_index.txt"), b"GROUPS 2\nname B F\x9fhler\nname Q Schalter\nEND\nEOF\n").unwrap();
        write_library(&dir, "Firma", ("FH", "Firma HLK"), &built_in("Fühler")).unwrap();
        let sectors = std::fs::read_to_string(root.join("_index.txt")).unwrap();
        assert!(sectors.starts_with("SECTORS 2\n") && sectors.contains("name XY Eigenes"), "{sectors}");
        assert_eq!(read_groups(&root, "FH"), vec![("B".to_string(), "Fühler".to_string()), ("Q".to_string(), "Schalter".to_string())]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    use crate::draw::symbol_prims;
    use crate::symdraw::{parse_shapes, Pen, Shape, ShapeKind};

    fn all_symbols() -> Vec<std::path::PathBuf> {
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            if let Ok(rd) = std::fs::read_dir(d) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(&p, out);
                    } else if p.extension().map(|x| x == "ews").unwrap_or(false) {
                        out.push(p);
                    }
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Symbols.ewl");
        let mut v = Vec::new();
        walk(&root, &mut v);
        v.sort();
        v
    }

    /// Numbers rounded to 2 decimals (the format has 4 at most, the library has a few with 5).
    fn norm(s: &str) -> String {
        let mut out = String::new();
        let b: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < b.len() {
            if b[i].is_ascii_digit() {
                let st = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                    i += 1;
                }
                let t: String = b[st..i].iter().collect();
                match t.parse::<f64>() {
                    Ok(v) if t.contains('.') => out.push_str(&format!("{:.2}", (v * 100.0).round() / 100.0)),
                    _ => out.push_str(&t),
                }
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        out
    }

    /// Every symbol of EWF's library: parse the drawing into shapes and write it again; the
    /// picture must be the same (primitives compared one by one).
    #[test]
    fn shapes_round_trip_keeps_the_picture_for_the_whole_library() {
        let files = all_symbols();
        if files.is_empty() {
            return;
        }
        let mut n = 0;
        for f in &files {
            let orig = SymbolFile::load(f).unwrap();
            let mut spec = spec_from_file(&orig);
            let shapes = parse_shapes(&spec.raw_stream);
            spec.shapes = Some(shapes);
            let back = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
            assert_eq!(spec_from_file(&back).ports, spec.ports, "ports of {}", f.display());
            assert_eq!(spec_from_file(&back).kind, orig.kind(), "kind of {}", f.display());
            let (a, b) = (symbol_prims(&orig, [0.0, 0.0]), symbol_prims(&back, [0.0, 0.0]));
            let first = a.iter().zip(b.iter()).position(|(x, y)| norm(&format!("{x:?}")) != norm(&format!("{y:?}")));
            if a.len() != b.len() || first.is_some() {
                let short = |v: Option<&crate::draw::Prim>| v.map(|p| format!("{p:?}").chars().take(260).collect::<String>()).unwrap_or_default();
                let i = first.unwrap_or(a.len().min(b.len()));
                panic!(
                    "{}: {} vs {} prims, first difference at {i}:
  orig {}
  new  {}",
                    f.display(),
                    a.len(),
                    b.len(),
                    short(a.get(i)),
                    short(b.get(i))
                );
            }
            // and without editing the drawing is written as it was
            spec.shapes = None;
            let back = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
            assert_eq!(norm(&format!("{:?}", symbol_prims(&orig, [0.0, 0.0]))), norm(&format!("{:?}", symbol_prims(&back, [0.0, 0.0]))), "unedited {}", f.display());
            n += 1;
        }
        assert!(n > 1000, "{n}");
    }

    #[test]
    fn deleting_a_shape_does_not_change_the_look_of_the_next_ones() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/Elektrotechnik.ewl/ET/B/005.ews");
        if !p.exists() {
            return;
        }
        let orig = SymbolFile::load(&p).unwrap();
        let mut spec = spec_from_file(&orig);
        let mut shapes = parse_shapes(&spec.raw_stream);
        // the dashed line (`lkind 5_3`) comes after solid ones; remove the first shape and the dash must stay
        let dashed_before = shapes.iter().position(|s| s.pen().dashed).expect("a dashed shape");
        shapes.remove(0);
        spec.shapes = Some(shapes);
        let back = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
        let again = parse_shapes(&spec_from_file(&back).raw_stream);
        assert!(again[dashed_before - 1].pen().dashed, "dash kept");
        assert!(again.iter().filter(|s| s.kind == ShapeKind::Line && s.pen().dashed).count() == 1, "only the dashed line is dashed");
    }

    #[test]
    fn new_shapes_are_written_and_read_back() {
        let mut spec = SymbolSpec { id: "FHE101".into(), name: "Test".into(), kind: "MGer_B".into(), frame: [-10.0, -40.0, 40.0, 40.0], typ: String::new(), ..Default::default() };
        let pen = Pen { width: 2.0, dashed: false, filled: false };
        spec.shapes = Some(vec![
            Shape::rect([-10.0, -40.0], [10.0, -10.0], Pen::default()),
            Shape::line([0.0, 0.0], [0.0, -10.0], pen),
            Shape::oval([-2.5, -2.5], [2.5, 2.5], Pen { filled: true, ..Pen::default() }),
            Shape::line([10.0, -25.0], [20.0, -25.0], Pen { dashed: true, ..Pen::default() }),
            Shape::text([-8.0, -30.0], "ϑ", 12.0),
        ]);
        let bytes = symbol_bytes(&spec);
        let f = SymbolFile::parse(&bytes).unwrap();
        let shapes = parse_shapes(&spec_from_file(&f).raw_stream);
        assert_eq!(shapes.len(), 5);
        assert_eq!(shapes.iter().map(|s| s.kind.clone()).collect::<Vec<_>>(), [ShapeKind::Rect, ShapeKind::Line, ShapeKind::Oval, ShapeKind::Line, ShapeKind::Text]);
        assert_eq!(shapes[1].pen().width, 2.0);
        assert!(shapes[2].is_filled() && !shapes[0].is_filled());
        assert!(shapes[3].pen().dashed && !shapes[1].pen().dashed);
        assert_eq!(shapes[1].nums(), vec![0.0, 0.0, 0.0, -10.0]);
        assert_eq!(shapes[4].describe(), "Text „ϑ“");
        // the picture has all five primitives
        assert_eq!(symbol_prims(&f, [0.0, 0.0]).len(), 5);
        // moving and hit test
        let mut l = shapes[1].clone();
        assert!(l.hit([0.0, -5.0], 1.0) && !l.hit([5.0, -5.0], 1.0));
        l.translate(5.0, 0.0);
        assert_eq!(l.nums(), vec![5.0, 0.0, 5.0, -10.0]);
        assert!(shapes[0].hit([-10.0, -25.0], 1.0), "edge of the rectangle");
        assert!(!shapes[0].hit([0.0, -25.0], 1.0), "inside an unfilled rectangle is not a hit");
        assert!(shapes[2].hit([0.0, 0.0], 1.0), "inside a filled oval");
    }
}
