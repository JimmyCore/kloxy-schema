//! Bibliotheken verwalten (Plan `docs/symbolbibliothek-plan.md` 3.4, S8.4): Reihenfolge, ein/aus und Name je
//! Bibliothek (Einstellungen `symbols.libraries`), und fremde Symbole, die eine eigene Fassung haben.
//!
//! - **Schlüssel** einer Bibliothek ist ihr Ordnername klein geschrieben (`firma elektro.ewl`): er bleibt, wenn der
//!   Firmenordner umzieht.
//! - **Reihenfolge:** die Bibliotheken der Einstellung in deren Reihenfolge, die übrigen danach nach der Vorgabe (Firma
//!   Elektro, andere eigene, fremde). Sie gilt im Explorer, in der Suche (vor der Güte, wie bisher «eigene vor
//!   fremden») und beim Nachschlagen nach Namen.
//! - **Aus:** die Bibliothek bleibt geladen (gesetzte Symbole, Rollen und Kennungen gelten weiter), wird aber nirgends
//!   angeboten: nicht im Explorer, nicht in der Suche, nicht für die KI.
//! - **Eigene Fassung:** ein fremdes Symbol (Grundsymbole, eingelesene) mit gleicher Art, gleichen Anschlüssen (Name und
//!   Lage) und gleichem Stamm des Namens (`symfamily::split`) wie ein eigenes ist doppelt; die Suche und die Fachgruppen
//!   zeigen nur das eigene, solange die Einstellung es nicht anders will.

use crate::agent_tools::SymInfo;
use crate::symfamily::{split, squash};
use crate::symgroups::Field;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Einstellung je Bibliothek, in den Einstellungen in ihrer Reihenfolge.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct LibPref {
    /// Ordnername klein (`firma elektro.ewl`, siehe [`key_of`])
    pub key: String,
    /// eigener Name; leer: der Ordnername (die mitgelieferte heisst «Grundsymbole»)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// nicht anbieten
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// Elektro oder Prinzip; `auto`: am Namen der Gruppe erkannt
    #[serde(skip_serializing_if = "Field::is_auto")]
    pub field: Field,
}

/// Schlüssel der Bibliothek eines Ordners oder einer Datei darin: der Ordnername `….ewl` klein geschrieben.
pub fn key_of(path: &Path) -> String {
    path.ancestors().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_lowercase()).find(|n| n.ends_with(".ewl")).unwrap_or_default()
}

/// Name der Bibliothek ohne eigene Wahl: der Ordnername ohne `.ewl`, die mitgelieferte heisst «Grundsymbole».
pub fn default_name(path: &Path) -> String {
    let name = path.ancestors().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).find(|n| n.to_lowercase().ends_with(".ewl")).unwrap_or_default();
    let stem = name.get(..name.len().saturating_sub(4)).unwrap_or("").to_string();
    if stem.eq_ignore_ascii_case("symbols") {
        "Grundsymbole".into()
    } else {
        stem
    }
}

/// Rang ohne Einstellung: die eigene Elektro-Bibliothek, dann andere eigene (Firmenordner), dann fremde.
pub fn default_rank(path: &Path, own: bool) -> u8 {
    if key_of(path) == format!("{}.ewl", crate::elektrosymbols::LIB_NAME.to_lowercase()) {
        0
    } else if own {
        1
    } else {
        2
    }
}

/// Eine geladene Bibliothek, wie [`arrange`] sie braucht.
#[derive(Clone, Debug)]
pub struct Lib<'a> {
    pub root: &'a Path,
    /// im Firmenordner
    pub own: bool,
}

/// Was für eine Bibliothek gilt.
#[derive(Clone, Debug, PartialEq)]
pub struct Arranged {
    /// Stelle in der Reihenfolge (0 zuerst)
    pub rank: usize,
    pub name: String,
    pub off: bool,
    pub field: Field,
}

