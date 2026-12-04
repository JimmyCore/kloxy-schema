//! Übersetzen (`proj.translate`): feste Texte mit einer Tabelle `Texte_xx.txt` ersetzen. Gehört zu `projdata.rs`;
//! alle öffentlichen Namen gibt `projdata` weiter.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::docs::projdata::{ai_origin, company_dir, path_allowed, path_guard};
use crate::out::{all_pages, out};
use crate::workspace::Workspace;
use msformat::session::tables::Translation;
use serde::Serialize;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ Übersetzen (proj.translate)

/// Eine Übersetzungstabelle `Texte_xx.txt`.
#[derive(Serialize, Clone, Debug)]
pub struct TransTable {
    /// Kürzel aus dem Dateinamen: `en` für `Texte_en.txt`
    pub id: String,
    pub path: String,
    /// Sprache laut Datei, z. B. „Englisch“
    pub language: String,
    pub entries: usize,
}

/// Ergebnis von „Im Schema ersetzen“ für den Dialog.
#[derive(Serialize, Clone, Debug)]
pub struct TransResult {
    pub replaced: usize,
    pub unknown: usize,
    /// die ersten unbekannten Texte
    pub unknown_sample: Vec<String>,
}

fn table_of(path: &Path) -> Option<TransTable> {
    let t = Translation::load(path).ok()?;
    let name = path.file_stem()?.to_string_lossy().to_string();
    Some(TransTable { id: name.strip_prefix("Texte_").unwrap_or(&name).to_string(), path: path.display().to_string(), language: t.language.clone(), entries: t.pairs.len() })
}

impl Workspace {
    /// Alle Tabellen `Texte_*.txt` im Firmenordner und neben der Symbolbibliothek (`MacSchema_Package`).
    pub fn translation_tables(&self) -> Vec<TransTable> {
        let mut files: Vec<PathBuf> = Vec::new();
        let mut roots: Vec<PathBuf> = vec![company_dir()];
        if let Some(lib) = crate::base::symbols::library_paths().first() {
            for anc in lib.ancestors().take(4) {
                roots.push(anc.join("MacSchema_Package"));
                roots.push(anc.join("MacSchema_Package").join("MacSchema_Pro"));
            }
        }
        for r in roots {
            if let Ok(rd) = std::fs::read_dir(&r) {
                for e in rd.flatten() {
                    let p = e.path();
                    let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if n.starts_with("Texte_") && n.ends_with(".txt") && !files.contains(&p) {
                        files.push(p);
                    }
                }
            }
        }
        files.sort();
        files.iter().filter_map(|p| table_of(p)).collect()
    }

