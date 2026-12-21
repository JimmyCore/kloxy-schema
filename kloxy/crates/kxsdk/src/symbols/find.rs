//! Symbol search: one logic for the symbol explorer, quick insert
//! at the pointer (Ins), the symbol picker and the AI tool `search_symbols`.
//!
//! - **All words must match**, each through the best of: id, name (whole, word start, anywhere), own
//!   search words of the sidecar file (`groups::Einordnung`), synonyms («pumpe» finds the motor, «ls» the
//!   MCB, «fu» the converter), library group, discipline group, kind (`MGer_M`). `-M` searches the
//!   code letter. Umlauts count as written out («schuetz» = «Schütz»).
//! - **Ranking:** matching workspace before others, then the order of the libraries (`symlibs`; without
//!   a setting own libraries in the company folder before third-party ones and the base symbols), then how well the words match,
//!   then how often the symbol was placed already, then the shorter name. Cabinet views come last, unless one searches
//!   for them.
//! - **Not offered** are symbols of a library that is off, and third-party ones with an own version
//!   (`symlibs::own_versions`), see [`Origin`].
//! - **Families** (`symfamily`): of the variants of a family the best hit stays; [`variants`] names
//!   the others.

use crate::symbols::family::{self, Member};
use crate::symbols::groups::{self, norm, words, Einordnung};
use crate::symbols::meaning::Meaning;
use crate::tools::SymInfo;
use std::collections::{HashMap, HashSet};

/// Synonyms: search word → words that may stand in the name (normalised, like [`norm`]).
const SYNONYMS: &[(&str, &[&str])] = &[
    ("pumpe", &["motor", "pumpe"]),
    ("umwaelzpumpe", &["motor", "pumpe"]),
    ("ventilator", &["motor", "ventilator", "luefter"]),
    ("luefter", &["motor", "ventilator", "luefter"]),
    ("geblaese", &["motor", "ventilator"]),
    ("antrieb", &["motor", "antrieb"]),
    ("ls", &["ls", "leitungsschutz"]),
    ("leitungsschutz", &["ls", "leitungsschutz"]),
    ("sicherungsautomat", &["ls", "leitungsschutz"]),
    ("fi", &["fehlerstrom", "fi"]),
    ("rcd", &["fehlerstrom", "fi"]),
    ("fu", &["umrichter"]),
    ("frequenzumrichter", &["umrichter"]),
    ("vfd", &["umrichter"]),
    ("trafo", &["transformator", "trafo"]),
    ("transformator", &["transformator", "trafo"]),
    ("netzteil", &["netzgeraet", "netzteil"]),
    ("netzgeraet", &["netzgeraet", "netzteil"]),
    ("lampe", &["leuchte", "lampe", "melder"]),
    ("sensor", &["fuehler", "sensor", "messumformer"]),
    ("fuehler", &["fuehler", "sensor"]),
    ("temperatur", &["fuehler", "pt100", "pt1000", "ni1000", "ntc", "thermostat"]),
    ("kabel", &["kabel", "leiter"]),
    ("leitung", &["kabel", "leiter", "leitung"]),
    ("hauptschalter", &["trennschalter", "hauptschalter", "lasttrenn"]),
    ("notaus", &["not-aus", "notaus", "nothalt", "not-halt"]),
    ("nothalt", &["not-aus", "notaus", "nothalt", "not-halt"]),
    ("notstopp", &["not-aus", "notaus", "nothalt", "not-halt"]),
    ("schuetz", &["schuetz"]),
    ("sps", &["sps", "karte", "kanal"]),
    ("heizung", &["heizung", "heiz", "erhitzer"]),
];

