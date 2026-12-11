//! Revisions of a kloxy schematic: packed copies of its files, and the changes between two states read from the
//! models instead of the drawing objects.

use super::ChangeRec;
use kxewf::revision::ChangeKind;
use kxkxp::io::Files;
use kxkxp::store::Project;
use kxmodel::edit::{Book, Store};
use kxmodel::op::{diff, Act, Elem, Op};
use kxmodel::{ElementId, Sheet};
use std::collections::BTreeMap;
use std::path::Path;

// ------------------------------------------------------------------ snapshots

/// Writes a packed copy of the schematic files of `dir` into `dest` (a folder), one `<name>.z` per file with the folder
/// structure kept. Every file goes through a temporary name.
pub fn write_snapshot(dir: &Path, dest: &Path) -> std::io::Result<usize> {
    let files = kxkxp::io::folder_files(dir)?;
    for (name, data) in &files {
        let target = dest.join(format!("{name}.z"));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = target.with_extension("z.tmp~");
        std::fs::write(&tmp, miniz_oxide::deflate::compress_to_vec_zlib(data, 6))?;
        std::fs::rename(&tmp, &target)?;
    }
    Ok(files.len())
}

/// The files of a packed copy, read and checked in full.
pub fn read_snapshot(snapshot: &Path) -> std::io::Result<Files> {
    let mut out = Files::new();
    let mut todo = vec![(snapshot.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
        for e in std::fs::read_dir(&dir)? {
            let p = e?.path();
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if p.is_dir() {
                todo.push((p, format!("{prefix}{name}/")));
            } else if let Some(orig) = name.strip_suffix(".z") {
                let data =
                    miniz_oxide::inflate::decompress_to_vec_zlib(&std::fs::read(&p)?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{name}: beschädigt ({e:?})")))?;
                out.insert(format!("{prefix}{orig}"), data);
            }
        }
    }
    if out.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Stand enthält keine Dateien"));
    }
    Ok(out)
}

/// Unpacks a packed copy into `out` (created); returns the number of files.
pub fn extract_snapshot(snapshot: &Path, out: &Path) -> std::io::Result<usize> {
    let files = read_snapshot(snapshot)?;
    kxkxp::io::put_folder_files(out, &files)?;
    Ok(files.len())
}

/// Puts the files of a packed copy back into the schematic folder `dir`; files it does not have go. A damaged copy
/// changes nothing. Returns the number of files written.
pub fn restore_snapshot(snapshot: &Path, dir: &Path) -> std::io::Result<usize> {
    let files = read_snapshot(snapshot)?;
    kxkxp::io::put_folder_files(dir, &files)?;
    Ok(files.len())
}

// ------------------------------------------------------------------ changes

/// What changed between the open schematic `new` and an earlier state `old`, sheet by sheet; sheets in `skip` are left
/// out.
pub fn changes(old: &Project, new: &Project, skip: &[i64]) -> Vec<ChangeRec> {
    let (before, after) = (titles(old), titles(new));
    let mut out = Vec::new();
    for (n, title) in &after {
        if skip.contains(n) {
            continue;
        }
        match before.get(n) {
            None => out.push(page_rec(*n, ChangeKind::PageNew, format!("Blatt {n} „{title}“ neu"), "new")),
            Some(was) => {
                if was.trim() != title.trim() {
                    out.push(page_rec(*n, ChangeKind::Changed, format!("Blatttitel „{}“ → „{}“", was.trim(), title.trim()), "title"));
                }
                if let (Some(a), Some(b)) = (sheet_of(old, *n), sheet_of(new, *n)) {
                    out.extend(sheet_changes(*n, &a, &b));
                }
            }
        }
    }
    for (n, title) in before.iter().filter(|(n, _)| !after.contains_key(n) && !skip.contains(n)) {
        out.push(page_rec(*n, ChangeKind::PageRemoved, format!("Blatt {n} „{}“ entfallen", title.trim()), "del"));
    }
    out
}

fn titles(p: &Project) -> BTreeMap<i64, String> {
    p.sheets().into_iter().map(|s| (s.number, s.title)).collect()
}

fn sheet_of(p: &Project, number: i64) -> Option<std::sync::Arc<Sheet>> {
    p.sheet(p.sheet_numbered(number)?)
}

fn page_rec(page: i64, kind: ChangeKind, what: String, key: &str) -> ChangeRec {
    ChangeRec {
        page,
        kind: kind.label().into(),
        what,
        key: format!("{page}|page|{key}"),
        new_box: None,
        old_box: None,
        manual: false,
        excluded: false,
        edited: false,
        new_objs: vec![],
        old_objs: vec![],
    }
}

/// The changes of one sheet: a device or a text once with what happened to it, wires, dots and graphics together by
/// kind of change. Drawing order and the form do not count: the program keeps the fields of the form up to date itself.
pub fn sheet_changes(page: i64, old: &Sheet, new: &Sheet) -> Vec<ChangeRec> {
    let ops: Vec<Op> = diff(old, new).into_iter().filter(|o| o.elem != Elem::Form && o.act != Act::Reorder).collect();
    let mut out = Vec::new();
    // devices and texts: one entry per element
    let mut seen: Vec<ElementId> = Vec::new();
    for op in &ops {
        if !matches!(op.elem, Elem::Device { .. } | Elem::Text { .. }) || seen.contains(&op.id) {
            continue;
        }
        seen.push(op.id);
        let mine: Vec<&Op> = ops.iter().filter(|o| o.id == op.id).collect();
        out.push(element_rec(page, op, &mine, old, new));
    }
    // wires, dots and graphics: one entry per group and kind of change
    for group in [Group::Lines, Group::Graphics] {
        for kind in [ChangeKind::New, ChangeKind::Changed, ChangeKind::Moved, ChangeKind::Removed] {
            let mine: Vec<&Op> = ops.iter().filter(|o| Group::of(&o.elem) == Some(group) && kind_of(&o.act) == kind).collect();
            if !mine.is_empty() {
                out.push(group_rec(page, group, kind, &mine, old, new));
            }
        }
    }
    out
}

fn kind_of(act: &Act) -> ChangeKind {
    match act {
        Act::Add => ChangeKind::New,
        Act::Remove => ChangeKind::Removed,
        Act::Move { .. } => ChangeKind::Moved,
        _ => ChangeKind::Changed,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Lines,
    Graphics,
}

impl Group {
    fn of(e: &Elem) -> Option<Group> {
        match e {
            Elem::Wire { .. } | Elem::Junction { .. } => Some(Group::Lines),
            Elem::Shape => Some(Group::Graphics),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Group::Lines => "lines",
            Group::Graphics => "graphics",
        }
    }
}

/// The entry of one device or text; the strongest thing that happened to it names the kind.
fn element_rec(page: i64, first: &Op, ops: &[&Op], old: &Sheet, new: &Sheet) -> ChangeRec {
    let kind = if ops.iter().any(|o| o.act == Act::Add) {
        ChangeKind::New
    } else if ops.iter().any(|o| o.act == Act::Remove) {
        ChangeKind::Removed
    } else if ops.iter().all(|o| matches!(o.act, Act::Move { .. })) {
        ChangeKind::Moved
    } else {
        ChangeKind::Changed
    };
    let moved = ops.iter().any(|o| matches!(o.act, Act::Move { .. })) && kind == ChangeKind::Changed;
    let said = ops.iter().find_map(|o| if let Act::SetText { from, to } = &o.act { Some((from.as_str(), to.as_str())) } else { None });
    let what = match &first.elem {
        Elem::Device { tag, .. } => {
            let name = if tag.is_empty() { "Gerät" } else { tag.as_str() };
            match (kind, said) {
                (ChangeKind::New, _) => format!("{name} neu"),
                (ChangeKind::Removed, _) => format!("{name} entfallen"),
                (ChangeKind::Moved, _) => format!("{name} verschoben"),
                (_, Some((a, b))) => format!("{name}: Kennzeichen {} → {}{}", shown(a), shown(b), if moved { ", verschoben" } else { "" }),
                _ => format!("{name} geändert{}", if moved { ", verschoben" } else { "" }),
            }
        }
        Elem::Text { text } => match (kind, said) {
            (ChangeKind::New, _) => format!("Text „{}“ neu", text.trim()),
            (ChangeKind::Removed, _) => format!("Text „{}“ entfallen", text.trim()),
            (_, Some((a, b))) => format!("Text „{}“ → „{}“", a.trim(), b.trim()),
            (ChangeKind::Moved, _) => format!("Text „{}“ verschoben", text.trim()),
            _ => format!("Text „{}“ geändert", text.trim()),
        },
        _ => "Element geändert".into(),
    };
    let (new_box, new_objs) = if kind == ChangeKind::Removed { (None, vec![]) } else { (box_of(new, first.id), objs_of(new, first.id)) };
    let (old_box, old_objs) = if kind == ChangeKind::New { (None, vec![]) } else { (box_of(old, first.id), objs_of(old, first.id)) };
    ChangeRec {
        page,
        kind: kind.label().into(),
        what,
        key: format!("{page}|el|{}|{}", first.id.as_u32(), kind.label()),
        new_box,
        old_box,
        manual: false,
        excluded: false,
        edited: false,
        new_objs,
        old_objs,
    }
}

fn shown(tag: &str) -> &str {
    if tag.is_empty() {
        "–"
    } else {
        tag
    }
}

/// The entry for all wires and dots, or all graphics, with one kind of change.
fn group_rec(page: i64, group: Group, kind: ChangeKind, ops: &[&Op], old: &Sheet, new: &Sheet) -> ChangeRec {
    let (wires, dots, graphics) = (
        ops.iter().filter(|o| matches!(o.elem, Elem::Wire { .. })).count(),
        ops.iter().filter(|o| matches!(o.elem, Elem::Junction { .. })).count(),
        ops.iter().filter(|o| !matches!(o.elem, Elem::Wire { .. } | Elem::Junction { .. })).count(),
    );
    let noun = match group {
        Group::Lines => {
            let mut parts = Vec::new();
            if wires > 0 {
                parts.push(format!("{wires} Leitung{}", if wires == 1 { "" } else { "en" }));
            }
            if dots > 0 {
                parts.push(format!("{dots} Punkt{}", if dots == 1 { "" } else { "e" }));
            }
            parts.join(", ")
        }
        Group::Graphics => format!("{graphics} Grafik{}", if graphics == 1 { "" } else { "en" }),
    };
    let ids: Vec<ElementId> = ops.iter().map(|o| o.id).collect();
    let union = |s: &Sheet| ids.iter().filter_map(|id| box_of(s, *id)).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let present = |s: &Sheet| ids.iter().copied().filter(|id| s.has(*id)).collect::<Vec<_>>();
    let (new_box, new_objs) = if kind == ChangeKind::Removed { (None, vec![]) } else { (union(new), present(new)) };
    let (old_box, old_objs) = if kind == ChangeKind::New { (None, vec![]) } else { (union(old), present(old)) };
    ChangeRec {
        page,
        kind: kind.label().into(),
        what: format!("{noun} {}", kind.label()),
        key: format!("{page}|{}|{}", group.key(), kind.label()),
        new_box,
        old_box,
        manual: false,
        excluded: false,
        edited: false,
        new_objs,
        old_objs,
    }
}

/// The parts of the element on the sheet: all parts of a device, otherwise the element itself.
fn objs_of(s: &Sheet, id: ElementId) -> Vec<ElementId> {
    match s.devices.iter().find(|d| d.id == id) {
        Some(d) => d.members.clone(),
        None => s.has(id).then_some(id).into_iter().collect(),
    }
}

/// The area an element covers on the sheet (x0, y0, x1, y1).
fn box_of(s: &Sheet, id: ElementId) -> Option<[f64; 4]> {
    if let Some(d) = s.devices.iter().find(|d| d.id == id) {
        return d.bbox;
    }
    if let Some(w) = s.wires.iter().find(|w| w.id == id) {
        return Some([w.a[0].min(w.b[0]), w.a[1].min(w.b[1]), w.a[0].max(w.b[0]), w.a[1].max(w.b[1])]);
    }
    if let Some(j) = s.junctions.iter().find(|j| j.id == id) {
        return Some([j.at[0] - 2.0, j.at[1] - 2.0, j.at[0] + 2.0, j.at[1] + 2.0]);
    }
    if let Some(t) = s.texts.iter().find(|t| t.id == id) {
        return Some([t.at[0], t.at[1], t.at[0] + kxewf::draw::text_width(&t.text, t.size), t.at[1] + t.size * 1.2]);
    }
    let shape = s.shapes.iter().find(|x| x.id == id)?;
    shape.bbox.or_else(|| {
        let pts: Vec<[f64; 2]> = shape.ends.iter().flat_map(|(a, b)| [*a, *b]).chain(shape.points.iter().copied()).collect();
        pts.into_iter().map(|p| [p[0], p[1], p[0], p[1]]).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    })
}
