//! The form editor: a form file (`.ewp`) opened like a sheet, its parts free to draw with every tool. Here: a new form
//! from a preset, data fields by their key, the path grid, a frame from a DXF or SVG drawing and the list areas kept
//! next to the form. Each change of the drawing is one undo step; saving writes the form locked again.

use crate::pages::PageOut;
use crate::workspace::Workspace;
use kxmodel::form::required::missing;
use kxmodel::form::FieldKey;
use kxsdk::standard::forms::{build_preset, preset_file_name, AreaFor, FormExtras, Preset};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A data field the editor offers: its key as the form keeps it, its name and the group it is listed in.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct FieldChoice {
    pub code: String,
    pub label: String,
    pub group: String,
}

/// The open form, as the editor shows it.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct FormState {
    /// a form file is open
    pub open: bool,
    pub path: String,
    pub first: i64,
    pub count: i64,
    /// the fields of ISO 7200 its title block lacks
    pub missing: Vec<String>,
    pub list_areas: Vec<AreaFor>,
    /// the lists an area can be for: id and name
    pub lists: Vec<(String, String)>,
}

const NOT_A_FORM: &str = "Kein Formular offen: eine Formulardatei (.ewp) öffnen oder mit «Neues Formular» anlegen.";

/// The data fields a form can show: those of the sheet and the book, and the values of the field catalog a sheet
/// reaches (its plant, place, document and project).
pub fn form_fields() -> Vec<FieldChoice> {
    let c = |key: FieldKey, label: &str, group: &str| FieldChoice { code: key.code(), label: label.into(), group: group.into() };
    let mut out = vec![
        c(FieldKey::SheetNumber, "Blattnummer", "Blatt"),
        c(FieldKey::SheetPrevious, "Vorheriges Blatt", "Blatt"),
        c(FieldKey::SheetNext, "Nächstes Blatt", "Blatt"),
        c(FieldKey::SheetLast, "Letztes Blatt", "Blatt"),
        c(FieldKey::SheetTitle(0), "Blatttitel", "Blatt"),
        c(FieldKey::SheetTitle(1), "Blatttitel, Zeile 2", "Blatt"),
        c(FieldKey::Plant, "Anlage (=)", "Blatt"),
        c(FieldKey::Place, "Ort (+)", "Blatt"),
        c(FieldKey::RevisionIndex, "Revisionsindex", "Blatt"),
        c(FieldKey::Created("dd.MM.yyyy".into()), "Erstellt am", "Blatt"),
        c(FieldKey::Modified("dd.MM.yyyy".into()), "Geändert am", "Blatt"),
        c(FieldKey::PathLabel, "Pfad (Blatt.Pfad)", "Blatt"),
        c(FieldKey::Free, "Freies Feld (von Hand)", "Blatt"),
    ];
    out.extend((0..3).map(|n| c(FieldKey::Project(n), &format!("Projekttext {}", n + 1), "Projekt")));
    out.extend(data_fields().into_iter().map(|(path, label)| FieldChoice { code: format!("kx:{path}"), label, group: "Daten".into() }));
    out
}