    /// Tabelle zu einer Eingabe: Dateipfad, Kürzel (`en`), Dateiname oder Sprache („Englisch“).
    pub fn translation_find(&self, which: &str) -> Result<(TransTable, Translation), String> {
        let q = which.trim();
        // ein Dateipfad aus einem Aufruf der KI zählt nur in den erlaubten Ordnern (sonst: Suche nach Name)
        let path = if Path::new(q).is_file() && path_guard(self, q).is_ok() {
            PathBuf::from(q)
        } else {
            let tables = self.translation_tables();
            let ql = q.to_lowercase();
            let hit = tables
                .iter()
                .find(|t| t.id.to_lowercase() == ql || t.language.to_lowercase() == ql || Path::new(&t.path).file_name().map(|n| n.to_string_lossy().to_lowercase() == ql).unwrap_or(false));
            match hit {
                Some(t) => PathBuf::from(&t.path),
                None => {
                    let names: Vec<String> = tables.iter().map(|t| format!("{} ({})", t.id, t.language)).collect();
                    return Err(format!("Keine Übersetzungstabelle „{q}“. Vorhanden: {}.", if names.is_empty() { "keine".to_string() } else { names.join(", ") }));
                }
            }
        };
        let t = Translation::load(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let info = table_of(&path).ok_or_else(|| format!("{}: nicht lesbar", path.display()))?;
        Ok((info, t))
    }

    /// Feste Texte (`Text`, `Text_lck`) mit der Tabelle ersetzen; `back` übersetzt mit der umgekehrten Tabelle zurück.
    /// Ein Rückgängig-Schritt; ohne Treffer keiner.
    pub fn translate_apply(&mut self, table: &Translation, back: bool) -> Result<TransResult, String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let tr = if back { table.reversed() } else { table.clone() };
        self.checkpoint();
        match self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft").translate_texts(&tr) {
            Ok((0, unknown)) => {
                self.drop_checkpoint();
                Ok(TransResult { replaced: 0, unknown: unknown.len(), unknown_sample: unknown.into_iter().take(5).collect() })
            }
            Ok((n, unknown)) => {
                self.touch_all();
                Ok(TransResult { replaced: n, unknown: unknown.len(), unknown_sample: unknown.into_iter().take(5).collect() })
            }
            Err(e) => {
                self.rollback();
                Err(format!("Übersetzen fehlgeschlagen: {e}"))
            }
        }
    }

    /// Texte der Blätter, die die Tabelle nicht kennt (zum Ergänzen der Tabelle).
    pub fn translate_missing(&mut self, table: &Translation) -> Result<Vec<String>, String> {
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        s.untranslated_texts(table).map_err(|e| e.to_string())
    }

    /// PDF aller Blätter mit übersetzten Texten; das Schema bleibt unberührt. Liefert die Zahl der Blätter.
    pub fn translate_export_pdf(&mut self, table: &Translation, to: &Path) -> Result<usize, String> {
        let nums = all_pages(self);
        let mut pages = Vec::new();
        for n in nums {
            let items: Vec<msformat::draw::Item> = self
                .page_items(n)
                .iter()
                .cloned()
                .map(|mut it| {
                    if let msformat::draw::Prim::Text { text, .. } = &mut it.prim {
                        if let Some(t) = table.get(&text.replace('\n', " ")) {
                            *text = t.to_string();
                        }
                    }
                    it
                })
                .collect();
            let Some(h) = self.session.as_ref().and_then(|s| s.doc(n)).map(|d| d.header()) else { continue };
            pages.push(msformat::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items });
        }
        std::fs::write(to, msformat::pdf::to_pdf(&pages)).map_err(|e| format!("PDF konnte nicht geschrieben werden: {e}"))?;
        Ok(pages.len())
    }
}

