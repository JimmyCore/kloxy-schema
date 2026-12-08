//! Symbolsuche (Plan `docs/symbolbibliothek-plan.md` 3.4, S8.2): eine Logik für den Symbol-Explorer, das Schnelleinfügen
//! am Zeiger (Einfg), den Symbol-Wähler und das Werkzeug `search_symbols` der KI.
//!
//! - **Alle Wörter müssen passen**, jedes über das Beste aus: Kennung, Name (ganz, Wortanfang, irgendwo), eigene
//!   Suchwörter der Begleitdatei (`symgroups::Einordnung`), Synonyme («pumpe» findet den Motor, «ls» den
//!   Leitungsschutz, «fu» den Umrichter), Gruppe der Bibliothek, Fachgruppe, Art (`MGer_M`). `-M` sucht den
//!   Kennbuchstaben. Umlaute zählen wie ausgeschrieben («schuetz» = «Schütz»).
//! - **Rangfolge:** passender Arbeitsbereich vor fremdem, dann die Reihenfolge der Bibliotheken (`symlibs`; ohne
//!   Einstellung eigene Bibliotheken im Firmenordner vor fremden und den Grundsymbolen), dann wie gut die Wörter passen,
//!   dann wie oft das Symbol schon gesetzt wurde, dann kürzerer Name. Schrankansichten kommen ans Ende, ausser man sucht
//!   danach.
//! - **Nicht angeboten** werden Symbole einer Bibliothek, die aus ist, und fremde mit eigener Fassung
//!   (`symlibs::own_versions`), siehe [`Origin`].
//! - **Familien** (`symfamily`): von den Varianten einer Familie bleibt der beste Treffer; die übrigen nennt
//!   [`variants`].

use crate::agent_tools::SymInfo;
use crate::symfamily::{self, Member};
use crate::symgroups::{self, norm, words, Einordnung};
use std::collections::{HashMap, HashSet};

/// Synonyme: Suchwort → Wörter, die im Namen stehen dürfen (normiert, wie [`norm`]).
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

/// Ein Symbol, für die Suche vorbereitet (einmal je Stand des Index und der Begleitdatei).
#[derive(Clone, Debug)]
pub struct Prepared {
    /// Fachgruppe (`symgroups::FACH`)
    pub fach: &'static str,
    pub principle: bool,
    /// aus einer eigenen Bibliothek (Firmenordner)
    pub own: bool,
    /// Stelle der Bibliothek in der Reihenfolge (0 zuerst)
    pub rank: usize,
    /// Bibliothek in Worten (eigener Name oder Ordnername), leer: unbekannt
    pub library: String,
    /// nicht angeboten: die Bibliothek ist aus
    pub off: bool,
    /// nicht angeboten: eine eigene Bibliothek hat das Symbol in eigener Fassung (Stelle im Index)
    pub shadowed_by: Option<usize>,
    pub aside: bool,
    /// Familie (`symfamily`), wenn das Symbol Varianten hat
    pub family: Option<Member>,
    name: String,
    id: String,
    kind: String,
    letter: String,
    group: String,
    fach_title: String,
    extra: Vec<String>,
}

/// Bibliothek eines Symbols ist eine eigene nach dem Namen («Firma …»): gilt, wenn man den Firmenordner nicht kennt.
pub fn own_by_name(s: &SymInfo) -> bool {
    s.path.ancestors().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_lowercase()).find(|n| n.ends_with(".ewl")).is_some_and(|n| n.starts_with("firma"))
}

/// Herkunft eines Symbols: eigene Bibliothek, ihre Stelle, ihr Name und ob es angeboten wird.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    pub own: bool,
    pub rank: usize,
    pub library: String,
    pub off: bool,
    pub shadowed_by: Option<usize>,
    /// Fachgebiet der Bibliothek
    pub field: symgroups::Field,
}

impl Origin {
    /// wird weder gesucht noch in den Fachgruppen gezeigt
    pub fn hidden(&self) -> bool {
        self.off || self.shadowed_by.is_some()
    }
}

