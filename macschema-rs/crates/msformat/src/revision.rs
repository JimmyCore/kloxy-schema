//! Revisions of a schema: index scheme, frozen snapshots, change detection
//! against a snapshot, and the generated change sheet.
//!
//! Nothing here changes what EWF stores except through functions the
//! caller invokes explicitly (page index via `set_page_settings`, the
//! change sheet is an ordinary page of text objects).

use crate::doc::Doc;
use crate::draw::{doc_items_with, text_width, Prim};
use crate::project::Project;
use crate::raw::Record;
use crate::session::nav::role_of;
use crate::session::Session;
use crate::style::Attr;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ index

/// How revision indexes are counted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexScheme {
    /// A, B … Z, AA …
    Letters,
    /// 01, 02 … (width digits)
    Numbers(usize),
    /// freely defined sequence, e.g. "A", "B", "C1"
    List(Vec<String>),
}

impl IndexScheme {
    /// The index after `current` ("-", "", or "0" = nothing released yet).
    pub fn next(&self, current: &str) -> String {
        let cur = current.trim();
        let none = cur.is_empty() || cur == "-" || cur == "0" || cur == "00";
        match self {
            IndexScheme::Letters => {
                if none {
                    return "A".into();
                }
                let mut v: Vec<u8> = cur.to_ascii_uppercase().bytes().collect();
                let mut i = v.len();
                loop {
                    if i == 0 {
                        v.insert(0, b'A');
                        break;
                    }
                    i -= 1;
                    if v[i] == b'Z' {
                        v[i] = b'A';
                    } else {
                        v[i] += 1;
                        break;
                    }
                }
                String::from_utf8(v).unwrap_or_default()
            }
            IndexScheme::Numbers(w) => {
                let n: u64 = if none { 0 } else { cur.parse().unwrap_or(0) };
                format!("{:0w$}", n + 1, w = *w)
            }
            IndexScheme::List(list) => {
                if none {
                    return list.first().cloned().unwrap_or_else(|| "A".into());
                }
                match list.iter().position(|x| x == cur) {
                    Some(i) => list.get(i + 1).cloned().unwrap_or_else(|| format!("{cur}+")),
                    None => list.first().cloned().unwrap_or_else(|| "A".into()),
                }
            }
        }
    }

    pub fn describe(&self) -> String {
        match self {
            IndexScheme::Letters => "A, B, C …".into(),
            IndexScheme::Numbers(w) => format!("{:0w$}, {:0w$} …", 1, 2, w = *w),
            IndexScheme::List(l) => l.join(", "),
        }
    }
}

// ------------------------------------------------------------------ snapshots

/// Files that make up a schema (pages and main.ewm), by name.
fn schema_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if p.is_file() && (name == "main.ewm" || name.ends_with(".ewd")) {
            v.push(p);
        }
    }
    v.sort();
    Ok(v)
}

/// Writes a compressed copy of the schema files into `dest` (a folder).
/// Every file is written to a temporary name, then renamed.
pub fn write_snapshot(project_dir: &Path, dest: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(dest)?;
    let mut n = 0;
    for f in schema_files(project_dir)? {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(&f)?;
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
        let tmp = dest.join(format!("{name}.z.tmp~"));
        std::fs::write(&tmp, z)?;
        std::fs::rename(&tmp, dest.join(format!("{name}.z")))?;
        n += 1;
    }
    Ok(n)
}

/// Unpacks a snapshot folder into `out` (created). The compressed data
/// carries a checksum, damaged files are reported.
pub fn extract_snapshot(snapshot: &Path, out: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(out)?;
    let mut n = 0;
    for e in std::fs::read_dir(snapshot)? {
        let p = e?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if let Some(orig) = name.strip_suffix(".z") {
            let z = std::fs::read(&p)?;
            let data = miniz_oxide::inflate::decompress_to_vec_zlib(&z).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{name}: beschädigt ({e:?})")))?;
            std::fs::write(out.join(orig), data)?;
            n += 1;
        }
    }
    if n == 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Stand enthält keine Dateien"));
    }
    Ok(n)
}