/// A symbol prepared for the search (once per state of the index and the sidecar file).
#[derive(Clone, Debug)]
pub struct Prepared {
    pub meaning: Meaning,
    /// An earlier library owns this bare id for placement, irrespective of the user's display order.
    pub duplicate_id: bool,
    /// Discipline group (`groups::FACH`)
    pub fach: &'static str,
    pub principle: bool,
    /// from an own library (company folder)
    pub own: bool,
    /// position of the library in the order (0 first)
    pub rank: usize,
    /// library in words (own name or folder name), empty: unknown
    pub library: String,
    /// not offered: the library is off
    pub off: bool,
    /// not offered: an own library has the symbol in its own version (position in the index)
    pub shadowed_by: Option<usize>,
    pub aside: bool,
    /// family (`symfamily`), if the symbol has variants
    pub family: Option<Member>,
    name: String,
    id: String,
    kind: String,
    letter: String,
    group: String,
    fach_title: String,
    class_title: String,
    extra: Vec<String>,
}

/// The library of a symbol is an own one by its name («Firma …»): counts when the company folder is not known.
pub fn own_by_name(s: &SymInfo) -> bool {
    s.path.ancestors().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_lowercase()).find(|n| n.ends_with(".ewl")).is_some_and(|n| n.starts_with("firma"))
}

/// Origin of a symbol: own library, its position, its name and whether it is offered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    pub own: bool,
    pub rank: usize,
    pub library: String,
    pub off: bool,
    pub shadowed_by: Option<usize>,
    /// discipline of the library
    pub field: groups::Field,
}

impl Origin {
    /// neither searched nor shown in the discipline groups
    pub fn hidden(&self) -> bool {
        self.off || self.shadowed_by.is_some()
    }
}

/// Prepares the index. `own`: does the symbol come from an own library? Own ones come before third-party ones, all are
/// offered (without the library settings, see [`prepare_with`]).
pub fn prepare(idx: &[SymInfo], ein: &Einordnung, own: &dyn Fn(&SymInfo) -> bool) -> Vec<Prepared> {
    let origin: Vec<Origin> = idx.iter().map(own).map(|own| Origin { own, rank: usize::from(!own), ..Default::default() }).collect();
    prepare_with(idx, ein, &origin)
}

/// Prepares the index with the origin per symbol (same length as `idx`). Symbols not offered form no family.
pub fn prepare_with(idx: &[SymInfo], ein: &Einordnung, origin: &[Origin]) -> Vec<Prepared> {
    let none = Origin::default();
    let principle: Vec<bool> = idx.iter().enumerate().map(|(i, s)| groups::principle_in(s, origin.get(i).unwrap_or(&none).field)).collect();
    let fachs: Vec<&'static str> = idx.iter().zip(&principle).map(|(s, &p)| ein.fach_as(s, p)).collect();
    let mut ids = HashSet::new();
    let duplicate: Vec<bool> = idx.iter().map(|s| !ids.insert(s.id.trim().to_ascii_uppercase())).collect();
    let skip: Vec<bool> = duplicate.iter().enumerate().map(|(i, &dup)| dup || origin.get(i).is_some_and(Origin::hidden)).collect();
    let mut fams = family::families_in_views(idx, ein, &fachs, &skip, &principle).into_iter();
    idx.iter()
        .zip(fachs)
        .enumerate()
        .map(|(i, (s, fach))| {
            let o = origin.get(i).unwrap_or(&none);
            let f = groups::by_key(fach);
            let kind = s.kind.trim().to_lowercase();
            let letter = kind.split_once('_').map(|(_, t)| t).filter(|t| t.len() == 1).unwrap_or("").to_string();
            let aside = f.is_some_and(|f| f.aside);
            let meaning = Meaning::of(s, principle[i], aside);
            Prepared {
                meaning,
                duplicate_id: duplicate[i],
                fach,
                principle: principle[i],
                own: o.own,
                rank: o.rank,
                library: o.library.clone(),
                off: o.off,
                shadowed_by: o.shadowed_by,
                aside,
                family: fams.next().flatten(),
                name: norm(&s.name),
                id: s.id.trim().to_lowercase(),
                kind,
                letter,
                group: norm(&s.group),
                fach_title: f.map(|f| norm(f.title)).unwrap_or_default(),
                class_title: norm(meaning.title),
                extra: ein.get(&s.id).map(|e| e.woerter.iter().map(|w| norm(w)).collect()).unwrap_or_default(),
            }
        })
        .collect()
}

