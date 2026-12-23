//! Explicit read-only drawing inspection. Never infer project membership from a directory name.
use super::{io, Input, ProjectDraft};
use serde_json::{json, Value};
use std::path::Path;

fn check_legacy(path: &Path) -> Result<(), String> {
    let mut stack = vec![path.to_owned()];
    while let Some(item) = stack.pop() {
        if item.canonicalize().map_err(io)? != item {
            return Err("Externe Zeichnungsverknüpfung.".into());
        }
        if item.is_dir() {
            for entry in std::fs::read_dir(&item).map_err(io)? {
                stack.push(entry.map_err(io)?.path());
            }
        } else {
            kxscript::host::open_input(&item).map_err(io)?;
        }
    }
    Ok(())
}

impl ProjectDraft {
    pub fn inspect_drawing(file: &Path) -> Result<Value, String> {
        if file.symlink_metadata().map_err(io)?.is_symlink() {
            return Err("Verknüpfung statt Zeichnung.".into());
        }
        let path = file.canonicalize().map_err(io)?;
        let owner = kxproject::unique_project(&path).map_err(|e| e.to_string())?;
        let membership = owner.as_ref().map(|m| json!({"id":m.schematic.as_u32(),"project":m.file}));
        let (format, sheets, notes) = if path.extension().is_some_and(|v| v.eq_ignore_ascii_case("kxs")) {
            if let Some(m) = &owner {
                Self::open(&m.file)?;
            }
            let input = Input::read(&path, owner.is_none())?;
            let native = kxadapter::native::open_kxs(&path, None)?;
            input.check()?;
            ("KXS", native.folder.data.project.sheets.len(), vec![])
        } else {
            let registry = kxadapter::Registry::standard();
            let adapter = registry.find(&path).ok_or("Format unbekannt.")?;
            check_legacy(&path)?;
            let drawing = adapter.read(&path)?;
            ("EWF", drawing.sheets.len(), drawing.report.notes)
        };
        Ok(json!({"version":1,"format":format,"sheets":sheets,"standalone":owner.is_none(),"membership":membership,"notes":notes,"readOnly":true}))
    }
}
