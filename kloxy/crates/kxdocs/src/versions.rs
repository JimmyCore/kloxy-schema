//! Versions: the revision tree of a project, like git.
//!
//! Every version is a complete saved state with parent, text, author (the user or an AI agent) and time: the sheets,
//! `main.ewm` and the plant model of an EWF project, or the files of a kloxy schematic folder. Restoring an older version and working on starts a branch; nothing is lost. A discarded AI
//! proposal stays as its own branch.
//!
//! Stored beside the schema in `<Name>.kx/versionen/` (`<Name>.kxs.kx/` for a kloxy schematic): `versionen.json` (tree and head) and
//! `objekte/<checksum>.z` (packed files by content, like git objects). Unchanged sheets share one object, so a version
//! costs only the sheets that changed.

use kxewf::session::Session;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DIR: &str = "versionen";
const FILE: &str = "versionen.json";
const OBJECTS: &str = "objekte";
/// Name of the plant model (`<Name>.kx.json`) inside a version
pub const SIDECAR: &str = "projekt.json";

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum VerKind {
    /// first state, when the tree was created
    Start,
    /// recorded by hand
    #[default]
    Stand,
    /// AI proposal accepted
    Ki,
    /// AI proposal discarded (side branch)
    Verworfen,
    /// revision released
    Freigabe,
    /// saved before another version was restored
    Auto,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct Version {
    pub id: String,
    pub parents: Vec<String>,
    pub kind: VerKind,
    pub message: String,
    /// „Du“ or the agent's name
    pub author: String,
    pub ai: bool,
    /// seconds since 1970 (UTC)
    pub time: u64,
    /// file name → checksum of the object
    pub files: BTreeMap<String, String>,
    /// sheets changed against the first parent (new, changed, removed)
    pub pages: Vec<i64>,
    /// plant model or sheet list changed
    pub project: bool,
    /// tag, e.g. the index of a released revision
    pub tag: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct VerStore {
    pub v: u32,
    pub head: Option<String>,
    pub versions: Vec<Version>,
}

/// One row of the tree for the UI, newest on top. Lanes as in `git log --graph`: `through` pass the row, `joins` run
/// from above into the dot (a branch), `up`/`down` link the dot in its lane with the row above/below.
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct VerRow {
    pub id: String,
    pub kind: VerKind,
    pub message: String,
    pub author: String,
    pub ai: bool,
    pub time: u64,
    pub pages: Vec<i64>,
    pub project: bool,
    pub tag: Option<String>,
    pub head: bool,
    pub lane: usize,
    pub through: Vec<usize>,
    pub joins: Vec<usize>,
    pub up: bool,
    pub down: bool,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct VerInfo {
    /// versions exist (only in projects, `.ewf`)
    pub available: bool,
    pub message: String,
    pub head: Option<String>,
    /// unsaved changes in the schema
    pub dirty: bool,
    /// largest lane count (width of the tree)
    pub lanes: usize,
    pub rows: Vec<VerRow>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct VerOut {
    pub message: String,
    pub changed: Vec<i64>,
    pub info: VerInfo,
}

// ------------------------------------------------------------------ checksum

/// FNV-1a with 128 bits: enough to recognise equal files (no protection against intent, not needed here).
pub fn digest(data: &[u8]) -> String {
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for b in data {
        h ^= *b as u128;
        h = h.wrapping_mul(0x0000000001000000000000000000013B);
    }
    format!("{h:032x}")
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The sheet a file holds: an EWF sheet file or a kloxy sheet file.
fn page_of(name: &str) -> Option<i64> {
    name.strip_suffix(".ewd").and_then(|n| n.parse().ok()).or_else(|| kxkxp::io::sheet_number(name))
}

fn is_schema_file(name: &str) -> bool {
    name == "main.ewm" || name.ends_with(".ewd")
}

/// Changed sheets, and whether the sheet list or the plant model changed.
fn changes(old: Option<&BTreeMap<String, String>>, new: &BTreeMap<String, String>) -> (Vec<i64>, bool) {
    let empty = BTreeMap::new();
    let old = old.unwrap_or(&empty);
    let mut pages = Vec::new();
    let mut project = false;
    for name in old.keys().chain(new.keys().filter(|k| !old.contains_key(*k))) {
        if old.get(name) == new.get(name) {
            continue;
        }
        match page_of(name) {
            Some(n) => pages.push(n),
            None => project = true,
        }
    }
    pages.sort();
    pages.dedup();
    (pages, project)
}

// ------------------------------------------------------------------ tree layout

/// Orders the versions (newest on top, children before parents) and spreads them over lanes.
pub fn layout(st: &VerStore) -> (Vec<VerRow>, usize) {
    // by time, newest first; at equal time the later added first. A parent is always older (added before), so
    // children come before their parents.
    let mut order: Vec<usize> = (0..st.versions.len()).collect();
    order.sort_by(|a, b| st.versions[*b].time.cmp(&st.versions[*a].time).then(b.cmp(a)));
    let mut active: Vec<Option<String>> = Vec::new();
    let mut rows = Vec::new();
    let mut width = 0;
    for i in order {
        let v = &st.versions[i];
        let waiting: Vec<usize> = active.iter().enumerate().filter(|(_, a)| a.as_deref() == Some(v.id.as_str())).map(|(l, _)| l).collect();
        let (lane, up) = match waiting.first() {
            Some(l) => (*l, true),
            None => match active.iter().position(|a| a.is_none()) {
                Some(l) => (l, false),
                None => {
                    active.push(None);
                    (active.len() - 1, false)
                }
            },
        };
        let joins: Vec<usize> = waiting.iter().copied().filter(|l| *l != lane).collect();
        let through: Vec<usize> = active.iter().enumerate().filter(|(l, a)| a.is_some() && *l != lane && !joins.contains(l)).map(|(l, _)| l).collect();
        for l in &joins {
            active[*l] = None;
        }
        let parent = v.parents.first().filter(|p| st.versions.iter().any(|x| &x.id == *p)).cloned();
        let down = parent.is_some();
        active[lane] = parent;
        while active.last().map(|a| a.is_none()).unwrap_or(false) {
            active.pop();
        }
        width = width.max(lane + 1).max(active.len()).max(through.iter().map(|l| l + 1).max().unwrap_or(0));
        rows.push(VerRow {
            id: v.id.clone(),
            kind: v.kind,
            message: v.message.clone(),
            author: v.author.clone(),
            ai: v.ai,
            time: v.time,
            pages: v.pages.clone(),
            project: v.project,
            tag: v.tag.clone(),
            head: st.head.as_deref() == Some(v.id.as_str()),
            lane,
            through,
            joins,
            up,
            down,
        });
    }
    (rows, width)
}

impl VerInfo {
    /// The answer for a schema that is not a project.
    pub fn unavailable() -> VerInfo {
        VerInfo { message: NOT_A_PROJECT.into(), ..Default::default() }
    }
}

pub const NOT_A_PROJECT: &str = "Versionen gibt es nur in einem Schema, nicht im Einzelblatt.";

/// File name → content.
pub type Files = BTreeMap<String, Vec<u8>>;

/// What a new version says about itself.
#[derive(Clone, Debug)]
pub struct Note {
    pub kind: VerKind,
    pub message: String,
    pub author: String,
    pub ai: bool,
    pub tag: Option<String>,
    /// The head moves onto the new version; otherwise it becomes a side branch (a discarded proposal).
    pub move_head: bool,
}

impl Note {
    pub fn new(kind: VerKind, message: &str, author: &str) -> Note {
        Note { kind, message: message.to_string(), author: author.to_string(), ai: false, tag: None, move_head: true }
    }
}

// ------------------------------------------------------------------ folder

/// The version folder of a project: the tree in `versionen.json`, the packed files in `objekte/`.
pub struct VersionFolder {
    dir: PathBuf,
}

impl VersionFolder {
    pub fn new(dir: PathBuf) -> VersionFolder {
        VersionFolder { dir }
    }

    /// The folder inside the project's sidecar folder (`<Name>.kx/`).
    pub fn inside(sidecar_dir: &Path) -> VersionFolder {
        VersionFolder { dir: sidecar_dir.join(DIR) }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn read(&self) -> Result<VerStore, String> {
        let f = self.dir.join(FILE);
        if !f.is_file() {
            return Ok(VerStore { v: 1, ..Default::default() });
        }
        let d = std::fs::read_to_string(&f).map_err(|e| format!("Versionen nicht lesbar: {e}"))?;
        serde_json::from_str(&d).map_err(|e| format!("Versionen nicht lesbar ({}): {e}", f.display()))
    }

    pub fn write(&self, st: &VerStore) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("Versionen: {e}"))?;
        let d = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
        let tmp = self.dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, d).map_err(|e| format!("Versionen nicht gespeichert: {e}"))?;
        std::fs::rename(&tmp, self.dir.join(FILE)).map_err(|e| format!("Versionen nicht gespeichert: {e}"))
    }

    /// Stores the objects (only new ones) and returns file name → checksum.
    pub fn store_files(&self, files: &Files) -> Result<BTreeMap<String, String>, String> {
        let dir = self.dir.join(OBJECTS);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Versionen: {e}"))?;
        let mut out = BTreeMap::new();
        for (name, data) in files {
            let h = digest(data);
            let f = dir.join(format!("{h}.z"));
            if !f.is_file() {
                let z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
                let tmp = dir.join(format!("{h}.z.tmp~"));
                std::fs::write(&tmp, z).map_err(|e| format!("Versionen: {e}"))?;
                std::fs::rename(&tmp, &f).map_err(|e| format!("Versionen: {e}"))?;
            }
            out.insert(name.clone(), h);
        }
        Ok(out)
    }

    pub fn object(&self, hash: &str) -> Result<Vec<u8>, String> {
        let f = self.dir.join(OBJECTS).join(format!("{hash}.z"));
        let z = std::fs::read(&f).map_err(|e| format!("Teil einer Version fehlt ({hash}): {e}"))?;
        let data = miniz_oxide::inflate::decompress_to_vec_zlib(&z).map_err(|e| format!("Teil einer Version beschädigt ({hash}): {e:?}"))?;
        if digest(&data) != hash {
            return Err(format!("Teil einer Version beschädigt ({hash}): Prüfsumme stimmt nicht."));
        }
        Ok(data)
    }

    /// The first version of an empty tree: the schema as it lies on disk, before the change that is recorded next.
    pub fn add_root(&self, st: &mut VerStore, files: &Files) -> Result<Version, String> {
        let hashes = self.store_files(files)?;
        let v = new_version(st, &Note::new(VerKind::Start, "Ausgangsstand", "Du"), hashes, now());
        st.head = Some(v.id.clone());
        st.versions.push(v.clone());
        Ok(v)
    }

    /// Records `files` as a new version and writes the tree. `root` is the version `add_root` just made, if any.
    /// Gives `None` when nothing changed since the head (discarded proposals and releases always enter the tree).
    pub fn commit(&self, st: &mut VerStore, root: Option<Version>, note: Note, files: &Files) -> Result<Option<Version>, String> {
        let hashes = self.store_files(files)?;
        let head = st.head.as_ref().and_then(|h| st.versions.iter().find(|v| &v.id == h));
        let always = matches!(note.kind, VerKind::Verworfen | VerKind::Freigabe);
        if !always && head.map(|h| h.files == hashes).unwrap_or(false) {
            // nothing new; a tag still goes to the head
            if let (Some(t), Some(h)) = (note.tag, st.head.clone()) {
                if let Some(v) = st.versions.iter_mut().find(|v| v.id == h) {
                    v.tag = Some(t);
                }
                self.write(st)?;
            }
            if let Some(r) = root {
                // nothing changed since opening: the first version is the version, with the user's text
                let r = match note.kind {
                    VerKind::Stand => {
                        let v = st.versions.iter_mut().find(|v| v.id == r.id).expect("just added");
                        v.kind = VerKind::Stand;
                        v.message = note.message;
                        v.clone()
                    }
                    _ => r,
                };
                self.write(st)?;
                return Ok(Some(r));
            }
            return Ok(None);
        }
        // same second as the parent: one second later, so the order in the tree stays unique
        let t = now().max(head.map(|h| h.time + 1).unwrap_or(0));
        let v = new_version(st, &note, hashes, t);
        if note.move_head || st.head.is_none() {
            st.head = Some(v.id.clone());
        }
        st.versions.push(v.clone());
        self.write(st)?;
        Ok(Some(v))
    }

    /// All files of a version, read and checked first: a missing object changes nothing.
    pub fn load(&self, v: &Version) -> Result<Files, String> {
        let mut data = Files::new();
        for (name, h) in &v.files {
            data.insert(name.clone(), self.object(h)?);
        }
        if !data.keys().any(|n| n == "main.ewm" || n == kxkxp::io::PROJECT) {
            return Err(format!("Version {} enthält kein Schema.", short(&v.id)));
        }
        Ok(data)
    }

    pub fn set_head(&self, id: &str) -> Result<(), String> {
        let mut st = self.read()?;
        st.head = Some(id.to_string());
        self.write(&st)
    }

    /// The tree for the UI.
    pub fn info(&self, dirty: bool) -> VerInfo {
        match self.read() {
            Ok(st) => {
                let (rows, lanes) = layout(&st);
                VerInfo { available: true, message: String::new(), head: st.head.clone(), dirty, lanes, rows }
            }
            Err(e) => VerInfo { available: true, message: e, dirty, ..Default::default() },
        }
    }
}

/// The version `id` names, in full or by a prefix of at least 4 characters.
pub fn find(st: &VerStore, id: &str) -> Result<Version, String> {
    st.versions.iter().find(|v| v.id == id || (id.len() >= 4 && v.id.starts_with(id))).cloned().ok_or_else(|| format!("Version „{id}“ gibt es nicht."))
}

/// Whether `files` are exactly the files of `v`.
pub fn same_files(v: &Version, files: &Files) -> bool {
    files.len() == v.files.len() && files.iter().all(|(n, d)| v.files.get(n).map(|h| *h == digest(d)).unwrap_or(false))
}

// ------------------------------------------------------------------ project files

/// The saved state: schema files from the project folder, plus the plant model (`sidecar`).
pub fn disk_files(project_dir: &Path, sidecar: Option<Vec<u8>>) -> Result<Files, String> {
    let mut out = Files::new();
    for e in std::fs::read_dir(project_dir).map_err(|e| format!("{}: {e}", project_dir.display()))? {
        let p = e.map_err(|e| e.to_string())?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if p.is_file() && is_schema_file(&name) {
            out.insert(name, std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?);
        }
    }
    if let Some(b) = sidecar {
        out.insert(SIDECAR.into(), b);
    }
    Ok(out)
}

/// The saved state of a kloxy schematic: its project-wide files and its sheet files.
pub fn kloxy_disk_files(dir: &Path) -> Result<Files, String> {
    kxkxp::io::folder_files(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

/// The files of a kloxy schematic as they stand in memory, without saving.
pub fn kloxy_memory_files(k: &mut kxkxp::store::Project) -> Result<Files, String> {
    k.folder.memory_files().map_err(|e| e.to_string())
}

/// Makes the files of the kloxy schematic folder `dir` exactly those of a version.
pub fn put_kloxy_files(dir: &Path, data: &Files) -> Result<(), String> {
    kxkxp::io::put_folder_files(dir, data).map_err(|e| format!("{}: {e}", dir.display()))
}

/// The files as they stand in memory, without saving: changed sheets and `main.ewm` from the session, the rest from disk.
pub fn memory_files(s: &Session, project_dir: &Path, sidecar: Option<Vec<u8>>) -> Result<Files, String> {
    let mut out = Files::new();
    for (n, _) in s.page_list() {
        let name = kxewf::project::page_file_name(n);
        let data = match s.pages.get(&n) {
            Some(st) if st.dirty => st.doc.to_bytes(),
            Some(st) => std::fs::read(project_dir.join(&name)).unwrap_or_else(|_| st.doc.to_bytes()),
            None => std::fs::read(project_dir.join(&name)).map_err(|e| format!("{name}: {e}"))?,
        };
        out.insert(name, data);
    }
    let p = s.project().ok_or(NOT_A_PROJECT)?;
    let mut raw = (*p.main).clone();
    raw.clear_tail();
    out.insert("main.ewm".into(), raw.to_bytes());
    if let Some(b) = sidecar {
        out.insert(SIDECAR.into(), b);
    }
    Ok(out)
}

/// Writes the files of a version into the project folder (the plant model to `sidecar_path`) and removes schema files
/// the version does not have.
pub fn put_files(project_dir: &Path, sidecar_path: &Path, data: &Files) -> Result<(), String> {
    for (name, d) in data {
        let target = if name == SIDECAR { sidecar_path.to_path_buf() } else { project_dir.join(name) };
        write_atomic(&target, d).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    if let Ok(rd) = std::fs::read_dir(project_dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if is_schema_file(&name) && !data.contains_key(&name) {
                std::fs::remove_file(e.path()).map_err(|er| format!("{name}: {er}"))?;
            }
        }
    }
    Ok(())
}

/// Short text for the tree: the first sentence, at most 72 characters.
pub fn headline(text: &str) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = t.find(". ").map(|i| &t[..i]).unwrap_or(&t).trim_end_matches('.').trim();
    if first.chars().count() <= 72 {
        return first.to_string();
    }
    let cut: String = first.chars().take(71).collect();
    let cut = cut.rsplit_once(' ').map(|(a, _)| a).unwrap_or(&cut);
    format!("{cut} …")
}

fn new_version(st: &VerStore, note: &Note, files: BTreeMap<String, String>, time: u64) -> Version {
    let parent = st.head.clone();
    let old = parent.as_ref().and_then(|p| st.versions.iter().find(|v| &v.id == p)).map(|v| &v.files);
    let (pages, project) = changes(old, &files);
    let mut seed = format!("{}|{:?}|{}|{}|{time}|{}", parent.clone().unwrap_or_default(), note.kind, note.message, note.author, st.versions.len());
    for (n, h) in &files {
        seed.push_str(n);
        seed.push_str(h);
    }
    let mut id = digest(seed.as_bytes())[..12].to_string();
    while st.versions.iter().any(|v| v.id == id) {
        id = digest(format!("{seed}{id}").as_bytes())[..12].to_string();
    }
    Version { id, parents: parent.into_iter().collect(), kind: note.kind, message: note.message.clone(), author: note.author.clone(), ai: note.ai, time, files, pages, project, tag: note.tag.clone() }
}

/// Short form of an id (7 characters, like git).
pub fn short(id: &str) -> &str {
    &id[..id.len().min(7)]
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".ver.tmp~");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ver(id: &str, parent: Option<&str>, time: u64) -> Version {
        Version { id: id.into(), parents: parent.map(|p| vec![p.to_string()]).unwrap_or_default(), time, ..Default::default() }
    }

    #[test]
    fn one_line() {
        let st = VerStore { v: 1, head: Some("c".into()), versions: vec![ver("a", None, 1), ver("b", Some("a"), 2), ver("c", Some("b"), 3)] };
        let (rows, w) = layout(&st);
        assert_eq!(w, 1);
        assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        assert!(rows.iter().all(|r| r.lane == 0 && r.through.is_empty() && r.joins.is_empty()));
        assert_eq!(rows.iter().map(|r| (r.up, r.down)).collect::<Vec<_>>(), [(false, true), (true, true), (true, false)]);
        assert!(rows[0].head);
    }

    #[test]
    fn branch_and_discarded_proposal() {
        // a → b → c (main line), b → x (discarded), a → d (branch after restoring a, newest)
        let st = VerStore { v: 1, head: Some("d".into()), versions: vec![ver("a", None, 1), ver("b", Some("a"), 2), ver("x", Some("b"), 3), ver("c", Some("b"), 4), ver("d", Some("a"), 5)] };
        let (rows, w) = layout(&st);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["d", "c", "x", "b", "a"]);
        let r = |id: &str| rows.iter().find(|r| r.id == id).unwrap().clone();
        assert_eq!(r("d").lane, 0);
        assert_eq!(r("c").lane, 1);
        assert_eq!(r("c").through, vec![0]);
        assert_eq!(r("x").lane, 2);
        assert!(!r("x").up);
        // b gathers the lanes of c and x, a those of d and b
        assert_eq!(r("b").through, vec![0]);
        assert_eq!(r("b").lane, 1);
        assert_eq!(r("b").joins, vec![2]);
        assert_eq!(r("a").lane, 0);
        assert_eq!(r("a").joins, vec![1]);
        assert!(!r("a").down);
        assert_eq!(w, 3);
    }

    #[test]
    fn changed_sheets() {
        let a: BTreeMap<String, String> = [("main.ewm", "1"), ("0101.ewd", "2"), ("0102.ewd", "3")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let mut b = a.clone();
        b.insert("0102.ewd".into(), "9".into());
        b.insert("0105.ewd".into(), "5".into());
        b.remove("0101.ewd");
        assert_eq!(changes(Some(&a), &b), (vec![101, 102, 105], false));
        b.insert(SIDECAR.into(), "7".into());
        assert!(changes(Some(&a), &b).1);
    }

    #[test]
    fn changed_sheets_of_a_kloxy_schematic() {
        let a: BTreeMap<String, String> =
            [("project.json", "1"), ("devices.jsonl", "2"), ("sheets/101.jsonl", "3"), ("sheets/102.jsonl", "4")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let mut b = a.clone();
        b.insert("sheets/102.jsonl".into(), "9".into());
        b.insert("sheets/105.jsonl".into(), "5".into());
        assert_eq!(changes(Some(&a), &b), (vec![102, 105], false));
        b.insert("devices.jsonl".into(), "8".into());
        assert_eq!(changes(Some(&a), &b), (vec![102, 105], true), "the register is a change of the project");
    }

    #[test]
    fn a_kloxy_schematic_is_recorded_and_put_back_file_by_file() {
        let dir = std::env::temp_dir().join(format!("kxdocs-ver-kloxy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (schematic, vers) = (dir.join("a.kxs"), VersionFolder::new(dir.join("a.kxs.kx").join(DIR)));
        let files: Files = [("project.json", "p"), ("sheets/101.jsonl", "one"), ("sheets/102.jsonl", "two")].iter().map(|(n, d)| (n.to_string(), d.as_bytes().to_vec())).collect();
        put_kloxy_files(&schematic, &files).unwrap();
        assert_eq!(kloxy_disk_files(&schematic).unwrap(), files);
        let mut st = vers.read().unwrap();
        let root = vers.add_root(&mut st, &files).unwrap();
        let mut later = files.clone();
        later.remove("sheets/101.jsonl");
        later.insert("sheets/102.jsonl".into(), b"changed".to_vec());
        let v = vers.commit(&mut st, Some(root), Note::new(VerKind::Stand, "later", "Du"), &later).unwrap().unwrap();
        assert_eq!(v.pages, vec![101, 102]);
        assert!(!v.project);
        // the older state comes back whole: a removed sheet file too
        let first = find(&st, &st.versions[0].id).unwrap();
        put_kloxy_files(&schematic, &later).unwrap();
        assert_eq!(kloxy_disk_files(&schematic).unwrap(), later);
        put_kloxy_files(&schematic, &vers.load(&first).unwrap()).unwrap();
        assert_eq!(kloxy_disk_files(&schematic).unwrap(), files);
        assert!(same_files(&first, &kloxy_disk_files(&schematic).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_sentence() {
        assert_eq!(headline("Nummeriere die Klemmen. Prüfe danach alles."), "Nummeriere die Klemmen");
        assert_eq!(headline("Kurz"), "Kurz");
        assert!(headline(&"Wort ".repeat(40)).ends_with(" …"));
        assert!(headline(&"Wort ".repeat(40)).chars().count() <= 73);
    }

    #[test]
    fn checksum() {
        assert_eq!(digest(b""), "6c62272e07bb014262b821756295c58d");
        assert_ne!(digest(b"a"), digest(b"b"));
        assert_eq!(digest(b"kloxy").len(), 32);
    }
}
