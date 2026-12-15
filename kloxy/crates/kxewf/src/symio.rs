//! Symbol files between libraries, packages and projects.
//!
//! - [`renumber`] gives a symbol file another id, everything else stays byte for byte;
//! - [`add_symbol_file`] puts a symbol file into a library folder and keeps the three index files in step
//!   (sector, group, symbols), so EWF reads the folder as before;
//! - [`symbol_from_device`] rebuilds a symbol file from a device placed in a sheet: drawing from the sheet's
//!   `Ext`, texts and connections from the device group. For customer schematics whose library is missing.

use crate::doc::Doc;
use crate::library::SymbolFile;
use crate::raw::RawFile;
use crate::style::{self, Style};
use crate::symwrite::{header, now, read_groups, read_items, read_text, timeless, FIELD_KINDS};
use std::io;
use std::path::Path;

/// The same symbol file with the id `id` (line `symbol` of the drawing).
pub fn renumber(bytes: &[u8], id: &str) -> Result<Vec<u8>, String> {
    let mut raw = RawFile::parse(bytes).map_err(|e| format!("keine Symboldatei: {e}"))?;
    let g = raw.section_mut("GRAPHIC").ok_or("keine Symboldatei: die Zeichnung fehlt")?;
    if g.get_str("symbol").is_some_and(|s| s.trim() == id) {
        return Ok(bytes.to_vec());
    }
    g.set("symbol", id);
    Ok(raw.to_bytes())
}

/// Whether two symbol files show the same symbol (header date and `secs` ignored).
pub fn same_symbol(a: &[u8], b: &[u8]) -> bool {
    timeless(a) == timeless(b)
}

fn write_index(dir: &Path, head: &str, rows: &[String]) -> io::Result<()> {
    std::fs::write(dir.join("_index.txt"), format!("{head} {}\n{}END\nEOF\n", rows.len(), rows.iter().map(|r| format!("{r}\n")).collect::<String>()))
}

