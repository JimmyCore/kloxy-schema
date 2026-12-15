//! Sheet templates and EWF: a page of an EWF project, or a template page file (`.ewd`), read as a kloxy sheet template.

use super::to_ewf::write_drawing;
use super::{capture, form_rec, macro_register};
use crate::Report;
use kxewf::session::Session;
use kxkxp::template::SheetTemplate;
use kxmodel::{ElementId, FormKind};
use std::path::{Path, PathBuf};

/// Page `page` of `s` as a sheet template: its form, everything drawn on it, its title and the kind the person chose.
/// A page file of its own (a template page, no project) has no register: its devices are read off the sheet.
pub fn template_of(s: &mut Session, page: i64) -> Result<SheetTemplate, String> {
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    let m = s.model(page).ok_or_else(|| format!("Das Blatt {page} gibt es nicht."))?;
    let ids: Vec<ElementId> = m.order.iter().copied().filter(|id| !m.form.contains(id)).collect();
    let mut drawing = capture(s, page, &ids).ok_or_else(|| format!("Das Blatt {page} lässt sich nicht lesen."))?;
    if s.project().is_none() {
        let (devices, cables, placements) = macro_register(&m, &drawing);
        drawing.devices = devices;
        drawing.cables = cables;
        drawing.placements = placements;
    }
    let form = s.doc(page).and_then(|doc| form_rec(&m, doc, &m.header.format));
    let from_field = || m.form_items.iter().find_map(|f| matches!(&f.kind, FormKind::Field(k) if kxewf::model::is_title_field(k)).then(|| f.text.clone()).flatten());
    let title = s.page_settings(page).map(|p| p.title).filter(|t| !t.trim().is_empty()).or_else(from_field).unwrap_or_default();
    let kind = s.sheet_kind_override.get(&page).map(|k| kxkxp::map::sheet_kind_rec(*k));
    Ok(SheetTemplate { title: title.trim().to_string(), kind, form, drawing, ..Default::default() })
}

/// A template page file (`.ewd`) as a sheet template.
pub fn template_from_ewd(path: &Path) -> Result<SheetTemplate, String> {
    let mut s = Session::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let page = *s.page_nums().first().ok_or("Die Schemavorlage hat kein Blatt.")?;
    template_of(&mut s, page)
}

/// Sheet `number` of the EWF project folder `src` (the first sheet without a number), or the template page file `src`, as
/// a sheet template: what "insert a sheet from another schematic" takes to a project of either format.
pub fn template_from_sheet(src: &Path, number: Option<i64>) -> Result<SheetTemplate, String> {
    if !src.is_dir() {
        return template_from_ewd(src);
    }
    let mut s = Session::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let page = number.or_else(|| s.page_nums().first().copied()).ok_or("Das Quellprojekt hat kein Blatt.")?;
    template_of(&mut s, page)
}

/// The first 256 bytes of a main file and its sections, empty: a project with no sheet, to put one sheet on.
fn blank_main() -> Vec<u8> {
    let mut out = b"\0\0\x01\0xProv100STRE\nkloxy.ai\n".to_vec();
    out.resize(256, 0);
    let sections = ["PAGES", "TYPES", "KENNZEICHEN", "SYMBOLS", "KLEMMEN", "CONNECT", "CABINET"];
    let mut text = String::from(
        "HEADER\ncreate 2000-01-01\nmodify 2000-01-01\noption snap grid lines trace color frame memos\nhide\nnorm DIN 40719-2\nbmk bks_pre_anl_upr_din\npages 999\ntxt -\ntx1 -\ntx2 -\nEND\n",
    );
    for name in sections {
        text.push_str(&format!("{name} 0\nEND\n"));
    }
    text.push_str("EOF\n");
    out.extend_from_slice(text.as_bytes());
    out
}

/// A folder for the throwaway project of an export, removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("kloxy-vorlage-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(dir.join("leer.ewf")).map_err(|e| format!("Der Arbeitsordner liess sich nicht anlegen: {e}"))?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The sheet template as a MacSchema template page (`.ewd`) at `path`: its form, its title and what is drawn on it.
/// `fallback_form` is the bytes of an EWF form for a template without one. The sheet kind has no place in EWF; a table,
/// a loose device text and an element without a type are not carried over. The report says what was left out.
pub fn template_to_ewd(t: &SheetTemplate, fallback_form: Option<&[u8]>, path: &Path) -> Result<Report, String> {
    let form: Vec<u8> = match (&t.form, fallback_form) {
        (Some(f), _) if f.format == "ewf" => f.body.chars().map(|c| c as u8).collect(),
        (Some(f), _) => return Err(format!("Das Formular «{}» ist im Format «{}», das EWF nicht liest.", f.name, f.format)),
        (None, Some(bytes)) => bytes.to_vec(),
        (None, None) => return Err("Die Schemavorlage hat kein Formular und es gibt kein Firmenformular.".into()),
    };
    let scratch = Scratch::new()?;
    let (blank, form_file, project) = (scratch.0.join("leer.ewf"), scratch.0.join("Formular.ewd"), scratch.0.join("Vorlage.ewf"));
    std::fs::write(blank.join("main.ewm"), blank_main()).map_err(|e| e.to_string())?;
    std::fs::write(&form_file, &form).map_err(|e| e.to_string())?;
    let mut s = Session::new_project(&blank, &project, &form_file, 1, t.title.trim()).map_err(|e| format!("Das Formular ist nicht lesbar: {e}"))?;
    for i in 0..3 {
        s.set_project_header(i, "").map_err(|e| e.to_string())?;
    }
    let (s, written) = write_drawing(s, 1, &t.drawing)?;
    s.save_page_as_template(1, path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut notes: Vec<String> = written.lost.0.iter().map(|(what, n)| format!("{n} × {what}: nicht übernommen")).collect();
    if t.kind.is_some() {
        notes.push("Die Blattart gibt es in EWF nicht: nicht übernommen".to_string());
    }
    if written.devices > 0 {
        notes.push("EWF setzt den Rahmen jeder Gerätegruppe und die Breite der Textrahmen beim Setzen neu.".to_string());
    }
    Ok(Report { sheets: 1, elements: written.elements, devices: written.devices, symbols: written.symbols, potentials: 0, notes })
}
