//! Kennzeichnung „Nach Pfad“ (Plan `docs/eigenstaendig-durchgaengig-plan.md`, Etappe 3): das Kennzeichen eines Geräts
//! und einer Klemmenleiste ergibt sich aus Blatt, Kennbuchstabe und Pfad, wie es im Elektroschema üblich ist:
//! `-101M2` = Motor auf Blatt 101, Pfad 2; die Klemmenleiste darüber `-101X2`. Das Muster ist einstellbar
//! ([`DEFAULT_PATTERN`], z.B. `{bk}{blatt}{pfad}` für `-M1012`). Stehen mehrere gleiche auf einem Pfad, bekommen sie
//! einen Index in Lesereihenfolge (`-101X2.1`, `-101X2.2`); bleibt nur einer übrig, fällt der Index wieder weg.
//!
//! * **Einheiten:** jedes Hauptsymbol (`M…`) zählt mit seinen Teilsymbolen. Ein Gerät mit Spule und Kontakten hat ein
//!   Hauptsymbol: es zählt dort, wo das Hauptsymbol steht. Bei Klemmen ist jede Klemme mit Kennzeichen (`MKle`) der
//!   Anfang einer Leiste: steht dieselbe Leiste heute an mehreren Stellen, wird sie in Leisten je Pfad aufgeteilt; die
//!   Klemmen ohne Kennzeichen gehen mit ihrer Hauptklemme. Stehen Klemmen ohne Kennzeichen abgesetzt in einem anderen
//!   Pfad als ihre Hauptklemme (Leiste `-X1` mit 1-4 in Pfad 2 und 5-8 in Pfad 5), wird die erste davon zur Hauptklemme
//!   einer eigenen Leiste: sie bekommt die Grafik und die Texte der Hauptklemme (Kennzeichen, Typ), die übrigen gehen mit.
//! * **Nicht nach Pfad:** Kabel (fortlaufend), Abbruchstellen, Symbole auf Prinzipblättern, Geräte ohne Kennbuchstaben
//!   und die in `fixed` genannten (`Ken`-Nummern, von Hand vergeben). Ihre Kennzeichen bleiben und gelten als belegt.
//! * Umbenannt wird in zwei Schritten (erst alle frei machen, dann vergeben), damit nie zwei Geräte zu einem werden: zwei
//!   Datensätze mit gleichem Kennzeichen, gleicher Anlage und gleichem Ort wären für das Format dasselbe Gerät.
//! * Danach werden die Klemmen jeder aufgeteilten Leiste fortlaufend nummeriert (N, PE … bleiben).
//!
//! Einstellbar ([`PathTagOptions`]), Standard wie in einem fertigen EWF-Projekt mit Kopf `bmk bks…`:
//! * **Index stabil** (Standard): ein Kennzeichen, das zu seinem Platz passt (`262B1` in Pfad 1 von Blatt 262, auch
//!   `714W4.2`), bleibt. Nur verschobene, neue oder doppelte Geräte bekommen ein neues: den Grundnamen, wenn er frei
//!   ist, sonst den kleinsten freien Index (`714W4`, `714W4.1`, `714W4.2`). Schilder in der Anlage bleiben gültig.
//!   **Neu ordnen:** alle in einem Pfad bekommen `.1`, `.2` in Lesereihenfolge, bleibt einer übrig, fällt der Index weg.
//! * **Kabel** zählen nach Pfad wie Geräte (`290W5`), oder bleiben fortlaufend.
//! * **Leisten aufteilen:** abgesetzte Klemmen in einem anderen Pfad werden eine eigene Leiste (siehe oben); aus,
//!   bleibt die Leiste eine (`101X1` mit einer Klemme in Pfad 2).
//!
//! Der Kopf `bmk` sagt, ob die Regel gilt: `bks…` = Blatt, Kennbuchstabe, Spalte (`101M2`), `kbs…` = Kennbuchstabe,
//! Blatt, Spalte (`M1012`), siehe [`mode_pattern`].

use super::xref::master_of;
use super::Session;
use crate::project::{rec_index, split_tag};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Was die Regel geändert hat: (altes, neues) Kennzeichen als Text und die Zahl der umnummerierten Klemmen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathTagReport {
    pub renamed: Vec<(String, String)>,
    pub terminals: usize,
}

/// Blatt, Spalte, Höhe von oben, x.
type PlaceKey = (i64, i64, f64, f64);

/// Eine Einheit: Hauptsymbol, seine Teilsymbole, sein Kennzeichen-Datensatz und wo es steht.
struct Unit {
    master: i64,
    subs: Vec<i64>,
    ken: i64,
    letter: String,
    anl: String,
    ort: String,
    kind: String,
    key: PlaceKey,
}

/// Abstand (pt) zur vorigen Klemme, ab dem Klemmen einer Leiste in einem anderen Pfad ein eigener Block sind. Darunter
/// gehören sie zum Block davor: eine Klemme, die knapp über der Pfadgrenze steht, macht noch keine eigene Leiste.
const STRIP_GAP: f64 = 50.0;