/// Sectors (code, name) listed in a library's `_index.txt`.
pub fn read_sectors(root: &Path) -> Vec<(String, String)> {
    read_text(&root.join("_index.txt"))
        .map(|t| {
            t.lines()
                .filter_map(|l| l.trim().strip_prefix("name "))
                .map(|n| n.split_once(' ').map(|(c, n)| (c.to_string(), n.trim().to_string())).unwrap_or((n.trim().to_string(), String::new())))
                .filter(|(c, _)| !c.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Next free item number of a group from 101 on (the built-in symbols use the low numbers), also not in `taken`.
pub fn free_item(root: &Path, sector: &str, group: &str, taken: &[String]) -> String {
    let gd = root.join(sector).join(group);
    let items = read_items(&gd);
    (101..).map(|n| format!("{n:03}")).find(|i| !items.contains(i) && !taken.contains(i) && !gd.join(format!("{i}.ews")).exists()).unwrap_or_default()
}

/// Puts a symbol file into the library folder `root` (created when it is missing) as `sector` + `group` + `item`:
/// sector and group are added to their index files when missing, the file gets the new id ([`renumber`]) and replaces
/// one with the same number. Returns the id.
pub fn add_symbol_file(root: &Path, sector: (&str, &str), group: (&str, &str), item: &str, bytes: &[u8]) -> io::Result<String> {
    let id = format!("{}{}{item}", sector.0, group.0);
    let data = renumber(bytes, &id).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let sec = root.join(sector.0);
    let gd = sec.join(group.0);
    std::fs::create_dir_all(&gd)?;
    let mut sectors = read_sectors(root);
    if !sectors.iter().any(|s| s.0 == sector.0) {
        sectors.push((sector.0.to_string(), sector.1.to_string()));
        write_index(root, "SECTORS", &sectors.iter().map(|s| format!("name {} {}", s.0, s.1)).collect::<Vec<_>>())?;
    }
    let mut groups = read_groups(root, sector.0);
    if !groups.iter().any(|g| g.0 == group.0) {
        groups.push((group.0.to_string(), group.1.to_string()));
        write_index(&sec, "GROUPS", &groups.iter().map(|g| format!("name {} {}", g.0, g.1)).collect::<Vec<_>>())?;
    }
    let tmp = gd.join(format!("{item}.ews.tmp"));
    std::fs::write(&tmp, &data)?;
    std::fs::rename(&tmp, gd.join(format!("{item}.ews")))?;
    let mut items = read_items(&gd);
    if !items.iter().any(|i| i == item) {
        items.push(item.to_string());
        items.sort();
        write_index(&gd, "SYMBOLS", &items.iter().map(|i| format!("item {i}")).collect::<Vec<_>>())?;
    }
    Ok(id)
}

/// Library id and name of a sheet drawing (`Ext n`): the symbol the device was placed from.
pub fn ext_symbol(doc: &Doc, n: i64) -> Option<(String, String)> {
    let e = doc.ext(n)?;
    let id = e.get_str("symbol").map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
    Some((id, e.get_str("name").map(|s| s.trim().to_string()).unwrap_or_default()))
}

/// Library id and name of the drawing a placed device was set from (its symbol's `Ext`).
pub fn device_symbol(doc: &Doc, dev: &kxmodel::Placement) -> Option<(String, String)> {
    ext_symbol(doc, doc.objects[doc.slot_of(dev.symbol.as_u32())?].raw_int("ext")?)
}

/// A symbol file rebuilt from a device of a sheet: the drawing from the sheet's `Ext` (with the connection names
/// drawn in it), the objects of the group (symbol, connections, text fields, contact slots) relative to the insertion
/// point, with their full style and without what belongs to the placed device (project links, tag, type, texts).
/// `None` when the device has no drawing or the result is no readable symbol file.
pub fn symbol_from_device(doc: &Doc, dev: &kxmodel::Placement) -> Option<Vec<u8>> {
    rebuild(doc, dev, &now().1)
}

/// How device `dev` stands on its sheet against the definition `def` of its symbol (see `session::pose_of`).
pub fn placed_pose(doc: &Doc, dev: &kxmodel::Placement, def: &SymbolFile) -> Option<(u8, bool)> {
    let ext = doc.ext(doc.objects[doc.slot_of(dev.symbol.as_u32())?].raw_int("ext")?)?;
    crate::session::pose_of(&def.graphic, &ext.lines)
}

/// The drawing a placed graphic (a stamp without a device) shows, from the sheet's `Ext`.
fn graphic_ext(doc: &Doc, g: &kxmodel::Graphic) -> Option<crate::raw::Record> {
    doc.ext(doc.objects[doc.slot_of(g.id.as_u32())?].raw_int("ext")?).cloned()
}

/// Library id and name of the drawing a placed graphic was set from.
pub fn graphic_symbol(doc: &Doc, g: &kxmodel::Graphic) -> Option<(String, String)> {
    ext_symbol(doc, doc.objects[doc.slot_of(g.id.as_u32())?].raw_int("ext")?)
}

/// A symbol file rebuilt from a placed graphic: its drawing from the sheet's `Ext`, no objects, with a fixed date in the
/// header (the same graphic always gives the same bytes). `None` when it has no drawing or the result is no symbol file.
pub fn graphic_definition(doc: &Doc, g: &kxmodel::Graphic) -> Option<Vec<u8>> {
    let ext = graphic_ext(doc, g)?;
    let mut out = header("01.01.2000 00:00:00");
    out.extend_from_slice(b"PREVIEW pdf\nEND\nGRAPHIC\n");
    for l in ext.lines.iter().filter(|l| l.key() != b"cnt") {
        l.write(&mut out);
    }
    out.extend_from_slice(b"End\nEND\nOBJECTS 0\nEND\nTYPES 0\nEND\nEOF\n");
    SymbolFile::parse(&out).ok().map(|_| out)
}

/// How graphic `g` stands on its sheet against the definition `def` of its symbol (see `session::pose_of`).
pub fn graphic_pose(doc: &Doc, g: &kxmodel::Graphic, def: &SymbolFile) -> Option<(u8, bool)> {
    crate::session::pose_of(&def.graphic, &graphic_ext(doc, g)?.lines)
}

/// Like [`symbol_from_device`], with a fixed date in the header: the same device always gives the same bytes, for a
/// project that keeps the definitions of its symbols.
pub fn symbol_definition(doc: &Doc, dev: &kxmodel::Placement) -> Option<Vec<u8>> {
    rebuild(doc, dev, "01.01.2000 00:00:00")
}

fn rebuild(doc: &Doc, dev: &kxmodel::Placement, date: &str) -> Option<Vec<u8>> {
    let (first, last) = (doc.slot_of(dev.id.as_u32())?, doc.slot_of(dev.last().as_u32())?);
    let ext = doc.ext(doc.objects[doc.slot_of(dev.symbol.as_u32())?].raw_int("ext")?)?;
    let at = dev.at;
    let mut out = header(date);
    out.extend_from_slice(b"PREVIEW pdf\nEND\nGRAPHIC\n");
    for l in ext.lines.iter().filter(|l| l.key() != b"cnt") {
        l.write(&mut out);
    }
    out.extend_from_slice(b"End\nEND\n");
    let mut recs = Vec::new();
    let mut running = Style::initial();
    let mut typ = None;
    for o in doc.objects.get(first + 1..last)? {
        let kind = o.raw_kind();
        let base = style::base_kind(&kind).to_string();
        if matches!(base.as_str(), "SBeg" | "SEnd") {
            continue;
        }
        let mut obj = o.clone();
        obj.translate(-at[0], -at[1]);
        let rec = &mut obj.rec;
        rec.lines.retain(|l| !matches!(l.key(), b"sym" | b"ref" | b"ext" | b"que"));
        if base == "Symb" {
            // the article group (`<K3L-10>`) stays, a device's own type does not
            rec.lines.retain(|l| l.key() != b"typ" || l.value().starts_with(b"<"));
            typ = rec.get_str("typ");
        }
        if FIELD_KINDS.contains(&base.as_str()) {
            rec.lines.retain(|l| l.key() != b"text");
        }
        style::fix_up(rec, &kind, &obj.style, &mut running);
        recs.push(obj.rec);
    }
    out.extend_from_slice(format!("OBJECTS {}\n", recs.len()).as_bytes());
    for r in &recs {
        r.write(&mut out);
    }
    out.extend_from_slice(b"END\n");
    match typ {
        Some(t) => out.extend_from_slice(format!("TYPES 1\ntyp {}\nEND\nEOF\n", t.trim()).as_bytes()),
        None => out.extend_from_slice(b"TYPES 0\nEND\nEOF\n"),
    }
    SymbolFile::parse(&out).ok().map(|_| out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symwrite::{symbol_bytes, SymbolSpec};

    fn spec(id: &str) -> SymbolSpec {
        SymbolSpec { id: id.into(), name: "Probe".into(), kind: "MGer_M".into(), frame: [-10.0, -10.0, 20.0, 20.0], stream: vec!["Rect -5-5 10 10".into()], ..Default::default() }
    }

    #[test]
    fn renumber_changes_only_the_id() {
        let b = symbol_bytes(&spec("ETM017"));
        let r = renumber(&b, "FEX101").unwrap();
        let s = SymbolFile::parse(&r).unwrap();
        assert_eq!(s.id(), "FEX101");
        assert_eq!(s.name(), "Probe");
        assert_eq!(r.len(), b.len());
        assert_eq!(renumber(&r, "FEX101").unwrap(), r);
        assert!(renumber(b"kein Symbol", "X").is_err());
    }

    #[test]
    fn add_symbol_file_keeps_the_index_files() {
        let dir = std::env::temp_dir().join(format!("kloxy-symio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("Neu.ewl");
        let b = symbol_bytes(&spec("ETM017"));
        assert_eq!(add_symbol_file(&root, ("FX", "Import"), ("M", "Motoren"), "017", &b).unwrap(), "FXM017");
        let item = free_item(&root, "FX", "M", &[]);
        assert_eq!(item, "101");
        assert_eq!(free_item(&root, "FX", "M", &["101".into()]), "102");
        assert_eq!(add_symbol_file(&root, ("FX", "Import"), ("M", "Motoren"), &item, &b).unwrap(), "FXM101");
        assert_eq!(add_symbol_file(&root, ("FX", "Import"), ("B", "Melder"), "001", &b).unwrap(), "FXB001");
        let lib = crate::library::Library::open(&root);
        assert_eq!(lib.sectors.len(), 1);
        assert_eq!(lib.sectors[0].name, "Import");
        assert_eq!(lib.sectors[0].groups.iter().map(|g| (g.code.as_str(), g.items.len())).collect::<Vec<_>>(), vec![("M", 2), ("B", 1)]);
        let p = lib.find("FXM101").unwrap();
        assert_eq!(SymbolFile::load(&p).unwrap().id(), "FXM101");
        assert!(same_symbol(&std::fs::read(&p).unwrap(), &renumber(&b, "FXM101").unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