/// Puts the schema files of a snapshot back into `project_dir`: files of the
/// snapshot are replaced, schema files that are not in it (pages added later)
/// are removed. Everything is unpacked and checked first, so a damaged
/// snapshot changes nothing. Returns the number of files written.
pub fn restore_snapshot(snapshot: &Path, project_dir: &Path) -> std::io::Result<usize> {
    let stage = project_dir.join(".restore~");
    let _ = std::fs::remove_dir_all(&stage);
    let res = (|| {
        let n = extract_snapshot(snapshot, &stage)?;
        let mut keep: Vec<String> = Vec::new();
        for e in std::fs::read_dir(&stage)? {
            let p = e?.path();
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let tmp = project_dir.join(format!("{name}.restore.tmp~"));
            std::fs::copy(&p, &tmp)?;
            std::fs::rename(&tmp, project_dir.join(&name))?;
            keep.push(name);
        }
        for f in schema_files(project_dir)? {
            let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !keep.contains(&name) {
                std::fs::remove_file(&f)?;
            }
        }
        Ok(n)
    })();
    let _ = std::fs::remove_dir_all(&stage);
    res
}

// ------------------------------------------------------------------ changes

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChangeKind {
    New,
    Changed,
    Moved,
    Removed,
    PageNew,
    PageRemoved,
}

impl ChangeKind {
    pub fn label(self) -> &'static str {
        match self {
            ChangeKind::New => "neu",
            ChangeKind::Changed => "geändert",
            ChangeKind::Moved => "verschoben",
            ChangeKind::Removed => "entfallen",
            ChangeKind::PageNew => "Blatt neu",
            ChangeKind::PageRemoved => "Blatt entfallen",
        }
    }
}

/// One detected difference.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub page: i64,
    pub kind: ChangeKind,
    pub what: String,
    /// stable id for overrides (page, kind, device or place)
    pub key: String,
    /// area in the new state / in the old state (x0, y0, x1, y1)
    pub new_box: Option<[f64; 4]>,
    pub old_box: Option<[f64; 4]>,
    /// objects (ids in the new / old page) that make up the change,
    /// for colouring the real lines and symbols
    pub new_objs: Vec<kxmodel::ElementId>,
    pub old_objs: Vec<kxmodel::ElementId>,
}

fn prim_bbox(p: &Prim) -> Option<[f64; 4]> {
    let b = match p {
        Prim::Path { pts, .. } => {
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for q in pts {
                b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
            }
            b
        }
        Prim::Text { origin, w, h, rotate, .. } => {
            let (s, c) = rotate.to_radians().sin_cos();
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for q in [[0.0, 0.0], [w.abs(), 0.0], [w.abs(), *h], [0.0, *h]] {
                let x = origin[0] + q[0] * c - q[1] * s;
                let y = origin[1] + q[0] * s + q[1] * c;
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
            b
        }
        Prim::Placeholder { rect, .. } | Prim::Image { rect, .. } => [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]],
    };
    (b[0].is_finite() && b[2].is_finite() && b[0] <= b[2]).then_some(b)
}

fn union(a: Option<[f64; 4]>, b: [f64; 4]) -> [f64; 4] {
    match a {
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
        None => b,
    }
}

fn boxes_of(doc: &Doc, logos: &[Record]) -> HashMap<usize, [f64; 4]> {
    let mut m: HashMap<usize, [f64; 4]> = HashMap::new();
    let slots: HashMap<u32, usize> = doc.ids().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
    for it in doc_items_with(doc, &logos.to_vec(), &()) {
        if let (Some(&o), Some(b)) = (it.obj.and_then(|id| slots.get(&id.as_u32())), prim_bbox(&it.prim)) {
            let e = m.get(&o).copied();
            m.insert(o, union(e, b));
        }
    }
    m
}

/// Objects that change on their own (fields, lists, references) and are
/// not changes made by the user.
/// Revision clouds drawn by kloxy.ai are no changes of the schema.
fn is_cloud(o: &crate::doc::Obj) -> bool {
    o.raw_kind() == "Poly" && o.style.get(crate::style::Attr::Lcolor).map(|c| c.eq_ignore_ascii_case(crate::cloud::CLOUD_COLOR)).unwrap_or(false)
}