/// Reihenfolge, Name, ein/aus und Fachgebiet je Bibliothek (in der Reihenfolge von `libs`): zuerst die Bibliotheken der Einstellung
/// in deren Reihenfolge, dann die übrigen nach [`default_rank`], bei gleichem Rang in der Ladereihenfolge.
pub fn arrange(libs: &[Lib], prefs: &[LibPref]) -> Vec<Arranged> {
    let keys: Vec<String> = libs.iter().map(|l| key_of(l.root)).collect();
    let pref_at = |k: &str| prefs.iter().position(|p| !p.key.is_empty() && p.key.eq_ignore_ascii_case(k));
    let mut order: Vec<usize> = (0..libs.len()).collect();
    order.sort_by_key(|&i| match pref_at(&keys[i]) {
        Some(p) => (0, p, 0, i),
        None => (1, 0, default_rank(libs[i].root, libs[i].own) as usize, i),
    });
    let mut out: Vec<Arranged> = libs.iter().map(|l| Arranged { rank: 0, name: default_name(l.root), off: false, field: Field::Auto }).collect();
    for (rank, &i) in order.iter().enumerate() {
        out[i].rank = rank;
        if let Some(p) = pref_at(&keys[i]).map(|k| &prefs[k]) {
            out[i].off = p.off;
            out[i].field = p.field;
            if !p.name.trim().is_empty() {
                out[i].name = p.name.trim().to_string();
            }
        }
    }
    out
}

/// Gleiche Lage zweier Anschlüsse (auf 0.5 pt).
fn same_pins(a: &SymInfo, b: &SymInfo) -> bool {
    a.pins.len() == b.pins.len() && a.pins.iter().zip(&b.pins).all(|(p, q)| p.0.trim().eq_ignore_ascii_case(q.0.trim()) && (p.1[0] - q.1[0]).abs() < 0.5 && (p.1[1] - q.1[1]).abs() < 0.5)
}

/// Stamm und Variante eines Namens zum Vergleichen (`symfamily::split`, ohne Bindestriche und Leerzeichen).
fn name_parts(name: &str) -> (String, String) {
    let (stem, rest) = split(name);
    if stem.is_empty() {
        (squash(name), String::new())
    } else {
        (squash(&stem), squash(&rest))
    }
}

/// Ist `a` eine Fassung von `b` (eine Kopie, auch geändert)? Gleiche Art, gleiche Anschlussnamen (Reihenfolge und Lage
/// egal, die Zeichnung darf sich ändern) und gleicher Name ohne «(Kopie)»; eine fehlende Variante passt zu jeder.
pub fn is_version_of(a: &SymInfo, b: &SymInfo) -> bool {
    let pins = |s: &SymInfo| {
        let mut v: Vec<String> = s.pins.iter().map(|p| p.0.trim().to_lowercase()).collect();
        v.sort();
        v
    };
    let bare = |n: &str| {
        let t = n.trim();
        let cut = t.len().saturating_sub(7);
        if t.is_char_boundary(cut) && t[cut..].eq_ignore_ascii_case("(kopie)") {
            t[..cut].trim().to_string()
        } else {
            t.to_string()
        }
    };
    let ((sa, va), (sb, vb)) = (name_parts(&bare(&a.name)), name_parts(&bare(&b.name)));
    a.kind.trim() == b.kind.trim() && pins(a) == pins(b) && sa == sb && (va.is_empty() || vb.is_empty() || va == vb)
}