/// Standardmuster: Blatt, Kennbuchstabe, Pfad (`101M2`).
pub const DEFAULT_PATTERN: &str = "{blatt}{bk}{pfad}";

/// Muster zur Nummerierungsart im Kopf `bmk` (erster Teil vor `_`): `bks` = Blatt, Kennbuchstabe, Spalte (`101M2`),
/// `kbs` = Kennbuchstabe, Blatt, Spalte (`M1012`). Andere Arten (`knn`, `man` …) sind nicht nach Pfad: `None`.
pub fn mode_pattern(mode: &str) -> Option<&'static str> {
    match mode.trim().split('_').next().unwrap_or("") {
        "bks" => Some(DEFAULT_PATTERN),
        "kbs" => Some("{bk}{blatt}{pfad}"),
        _ => None,
    }
}

/// Wie die Regel arbeitet (Modulbeschreibung). `Default` = wie ein fertiges Projekt „Nach Pfad“: Index stabil, Kabel
/// nach Pfad, Leisten bleiben ganz.
#[derive(Clone, Debug, PartialEq)]
pub struct PathTagOptions {
    /// Muster (`{blatt}`, `{bk}`, `{pfad}`), leer = [`DEFAULT_PATTERN`]
    pub pattern: String,
    /// alle Indizes je Pfad in Lesereihenfolge neu vergeben (sonst bleiben passende Kennzeichen)
    pub reorder: bool,
    /// abgesetzte Klemmen in einem anderen Pfad werden eine eigene Leiste
    pub split_strips: bool,
    /// Kabel nach Pfad (sonst fortlaufend, nicht von der Regel berührt)
    pub cables: bool,
}

impl Default for PathTagOptions {
    fn default() -> Self {
        PathTagOptions { pattern: String::new(), reorder: false, split_strips: false, cables: true }
    }
}

impl PathTagOptions {
    /// Nur ein Muster, sonst Standard.
    pub fn with_pattern(pattern: &str) -> Self {
        PathTagOptions { pattern: pattern.to_string(), ..Default::default() }
    }
}

/// Passt `cur` zum Grundnamen `base`: genau er oder er mit Index (`base.3`)?
fn fits_base(cur: &str, base: &str) -> bool {
    if cur.eq_ignore_ascii_case(base) {
        return true;
    }
    cur.len() > base.len() + 1
        && cur[..base.len()].eq_ignore_ascii_case(base)
        && cur.as_bytes()[base.len()] == b'.'
        && cur[base.len() + 1..].bytes().all(|b| b.is_ascii_digit())
        && !cur[base.len() + 1..].starts_with('0')
}

/// Ist das ein brauchbares Muster? Kennbuchstabe und Pfad müssen darin vorkommen, sonst wären die Kennzeichen nicht
/// eindeutig lesbar. Liefert die Meldung, wenn nicht.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    if !pattern.contains("{bk}") || !pattern.contains("{pfad}") {
        return Err("Das Muster braucht {bk} (Kennbuchstabe) und {pfad}, z.B. {blatt}{bk}{pfad}.".into());
    }
    let rest = pattern.replace("{blatt}", "").replace("{bk}", "").replace("{pfad}", "");
    if rest.contains(['{', '}', ' ', '=', '+', '-']) {
        return Err(format!("Im Muster ist „{rest}“ nicht erlaubt: nur {{blatt}}, {{bk}}, {{pfad}} und Zeichen wie „.“ oder „_“."));
    }
    Ok(())
}

/// Kennzeichen ohne Index aus Buchstabe, Blatt und Pfad nach `pattern` (leer = [`DEFAULT_PATTERN`]).
pub fn path_base(pattern: &str, letter: &str, page: i64, col: i64) -> String {
    let p = if pattern.trim().is_empty() { DEFAULT_PATTERN } else { pattern.trim() };
    p.replace("{blatt}", &page.to_string()).replace("{bk}", letter).replace("{pfad}", &col.to_string())
}

