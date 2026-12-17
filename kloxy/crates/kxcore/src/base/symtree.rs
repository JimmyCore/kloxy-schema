//! Baum der Symbolbibliotheken für den Symbol-Explorer (linke Spalte, Reiter „Symbole“):
//! Bibliothek › Gruppe (Sektor der Bibliothek) › Untergruppe › Symbol, mit Anzahl je Knoten. Jedes Symbol trägt seine
//! Fachgruppe (`kxsdk::api::symbols::groups`): der Explorer zeigt die Fachgruppen, die Bibliotheken nur als Ablage.
//! Symbole einer Familie (`kxsdk::api::symbols::family`) tragen deren erste Kennung: der Explorer zeigt sie als eine Zeile.
//! Die Bibliotheken stehen in der Reihenfolge der Einstellung (`kxsdk::api::symbols::libs`; ohne sie: Firma Elektro, andere
//! eigene, fremde), mit ihrem eigenen Namen; ausgeschaltete fehlen. Fremde Symbole mit eigener Fassung tragen `shadowed`:
//! die Fachgruppen zeigen nur das eigene, die Ablage alle. Favoriten und Zuletzt verwendet liefert [`lists`] (aus den Einstellungen `symbols.favs/recent`
//! und den in dieser Sitzung gesetzten Symbolen).

use super::symbols::SymbolBook;
use kxsdk::api::symbols::find::Prepared;
use kxsdk::api::tools::SymInfo;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

/// So viele zuletzt verwendete Symbole hält der Explorer (wie `settings::sanitize`).
pub const RECENT_MAX: usize = 24;

/// Ein Symbol im Baum.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TreeSym {
    /// Bibliotheks-Id, z. B. `ETM019`
    pub id: String,
    pub name: String,
    /// Art des Symbols (`MGer_M`), leer bei reiner Grafik
    pub kind: String,
    /// Kennbuchstabe aus der Art (`M`), leer, wenn die Art keinen nennt
    pub letter: String,
    /// Art in Worten (Gerät, Kontakt, Klemme …), leer, wenn unbekannt
    pub art: String,
    pub device: bool,
    /// Zahl der Anschlüsse
    pub pins: usize,
    /// Prinzip-Symbol (HLK) statt Elektro-Symbol
    pub principle: bool,
    /// Fachgruppe (`antriebe`, `schutz` …)
    pub fach: String,
    /// Familie: Kennung ihrer ersten Variante, leer, wenn das Symbol allein steht
    pub family: String,
    /// Name der Familie («Schütz»)
    pub family_title: String,
    /// Name der Variante in der Familie («-11»)
    pub variant: String,
    /// eine eigene Bibliothek hat das Symbol in eigener Fassung (Kennung): nur in der Ablage, nicht in den Fachgruppen
    pub shadowed: String,
}

/// Eine Fachgruppe für den Explorer.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct FachInfo {
    pub key: String,
    pub title: String,
    pub principle: bool,
    pub hint: String,
    /// nur zeigen, wenn man danach sucht oder aufklappt (Schrankansichten)
    pub aside: bool,
}

/// Untergruppe einer Bibliothek (`_index.txt` im Sektor).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TreeGroup {
    pub code: String,
    /// Name, sonst der Code
    pub name: String,
    pub syms: Vec<TreeSym>,
}

/// Gruppe einer Bibliothek (Sektor, z. B. „Elektrotechnik“).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TreeSector {
    pub code: String,
    pub name: String,
    pub groups: Vec<TreeGroup>,
    /// Zahl der Symbole darin
    pub count: usize,
}

/// Eine Bibliothek.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TreeLib {
    /// Name der Bibliothek (Ordnername ohne `.ewl`)
    pub name: String,
    /// Beschriftung im Baum: der eigene Name der Einstellung, sonst der Ordnername (die mitgelieferte: «Grundsymbole»)
    pub label: String,
    pub path: String,
    /// eigene Bibliothek (Firmenordner oder «Firma …»)
    pub company: bool,
    pub sectors: Vec<TreeSector>,
    pub count: usize,
}

