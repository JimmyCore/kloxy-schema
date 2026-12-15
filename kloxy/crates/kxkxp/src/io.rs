//! Canonical text of the files and safe writing: the same data gives the same bytes (keys in the order of the types,
//! numbers rounded to 0.0001 and written the shortest way), a file is replaced only when its text changed, and always
//! through a temporary file, so a crash leaves the old or the new file, never half of one.
//!
//! The files may come from outside: a reader refuses what is over a limit ([`MAX_FILE_BYTES`], [`MAX_ROWS`],
//! [`MAX_LINE_BYTES`], [`MAX_DEPTH`]) with an error that names it, and never panics.

use crate::file::{CableRec, DeviceRec, FormRec, PlacementRec, PotentialRec, ProjectData, ProjectFile, SheetFile, SheetHead, SymbolRec, FORMAT, VERSION};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::Path;

/// Largest file a reader takes, in bytes. A real sheet file is some 100 KB; a whole big project stays far below this.
pub const MAX_FILE_BYTES: usize = 128 * 1024 * 1024;

/// Most rows (non-empty lines) of one file. A real file has a few thousand.
pub const MAX_ROWS: usize = 1_000_000;

/// Longest row, in bytes. A real row (a device with all its parts) is a few KB.
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Deepest nesting of arrays and objects in a row. The files nest to about 6.
pub const MAX_DEPTH: usize = 64;