/// Index vorbereiten. `own`: kommt das Symbol aus einer eigenen Bibliothek? Eigene stehen vor fremden, alle werden
/// angeboten (ohne Einstellungen der Bibliotheken, siehe [`prepare_with`]).
pub fn prepare(idx: &[SymInfo], ein: &Einordnung, own: &dyn Fn(&SymInfo) -> bool) -> Vec<Prepared> {
    let origin: Vec<Origin> = idx.iter().map(own).map(|own| Origin { own, rank: usize::from(!own), ..Default::default() }).collect();
    prepare_with(idx, ein, &origin)
}

/// Index vorbereiten mit der Herkunft je Symbol (gleiche Länge wie `idx`). Nicht angebotene Symbole bilden keine Familie.
pub fn prepare_with(idx: &[SymInfo], ein: &Einordnung, origin: &[Origin]) -> Vec<Prepared> {
    let none = Origin::default();
    let principle: Vec<bool> = idx.iter().enumerate().map(|(i, s)| symgroups::principle_in(s, origin.get(i).unwrap_or(&none).field)).collect();
    let fachs: Vec<&'static str> = idx.iter().zip(&principle).map(|(s, &p)| ein.fach_as(s, p)).collect();
    let skip: Vec<bool> = origin.iter().map(Origin::hidden).collect();
    let mut fams = symfamily::families_among(idx, ein, &fachs, &skip).into_iter();
    idx.iter()
        .zip(fachs)
        .enumerate()
        .map(|(i, (s, fach))| {
            let o = origin.get(i).unwrap_or(&none);
            let f = symgroups::by_key(fach);
            let kind = s.kind.trim().to_lowercase();
            let letter = kind.split_once('_').map(|(_, t)| t).filter(|t| t.len() == 1).unwrap_or("").to_string();
            Prepared {
                fach,
                principle: principle[i],
                own: o.own,
                rank: o.rank,
                library: o.library.clone(),
                off: o.off,
                shadowed_by: o.shadowed_by,
                aside: f.is_some_and(|f| f.aside),
                family: fams.next().flatten(),
                name: norm(&s.name),
                id: s.id.trim().to_lowercase(),
                kind,
                letter,
                group: norm(&s.group),
                fach_title: f.map(|f| norm(f.title)).unwrap_or_default(),
                extra: ein.get(&s.id).map(|e| e.woerter.iter().map(|w| norm(w)).collect()).unwrap_or_default(),
            }
        })
        .collect()
}

/// Eine Suche.
#[derive(Clone, Debug, Default)]
pub struct Query<'a> {
    pub text: &'a str,
    /// Arbeitsbereich: Prinzip (`Some(true)`), Elektro (`Some(false)`) oder egal
    pub principle: Option<bool>,
    /// höchstens so viele Treffer (0: alle)
    pub max: usize,
    /// wie oft ein Symbol schon gesetzt wurde (Kennung gross)
    pub uses: Option<&'a HashMap<String, u32>>,
}

/// Ein Treffer.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// Stelle im Index
    pub i: usize,
    pub score: u32,
    /// das Suchwort, über das der Treffer kam, wenn nicht über den Namen (Synonym, eigenes Suchwort, Fachgruppe)
    pub via: String,
    /// am Ende: anderer Arbeitsbereich oder Schrankansicht
    pub aside: bool,
}

fn starts_word(text: &str, w: &str) -> bool {
    words(text).any(|x| x.starts_with(w))
}

/// Ein Wort des Namens endet auf das Suchwort: im Deutschen sagt das letzte Glied, was das Ding ist
/// («Drehstrom**motor**» ist ein Motor, «**Motor**schutzschalter» ein Schalter).
fn ends_word(text: &str, w: &str) -> bool {
    w.len() >= 3 && words(text).any(|x| x.ends_with(w))
}

/// Wie gut ein Suchwort über Name, Kennung und Suchwörter passt (0: gar nicht) und ob über einen Umweg (`true`).
fn name_score(p: &Prepared, w: &str) -> (u32, bool) {
    // Kennbuchstabe: «-m»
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
    if w.len() >= 3 && p.kind.contains(w) {
        return (30, false);
    }
    (0, false)
}

