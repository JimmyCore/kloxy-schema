//! Versionen: der Revisionsbaum des Schemas, wie bei Git.
//!
//! Jede Version ist ein vollständiger, gespeicherter Stand (Blätter, `main.ewm`, Anlagenmodell) mit Vorgänger, Text,
//! Urheber (Du oder ein KI-Agent) und Zeit. Wer eine ältere Version zurückholt und weiterarbeitet, beginnt einen Zweig;
//! nichts geht verloren. Ein verworfener Vorschlag der KI bleibt als eigener Zweig stehen (er lässt sich noch holen).
//!
//! Ablage neben dem Schema in `<Name>.schemagpt/versionen/`: `versionen.json` (Baum und Kopf) und `objekte/<Prüfsumme>.z`
//! (gepackte Dateien nach Inhalt, wie Git-Objekte). Unveränderte Blätter teilen sich dasselbe Objekt, eine Version kostet
//! also nur die Blätter, die sich geändert haben.
//!
//! Wann eine Version entsteht:
//! - „Version festhalten“ (Befehl `ver.save`, Text frei)
//! - ein Vorschlag der KI wird übernommen (Text = Titel des Auftrags, Urheber = Agent)
//! - ein Vorschlag wird verworfen (Seitenzweig, der Kopf bleibt)
//! - eine Revision wird freigegeben (Marke = Index)
//! - vor dem Zurückholen einer Version, wenn seit der letzten Version etwas geändert wurde
//!
//! Eine Version hält den gespeicherten Stand fest: ist das Schema geändert, wird es dafür gespeichert. Nur ein verworfener
//! Vorschlag wird aus dem Speicher festgehalten (die Datei bleibt dabei unberührt).

