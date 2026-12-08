//! Symbol-Editor (`sym.edit`): die Auswahl eines Blatts als Symbol in die Firmenbibliothek speichern, die Angaben eines
//! Symbols ändern (Name, Gruppe, Art, Anschlüsse), ein Symbol aus der Bibliothek löschen, auf `msformat::symwrite` und
//! `msformat::library`. Die Zeichenfläche des Fensters (Formen, Anschlusspunkte mit dem Zeiger) liest die Zeichnung mit
//! [`symbol_draw`] und schreibt sie als `draw` (Liste von [`DrawShape`]) in `SaveInput` und `EditInput` zurück; der
//! Befehl `sym.edit` selbst zeichnet nicht.
//!
//! * Geschrieben wird nur in die Firmenbibliothek `<Firma>/Symbole/Firma HLK.ewl` (sie entsteht beim ersten Speichern)
//!   oder in die ausdrücklich genannte (`bibliothek=<Ordner.ewl>`, so arbeiten die Tests). Die Grundbibliotheken
//!   sind nur lesbar; ein Symbol daraus wird als Kopie in die Firmenbibliothek übernommen (`quelle=<Kennung>`).
//! * Quelle eines neuen Symbols: ein gewähltes Gerät (seine Zeichnung, Felder und Anschlüsse), sonst die gewählten
//!   Formen des Blatts (Linie, Rechteck, Oval, Vieleck, Text). Der Ankerpunkt (Einfügepunkt) liegt oben in der Mitte
//!   (`anker=oben`) oder in der Mitte der Auswahl (`anker=mitte`).
//! * Das Symbol bekommt die Kennung Sektor + Gruppe + laufende Nummer ab 101 (`FHB101`); bestehende Geräte im Schema
//!   ändern sich nicht (tauschen mit `mod.swap`).
//!
//! Befehl `sym.edit`, Parameter `schlüssel=wert` getrennt durch `;` (siehe [`command`]). Ändert das Schema nicht.

use crate::base::args::{get, parse_args, yes};
use crate::base::symbols::library_paths;
use crate::commands::CommandOut;
use crate::docs::projdata::company_dir;
use crate::out::out_plain as out;
use crate::workspace::Workspace;
use msformat::library::{Library, SymbolFile};
use msformat::num::key_nums;
use msformat::raw::Line;
use msformat::style::{base_kind, Attr};
use msformat::symdraw::{Pen, Shape, ShapeKind};
use msformat::symwrite::{read_groups, save_symbol, spec_from_file, FieldSpec, PinSpec, SymbolSpec};
use msproject::fieldsymbols::{create_company_library, LIB_NAME, SECTOR};
use msproject::ports::PortTable;
use msproject::symkinds::{self, KINDS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Eine Art für das Fenster (Tabelle `msproject::symkinds`).
#[derive(Serialize, Clone, Debug)]
pub struct KindRow {
    pub key: String,
    pub label: String,
    /// Objektart, `*` = Kennbuchstabe
    pub kind: String,
    pub letter: String,
    pub letter_free: bool,
    pub fields: Vec<String>,
    pub pins_min: usize,
    pub pins_max: Option<usize>,
}

/// Die Arten des Editors.
pub fn kind_rows() -> Vec<KindRow> {
    KINDS
        .iter()
        .map(|d| KindRow {
            key: d.key.into(),
            label: d.label.into(),
            kind: d.kind.into(),
            letter: d.letter.into(),
            letter_free: d.letter_free(),
            fields: d.fields.iter().map(|f| f.to_string()).collect(),
            pins_min: d.pins.0,
            pins_max: d.pins.1,
        })
        .collect()
}

/// Die Firmenbibliothek: `<Firma>/Symbole/Firma HLK.ewl`.
pub fn company_library() -> PathBuf {
    company_dir().join("Symbole").join(format!("{LIB_NAME}.ewl"))
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Bibliothek, in die geschrieben wird: die genannte, sonst die der Firma.
fn target_library(lib: Option<&str>) -> PathBuf {
    lib.map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).unwrap_or_else(company_library)
}

/// Pfadprüfung für eine ausdrücklich genannte Bibliothek (wirkt nur bei Aufrufen der KI).
pub(crate) fn guard_library(w: &Workspace, lib: &str) -> Result<(), String> {
    let l = lib.trim();
    if l.is_empty() {
        return Ok(());
    }
    crate::docs::projdata::path_guard(w, l)
}

/// Legt die Firmenbibliothek an, wenn sie fehlt; eine andere genannte muss es schon geben.
fn ensure_library(root: &Path) -> Result<(), String> {
    if root.join("_index.txt").is_file() {
        return Ok(());
    }
    if same_path(root, &company_library()) {
        create_company_library(&company_dir()).map(|_| ()).map_err(|e| format!("Firmenbibliothek konnte nicht angelegt werden: {e}"))
    } else {
        Err(format!("Die Bibliothek {} gibt es nicht.", root.display()))
    }
}

/// Sektor, in den Symbole kommen: der der Firma („FH“), sonst der erste der Bibliothek.
fn sector_of(root: &Path) -> Result<(String, String), String> {
    let lib = Library::open(root);
    if let Some(s) = lib.sectors.iter().find(|s| s.code == SECTOR.0) {
        return Ok((s.code.clone(), s.name.clone()));
    }
    // auch ein Sektor ohne Symbole zählt (Gruppen ohne Dateien öffnet `Library::open` nicht)
    if root.join(SECTOR.0).is_dir() {
        return Ok((SECTOR.0.into(), SECTOR.1.into()));
    }
    lib.sectors.first().map(|s| (s.code.clone(), s.name.clone())).ok_or_else(|| format!("Die Bibliothek {} hat keinen Sektor.", root.display()))
}

/// `FHB101` → (Gruppe `B`, Nummer `101`), wenn die Kennung zum Sektor gehört.
fn split_id(sector: &str, id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix(sector)?;
    (rest.len() >= 4 && rest.is_char_boundary(rest.len() - 3)).then(|| (rest[..rest.len() - 3].to_string(), rest[rest.len() - 3..].to_string()))
}

// ------------------------------------------------------------------ Dialogdaten

/// Ein Anschluss eines Symbols.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PinInput {
    pub name: String,
    pub x: f64,
    pub y: f64,
    /// Nummer des Anschlusses im geladenen Symbol (stabile Identität: Etikett-Rechteck und Stil gehören dazu); `None`: neu
    #[serde(default)]
    pub src: Option<usize>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SymbolRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Gruppencode (`B`) und -name
    pub group: String,
    pub group_name: String,
    pub device: bool,
    pub pins: Vec<PinInput>,
    /// Artikelgruppe (`<B-AKTIV>`), leer: keine
    pub article_group: String,
    pub fields: usize,
    pub frame: [f64; 4],
}