/// One query.
#[derive(Clone, Debug, Default)]
pub struct Query<'a> {
    pub text: &'a str,
    /// workspace: principle (`Some(true)`), electrical (`Some(false)`) or any
    pub principle: Option<bool>,
    /// at most this many hits (0: all)
    pub max: usize,
    /// how often a symbol was placed already (id in upper case)
    pub uses: Option<&'a HashMap<String, u32>>,
}

/// One search hit.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// position in the index
    pub i: usize,
    pub score: u32,
    /// the search word the hit came through, if not through the name (synonym, own search word, discipline group)
    pub via: String,
    /// at the end: other workspace or cabinet view
    pub aside: bool,
}

fn starts_word(text: &str, w: &str) -> bool {
    words(text).any(|x| x.starts_with(w))
}

/// A word of the name ends with the search word: in German the last part says what the thing is
/// («Drehstrom**motor**» is a motor, «**Motor**schutzschalter» a switch).
fn ends_word(text: &str, w: &str) -> bool {
    w.len() >= 3 && words(text).any(|x| x.ends_with(w))
}

/// How well a search word matches name, id and search words (0: not at all) and whether by a detour (`true`).
fn name_score(p: &Prepared, w: &str) -> (u32, bool) {
    // Code letter, e.g. -m.
    if let Some(l) = w.strip_prefix('-').filter(|l| l.len() == 1) {
        return (if p.letter == l { 90 } else { 0 }, false);
    }
    if p.id == w {
        return (120, false);
    }
    if p.name == w {
        return (110, false);
    }
    let first = words(&p.name).next().unwrap_or("");
    if words(&p.name).any(|x| x == w) {
        return (if first == w { 105 } else { 100 }, false);
    }
    if ends_word(&p.name, w) {
        return (95, false);
    }
    if starts_word(&p.name, w) {
        return (if first.starts_with(w) { 90 } else { 85 }, false);
    }
    if p.extra.iter().any(|e| e == w || starts_word(e, w)) {
        return (80, true);
    }
    if w.len() >= 2 && p.id.starts_with(w) {
        return (75, false);
    }
    let syn = SYNONYMS.iter().find(|(k, _)| *k == w).map(|(_, t)| *t);
    if syn.is_some_and(|t| t.iter().any(|t| words(&p.name).any(|x| x == *t) || ends_word(&p.name, t))) {
        return (70, true);
    }
    if syn.is_some_and(|t| t.iter().any(|t| starts_word(&p.name, t))) {
        return (60, true);
    }
    if w.len() >= 2 && p.name.contains(w) {
        return (55, false);
    }
    if syn.is_some_and(|t| t.iter().any(|t| t.len() >= 3 && p.name.contains(t))) {
        return (50, true);
    }
    if w.len() >= 3 && starts_word(&p.group, w) {
        return (40, true);
    }
    if w.len() >= 3 && starts_word(&p.fach_title, w) {
        return (35, true);
    }
    if w.len() >= 3 && (w == p.meaning.device_class || starts_word(&p.class_title, w)) {
        return (34, true);
    }
    if w.len() >= 3 && p.kind.contains(w) {
        return (30, false);
    }
    (0, false)
}

/// Like [`name_score`], plus a small bonus when the word names the discipline group of the symbol («motor» →
/// «Motoren und Antriebe»).
fn word_score(p: &Prepared, w: &str) -> (u32, bool) {
    let (s, via) = name_score(p, w);
    let bonus = if s > 0 && w.len() >= 3 && starts_word(&p.fach_title, w) { 5 } else { 0 };
    (s + bonus, via)
}