fn ignored(kind: &str) -> bool {
    kind.starts_with("Feld")
        || kind.starts_with("List")
        || kind.starts_with("Logo")
        || kind.starts_with("Pict") && kind.ends_with("_lck")
        || matches!(kind, "sLge" | "sQue" | "qPin" | "SBeg" | "SEnd" | "Ext")
}

/// Fingerprint of an object that ignores what EWF renumbers or
/// rewrites on saving: references to symbols/extensions/tags (`sym`, `ext`,
/// `ken`, `ref`, `que`), sticky style lines (compared by effective value,
/// only the attributes the kind uses).
fn fp(o: &crate::doc::Obj) -> String {
    let kind = o.raw_kind();
    let mut s = kind.clone();
    for l in &o.rec.lines {
        let k = l.key();
        if crate::style::Attr::from_key(k).is_some() || matches!(k, b"ext" | b"sym" | b"ken" | b"ref" | b"que" | b"lage" | b"pge" | b"unit" | b"scale") {
            continue;
        }
        s.push('|');
        s.push_str(&String::from_utf8_lossy(&l.text));
        if let Some(p) = &l.payload {
            s.push('#');
            s.push_str(&String::from_utf8_lossy(p));
        }
    }
    for a in crate::style::relevant(&kind) {
        if let Some(v) = o.style.get(*a) {
            s.push_str(&format!("|{}={}", a.key(), v));
        }
    }
    s
}

/// Texts of a device group by kind: ("sKen" → "-K11", "sAns" → "A1,A2" …).
fn group_texts(doc: &Doc, s: usize, e: usize) -> BTreeMap<String, String> {
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for o in &doc.objects[s..=e] {
        let k = o.raw_kind();
        if k.starts_with('s') && k != "sLge" && k != "sQue" {
            if let Some(t) = o.text() {
                m.entry(k).or_default().push(t.replace('\n', " ").trim().to_string());
            }
        }
    }
    m.into_iter().map(|(k, v)| (k, v.join(","))).collect()
}

fn symb(doc: &Doc, s: usize, e: usize) -> Option<&crate::doc::Obj> {
    doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb")
}

fn tag_of(texts: &BTreeMap<String, String>) -> String {
    texts.get("sKen").cloned().unwrap_or_default()
}

fn device_label(kind: &str, texts: &BTreeMap<String, String>, typ: &str) -> String {
    let mut s = role_of(kind).to_string();
    let t = tag_of(texts);
    if !t.is_empty() {
        s.push(' ');
        s.push_str(&t.replace(' ', ""));
    }
    if !typ.trim().is_empty() {
        s.push_str(&format!(" ({})", typ.trim()));
    }
    s
}

const TEXT_LABELS: &[(&str, &str)] =
    &[("sKen", "Kennzeichen"), ("sBez", "Bezeichnung"), ("sTyp", "Artikeltyp"), ("sAns", "Anschluss"), ("sTx1", "Text"), ("sTx2", "Text"), ("sTx3", "Text"), ("sTx4", "Text"), ("sOrt", "Ort")];

/// Clusters boxes closer than `gap`.
type BoxItem = (usize, [f64; 4]);

fn cluster(items: Vec<BoxItem>, gap: f64) -> Vec<Vec<BoxItem>> {
    let mut groups: Vec<(Vec<BoxItem>, [f64; 4])> = Vec::new();
    for it in items {
        let b = it.1;
        let mut hit: Option<usize> = None;
        let mut i = 0;
        while i < groups.len() {
            let g = groups[i].1;
            let near = b[0] <= g[2] + gap && b[2] >= g[0] - gap && b[1] <= g[3] + gap && b[3] >= g[1] - gap;
            if near {
                match hit {
                    None => {
                        groups[i].0.push(it);
                        groups[i].1 = union(Some(g), b);
                        hit = Some(i);
                    }
                    Some(h) => {
                        // the new box bridges two clusters: merge
                        let (v, gb) = groups.remove(i);
                        let h = if h > i { h - 1 } else { h };
                        groups[h].0.extend(v);
                        groups[h].1 = union(Some(groups[h].1), gb);
                        continue;
                    }
                }
            }
            i += 1;
        }
        if hit.is_none() {
            groups.push((vec![it], b));
        }
    }
    groups.into_iter().map(|g| g.0).collect()
}

