//! Saving the selection or a template as a new symbol, copying a symbol, using it for roles.

use super::*;

/// Input of "save selection as symbol".
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SaveInput {
    pub name: String,
    /// group code (`B`); empty: `E` ("Eigene Symbole")
    pub group: String,
    /// name of a new group
    pub group_name: String,
    /// kind (`MGer_B` …); `None`: with pins a device, else graphics, for copies the template's
    pub kind: Option<String>,
    /// pins; `None`: the template's (none for shapes)
    pub pins: Option<Vec<PinInput>>,
    /// instead of the selection: id of a library symbol as template
    pub source: String,
    /// `oben` (default) or `mitte`: where the insertion point of the shapes is
    pub anchor: String,
    /// put text fields (tag, text 1, description, type) left of the symbol (shapes only)
    pub fields: bool,
    /// library (empty: company library)
    pub library: String,
    /// drawn shapes (canvas): instead of the selection on the page; together with `source` its drawing is replaced
    pub draw: Option<Vec<DrawShape>>,
    /// template of a kind (`symkinds`, `hauptelement` …) instead of selection or source; the code letter comes from `kind`
    pub template: String,
    /// article group (`K3L-10` or `<K3L-10>`); `None`: the template's
    pub typ: Option<String>,
    /// text fields from the canvas; `None`: the template's
    pub field_boxes: Option<Vec<DrawField>>,
}

/// Result.
#[derive(Serialize, Clone, Debug)]
pub struct SavedSymbol {
    pub id: String,
    pub name: String,
    pub library: String,
    pub message: String,
    /// check of the saved symbol
    pub findings: Vec<Finding>,
}

pub(super) fn pin_spec(p: &PinInput, old: Option<&PinSpec>) -> PinSpec {
    let mut s = old.cloned().unwrap_or_default();
    s.name = p.name.trim().to_string();
    // the label field moves with the point (like the field of an existing pin)
    let (dx, dy) = old.map(|o| (o.rect[0] - o.pt[0], o.rect[1] - o.pt[1])).unwrap_or((2.0, -13.0));
    s.pt = [p.x, p.y];
    s.rect = [p.x + dx, p.y + dy, old.map(|o| o.rect[2]).unwrap_or(15.0), old.map(|o| o.rect[3]).unwrap_or(12.0)];
    s
}

pub(super) fn apply_pins(spec: &mut SymbolSpec, pins: &[PinInput]) {
    let old = std::mem::take(&mut spec.pins);
    // match by identity: original number (`src`), without it the same name; never by position
    let mut taken = vec![false; old.len()];
    for p in pins {
        if let Some(i) = p.src.filter(|i| *i < old.len()) {
            taken[i] = true;
        }
    }
    spec.pins = pins
        .iter()
        .map(|p| {
            let k = match p.src {
                Some(i) if i < old.len() => Some(i),
                Some(_) => None,
                None => {
                    let name = p.name.trim();
                    let k = (0..old.len()).find(|&k| !taken[k] && old[k].name.trim() == name);
                    if let Some(k) = k {
                        taken[k] = true;
                    }
                    k
                }
            };
            pin_spec(p, k.map(|k| &old[k]))
        })
        .collect();
}

pub(super) fn side_fields(right: f64, top: f64) -> Vec<FieldSpec> {
    let mut y = top;
    let mut v = Vec::new();
    for (kind, size) in [("sKen", 18.0), ("sTx1", 15.0), ("sBez", 15.0), ("sTyp", 12.0)] {
        y -= size + 1.0;
        v.push(FieldSpec { kind: kind.into(), rect: [right - 120.0, y, 120.0, size], size, just: 2, ..Default::default() });
    }
    v
}

/// Template from a library symbol.
pub(crate) fn spec_of_source(w: &mut Workspace, id: &str) -> Result<SymbolSpec, String> {
    let path = match w.doc.book.find(id) {
        Some(i) => i.path,
        None => library_roots(w).iter().find_map(|r| Library::open(r).find(id)).ok_or_else(|| format!("Symbol {id} ist in keiner Bibliothek."))?,
    };
    let sym = SymbolFile::load(&path).map_err(|e| format!("Symbol {id} nicht lesbar: {e}"))?;
    Ok(spec_from_file(&sym))
}