/// Der ganze Baum.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct SymTree {
    pub libs: Vec<TreeLib>,
    /// alle Fachgruppen in der Reihenfolge des Explorers
    pub fach: Vec<FachInfo>,
    /// Zahl aller Symbole
    pub total: usize,
}

/// Favoriten und zuletzt verwendete Symbole (Ids, neueste zuerst).
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct SymLists {
    pub favs: Vec<String>,
    pub recent: Vec<String>,
    /// Stand der Bibliotheken (`symbols::rev`): ändert er sich, holt die Oberfläche Baum und Vorschaubilder neu
    pub rev: u64,
}

/// Kennbuchstabe und Art in Worten aus der Symbol-Art: `MGer_M` → („M“, „Gerät“), `mKon_K` → („K“, „Kontakt“).
/// Arten ohne Unterstrich (Grafik, Zahlen) geben zwei leere Texte.
pub fn kind_parts(kind: &str) -> (String, String) {
    let k = kind.trim();
    let Some((head, tail)) = k.split_once('_') else { return (String::new(), String::new()) };
    // Kennbuchstabe nach Norm: ein Buchstabe (`MGer_M`); Kontakt-Arten wie `mKon_NC` nennen keinen
    let letter = if tail.len() == 1 && tail.chars().all(|c| c.is_ascii_alphabetic()) { tail.to_ascii_uppercase() } else { String::new() };
    let art = match head.get(1..) {
        Some("Ger") => "Gerät",
        Some("Kon") => "Kontakt",
        Some("Kle") => "Klemme",
        Some("Kab") => "Kabel",
        Some("Abb") => "Abgang",
        Some("Com") => "Gehäuse",
        Some("Mod") => "Modul",
        _ => "",
    };
    (letter, art.to_string())
}

fn tree_sym(s: &SymInfo, p: &Prepared, idx: &[SymInfo]) -> TreeSym {
    let (letter, art) = kind_parts(&s.kind);
    let fam = p.family.as_ref();
    TreeSym {
        id: s.id.clone(),
        name: s.name.trim().to_string(),
        kind: s.kind.trim().to_string(),
        letter,
        art,
        device: s.device,
        pins: s.pins.len(),
        principle: p.principle,
        fach: p.fach.into(),
        family: fam.map(|m| idx[m.head].id.clone()).unwrap_or_default(),
        family_title: fam.map(|m| m.title.clone()).unwrap_or_default(),
        variant: fam.map(|m| m.label.clone()).unwrap_or_default(),
        shadowed: p.shadowed_by.map(|j| idx[j].id.clone()).unwrap_or_default(),
    }
}

/// Baum aller Bibliotheken des Symbolbuchs. Symbole, deren Datei sich nicht lesen lässt, fehlen (wie im Index);
/// leere Untergruppen und Gruppen fallen weg.
pub fn tree(book: &mut dyn SymbolBrowser) -> SymTree {
    book.explorer()
}

pub trait SymbolBrowser: kxsdk::api::symbols::SymbolLibrary {
    fn explorer(&mut self) -> SymTree;
    fn search_symbols(&mut self, query: &str, principle: Option<bool>, max: usize) -> Vec<super::symbols::SymHit>;
}

impl SymbolBrowser for SymbolBook {
    fn explorer(&mut self) -> SymTree {
        library_tree(self)
    }

    fn search_symbols(&mut self, query: &str, principle: Option<bool>, max: usize) -> Vec<super::symbols::SymHit> {
        self.find_symbols(query, principle, max)
    }
}