/// Searches (see the module head). `prep` belongs to `idx` (same length and order).
pub fn search(idx: &[SymInfo], prep: &[Prepared], q: &Query) -> Vec<Found> {
    let qn = norm(q.text);
    let ws: Vec<&str> = qn.split_whitespace().collect();
    if ws.is_empty() {
        return vec![];
    }
    let wants_cabinet = ws.iter().any(|w| w.len() >= 3 && ["schrank", "schaltschrank", "ansicht", "front"].iter().any(|c| c.starts_with(w) || w.contains("schrank")));
    let mut hits: Vec<(Found, usize, u32)> = Vec::new();
    for (i, p) in prep.iter().enumerate() {
        if p.duplicate_id || p.off || p.shadowed_by.is_some() {
            continue;
        }
        let mut score = 0;
        let mut via = String::new();
        let mut all = true;
        for w in &ws {
            let (s, indirect) = word_score(p, w);
            if s == 0 {
                all = false;
                break;
            }
            score += s;
            if indirect && via.is_empty() {
                via = w.to_string();
            }
        }
        if !all {
            continue;
        }
        let aside = q.principle.is_some_and(|pr| pr != p.principle) || (p.aside && !wants_cabinet);
        let uses = q.uses.and_then(|u| u.get(&idx[i].id.to_uppercase())).copied().unwrap_or(0);
        hits.push((Found { i, score, via, aside }, p.rank, uses));
    }
    let pos = |i: usize| prep[i].family.as_ref().map(|m| m.pos).unwrap_or(0);
    hits.sort_by(|(a, a_rank, a_uses), (b, b_rank, b_uses)| {
        a.aside
            .cmp(&b.aside)
            .then(a_rank.cmp(b_rank))
            .then(b.score.cmp(&a.score))
            .then(b_uses.cmp(a_uses))
            // Prefer the first variant on ties.
            .then(pos(a.i).cmp(&pos(b.i)))
            .then(idx[a.i].name.trim().len().cmp(&idx[b.i].name.trim().len()))
            .then_with(|| idx[a.i].name.cmp(&idx[b.i].name))
    });
    // Keep the best hit per family.
    let mut seen: HashSet<usize> = HashSet::new();
    hits.retain(|(f, _, _)| prep[f.i].family.as_ref().is_none_or(|m| seen.insert(m.head)));
    let n = if q.max == 0 { hits.len() } else { q.max.min(hits.len()) };
    hits.into_iter().take(n).map(|(f, _, _)| f).collect()
}

/// The variants of the family of a symbol as (id, name of the variant); empty if it stands alone.
pub fn variant_list(idx: &[SymInfo], prep: &[Prepared], i: usize) -> Vec<(String, String)> {
    variants(prep, i).into_iter().map(|j| (idx[j].id.clone(), prep[j].family.as_ref().map(|m| m.label.clone()).unwrap_or_default())).collect()
}