/// Drawing from shapes: moved by the anchor, frame around drawing and pins.
pub(super) fn spec_of_shapes(mut shapes: Vec<Shape>, anchor: &str) -> SymbolSpec {
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for s in &shapes {
        let b = s.bbox();
        if b != [0.0; 4] {
            bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])];
        }
    }
    let cx = ((bb[0] + bb[2]) / 2.0).round();
    // y points up: "top" is the largest value
    let ay = if anchor.eq_ignore_ascii_case("mitte") { ((bb[1] + bb[3]) / 2.0).round() } else { bb[3].round() };
    for s in &mut shapes {
        s.translate(-cx, -ay);
    }
    let drawing = [bb[0] - cx, bb[1] - ay, bb[2] - bb[0], bb[3] - bb[1]];
    let mut spec = SymbolSpec { frame: drawing, shapes: Some(shapes), ..Default::default() };
    spec.fit_frame(drawing);
    spec
}

pub(super) fn write_symbol(w: &mut Workspace, root: &Path, group: &str, group_name: &str, item: Option<&str>, spec: &SymbolSpec) -> Result<String, String> {
    let (sector, _) = sector_of(root)?;
    let id = save_symbol(root, &sector, (group, group_name), item, spec).map_err(|e| format!("Symbol konnte nicht gespeichert werden: {e}"))?;
    // the definition next to the library follows the symbol file
    let kept = kxadapter::ewf::library::sync(root, std::slice::from_ref(&id), true);
    refresh_library(w, root);
    kept.map_err(|e| format!("Symbol {id} gespeichert. {e}"))?;
    Ok(id)
}

/// The symbol search (picker, index) sees changes to a library at once; the UI through the counter
/// `symbols::rev` (symbol tree, previews).
pub(crate) fn refresh_library(w: &mut Workspace, root: &Path) {
    let lib = Library::open(root);
    match w.doc.book.libs.iter_mut().find(|l| same_path(&l.root, root)) {
        Some(l) => *l = lib,
        None => w.doc.book.libs.push(lib),
    }
    w.doc.book.index = None;
    w.doc.book.cache.retain(|p, _| !p.starts_with(root));
    crate::base::symbols::bump_rev();
}