#[derive(Serialize, Clone, Debug)]
pub struct LibraryRow {
    pub path: String,
    pub name: String,
    /// die Firmenbibliothek (oder die genannte): Symbole lassen sich speichern, ändern, löschen
    pub editable: bool,
    pub symbols: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct GroupRow {
    pub code: String,
    pub name: String,
}

/// Was im Blatt gewählt ist und was daraus als Symbol würde.
#[derive(Serialize, Clone, Debug)]
pub struct SelectionInfo {
    /// `nichts`, `geraet`, `formen`
    pub kind: String,
    /// Kennung des gewählten Geräts im Schema, soweit eine Bibliothek es kennt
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
    /// die angezeigte Bibliothek
    pub library: String,
    pub editable: bool,
    /// Gruppen der Firmenbibliothek (für Speichern und Verschieben)
    pub groups: Vec<GroupRow>,
    pub symbols: Vec<SymbolRow>,
    /// Treffer insgesamt (die Liste ist auf 300 Zeilen begrenzt)
    pub total: usize,
    pub selection: SelectionInfo,
    pub kinds: Vec<KindRow>,
    /// Textfelder, die ein Symbol haben kann: (Art, Name)
    pub field_kinds: Vec<(String, String)>,
    /// Artikelgruppen aus den Artikeldaten und den Symbolen der Bibliothek (`<K3L-10>`)
    pub article_groups: Vec<String>,
}

fn library_roots(w: &Workspace) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = if w.book.is_empty() { library_paths() } else { w.book.libraries().iter().map(|l| l.root.clone()).collect() };
    let co = company_library();
    if !v.iter().any(|p| same_path(p, &co)) {
        v.push(co);
    }
    v
}

