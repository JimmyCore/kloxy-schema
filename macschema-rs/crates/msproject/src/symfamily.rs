//! Symbolfamilien (Plan `docs/symbolbibliothek-plan.md` 3.4, S8.3): Symbole, die dasselbe Ding in Varianten zeichnen
//! (Schütz -10/-01/-11, LS 1L/3L/1LN, Drehstrom-Motor 3~/3~ Y∆), stehen im Explorer und in der Suche als ein Eintrag;
//! beim Setzen wechselt Tab die Variante am Zeiger.
//!
//! - **Von selbst aus dem Namen:** Stamm und Variante trennen sich am Ende des Namens: Wörter mit Ziffern, mit `-`, `~`,
//!   `∆`, `/`, kurze Grossbuchstaben (`PE`, `NO`, `ST`), Klammern («(ohne Kennz.)») und Lagewörter («unten», «extern»)
//!   gehören zur Variante. Eine Familie sind die Symbole derselben Bibliothek, Gruppe, Art und Fachgruppe mit gleichem
//!   Stamm (Bindestrich und Leerzeichen zählen nicht: «Drehstrom-Motor» = «Drehstrommotor»), mindestens zwei.
//! - **Von Hand** in der Begleitdatei (`symgroups::Entry`): `familie` legt Symbole derselben Bibliothek mit diesem Namen
//!   zusammen (Art und Gruppe egal; Symbole, deren Stamm so heisst, kommen dazu), `-` nimmt ein Symbol aus seiner
//!   Familie, `variante` benennt die Variante.
//! - **Reihenfolge** in der Familie nach Kennung; die erste Variante steht für die Familie, wenn nichts anderes passt.

use crate::agent_tools::SymInfo;
use crate::symgroups::{norm, Einordnung};
use std::collections::BTreeMap;
use std::path::Path;

/// Ein Symbol in seiner Familie.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    /// Stelle der ersten Variante im Index: kennzeichnet die Familie
    pub head: usize,
    /// Stelle in der Familie (0: erste Variante)
    pub pos: usize,
    /// Zahl der Varianten
    pub count: usize,
    /// Name der Familie («Schütz»)
    pub title: String,
    /// Name der Variante («-11»)
    pub label: String,
}

/// Wörter am Ende eines Namens, die eine Lage oder ein Schaltglied nennen (normiert).
const VARIANT_WORDS: &[&str] = &["unten", "oben", "links", "rechts", "extern", "intern", "schliesser", "oeffner", "umschalter", "wechsler"];

/// Gehört ein Wort am Ende des Namens zur Variante?
fn is_variant_word(t: &str) -> bool {
    let letters: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    t.chars().any(|c| c.is_ascii_digit())
        || t.starts_with(['-', '('])
        || t.ends_with(')')
        || t.contains(['~', '∆', 'Δ', '/', '+'])
        || (!letters.is_empty() && letters.len() <= 3 && letters.iter().all(|c| c.is_uppercase()))
        || VARIANT_WORDS.contains(&norm(t).trim_end_matches('.'))
}

/// Name in Stamm und Variante: «Schütz -11» → («Schütz», «-11»), «Klemme ST (ohne)» → («Klemme», «ST (ohne)»). Das
/// erste Wort bleibt immer beim Stamm.
pub fn split(name: &str) -> (String, String) {
    let toks: Vec<&str> = name.split_whitespace().collect();
    let mut n = toks.len();
    loop {
        if n > 1 && toks[n - 1].ends_with(')') {
            if let Some(k) = (1..n).rev().find(|&k| toks[k].starts_with('(')) {
                n = k;
                continue;
            }
        }
        if n > 1 && is_variant_word(toks[n - 1]) {
            n -= 1;
            continue;
        }
        break;
    }
    (toks[..n].join(" "), toks[n..].join(" "))
}