/// Wie [`name_score`], dazu ein kleiner Vorzug, wenn das Wort die Fachgruppe des Symbols nennt («motor» →
/// «Motoren und Antriebe»).
fn word_score(p: &Prepared, w: &str) -> (u32, bool) {
    let (s, via) = name_score(p, w);
    let bonus = if s > 0 && w.len() >= 3 && starts_word(&p.fach_title, w) { 5 } else { 0 };
    (s + bonus, via)
}

/// Suchen (siehe Modulkopf). `prep` gehört zu `idx` (gleiche Länge und Reihenfolge).
pub fn search(idx: &[SymInfo], prep: &[Prepared], q: &Query) -> Vec<Found> {
    let qn = norm(q.text);
    let ws: Vec<&str> = qn.split_whitespace().collect();
    if ws.is_empty() {
        return vec![];
    }
    let wants_cabinet = ws.iter().any(|w| w.len() >= 3 && ["schrank", "schaltschrank", "ansicht", "front"].iter().any(|c| c.starts_with(w) || w.contains("schrank")));
    let mut hits: Vec<(Found, usize, u32)> = Vec::new();
    for (i, p) in prep.iter().enumerate() {
        if p.off || p.shadowed_by.is_some() {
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
            // gleich gut: die erste Variante steht für ihre Familie
            .then(pos(a.i).cmp(&pos(b.i)))
            .then(idx[a.i].name.trim().len().cmp(&idx[b.i].name.trim().len()))
            .then_with(|| idx[a.i].name.cmp(&idx[b.i].name))
    });
    // je Familie der beste Treffer
    let mut seen: HashSet<usize> = HashSet::new();
    hits.retain(|(f, _, _)| prep[f.i].family.as_ref().is_none_or(|m| seen.insert(m.head)));
    let n = if q.max == 0 { hits.len() } else { q.max.min(hits.len()) };
    hits.into_iter().take(n).map(|(f, _, _)| f).collect()
}

/// Die Varianten der Familie eines Symbols als (Kennung, Name der Variante); leer, wenn es allein steht.
pub fn variant_list(idx: &[SymInfo], prep: &[Prepared], i: usize) -> Vec<(String, String)> {
    variants(prep, i).into_iter().map(|j| (idx[j].id.clone(), prep[j].family.as_ref().map(|m| m.label.clone()).unwrap_or_default())).collect()
}