impl Session {
    /// Wendet die Regel „Nach Pfad“ auf das ganze Projekt an (siehe Modulbeschreibung). Leer, wenn alles schon stimmt.
    pub fn apply_path_tags(&mut self, fixed: &HashSet<kxmodel::DeviceId>, opts: &PathTagOptions) -> std::io::Result<PathTagReport> {
        let fixed: HashSet<i64> = fixed.iter().map(|d| d.as_i64()).collect();
        let fixed = &fixed;
        let pattern = opts.pattern.as_str();
        let mut rep = PathTagReport::default();
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let principle: HashSet<i64> = nums.iter().copied().filter(|n| self.is_principle_sheet(*n)).collect();
        if opts.split_strips {
            self.split_strips_by_path(fixed, &principle);
        }
        let Some(p) = self.project() else { return Ok(rep) };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        // Kennzeichen-Datensätze nach Nummer (Project::ken sucht linear: bei 3500 Symbolen und 800 Kennzeichen zu teuer
        // für einen Lauf nach jeder Änderung)
        let ken_rec: HashMap<i64, &crate::raw::Record> = p.kens().map(|r| (rec_index(r), r)).collect();
        // Teilsymbole je Hauptsymbol
        let mut subs: HashMap<i64, Vec<i64>> = HashMap::new();
        for s in p.symbols() {
            if let Some(m) = master_of(s) {
                subs.entry(m).or_default().push(rec_index(s));
            }
        }
        let mut units: Vec<Unit> = Vec::new();
        let mut seen_ken: HashSet<i64> = HashSet::new();
        // nach Lage sortiert, damit bei Geräten (nicht Klemmen) das erste Hauptsymbol zählt
        let mut syms: Vec<(&crate::raw::Record, PlaceKey)> = p
            .symbols()
            .map(|s| {
                let pge: i64 = s.get_str("pge").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                let page = page_num.get(&pge).copied().unwrap_or(0);
                let col: i64 = s.get_str("lage").and_then(|l| l.split('.').nth(1).and_then(|c| c.trim().parse().ok())).unwrap_or(0);
                let pt = s.get("pt").map(|l| crate::num::parse_nums(l.value())).unwrap_or_default();
                (s, (page, col, pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0)))
            })
            .collect();
        syms.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (s, key) in syms {
            let kind = s.get_str("kind").unwrap_or_default().trim().to_string();
            if !kind.starts_with('M') || (kind.contains("Kab") && !opts.cables) || kind.contains("Abb") || principle.contains(&key.0) || key.0 == 0 || key.1 == 0 {
                continue;
            }
            let Some(ken) = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()) else { continue };
            if fixed.contains(&ken) {
                continue;
            }
            let Some(kr) = ken_rec.get(&ken) else { continue };
            let (letter, _) = split_tag(&kr.get_str("txt").unwrap_or_default());
            if letter.is_empty() || !letter.chars().all(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            // eine Leiste mit mehreren Hauptklemmen ist eine Einheit, ausser sie wird aufgeteilt
            let terminal = kind.contains("Kle") && opts.split_strips;
            if !terminal && !seen_ken.insert(ken) {
                continue;
            }
            let master = rec_index(s);
            units.push(Unit {
                master,
                subs: subs.get(&master).cloned().unwrap_or_default(),
                ken,
                letter,
                anl: kr.get_str("anl").unwrap_or_default(),
                ort: kr.get_str("ort").unwrap_or_default(),
                kind,
                key,
            });
        }
        // belegte Kennzeichen der Geräte, die nicht mitmachen (Kabel, fixierte …)
        let taking: HashSet<i64> = units.iter().map(|u| u.ken).collect();
        // (Abbruchstellen tragen das Kennzeichen ihres Herkunftsgeräts mit und belegen nichts)
        let reserved: HashSet<(String, String, String)> = p
            .kens()
            .filter(|r| !taking.contains(&rec_index(r)) && !r.get_str("kind").is_some_and(|k| k.contains("Abb") && !k.trim().starts_with('M')))
            .map(|r| (r.get_str("txt").unwrap_or_default().trim().to_ascii_uppercase(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default()))
            .collect();
        // je Kennzeichen-Datensatz: die erste Einheit behält ihn, weitere (aufgeteilte Leisten) bekommen einen neuen
        let mut first_of: HashMap<i64, usize> = HashMap::new();
        for (i, u) in units.iter().enumerate() {
            first_of.entry(u.ken).or_insert(i);
        }
        let base_of = |u: &Unit| path_base(pattern, &u.letter, u.key.0, u.key.1);
        let cur_of = |u: &Unit| ken_rec.get(&u.ken).and_then(|r| r.get_str("txt")).unwrap_or_default().trim().to_string();
        let mut name: Vec<String> = vec![String::new(); units.len()];
        if opts.reorder {
            // Namen je Gruppe (Anlage, Ort, Grundname): mehrere bekommen .1, .2 in Lesereihenfolge
            let mut groups: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
            for (i, u) in units.iter().enumerate() {
                groups.entry((u.anl.clone(), u.ort.clone(), base_of(u))).or_default().push(i);
            }
            for ((anl, ort, base), mut v) in groups {
                v.sort_by(|a, b| (units[*a].key.2, units[*a].key.3).partial_cmp(&(units[*b].key.2, units[*b].key.3)).unwrap_or(std::cmp::Ordering::Equal));
                let free = |t: &str| !reserved.contains(&(t.to_ascii_uppercase(), anl.clone(), ort.clone()));
                if v.len() == 1 && free(&base) {
                    name[v[0]] = base;
                    continue;
                }
                let mut k = 1;
                for i in v {
                    while !free(&format!("{base}.{k}")) {
                        k += 1;
                    }
                    name[i] = format!("{base}.{k}");
                    k += 1;
                }
            }
        } else {
            // stabil: passende Kennzeichen bleiben (bei Gleichstand das ältere Gerät), die übrigen in Lesereihenfolge
            // den Grundnamen oder den kleinsten freien Index
            let mut taken: HashSet<(String, String, String)> = reserved.clone();
            let mut todo: Vec<usize> = Vec::new();
            let mut by_age: Vec<usize> = (0..units.len()).collect();
            by_age.sort_by_key(|i| units[*i].master);
            for i in by_age {
                let u = &units[i];
                let cur = cur_of(u);
                if first_of[&u.ken] == i && fits_base(&cur, &base_of(u)) && taken.insert((cur.to_ascii_uppercase(), u.anl.clone(), u.ort.clone())) {
                    name[i] = cur;
                } else {
                    todo.push(i);
                }
            }
            todo.sort_by(|a, b| units[*a].key.partial_cmp(&units[*b].key).unwrap_or(std::cmp::Ordering::Equal));
            for i in todo {
                let u = &units[i];
                let base = base_of(u);
                let mut cand = base.clone();
                let mut k = 1;
                while !taken.insert((cand.to_ascii_uppercase(), u.anl.clone(), u.ort.clone())) {
                    cand = format!("{base}.{k}");
                    k += 1;
                }
                name[i] = cand;
            }
        }
        let changes: Vec<usize> = (0..units.len())
            .filter(|i| {
                let u = &units[*i];
                first_of[&u.ken] != *i || cur_of(u) != name[*i]
            })
            .collect();
        if changes.is_empty() {
            return Ok(rep);
        }
        let old_text: HashMap<usize, String> = changes.iter().map(|i| (*i, cur_of(&units[*i]))).collect();
        // Schritt 1: die Datensätze, die umbenannt werden, frei machen
        let mut tmp: Vec<(i64, String, i64)> = Vec::new();
        for i in changes.iter().filter(|i| first_of[&units[**i].ken] == **i) {
            tmp.push((units[*i].ken, format!("~{}", units[*i].ken), 0));
        }
        self.apply_ken_renames(&tmp)?;
        // Schritt 2: aufgeteilte Leisten auf eigene Datensätze, dann alle Namen setzen
        let mut final_names: Vec<(i64, String, i64)> = Vec::new();
        let mut moved: Vec<(i64, i64)> = Vec::new();
        let mut strips: HashSet<i64> = HashSet::new();
        for &i in &changes {
            let u = &units[i];
            let num = split_tag(&name[i]).1.unwrap_or(1);
            if first_of[&u.ken] == i {
                final_names.push((u.ken, name[i].clone(), num));
                // nur aufgeteilte Leisten bekommen neue Klemmennummern; eine umbenannte behält ihre
                if u.kind.contains("Kle") && opts.split_strips {
                    strips.insert(u.ken);
                }
                continue;
            }
            let Some(p) = self.project_mut() else { break };
            let nk = p.intern_ken(&format!("~new{}", u.master), &u.kind, &u.anl, &u.ort);
            for s in std::iter::once(u.master).chain(u.subs.iter().copied()) {
                if let Some(mut r) = p.sym(s).cloned() {
                    r.set_ordered("ken", &nk.to_string(), crate::project::SYM_ORDER);
                    p.put_sym(r);
                    p.ken_used_delta(u.ken, -1);
                    p.ken_used_delta(nk, 1);
                }
            }
            moved.push((u.master, nk));
            final_names.push((nk, name[i].clone(), num));
            strips.insert(nk);
            strips.insert(u.ken);
        }
        // Abbruchstellen mit dem alten Kennzeichen eines umbenannten Geräts (nicht aufgeteilter Leisten) folgen
        let mut follow: HashMap<(String, String, String), String> = HashMap::new();
        let mut split: HashSet<i64> = HashSet::new();
        for &i in &changes {
            if first_of[&units[i].ken] != i {
                split.insert(units[i].ken);
            }
        }
        for &i in &changes {
            let u = &units[i];
            if first_of[&u.ken] == i && !split.contains(&u.ken) && !old_text[&i].is_empty() {
                follow.insert((old_text[&i].to_ascii_uppercase(), u.anl.clone(), u.ort.clone()), name[i].clone());
            }
        }
        if let Some(p) = self.project() {
            for r in p.kens().filter(|r| r.get_str("kind").is_some_and(|k| k.contains("Abb") && !k.trim().starts_with('M'))) {
                let key = (r.get_str("txt").unwrap_or_default().trim().to_ascii_uppercase(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default());
                if let Some(nn) = follow.get(&key) {
                    final_names.push((rec_index(r), nn.clone(), split_tag(nn).1.unwrap_or(1)));
                }
            }
        }
        self.apply_ken_renames(&final_names)?;
        // das Kennzeichen-Feld der umgezogenen Hauptsymbole zeigt den neuen Datensatz
        for (master, nk) in moved {
            let Some(p) = self.project() else { break };
            let Some(kr) = p.ken(nk).cloned() else { continue };
            for n in &nums {
                let hits: Vec<usize> = self.pages[n].doc.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "sKen" && o.raw_int("sym") == Some(master)).map(|(i, _)| i).collect();
                if hits.is_empty() {
                    continue;
                }
                let t = self.display_tag(&kr, *n);
                let doc = self.doc_mut(*n).expect("Blatt geladen");
                let enc = doc.enc;
                for i in hits {
                    let o = &mut doc.objects[i];
                    o.set_text(&t, enc);
                    super::fit_rect(o, &t);
                }
            }
        }
        for i in &changes {
            rep.renamed.push((old_text[i].clone(), name[*i].clone()));
        }
        rep.renamed.retain(|(a, b)| a != b);
        // Klemmen der geänderten Leisten fortlaufend
        for k in strips {
            rep.terminals += self.number_terminals("Kle_X", Some(crate::devices::device_id(k)), 1, true, "")?;
        }
        Ok(rep)
    }