/// Ordner der Bibliothek eines Symbols (`….ewl`).
fn library_root(path: &Path) -> String {
    path.ancestors().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewl"))).or_else(|| path.parent()).map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Stamm zum Vergleichen: normiert, ohne Bindestrich und Leerzeichen.
pub fn squash(s: &str) -> String {
    norm(s).chars().filter(|c| *c != '-' && !c.is_whitespace()).collect()
}

/// Familie je Symbol des Index (`None`: steht allein). `fach`: Fachgruppe je Symbol (gleiche Länge wie `idx`).
pub fn families(idx: &[SymInfo], ein: &Einordnung, fach: &[&str]) -> Vec<Option<Member>> {
    families_among(idx, ein, fach, &[])
}

/// Wie [`families`], ohne die Symbole mit `skip` (nicht angeboten: Bibliothek aus, eigene Fassung da): sie stehen allein.
pub fn families_among(idx: &[SymInfo], ein: &Einordnung, fach: &[&str], skip: &[bool]) -> Vec<Option<Member>> {
    let fam_of = |s: &SymInfo| ein.get(&s.id).map(|e| e.familie.trim().to_string()).unwrap_or_default();
    let manual = |lib: &str, name: &str| format!("{lib}\u{1}!\u{1}{}", squash(name));
    // Familien von Hand: ein Symbol mit gleichem Stamm in derselben Bibliothek kommt dazu
    let named: std::collections::HashSet<String> = idx.iter().map(|s| (library_root(&s.path), fam_of(s))).filter(|(_, f)| !f.is_empty() && f != "-").map(|(l, f)| manual(&l, &f)).collect();
    let mut parts: Vec<(String, String)> = Vec::with_capacity(idx.len());
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, s) in idx.iter().enumerate() {
        let (stem, rest) = split(&s.name);
        let fam = fam_of(s);
        let lib = library_root(&s.path);
        let key = if skip.get(i).copied().unwrap_or(false) || fam == "-" || (fam.is_empty() && stem.is_empty()) {
            None
        } else if !fam.is_empty() {
            Some(manual(&lib, &fam))
        } else if named.contains(&manual(&lib, &stem)) {
            Some(manual(&lib, &stem))
        } else {
            Some(format!("{lib}\u{1}{}\u{1}{}\u{1}{}\u{1}{}", norm(&s.group), s.kind.trim().to_lowercase(), fach.get(i).copied().unwrap_or(""), squash(&stem)))
        };
        parts.push((stem, rest));
        if let Some(k) = key {
            groups.entry(k).or_default().push(i);
        }
    }
    let mut out: Vec<Option<Member>> = vec![None; idx.len()];
    for mut ms in groups.into_values().filter(|m| m.len() >= 2) {
        ms.sort_by(|a, b| idx[*a].id.cmp(&idx[*b].id));
        let head = ms[0];
        let title = ms.iter().map(|&m| fam_of(&idx[m])).find(|f| !f.is_empty()).unwrap_or_else(|| parts[head].0.clone());
        // Name der Variante: von Hand, sonst der Rest des Namens; leer oder doppelt: der ganze Name, sonst die Kennung
        let own = |m: usize| ein.get(&idx[m].id).map(|e| e.variante.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| parts[m].1.clone());
        let firsts: Vec<String> = ms.iter().map(|&m| own(m)).collect();
        let labels: Vec<String> = ms
            .iter()
            .enumerate()
            .map(|(k, &m)| {
                let l = &firsts[k];
                let name = idx[m].name.trim();
                if !l.is_empty() && firsts.iter().filter(|x| *x == l).count() == 1 {
                    l.clone()
                } else if !name.is_empty() && ms.iter().filter(|&&o| idx[o].name.trim() == name).count() == 1 {
                    name.to_string()
                } else {
                    idx[m].id.clone()
                }
            })
            .collect();
        for (pos, (&m, label)) in ms.iter().zip(labels).enumerate() {
            out[m] = Some(Member { head, pos, count: ms.len(), title: title.clone(), label });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symgroups::Entry;
    use std::path::PathBuf;

    fn sym(id: &str, name: &str, kind: &str, group: &str, lib: &str) -> SymInfo {
        SymInfo {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            device: true,
            frame: [0.0; 4],
            pins: vec![("1".into(), [0.0, 0.0])],
            path: PathBuf::from(format!("C:/b/{lib}.ewl/XX/X/{id}.txt")),
            group: group.into(),
        }
    }

    #[test]
    fn names_split_into_stem_and_variant() {
        let s = |n: &str| split(n);
        assert_eq!(s("Schütz -11"), ("Schütz".into(), "-11".into()));
        assert_eq!(s("Hilfsschütz -22E"), ("Hilfsschütz".into(), "-22E".into()));
        assert_eq!(s("LS 1LN"), ("LS".into(), "1LN".into()));
        assert_eq!(s("Drehstrom-Motor 3~ Y∆"), ("Drehstrom-Motor".into(), "3~ Y∆".into()));
        assert_eq!(s("Klemme ST (Kennz.)"), ("Klemme".into(), "ST (Kennz.)".into()));
        assert_eq!(s("Leiter L (mit Kennz.)"), ("Leiter".into(), "L (mit Kennz.)".into()));
        assert_eq!(s("Schalter 1-0-2 ML unten"), ("Schalter".into(), "1-0-2 ML unten".into()));
        assert_eq!(s("Taster Öffner"), ("Taster".into(), "Öffner".into()));
        // das letzte Wort sagt, was es ist: kein Variantenteil
        assert_eq!(s("Motor 1~ mit Kondensator"), ("Motor 1~ mit Kondensator".into(), "".into()));
        assert_eq!(s("Relais Einschaltv. 2u"), ("Relais Einschaltv.".into(), "2u".into()));
        // das erste Wort bleibt
        assert_eq!(s("PE"), ("PE".into(), "".into()));
        assert_eq!(s(""), ("".into(), "".into()));
    }

    #[test]
    fn families_form_within_library_group_and_kind() {
        let idx = vec![
            sym("ETK003", "Schütz -11", "MKon_K", "Relais, Schütze", "Symbols"),
            sym("ETK001", "Schütz -10", "MKon_K", "Relais, Schütze", "Symbols"),
            sym("ETK002", "Schütz -01", "MKon_K", "Relais, Schütze", "Symbols"),
            sym("ETK004", "Hilfsschütz -22E", "MKon_K", "Relais, Schütze", "Symbols"),
            // gleicher Stamm in einer anderen Bibliothek: eigene Familie (hier allein)
            sym("FEK001", "Schütz -10", "MKon_K", "Relais, Schütze", "Firma Elektro"),
            sym("ETM005", "Drehstrom-Motor 3~", "MGer_M", "Motoren", "Symbols"),
            sym("ETM006", "Drehstrom-Motor 3~ Y∆", "MGer_M", "Motoren", "Symbols"),
            sym("ETM019", "Drehstrommotor", "MGer_M", "Motoren", "Symbols"),
            sym("ETB001", "Temperaturschalter", "MGer_B", "Umsetzer", "Symbols"),
            sym("ETB002", "Temperaturschalter", "MGer_B", "Umsetzer", "Symbols"),
            // gleicher Stamm, andere Art: keine Familie
            sym("ETS002", "Schaltglied Zusatz", "LZus", "Schalter", "Symbols"),
            sym("ETS012", "Schaltglied (ohne Kennz.)", "mGer_S", "Schalter", "Symbols"),
        ];
        let fach = vec!["schalten"; idx.len()];
        let f = families(&idx, &Einordnung::default(), &fach);
        let of = |id: &str| f[idx.iter().position(|s| s.id == id).unwrap()].clone();
        let k = of("ETK003").unwrap();
        assert_eq!((k.title.as_str(), k.label.as_str(), k.pos, k.count), ("Schütz", "-11", 2, 3));
        assert_eq!(of("ETK001").unwrap().pos, 0, "nach Kennung");
        assert_eq!(of("ETK001").unwrap().head, 1);
        assert!(of("ETK004").is_none() && of("FEK001").is_none());
        let m: Vec<String> = ["ETM005", "ETM006", "ETM019"].iter().map(|i| of(i).unwrap().label).collect();
        assert_eq!(m, ["3~", "3~ Y∆", "Drehstrommotor"]);
        assert_eq!(of("ETM019").unwrap().title, "Drehstrom-Motor");
        // gleiche Namen: die Kennung unterscheidet
        assert_eq!(of("ETB002").unwrap().label, "ETB002");
        assert!(of("ETS002").is_none() && of("ETS012").is_none());

        // von Hand: der Hilfsschütz kommt dazu (die übrigen Schütze folgen über den Stamm), -01 geht weg, -10 heisst anders
        let mut ein = Einordnung::default();
        ein.set("ETK004", &Entry { familie: "Schütz".into(), ..Default::default() }).unwrap();
        ein.set("ETK001", &Entry { variante: "1 Schliesser".into(), ..Default::default() }).unwrap();
        ein.set("ETK002", &Entry { familie: "-".into(), ..Default::default() }).unwrap();
        let f = families(&idx, &ein, &fach);
        let of = |id: &str| f[idx.iter().position(|s| s.id == id).unwrap()].clone();
        assert!(of("ETK002").is_none());
        assert_eq!(of("ETK004").unwrap().count, 3);
        assert_eq!(of("ETK001").unwrap().label, "1 Schliesser");
        assert_eq!(of("ETK004").unwrap().label, "-22E");
    }

    /// An den Grundsymbolen: die bekannten Familien entstehen, keine wird unhandlich gross (ohne `vendor/` übersprungen).
    #[test]
    fn the_shipped_symbols_form_the_expected_families() {
        let Some(lib) = crate::testutil::library() else { return };
        let idx = crate::agent_tools::build_sym_index(&[lib]);
        let ein = Einordnung::default();
        let fach: Vec<&str> = idx.iter().map(|s| ein.fach_of(s)).collect();
        let f = families(&idx, &ein, &fach);
        let fam = |id: &str| idx.iter().position(|s| s.id == id).and_then(|i| f[i].clone());
        let same = |a: &str, b: &str| fam(a).zip(fam(b)).is_some_and(|(x, y)| x.head == y.head);
        assert!(same("ETK001", "ETK003") && same("ETK001", "ETK002"), "Schütz -10/-01/-11");
        assert!(same("ETF005", "ETF009"), "LS 1L … 3LN");
        assert!(same("ETM005", "ETM006"), "Drehstrom-Motor 3~ / Y∆");
        assert!(!same("ETK001", "ETK004"), "Hilfsschütz ist eine eigene Familie");
        let max = f.iter().flatten().map(|m| m.count).max().unwrap_or(0);
        let n = f.iter().flatten().filter(|m| m.pos == 0).count();
        let inside = f.iter().flatten().count();
        if std::env::var_os("KLOXY_SHOW").is_some() {
            for (i, m) in f.iter().enumerate().filter_map(|(i, m)| m.as_ref().map(|m| (i, m))) {
                println!("{} | {} | {} | {}/{} | {}", m.title, m.label, idx[i].id, m.pos + 1, m.count, idx[i].group);
            }
        }
        // die grösste: 31 gleich benannte Verteildosen (Sicherheitstechnik), im Explorer eine Zeile statt 31
        assert!(max <= 40, "grösste Familie {max}");
        assert!(n > 40 && inside > 2 * n, "{n} Familien mit {inside} Symbolen");
    }
}
