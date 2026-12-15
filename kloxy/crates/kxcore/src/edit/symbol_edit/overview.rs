//! What the editor window shows: libraries, their symbols, groups and the selection on the page.

use super::*;

/// A pin of a symbol.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PinInput {
    pub name: String,
    pub x: f64,
    pub y: f64,
    /// number of the pin in the loaded symbol (stable identity: label rectangle and style belong to it); `None`: new
    #[serde(default)]
    pub src: Option<usize>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SymbolRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// group code (`B`) and name
    pub group: String,
    pub group_name: String,
    pub device: bool,
    pub pins: Vec<PinInput>,
    /// article group (`<B-AKTIV>`), empty: none
    pub article_group: String,
    pub fields: usize,
    pub frame: [f64; 4],
}

#[derive(Serialize, Clone, Debug)]
pub struct LibraryRow {
    pub path: String,
    pub name: String,
    /// the company library (or the named one): symbols can be saved, changed, deleted
    pub editable: bool,
    pub symbols: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct GroupRow {
    pub code: String,
    pub name: String,
}

/// What is selected on the page and what it would become as a symbol.
#[derive(Serialize, Clone, Debug)]
pub struct SelectionInfo {
    /// `nichts`, `geraet`, `formen`
    pub kind: String,
    /// id of the selected device in the schematic, as far as a library knows it
    pub symbol_id: Option<String>,
    pub shapes: usize,
    pub skipped: usize,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SymbolOverview {
    pub company_library: String,
    pub company_exists: bool,
    pub libraries: Vec<LibraryRow>,
    /// the library shown
    pub library: String,
    pub editable: bool,
    /// groups of the company library (for saving and moving)
    pub groups: Vec<GroupRow>,
    pub symbols: Vec<SymbolRow>,
    /// hits in total (the list is limited to 300 rows)
    pub total: usize,
    pub selection: SelectionInfo,
    pub kinds: Vec<KindRow>,
    /// text fields a symbol can have: (kind, name)
    pub field_kinds: Vec<(String, String)>,
    /// article groups from the article data and the library's symbols (`<K3L-10>`)
    pub article_groups: Vec<String>,
}

pub(super) fn library_roots(w: &Workspace) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = if w.doc.book.is_empty() { library_paths() } else { w.doc.book.libraries().iter().map(|l| l.root.clone()).collect() };
    let co = company_library();
    if !v.iter().any(|p| same_path(p, &co)) {
        v.push(co);
    }
    v
}

pub(super) fn symbol_row(group_code: &str, group_name: &str, sym: &SymbolFile) -> SymbolRow {
    let spec = spec_from_file(sym);
    SymbolRow {
        id: sym.id(),
        name: sym.name(),
        kind: sym.kind(),
        group: group_code.to_string(),
        group_name: group_name.to_string(),
        device: sym.is_device(),
        pins: spec.pins.iter().enumerate().map(|(k, p)| PinInput { name: p.name.clone(), x: p.pt[0], y: p.pt[1], src: Some(k) }).collect(),
        article_group: spec.typ.clone(),
        fields: spec.fields.len(),
        frame: sym.frame(),
    }
}

pub(super) const MAX_ROWS: usize = 300;

/// The symbols of a library, filtered by words in id, name and group.
pub(super) fn list_library(root: &Path, query: &str) -> (Vec<SymbolRow>, usize) {
    let lib = Library::open(root);
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let mut rows = Vec::new();
    let mut total = 0;
    for s in &lib.sectors {
        for g in &s.groups {
            for item in &g.items {
                let id = format!("{}{}{}", s.code, g.code, item);
                // without a search text the id is enough to count; only the rows shown are loaded
                if words.is_empty() {
                    total += 1;
                    if rows.len() >= MAX_ROWS {
                        continue;
                    }
                }
                let Ok(sym) = SymbolFile::load(&lib.path_of(&s.code, &g.code, item)) else { continue };
                if !words.is_empty() {
                    let hay = format!("{} {} {} {}", id, sym.name(), g.name, s.name).to_lowercase();
                    if !words.iter().all(|w| hay.contains(w)) {
                        continue;
                    }
                    total += 1;
                    if rows.len() >= MAX_ROWS {
                        continue;
                    }
                }
                rows.push(symbol_row(&g.code, &g.name, &sym));
            }
        }
    }
    (rows, total)
}

/// Id of the selected device (library id of the symbol in the project).
pub(super) fn selected_device(w: &Workspace) -> Option<String> {
    let m = w.doc.model(w.view.sel_page())?;
    let sym = w.sel_ids().into_iter().find_map(|i| m.device_of(i)?.placement)?;
    w.doc.devices().placement(sym).map(|p| p.symbol.clone()).filter(|v| !v.is_empty())
}

/// Symbol of the selected device and the library it is in (for "edit symbol" in the context menu).
pub fn selected_symbol(w: &Workspace) -> Option<(String, PathBuf)> {
    let id = selected_device(w)?;
    let lib = w.doc.book.libs.iter().find(|l| l.find(&id).is_some()).map(|l| l.root.clone())?;
    Some((id, lib))
}

/// Selected free drawing objects as symbol shapes; second value: skipped ones (device parts, arcs, pictures …).
pub(super) fn selected_shapes(w: &Workspace) -> (Vec<Shape>, usize) {
    let s = w.doc.session.as_ref();
    let (Some(doc), Some(m)) = (s.and_then(|s| s.doc(w.view.sel_page())), s.and_then(|s| s.model(w.view.sel_page()))) else { return selected_model_shapes(w) };
    let (mut shapes, mut skipped) = (Vec::new(), 0);
    for i in w.sel_ids() {
        let Some(o) = doc.obj(i) else { continue };
        if m.group_of(i).is_some() {
            skipped += 1;
            continue;
        }
        match Shape::from_obj(o) {
            Some(s) => shapes.push(s),
            None => skipped += 1,
        }
    }
    (shapes, skipped)
}

/// The selected drawing objects of a kloxy schematic as symbol shapes (line, arrow, rectangle, oval, polygon, text).
fn selected_model_shapes(w: &Workspace) -> (Vec<Shape>, usize) {
    use kxmodel::ShapeKind;
    let Some(m) = w.doc.model(w.view.sel_page()) else { return (vec![], 0) };
    let (mut shapes, mut skipped) = (Vec::new(), 0);
    for i in w.sel_ids() {
        let pen = |filled| kxewf::symdraw::Pen { filled, ..Default::default() };
        let shape = match m.shapes.iter().find(|x| x.id == i) {
            Some(x) if m.device_of(i).is_none() => match (&x.kind, x.ends, x.bbox) {
                (ShapeKind::Line | ShapeKind::Arrow, Some((a, b)), _) => Some(Shape::line(a, b, pen(false))),
                (ShapeKind::Rect, _, Some(r)) => Some(Shape::rect([r[0], r[1]], [r[2], r[3]], pen(x.filled))),
                (ShapeKind::Oval, _, Some(r)) => Some(Shape::oval([r[0], r[1]], [r[2], r[3]], pen(x.filled))),
                (ShapeKind::Poly, _, _) if x.points.len() >= 2 => Some(Shape::poly(&x.points, x.points.first() == x.points.last(), pen(x.filled))),
                _ => None,
            },
            Some(_) => None,
            None => m.texts.iter().find(|t| t.id == i && !t.text.trim().is_empty()).map(|t| Shape::text(t.at, &t.text, t.size)),
        };
        match shape {
            Some(s) => shapes.push(s),
            None => skipped += 1,
        }
    }
    (shapes, skipped)
}

pub(super) fn selection_info(w: &Workspace) -> SelectionInfo {
    if w.view.selection().is_empty() {
        return SelectionInfo {
            kind: "nichts".into(),
            symbol_id: None,
            shapes: 0,
            skipped: 0,
            text: "Im Blatt ist nichts gewählt. Ein Gerät oder Formen wählen, dann „Auswahl als Symbol speichern“.".into(),
        };
    }
    if let Some(id) = selected_device(w) {
        return SelectionInfo { kind: "geraet".into(), text: format!("Gerät mit Symbol {id} gewählt: gespeichert wird eine Kopie als Firmensymbol."), symbol_id: Some(id), shapes: 0, skipped: 0 };
    }
    let (shapes, skipped) = selected_shapes(w);
    if shapes.is_empty() {
        return SelectionInfo {
            kind: "nichts".into(),
            symbol_id: None,
            shapes: 0,
            skipped,
            text: "Die Auswahl enthält keine Formen, die sich als Symbol speichern lassen (Linie, Rechteck, Oval, Vieleck, Text).".into(),
        };
    }
    let more = if skipped > 0 { format!(" ({skipped} nicht übernehmbar)") } else { String::new() };
    SelectionInfo { kind: "formen".into(), symbol_id: None, shapes: shapes.len(), skipped, text: format!("{} Formen gewählt{more}: gespeichert wird ein neues Symbol.", shapes.len()) }
}

/// Data of the window: libraries, the symbols of the chosen one (`library` empty = company library), the groups of the
/// company library and what is selected on the page. `query`: words in id, name and group. `named_editable`: an
/// explicitly named library counts as editable (command `bibliothek=`); the window does not set it, there only
/// the company libraries (Firma HLK, Firma Elektro) are editable; changed bundled symbols stay when renewing.
pub fn overview(w: &Workspace, library: Option<&str>, query: &str, named_editable: bool) -> SymbolOverview {
    let company = company_library();
    let electro = crate::base::symbols::own_electro_library(&company_dir());
    let chosen = target_library(library);
    let libraries: Vec<LibraryRow> = library_roots(w)
        .into_iter()
        .map(|p| {
            let l = Library::open(&p);
            let n = l.sectors.iter().flat_map(|s| &s.groups).map(|g| g.items.len()).sum();
            LibraryRow {
                name: l.name.clone(),
                editable: same_path(&p, &company) || same_path(&p, &electro) || (named_editable && library.is_some() && same_path(&p, &chosen)),
                symbols: n,
                path: p.display().to_string(),
            }
        })
        .collect();
    let editable = libraries.iter().any(|l| l.editable && same_path(Path::new(&l.path), &chosen));
    let (symbols, total) = list_library(&chosen, query);
    let groups = sector_of(&chosen).map(|(s, _)| read_groups(&chosen, &s).into_iter().map(|(code, name)| GroupRow { code, name }).collect()).unwrap_or_default();
    SymbolOverview {
        company_exists: company.join("_index.txt").is_file(),
        company_library: company.display().to_string(),
        libraries,
        library: chosen.display().to_string(),
        editable,
        groups,
        symbols,
        total,
        selection: selection_info(w),
        kinds: kind_rows(),
        field_kinds: kinds::FIELD_KINDS.iter().map(|k| (k.to_string(), kinds::field_label(k).to_string())).collect(),
        article_groups: article_groups(&chosen),
    }
}

/// Article group as symbols write it: `K3L-10` → `<K3L-10>`, empty stays empty.
pub fn norm_typ(t: &str) -> String {
    let t = t.trim().trim_start_matches('<').trim_end_matches('>').trim();
    if t.is_empty() {
        String::new()
    } else {
        format!("<{t}>")
    }
}

/// Article groups: those of the article data and those the library's symbols already carry.
pub(super) fn article_groups(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = kxdocs::articles::articles_data(&crate::docs::articles::default_paths()).iter().map(|a| norm_typ(&a.group)).collect();
    let lib = Library::open(root);
    for s in &lib.sectors {
        for g in &s.groups {
            for i in &g.items {
                if let Ok(f) = SymbolFile::load(&lib.path_of(&s.code, &g.code, i)) {
                    v.push(norm_typ(&spec_from_file(&f).typ));
                }
            }
        }
    }
    v.retain(|t| !t.is_empty());
    v.sort();
    v.dedup();
    v
}