/// `proj.translate` (Übersetzen). Ohne Argument: die vorhandenen Tabellen als Meldung. Sonst
/// `sprache=en` (Kürzel, Sprache, Dateiname oder Pfad) und `aktion=ersetzen` (Vorgabe, im Schema ersetzen),
/// `zurück` (`richtung=zurück` oder `aktion=zurück`: mit der umgekehrten Tabelle), `fehlend` (Texte, die die Tabelle
/// nicht kennt; mit `ziel=<Datei.csv>` als CSV für die Übersetzung) oder `pdf` (`ziel=<Datei.pdf>`, das Schema bleibt
/// unverändert). Bauteilkennzeichen, Artikel und Anschlüsse bleiben, nur feste Texte werden ersetzt.
pub fn proj_translate(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let which = get(&args, &["sprache", "tabelle", "datei", "language"])
        .map(str::to_string)
        .or_else(|| args.iter().find(|(k, v)| k.is_empty() && !["zurück", "zurueck", "fehlend", "pdf", "ersetzen"].contains(&v.to_lowercase().as_str())).map(|(_, v)| v.clone()));
    let Some(which) = which else {
        let t = w.translation_tables();
        return if t.is_empty() {
            out(w, true, "Keine Übersetzungstabellen (Texte_xx.txt) gefunden. Eine Datei kann mit „sprache=<Pfad>“ gewählt werden.", vec![])
        } else {
            out(w, true, format!("Übersetzungstabellen: {}.", t.iter().map(|t| format!("{} ({}, {} Einträge)", t.id, t.language, t.entries)).collect::<Vec<_>>().join("; ")), vec![])
        };
    };
    // Aufrufe der KI: Tabellen-Pfad und Ziel nur in erlaubten Ordnern (ein blosses Kürzel oder ein Name ist kein Pfad)
    if ai_origin() {
        let looks_like_path = which.contains(['/', '\\', ':']) || which.starts_with('.');
        let target = get(&args, &["ziel", "datei_aus", "nach"]);
        for p in [looks_like_path.then_some(which.as_str()), target].into_iter().flatten() {
            if let Err(e) = path_allowed(w, Path::new(p)) {
                return out(w, false, e, vec![]);
            }
        }
    }
    let (info, table) = match w.translation_find(&which) {
        Ok(x) => x,
        Err(e) => return out(w, false, e, vec![]),
    };
    let mut action = get(&args, &["aktion", "art"]).map(|s| s.to_lowercase()).unwrap_or_default();
    for (k, v) in &args {
        let v = v.to_lowercase();
        if k.is_empty() && ["zurück", "zurueck", "fehlend", "pdf", "ersetzen"].contains(&v.as_str()) {
            action = v;
        }
    }
    if get(&args, &["richtung"]).map(|r| r.to_lowercase().starts_with("zur")).unwrap_or(false) {
        action = "zurück".into();
    }
    let target = get(&args, &["ziel", "datei_aus", "nach"]).map(PathBuf::from);
    match action.as_str() {
        "" | "ersetzen" | "zurück" | "zurueck" => {
            let back = action.starts_with("zur");
            match w.translate_apply(&table, back) {
                Ok(r) if r.replaced == 0 => out(w, true, format!("Übersetzen ({}): nichts zu ersetzen, {} Texte unbekannt.", info.language, r.unknown), vec![]),
                Ok(r) => {
                    let ch = all_pages(w);
                    let sample = if r.unknown_sample.is_empty() { String::new() } else { format!(" (z. B. {})", r.unknown_sample.iter().take(3).cloned().collect::<Vec<_>>().join(", ")) };
                    out(w, true, format!("{} Texte {} ({}), {} Texte unbekannt{sample}.", r.replaced, if back { "zurückübersetzt" } else { "übersetzt" }, info.language, r.unknown), ch)
                }
                Err(e) => out(w, false, e, vec![]),
            }
        }
        "fehlend" | "fehlende" => match w.translate_missing(&table) {
            Ok(list) => {
                if let Some(f) = target {
                    let mut text = String::from("\u{feff}");
                    for r in std::iter::once(vec!["Deutsch".to_string(), table.language.clone()]).chain(list.iter().map(|t| vec![t.clone(), String::new()])) {
                        text.push_str(&r.iter().map(|c| msformat::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
                        text.push_str("\r\n");
                    }
                    if let Err(e) = std::fs::write(&f, text) {
                        return out(w, false, format!("CSV konnte nicht geschrieben werden: {e}"), vec![]);
                    }
                    out(w, true, format!("{} fehlende Texte → {}", list.len(), f.display()), vec![])
                } else {
                    out(
                        w,
                        true,
                        format!(
                            "{} Texte kennt die Tabelle {} nicht{}",
                            list.len(),
                            info.language,
                            if list.is_empty() { ".".to_string() } else { format!(": {}", list.iter().take(8).cloned().collect::<Vec<_>>().join(", ")) }
                        ),
                        vec![],
                    )
                }
            }
            Err(e) => out(w, false, e, vec![]),
        },
        "pdf" => {
            let Some(f) = target else { return out(w, false, "Für das PDF fehlt „ziel=<Datei.pdf>“.", vec![]) };
            match w.translate_export_pdf(&table, &f) {
                Ok(n) => out(w, true, format!("PDF ({}) exportiert: {n} Blätter → {}", info.language, f.display()), vec![]),
                Err(e) => out(w, false, e, vec![]),
            }
        }
        other => out(w, false, format!("Unbekannte Aktion „{other}“: ersetzen, zurück, fehlend oder pdf."), vec![]),
    }
}