fn library_tree(book: &mut SymbolBook) -> SymTree {
    let idx = book.index();
    let prep = book.prepared();
    let by_path: HashMap<&Path, (&SymInfo, &Prepared)> = idx.iter().zip(prep.iter()).map(|(s, p)| (s.path.as_path(), (s, p))).collect();
    let arranged = book.arranged();
    let mut libs: Vec<(usize, TreeLib)> = Vec::new();
    for (lib, arr) in book.libraries().iter().zip(&arranged) {
        if arr.off {
            continue;
        }
        let mut sectors = Vec::new();
        for sec in &lib.sectors {
            let mut groups = Vec::new();
            for g in &sec.groups {
                let syms: Vec<TreeSym> = g.items.iter().filter_map(|item| by_path.get(lib.path_of(&sec.code, &g.code, item).as_path()).map(|(s, p)| tree_sym(s, p, &idx))).collect();
                if !syms.is_empty() {
                    let name = if g.name.trim().is_empty() { g.code.clone() } else { g.name.trim().to_string() };
                    groups.push(TreeGroup { code: g.code.clone(), name, syms });
                }
            }
            let count = groups.iter().map(|g| g.syms.len()).sum();
            if count > 0 {
                let name = if sec.name.trim().is_empty() { sec.code.clone() } else { sec.name.trim().to_string() };
                sectors.push(TreeSector { code: sec.code.clone(), name, groups, count });
            }
        }
        let count = sectors.iter().map(|s| s.count).sum();
        if count > 0 {
            libs.push((
                arr.rank,
                TreeLib { name: lib.name.clone(), label: arr.name.clone(), path: lib.root.to_string_lossy().to_string(), company: super::symbols::is_own_library(&lib.root), sectors, count },
            ));
        }
    }
    libs.sort_by_key(|(rank, _)| *rank);
    let libs: Vec<TreeLib> = libs.into_iter().map(|(_, l)| l).collect();
    let total = libs.iter().map(|l| l.count).sum();
    let fach = kxsdk::api::symbols::groups::FACH.iter().map(|f| FachInfo { key: f.key.into(), title: f.title.into(), principle: f.principle, hint: f.hint.into(), aside: f.aside }).collect();
    SymTree { libs, fach, total }
}

/// Zuletzt verwendet: die Symbole dieser Sitzung (neueste zuerst) vor den gespeicherten, ohne Doppelte, höchstens `max`.
pub fn merge_recent(session: &[String], saved: &[String], max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in session.iter().chain(saved) {
        let id = id.trim();
        if !id.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(id)) {
            out.push(id.to_string());
        }
    }
    out.truncate(max);
    out
}

/// Favorit setzen (`on`) oder entfernen; neue Favoriten kommen ans Ende.
pub fn toggle_fav(favs: &[String], id: &str, on: bool) -> Vec<String> {
    let id = id.trim();
    let mut out: Vec<String> = favs.iter().filter(|f| !f.eq_ignore_ascii_case(id)).cloned().collect();
    if on && !id.is_empty() {
        out.push(id.to_string());
    }
    out
}

/// Favoriten und Zuletzt für den Explorer. `session`: die in dieser Sitzung gesetzten Symbole (`SymbolBook::recent`).
/// Weicht die zusammengeführte Liste von der gespeicherten ab, kommt sie in die Einstellungen (bleibt über den Neustart).
pub fn lists(session: &[String]) -> SymLists {
    let (favs, saved) = (crate::settings::SYMBOLS_FAVS.value(), crate::settings::SYMBOLS_RECENT.value());
    let recent = merge_recent(session, &saved, RECENT_MAX);
    if recent != saved {
        // ein Fehler beim Schreiben der Datei ist nicht schlimm: die Liste gilt für die Sitzung
        let _ = crate::settings::SYMBOLS_RECENT.record(recent.clone());
    }
    SymLists { favs, recent, rev: super::symbols::rev() }
}

/// Favorit umschalten und speichern; liefert die neuen Listen.
pub fn set_fav(session: &[String], id: &str, on: bool) -> Result<SymLists, String> {
    let favs = toggle_fav(&crate::settings::SYMBOLS_FAVS.value(), id, on);
    crate::settings::SYMBOLS_FAVS.record(favs)?;
    Ok(lists(session))
}

/// Ein Symbol in der Rollentabelle.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RoleSym {
    pub id: String,
    pub name: String,
}

/// Eine Rolle mit ihrem Symbol (Einstellungen › Firmenstandard › Symbole, Bauteile-Leiste).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RoleRow {
    /// Schlüssel (`klemme.erste`)
    pub key: String,
    pub label: String,
    pub principle: bool,
    /// das Symbol, das heute gilt; `None`: keines in den Bibliotheken
    pub current: Option<RoleSym>,
    /// das Symbol ohne Wahl des Firmenstandards (Vorgabe)
    pub default: Option<RoleSym>,
    /// Symbole, die in Frage kommen (nur mit `choices`)
    pub choices: Vec<RoleSym>,
}

