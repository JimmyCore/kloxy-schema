//! Form files (`.ewp`) as one sheet of the KXS format, to be edited like a sheet: every part free (lines, shapes, texts,
//! and the fields and logo of the form as form items without a part), written back locked. What did not change keeps
//! the bytes of the file.

use super::to_ewf::write_form_items;
use crate::Converted;
use kxewf::doc::Doc;
use kxewf::session::Session;
use kxkxp::file::{self, Item, SheetFile};
use kxmodel::ElementId;
use std::collections::HashMap;
use std::path::Path;

/// The sheet of a form definition a project keeps (its EWF form file) as the model reads it; refused with a message
/// when the form is no EWF form or cannot be read.
pub fn form_sheet(def: &kxmodel::edit::FormDef) -> Result<kxmodel::Sheet, String> {
    let bytes = def.body.ewf().ok_or_else(|| format!("Das Formular «{}» ist kein EWF-Formular.", def.name))?;
    let doc = kxewf::doc::Doc::parse(bytes).map_err(|e| format!("Das Formular «{}» ist nicht lesbar: {e}", def.name))?;
    Ok(kxewf::model::sheet(&doc))
}

/// The form for new sheets, read from its file (`.ewp`): the project keeps the file as the form's definition.
pub fn form_def(path: &Path) -> Result<std::sync::Arc<kxmodel::edit::FormDef>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Das Formular {} lässt sich nicht lesen: {e}", path.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(std::sync::Arc::new(kxmodel::edit::FormDef { name, body: kxmodel::edit::SymbolBody::Ewf(bytes) }))
}

/// A form file read for editing: its sheet and the bytes it was read from.
#[derive(Clone, Debug)]
pub struct FormRead {
    pub converted: Converted,
    pub original: Vec<u8>,
}

impl FormRead {
    /// The sheet of the form as it was read.
    pub fn sheet(&self) -> Option<&SheetFile> {
        self.converted.sheets.first()
    }
}

/// Reads the form file `path` as one sheet of the KXS format.
pub fn read_form(path: &Path) -> Result<FormRead, String> {
    let original = std::fs::read(path).map_err(|e| format!("Das Formular {} lässt sich nicht lesen: {e}", path.display()))?;
    let mut s = Session::open(path).map_err(|e| format!("Das Formular {} lässt sich nicht öffnen: {e}", path.display()))?;
    let mut converted = super::to_kloxy(&mut s);
    let page = s.page_nums().first().copied().ok_or("Das Formular hat kein Blatt.")?;
    let doc = s.doc(page).ok_or("Das Formular ist nicht geladen.")?.clone();
    let looks = s.appearances(page);
    let sheet = converted.sheets.first_mut().ok_or("Das Formular hat kein Blatt.")?;
    // a free field or logo has no type on a sheet: here it is the form's
    for item in sheet.items.iter_mut() {
        let Item::Other { id } = *item else { continue };
        let e = ElementId::from_u32(id);
        let Some(o) = doc.obj(e) else { continue };
        let kind = o.raw_kind();
        let outline = o.bbox();
        *item = match kxewf::style::base_kind(&kind) {
            "Feld" => {
                let key = o.raw_get("kind").unwrap_or_default().trim().to_string();
                let look = looks.get(&e).and_then(|a| a.text.as_ref()).map(|t| super::look_of(Some(t), t.size, t.bold, &t.font, t.align));
                Item::Form { id, form: file::FormKind::Field(key), part: None, text: None, outline, look }
            }
            "Logo" => Item::Form { id, form: file::FormKind::Logo, part: None, text: None, outline, look: None },
            _ => continue,
        };
    }
    if !sheet.items.iter().any(|i| matches!(i, Item::Other { .. })) {
        converted.report.notes.retain(|n| !n.contains("ohne Typ"));
    }
    Ok(FormRead { converted, original })
}