/// The paths of the field catalog a data field of a sheet can show, with their names: the sheet's own facts, and the
/// values of its plant, place, document and project, two relations deep.
fn data_fields() -> Vec<(String, String)> {
    use kxproject::fields::{catalog, Subject};
    let cat = catalog();
    let mut out: Vec<(String, String)> = ["number", "title", "revision", "created"].iter().filter_map(|k| cat.field(Subject::Sheet, k).map(|f| (k.to_string(), f.label.to_string()))).collect();
    fn walk(cat: &kxproject::fields::Catalog, at: Subject, path: &str, label: &str, depth: usize, out: &mut Vec<(String, String)>) {
        for f in cat.fields_of(at) {
            out.push((format!("{path}.{}", f.key), format!("{label}: {}", f.label)));
        }
        if depth == 0 {
            return;
        }
        for r in cat.relations_of(at).filter(|r| !r.many) {
            walk(cat, r.to, &format!("{path}.{}", r.key), &format!("{label}, {}", r.label), depth - 1, out);
        }
    }
    for r in cat.relations_of(Subject::Sheet).filter(|r| !r.many && ["plant", "location", "document", "project"].contains(&r.key)) {
        walk(cat, r.to, r.key, r.label, 2, &mut out);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

impl Workspace {
    /// The open form file, if one is open.
    fn form_path(&self) -> Option<PathBuf> {
        self.doc.session.as_ref()?.form_path()
    }

    /// The open form as the editor shows it; `open` false when no form file is open.
    pub fn form_state(&self) -> FormState {
        let (Some(path), Some(s)) = (self.form_path(), self.doc.session.as_ref()) else { return FormState::default() };
        let lists = kxdocs::lists::list_kinds().into_iter().map(|k| (k.id.to_string(), k.title.to_string())).collect();
        let Some(doc) = s.form_doc(0) else { return FormState::default() };
        let h = doc.header();
        let m = kxewf::model::sheet(&doc);
        let form = kxmodel::form::layout::Form::of("", &m);
        FormState {
            open: true,
            path: path.to_string_lossy().into(),
            first: h.first_path(),
            count: form.zones.count,
            missing: missing(&form).into_iter().map(|f| f.label().to_string()).collect(),
            list_areas: FormExtras::load(&path).map(|e| e.list_areas).unwrap_or_default(),
            lists,
        }
    }

    /// A new form from `preset` in the folder of the forms (or `dir`); gives its path. A file of that name is kept.
    pub fn form_new(&self, preset: Preset, dir: Option<&Path>) -> Result<PathBuf, String> {
        let dir = dir
            .map(Path::to_path_buf)
            .or_else(crate::base::settings::forms_dir)
            .or_else(|| crate::base::symbols::library_paths().first().and_then(|l| l.parent().map(|p| p.join("Formulare"))))
            .ok_or("Kein Ordner für Formulare eingestellt.")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(preset_file_name(&preset));
        if path.exists() {
            return Err(format!("Das Formular «{}» gibt es schon.", path.file_name().unwrap_or_default().to_string_lossy()));
        }
        std::fs::write(&path, build_preset(&preset).to_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    /// Puts a data field showing `code` where the field tool clicked, in text size `size`, as one undo step.
    pub fn form_add_field(&mut self, code: &str, size: f64) -> Result<PageOut, String> {
        self.form_path().ok_or(NOT_A_FORM)?;
        let Some((page, at)) = self.tool.text_at else { return Err("Erst mit «Feld setzen» eine Stelle im Formular wählen.".into()) };
        let key = FieldKey::parse(code);
        if matches!(key, FieldKey::Other(_)) {
            return Err(format!("«{code}» ist kein Feld, das ein Formular zeigen kann."));
        }
        let size = if (4.0..=72.0).contains(&size) { size } else { 12.0 };
        let code = key.code();
        let width = (size * 8.0).max(60.0);
        let r = self.page_op("Feld gesetzt.".into(), move |s| {
            s.add_field(page, &code, [at[0], at[1], at[0] + width, at[1] + size.ceil()], size).map(|_| ()).ok_or_else(|| std::io::Error::other("Das Formular ist nicht geladen."))
        })?;
        self.tool.text_at = None;
        Ok(r)
    }

    /// Lays out `count` paths numbered from `first` over the frame of the open form, as one undo step.
    pub fn form_set_paths(&mut self, first: i64, count: i64) -> Result<PageOut, String> {
        self.form_path().ok_or(NOT_A_FORM)?;
        let mut strip = true;
        let r = self.page_op(format!("{count} Pfade ab {first}."), |s| {
            strip = s.set_path_grid(0, first, count)?.strip;
            Ok(())
        })?;
        Ok(if strip { r } else { PageOut { message: format!("{} Keine Pfadleiste gefunden: nur die Einteilung geändert.", r.message), ..r } })
    }

    /// Draws the frame of the DXF or SVG drawing `file` into the open form, in its units, as one undo step.
    pub fn form_import_frame(&mut self, file: &Path) -> Result<PageOut, String> {
        self.form_path().ok_or(NOT_A_FORM)?;
        let bytes = std::fs::read(file).map_err(|e| format!("{} nicht lesbar: {e}", file.display()))?;
        let ext = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let drawing = match ext.as_str() {
            "dxf" => kxewf::drawimport::read_dxf(&bytes)?,
            "svg" => kxewf::drawimport::read_svg(&bytes)?,
            _ => return Err("Rahmen als DXF oder SVG wählen.".into()),
        };
        if drawing.prims.is_empty() {
            return Err("Die Zeichnung enthält nichts, was sich übernehmen lässt.".into());
        }
        let mut n = 0;
        let r = self.page_op(String::new(), |s| {
            n = s.import_frame(0, &drawing);
            Ok(())
        })?;
        let skipped = if drawing.skipped > 0 { format!(", {} nicht übernommen (Schraffuren, Bemassungen, Bilder)", drawing.skipped) } else { String::new() };
        Ok(PageOut { message: format!("Rahmen eingelesen: {n} Teile{skipped}."), ..r })
    }

    /// The list areas of the open form, kept next to it; the lists of a project lay out in them.
    pub fn form_set_list_areas(&mut self, areas: Vec<AreaFor>) -> Result<String, String> {
        let path = self.form_path().ok_or(NOT_A_FORM)?;
        let n = areas.len();
        FormExtras { list_areas: areas }.save(&path)?;
        Ok(match n {
            0 => "Keine eigenen Listenflächen: Listen nehmen die Fläche aus dem Rahmen.".into(),
            1 => "1 Listenfläche gespeichert.".into(),
            n => format!("{n} Listenflächen gespeichert."),
        })
    }
}