fn role_sym(s: &SymInfo) -> RoleSym {
    RoleSym { id: s.id.clone(), name: s.name.trim().to_string() }
}

/// Alle Rollen mit ihrem Symbol nach der Wahl des Firmenstandards; mit `choices` auch die Auswahl je Rolle.
pub fn roles(book: &mut SymbolBook, choices: bool) -> Vec<RoleRow> {
    use kxsdk::api::symbols::roles::{choices as candidates, resolve, ROLES};
    let chosen = book.chosen_roles().clone();
    let none = Default::default();
    let idx = book.index();
    ROLES
        .iter()
        .map(|r| RoleRow {
            key: r.key.into(),
            label: r.label.into(),
            principle: r.principle,
            current: resolve(&idx, &chosen, r.key).map(role_sym),
            default: resolve(&idx, &none, r.key).map(role_sym),
            choices: if choices { candidates(&idx, &chosen, r.key, 200).into_iter().map(role_sym).collect() } else { vec![] },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::library::{GroupContent, LibraryContent};

    #[test]
    fn roles_follow_the_standard_and_offer_terminals_of_the_same_kind() {
        let dir = std::env::temp_dir().join(format!("kloxy-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let lib = kxsdk::api::library::electrical::create_electro_library(&dir, kxadapter::ewf::write_library).unwrap();
        let mut book = SymbolBook::load(&[lib]);
        book.set_roles(Default::default());
        let rows = roles(&mut book, true);
        let row = |rows: &[RoleRow], k: &str| rows.iter().find(|r| r.key == k).cloned().unwrap();
        let first = row(&rows, "klemme.erste");
        assert_eq!(first.current.as_ref().unwrap().id, "FEX001");
        assert_eq!(first.current, first.default);
        assert_eq!(first.choices.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["FEX001"], "nur erste Klemmen (MKle_X)");
        let next = row(&rows, "klemme.folgende");
        assert!(next.choices.iter().any(|c| c.id == "FEX003") && next.choices.iter().all(|c| c.id != "FEX001"));
        // Wahl im Standard: folgende Klemme = Klemme N; ein Motor als Klemme gilt nicht
        let mut chosen = std::collections::BTreeMap::new();
        chosen.insert("klemme.folgende".to_string(), "FEX003".to_string());
        chosen.insert("klemme.erste".to_string(), "FEM001".to_string());
        book.set_roles(chosen);
        let rows = roles(&mut book, false);
        assert_eq!(row(&rows, "klemme.folgende").current.unwrap().id, "FEX003");
        assert_eq!(row(&rows, "klemme.folgende").default.unwrap().id, "FEX002");
        assert_eq!(row(&rows, "klemme.erste").current.unwrap().id, "FEX001");
        assert!(row(&rows, "klemme.erste").choices.is_empty());
        assert_eq!(book.role("klemme.folgende").unwrap().id, "FEX003");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kind_parts_reads_letter_and_art() {
        assert_eq!(kind_parts("MGer_M"), ("M".into(), "Gerät".into()));
        assert_eq!(kind_parts("mKon_K"), ("K".into(), "Kontakt".into()));
        assert_eq!(kind_parts("mKle_X"), ("X".into(), "Klemme".into()));
        assert_eq!(kind_parts("MCom_A"), ("A".into(), "Gehäuse".into()));
        assert_eq!(kind_parts("lMod_000"), ("".into(), "Modul".into()));
        assert_eq!(kind_parts("mKon_NC"), ("".into(), "Kontakt".into()));
        assert_eq!(kind_parts("5_3"), ("".into(), "".into()));
        assert_eq!(kind_parts(""), ("".into(), "".into()));
        assert_eq!(kind_parts("typ"), ("".into(), "".into()));
    }

    #[test]
    fn recent_merges_session_first_without_duplicates() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(merge_recent(&s(&["B", "A"]), &s(&["A", "C", "b"]), 10), s(&["B", "A", "C"]));
        assert_eq!(merge_recent(&s(&[]), &s(&["A", " ", "C"]), 1), s(&["A"]));
        assert_eq!(toggle_fav(&s(&["A", "B"]), "a", false), s(&["B"]));
        assert_eq!(toggle_fav(&s(&["A", "B"]), "C", true), s(&["A", "B", "C"]));
        assert_eq!(toggle_fav(&s(&["A", "B"]), "A", true), s(&["B", "A"]));
    }

    fn lib(dir: &Path, name: &str, sector: (&str, &str)) -> std::path::PathBuf {
        let syms = kxsdk::api::library::principle::symbols();
        let (a, b) = syms.split_at(3);
        let groups = vec![GroupContent::new("A", "Armaturen", a.to_vec()), GroupContent::new("B", "", b.to_vec())];
        kxadapter::ewf::write_library(dir, &LibraryContent::new(name, sector, groups)).unwrap()
    }

    #[test]
    fn tree_puts_own_libraries_first_follows_the_setting_and_counts_every_node() {
        let dir = std::env::temp_dir().join(format!("kxcore-symtree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let other = lib(&dir, "Andere", ("AN", "Andere Technik"));
        let kasten = lib(&dir, kxsdk::api::library::boxes::LIB_NAME, ("FK", "Firma Kasten"));
        let mut book = SymbolBook::load(&[other.clone(), kasten.clone()]);
        let t = tree(&mut book);
        assert_eq!(t.libs.len(), 2);
        assert_eq!(t.libs[0].name, "Firma Kasten");
        assert!(t.libs[0].company && !t.libs[1].company);
        // Firma Elektro steht vor allen anderen
        let elektro = kxsdk::api::library::electrical::create_electro_library(&dir, kxadapter::ewf::write_library).unwrap();
        let mut all = SymbolBook::load(&[other, kasten, elektro]);
        let order = |b: &mut SymbolBook| tree(b).libs.iter().map(|l| l.label.clone()).collect::<Vec<_>>();
        assert_eq!(order(&mut all), ["Firma Elektro", "Firma Kasten", "Andere"]);
        // Einstellung: «Andere» zuerst und umbenannt, die alte Kasten-Bibliothek aus (fehlt im Baum)
        let pref = |key: &str, name: &str, off: bool| kxsdk::api::symbols::libs::LibPref { key: key.into(), name: name.into(), off, ..Default::default() };
        all.set_library_prefs(vec![pref("andere.ewl", "Kunde", false), pref("firma kasten.ewl", "", true)], false);
        assert_eq!(order(&mut all), ["Kunde", "Firma Elektro"]);
        // jede Ebene zählt ihre Symbole, alles zusammen = Index
        assert_eq!(t.total, book.index().len());
        for l in &t.libs {
            assert_eq!(l.count, l.sectors.iter().map(|s| s.count).sum::<usize>());
            for s in &l.sectors {
                assert_eq!(s.count, s.groups.iter().map(|g| g.syms.len()).sum::<usize>());
            }
        }
        let g = &t.libs[0].sectors[0].groups;
        assert_eq!((g[0].name.as_str(), g[0].syms.len()), ("Armaturen", 3));
        // Untergruppe ohne Namen: der Code
        assert_eq!(g[1].name, "B");
        let first = &g[0].syms[0];
        assert!(first.id.starts_with("FKA") && !first.name.is_empty());
        // jede Id findet das Symbolbuch wieder (Klick und Ziehen setzen über die Id)
        for s in t.libs.iter().flat_map(|l| &l.sectors).flat_map(|s| &s.groups).flat_map(|g| &g.syms) {
            assert!(book.find(&s.id).is_some(), "{}", s.id);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tree_of_the_shipped_library_matches_its_index() {
        let Some(p) = super::super::symbols::library_paths().into_iter().find(|p| p.to_string_lossy().ends_with("Symbols.ewl")) else { return };
        let mut book = SymbolBook::load(&[p]);
        let t = tree(&mut book);
        assert_eq!(t.total, book.index().len());
        assert_eq!(t.libs[0].label, "Grundsymbole");
        assert!(t.libs[0].sectors.iter().any(|s| s.name == "Elektrotechnik"));
    }
}