fn box_of(v: &[(usize, [f64; 4])]) -> [f64; 4] {
    v.iter().fold(None, |a, x| Some(union(a, x.1))).unwrap_or([0.0; 4])
}

fn cluster_label(doc: &Doc, v: &[(usize, [f64; 4])], kind: ChangeKind) -> String {
    let (mut wires, mut texts, mut shapes) = (0, 0, 0);
    let mut sample = String::new();
    for (i, _) in v {
        match doc.objects[*i].raw_kind().as_str() {
            "Line" | "Point" | "Line_arr" => wires += 1,
            "Text" => {
                texts += 1;
                if sample.is_empty() {
                    sample = doc.objects[*i].text().unwrap_or_default().replace('\n', " ");
                }
            }
            _ => shapes += 1,
        }
    }
    let mut parts = Vec::new();
    if wires > 0 {
        parts.push(format!("{wires} Leitung{}", if wires == 1 { "" } else { "en" }));
    }
    if texts == 1 && wires == 0 && shapes == 0 {
        return format!("Text „{}“ {}", sample.trim(), kind.label());
    }
    if texts > 0 {
        parts.push(format!("{texts} Text{}", if texts == 1 { "" } else { "e" }));
    }
    if shapes > 0 {
        parts.push(format!("{shapes} Grafik{}", if shapes == 1 { "" } else { "en" }));
    }
    format!("{} {}", parts.join(", "), kind.label())
}

struct Dev {
    g: (usize, usize),
    kind: String,
    sig: String,
    pt: [f64; 2],
}

/// Registered devices (Sym > 0) of a page. The signature is what the user
/// sees (kind, tag, connection texts) – not the Sym number, which EWF
/// renumbers when devices are deleted.
fn devices(doc: &Doc) -> Vec<Dev> {
    let mut v = Vec::new();
    for g in doc.groups() {
        let Some(sy) = symb(doc, g.0, g.1) else { continue };
        if sy.raw_int("sym").unwrap_or(0) <= 0 {
            continue;
        }
        let t = group_texts(doc, g.0, g.1);
        let pt = sy.raw_nums("pt").filter(|p| p.len() >= 2).map(|p| [p[0], p[1]]).unwrap_or([0.0, 0.0]);
        let kind = sy.raw_get("kind").unwrap_or_default();
        let sig = format!("{}|{}|{}", kind.trim(), t.get("sKen").cloned().unwrap_or_default().replace(' ', ""), t.get("sAns").cloned().unwrap_or_default());
        v.push(Dev { g, kind, sig, pt });
    }
    v
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Pairs old and new devices: same signature (nearest first), then same
/// kind at the same place (tag changed), then same kind with the same Sym.
fn match_devices(old: &[Dev], new: &[Dev], old_doc: &Doc, new_doc: &Doc) -> Vec<(usize, usize)> {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut used_o = vec![false; old.len()];
    let mut used_n = vec![false; new.len()];
    // 1. signature
    let mut cands: Vec<(f64, usize, usize)> = Vec::new();
    for (ni, n) in new.iter().enumerate() {
        for (oi, o) in old.iter().enumerate() {
            if o.sig == n.sig {
                cands.push((dist(o.pt, n.pt), oi, ni));
            }
        }
    }
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, oi, ni) in cands {
        if !used_o[oi] && !used_n[ni] {
            used_o[oi] = true;
            used_n[ni] = true;
            pairs.push((oi, ni));
        }
    }
    // 2. same kind, same place
    for ni in 0..new.len() {
        if used_n[ni] {
            continue;
        }
        if let Some(oi) = (0..old.len()).find(|&oi| !used_o[oi] && old[oi].kind == new[ni].kind && dist(old[oi].pt, new[ni].pt) < 0.05) {
            used_o[oi] = true;
            used_n[ni] = true;
            pairs.push((oi, ni));
        }
    }
    // 3. same kind and same Sym (tag and place both changed)
    let sym = |d: &Doc, g: (usize, usize)| symb(d, g.0, g.1).and_then(|o| o.raw_int("sym")).unwrap_or(-1);
    for ni in 0..new.len() {
        if used_n[ni] {
            continue;
        }
        let sn = sym(new_doc, new[ni].g);
        if let Some(oi) = (0..old.len()).find(|&oi| !used_o[oi] && old[oi].kind == new[ni].kind && sym(old_doc, old[oi].g) == sn) {
            used_o[oi] = true;
            used_n[ni] = true;
            pairs.push((oi, ni));
        }
    }
    pairs
}

