//! Canonical text of the files and safe writing: the same data gives the same bytes (keys in the order of the types,
//! numbers rounded to 0.0001 and written the shortest way), a file is replaced only when its text changed, and always
//! through a temporary file, so a crash leaves the old or the new file, never half of one.

use crate::file::{DeviceRec, FormRec, PlacementRec, PotentialRec, ProjectData, ProjectFile, SheetFile, SheetHead, SymbolRec, FORMAT, VERSION};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::Path;

/// Why a project could not be read. The text is German, for the user.
#[derive(Debug)]
pub enum ReadError {
    Io(String, std::io::Error),
    /// file, line (from 1), what is wrong
    Bad(String, usize, String),
    NotKloxy(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Io(file, e) => write!(f, "{file} lässt sich nicht lesen: {e}"),
            ReadError::Bad(file, line, what) => write!(f, "{file}, Zeile {line}: {what}"),
            ReadError::NotKloxy(what) => write!(f, "Kein kloxy-Schema: {what}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// One value as one line of canonical JSON, without the line end.
pub fn canonical<T: Serialize>(value: &T) -> String {
    let text = serde_json::to_string(value).expect("the file types always serialize");
    canonical_numbers(&text)
}

/// Rows as JSON Lines: one canonical line each, every line ending in `\n`.
pub fn lines<T: Serialize>(rows: &[T]) -> String {
    let mut out = String::new();
    for r in rows {
        out.push_str(&canonical(r));
        out.push('\n');
    }
    out
}

/// Reads JSON Lines; empty lines are skipped.
pub fn parse_lines<T: DeserializeOwned>(file: &str, text: &str) -> Result<Vec<T>, ReadError> {
    text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(n, l)| serde_json::from_str(l).map_err(|e| ReadError::Bad(file.to_string(), n + 1, e.to_string()))).collect()
}

/// Rewrites the numbers with a fraction or an exponent: rounded to 0.0001, `-0` as `0`, the shortest form. Whole
/// numbers and everything inside strings stay as they are.
fn canonical_numbers(json: &str) -> String {
    let b = json.as_bytes();
    let mut out = String::with_capacity(json.len());
    let (mut i, mut in_str, mut from) = (0, false, 0);
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        if c == b'-' || c.is_ascii_digit() {
            let start = i;
            while i < b.len() && matches!(b[i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                i += 1;
            }
            let token = &json[start..i];
            if token.contains(['.', 'e', 'E']) {
                if let Ok(x) = token.parse::<f64>() {
                    out.push_str(&json[from..start]);
                    out.push_str(&number(x));
                    from = i;
                }
            }
            continue;
        }
        i += 1;
    }
    out.push_str(&json[from..]);
    out
}

/// A number as written: rounded to 0.0001, without `-0`.
pub fn number(x: f64) -> String {
    let r = (x * 10_000.0).round() / 10_000.0;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

/// The text of a sheet file: the head, then the elements sorted by id.
pub fn sheet_text(sheet: &SheetFile) -> String {
    let mut items: Vec<&crate::file::Item> = sheet.items.iter().collect();
    items.sort_by_key(|i| i.id());
    let mut out = canonical(&sheet.head);
    out.push('\n');
    for i in items {
        out.push_str(&canonical(i));
        out.push('\n');
    }
    out
}

/// Reads a sheet file.
pub fn read_sheet(file: &str, text: &str) -> Result<SheetFile, ReadError> {
    let mut rows = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
    let (n, first) = rows.next().ok_or_else(|| ReadError::Bad(file.to_string(), 1, "Die Datei ist leer.".into()))?;
    let head: SheetHead = serde_json::from_str(first).map_err(|e| ReadError::Bad(file.to_string(), n + 1, e.to_string()))?;
    let items = rows.map(|(n, l)| serde_json::from_str(l).map_err(|e| ReadError::Bad(file.to_string(), n + 1, e.to_string()))).collect::<Result<Vec<_>, _>>()?;
    Ok(SheetFile { head, items })
}

/// File names of the project-wide files.
pub const PROJECT: &str = "project.json";
pub const DEVICES: &str = "devices.jsonl";
pub const PLACEMENTS: &str = "placements.jsonl";
pub const POTENTIALS: &str = "potentials.jsonl";
pub const SYMBOLS: &str = "symbols.jsonl";
pub const FORMS: &str = "forms.jsonl";
pub const SHEETS: &str = "sheets";

/// File of a sheet in the folder, by its number.
pub fn sheet_file(number: i64) -> String {
    format!("{SHEETS}/{number}.jsonl")
}

/// The texts of the project-wide files, rows sorted by id (symbols and forms by name).
pub fn project_texts(data: &ProjectData) -> Vec<(&'static str, String)> {
    let mut devices = data.devices.clone();
    devices.sort_by_key(|d| d.id);
    let mut placements = data.placements.clone();
    placements.sort_by_key(|p| p.id);
    let mut potentials = data.potentials.clone();
    potentials.sort_by_key(|p| p.id);
    let mut symbols = data.symbols.clone();
    symbols.sort_by(|a, b| a.name.cmp(&b.name).then(a.library.cmp(&b.library)));
    let mut forms = data.forms.clone();
    forms.sort_by(|a, b| a.name.cmp(&b.name));
    vec![
        (PROJECT, format!("{}\n", canonical(&data.project))),
        (DEVICES, lines(&devices)),
        (PLACEMENTS, lines(&placements)),
        (POTENTIALS, lines(&potentials)),
        (SYMBOLS, lines(&symbols)),
        (FORMS, lines(&forms)),
    ]
}

fn read_text(dir: &Path, name: &str) -> Result<String, ReadError> {
    std::fs::read_to_string(dir.join(name)).map_err(|e| ReadError::Io(name.to_string(), e))
}

/// A project-wide file that may be missing (no devices yet).
fn read_rows<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<Vec<T>, ReadError> {
    match std::fs::read_to_string(dir.join(name)) {
        Ok(t) => parse_lines(name, &t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(ReadError::Io(name.to_string(), e)),
    }
}

/// Reads the project-wide files of a folder (the sheets load on demand).
pub fn read_project(dir: &Path) -> Result<ProjectData, ReadError> {
    let text = read_text(dir, PROJECT)?;
    let project: ProjectFile = serde_json::from_str(text.trim()).map_err(|e| ReadError::Bad(PROJECT.into(), 1, e.to_string()))?;
    if project.format != FORMAT {
        return Err(ReadError::NotKloxy(format!("{PROJECT} nennt das Format «{}».", project.format)));
    }
    if project.version > VERSION {
        return Err(ReadError::NotKloxy(format!("Version {} ist neuer als dieses Programm (bis {VERSION}).", project.version)));
    }
    let devices: Vec<DeviceRec> = read_rows(dir, DEVICES)?;
    let placements: Vec<PlacementRec> = read_rows(dir, PLACEMENTS)?;
    let potentials: Vec<PotentialRec> = read_rows(dir, POTENTIALS)?;
    let symbols: Vec<SymbolRec> = read_rows(dir, SYMBOLS)?;
    let forms: Vec<FormRec> = read_rows(dir, FORMS)?;
    Ok(ProjectData { project, devices, placements, potentials, symbols, forms })
}

/// Reads the sheet file `name` (relative to the folder).
pub fn read_sheet_file(dir: &Path, name: &str) -> Result<SheetFile, ReadError> {
    read_sheet(name, &read_text(dir, name)?)
}

/// Replaces `path` with `text` when it differs: first a temporary file next to it, then a rename. `true` when written.
pub fn write_if_changed(path: &Path, text: &str) -> std::io::Result<bool> {
    if std::fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(true)
}

/// The files of a schematic folder by name relative to it (`sheets/102.jsonl`), as they lie on disk.
pub type Files = std::collections::BTreeMap<String, Vec<u8>>;

/// Names of the project-wide files, in the order they are written.
const PROJECT_FILES: [&str; 6] = [PROJECT, DEVICES, PLACEMENTS, POTENTIALS, SYMBOLS, FORMS];

/// Does `name` (relative to the folder, `/` as separator) belong to a schematic: a project-wide file or a sheet file?
pub fn is_format_file(name: &str) -> bool {
    PROJECT_FILES.contains(&name) || sheet_number(name).is_some()
}

/// The sheet number a file name carries (`sheets/102.jsonl` is 102).
pub fn sheet_number(name: &str) -> Option<i64> {
    name.strip_prefix(SHEETS)?.strip_prefix('/')?.strip_suffix(".jsonl")?.parse().ok()
}

/// Every file of the schematic in `dir`: the project-wide files that exist and all sheet files.
pub fn folder_files(dir: &Path) -> std::io::Result<Files> {
    let mut out = Files::new();
    for name in PROJECT_FILES {
        match std::fs::read(dir.join(name)) {
            Ok(data) => {
                out.insert(name.to_string(), data);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    if let Ok(rd) = std::fs::read_dir(dir.join(SHEETS)) {
        for e in rd {
            let name = format!("{SHEETS}/{}", e?.file_name().to_string_lossy());
            if sheet_number(&name).is_some() {
                out.insert(name.clone(), std::fs::read(dir.join(&name))?);
            }
        }
    }
    Ok(out)
}

/// Makes the schematic files of `dir` exactly `files`: each one is replaced through a temporary file, files of the
/// format that `files` does not have go.
pub fn put_folder_files(dir: &Path, files: &Files) -> std::io::Result<()> {
    for (name, data) in files {
        if !is_format_file(name) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{name} gehört nicht zu einem kloxy-Schema.")));
        }
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, &path)?;
    }
    for name in folder_files(dir)?.into_keys().filter(|n| !files.contains_key(n)) {
        std::fs::remove_file(dir.join(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_rounded_and_written_the_shortest_way() {
        assert_eq!(canonical_numbers(r#"{"a":[100.30000000000001,-0.0,2.5e-7,7],"s":"1.000001","b":1e3}"#), r#"{"a":[100.3,0,0,7],"s":"1.000001","b":1000}"#);
        assert_eq!(canonical_numbers(r#"{"t":"a \"1.5\" b","x":0.12345}"#), r#"{"t":"a \"1.5\" b","x":0.1235}"#);
        assert_eq!(number(-0.00001), "0");
    }
}