/// Die Varianten der Familie eines Symbols (Stellen im Index, in ihrer Reihenfolge); leer, wenn es allein steht.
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
        // «motor»: zuerst die eigenen (Name vor Umweg), die Grundsymbole danach, die Schrankansicht am Ende
        let m = ids(&idx, &prep, "motor", None);
        assert_eq!(&m[..3], ["FEM001", "FEQ001", "FHM001"], "{m:?}");
        // «Motor 3~» und «Motor 1~» sind eine Familie: ein Treffer (gleich gut: die erste Variante), die Varianten dazu
        assert_eq!(m[3], "ETM001", "{m:?}");
        assert!(!m.contains(&"ETM002".to_string()));
        let at = |id: &str| idx.iter().position(|s| s.id == id).unwrap();
        assert_eq!(variants(&prep, at("ETM002")), [at("ETM001"), at("ETM002")]);
        assert!(variants(&prep, at("FEM001")).is_empty());
        assert_eq!(m.last().unwrap(), "ESQ001");
        // Synonyme: Pumpe findet den Motor, LS den Leitungsschutz, FU den Umrichter; Umlaute ausgeschrieben
        let pumpe = search(&idx, &prep, &Query { text: "Pumpe", principle: Some(false), max: 0, uses: None });
        assert_eq!(idx[pumpe[0].i].id, "FEM001");
        assert_eq!(pumpe[0].via, "pumpe");
        assert_eq!(ids(&idx, &prep, "ls", None)[0], "FEF001");
        assert_eq!(ids(&idx, &prep, "FU", None), ["ETU001"]);
        assert_eq!(ids(&idx, &prep, "schuetz", None), ["FEK001"]);
        // Kennbuchstabe, Art, Kennung
        assert_eq!(ids(&idx, &prep, "-m", None).len(), 3);
        assert!(ids(&idx, &prep, "MGer_M", None).contains(&"FEM001".to_string()));
        assert_eq!(ids(&idx, &prep, "fem001", None), ["FEM001"]);
        // alle Wörter müssen passen
        assert_eq!(ids(&idx, &prep, "motor 1~", None), ["ETM002"]);
        assert!(ids(&idx, &prep, "xyzzy", None).is_empty());
        // oft gesetzt: bei gleich gutem Treffer vorne, auch als Variante, die für ihre Familie steht
        let mut uses = HashMap::new();
        uses.insert("ETM002".to_string(), 7);
        let m = ids(&idx, &prep, "motor", Some(&uses));
        assert_eq!(m[3], "ETM002");
        // wer nach dem Schrank fragt, bekommt die Ansicht
        assert_eq!(ids(&idx, &prep, "motorschutz front", None), ["ESQ001"]);
        assert_eq!(ids(&idx, &prep, "schrank", None)[0], "ESQ001");
    }

    #[test]
    fn hidden_symbols_are_not_offered_and_the_library_order_ranks() {
        let idx = lib();
        let mut origin: Vec<Origin> = idx.iter().map(|s| Origin { own: own_by_name(s), rank: usize::from(!own_by_name(s)), ..Default::default() }).collect();
        // Grundsymbole vor den eigenen, der Motor 1~ hat eine eigene Fassung, Firma HLK ist aus
        for (i, s) in idx.iter().enumerate() {
            origin[i].rank = usize::from(own_by_name(s));
            origin[i].off = s.id.starts_with("FH");
        }
        origin[1].shadowed_by = Some(2);
        let prep = prepare_with(&idx, &Einordnung::default(), &origin);
        let m = ids(&idx, &prep, "motor", None);
        assert_eq!(m[0], "ETM001", "{m:?}");
        assert!(!m.contains(&"ETM002".to_string()) && !m.contains(&"FHM001".to_string()), "{m:?}");
        // die ausgeblendete Variante gehört zu keiner Familie mehr
        assert!(prep[0].family.is_none() && prep[1].family.is_none());
        assert!(ids(&idx, &prep, "motor 1~", None).is_empty());
    }

    #[test]
    fn own_words_and_the_principle_side() {
        let mut idx = lib();
        idx.push(SymInfo { pins: vec![], ..sym("FHP001", "Pumpe", "", "Firma HLK Prinzip HLK", "Firma HLK") });
        let mut ein = Einordnung::default();
        ein.set("ETM002", &symgroups::Entry { woerter: vec!["Kompressor".into()], ..Default::default() }).unwrap();
        let prep = prepare(&idx, &ein, &own_by_name);
        assert_eq!(prep.last().unwrap().fach, "p.waerme");
        let f = search(&idx, &prep, &Query { text: "kompr", principle: None, max: 0, uses: None });
        assert_eq!((idx[f[0].i].id.as_str(), f[0].via.as_str()), ("ETM002", "kompr"));
        // auf einem Elektroblatt steht die Prinzip-Pumpe am Ende, auf einem Prinzipblatt vorne
        let el = search(&idx, &prep, &Query { text: "pumpe", principle: Some(false), max: 0, uses: None });
        let at = el.iter().position(|f| idx[f.i].id == "FHP001").unwrap();
        assert!(el[at].aside && el[..at].iter().all(|f| !f.aside), "{:?}", el.iter().map(|f| (&idx[f.i].id, f.aside)).collect::<Vec<_>>());
        assert_eq!(idx[el[0].i].id, "FEM001");
        let pr = search(&idx, &prep, &Query { text: "pumpe", principle: Some(true), max: 2, uses: None });
        assert_eq!((idx[pr[0].i].id.as_str(), pr.len()), ("FHP001", 2));
    }
}