/// The variants of the family of a symbol (positions in the index, in their order); empty if it stands alone.
pub fn variants(prep: &[Prepared], i: usize) -> Vec<usize> {
    let Some(head) = prep.get(i).and_then(|p| p.family.as_ref()).map(|m| m.head) else { return vec![] };
    let mut v: Vec<(usize, usize)> = prep.iter().enumerate().filter_map(|(j, p)| p.family.as_ref().filter(|m| m.head == head).map(|m| (m.pos, j))).collect();
    v.sort();
    v.into_iter().map(|(_, j)| j).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sym(id: &str, name: &str, kind: &str, group: &str, lib: &str) -> SymInfo {
        SymInfo {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            device: true,
            frame: [0.0; 4],
            pins: vec![("1".into(), [0.0, 0.0])],
            path: PathBuf::from(format!("C:/b/{lib}.ewl/XX/X/001.txt")),
            group: group.into(),
        }
    }

    fn lib() -> Vec<SymInfo> {
        vec![
            sym("ETM001", "Motor 3~", "MGer_M", "Elektrotechnik Motoren", "Symbols"),
            sym("ETM002", "Motor 1~", "MGer_M", "Elektrotechnik Motoren", "Symbols"),
            sym("FEM001", "Drehstrommotor", "MGer_M", "Firma Elektro Motoren", "Firma Elektro"),
            sym("FEQ001", "Motorschutzschalter", "MKon_Q", "Firma Elektro Schaltgeräte", "Firma Elektro"),
            sym("FEF001", "LS 1L", "MKon_F", "Firma Elektro Leitungsschutz", "Firma Elektro"),
            sym("FEK001", "Schütz -10", "MKon_K", "Firma Elektro Schütze und Relais", "Firma Elektro"),
            sym("FHM001", "Stellantrieb stetig 0-10 V", "MGer_M", "Firma HLK Antriebe", "Firma HLK"),
            sym("ESQ001", "Motorschutz Front", "MGer_Q", "Schaltschrank Starkstrom-Schaltgeräte", "Symbols"),
            sym("ETU001", "Frequenzumrichter", "MGer_U", "Elektrotechnik Modulatoren, Umsetzer", "Symbols"),
        ]
    }

    fn ids(idx: &[SymInfo], prep: &[Prepared], text: &str, uses: Option<&HashMap<String, u32>>) -> Vec<String> {
        search(idx, prep, &Query { text, principle: Some(false), max: 0, uses }).into_iter().map(|f| idx[f.i].id.clone()).collect()
    }

    #[test]
    fn own_symbols_first_then_words_then_use() {
        let idx = lib();
        let prep = prepare(&idx, &Einordnung::default(), &own_by_name);
        assert!(prep[2].own && !prep[0].own, "eigen nach dem Namen der Bibliothek");
        // Own library first, cabinet view last.
        let m = ids(&idx, &prep, "motor", None);
        assert_eq!(&m[..3], ["FEM001", "FEQ001", "FHM001"], "{m:?}");
        // One hit for both motor variants, with the first variant winning ties.
        assert_eq!(m[3], "ETM001", "{m:?}");
        assert!(!m.contains(&"ETM002".to_string()));
        let at = |id: &str| idx.iter().position(|s| s.id == id).unwrap();
        assert_eq!(variants(&prep, at("ETM002")), [at("ETM001"), at("ETM002")]);
        assert!(variants(&prep, at("FEM001")).is_empty());
        assert_eq!(m.last().unwrap(), "ESQ001");
        // Synonyms and transliterated umlauts.
        let pumpe = search(&idx, &prep, &Query { text: "Pumpe", principle: Some(false), max: 0, uses: None });
        assert_eq!(idx[pumpe[0].i].id, "FEM001");
        assert_eq!(pumpe[0].via, "pumpe");
        assert_eq!(ids(&idx, &prep, "ls", None)[0], "FEF001");
        assert_eq!(ids(&idx, &prep, "FU", None), ["ETU001"]);
        assert_eq!(ids(&idx, &prep, "schuetz", None), ["FEK001"]);
        // Code letter, kind and id.
        assert_eq!(ids(&idx, &prep, "-m", None).len(), 3);
        assert!(ids(&idx, &prep, "MGer_M", None).contains(&"FEM001".to_string()));
        assert_eq!(ids(&idx, &prep, "fem001", None), ["FEM001"]);
        // All words must match.
        assert_eq!(ids(&idx, &prep, "motor 1~", None), ["ETM002"]);
        assert!(ids(&idx, &prep, "xyzzy", None).is_empty());
        // Usage breaks ties even within a family.
        let mut uses = HashMap::new();
        uses.insert("ETM002".to_string(), 7);
        let m = ids(&idx, &prep, "motor", Some(&uses));
        assert_eq!(m[3], "ETM002");
        // An explicit cabinet request includes the cabinet view.
        assert_eq!(ids(&idx, &prep, "motorschutz front", None), ["ESQ001"]);
        assert_eq!(ids(&idx, &prep, "schrank", None)[0], "ESQ001");
    }

    #[test]
    fn hidden_symbols_are_not_offered_and_the_library_order_ranks() {
        let idx = lib();
        let mut origin: Vec<Origin> = idx.iter().map(|s| Origin { own: own_by_name(s), rank: usize::from(!own_by_name(s)), ..Default::default() }).collect();
        // Prefer basic symbols, hide the third-party 1~ motor and disable Firma HLK.
        for (i, s) in idx.iter().enumerate() {
            origin[i].rank = usize::from(own_by_name(s));
            origin[i].off = s.id.starts_with("FH");
        }
        origin[1].shadowed_by = Some(2);
        let prep = prepare_with(&idx, &Einordnung::default(), &origin);
        let m = ids(&idx, &prep, "motor", None);
        assert_eq!(m[0], "ETM001", "{m:?}");
        assert!(!m.contains(&"ETM002".to_string()) && !m.contains(&"FHM001".to_string()), "{m:?}");
        // A hidden variant cannot form a family.
        assert!(prep[0].family.is_none() && prep[1].family.is_none());
        assert!(ids(&idx, &prep, "motor 1~", None).is_empty());
    }

    #[test]
    fn class_crosses_libraries_but_variants_keep_source_role_and_view() {
        use crate::symbols::meaning::View;
        let idx = vec![
            sym("A1", "Zuluft", "MGer_M", "A", "A"),
            sym("B1", "Lüfter", "MGer_M", "B", "B"),
            sym("A2", "Kontakt", "LGer_M", "A", "A"),
            sym("A3", "Motor", "MKon_Q", "A", "A"),
            sym("A4", "Front", "MGer_M", "Schaltschrank Geräte", "A"),
            SymInfo { pins: vec![], ..sym("A5", "Schema", "MGer_M", "Firma HLK Prinzip HLK", "A") },
            sym("A6", "Motor", "", "A", "A"),
            sym("a1", "Kollision", "MGer_B", "B", "B"),
        ];
        let mut ein = Einordnung::default();
        for s in &idx {
            ein.set(&s.id, &groups::Entry { familie: "Antrieb".into(), ..Default::default() }).unwrap();
        }
        let prep = prepare(&idx, &ein, &own_by_name);
        assert_eq!(prep[0].meaning, prep[1].meaning);
        assert_eq!(prep[0].meaning.device_class, "motor");
        assert_eq!(prep[2].meaning.role, kxmodel::Role::Linked);
        assert_eq!(prep[3].meaning.device_class, "protection");
        assert_eq!(prep[4].meaning.view, View::Cabinet);
        assert_eq!(prep[5].meaning.view, View::Principle);
        assert_eq!(prep[6].meaning.device_class, "other");
        assert!(prep.iter().all(|p| p.family.is_none()));
        assert!(prep[7].duplicate_id && !prep[0].duplicate_id);
        assert!(ids(&idx, &prep, "kollision", None).is_empty());
        assert!(ids(&idx, &prep, "motor", None).contains(&"A1".to_string()));
    }

    #[test]
    fn own_words_and_the_principle_side() {
        let mut idx = lib();
        idx.push(SymInfo { pins: vec![], ..sym("FHP001", "Pumpe", "", "Firma HLK Prinzip HLK", "Firma HLK") });
        let mut ein = Einordnung::default();
        ein.set("ETM002", &groups::Entry { woerter: vec!["Kompressor".into()], ..Default::default() }).unwrap();
        let prep = prepare(&idx, &ein, &own_by_name);
        assert_eq!(prep.last().unwrap().fach, "p.waerme");
        let f = search(&idx, &prep, &Query { text: "kompr", principle: None, max: 0, uses: None });
        assert_eq!((idx[f[0].i].id.as_str(), f[0].via.as_str()), ("ETM002", "kompr"));
        // Rank the pump according to the workspace.
        let el = search(&idx, &prep, &Query { text: "pumpe", principle: Some(false), max: 0, uses: None });
        let at = el.iter().position(|f| idx[f.i].id == "FHP001").unwrap();
        assert!(el[at].aside && el[..at].iter().all(|f| !f.aside), "{:?}", el.iter().map(|f| (&idx[f.i].id, f.aside)).collect::<Vec<_>>());
        assert_eq!(idx[el[0].i].id, "FEM001");
        let pr = search(&idx, &prep, &Query { text: "pumpe", principle: Some(true), max: 2, uses: None });
        assert_eq!((idx[pr[0].i].id.as_str(), pr.len()), ("FHP001", 2));
    }
}