pub(crate) fn valid_group(code: &str) -> bool {
    !code.is_empty() && code.len() <= 3 && code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Saves the selection (or a template) as a new symbol of the company library.
pub fn save_selection(w: &mut Workspace, input: &SaveInput) -> Result<SavedSymbol, String> {
    let (root, group, group_name, spec) = prepare_save(w, input)?;
    let findings = check_spec(&spec, &standard_sizes());
    let id = write_symbol(w, &root, &group, &group_name, None, &spec)?;
    let message =
        format!("Symbol {id} „{}“ in {} gespeichert. Gesetzte Geräte bekommen es über „Symbol tauschen“.", spec.name, root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    Ok(SavedSymbol { id, name: spec.name, library: root.display().to_string(), message, findings })
}

/// Checks what "save" would create, without writing.
pub fn check_save(w: &mut Workspace, input: &SaveInput) -> Result<Vec<Finding>, String> {
    let (_, _, _, spec) = prepare_save(w, input)?;
    Ok(check_spec(&spec, &standard_sizes()))
}

/// The new symbol of "save": library, group (code, name) and content.
pub(super) fn prepare_save(w: &mut Workspace, input: &SaveInput) -> Result<(PathBuf, String, String, SymbolSpec), String> {
    guard_library(w, &input.library)?;
    let root = target_library(Some(&input.library).filter(|l| !l.is_empty()).map(String::as_str));
    ensure_library(&root)?;
    let name = input.name.trim();
    let group = if input.group.trim().is_empty() { "E".to_string() } else { input.group.trim().to_uppercase() };
    if !valid_group(&group) {
        return Err(format!("Gruppe „{group}“: bis zu drei Grossbuchstaben oder Ziffern."));
    }
    let (sector, _) = sector_of(&root)?;
    // template: named id, selected device or the selected shapes
    let template = input.template.trim();
    let device = if !template.is_empty() {
        None
    } else if !input.source.trim().is_empty() {
        Some(input.source.trim().to_string())
    } else if input.draw.is_some() {
        None
    } else {
        selected_device(w)
    };
    let mut spec = match device {
        None if !template.is_empty() => {
            let letter = input.kind.as_deref().and_then(kinds::of).map(|(_, l)| l).unwrap_or_default();
            kinds::template(template, &letter).ok_or_else(|| format!("Unbekannte Vorlage „{template}“."))?
        }
        Some(id) => {
            let mut s = spec_of_source(w, &id)?;
            if name.is_empty() {
                s.name = format!("{} (Kopie)", s.name);
            }
            s
        }
        None if input.draw.is_some() => {
            if name.is_empty() {
                return Err("Dem Symbol einen Namen geben.".into());
            }
            SymbolSpec::default()
        }
        None => {
            let (shapes, _) = selected_shapes(w);
            if shapes.is_empty() {
                return Err("Nichts zum Speichern: im Blatt Formen oder ein Gerät wählen (oder eine Vorlage nennen).".into());
            }
            if name.is_empty() {
                return Err("Dem Symbol einen Namen geben.".into());
            }
            let mut s = spec_of_shapes(shapes, &input.anchor);
            s.kind = String::new();
            s
        }
    };
    if !name.is_empty() {
        spec.name = name.to_string();
    }
    if let Some(d) = &input.draw {
        apply_draw(&mut spec, d)?;
    }
    let drawn = spec.shapes.is_some();
    if let Some(p) = &input.pins {
        apply_pins(&mut spec, p);
        if drawn {
            let frame = spec.frame;
            spec.fit_frame(frame);
        }
    }
    match &input.kind {
        Some(k) => spec.kind = k.trim().to_string(),
        None if drawn && !spec.pins.is_empty() && template.is_empty() => spec.kind = "MGer_B".into(),
        None => {}
    }
    if let Some(t) = &input.typ {
        spec.typ = norm_typ(t);
    }
    if let Some(b) = &input.field_boxes {
        apply_fields(&mut spec, b)?;
    }
    if drawn && input.fields {
        spec.fields = side_fields(spec.frame[0] - 2.0, spec.frame[1] + spec.frame[3]);
        // extend the frame around the fields
        let left = spec.frame[0] - 2.0 - 120.0;
        let bottom = spec.fields.iter().map(|f| f.rect[1]).fold(spec.frame[1], f64::min);
        let top = spec.frame[1] + spec.frame[3];
        spec.frame = [left, bottom, spec.frame[0] + spec.frame[2] - left, top - bottom];
    }
    if spec.name.trim().is_empty() {
        return Err("Dem Symbol einen Namen geben.".into());
    }
    let group_name = {
        let known = read_groups(&root, &sector).into_iter().find(|g| g.0 == group).map(|g| g.1);
        known.unwrap_or_else(|| if input.group_name.trim().is_empty() { "Eigene Symbole".to_string() } else { input.group_name.trim().to_string() })
    };
    Ok((root, group, group_name, spec))
}

/// Group (code, name) of a symbol in the known libraries.
pub(super) fn group_of(w: &Workspace, id: &str) -> Option<(String, String)> {
    let libs: Vec<Library> = if w.doc.book.libs.is_empty() { library_roots(w).iter().map(|r| Library::open(r)).collect() } else { w.doc.book.libs.clone() };
    libs.iter().find_map(|l| {
        l.sectors.iter().find_map(|s| {
            let rest = id.strip_prefix(&s.code)?;
            s.groups.iter().find(|g| rest.strip_prefix(&g.code).is_some_and(|i| g.items.iter().any(|x| x == i))).map(|g| (g.code.clone(), g.name.clone()))
        })
    })
}

/// Copies a symbol (also one of the base libraries) into the company library: electrical symbols into "Firma Elektro",
/// principle symbols into "Firma HLK", `library` overrides. The copy goes into the same group (code and name as the
/// source) and gets the next free number from 101; afterwards it can be changed freely.
pub fn copy_symbol(w: &mut Workspace, id: &str, library: Option<&str>) -> Result<SavedSymbol, String> {
    let id = id.trim();
    if let Some(l) = library {
        guard_library(w, l)?;
    }
    let principle = w.doc.book.find(id).map(|s| w.doc.book.principle_of(&s)).unwrap_or(false);
    let root = match library.map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => PathBuf::from(l),
        None if principle => company_library(),
        None => crate::base::symbols::own_electro_library(&company_dir()),
    };
    if !root.join("_index.txt").is_file() && same_path(&root, &crate::base::symbols::own_electro_library(&company_dir())) {
        kxsdk::library::electrical::create_electro_library(&company_dir(), kxadapter::ewf::write_library).map_err(|e| format!("Firmenbibliothek konnte nicht angelegt werden: {e}"))?;
    }
    ensure_library(&root)?;
    let mut spec = spec_of_source(w, id)?;
    spec.name = format!("{} (Kopie)", spec.name.trim());
    let (group, group_name) = group_of(w, id).filter(|(g, _)| valid_group(g)).unwrap_or_else(|| ("E".into(), "Eigene Symbole".into()));
    let (sector, _) = sector_of(&root)?;
    let group_name = read_groups(&root, &sector).into_iter().find(|g| g.0 == group).map(|g| g.1).unwrap_or(group_name);
    let new_id = write_symbol(w, &root, &group, &group_name, None, &spec)?;
    let lib_name = root.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let roles = w.doc.book.roles_served_by(id);
    let mut message = format!("Symbol {id} ist als {new_id} „{}“ in {lib_name} kopiert.", spec.name);
    if !roles.is_empty() {
        message.push_str(&format!(" {id} ist Symbol der Rolle {}; umstellen mit Rechtsklick auf {new_id}.", roles.iter().map(|r| format!("«{}»", r.label)).collect::<Vec<_>>().join(", ")));
    }
    Ok(SavedSymbol { message, id: new_id, name: spec.name, library: root.display().to_string(), findings: vec![] })
}

/// Enters a symbol (mostly the own version just created) as the symbol of these roles into the company standard: a
/// new version of the standard, applies at once to the terminal tool, field feeder, parts bar, templates and AI.
pub fn use_for_roles(w: &mut Workspace, id: &str, keys: &[String]) -> Result<String, String> {
    let id = id.trim().to_uppercase();
    let sym = w.doc.book.find(&id).ok_or_else(|| format!("Symbol «{id}» nicht gefunden."))?;
    let defs: Vec<&kxsdk::symbols::roles::RoleDef> = keys.iter().map(|k| kxsdk::symbols::roles::def(k.trim()).ok_or_else(|| format!("Rolle «{k}» gibt es nicht."))).collect::<Result<_, _>>()?;
    if defs.is_empty() {
        return Err("Keine Rolle gewählt.".into());
    }
    for d in &defs {
        if !kxsdk::symbols::roles::kind_fits(d, &sym) {
            return Err(format!("{id} passt nicht zur Rolle «{}»: Art {} statt {}.", d.label, sym.kind.trim(), d.kind));
        }
    }
    let mut std = crate::base::settings::company::standard_if_any().unwrap_or_default();
    for d in &defs {
        std.symbol_roles.insert(d.key.to_string(), id.clone());
    }
    let labels = defs.iter().map(|d| format!("«{}»", d.label)).collect::<Vec<_>>().join(", ");
    w.doc.std_save(std, &format!("Rolle {labels}: {id}"))?;
    Ok(format!("{id} ist jetzt Symbol der Rolle {labels}."))
}