/// Why a project could not be read. The text is German, for the user.
#[derive(Debug)]
pub enum ReadError {
    Io(String, std::io::Error),
    /// file, line (from 1), what is wrong
    Bad(String, usize, String),
    NotKloxy(String),
    /// file, which limit is exceeded
    Limit(String, String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Io(file, e) => write!(f, "{file} lässt sich nicht lesen: {e}"),
            ReadError::Bad(file, line, what) => write!(f, "{file}, Zeile {line}: {what}"),
            ReadError::NotKloxy(what) => write!(f, "Kein KXS-Schema: {what}"),
            ReadError::Limit(file, what) => write!(f, "{file}: {what}"),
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

fn too_large(file: &str, size: usize) -> ReadError {
    ReadError::Limit(file.to_string(), format!("Die Datei ist zu gross: {} MB, erlaubt sind höchstens {} MB.", size.div_ceil(1024 * 1024), MAX_FILE_BYTES / (1024 * 1024)))
}

/// How deep arrays and objects are nested in `json` (strings skipped); `0` for a plain value.
pub fn depth(json: &str) -> usize {
    let (mut now, mut max, mut in_str, mut skip) = (0usize, 0usize, false, false);
    for b in json.bytes() {
        if in_str {
            match (skip, b) {
                (true, _) => skip = false,
                (false, b'\\') => skip = true,
                (false, b'"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'[' | b'{' => {
                now += 1;
                max = max.max(now);
            }
            b']' | b'}' => now = now.saturating_sub(1),
            _ => {}
        }
    }
    max
}

/// One value of the text `json` (a row or a whole file): refused with a limit message when it is nested deeper than
/// [`MAX_DEPTH`], otherwise as `serde_json` reads it.
fn parse_value<T: DeserializeOwned>(file: &str, line: usize, json: &str) -> Result<T, ReadError> {
    if depth(json) > MAX_DEPTH {
        return Err(ReadError::Limit(file.to_string(), format!("Zeile {line}: zu tief verschachtelt, erlaubt sind höchstens {MAX_DEPTH} Ebenen.")));
    }
    serde_json::from_str(json).map_err(|e| ReadError::Bad(file.to_string(), line, e.to_string()))
}

/// The non-empty lines of `text` with their numbers (from 1), after the limits of the file: its size, the number of
/// rows and the length of a row.
fn rows<'a>(file: &str, text: &'a str) -> Result<Vec<(usize, &'a str)>, ReadError> {
    if text.len() > MAX_FILE_BYTES {
        return Err(too_large(file, text.len()));
    }
    let rows: Vec<(usize, &str)> = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(n, l)| (n + 1, l)).take(MAX_ROWS + 1).collect();
    if rows.len() > MAX_ROWS {
        return Err(ReadError::Limit(file.to_string(), format!("Die Datei hat zu viele Zeilen: erlaubt sind höchstens {MAX_ROWS}.")));
    }
    if let Some((n, l)) = rows.iter().find(|(_, l)| l.len() > MAX_LINE_BYTES) {
        return Err(ReadError::Limit(file.to_string(), format!("Zeile {n} ist zu lang: {} MB, erlaubt sind höchstens {} MB.", l.len().div_ceil(1024 * 1024), MAX_LINE_BYTES / (1024 * 1024))));
    }
    Ok(rows)
}

/// Reads JSON Lines; empty lines are skipped.
pub fn parse_lines<T: DeserializeOwned>(file: &str, text: &str) -> Result<Vec<T>, ReadError> {
    rows(file, text)?.into_iter().map(|(n, l)| parse_value(file, n, l)).collect()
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
    let mut rows = rows(file, text)?.into_iter();
    let (n, first) = rows.next().ok_or_else(|| ReadError::Bad(file.to_string(), 1, "Die Datei ist leer.".into()))?;
    let head: SheetHead = parse_value(file, n, first)?;
    let items = rows.map(|(n, l)| parse_value(file, n, l)).collect::<Result<Vec<_>, _>>()?;
    Ok(SheetFile { head, items })
}

/// File names of the project-wide files.
pub const PROJECT: &str = "project.json";
pub const DEVICES: &str = "devices.jsonl";
pub const CABLES: &str = "cables.jsonl";
pub const PLACEMENTS: &str = "placements.jsonl";
pub const POTENTIALS: &str = "potentials.jsonl";
pub const SYMBOLS: &str = "symbols.jsonl";
pub const FORMS: &str = "forms.jsonl";
pub const PLANT: &str = "plant.json";
pub const CHECKS: &str = "checks.json";
pub const OBJECTS: &str = "objects.kxp";
pub const SHEETS: &str = "sheets";

/// File of a sheet in the folder, by its number.
pub fn sheet_file(number: i64) -> String {
    format!("{SHEETS}/{number}.jsonl")
}

/// The texts of the project-wide files, rows sorted by id (symbols and forms by name).
pub fn project_texts(data: &ProjectData) -> Vec<(&'static str, String)> {
    let mut devices = data.devices.clone();
    devices.sort_by_key(|d| d.id);
    let mut cables = data.cables.clone();
    cables.sort_by_key(|c| c.id);
    let mut placements = data.placements.clone();
    placements.sort_by_key(|p| p.id);
    let mut potentials = data.potentials.clone();
    potentials.sort_by_key(|p| p.id);
    let mut symbols = data.symbols.clone();
    symbols.sort_by(|a, b| a.name.cmp(&b.name).then(a.library.cmp(&b.library)));
    let mut forms = data.forms.clone();
    forms.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = vec![
        (PROJECT, format!("{}\n", canonical(&data.project))),
        (DEVICES, lines(&devices)),
        (CABLES, lines(&cables)),
        (PLACEMENTS, lines(&placements)),
        (POTENTIALS, lines(&potentials)),
        (SYMBOLS, lines(&symbols)),
        (FORMS, lines(&forms)),
    ];
    // a project without a plant model has no file
    if !data.plant.is_empty() {
        out.push((PLANT, format!("{}\n", canonical(&data.plant))));
    }
    // the same for the runs of the check pipeline
    if !data.checks.is_empty() {
        out.push((CHECKS, format!("{}\n", canonical(&data.checks))));
    }
    // and for the own objects of a schematic without a project
    if !data.objects.trim().is_empty() {
        out.push((OBJECTS, data.objects.clone()));
    }
    out
}

/// The text of a whole-file JSON document (a drawing, a template) within the limits: refused with a message that names
/// the limit when it is too large or nested too deep. `what` is the German name of the document.
pub fn check_text(text: &str, what: &str) -> Result<(), String> {
    if text.len() > MAX_FILE_BYTES {
        return Err(format!("Die {what} ist zu gross: {} MB, erlaubt sind höchstens {} MB.", text.len().div_ceil(1024 * 1024), MAX_FILE_BYTES / (1024 * 1024)));
    }
    if depth(text) > MAX_DEPTH {
        return Err(format!("Die {what} ist zu tief verschachtelt, erlaubt sind höchstens {MAX_DEPTH} Ebenen."));
    }
    Ok(())
}

/// The bytes of a file, refused with `InvalidData` before reading when it is over [`MAX_FILE_BYTES`].
pub fn read_limited(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let refused = |size: usize| std::io::Error::new(std::io::ErrorKind::InvalidData, too_large(&path.display().to_string(), size).to_string());
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    if size > MAX_FILE_BYTES as u64 {
        return Err(refused(size as usize));
    }
    // a file that grows while it is read is cut at the limit and refused
    let mut data = Vec::with_capacity(size as usize);
    file.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut data)?;
    if data.len() > MAX_FILE_BYTES {
        return Err(refused(data.len()));
    }
    Ok(data)
}

/// The text of a file within the limits.
fn read_text(dir: &Path, name: &str) -> Result<String, ReadError> {
    let data = read_limited(&dir.join(name)).map_err(|e| ReadError::Io(name.to_string(), e))?;
    String::from_utf8(data).map_err(|_| ReadError::Io(name.to_string(), std::io::Error::new(std::io::ErrorKind::InvalidData, "Die Datei ist kein gültiger UTF-8-Text.")))
}

/// A project-wide file that may be missing (no devices yet).
pub(crate) fn read_rows<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<Vec<T>, ReadError> {
    match read_text(dir, name) {
        Ok(t) => parse_lines(name, &t),
        Err(ReadError::Io(_, e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Reads the project-wide files of a folder (the sheets load on demand).
pub fn read_project(dir: &Path) -> Result<ProjectData, ReadError> {
    let text = read_text(dir, PROJECT)?;
    let project: ProjectFile = parse_value(PROJECT, 1, text.trim())?;
    if project.format != FORMAT {
        return Err(ReadError::NotKloxy(format!("{PROJECT} nennt das Format «{}».", project.format)));
    }
    if project.version > VERSION {
        return Err(ReadError::NotKloxy(format!("Version {} ist neuer als dieses Programm (bis {VERSION}).", project.version)));
    }
    if project.version < 2 {
        return crate::upgrade::read_v1(dir, project);
    }
    let devices: Vec<DeviceRec> = read_rows(dir, DEVICES)?;
    let cables: Vec<CableRec> = read_rows(dir, CABLES)?;
    let placements: Vec<PlacementRec> = read_rows(dir, PLACEMENTS)?;
    let potentials: Vec<PotentialRec> = read_rows(dir, POTENTIALS)?;
    let symbols: Vec<SymbolRec> = read_rows(dir, SYMBOLS)?;
    let forms: Vec<FormRec> = read_rows(dir, FORMS)?;
    let plant = read_plant(dir)?;
    let checks = read_checks(dir)?;
    let objects = read_objects(dir)?;
    Ok(ProjectData { project, devices, cables, placements, potentials, symbols, forms, plant, checks, objects })
}

/// The own objects of a schematic without a project, as project file text; a missing file is none.
pub(crate) fn read_objects(dir: &Path) -> Result<String, ReadError> {
    match read_text(dir, OBJECTS) {
        Ok(t) => Ok(t),
        Err(ReadError::Io(_, e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

/// The runs of the check pipeline of a folder; a missing file is no runs.
pub(crate) fn read_checks(dir: &Path) -> Result<kxmodel::pipeline::CheckHistory, ReadError> {
    match read_text(dir, CHECKS) {
        Ok(t) => parse_value(CHECKS, 1, t.trim()),
        Err(ReadError::Io(_, e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e),
    }
}

/// The plant model of a folder; a missing file is an empty model.
pub(crate) fn read_plant(dir: &Path) -> Result<kxmodel::PlantModel, ReadError> {
    match read_text(dir, PLANT) {
        Ok(t) => parse_value(PLANT, 1, t.trim()),
        Err(ReadError::Io(_, e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(kxmodel::PlantModel::default()),
        Err(e) => Err(e),
    }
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
const PROJECT_FILES: [&str; 10] = [PROJECT, DEVICES, CABLES, PLACEMENTS, POTENTIALS, SYMBOLS, FORMS, PLANT, CHECKS, OBJECTS];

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
        match read_limited(&dir.join(name)) {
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
                out.insert(name.clone(), read_limited(&dir.join(&name))?);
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
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{name} gehört nicht zu einem KXS-Schema.")));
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