/// Fremde Symbole mit eigener Fassung: je Symbol die Stelle des eigenen, das es ersetzt (`None`: keines). `mine` je
/// Symbol (gleiche Länge wie `idx`): kommt aus einer eigenen Bibliothek, die angeboten wird. Gleich heisst: gleiche Art,
/// gleiche Anschlüsse (Name und Lage, in der Reihenfolge), gleicher Stamm des Namens und gleiche Variante, wobei eine
/// fehlende Variante zu jeder passt («Drehstrommotor» = «Drehstrom-Motor 3~», aber «Schütz -01» ≠ «Schütz -10»).
/// Symbole ohne Anschlüsse (Grafik, Prinzip) haben nie eine.
pub fn own_versions(idx: &[SymInfo], mine: &[bool]) -> Vec<Option<usize>> {
    let is_mine = |i: usize| mine.get(i).copied().unwrap_or(false);
    let parts: Vec<(String, String)> = idx.iter().map(|s| name_parts(&s.name)).collect();
    let mut by_stem: HashMap<(String, &str), Vec<usize>> = HashMap::new();
    for (i, s) in idx.iter().enumerate() {
        if is_mine(i) && !s.pins.is_empty() {
            by_stem.entry((s.kind.trim().to_lowercase(), parts[i].0.as_str())).or_default().push(i);
        }
    }
    let fits = |a: &str, b: &str| a == b || a.is_empty() || b.is_empty();
    idx.iter()
        .enumerate()
        .map(|(i, s)| {
            if is_mine(i) || s.pins.is_empty() {
                return None;
            }
            let cands = by_stem.get(&(s.kind.trim().to_lowercase(), parts[i].0.as_str()))?;
            // die gleiche Variante vor einer ohne Variante
            let ok = |j: &&usize| same_pins(s, &idx[**j]) && fits(&parts[i].1, &parts[**j].1);
            cands.iter().filter(ok).min_by_key(|&&j| parts[i].1 != parts[j].1).copied()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sym(id: &str, name: &str, kind: &str, pins: &[&str], lib: &str) -> SymInfo {
        SymInfo {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            device: true,
            frame: [0.0; 4],
            pins: pins.iter().enumerate().map(|(k, p)| (p.to_string(), [20.0 * k as f64, 0.0])).collect(),
            path: PathBuf::from(format!("C:/b/{lib}.ewl/XX/X/001.ews")),
            group: String::new(),
        }
    }

    #[test]
    fn libraries_follow_the_setting_then_the_default_rank() {
        let roots = [PathBuf::from("C:/b/Symbols.ewl"), PathBuf::from("C:/f/Symbole/Firma HLK.ewl"), PathBuf::from("C:/f/Symbole/Firma Elektro.ewl"), PathBuf::from("C:/k/Kunde.ewl")];
        let libs: Vec<Lib> = roots.iter().map(|r| Lib { root: r, own: r.starts_with("C:/f") }).collect();
        // ohne Einstellung: Firma Elektro, andere eigene, fremde in der Ladereihenfolge
        let a = arrange(&libs, &[]);
        assert_eq!(a.iter().map(|x| x.rank).collect::<Vec<_>>(), [2, 1, 0, 3]);
        assert_eq!(a[0].name, "Grundsymbole");
        assert_eq!(a[3].name, "Kunde");
        assert!(a.iter().all(|x| !x.off));
        // Einstellung: Kunde zuerst, Grundsymbole aus und umbenannt; die übrigen dahinter nach der Vorgabe
        let prefs = [LibPref { key: "kunde.ewl".into(), ..Default::default() }, LibPref { key: "SYMBOLS.ewl".into(), name: " EWF ".into(), off: true, field: Field::Elektro }];
        let a = arrange(&libs, &prefs);
        assert_eq!(a.iter().map(|x| x.rank).collect::<Vec<_>>(), [1, 3, 2, 0]);
        assert_eq!((a[0].name.as_str(), a[0].off), ("EWF", true));
        assert_eq!((a[0].field, a[3].field), (Field::Elektro, Field::Auto), "Fachgebiet aus der Einstellung, sonst automatisch");
        let back: LibPref = serde_json::from_str(&serde_json::to_string(&prefs[1]).unwrap()).unwrap();
        assert_eq!(back, prefs[1]);
        assert_eq!(serde_json::to_string(&prefs[0]).unwrap(), r#"{"key":"kunde.ewl"}"#, "Vorgaben werden nicht geschrieben");
        assert_eq!(key_of(&roots[2].join("FE/K/001.ews")), "firma elektro.ewl");
    }

    /// Eine Kopie ist eine Fassung des Originals, auch mit anderer Zeichnung; Öffner und Schliesser sind es nicht.
    #[test]
    fn a_copy_is_a_version_of_its_original() {
        let fex = sym("FEX001", "Klemme", "MKle_X", &["1", "2"], "Firma Elektro");
        let mut copy = sym("FEX101", "Klemme (Kopie)", "MKle_X", &["2", "1"], "Firma Elektro");
        copy.pins[0].1 = [5.0, 5.0];
        assert!(is_version_of(&copy, &fex));
        assert!(is_version_of(&sym("FEK101", "Schütz -10 (KOPIE)", "MKon_K", &["A1", "A2"], "F"), &sym("FEK001", "Schütz -10", "MKon_K", &["A1", "A2"], "F")));
        assert!(!is_version_of(&sym("FEK102", "Schütz -01", "MKon_K", &["A1", "A2"], "F"), &sym("FEK001", "Schütz -10", "MKon_K", &["A1", "A2"], "F")));
        assert!(!is_version_of(&sym("FE1002", "Öffner", "mKon_1", &["21", "22"], "F"), &sym("FE1001", "Schliesser", "mKon_1", &["13", "14"], "F")));
        assert!(!is_version_of(&sym("FEX105", "Klemme", "mKle_X", &["1", "2"], "F"), &fex), "andere Art");
    }

    #[test]
    fn a_foreign_symbol_with_an_own_version_is_shadowed() {
        let idx = vec![
            sym("FEK001", "Schütz -10", "MKon_K", &["A1", "A2"], "Firma Elektro"),
            sym("FEM001", "Drehstrom-Motor 3~", "MGer_M", &["U1", "V1", "W1", "PE"], "Firma Elektro"),
            sym("ETK001", "Schütz  -10", "MKon_K", &["A1", "A2"], "Symbols"),
            sym("ETK002", "Schütz -01", "MKon_K", &["A1", "A2"], "Symbols"),
            sym("ETM019", "Drehstrommotor", "MGer_M", &["U1", "V1", "W1", "PE"], "Symbols"),
            sym("ETM006", "Drehstrom-Motor 3~", "MGer_M", &["U1", "V1", "W1", "U2", "V2", "W2", "PE"], "Symbols"),
            sym("ETM007", "Drehstrom-Motor 3~", "MKon_M", &["U1", "V1", "W1", "PE"], "Symbols"),
            SymInfo { pins: vec![], ..sym("ETG001", "Schütz -10", "", &[], "Symbols") },
        ];
        let mine: Vec<bool> = idx.iter().map(|s| s.id.starts_with("FE")).collect();
        let v = own_versions(&idx, &mine);
        assert_eq!(v, [None, None, Some(0), None, Some(1), None, None, None], "gleich: Art, Anschlüsse, Stamm und Variante (fehlende passt)");
        // ist die eigene Bibliothek nicht angeboten, bleibt das fremde Symbol
        assert!(own_versions(&idx, &[false; 8]).iter().all(Option::is_none));
    }

    /// An den Grundsymbolen: was die eigene Elektro-Bibliothek ersetzt, und was bleibt.
    #[test]
    fn the_company_library_replaces_its_counterparts_among_the_shipped_symbols() {
        let Some(lib) = crate::testutil::library() else { return };
        let dir = std::env::temp_dir().join(format!("kloxy-symlibs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fe = crate::elektrosymbols::create_electro_library(&dir).unwrap();
        let idx = crate::agent_tools::build_sym_index(&[msformat::library::Library::open(&fe), lib]);
        let mine: Vec<bool> = idx.iter().map(|s| s.path.starts_with(&fe)).collect();
        let v = own_versions(&idx, &mine);
        let by = |id: &str| idx.iter().position(|s| s.id == id).and_then(|i| v[i]).map(|j| idx[j].id.clone());
        for (base, own) in [("ETM005", "FEM001"), ("ETM019", "FEM001"), ("ETK001", "FEK001"), ("ETK003", "FEK002"), ("ETX001", "FEX001"), ("ETF007", "FEF002"), ("ET1001", "FE1001")] {
            assert_eq!(by(base).as_deref(), Some(own), "{base}");
        }
        for keep in ["ETK002", "ETF006", "ETK009", "ETK005", "ETM006", "ETM001"] {
            assert_eq!(by(keep), None, "{keep} hat keine eigene Fassung");
        }
        let n = v.iter().flatten().count();
        assert!((20..=60).contains(&n), "{n} doppelt");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