    /// Teilt Leisten, deren Klemmen ohne Kennzeichen abgesetzt in anderen Pfaden stehen: je Block wird die erste Klemme
    /// zur Hauptklemme (siehe Modulbeschreibung). Das Kennzeichen bleibt vorerst dasselbe; die Regel gibt danach jedem
    /// Block seinen Namen und seine Nummern. Liefert die Zahl neuer Hauptklemmen.
    fn split_strips_by_path(&mut self, fixed: &HashSet<i64>, principle: &HashSet<i64>) -> usize {
        let Some(p) = self.project() else { return 0 };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        let place = |s: &crate::raw::Record| -> PlaceKey {
            let pge: i64 = s.get_str("pge").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            let col: i64 = s.get_str("lage").and_then(|l| l.split('.').nth(1).and_then(|c| c.trim().parse().ok())).unwrap_or(0);
            let pt = s.get("pt").map(|l| crate::num::parse_nums(l.value())).unwrap_or_default();
            (page_num.get(&pge).copied().unwrap_or(0), col, pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0))
        };
        let mut members: HashMap<i64, Vec<(i64, PlaceKey)>> = HashMap::new();
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default();
            let kind = kind.trim();
            if !kind.ends_with("Kle_X") {
                continue;
            }
            let m = if kind.starts_with('M') { Some(rec_index(s)) } else { master_of(s) };
            if let Some(m) = m {
                members.entry(m).or_default().push((rec_index(s), place(s)));
            }
        }
        // je Leiste: Blöcke in Lesereihenfolge; (Vorbild, neue Hauptklemme, ihre übrigen Klemmen)
        let mut plans: Vec<(i64, i64, Vec<i64>)> = Vec::new();
        let mut masters: Vec<i64> = members.keys().copied().collect();
        masters.sort();
        for m in masters {
            let Some(mr) = p.sym(m) else { continue };
            let is_master = mr.get_str("kind").is_some_and(|k| k.trim().starts_with('M'));
            let is_fixed = mr.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).is_some_and(|k| fixed.contains(&k));
            if !is_master || is_fixed {
                continue;
            }
            let mut v = members.remove(&m).unwrap_or_default();
            if v.len() < 2 || v.iter().any(|x| principle.contains(&x.1 .0) || x.1 .0 == 0) {
                continue;
            }
            v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            let mut blocks: Vec<Vec<i64>> = vec![vec![v[0].0]];
            let mut start = v[0].1;
            for w in v.windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let gap = ((a.3 - b.3).powi(2) + (a.2 - b.2).powi(2)).sqrt();
                if (b.0, b.1) != (start.0, start.1) && (b.0 != a.0 || gap > STRIP_GAP) {
                    blocks.push(Vec::new());
                    start = b;
                }
                blocks.last_mut().expect("mindestens ein Block").push(w[1].0);
            }
            for b in blocks.into_iter().filter(|b| !b.contains(&m)) {
                plans.push((m, b[0], b[1..].to_vec()));
            }
        }
        let mut n = 0;
        for (m, nm, rest) in plans {
            if !self.promote_terminal(nm, m) {
                continue;
            }
            n += 1;
            if let Some(p) = self.project_mut() {
                for s in rest {
                    if let Some(mut r) = p.sym(s).cloned() {
                        r.set("sym", &nm.to_string());
                        p.put_sym(r);
                    }
                }
            }
        }
        n
    }

    /// Macht die Klemme `sub` zur Hauptklemme nach dem Vorbild der Hauptklemme `like`: im Projekt Art, Zeichen und Name,
    /// ohne Verweis auf eine Hauptklemme; auf dem Blatt die Grafik und Kopien der Texte Kennzeichen und Typ, an der
    /// gleichen Stelle relativ zum Symbol.
    fn promote_terminal(&mut self, sub: i64, like: i64) -> bool {
        let Some((pm, om)) = self.locate_sym_slots(like) else { return false };
        let Some((ps, os)) = self.locate_sym_slots(sub) else { return false };
        let Some(dm) = self.doc(pm) else { return false };
        let Some(sm) = om.iter().copied().find(|i| dm.objects[*i].raw_kind() == "Symb") else { return false };
        let pt_m = dm.objects[sm].raw_nums("pt").unwrap_or_default();
        let kind_m = dm.objects[sm].rec.get_str("kind").unwrap_or_default();
        let ext_m = dm.objects[sm].raw_int("ext").and_then(|e| dm.ext(e)).cloned();
        let texts: Vec<crate::doc::Obj> = om.iter().map(|i| &dm.objects[*i]).filter(|o| o.raw_kind() == "sKen" || o.raw_kind() == "sTyp").cloned().collect();
        let Some(ds) = self.doc(ps) else { return false };
        let Some(ss) = os.iter().copied().find(|i| ds.objects[*i].raw_kind() == "Symb") else { return false };
        let Some(end) = os.iter().copied().filter(|i| ds.objects[*i].raw_kind() == "SEnd").max() else { return false };
        let beg = os.iter().copied().filter(|i| ds.objects[*i].raw_kind() == "SBeg").min();
        let pt_s = ds.objects[ss].raw_nums("pt").unwrap_or_default();
        if pt_m.len() < 2 || pt_s.len() < 2 {
            return false;
        }
        let (dx, dy) = (pt_s[0] - pt_m[0], pt_s[1] - pt_m[1]);
        // im Projekt
        {
            let Some(p) = self.project_mut() else { return false };
            let (Some(mr), Some(mut sr)) = (p.sym(like).cloned(), p.sym(sub).cloned()) else { return false };
            for key in ["kind", "sign", "name"] {
                if let Some(v) = mr.get_str(key) {
                    sr.set(key, v.trim());
                }
            }
            sr.remove("sym");
            p.put_sym(sr);
        }
        // auf dem Blatt
        let Some(d) = self.doc_mut(ps) else { return false };
        if !kind_m.trim().is_empty() {
            d.objects[ss].rec.set("kind", kind_m.trim());
        }
        if let Some(e) = ext_m {
            let n = d.intern_ext(e);
            d.objects[ss].rec.set("ext", &n.to_string());
        }
        let mut bb: Option<[f64; 4]> = beg.and_then(|b| d.objects[b].raw_nums("bound")).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]);
        for (k, mut o) in texts.into_iter().enumerate() {
            o.translate(dx, dy);
            o.rec.set("sym", &sub.to_string());
            if let Some(r) = o.raw_nums("rect").filter(|v| v.len() >= 4) {
                let b = bb.get_or_insert([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
                *b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])];
            }
            d.objects.insert(end + k, o);
        }
        if let (Some(b), Some(bb)) = (beg, bb) {
            d.objects[b].raw_set_nums("bound", &[bb[0].floor(), bb[1].floor(), (bb[2] - bb[0]).ceil(), (bb[3] - bb[1]).ceil()]);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample() -> Option<(Session, PathBuf)> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        if !src.exists() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("ms-pathtags-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dst = dir.join("Schema_A3.ewf");
        std::fs::create_dir_all(&dst).unwrap();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            if e.path().is_file() {
                std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
            }
        }
        Some((Session::open(&dst).unwrap(), dir))
    }

    /// Die Regel, wie sie vor der Referenz gebaut war: Index neu ordnen, Kabel fortlaufend, Leisten aufteilen.
    fn old_style() -> PathTagOptions {
        PathTagOptions { pattern: String::new(), reorder: true, split_strips: true, cables: false }
    }

    fn tags(s: &Session) -> Vec<String> {
        let mut v: Vec<String> = s.project().unwrap().kens().filter_map(|r| r.get_str("txt")).map(|t| t.trim().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn devices_and_strips_follow_their_path() {
        let Some((mut s, _dir)) = sample() else { return };
        let rep = s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let t = tags(&s);
        // M1 steht auf Blatt 11, Pfad 4; Q1 auf Blatt 10, Pfad 1
        assert!(t.contains(&"11M4".to_string()), "{t:?}");
        assert!(t.contains(&"10Q1".to_string()), "{t:?}");
        // die Leiste X1 (heute über mehrere Pfade) ist aufgeteilt
        assert!(t.contains(&"10X1".to_string()) && t.contains(&"11X2".to_string()), "{t:?}");
        // Kabel bleiben fortlaufend
        assert!(t.contains(&"W1".to_string()), "{t:?}");
        assert!(!rep.renamed.is_empty());
        // keine doppelten Kennzeichen je Anlage und Ort
        let p = s.project().unwrap();
        let mut keys: Vec<(String, String, String)> =
            p.kens().map(|r| (r.get_str("txt").unwrap_or_default(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default())).filter(|k| !k.0.is_empty()).collect();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        let all: Vec<(String, String, String, i64, String)> = p
            .kens()
            .map(|r| (r.get_str("txt").unwrap_or_default(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default(), rec_index(r), r.get_str("kind").unwrap_or_default()))
            .collect();
        // Abbruchstellen zeigen das Kennzeichen ihres Herkunftsgeräts: F2 wurde 12F1
        assert!(all.iter().filter(|a| a.4 == "lAbb").all(|a| a.0 == "12F1"), "{all:?}");
        let all: Vec<_> = all.into_iter().filter(|a| !a.4.contains("Abb")).collect();
        let dups: Vec<_> = all.iter().filter(|a| all.iter().filter(|b| b.0 == a.0 && b.1 == a.1 && b.2 == a.2 && !a.0.is_empty()).count() > 1).collect();
        assert!(dups.is_empty(), "doppeltes Kennzeichen: {dups:?}");
        let _ = (keys, n);
        // zweiter Lauf: nichts mehr zu tun
        assert_eq!(s.apply_path_tags(&HashSet::new(), &old_style()).unwrap(), PathTagReport::default());
    }

    #[test]
    fn index_appears_and_disappears() {
        let Some((mut s, _dir)) = sample() else { return };
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        // Blatt 12, Pfad 2: dort stehen schon drei Hauptklemmen untereinander? Zähle die 12X2-Leisten
        let x122: Vec<String> = tags(&s).into_iter().filter(|t| t.starts_with("12X2")).collect();
        assert!(x122.len() >= 2 && x122.iter().all(|t| t.contains('.')), "mehrere Leisten in einem Pfad brauchen einen Index: {x122:?}");
        // alle bis auf eine löschen: der Index fällt weg
        let p = s.project().unwrap();
        let masters: Vec<i64> = p.symbols().filter(|r| r.get_str("lage").is_some_and(|l| l.trim() == "12.2") && r.get_str("kind").is_some_and(|k| k.trim() == "MKle_X")).map(rec_index).collect();
        assert!(masters.len() >= 2);
        for m in &masters[1..] {
            let (pg, objs) = s.locate_sym_slots(*m).unwrap();
            s.delete_objects_slots(pg, &objs);
        }
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let x122: Vec<String> = tags(&s).into_iter().filter(|t| t.starts_with("12X2")).collect();
        assert!(x122.contains(&"12X2".to_string()), "{x122:?}");
    }

    #[test]
    fn fixed_tags_stay_and_block_their_name() {
        let Some((mut s, _dir)) = sample() else { return };
        let p = s.project().unwrap();
        let m1 = p.kens().find(|r| r.get_str("txt").is_some_and(|t| t.trim() == "M1")).map(rec_index).unwrap();
        let fixed: HashSet<kxmodel::DeviceId> = [crate::devices::device_id(m1)].into_iter().collect();
        s.apply_path_tags(&fixed, &old_style()).unwrap();
        assert!(tags(&s).contains(&"M1".to_string()));
    }

    /// Leiste -X1 im Lüftungs-Demo: eine Hauptklemme in Pfad 2, Klemmen 1-4 dort (die vierte knapp in Pfad 3), 5-8 als
    /// Teilklemmen abgesetzt in Pfad 5 beim zweiten Motor. Nach der Regel: -101X2 mit 1-4 und -101X5 mit 1-4, die neue
    /// Hauptklemme trägt ihren Namen sichtbar auf dem Blatt; ein zweiter Lauf ändert nichts.
    #[test]
    fn subs_in_another_path_become_their_own_strip() {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Lueftung_Buero.ewf");
        if !src.exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ms-pathtags-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dst = dir.join("Lueftung_Buero.ewf");
        std::fs::create_dir_all(&dst).unwrap();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
        }
        let mut s = Session::open(&dst).unwrap();
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let t = tags(&s);
        assert!(t.contains(&"101X2".to_string()) && t.contains(&"101X5".to_string()) && !t.contains(&"X1".to_string()), "{t:?}");
        // je Leiste ihre Klemmen 1-4, in Lesereihenfolge
        let p = s.project().unwrap();
        let ken_of = |name: &str| p.kens().find(|r| r.get_str("txt").is_some_and(|x| x.trim() == name)).map(rec_index).unwrap();
        for strip in ["101X2", "101X5"] {
            let k = ken_of(strip);
            let mut v: Vec<(f64, String, String)> = p
                .symbols()
                .filter(|r| r.get_str("ken").is_some_and(|x| x.trim().parse::<i64>().ok() == Some(k)))
                .map(|r| (crate::num::parse_nums(r.get("pt").unwrap().value())[0], r.get_str("ans").unwrap_or_default().trim().to_string(), r.get_str("kind").unwrap_or_default().trim().to_string()))
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(v.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4"], "{strip}: {v:?}");
            assert_eq!(v.iter().filter(|x| x.2.starts_with('M')).count(), 1, "{strip}: genau eine Hauptklemme {v:?}");
            assert!(v[0].2.starts_with('M'), "{strip}: die erste Klemme ist die Hauptklemme {v:?}");
        }
        let on_sheet: Vec<String> = s.doc(101).unwrap().objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).map(|x| x.trim().to_string()).collect();
        assert!(on_sheet.iter().any(|x| x == "-101X5"), "Name der neuen Leiste auf dem Blatt: {on_sheet:?}");
        assert!(s.apply_path_tags(&HashSet::new(), &old_style()).unwrap().renamed.is_empty(), "zweiter Lauf ändert nichts");
        // gespeichert und neu geöffnet: dasselbe
        s.save().unwrap();
        let s2 = Session::open(&dst).unwrap();
        assert_eq!(tags(&s2), tags(&s));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Das Muster ist einstellbar: `{bk}{blatt}{pfad}` ergibt M114 statt 11M4; Muster ohne Kennbuchstabe oder Pfad
    /// werden abgelehnt; Kennzeichen mit Blatt vorne werden richtig zerlegt.
    #[test]
    fn pattern_is_adjustable() {
        assert_eq!(path_base("", "M", 101, 2), "101M2");
        assert_eq!(path_base("{bk}{blatt}{pfad}", "M", 101, 2), "M1012");
        assert_eq!(path_base("{blatt}.{bk}{pfad}", "X", 400, 2), "400.X2");
        assert!(check_pattern("{blatt}{pfad}").is_err() && check_pattern("{blatt}-{bk}{pfad}").is_err());
        assert!(check_pattern("{blatt}_{bk}{pfad}").is_ok());
        assert_eq!(split_tag("101M2"), ("M".to_string(), Some(2)));
        assert_eq!(split_tag("-101X2.1"), ("X".to_string(), Some(2)));
        assert_eq!(split_tag("K12"), ("K".to_string(), Some(12)));
        let Some((mut s, dir)) = sample() else { return };
        s.apply_path_tags(&HashSet::new(), &PathTagOptions { pattern: "{bk}{blatt}{pfad}".into(), ..old_style() }).unwrap();
        assert!(tags(&s).contains(&"M114".to_string()), "{:?}", tags(&s));
        // umgestellt auf den Standard: dieselben Geräte, Blatt vorne
        s.apply_path_tags(&HashSet::new(), &old_style()).unwrap();
        let t = tags(&s);
        assert!(t.contains(&"11M4".to_string()) && !t.contains(&"M114".to_string()), "{t:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Standard (wie ein fertiges Projekt „Nach Pfad“): ein passendes Kennzeichen bleibt, auch mit Index; ein
    /// unpassendes bekommt den Grundnamen; ein zweites gleiches Gerät im Pfad bekommt den kleinsten freien Index.
    #[test]
    fn stable_index_keeps_fitting_tags() {
        assert!(fits_base("714W4.2", "714W4") && fits_base("714w4", "714W4") && !fits_base("714W41", "714W4") && !fits_base("714W4.", "714W4") && !fits_base("714W4.01", "714W4"));
        let Some((mut s, dir)) = sample() else { return };
        let opts = PathTagOptions::default();
        s.apply_path_tags(&HashSet::new(), &opts).unwrap();
        assert!(tags(&s).contains(&"11M4".to_string()), "{:?}", tags(&s));
        assert_eq!(s.apply_path_tags(&HashSet::new(), &opts).unwrap(), PathTagReport::default(), "zweiter Lauf ändert nichts");
        let ken_of = |s: &Session, t: &str| s.project().unwrap().kens().find(|r| r.get_str("txt").is_some_and(|x| x.trim() == t)).map(rec_index).unwrap();
        // Index passt zum Platz: bleibt (Schilder in der Anlage stimmen weiter)
        let m = ken_of(&s, "11M4");
        s.apply_ken_renames(&[(m, "11M4.3".into(), 4)]).unwrap();
        assert!(s.apply_path_tags(&HashSet::new(), &opts).unwrap().renamed.is_empty());
        assert!(tags(&s).contains(&"11M4.3".to_string()));
        // passt nicht (anderer Pfad): bekommt den Grundnamen
        s.apply_ken_renames(&[(m, "11M7".into(), 7)]).unwrap();
        let rep = s.apply_path_tags(&HashSet::new(), &opts).unwrap();
        assert_eq!(rep.renamed, vec![("11M7".to_string(), "11M4".to_string())]);
        // Kabel zählen nach Pfad
        assert!(!tags(&s).contains(&"W1".to_string()), "{:?}", tags(&s));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn header_modes() {
        assert_eq!(mode_pattern("bks_pre_upr"), Some("{blatt}{bk}{pfad}"));
        assert_eq!(mode_pattern("kbs_pre"), Some("{bk}{blatt}{pfad}"));
        assert_eq!(mode_pattern("knn_pre_anl_upr_din"), None);
        assert_eq!(mode_pattern("man"), None);
    }
}
