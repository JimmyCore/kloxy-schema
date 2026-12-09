//! Translating (`proj.translate`): replaces fixed texts with a table `Texte_xx.txt`. The tables are
//! `kxdocs::project`; `projdata` passes the names of this module on.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::docs::projdata::{ai_origin, company_dir, path_allowed, path_guard};
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::project::{self as pd, TransResult, TransTable};
use kxewf::session::tables::Translation;
use std::path::{Path, PathBuf};

impl Workspace {
    /// The table for an input: file path, short name (`en`), file name or language („Englisch“).
    pub fn translation_find(&self, which: &str) -> Result<(TransTable, Translation), String> {
        let q = which.trim();
        // a file path from an AI call counts only in the allowed folders (otherwise: search by name)
        let path = (Path::new(q).is_file() && path_guard(self, q).is_ok()).then(|| Path::new(q));
        pd::find_table(q, path, &crate::docs::projtrans::translation_tables())
    }

    /// Replaces fixed texts (`Text`, `Text_lck`) with the table; `back` translates back with the reversed table.
    /// One undo step; without a hit none.
    pub fn translate_apply(&mut self, table: &Translation, back: bool) -> Result<TransResult, String> {
        if self.doc.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let tr = if back { table.reversed() } else { table.clone() };
        self.doc.checkpoint();
        match self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft").translate_texts(&tr) {
            Ok((0, unknown)) => {
                self.doc.drop_checkpoint();
                Ok(TransResult::new(0, unknown))
            }
            Ok((n, unknown)) => {
                self.doc.touch_all();
                Ok(TransResult::new(n, unknown))
            }
            Err(e) => {
                self.rollback();
                Err(format!("Übersetzen fehlgeschlagen: {e}"))
            }
        }
    }
}

impl Document {
    /// Texts of the sheets the table does not know (to complete the table).
    pub fn translate_missing(&mut self, table: &Translation) -> Result<Vec<String>, String> {
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        s.untranslated_texts(table).map_err(|e| e.to_string())
    }

    /// PDF of all sheets with translated texts; the schema stays untouched. Returns the number of sheets.
    pub fn translate_export_pdf(&mut self, table: &Translation, to: &Path) -> Result<usize, String> {
        let nums = self.page_nums();
        let mut pages = Vec::new();
        for n in nums {
            let items = pd::translated_items(&self.page_items(n), table);
            let Some(h) = self.session.as_ref().and_then(|s| s.doc(n)).map(|d| d.header()) else { continue };
            pages.push(kxewf::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items });
        }
        std::fs::write(to, kxewf::pdf::to_pdf(&pages)).map_err(|e| format!("PDF konnte nicht geschrieben werden: {e}"))?;
        Ok(pages.len())
    }
}

/// All tables `Texte_*.txt` in the company folder and beside the symbol library (`MacSchema_Package`).
pub fn translation_tables() -> Vec<TransTable> {
    let lib = crate::base::symbols::library_paths().first().cloned();
    pd::tables_in(&pd::table_roots(&company_dir(), lib.as_deref()))
}

/// `proj.translate` (translate). Without an argument: the tables there are as a message. Otherwise
/// `sprache=en` (short name, language, file name or path) and `aktion=ersetzen` (default, replace in the schema),
/// `zurück` (`richtung=zurück` or `aktion=zurück`: with the reversed table), `fehlend` (texts the table does not
/// know; with `ziel=<file.csv>` as CSV for the translation) or `pdf` (`ziel=<file.pdf>`, the schema stays as it
/// is). Device tags, articles and connections stay, only fixed texts are replaced.
pub fn proj_translate(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let which = get(&args, &["sprache", "tabelle", "datei", "language"])
        .map(str::to_string)
        .or_else(|| args.iter().find(|(k, v)| k.is_empty() && !["zurück", "zurueck", "fehlend", "pdf", "ersetzen"].contains(&v.to_lowercase().as_str())).map(|(_, v)| v.clone()));
    let Some(which) = which else {
        let t = crate::docs::projtrans::translation_tables();
        return if t.is_empty() {
            out(w, true, "Keine Übersetzungstabellen (Texte_xx.txt) gefunden. Eine Datei kann mit „sprache=<Pfad>“ gewählt werden.", vec![])
        } else {
            out(w, true, format!("Übersetzungstabellen: {}.", t.iter().map(|t| format!("{} ({}, {} Einträge)", t.id, t.language, t.entries)).collect::<Vec<_>>().join("; ")), vec![])
        };
    };
    // AI calls: table path and target only in allowed folders (a bare short name or name is no path)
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
                    let ch = w.doc.page_nums();
                    let sample = if r.unknown_sample.is_empty() { String::new() } else { format!(" (z. B. {})", r.unknown_sample.iter().take(3).cloned().collect::<Vec<_>>().join(", ")) };
                    out(w, true, format!("{} Texte {} ({}), {} Texte unbekannt{sample}.", r.replaced, if back { "zurückübersetzt" } else { "übersetzt" }, info.language, r.unknown), ch)
                }
                Err(e) => out(w, false, e, vec![]),
            }
        }
        "fehlend" | "fehlende" => match w.doc.translate_missing(&table) {
            Ok(list) => {
                if let Some(f) = target {
                    let mut text = String::from("\u{feff}");
                    for r in std::iter::once(vec!["Deutsch".to_string(), table.language.clone()]).chain(list.iter().map(|t| vec![t.clone(), String::new()])) {
                        text.push_str(&r.iter().map(|c| kxewf::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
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
            match w.doc.translate_export_pdf(&table, &f) {
                Ok(n) => out(w, true, format!("PDF ({}) exportiert: {n} Blätter → {}", info.language, f.display()), vec![]),
                Err(e) => out(w, false, e, vec![]),
            }
        }
        other => out(w, false, format!("Unbekannte Aktion „{other}“: ersetzen, zurück, fehlend oder pdf."), vec![]),
    }
}