use crate::commands::CommandOut;
use crate::out::all_pages;
use crate::workspace::Workspace;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DIR: &str = "versionen";
const FILE: &str = "versionen.json";
const OBJECTS: &str = "objekte";
/// Name des Anlagenmodells (`<Name>.schemagpt.json`) in einer Version
pub const SIDECAR: &str = "projekt.json";

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum VerKind {
    /// erster Stand, als der Baum angelegt wurde
    Start,
    /// von Hand festgehalten
    #[default]
    Stand,
    /// Vorschlag der KI übernommen
    Ki,
    /// Vorschlag der KI verworfen (Seitenzweig)
    Verworfen,
    /// Revision freigegeben
    Freigabe,
    /// vor dem Zurückholen einer anderen Version gesichert
    Auto,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct Version {
    pub id: String,
    pub parents: Vec<String>,
    pub kind: VerKind,
    pub message: String,
    /// „Du“ oder der Name des Agenten
    pub author: String,
    pub ai: bool,
    /// Sekunden seit 1970 (UTC)
    pub time: u64,
    /// Dateiname → Prüfsumme des Objekts
    pub files: BTreeMap<String, String>,
    /// gegenüber dem ersten Vorgänger geänderte Blätter (neu, geändert, entfernt)
    pub pages: Vec<i64>,
    /// Anlagenmodell oder Blattliste geändert
    pub project: bool,
    /// Marke, z. B. der Index einer freigegebenen Revision
    pub tag: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct VerStore {
    pub v: u32,
    pub head: Option<String>,
    pub versions: Vec<Version>,
}

/// Eine Zeile des Baums für die Oberfläche, neueste oben. Spuren (lanes) wie `git log --graph`:
/// `through` laufen durch die Zeile, `joins` münden von oben in den Punkt (Verzweigung), `up`/`down` verbinden den Punkt
/// in seiner Spur mit der Zeile darüber/darunter.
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
    /// Versionen gibt es (nur in Projekten, `.ewf`)
    pub available: bool,
    pub message: String,
    pub head: Option<String>,
    /// ungespeicherte Änderungen im Schema
    pub dirty: bool,
    /// grösste Spurzahl (Breite des Baums)
    pub lanes: usize,
    pub rows: Vec<VerRow>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct VerOut {
    pub message: String,
    pub changed: Vec<i64>,
    pub info: VerInfo,
}

// ------------------------------------------------------------------ Prüfsumme

/// FNV-1a mit 128 Bit: genügt, um gleiche Dateien zu erkennen (kein Schutz gegen Absicht, braucht es hier nicht).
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

fn page_of(name: &str) -> Option<i64> {
    name.strip_suffix(".ewd").and_then(|n| n.parse().ok())
}

fn is_schema_file(name: &str) -> bool {
    name == "main.ewm" || name.ends_with(".ewd")
}

/// Geänderte Blätter und ob sich Blattliste oder Anlagenmodell geändert haben.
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

// ------------------------------------------------------------------ Baum zeichnen

/// Ordnet die Versionen (neueste oben, Kinder vor Vorgängern) und verteilt sie auf Spuren.
pub fn layout(st: &VerStore) -> (Vec<VerRow>, usize) {
    // Reihenfolge: nach Zeit, neueste zuerst; bei gleicher Zeit die später angelegte zuerst. Ein Vorgänger ist immer
    // älter (er wurde vorher angelegt), also stehen Kinder vor ihren Vorgängern.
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

// ------------------------------------------------------------------ Ablage

impl Workspace {
    /// `<Name>.schemagpt/versionen/`, nur für Projekte (`.ewf`).
    pub(crate) fn ver_dir(&self) -> Option<PathBuf> {
        self.rev_dir().map(|d| d.join(DIR))
    }

    fn ver_read(&self) -> Result<VerStore, String> {
        let Some(dir) = self.ver_dir() else { return Err("Versionen gibt es nur in Projekten (.ewf).".into()) };
        let f = dir.join(FILE);
        if !f.is_file() {
            return Ok(VerStore { v: 1, ..Default::default() });
        }
        let d = std::fs::read_to_string(&f).map_err(|e| format!("Versionen nicht lesbar: {e}"))?;
        serde_json::from_str(&d).map_err(|e| format!("Versionen nicht lesbar ({}): {e}", f.display()))
    }

    fn ver_write(&self, st: &VerStore) -> Result<(), String> {
        let dir = self.ver_dir().ok_or("Versionen gibt es nur in Projekten (.ewf).")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Versionen: {e}"))?;
        let d = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, d).map_err(|e| format!("Versionen nicht gespeichert: {e}"))?;
        std::fs::rename(&tmp, dir.join(FILE)).map_err(|e| format!("Versionen nicht gespeichert: {e}"))
    }

    fn proj_dir(&self) -> Option<PathBuf> {
        self.session.as_ref().and_then(|s| s.project()).map(|p| p.dir.clone())
    }

    /// Die Dateien des gespeicherten Stands: Schemadateien aus dem Ordner, dazu das Anlagenmodell (aus dem Speicher,
    /// es wird bei jeder Änderung gleich geschrieben).
    fn ver_disk_files(&self) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let dir = self.proj_dir().ok_or("Versionen gibt es nur in Projekten (.ewf).")?;
        let mut out = BTreeMap::new();
        for e in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let p = e.map_err(|e| e.to_string())?.path();
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if p.is_file() && is_schema_file(&name) {
                out.insert(name, std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?);
            }
        }
        let side = match (&self.kp, &self.path) {
            (Some(kp), _) => serde_json::to_string_pretty(kp).ok().map(String::into_bytes),
            (None, Some(path)) => std::fs::read(msproject::kproject::sidecar_path(path)).ok(),
            _ => None,
        };
        if let Some(b) = side {
            out.insert(SIDECAR.into(), b);
        }
        Ok(out)
    }

    /// Die Dateien so, wie sie im Speicher stehen (ohne zu speichern): geänderte Blätter und `main.ewm` aus dem Speicher,
    /// die übrigen von der Platte.
    fn ver_memory_files(&self) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let dir = self.proj_dir().ok_or("Versionen gibt es nur in Projekten (.ewf).")?;
        let s = self.session.as_ref().ok_or("Kein Schema geöffnet.")?;
        let mut out = BTreeMap::new();
        for (n, _) in s.page_list() {
            let name = msformat::project::page_file_name(n);
            let data = match s.pages.get(&n) {
                Some(st) if st.dirty => st.doc.to_bytes(),
                Some(st) => std::fs::read(dir.join(&name)).unwrap_or_else(|_| st.doc.to_bytes()),
                None => std::fs::read(dir.join(&name)).map_err(|e| format!("{name}: {e}"))?,
            };
            out.insert(name, data);
        }
        let p = s.project().ok_or("Versionen gibt es nur in Projekten (.ewf).")?;
        let mut raw = p.main.clone();
        raw.clear_tail();
        out.insert("main.ewm".into(), raw.to_bytes());
        let side = match (&self.kp, &self.path) {
            (Some(kp), _) => serde_json::to_string_pretty(kp).ok().map(String::into_bytes),
            (None, Some(path)) => std::fs::read(msproject::kproject::sidecar_path(path)).ok(),
            _ => None,
        };
        if let Some(b) = side {
            out.insert(SIDECAR.into(), b);
        }
        Ok(out)
    }

    /// Legt die Objekte ab (nur neue) und liefert Dateiname → Prüfsumme.
    fn ver_store_files(&self, files: &BTreeMap<String, Vec<u8>>) -> Result<BTreeMap<String, String>, String> {
        let dir = self.ver_dir().ok_or("Versionen gibt es nur in Projekten (.ewf).")?.join(OBJECTS);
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

    fn ver_object(&self, hash: &str) -> Result<Vec<u8>, String> {
        let f = self.ver_dir().ok_or("Versionen gibt es nur in Projekten (.ewf).")?.join(OBJECTS).join(format!("{hash}.z"));
        let z = std::fs::read(&f).map_err(|e| format!("Teil einer Version fehlt ({hash}): {e}"))?;
        let data = miniz_oxide::inflate::decompress_to_vec_zlib(&z).map_err(|e| format!("Teil einer Version beschädigt ({hash}): {e:?}"))?;
        if digest(&data) != hash {
            return Err(format!("Teil einer Version beschädigt ({hash}): Prüfsumme stimmt nicht."));
        }
        Ok(data)
    }

    // -------------------------------------------------------------- festhalten

    /// Hält den Stand als Version fest (speichert vorher, wenn nötig). `move_head`: der Kopf rückt auf die neue Version
    /// (sonst entsteht ein Seitenzweig, z. B. ein verworfener Vorschlag). Gibt `None`, wenn sich seit dem Kopf nichts
    /// geändert hat (ausser bei verworfenen Vorschlägen und Freigaben: die stehen immer im Baum).
    pub(crate) fn ver_commit(&mut self, kind: VerKind, message: &str, author: &str, ai: bool, tag: Option<String>, move_head: bool) -> Result<Option<Version>, String> {
        if self.ver_dir().is_none() {
            return Err("Versionen gibt es nur in Projekten (.ewf).".into());
        }
        let mut st = self.ver_read()?;
        // erster Stand: so, wie das Schema auf der Platte liegt (vor der Änderung, die jetzt festgehalten wird)
        let mut root: Option<Version> = None;
        if st.versions.is_empty() {
            let files = self.ver_disk_files()?;
            let hashes = self.ver_store_files(&files)?;
            let v = new_version(&st, VerKind::Start, "Ausgangsstand", "Du", false, None, hashes, now());
            st.head = Some(v.id.clone());
            st.versions.push(v.clone());
            root = Some(v);
        }
        // ein verworfener Vorschlag kommt aus dem Speicher (die Datei bleibt unberührt, Verwerfen stellt alles exakt
        // wieder her); sonst gilt der gespeicherte Stand
        let files = if kind == VerKind::Verworfen {
            self.ver_memory_files()?
        } else {
            if self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false) {
                self.save()?;
            }
            self.ver_disk_files()?
        };
        let hashes = self.ver_store_files(&files)?;
        let head = st.head.as_ref().and_then(|h| st.versions.iter().find(|v| &v.id == h));
        let always = matches!(kind, VerKind::Verworfen | VerKind::Freigabe);
        if !always && head.map(|h| h.files == hashes).unwrap_or(false) {
            // nichts Neues; eine Marke kommt trotzdem an den Kopf
            if let (Some(t), Some(h)) = (tag, st.head.clone()) {
                if let Some(v) = st.versions.iter_mut().find(|v| v.id == h) {
                    v.tag = Some(t);
                }
                self.ver_write(&st)?;
            }
            if let Some(r) = root {
                // nichts geändert seit dem Öffnen: der erste Stand ist die Version (mit dem Text, den der Nutzer gab)
                let r = match kind {
                    VerKind::Stand => {
                        let v = st.versions.iter_mut().find(|v| v.id == r.id).expect("eben angelegt");
                        v.kind = VerKind::Stand;
                        v.message = message.to_string();
                        v.clone()
                    }
                    _ => r,
                };
                self.ver_write(&st)?;
                return Ok(Some(r));
            }
            return Ok(None);
        }
        // gleiche Sekunde wie der Vorgänger: eine Sekunde später, damit die Reihenfolge im Baum eindeutig bleibt
        let t = now().max(head.map(|h| h.time + 1).unwrap_or(0));
        let v = new_version(&st, kind, message, author, ai, tag, hashes, t);
        if move_head || st.head.is_none() {
            st.head = Some(v.id.clone());
        }
        st.versions.push(v.clone());
        self.ver_write(&st)?;
        Ok(Some(v))
    }

    /// „Version festhalten“ mit eigenem Text.
    pub fn ver_save(&mut self, message: &str) -> Result<VerOut, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let text = message.trim();
        let text = if text.is_empty() { "Stand festgehalten" } else { text };
        match self.ver_commit(VerKind::Stand, text, "Du", false, None, true)? {
            Some(v) => Ok(self.ver_out(format!("Version {} festgehalten.", short(&v.id)), vec![])),
            None => Ok(self.ver_out("Keine Änderungen seit der letzten Version.", vec![])),
        }
    }

    /// Nach einem Ereignis (KI, Freigabe) still festhalten; ein Fehler wird zur Meldung, nie zum Abbruch.
    pub(crate) fn ver_note(&mut self, kind: VerKind, message: &str, author: &str, ai: bool, tag: Option<String>, move_head: bool) -> Option<String> {
        if self.ver_dir().is_none() {
            return None;
        }
        match self.ver_commit(kind, message, author, ai, tag, move_head) {
            Ok(_) => None,
            Err(e) => Some(format!("Version nicht festgehalten: {e}")),
        }
    }

    // -------------------------------------------------------------- zurückholen

    /// Holt Version `id` zurück: Schemadateien und Anlagenmodell auf der Platte ersetzen, Schema neu laden. Was seit der
    /// letzten Version geändert wurde, wird vorher als Version gesichert. Danach ist `id` der Kopf: wer weiterarbeitet,
    /// beginnt dort einen Zweig. Rückgängig-Schritte gehen dabei verloren (das Schema wird neu geladen).
    pub fn ver_restore(&mut self, id: &str) -> Result<VerOut, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let st = self.ver_read()?;
        let v = st.versions.iter().find(|v| v.id == id || (id.len() >= 4 && v.id.starts_with(id))).cloned().ok_or_else(|| format!("Version „{id}“ gibt es nicht."))?;
        if st.head.as_deref() == Some(v.id.as_str()) && !self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false) {
            let same = self.ver_disk_files().ok().map(|f| f.iter().all(|(n, d)| v.files.get(n).map(|h| *h == digest(d)).unwrap_or(false)) && f.len() == v.files.len()).unwrap_or(false);
            if same {
                return Ok(self.ver_out(format!("Version {} ist schon der aktuelle Stand.", short(&v.id)), vec![]));
            }
        }
        // erst alles lesen und prüfen: ein fehlendes Objekt ändert nichts
        let mut data: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for (name, h) in &v.files {
            data.insert(name.clone(), self.ver_object(h)?);
        }
        if !data.keys().any(|n| n == "main.ewm") {
            return Err(format!("Version {} enthält kein Schema.", short(&v.id)));
        }
        // ungesicherte Arbeit festhalten (der Kopf rückt darauf, dann weiter auf die gewählte Version)
        self.ver_commit(VerKind::Auto, "Vor dem Zurückholen gesichert", "Du", false, None, true)?;
        let dir = self.proj_dir().ok_or("Versionen gibt es nur in Projekten (.ewf).")?;
        let path = self.path.clone().ok_or("Kein Schema geöffnet.")?;
        for (name, d) in &data {
            let target = if name == SIDECAR { msproject::kproject::sidecar_path(&path) } else { dir.join(name) };
            write_atomic(&target, d).map_err(|e| format!("{}: {e}", target.display()))?;
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if is_schema_file(&name) && !data.contains_key(&name) {
                    std::fs::remove_file(e.path()).map_err(|er| format!("{name}: {er}"))?;
                }
            }
        }
        let fresh = Workspace::open(&path);
        if !fresh.is_open() {
            return Err(format!("Version zurückgeholt, das Schema liess sich aber nicht neu laden: {}", fresh.error.clone().unwrap_or_default()));
        }
        self.replace_with(fresh);
        // der Stand vor dem Zurückholen steht in den Versionen: keine Sicherungskopie des Ordners beim nächsten Speichern
        if let Some(s) = self.session.as_mut() {
            s.mark_backed_up();
        }
        self.touch_all();
        let mut st = self.ver_read()?;
        st.head = Some(v.id.clone());
        self.ver_write(&st)?;
        let ch = all_pages(self);
        Ok(self.ver_out(format!("Version {} zurückgeholt: {}. Wer jetzt weiterarbeitet, beginnt einen Zweig.", short(&v.id), v.message), ch))
    }

    // -------------------------------------------------------------- Anzeige

    pub fn versions(&self) -> VerInfo {
        if self.ver_dir().is_none() {
            return VerInfo { message: "Versionen gibt es nur in Projekten (.ewf).".into(), ..Default::default() };
        }
        let dirty = self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false);
        match self.ver_read() {
            Ok(st) => {
                let (rows, lanes) = layout(&st);
                VerInfo { available: true, message: String::new(), head: st.head.clone(), dirty, lanes, rows }
            }
            Err(e) => VerInfo { available: true, message: e, dirty, ..Default::default() },
        }
    }

    pub(crate) fn ver_out(&self, message: impl Into<String>, changed: Vec<i64>) -> VerOut {
        VerOut { message: message.into(), changed, info: self.versions() }
    }
}