fn symbol_row(group_code: &str, group_name: &str, sym: &SymbolFile) -> SymbolRow {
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

const MAX_ROWS: usize = 300;

/// Die Symbole einer Bibliothek, gefiltert nach Wörtern in Kennung, Name und Gruppe.
fn list_library(root: &Path, query: &str) -> (Vec<SymbolRow>, usize) {
    let lib = Library::open(root);
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let mut rows = Vec::new();
    let mut total = 0;
    for s in &lib.sectors {
        for g in &s.groups {
            for item in &g.items {
                let id = format!("{}{}{}", s.code, g.code, item);
                // ohne Suchtext genügt die Kennung, um zu zählen; geladen werden nur die gezeigten Zeilen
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

/// Kennung des gewählten Geräts (Bibliotheks-Kennung des Symbols im Projekt).
fn selected_device(w: &Workspace) -> Option<String> {
    let s = w.session.as_ref()?;
    let doc = s.doc(w.sel_page)?;
    let sym = w.selection.iter().filter_map(|i| doc.objects.get(*i)).find_map(|o| o.raw_int("sym").filter(|x| *x > 0))?;
    s.project()?.sym(sym)?.get_str("sign").map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Symbol des gewählten Geräts und die Bibliothek, in der es liegt (für „Symbol bearbeiten“ im Kontextmenü).
pub fn selected_symbol(w: &Workspace) -> Option<(String, PathBuf)> {
    let id = selected_device(w)?;
    let lib = w.book.libs.iter().find(|l| l.find(&id).is_some()).map(|l| l.root.clone())?;
    Some((id, lib))
}

/// Gewählte freie Zeichenobjekte als Symbolformen; zweiter Wert: übersprungene (Geräteteile, Bögen, Bilder …).
fn selected_shapes(w: &Workspace) -> (Vec<Shape>, usize) {
    let Some(doc) = w.session.as_ref().and_then(|s| s.doc(w.sel_page)) else { return (vec![], 0) };
    let groups = doc.groups();
    let (mut shapes, mut skipped) = (Vec::new(), 0);
    for &i in &w.selection {
        let Some(o) = doc.objects.get(i) else { continue };
        if groups.iter().any(|(a, b)| *a <= i && i <= *b) {
            skipped += 1;
            continue;
        }
        let kind = o.raw_kind();
        let base = base_kind(&kind);
        let st = &o.style;
        let pen = Pen {
            width: st.num(Attr::Lsize).unwrap_or(1.0),
            dashed: st.get(Attr::Lkind).map(|v| v.trim() != "0" && !v.trim().is_empty()).unwrap_or(false),
            filled: st.get(Attr::Fkind).map(|v| v.trim() != "0" && !v.trim().is_empty()).unwrap_or(false),
        };
        let shape = match base {
            "Line" => o.raw_nums("line").filter(|n| n.len() >= 4).map(|n| Shape::line([n[0], n[1]], [n[2], n[3]], pen)),
            "Rect" => o.raw_nums("rect").filter(|n| n.len() >= 4).map(|n| Shape::rect([n[0], n[1]], [n[0] + n[2], n[1] + n[3]], pen)),
            "Oval" => o.raw_nums("rect").filter(|n| n.len() >= 4).map(|n| Shape::oval([n[0], n[1]], [n[0] + n[2], n[1] + n[3]], pen)),
            "Text" => match (o.text(), o.raw_nums("rect")) {
                (Some(t), Some(n)) if n.len() >= 2 && !t.trim().is_empty() => Some(Shape::text([n[0], n[1]], &t, st.num(Attr::Tsize).unwrap_or(12.0))),
                _ => None,
            },
            "Poly" => {
                let pts: Vec<Vec<f64>> = o.rec.lines.iter().filter(|l| l.key_str() == "pt").map(|l| msformat::num::parse_nums(l.value())).filter(|n| n.len() >= 2).collect();
                (pts.len() >= 2).then(|| {
                    let mut lines = vec![Line::new(format!("Poly {}", pts.len()))];
                    lines.extend(pts.iter().map(|p| Line::new(key_nums("pt", &[p[0], p[1]]))));
                    lines.push(Line::new("end"));
                    let mut s = Shape::line([0.0, 0.0], [0.0, 0.0], pen);
                    s.kind = ShapeKind::Other("Poly".into());
                    s.lines = lines;
                    s
                })
            }
            _ => None,
        };
        match shape {
            Some(s) => shapes.push(s),
            None => skipped += 1,
        }
    }
    (shapes, skipped)
}

fn selection_info(w: &Workspace) -> SelectionInfo {
    if w.selection.is_empty() {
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

/// Daten des Fensters: Bibliotheken, die Symbole der gewählten (`library` leer = Firmenbibliothek), die Gruppen der
/// Firmenbibliothek und was im Blatt gewählt ist. `query`: Wörter in Kennung, Name und Gruppe. `named_editable`: eine
/// ausdrücklich genannte Bibliothek gilt als bearbeitbar (Befehl `bibliothek=`); das Fenster setzt es nicht, dort ist nur
/// die Firmenbibliotheken (Firma HLK, Firma Elektro) bearbeitbar; geänderte mitgelieferte Symbole bleiben beim Erneuern stehen.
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
        field_kinds: symkinds::FIELD_KINDS.iter().map(|k| (k.to_string(), symkinds::field_label(k).to_string())).collect(),
        article_groups: article_groups(&chosen),
    }
}

/// Artikelgruppe in der Schreibweise der Symbole: `K3L-10` → `<K3L-10>`, leer bleibt leer.
pub fn norm_typ(t: &str) -> String {
    let t = t.trim().trim_start_matches('<').trim_end_matches('>').trim();
    if t.is_empty() {
        String::new()
    } else {
        format!("<{t}>")
    }
}

/// Artikelgruppen: die der Artikeldaten und die, die Symbole der Bibliothek schon tragen.
fn article_groups(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = crate::docs::articles::articles_data(&crate::docs::articles::ArtSources::default()).iter().map(|a| norm_typ(&a.group)).collect();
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

// ------------------------------------------------------------------ Prüfung

/// Ein Befund der Prüfung beim Speichern. Er verhindert nichts; `error` steht rot, sonst als Hinweis.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub error: bool,
    pub text: String,
}

/// Raster der Anschlüsse (wie die Zeichenfläche)
const PIN_GRID: f64 = 2.5;

/// Prüft ein Symbol: Anschlüsse im Raster und mit eindeutigen Namen, Zahl der Anschlüsse und Pflichtfelder der Art,
/// Zeichnung im Rahmen, Textgrössen nach Firmenstandard (`sizes`: Feldart → Grösse).
pub fn check_spec(spec: &SymbolSpec, sizes: &[(String, f64)]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut err = |e: bool, t: String| out.push(Finding { error: e, text: t });
    let def = symkinds::of(&spec.kind);
    match def {
        Some((d, _)) => {
            let n = spec.pins.len();
            if n < d.pins.0 || d.pins.1.is_some_and(|m| n > m) {
                let want = match d.pins.1 {
                    Some(m) if m == d.pins.0 => format!("{m}"),
                    Some(m) => format!("{} bis {m}", d.pins.0),
                    None => format!("mindestens {}", d.pins.0),
                };
                err(true, format!("{} braucht {want} Anschlüsse, das Symbol hat {n}.", d.label));
            }
            for f in d.fields {
                if !spec.fields.iter().any(|x| x.kind == *f) {
                    err(true, format!("Feld „{}“ fehlt ({} braucht es).", symkinds::field_label(f), d.label));
                }
            }
        }
        None if !spec.kind.trim().is_empty() => err(false, format!("Art „{}“ kennt der Editor nicht: nichts geprüft ausser Anschlüssen und Feldern.", spec.kind.trim())),
        None => {}
    }
    let on_grid = |v: f64| ((v / PIN_GRID).round() * PIN_GRID - v).abs() < 0.01;
    for p in &spec.pins {
        if !on_grid(p.pt[0]) || !on_grid(p.pt[1]) {
            err(true, format!("Anschluss „{}“ liegt nicht im Raster {} pt ({} | {}).", p.name, msformat::num::fmt_num(PIN_GRID), msformat::num::fmt_num(p.pt[0]), msformat::num::fmt_num(p.pt[1])));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in &spec.pins {
        let n = p.name.trim();
        if !n.is_empty() && !seen.insert(n.to_string()) {
            err(true, format!("Anschluss „{n}“ gibt es mehrmals."));
        }
    }
    let empty = spec.pins.iter().filter(|p| p.name.trim().is_empty()).count();
    let verweis = def.is_some_and(|(d, _)| d.key.starts_with("verweis"));
    if empty > 0 && !verweis {
        err(false, format!("{empty} Anschlüsse ohne Namen."));
    }
    let mut kinds = std::collections::BTreeSet::new();
    for f in &spec.fields {
        if !kinds.insert(f.kind.as_str()) {
            err(false, format!("Feld „{}“ gibt es mehrmals.", symkinds::field_label(&f.kind)));
        }
        if let Some((_, want)) = sizes.iter().find(|(k, _)| *k == f.kind) {
            if (f.size - want).abs() > 0.01 {
                err(false, format!("Feld „{}“: Grösse {} pt, der Firmenstandard will {} pt.", symkinds::field_label(&f.kind), msformat::num::fmt_num(f.size), msformat::num::fmt_num(*want)));
            }
        }
    }
    let shapes = spec.shapes.clone().unwrap_or_else(|| msformat::symdraw::parse_shapes(&spec.raw_stream));
    if shapes.is_empty() && spec.stream.is_empty() {
        err(false, "Das Symbol hat keine Zeichnung.".into());
    }
    let fr = spec.frame;
    let inside = |b: [f64; 4]| b[0] >= fr[0] - 0.5 && b[1] >= fr[1] - 0.5 && b[2] <= fr[0] + fr[2] + 0.5 && b[3] <= fr[1] + fr[3] + 0.5;
    if shapes.iter().map(|s| s.bbox()).any(|b| b != [0.0; 4] && !inside(b)) {
        err(true, "Ein Teil der Zeichnung liegt ausserhalb des Rahmens.".into());
    }
    out
}

/// Textgrössen des Firmenstandards je Feldart.
fn standard_sizes() -> Vec<(String, f64)> {
    msproject::standard::Standard::load(&company_dir()).map(|s| s.texts.iter().filter_map(|t| t.size.map(|z| (t.kind.clone(), z))).collect()).unwrap_or_default()
}

/// Felder aus der Zeichenfläche: Art, Lage, Grösse, Ausrichtung, Mustertext; `src` behält den Stil des alten Felds.
fn apply_fields(spec: &mut SymbolSpec, boxes: &[DrawField]) -> Result<(), String> {
    let old = std::mem::take(&mut spec.fields);
    spec.fields = boxes
        .iter()
        .map(|b| {
            if !symkinds::FIELD_KINDS.contains(&b.kind.as_str()) {
                return Err(format!("Unbekanntes Feld „{}“.", b.kind));
            }
            if b.rect.iter().any(|v| !v.is_finite()) || !b.size.is_finite() || b.rect[2] <= 0.0 || b.rect[3] <= 0.0 {
                return Err(format!("Feld „{}“: Lage oder Grösse ungültig.", symkinds::field_label(&b.kind)));
            }
            let mut f = b.src.and_then(|i| old.get(i)).cloned().unwrap_or_default();
            f.kind = b.kind.clone();
            f.rect = b.rect;
            f.size = if b.size > 0.0 { b.size } else { 12.0 };
            f.just = b.just.clamp(0, 2);
            f.sample = b.sample.clone();
            Ok(f)
        })
        .collect::<Result<_, _>>()?;
    Ok(())
}

// ------------------------------------------------------------------ Speichern

/// Eingabe „Auswahl als Symbol speichern“.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SaveInput {
    pub name: String,
    /// Gruppencode (`B`); leer: `E` („Eigene Symbole“)
    pub group: String,
    /// Name einer neuen Gruppe
    pub group_name: String,
    /// Art (`MGer_B` …); `None`: bei Anschlüssen ein Gerät, sonst Grafik, bei Kopien die der Vorlage
    pub kind: Option<String>,
    /// Anschlüsse; `None`: die der Vorlage (bei Formen keine)
    pub pins: Option<Vec<PinInput>>,
    /// statt der Auswahl: Kennung eines Bibliothekssymbols als Vorlage
    pub source: String,
    /// `oben` (Standard) oder `mitte`: wo der Einfügepunkt der Formen liegt
    pub anchor: String,
    /// Textfelder (Kennzeichen, Text 1, Bezeichnung, Typ) links neben das Symbol setzen (nur bei Formen)
    pub fields: bool,
    /// Bibliothek (leer: Firmenbibliothek)
    pub library: String,
    /// gezeichnete Formen (Zeichenfläche): statt der Auswahl im Blatt; zusammen mit `source` wird dessen Zeichnung ersetzt
    pub draw: Option<Vec<DrawShape>>,
    /// Vorlage einer Art (`symkinds`, `hauptelement` …) statt Auswahl oder Quelle; der Kennbuchstabe kommt aus `kind`
    pub template: String,
    /// Artikelgruppe (`K3L-10` oder `<K3L-10>`); `None`: die der Vorlage
    pub typ: Option<String>,
    /// Textfelder aus der Zeichenfläche; `None`: die der Vorlage
    pub field_boxes: Option<Vec<DrawField>>,
}

/// Ergebnis.
#[derive(Serialize, Clone, Debug)]
pub struct SavedSymbol {
    pub id: String,
    pub name: String,
    pub library: String,
    pub message: String,
    /// Prüfung des gespeicherten Symbols
    pub findings: Vec<Finding>,
}

fn pin_spec(p: &PinInput, old: Option<&PinSpec>) -> PinSpec {
    let mut s = old.cloned().unwrap_or_default();
    s.name = p.name.trim().to_string();
    // das Beschriftungsfeld wandert mit dem Punkt (wie das Feld eines vorhandenen Anschlusses)
    let (dx, dy) = old.map(|o| (o.rect[0] - o.pt[0], o.rect[1] - o.pt[1])).unwrap_or((2.0, -13.0));
    s.pt = [p.x, p.y];
    s.rect = [p.x + dx, p.y + dy, old.map(|o| o.rect[2]).unwrap_or(15.0), old.map(|o| o.rect[3]).unwrap_or(12.0)];
    s
}

fn apply_pins(spec: &mut SymbolSpec, pins: &[PinInput]) {
    let old = std::mem::take(&mut spec.pins);
    // Zuordnung über die Identität: ursprüngliche Nummer (`src`), ohne sie der gleiche Name; nie über die Position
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

fn side_fields(right: f64, top: f64) -> Vec<FieldSpec> {
    let mut y = top;
    let mut v = Vec::new();
    for (kind, size) in [("sKen", 18.0), ("sTx1", 15.0), ("sBez", 15.0), ("sTyp", 12.0)] {
        y -= size + 1.0;
        v.push(FieldSpec { kind: kind.into(), rect: [right - 120.0, y, 120.0, size], size, just: 2, ..Default::default() });
    }
    v
}

/// Vorlage aus einem Bibliothekssymbol.
pub(crate) fn spec_of_source(w: &mut Workspace, id: &str) -> Result<SymbolSpec, String> {
    let path = match w.book.find(id) {
        Some(i) => i.path,
        None => library_roots(w).iter().find_map(|r| Library::open(r).find(id)).ok_or_else(|| format!("Symbol {id} ist in keiner Bibliothek."))?,
    };
    let sym = SymbolFile::load(&path).map_err(|e| format!("Symbol {id} nicht lesbar: {e}"))?;
    Ok(spec_from_file(&sym))
}

/// Zeichnung aus Formen: um den Ankerpunkt verschoben, Rahmen um Zeichnung und Anschlüsse.
fn spec_of_shapes(mut shapes: Vec<Shape>, anchor: &str) -> SymbolSpec {
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for s in &shapes {
        let b = s.bbox();
        if b != [0.0; 4] {
            bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])];
        }
    }
    let cx = ((bb[0] + bb[2]) / 2.0).round();
    // y zeigt nach oben: „oben“ ist der grösste Wert
    let ay = if anchor.eq_ignore_ascii_case("mitte") { ((bb[1] + bb[3]) / 2.0).round() } else { bb[3].round() };
    for s in &mut shapes {
        s.translate(-cx, -ay);
    }
    let drawing = [bb[0] - cx, bb[1] - ay, bb[2] - bb[0], bb[3] - bb[1]];
    let mut spec = SymbolSpec { frame: drawing, shapes: Some(shapes), ..Default::default() };
    spec.fit_frame(drawing);
    spec
}

fn write_symbol(w: &mut Workspace, root: &Path, group: &str, group_name: &str, item: Option<&str>, spec: &SymbolSpec) -> Result<String, String> {
    let (sector, _) = sector_of(root)?;
    let id = save_symbol(root, &sector, (group, group_name), item, spec).map_err(|e| format!("Symbol konnte nicht gespeichert werden: {e}"))?;
    refresh_library(w, root);
    Ok(id)
}

/// Die Symbolsuche (Wähler, Index) sieht Änderungen an einer Bibliothek sofort; die Oberfläche über den Zähler
/// `symbols::rev` (Symbolbaum, Vorschaubilder).
pub(crate) fn refresh_library(w: &mut Workspace, root: &Path) {
    let lib = Library::open(root);
    match w.book.libs.iter_mut().find(|l| same_path(&l.root, root)) {
        Some(l) => *l = lib,
        None => w.book.libs.push(lib),
    }
    w.book.index = None;
    w.book.cache.retain(|p, _| !p.starts_with(root));
    crate::base::symbols::bump_rev();
}

pub(crate) fn valid_group(code: &str) -> bool {
    !code.is_empty() && code.len() <= 3 && code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Speichert die Auswahl (oder eine Vorlage) als neues Symbol der Firmenbibliothek.
pub fn save_selection(w: &mut Workspace, input: &SaveInput) -> Result<SavedSymbol, String> {
    let (root, group, group_name, spec) = prepare_save(w, input)?;
    let findings = check_spec(&spec, &standard_sizes());
    let id = write_symbol(w, &root, &group, &group_name, None, &spec)?;
    let message =
        format!("Symbol {id} „{}“ in {} gespeichert. Gesetzte Geräte bekommen es über „Symbol tauschen“.", spec.name, root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    Ok(SavedSymbol { id, name: spec.name, library: root.display().to_string(), message, findings })
}

/// Prüft, was „Speichern“ anlegen würde, ohne zu schreiben.
pub fn check_save(w: &mut Workspace, input: &SaveInput) -> Result<Vec<Finding>, String> {
    let (_, _, _, spec) = prepare_save(w, input)?;
    Ok(check_spec(&spec, &standard_sizes()))
}

/// Das neue Symbol von „Speichern“: Bibliothek, Gruppe (Code, Name) und Inhalt.
fn prepare_save(w: &mut Workspace, input: &SaveInput) -> Result<(PathBuf, String, String, SymbolSpec), String> {
    guard_library(w, &input.library)?;
    let root = target_library(Some(&input.library).filter(|l| !l.is_empty()).map(String::as_str));
    ensure_library(&root)?;
    let name = input.name.trim();
    let group = if input.group.trim().is_empty() { "E".to_string() } else { input.group.trim().to_uppercase() };
    if !valid_group(&group) {
        return Err(format!("Gruppe „{group}“: bis zu drei Grossbuchstaben oder Ziffern."));
    }
    let (sector, _) = sector_of(&root)?;
    // Vorlage: genannte Kennung, gewähltes Gerät oder die gewählten Formen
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
            let letter = input.kind.as_deref().and_then(symkinds::of).map(|(_, l)| l).unwrap_or_default();
            symkinds::template(template, &letter).ok_or_else(|| format!("Unbekannte Vorlage „{template}“."))?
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
        // Rahmen um die Felder erweitern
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

/// Gruppe (Code, Name) eines Symbols in den bekannten Bibliotheken.
fn group_of(w: &Workspace, id: &str) -> Option<(String, String)> {
    let libs: Vec<Library> = if w.book.libs.is_empty() { library_roots(w).iter().map(|r| Library::open(r)).collect() } else { w.book.libs.clone() };
    libs.iter().find_map(|l| {
        l.sectors.iter().find_map(|s| {
            let rest = id.strip_prefix(&s.code)?;
            s.groups.iter().find(|g| rest.strip_prefix(&g.code).is_some_and(|i| g.items.iter().any(|x| x == i))).map(|g| (g.code.clone(), g.name.clone()))
        })
    })
}

/// Kopiert ein Symbol (auch eines der Grundbibliotheken) in die Firmenbibliothek: Elektro-Symbole nach „Firma Elektro“,
/// Prinzip-Symbole nach „Firma HLK“, `library` überstimmt. Die Kopie kommt in die gleiche Gruppe (Code und Name wie die
/// Quelle) und bekommt die nächste freie Nummer ab 101; danach lässt sie sich frei ändern.
pub fn copy_symbol(w: &mut Workspace, id: &str, library: Option<&str>) -> Result<SavedSymbol, String> {
    let id = id.trim();
    if let Some(l) = library {
        guard_library(w, l)?;
    }
    let principle = w.book.find(id).map(|s| w.book.principle_of(&s)).unwrap_or(false);
    let root = match library.map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => PathBuf::from(l),
        None if principle => company_library(),
        None => crate::base::symbols::own_electro_library(&company_dir()),
    };
    if !root.join("_index.txt").is_file() && same_path(&root, &crate::base::symbols::own_electro_library(&company_dir())) {
        msproject::elektrosymbols::create_electro_library(&company_dir()).map_err(|e| format!("Firmenbibliothek konnte nicht angelegt werden: {e}"))?;
    }
    ensure_library(&root)?;
    let mut spec = spec_of_source(w, id)?;
    spec.name = format!("{} (Kopie)", spec.name.trim());
    let (group, group_name) = group_of(w, id).filter(|(g, _)| valid_group(g)).unwrap_or_else(|| ("E".into(), "Eigene Symbole".into()));
    let (sector, _) = sector_of(&root)?;
    let group_name = read_groups(&root, &sector).into_iter().find(|g| g.0 == group).map(|g| g.1).unwrap_or(group_name);
    let new_id = write_symbol(w, &root, &group, &group_name, None, &spec)?;
    let lib_name = root.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let roles = w.book.roles_served_by(id);
    let mut message = format!("Symbol {id} ist als {new_id} „{}“ in {lib_name} kopiert.", spec.name);
    if !roles.is_empty() {
        message.push_str(&format!(" {id} ist Symbol der Rolle {}; umstellen mit Rechtsklick auf {new_id}.", roles.iter().map(|r| format!("«{}»", r.label)).collect::<Vec<_>>().join(", ")));
    }
    Ok(SavedSymbol { message, id: new_id, name: spec.name, library: root.display().to_string(), findings: vec![] })
}

/// Ein Symbol (meist die eben angelegte eigene Fassung) als Symbol dieser Rollen in den Firmenstandard eintragen: eine
/// neue Fassung des Standards, gilt sofort für Klemmen-Werkzeug, Feldabgang, Bauteile-Leiste, Vorlagen und KI.
pub fn use_for_roles(w: &mut Workspace, id: &str, keys: &[String]) -> Result<String, String> {
    let id = id.trim().to_uppercase();
    let sym = w.book.find(&id).ok_or_else(|| format!("Symbol «{id}» nicht gefunden."))?;
    let defs: Vec<&msproject::roles::RoleDef> = keys.iter().map(|k| msproject::roles::def(k.trim()).ok_or_else(|| format!("Rolle «{k}» gibt es nicht."))).collect::<Result<_, _>>()?;
    if defs.is_empty() {
        return Err("Keine Rolle gewählt.".into());
    }
    for d in &defs {
        if !msproject::roles::kind_fits(d, &sym) {
            return Err(format!("{id} passt nicht zur Rolle «{}»: Art {} statt {}.", d.label, sym.kind.trim(), d.kind));
        }
    }
    let mut std = msproject::standard::Standard::load(&company_dir()).unwrap_or_default();
    for d in &defs {
        std.symbol_roles.insert(d.key.to_string(), id.clone());
    }
    let labels = defs.iter().map(|d| format!("«{}»", d.label)).collect::<Vec<_>>().join(", ");
    w.std_save(std, &format!("Rolle {labels}: {id}"))?;
    Ok(format!("{id} ist jetzt Symbol der Rolle {labels}."))
}

// ------------------------------------------------------------------ Ändern und Löschen

/// Eingabe „Symbol ändern“: nur was gesetzt ist, ändert sich.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct EditInput {
    pub id: String,
    pub name: Option<String>,
    /// neue Gruppe (Code): das Symbol bekommt dann eine neue Kennung, die alte entfällt
    pub group: Option<String>,
    pub group_name: String,
    pub kind: Option<String>,
    pub pins: Option<Vec<PinInput>>,
    pub library: String,
    /// neue Zeichnung (Zeichenfläche); `None`: die Zeichnung bleibt, wie sie ist
    pub draw: Option<Vec<DrawShape>>,
    /// Artikelgruppe (`K3L-10`); leer: keine; `None`: bleibt
    pub typ: Option<String>,
    /// Textfelder; `None`: bleiben
    pub field_boxes: Option<Vec<DrawField>>,
}

fn library_of_edit(library: &str) -> Result<(PathBuf, String), String> {
    let root = target_library(Some(library).filter(|l| !l.is_empty()));
    if !root.join("_index.txt").is_file() {
        return Err(format!("Die Bibliothek {} gibt es nicht.", root.display()));
    }
    let (sector, _) = sector_of(&root)?;
    Ok((root, sector))
}

/// Ändert Name, Art, Anschlüsse und Gruppe eines Symbols der Firmenbibliothek; die Zeichnung bleibt, wie sie ist.
pub fn edit_symbol(w: &mut Workspace, input: &EditInput) -> Result<SavedSymbol, String> {
    let (root, sector, group, item, spec) = prepare_edit(w, input)?;
    let findings = check_spec(&spec, &standard_sizes());
    finish_edit(w, input, (root, sector, group, item), spec, findings)
}

/// Das geänderte Symbol: Bibliothek, Sektor, Gruppe, Nummer und Inhalt.
type Edited = (PathBuf, String, String, String, SymbolSpec);

fn prepare_edit(w: &mut Workspace, input: &EditInput) -> Result<Edited, String> {
    guard_library(w, &input.library)?;
    let (root, sector) = library_of_edit(&input.library)?;
    let id = input.id.trim();
    let (group, item) = split_id(&sector, id).ok_or_else(|| {
        format!("Symbol „{id}“ gehört nicht zum Sektor {sector} der Bibliothek: nur diese Symbole lassen sich ändern. Eine Kopie legt „Auswahl als Symbol speichern“ mit der Kennung als Vorlage an.")
    })?;
    let lib = Library::open(&root);
    let path = lib.find(id).ok_or_else(|| format!("Symbol {id} gibt es nicht in {}.", root.display()))?;
    let sym = SymbolFile::load(&path).map_err(|e| format!("Symbol {id} nicht lesbar: {e}"))?;
    let mut spec = spec_from_file(&sym);
    if let Some(n) = &input.name {
        if n.trim().is_empty() {
            return Err("Der Name darf nicht leer sein.".into());
        }
        spec.name = n.trim().to_string();
    }
    if let Some(k) = &input.kind {
        spec.kind = k.trim().to_string();
    }
    if let Some(d) = &input.draw {
        apply_draw(&mut spec, d)?;
    }
    if let Some(p) = &input.pins {
        apply_pins(&mut spec, p);
        let frame = spec.frame;
        spec.fit_frame(frame);
    }
    if let Some(t) = &input.typ {
        spec.typ = norm_typ(t);
    }
    if let Some(b) = &input.field_boxes {
        apply_fields(&mut spec, b)?;
    }
    Ok((root, sector, group, item, spec))
}

/// Prüft, was „Ändern“ speichern würde, ohne zu schreiben.
pub fn check_edit(w: &mut Workspace, input: &EditInput) -> Result<Vec<Finding>, String> {
    let (_, _, _, _, spec) = prepare_edit(w, input)?;
    Ok(check_spec(&spec, &standard_sizes()))
}

fn finish_edit(w: &mut Workspace, input: &EditInput, at: (PathBuf, String, String, String), spec: SymbolSpec, findings: Vec<Finding>) -> Result<SavedSymbol, String> {
    let (root, sector, group, item) = at;
    let id = input.id.trim();
    let new_group = input.group.as_deref().map(|g| g.trim().to_uppercase()).filter(|g| !g.is_empty() && *g != group);
    let gname = |code: &str| {
        read_groups(&root, &sector).into_iter().find(|g| g.0 == code).map(|g| g.1).unwrap_or_else(|| {
            if input.group_name.trim().is_empty() {
                "Eigene Symbole".to_string()
            } else {
                input.group_name.trim().to_string()
            }
        })
    };
    match new_group {
        None => {
            let n = gname(&group);
            let id2 = write_symbol(w, &root, &group, &n, Some(&item), &spec)?;
            Ok(SavedSymbol { message: format!("Symbol {id2} „{}“ geändert.", spec.name), id: id2, name: spec.name, library: root.display().to_string(), findings })
        }
        Some(g) => {
            if !valid_group(&g) {
                return Err(format!("Gruppe „{g}“: bis zu drei Grossbuchstaben oder Ziffern."));
            }
            let n = gname(&g);
            let id2 = write_symbol(w, &root, &g, &n, None, &spec)?;
            remove_files(w, &root, &sector, &group, &item)?;
            // die Namen der Anschlusspunkte folgen der neuen Kennung
            if let Some(dir) = root.parent() {
                let mut t = PortTable::load(dir);
                if let Some(v) = t.symbols.remove(id) {
                    t.symbols.insert(id2.clone(), v);
                    let _ = t.save(dir);
                }
            }
            Ok(SavedSymbol {
                message: format!("Symbol {id} ist jetzt {id2} „{}“ (Gruppe {g}). Geräte mit der alten Kennung bitte tauschen.", spec.name),
                id: id2,
                name: spec.name,
                library: root.display().to_string(),
                findings,
            })
        }
    }
}

fn remove_files(w: &mut Workspace, root: &Path, sector: &str, group: &str, item: &str) -> Result<(), String> {
    let gd = root.join(sector).join(group);
    let file = gd.join(format!("{item}.ews"));
    std::fs::remove_file(&file).map_err(|e| format!("Datei {} nicht löschbar: {e}", file.display()))?;
    let index = gd.join("_index.txt");
    let items: Vec<String> = msformat::symwrite::read_items(&gd).into_iter().filter(|i| i != item).collect();
    std::fs::write(&index, format!("SYMBOLS {}\n{}END\nEOF\n", items.len(), items.iter().map(|i| format!("item {i}\n")).collect::<String>()))
        .map_err(|e| format!("Verzeichnis {} nicht schreibbar: {e}", index.display()))?;
    refresh_library(w, root);
    Ok(())
}

/// Wie oft das Schema das Symbol benutzt (Geräte mit dieser Bibliotheks-Kennung).
fn used_in_project(w: &Workspace, id: &str) -> usize {
    w.session.as_ref().and_then(|s| s.project()).map(|p| p.symbols().filter(|r| r.get_str("sign").map(|v| v.trim() == id).unwrap_or(false)).count()).unwrap_or(0)
}

/// Wie viele Geräte im Projekt das Bibliothekssymbol `id` zeigen.
pub fn project_uses(w: &mut Workspace, id: &str) -> usize {
    devices_with(w, id).len()
}

/// Ein Gerät des Projekts mit einem Bibliothekssymbol («Im Projekt suchen» im Symbol-Explorer).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SymUse {
    pub page: i64,
    /// erstes Objekt des Geräts (Handle)
    pub sym: usize,
    /// Kennzeichen; leer bei Teilsymbolen
    pub tag: String,
}

/// Die Geräte des Projekts mit dem Bibliothekssymbol `id`, nach Blatt und Lage im Blatt.
pub fn project_devices(w: &mut Workspace, id: &str) -> Vec<SymUse> {
    devices_with(w, id).into_iter().map(|(page, sym, tag)| SymUse { page, sym, tag }).collect()
}

/// Geräte des Projekts, die das Bibliothekssymbol `id` benutzen: (Blatt, erstes Objekt), je Blatt von hinten nach vorn.
fn devices_using(w: &mut Workspace, id: &str) -> Vec<(i64, usize)> {
    let mut v: Vec<(i64, usize)> = devices_with(w, id).into_iter().map(|(p, f, _)| (p, f)).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    v
}

/// Geräte mit dem Bibliothekssymbol `id`: (Blatt, erstes Objekt, Kennzeichen), nach Blatt und Objekt.
fn devices_with(w: &mut Workspace, id: &str) -> Vec<(i64, usize, String)> {
    let pages = crate::out::all_pages(w);
    let Some(s) = w.session.as_mut() else { return vec![] };
    let mut out = Vec::new();
    for page in pages {
        if s.ensure_loaded(page).is_err() {
            continue;
        }
        let Some(m) = s.model(page) else { continue };
        let Some(p) = s.project() else { continue };
        let mut found: Vec<(usize, String)> =
            m.devices.iter().filter(|d| d.sym.and_then(|k| p.sym(k)).and_then(|r| r.get_str("sign")).is_some_and(|v| v.trim().eq_ignore_ascii_case(id.trim()))).map(|d| (d.first, d.tag())).collect();
        found.sort_by_key(|f| f.0);
        out.extend(found.into_iter().map(|(f, t)| (page, f, t)));
    }
    out
}

/// Stellt alle Geräte des Projekts mit dem Symbol `old` auf das Symbol `new` um (auch `old == new`: die Geräte
/// bekommen die geänderte Zeichnung). Kennzeichen, Texte, Kontakte und Leitungen bleiben (`Session::swap_symbol`);
/// ein Rückgängig-Schritt für alles.
pub fn replace_in_project(w: &mut Workspace, old: &str, new: &str) -> Result<String, String> {
    let (old, new) = (old.trim(), new.trim());
    if !w.is_open() {
        return Err("Kein Schema geöffnet.".into());
    }
    let info = w.book.find(new).ok_or_else(|| format!("Symbol „{new}“ ist in keiner Bibliothek."))?;
    let sym = w.book.symbol(&info.path).ok_or_else(|| format!("Symbol „{new}“ ist nicht lesbar."))?;
    let found = devices_using(w, old);
    if found.is_empty() {
        return Err(format!("Kein Gerät im Projekt benutzt {old}."));
    }
    w.checkpoint();
    let (mut done, mut failed) = (0usize, Vec::new());
    let mut pages = std::collections::BTreeSet::new();
    for (page, first) in &found {
        let r = w.session.as_mut().map(|s| s.swap_symbol(*page, *first, &sym)).unwrap_or_else(|| Err("Kein Schema geöffnet.".into()));
        match r {
            Ok(_) => {
                done += 1;
                pages.insert(*page);
            }
            Err(e) => failed.push(format!("Blatt {page}: {e}")),
        }
    }
    if done == 0 {
        w.rollback();
        return Err(format!("Kein Gerät liess sich umstellen. {}", failed.join("; ")));
    }
    for p in &pages {
        w.touch(*p);
    }
    w.selection.clear();
    let what = if old.eq_ignore_ascii_case(new) { format!("zeigen jetzt die geänderte Zeichnung von {new}") } else { format!("benutzen jetzt {new} statt {old}") };
    let mut msg = format!("{done} Geräte auf {} Blättern {what}.", pages.len());
    if !failed.is_empty() {
        msg.push_str(&format!(" Nicht umgestellt: {}.", failed.join("; ")));
    }
    Ok(msg)
}

/// Löscht ein Symbol der Firmenbibliothek. Benutzt das offene Schema es, wird abgelehnt (`force` überstimmt).
pub fn delete_symbol(w: &mut Workspace, id: &str, library: &str, force: bool) -> Result<String, String> {
    guard_library(w, library)?;
    let (root, sector) = library_of_edit(library)?;
    let id = id.trim();
    let (group, item) = split_id(&sector, id).ok_or_else(|| format!("Symbol „{id}“ gehört nicht zum Sektor {sector} der Bibliothek: nur diese Symbole lassen sich löschen."))?;
    if Library::open(&root).find(id).is_none() {
        return Err(format!("Symbol {id} gibt es nicht in {}.", root.display()));
    }
    let used = used_in_project(w, id);
    if used > 0 && !force {
        return Err(format!("Symbol {id} wird im offenen Schema benutzt ({used} Geräte). Erst die Geräte mit „Symbol tauschen“ umstellen."));
    }
    remove_files(w, &root, &sector, &group, &item)?;
    if let Some(dir) = root.parent() {
        let mut t = PortTable::load(dir);
        if t.symbols.remove(id).is_some() {
            let _ = t.save(dir);
        }
    }
    Ok(format!("Symbol {id} ist aus der Bibliothek gelöscht."))
}

pub use crate::edit::symbol_draw::*;

// ------------------------------------------------------------------ Befehl

/// `name:x:y,name:x:y` → Anschlüsse
fn parse_pins(s: &str) -> Result<Vec<PinInput>, String> {
    s.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            let v: Vec<&str> = p.split(':').collect();
            let num = |i: usize| {
                v.get(i)
                    .map(|t| t.trim().replace(',', "."))
                    .filter(|t| !t.is_empty())
                    .map(|t| crate::base::num::parse_f64(&t).ok_or_else(|| format!("Anschluss „{p}“: „{t}“ ist keine endliche Zahl.")))
                    .unwrap_or(Ok(0.0))
            };
            Ok(PinInput { name: v[0].trim().to_string(), x: num(1)?, y: num(2)?, src: None })
        })
        .collect()
}

/// `sym.edit` (Symbol-Editor). `arg`: `aktion=` …
/// * `liste` (Standard): `suche=<Wörter>`, `bibliothek=<Ordner.ewl>`
/// * `speichern`: die Auswahl (Gerät oder Formen) als neues Symbol; `name`, `gruppe` (Code, Standard `E`), `gruppenname`,
///   `art` (`MGer_B` …, leer = Grafik), `anschluesse=name:x:y,name:x:y`, `quelle=<Kennung>` (statt der Auswahl), `anker=oben|mitte`,
///   `felder=ja` (Textfelder anfügen), `bibliothek`
/// * `aendern`: `id`, dazu was sich ändert: `name`, `gruppe`, `art`, `anschluesse`
/// * `loeschen`: `id`, `trotzdem=ja` (auch wenn das Schema es benutzt)
/// * `kopieren`: `id`, Kopie in die Firmenbibliothek (Elektro oder Prinzip, `bibliothek` überstimmt)
/// * `ersetzen`: `id` (neues Symbol), `alt` (Symbol der Geräte, Standard = `id`): alle Geräte im Projekt umstellen
/// * `speichern` nimmt auch `vorlage=<Art>` (`geraet`, `hauptelement`, `schliesser` …) und `artikelgruppe`
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let act = get(&args, &["aktion", "action"]).unwrap_or("liste").to_lowercase();
    let lib = get(&args, &["bibliothek", "library"]).unwrap_or("").to_string();
    let text = |keys: &[&str]| get(&args, keys).map(str::to_string);
    let r: Result<String, String> = (|| {
        guard_library(w, &lib)?;
        match act.as_str() {
            "liste" | "suche" => {
                let o = overview(w, Some(&lib).filter(|l| !l.is_empty()).map(String::as_str), get(&args, &["suche", "q"]).unwrap_or(""), true);
                let names: Vec<String> = o.symbols.iter().take(6).map(|s| format!("{} {}", s.id, s.name)).collect();
                Ok(format!(
                    "Bibliothek {}: {} Symbole{}{}. {}",
                    o.library,
                    o.total,
                    if names.is_empty() { String::new() } else { format!(": {}", names.join("; ")) },
                    if o.total > 6 { " …" } else { "" },
                    o.selection.text
                ))
            }
            "speichern" | "neu" => {
                let pins = text(&["anschluesse", "pins"]).map(|p| parse_pins(&p)).transpose()?;
                let input = SaveInput {
                    name: text(&["name"]).unwrap_or_default(),
                    group: text(&["gruppe", "group"]).unwrap_or_default(),
                    group_name: text(&["gruppenname"]).unwrap_or_default(),
                    kind: text(&["art", "kind"]),
                    pins,
                    source: text(&["quelle", "source"]).unwrap_or_default(),
                    anchor: text(&["anker", "anchor"]).unwrap_or_default(),
                    fields: get(&args, &["felder", "fields"]).map(yes).unwrap_or(false),
                    library: lib.clone(),
                    draw: None,
                    template: text(&["vorlage", "template"]).unwrap_or_default(),
                    typ: text(&["artikelgruppe", "typ"]),
                    field_boxes: None,
                };
                save_selection(w, &input).map(|s| s.message)
            }
            "aendern" => {
                let pins = text(&["anschluesse", "pins"]).map(|p| parse_pins(&p)).transpose()?;
                let input = EditInput {
                    id: text(&["id", "kennung"]).unwrap_or_default(),
                    name: text(&["name"]),
                    group: text(&["gruppe", "group"]),
                    group_name: text(&["gruppenname"]).unwrap_or_default(),
                    kind: text(&["art", "kind"]),
                    pins,
                    library: lib.clone(),
                    draw: None,
                    typ: text(&["artikelgruppe", "typ"]),
                    field_boxes: None,
                };
                edit_symbol(w, &input).map(|s| s.message)
            }
            "ersetzen" => {
                let new = get(&args, &["id", "kennung", "neu"]).unwrap_or("");
                replace_in_project(w, get(&args, &["alt", "old"]).unwrap_or(new), new)
            }
            "kopieren" => copy_symbol(w, get(&args, &["id", "kennung"]).unwrap_or(""), Some(&lib).filter(|l| !l.is_empty()).map(String::as_str)).map(|s| s.message),
            "loeschen" | "löschen" => delete_symbol(w, get(&args, &["id", "kennung"]).unwrap_or(""), &lib, get(&args, &["trotzdem", "force"]).map(yes).unwrap_or(false)),
            o => Err(format!("Unbekannte Aktion „{o}“ (liste, speichern, aendern, kopieren, ersetzen, loeschen).")),
        }
    })();
    match r {
        Ok(m) => out(w, true, m),
        Err(e) => out(w, false, e),
    }
}