/// Differences of one page.
pub fn diff_docs(old: &Doc, old_logos: &[Record], new: &Doc, new_logos: &[Record], page: i64) -> Vec<Change> {
    // die Objekte einer Änderung als Kennungen im neuen und im alten Blatt
    let nid = |v: Vec<usize>| new.ids_at(&v);
    let oid = |v: Vec<usize>| old.ids_at(&v);
    // quick exit: same objects (by what the user sees) = no change, no drawing needed
    let all_fp = |d: &Doc| {
        let mut v: Vec<String> = d.objects.iter().filter(|o| !o.is_locked() && !ignored(&o.raw_kind()) && !is_cloud(o)).map(fp).collect();
        v.sort();
        v
    };
    let (ofp, nfp) = (all_fp(old), all_fp(new));
    if ofp == nfp {
        // devices could still have moved: compare positions
        let (od, nd) = (devices(old), devices(new));
        let same_places = od.len() == nd.len() && {
            let mut a: Vec<(String, i64, i64)> = od.iter().map(|d| (d.sig.clone(), (d.pt[0] * 10.0) as i64, (d.pt[1] * 10.0) as i64)).collect();
            let mut b: Vec<(String, i64, i64)> = nd.iter().map(|d| (d.sig.clone(), (d.pt[0] * 10.0) as i64, (d.pt[1] * 10.0) as i64)).collect();
            a.sort();
            b.sort();
            a == b
        };
        if same_places {
            return Vec::new();
        }
    }
    let (ob, nb) = (boxes_of(old, old_logos), boxes_of(new, new_logos));
    let mut out: Vec<Change> = Vec::new();
    let gbox = |boxes: &HashMap<usize, [f64; 4]>, g: (usize, usize)| -> Option<[f64; 4]> { (g.0..=g.1).filter_map(|i| boxes.get(&i).copied()).fold(None, |a, b| Some(union(a, b))) };
    let (od, nd) = (devices(old), devices(new));
    let pairs = match_devices(&od, &nd, old, new);
    let mut in_group_old: Vec<(usize, usize)> = od.iter().map(|d| d.g).collect();
    let mut in_group_new: Vec<(usize, usize)> = nd.iter().map(|d| d.g).collect();
    in_group_old.sort();
    in_group_new.sort();
    let mut seen_o = vec![false; od.len()];
    for (oi, ni) in &pairs {
        seen_o[*oi] = true;
        let (o, n) = (&od[*oi], &nd[*ni]);
        let (so, sn) = (symb(old, o.g.0, o.g.1), symb(new, n.g.0, n.g.1));
        let (to, tn) = (group_texts(old, o.g.0, o.g.1), group_texts(new, n.g.0, n.g.1));
        let (typ_o, typ_n) = (so.and_then(|x| x.raw_get("typ")).unwrap_or_default(), sn.and_then(|x| x.raw_get("typ")).unwrap_or_default());
        let mut diffs: Vec<String> = Vec::new();
        for (tk, label) in TEXT_LABELS {
            let (a, b) = (to.get(*tk).cloned().unwrap_or_default(), tn.get(*tk).cloned().unwrap_or_default());
            if a != b && !diffs.iter().any(|d| d.starts_with(label)) {
                diffs.push(format!("{label} {} → {}", if a.is_empty() { "–" } else { &a }, if b.is_empty() { "–" } else { &b }));
            }
        }
        if typ_o.trim() != typ_n.trim() && !diffs.iter().any(|d| d.starts_with("Artikeltyp")) {
            diffs.push(format!("Artikel {} → {}", if typ_o.trim().is_empty() { "–" } else { typ_o.trim() }, if typ_n.trim().is_empty() { "–" } else { typ_n.trim() }));
        }
        let moved = dist(o.pt, n.pt) > 0.05;
        let label = device_label(&n.kind, &tn, &typ_n);
        let (new_box, old_box) = (gbox(&nb, n.g), gbox(&ob, o.g));
        let (new_objs, old_objs) = (nid((n.g.0..=n.g.1).collect()), oid((o.g.0..=o.g.1).collect()));
        let key = format!("{page}|dev|{}|{}", n.sig, o.sig);
        if !diffs.is_empty() {
            let mv = if moved { ", verschoben" } else { "" };
            out.push(Change { page, kind: ChangeKind::Changed, what: format!("{label}: {}{mv}", diffs.join("; ")), key: format!("{key}|chg"), new_box, old_box, new_objs, old_objs });
        } else if moved {
            out.push(Change { page, kind: ChangeKind::Moved, what: format!("{label} verschoben"), key: format!("{key}|mov"), new_box, old_box, new_objs, old_objs });
        }
    }
    for (ni, n) in nd.iter().enumerate() {
        if pairs.iter().any(|p| p.1 == ni) {
            continue;
        }
        let sn = symb(new, n.g.0, n.g.1);
        let tn = group_texts(new, n.g.0, n.g.1);
        out.push(Change {
            page,
            kind: ChangeKind::New,
            what: format!("{} neu", device_label(&n.kind, &tn, &sn.and_then(|x| x.raw_get("typ")).unwrap_or_default())),
            key: format!("{page}|dev|{}|new", n.sig),
            new_box: gbox(&nb, n.g),
            old_box: None,
            new_objs: nid((n.g.0..=n.g.1).collect()),
            old_objs: vec![],
        });
    }
    for (oi, o) in od.iter().enumerate() {
        if seen_o[oi] {
            continue;
        }
        let so = symb(old, o.g.0, o.g.1);
        let to = group_texts(old, o.g.0, o.g.1);
        out.push(Change {
            page,
            kind: ChangeKind::Removed,
            what: format!("{} entfallen", device_label(&o.kind, &to, &so.and_then(|x| x.raw_get("typ")).unwrap_or_default())),
            key: format!("{page}|dev|{}|del", o.sig),
            new_box: None,
            old_box: gbox(&ob, o.g),
            new_objs: vec![],
            old_objs: oid((o.g.0..=o.g.1).collect()),
        });
    }

    // loose objects (and small symbols without Sym): multiset of fingerprints
    let loose = |d: &Doc, groups: &[(usize, usize)]| -> Vec<usize> {
        d.objects.iter().enumerate().filter(|(i, o)| !groups.iter().any(|(s, e)| s <= i && i <= e) && !ignored(&o.raw_kind()) && !is_cloud(o) && !o.is_locked()).map(|(i, _)| i).collect()
    };
    let (lo, ln) = (loose(old, &in_group_old), loose(new, &in_group_new));
    let mut pool: HashMap<String, Vec<usize>> = HashMap::new();
    for &i in &lo {
        pool.entry(fp(&old.objects[i])).or_default().push(i);
    }
    let mut added: Vec<usize> = Vec::new();
    for &i in &ln {
        match pool.get_mut(&fp(&new.objects[i])).and_then(|v| v.pop()) {
            Some(_) => {}
            None => added.push(i),
        }
    }
    let mut removed: Vec<usize> = pool.into_values().flatten().collect();
    removed.sort();
    // a removed and an added text at the same place = changed text
    let mut changed_text: Vec<(usize, usize)> = Vec::new();
    for &r in &removed {
        if old.objects[r].raw_kind() != "Text" {
            continue;
        }
        let rb = old.objects[r].raw_nums("rect").unwrap_or_default();
        if let Some(&a) = added.iter().find(|&&a| {
            new.objects[a].raw_kind() == "Text"
                && !changed_text.iter().any(|c| c.1 == a)
                && new.objects[a].raw_nums("rect").map(|nb| rb.len() >= 2 && nb.len() >= 2 && (nb[0] - rb[0]).abs() < 30.0 && (nb[1] - rb[1]).abs() < 12.0).unwrap_or(false)
        }) {
            changed_text.push((r, a));
        }
    }
    for (r, a) in &changed_text {
        let (t0, t1) = (old.objects[*r].text().unwrap_or_default().replace('\n', " "), new.objects[*a].text().unwrap_or_default().replace('\n', " "));
        if t0.trim() == t1.trim() {
            continue; // same words, only layout (size, alignment) – not worth an entry
        }
        out.push(Change {
            page,
            kind: ChangeKind::Changed,
            what: format!("Text „{}“ → „{}“", t0.trim(), t1.trim()),
            key: format!("{page}|txt|{}", new.objects[*a].raw_nums("rect").map(|v| format!("{:.0},{:.0}", v[0], v[1])).unwrap_or_default()),
            new_box: nb.get(a).copied(),
            old_box: ob.get(r).copied(),
            new_objs: nid(vec![*a]),
            old_objs: oid(vec![*r]),
        });
    }
    added.retain(|a| !changed_text.iter().any(|c| c.1 == *a));
    removed.retain(|r| !changed_text.iter().any(|c| c.0 == *r));
    for (idxs, doc, boxes, kind) in [(&added, new, &nb, ChangeKind::New), (&removed, old, &ob, ChangeKind::Removed)] {
        let items: Vec<(usize, [f64; 4])> = idxs.iter().filter_map(|i| boxes.get(i).map(|b| (*i, *b))).collect();
        for c in cluster(items, 14.0) {
            let b = box_of(&c);
            let objs: Vec<usize> = c.iter().map(|x| x.0).collect();
            let (new_box, old_box, new_objs, old_objs) = if kind == ChangeKind::New { (Some(b), None, nid(objs), vec![]) } else { (None, Some(b), vec![], oid(objs)) };
            out.push(Change { page, kind, what: cluster_label(doc, &c, kind), key: format!("{page}|obj|{:?}|{:.0},{:.0}", kind, b[0], b[1]), new_box, old_box, new_objs, old_objs });
        }
    }
    // wires that only follow a device (moved, changed, new, removed: joined or
    // pulled along) are part of that device's change
    type Anchor = (usize, ChangeKind, Option<[f64; 4]>, Option<[f64; 4]>);
    let anchors: Vec<Anchor> = out.iter().enumerate().filter(|(_, c)| c.key.contains("|dev|")).map(|(i, c)| (i, c.kind, c.new_box, c.old_box)).collect();
    if !anchors.is_empty() {
        let near = |b: [f64; 4], a: [f64; 4]| b[0] <= a[2] + 14.0 && b[2] >= a[0] - 14.0 && b[1] <= a[3] + 14.0 && b[3] >= a[1] - 14.0;
        let mut folded: Vec<usize> = Vec::new();
        let mut hits: Vec<(usize, usize)> = Vec::new();
        for (i, c) in out.iter().enumerate() {
            let wire_only = c.what.contains("Leitung") && !c.what.contains("Text") && !c.what.contains("Grafik");
            if !wire_only || !matches!(c.kind, ChangeKind::New | ChangeKind::Removed) {
                continue;
            }
            for (ai, ak, anb, aob) in &anchors {
                let hit = match c.kind {
                    ChangeKind::New => c.new_box.map(|b| anb.map(|a| near(b, a)).unwrap_or(false) || (*ak == ChangeKind::Removed && aob.map(|a| near(b, a)).unwrap_or(false))).unwrap_or(false),
                    _ => c.old_box.map(|b| aob.map(|a| near(b, a)).unwrap_or(false) || (*ak == ChangeKind::New && anb.map(|a| near(b, a)).unwrap_or(false))).unwrap_or(false),
                };
                if hit {
                    folded.push(i);
                    hits.push((*ai, i));
                    break;
                }
            }
        }
        for (ai, ci) in &hits {
            let (no, oo) = (out[*ci].new_objs.clone(), out[*ci].old_objs.clone());
            out[*ai].new_objs.extend(no);
            out[*ai].old_objs.extend(oo);
        }
        let mut hs: Vec<usize> = hits.iter().map(|h| h.0).collect();
        hs.sort();
        hs.dedup();
        for h in hs {
            match out[h].kind {
                ChangeKind::Moved => out[h].what.push_str(", Leitungen nachgezogen"),
                ChangeKind::Removed | ChangeKind::New => out[h].what.push_str(", Leitungen angepasst"),
                _ => {}
            }
        }
        let mut i = 0;
        out.retain(|_| {
            let keep = !folded.contains(&i);
            i += 1;
            keep
        });
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.what.cmp(&b.what)));
    out
}