/// Writes the form sheet `now` to `path`, every part locked. Unchanged since it was read, the file gets the bytes it was
/// read from; else the parts kept from the file are written as the file had them, the new and changed ones as the
/// format writes them. Gives what could not be written.
pub fn write_form(path: &Path, read: &FormRead, now: &SheetFile) -> Result<Vec<String>, String> {
    let then = read.sheet().ok_or("Das Formular hat kein Blatt.")?;
    if then == now {
        std::fs::write(path, &read.original).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok(Vec::new());
    }
    let file = Doc::parse(&read.original).map_err(|e| format!("Das Formular ist nicht lesbar: {e}"))?;
    let before: HashMap<u32, &Item> = then.items.iter().map(|i| (i.id(), i)).collect();
    let items: HashMap<u32, &Item> = now.items.iter().map(|i| (i.id(), i)).collect();
    let order: Vec<&Item> = now.head.order.iter().filter_map(|id| items.get(id).copied()).collect();
    let kept = |i: &Item| before.get(&i.id()).is_some_and(|b| *b == i) && file.obj(ElementId::from_u32(i.id())).is_some();
    let changed: Vec<&Item> = order.iter().copied().filter(|i| !kept(i)).collect();
    // the header of the file with the path grid of the sheet, and no parts
    let mut base = file.clone();
    base.objects.clear();
    base.set_header("paths", &now.head.header.paths.iter().map(|v| kxewf::num::fmt_num(*v)).collect::<Vec<_>>().join(" "));
    let (made, notes) = if changed.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        let scratch =
            std::env::temp_dir().join(format!("kloxy-formular-{}-{}.ewp", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        std::fs::write(&scratch, base.to_bytes()).map_err(|e| format!("{}: {e}", scratch.display()))?;
        let written = Session::open(&scratch).map_err(|e| format!("Das Formular lässt sich nicht schreiben: {e}")).and_then(|s| {
            let page = s.page_nums().first().copied().ok_or_else(|| "Das Formular hat kein Blatt.".to_string())?;
            let super::to_ewf::FormItems { s, made, notes } = write_form_items(s, &read.converted.data, page, &changed)?;
            let doc = s.doc(page).ok_or("Das Formular ist nicht geladen.")?;
            let made: Vec<Vec<kxewf::doc::Obj>> = made.iter().map(|ids| ids.iter().filter_map(|id| doc.obj(*id).cloned()).collect()).collect();
            Ok((made, notes))
        });
        let _ = std::fs::remove_file(&scratch);
        written?
    };
    let mut made = made.into_iter();
    let mut out = base;
    for item in order {
        if kept(item) {
            out.objects.extend(file.obj(ElementId::from_u32(item.id())).cloned());
        } else {
            out.objects.extend(made.next().unwrap_or_default());
        }
    }
    let out = kxewf::session::formedit::locked(&out);
    std::fs::write(path, out.to_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(notes)
}

/// A form file open as a KXS project of one sheet, in a working folder of its own.
pub struct FormOpen {
    pub project: kxkxp::store::Project,
    /// the working folder of the project
    pub kxs: std::path::PathBuf,
    pub read: FormRead,
}

/// Opens the form file `path` as a KXS project of one sheet, in a new working folder next to the other temporary files.
pub fn open_form(path: &Path, lookup: Option<kxewf::session::SymbolLookupFn>) -> Result<FormOpen, String> {
    let read = read_form(path)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Formular".into());
    let kxs = std::env::temp_dir().join("kloxy-formulare").join(format!("{name}-{}-{stamp}.kxs", std::process::id()));
    std::fs::create_dir_all(kxs.parent().unwrap_or(&kxs)).map_err(|e| format!("{}: {e}", kxs.display()))?;
    let mut folder = kxkxp::Folder::create(&kxs, read.converted.data.clone());
    for sheet in &read.converted.sheets {
        folder.put_sheet(sheet.clone());
    }
    folder.save().map_err(|e| format!("Das Formular liess sich nicht öffnen: {e}"))?;
    let project = super::open_kxs(&kxs, lookup)?;
    Ok(FormOpen { project, kxs, read })
}

/// Writes the sheet of `project`, a form opened with [`open_form`], into the form file `path`. Gives what could not
/// be written.
pub fn save_form(project: &kxkxp::store::Project, read: &FormRead, path: &Path) -> Result<Vec<String>, String> {
    let id = read.sheet().map(|s| s.head.id).ok_or("Das Formular hat kein Blatt.")?;
    let now = project.folder.loaded(id).cloned().or_else(|| project.folder.stored(id)).ok_or("Das Formular hat kein Blatt.")?;
    write_form(path, read, &now)
}
