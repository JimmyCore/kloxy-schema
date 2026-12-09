//! Pfade bei Aufrufen der KI: Allowlist für Befehle, die Dateien lesen oder schreiben. Gehört zu `projdata.rs`;
//! alle öffentlichen Namen gibt `projdata` weiter aus (`kxcore::projdata::path_allowed` usw.).

use crate::docs::projdata::company_dir;
use crate::workspace::Workspace;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ Pfade bei Aufrufen der KI (Allowlist)

thread_local! {
    static AI_ORIGIN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Marke „dieser Befehl kommt von der KI“: solange sie lebt, prüfen die Befehle, die Dateien lesen oder schreiben
/// (`proj.company`, `proj.translate`, `cat.edit`, `lists`, `io.excel`, `io.sheets`, `app.settings`), jeden Pfad mit
/// [`path_allowed`]. Gilt für den Thread, der sie anlegt (der Kern läuft auf einem Thread); Nutzeraufrufe (Menü,
/// Befehlszeile, Dialoge) tragen die Marke nicht und bleiben frei.
///
/// ```ignore
/// let _ki = kxcore::projdata::AiOrigin::enter();
/// exec_arg(w, "proj.company", Some("logobild=C:\\x.png"));
/// ```
pub struct AiOrigin(());

impl AiOrigin {
    pub fn enter() -> AiOrigin {
        AI_ORIGIN.with(|c| c.set(c.get() + 1));
        AiOrigin(())
    }
}

impl Drop for AiOrigin {
    fn drop(&mut self) {
        AI_ORIGIN.with(|c| c.set(c.get().saturating_sub(1)));
    }
}

/// Läuft gerade ein Aufruf der KI (siehe [`AiOrigin`])?
pub fn ai_origin() -> bool {
    AI_ORIGIN.with(|c| c.get() > 0)
}

/// `\\?\C:\x` → `C:\x` (canonicalize liefert unter Windows die Form mit Präfix).
fn plain(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p,
    }
}

/// Der Pfad mit aufgelösten Verknüpfungen: der längste vorhandene Anfang wird kanonisch gemacht, der Rest (noch nicht
/// vorhanden, z. B. die Zieldatei) bleibt hinten dran.
fn resolve(p: &Path) -> PathBuf {
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p.to_path_buf();
    loop {
        if let Ok(c) = std::fs::canonicalize(&cur) {
            let mut r = plain(c);
            for part in rest.iter().rev() {
                r.push(part);
            }
            return r;
        }
        match (cur.file_name().map(|n| n.to_os_string()), cur.parent().map(Path::to_path_buf)) {
            (Some(n), Some(parent)) => {
                rest.push(n);
                cur = parent;
            }
            _ => return p.to_path_buf(),
        }
    }
}

fn lower_parts(p: &Path) -> Vec<String> {
    p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
}

/// Die Ordner, in denen die KI Dateien lesen und schreiben darf: Projektordner, `%APPDATA%\SchemaGPT`, Firmenordner,
/// Katalogordner. Ein Laufwerkswurzel-Ordner zählt nicht (sonst wäre alles erlaubt).
pub fn allowed_roots(w: &Workspace) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dir) = w.doc.path.as_ref().and_then(|f| f.parent()) {
        roots.push(dir.to_path_buf());
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(a).join("SchemaGPT"));
    }
    roots.push(company_dir());
    roots.push(crate::base::settings::catalog_dir());
    roots.into_iter().filter(|r| r.is_absolute() && r.parent().is_some()).map(|r| resolve(&r)).collect()
}

/// Darf die KI diesen Pfad benutzen? Erlaubt sind nur absolute Pfade unterhalb des Projektordners, von
/// `%APPDATA%\SchemaGPT`, des Firmen- oder des Katalogordners. Verboten: relative Pfade, `..`, UNC- und Gerätepfade
/// (`\\server\…`, `\\?\…`), Datenströme (`datei.txt:strom`). Verknüpfungen (Symlinks, Junctions) werden aufgelöst, bevor
/// verglichen wird.
pub fn path_allowed(w: &Workspace, p: &Path) -> Result<(), String> {
    let raw = p.to_string_lossy();
    let t = raw.trim();
    if t.is_empty() {
        return Err("Kein Pfad angegeben.".into());
    }
    let no = |why: &str| Err(format!("Pfad „{t}“ nicht erlaubt: {why}. Die KI darf nur Dateien im Projektordner, in %APPDATA%\\SchemaGPT, im Firmenordner oder im Katalogordner lesen und schreiben."));
    if t.starts_with("\\\\") || t.starts_with("//") {
        return no("Netzwerk- und Gerätepfade sind gesperrt");
    }
    if t.split(['/', '\\']).any(|s| s == "..") || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return no("„..“ ist nicht erlaubt");
    }
    if !Path::new(t).is_absolute() {
        return no("nur absolute Pfade");
    }
    if t.char_indices().any(|(i, c)| c == ':' && i != 1) {
        return no("Doppelpunkt im Namen (Datenstrom)");
    }
    let full = lower_parts(&resolve(Path::new(t)));
    for root in allowed_roots(w) {
        let r = lower_parts(&root);
        if full.len() >= r.len() && full[..r.len()] == r[..] {
            return Ok(());
        }
    }
    no("ausserhalb der erlaubten Ordner")
}

/// Wie [`path_allowed`], aber nur bei einem Aufruf der KI ([`AiOrigin`]); Nutzeraufrufe gehen immer durch.
pub fn path_guard(w: &Workspace, p: &str) -> Result<(), String> {
    if ai_origin() {
        path_allowed(w, Path::new(p))
    } else {
        Ok(())
    }
}