impl Session {
    /// Differences between the open schema (in memory) and an older state
    /// (`old`). Pages in `skip` (e.g. the change sheet) are left out.
    pub fn diff_against(&mut self, old: &Project, skip: &[i64]) -> std::io::Result<Vec<Change>> {
        self.diff_against_cached(old, skip, &mut HashMap::new())
    }

    /// Like [`Session::diff_against`], with a cache for the pages of the old state.
    pub fn diff_against_cached(&mut self, old: &Project, skip: &[i64], cache: &mut HashMap<i64, Doc>) -> std::io::Result<Vec<Change>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let new_logos = self.logos();
        let old_logos: Vec<Record> = old.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
        let mut out = Vec::new();
        for n in &nums {
            if skip.contains(n) {
                continue;
            }
            let title = self.page_list().into_iter().find(|p| p.0 == *n).map(|p| p.1).unwrap_or_default();
            match old.page_by_num(*n) {
                None => out.push(Change {
                    page: *n,
                    kind: ChangeKind::PageNew,
                    what: format!("Blatt {n} „{title}“ neu"),
                    key: format!("{n}|page|new"),
                    new_box: None,
                    old_box: None,
                    new_objs: vec![],
                    old_objs: vec![],
                }),
                Some(info) => {
                    if info.txt.trim() != title.trim() {
                        out.push(Change {
                            page: *n,
                            kind: ChangeKind::Changed,
                            what: format!("Blatttitel „{}“ → „{}“", info.txt.trim(), title.trim()),
                            key: format!("{n}|page|title"),
                            new_box: None,
                            old_box: None,
                            new_objs: vec![],
                            old_objs: vec![],
                        });
                    }
                    if !cache.contains_key(n) {
                        let Ok(d) = old.load_page(*n) else { continue };
                        cache.insert(*n, d);
                    }
                    let nd = &self.pages[n].doc;
                    out.extend(diff_docs(&cache[n], &old_logos, nd, &new_logos, *n));
                }
            }
        }
        for info in &old.pages {
            if !nums.contains(&info.num) && !skip.contains(&info.num) {
                out.push(Change {
                    page: info.num,
                    kind: ChangeKind::PageRemoved,
                    what: format!("Blatt {} „{}“ entfallen", info.num, info.txt.trim()),
                    key: format!("{}|page|del", info.num),
                    new_box: None,
                    old_box: None,
                    new_objs: vec![],
                    old_objs: vec![],
                });
            }
        }
        Ok(out)
    }
}

// ------------------------------------------------------------------ change sheet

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_schemes() {
        let l = IndexScheme::Letters;
        assert_eq!(l.next("-"), "A");
        assert_eq!(l.next("A"), "B");
        assert_eq!(l.next("Z"), "AA");
        assert_eq!(l.next("AZ"), "BA");
        let n = IndexScheme::Numbers(2);
        assert_eq!(n.next("-"), "01");
        assert_eq!(n.next("09"), "10");
        let f = IndexScheme::List(vec!["0".into(), "A".into(), "B1".into()]);
        assert_eq!(f.next("A"), "B1");
        assert_eq!(f.next(""), "0");
    }
}