/// Kurzer Text für den Baum: der erste Satz, höchstens 72 Zeichen.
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

fn new_version(st: &VerStore, kind: VerKind, message: &str, author: &str, ai: bool, tag: Option<String>, files: BTreeMap<String, String>, time: u64) -> Version {
    let parent = st.head.clone();
    let old = parent.as_ref().and_then(|p| st.versions.iter().find(|v| &v.id == p)).map(|v| &v.files);
    let (pages, project) = changes(old, &files);
    let mut seed = format!("{}|{:?}|{message}|{author}|{time}|{}", parent.clone().unwrap_or_default(), kind, st.versions.len());
    for (n, h) in &files {
        seed.push_str(n);
        seed.push_str(h);
    }
    let mut id = digest(seed.as_bytes())[..12].to_string();
    while st.versions.iter().any(|v| v.id == id) {
        id = digest(format!("{seed}{id}").as_bytes())[..12].to_string();
    }
    Version { id, parents: parent.into_iter().collect(), kind, message: message.to_string(), author: author.to_string(), ai, time, files, pages, project, tag }
}

/// Kurzform einer Kennung (7 Zeichen, wie Git).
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

// ------------------------------------------------------------------ Befehl

/// `ver.save`: Version festhalten. Argument: der Text (leer = „Stand festgehalten“).
pub fn ver_save_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    match w.ver_save(arg.unwrap_or("")) {
        Ok(o) => crate::out::ok(w, o.message, vec![]),
        Err(e) => crate::out::no(w, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ver(id: &str, parent: Option<&str>, time: u64) -> Version {
        Version { id: id.into(), parents: parent.map(|p| vec![p.to_string()]).unwrap_or_default(), time, ..Default::default() }
    }

    #[test]
    fn eine_linie() {
        let st = VerStore { v: 1, head: Some("c".into()), versions: vec![ver("a", None, 1), ver("b", Some("a"), 2), ver("c", Some("b"), 3)] };
        let (rows, w) = layout(&st);
        assert_eq!(w, 1);
        assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        assert!(rows.iter().all(|r| r.lane == 0 && r.through.is_empty() && r.joins.is_empty()));
        assert_eq!(rows.iter().map(|r| (r.up, r.down)).collect::<Vec<_>>(), [(false, true), (true, true), (true, false)]);
        assert!(rows[0].head);
    }

    #[test]
    fn zweig_und_verworfener_vorschlag() {
        // a → b → c (Hauptlinie), b → x (verworfen), a → d (Zweig nach Zurückholen von a, neuester)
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
        // b sammelt die Spuren von c und x ein, a die von d und b
        assert_eq!(r("b").through, vec![0]);
        assert_eq!(r("b").lane, 1);
        assert_eq!(r("b").joins, vec![2]);
        assert_eq!(r("a").lane, 0);
        assert_eq!(r("a").joins, vec![1]);
        assert!(!r("a").down);
        assert_eq!(w, 3);
    }

    #[test]
    fn geaenderte_blaetter() {
        let a: BTreeMap<String, String> = [("main.ewm", "1"), ("0101.ewd", "2"), ("0102.ewd", "3")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let mut b = a.clone();
        b.insert("0102.ewd".into(), "9".into());
        b.insert("0105.ewd".into(), "5".into());
        b.remove("0101.ewd");
        assert_eq!(changes(Some(&a), &b), (vec![101, 102, 105], false));
        b.insert(SIDECAR.into(), "7".into());
        assert_eq!(changes(Some(&a), &b).1, true);
    }

    #[test]
    fn erster_satz() {
        assert_eq!(headline("Nummeriere die Klemmen. Prüfe danach alles."), "Nummeriere die Klemmen");
        assert_eq!(headline("Kurz"), "Kurz");
        assert!(headline(&"Wort ".repeat(40)).ends_with(" …"));
        assert!(headline(&"Wort ".repeat(40)).chars().count() <= 73);
    }

    #[test]
    fn pruefsumme() {
        assert_eq!(digest(b""), "6c62272e07bb014262b821756295c58d");
        assert_ne!(digest(b"a"), digest(b"b"));
        assert_eq!(digest(b"kloxy").len(), 32);
    }
}
