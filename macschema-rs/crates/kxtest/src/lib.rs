//! Gemeinsame Testhilfe (Testplan T2, `docs/test-plan.md` Abschnitt 2.3).
//!
//! * Testdaten finden: [`mehrzweckhalle`], [`schema_a3`], [`vendor`]. Fehlen sie, bricht der Test **laut** ab und sagt,
//!   wie man sie wiederherstellt. Ein Test, der bei fehlenden Daten still zurückkehrt, gilt als bestanden und prüft
//!   nichts (so kam im Dezember 2026 ein Fehler unbemerkt nach main, als `vendor/` leer war).
//! * Arbeitskopien: [`Projekt`] kopiert ein Projekt in einen eigenen Temp-Ordner, [`Temp`] ist ein leerer. Beide
//!   löschen sich beim Ende des Tests; `KXTEST_BEHALTEN=1` lässt sie zum Nachsehen liegen.
//!
//! Nur als `dev-dependency`. Hängt von keiner Crate des Programms ab, damit jede Crate sie nutzen kann; den
//! `Workspace` öffnet der Test selbst (`Workspace::open(p.path())`).
//!
//! ```ignore
//! let p = kxtest::Projekt::mehrzweckhalle("verschieben");
//! let mut w = mscore::Workspace::open(p.path());
//! let _firma = mscore::projdata::CompanyDirHere::enter(p.firma());
//! ```

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Wurzel des Repositorys (der Ordner mit `macschema-rs/`, `vendor/`, `marketing/`).
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Datei oder Ordner muss da sein (ein Ordner mit Inhalt), sonst bricht der Test mit einer Anleitung ab.
pub fn require(path: PathBuf, what: &str) -> PathBuf {
    let ok = if path.is_dir() { std::fs::read_dir(&path).map(|mut r| r.next().is_some()).unwrap_or(false) } else { path.is_file() };
    assert!(
        ok,
        "Testdaten fehlen: {what}\n  erwartet: {}\n  Wiederherstellen: docs/test-plan.md, Abschnitt 5 «Testdaten wiederherstellen».\n  Ein Test kehrt bei fehlenden Daten nicht still zurück.",
        path.display()
    );
    path
}

/// Das eigene Beispielprojekt Mehrzweckhalle Nord (`…/stand-3/Mehrzweckhalle_Nord.ewf`), Quelle, nicht kopiert. Für
/// Fachlogik und Werkzeuge der KI (CLAUDE.md).
pub fn mehrzweckhalle() -> PathBuf {
    require(repo().join("marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf"), "Beispielprojekt Mehrzweckhalle Nord (im Repository)")
}

/// Das fremde Beispielschema `Schema_A3.ewf` (MacSchema), Quelle, nicht kopiert. Nur für die EWF-Kompatibilität.
pub fn schema_a3() -> PathBuf {
    require(repo().join("macschema-rs/testdata/Schema_A3.ewf"), "Schema_A3.ewf (nicht im Repository)")
}

/// Datei oder Ordner unter `vendor/ewf/referenz/` (öffentlicher MacSchema-Download, nicht im Repository).
pub fn vendor(rel: &str) -> PathBuf {
    require(repo().join("vendor/ewf/referenz").join(rel), &format!("vendor/ewf/referenz/{rel}"))
}

/// Ordner rekursiv kopieren (ein `.ewf`-Projekt ist ein Ordner).
pub fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap_or_else(|e| panic!("{}: {e}", dst.display()));
    for e in std::fs::read_dir(src).unwrap_or_else(|e| panic!("{}: {e}", src.display())).flatten() {
        let to = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), &to).unwrap_or_else(|err| panic!("{} → {}: {err}", e.path().display(), to.display()));
        }
    }
}

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Eigener leerer Ordner im Temp, eindeutig je Prozess und Aufruf (Tests laufen gleichzeitig); wird beim Drop gelöscht.
pub struct Temp {
    path: PathBuf,
}

impl Temp {
    pub fn new(tag: &str) -> Temp {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join("kxtest").join(format!("{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Temp { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, rel: impl AsRef<Path>) -> PathBuf {
        self.path.join(rel)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        if std::env::var_os("KXTEST_BEHALTEN").is_none() {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// Arbeitskopie eines Projekts in einem eigenen Temp-Ordner (mit der Begleitdatei `.schemagpt.json`, wenn es eine gibt).
pub struct Projekt {
    temp: Temp,
    file: PathBuf,
}

impl Projekt {
    /// Kopie von Mehrzweckhalle Nord.
    pub fn mehrzweckhalle(tag: &str) -> Projekt {
        Projekt::copy_of(&mehrzweckhalle(), tag)
    }

    /// Kopie von `Schema_A3.ewf` (fremd: nur für die EWF-Kompatibilität und ältere Tests).
    pub fn schema_a3(tag: &str) -> Projekt {
        Projekt::copy_of(&schema_a3(), tag)
    }

    /// Kopie eines beliebigen Projektordners `*.ewf`.
    pub fn copy_of(src: &Path, tag: &str) -> Projekt {
        let temp = Temp::new(tag);
        let name = src.file_name().expect("Projektordner hat einen Namen");
        let file = temp.join(name);
        copy_dir(src, &file);
        let sidecar = src.with_extension("schemagpt.json");
        if sidecar.is_file() {
            std::fs::copy(&sidecar, file.with_extension("schemagpt.json")).unwrap_or_else(|e| panic!("{}: {e}", sidecar.display()));
        }
        Projekt { temp, file }
    }

    /// Das kopierte Projekt (`…/Name.ewf`), zum Öffnen.
    pub fn path(&self) -> &Path {
        &self.file
    }

    /// Der Temp-Ordner um das Projekt (für weitere Dateien des Tests).
    pub fn dir(&self) -> &Path {
        self.temp.path()
    }

    /// Ein eigener, leerer Firmenordner neben dem Projekt (angelegt).
    pub fn firma(&self) -> PathBuf {
        let p = self.temp.join("Firma");
        std::fs::create_dir_all(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_has_the_pages_and_the_sidecar_and_goes_away() {
        let dir;
        {
            let p = Projekt::mehrzweckhalle("kopie");
            dir = p.dir().to_path_buf();
            assert!(p.path().join("main.ewm").is_file());
            assert!(p.path().with_extension("schemagpt.json").is_file());
            assert!(p.firma().is_dir());
            assert_ne!(Projekt::mehrzweckhalle("kopie").dir(), p.dir(), "zwei Kopien mit demselben Namen teilen keinen Ordner");
        }
        if std::env::var_os("KXTEST_BEHALTEN").is_none() {
            assert!(!dir.exists(), "Temp-Ordner bleibt nach dem Test nicht liegen");
        }
    }

    #[test]
    #[should_panic(expected = "Testdaten fehlen")]
    fn missing_data_is_loud() {
        require(repo().join("gibt-es-nicht"), "Probe");
    }

    #[test]
    fn empty_folder_counts_as_missing() {
        let t = Temp::new("leer");
        let r = std::panic::catch_unwind(|| require(t.path().to_path_buf(), "leerer Ordner"));
        assert!(r.is_err(), "ein leerer Ordner (z. B. vendor nach dem Verlust) gilt als fehlend");
    }
}
