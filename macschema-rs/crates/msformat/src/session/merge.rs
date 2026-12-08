//! Zusammenführen (Etappe E2.3c-3): eine Änderung zurücknehmen oder wiederholen, auch wenn seither ein anderer am
//! selben Blatt oder an der Projektdatei gearbeitet hat. Der Vorschlag der KI liegt neben der Arbeit des Nutzers:
//! Verwerfen nimmt nur die Änderungen der KI zurück, Rückgängig nur die des Nutzers.
//!
//! Die Regel ist überall dieselbe: Was die Änderung von `from` nach `to` geführt hat, wird nachgeführt, wo der jetzige
//! Stand noch `from` ist. Hat ein anderer dasselbe Stück seither anders geändert, bleibt seines (ein Widerspruch, gezählt).
//! Zähler, die das Programm laufend nachführt (`used`, `cnt` in der Projektdatei), bekommen beide Änderungen.

use crate::raw::{Entry, Item, Line, RawFile, Record, Section};
use std::collections::{HashMap, HashSet};

/// Zeilen der Projektdatei, die mitzählen (Verwendungen eines Kennzeichens, Geräte im Schrank).
const COUNTERS: &[&[u8]] = &[b"used", b"cnt"];

/// Zeichenreihenfolge nach dem Zusammenführen: der jetzige Stand ohne `drop`; was `bring` zurückbringt, kommt hinter
/// seinen nächsten Vorgänger in `to`, der noch da ist (sonst nach vorn).
pub(super) fn order(cur: &[u32], drop: &HashSet<u32>, bring: &HashSet<u32>, to: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = cur.iter().copied().filter(|i| !drop.contains(i) && !bring.contains(i)).collect();
    for (k, id) in to.iter().enumerate().filter(|(_, i)| bring.contains(i)) {
        let at = to[..k].iter().rev().find_map(|p| out.iter().position(|x| x == p)).map(|i| i + 1).unwrap_or(0);
        out.insert(at, *id);
    }
    out
}

/// Zeile für Zeile: was nur eine Seite geändert hat, gilt; Zähler bekommen beide Änderungen. `None` bei einem
/// Widerspruch (dieselbe Zeile auf beiden Seiten anders, oder eine andere Zahl Zeilen).
fn lines(cur: &[Line], from: &[Line], to: &[Line]) -> Option<Vec<Line>> {
    if cur.len() != from.len() || from.len() != to.len() {
        return None;
    }
    let num = |l: &Line| l.value_str().trim().parse::<i64>().ok();
    cur.iter()
        .zip(from)
        .zip(to)
        .map(|((c, f), t)| {
            if f == t {
                Some(c.clone())
            } else if c == f {
                Some(t.clone())
            } else if c.key() == f.key() && f.key() == t.key() && COUNTERS.contains(&f.key()) {
                Some(Line::new(format!("{} {}", f.key_str(), (num(c)? + num(t)? - num(f)?).max(0))))
            } else {
                None
            }
        })
        .collect()
}

fn record(cur: &Record, from: &Record, to: &Record) -> Option<Record> {
    if cur.head != from.head || from.head != to.head {
        return None;
    }
    Some(Record { head: cur.head.clone(), lines: lines(&cur.lines, &from.lines, &to.lines)?, end: cur.end.clone() })
}

fn records(s: &Section) -> HashMap<&[u8], &Record> {
    s.records().map(|r| (r.head.text.as_slice(), r)).collect()
}

fn loose_lines(s: &Section) -> Vec<Line> {
    s.entries
        .iter()
        .filter_map(|e| match e {
            Entry::Line(l) => Some(l.clone()),
            Entry::Record(_) => None,
        })
        .collect()
}

/// Ein Abschnitt der Projektdatei, Datensatz für Datensatz (nach Kopfzeile, z. B. `Sym 12`). Liefert die Widersprüche.
fn section(cur: &mut Section, from: &Section, to: &Section) -> usize {
    let mut conflicts = 0;
    // lose Zeilen (selten): an ihrer Stelle
    let (lc, lf, lt) = (loose_lines(cur), loose_lines(from), loose_lines(to));
    if lf != lt {
        match lines(&lc, &lf, &lt) {
            Some(new) => {
                let mut it = new.into_iter();
                for e in cur.entries.iter_mut() {
                    if let Entry::Line(l) = e {
                        *l = it.next().expect("gleich viele Zeilen");
                    }
                }
            }
            None => conflicts += 1,
        }
    }
    let (rf, rt) = (records(from), records(to));
    let mut keys: Vec<Vec<u8>> = from.records().chain(to.records()).map(|r| r.head.text.clone()).collect();
    let mut seen = HashSet::new();
    keys.retain(|k| seen.insert(k.clone()));
    let to_keys: Vec<&[u8]> = to.records().map(|r| r.head.text.as_slice()).collect();
    for k in &keys {
        let (f, t) = (rf.get(k.as_slice()).copied(), rt.get(k.as_slice()).copied());
        if f == t {
            continue;
        }
        let at = cur.entries.iter().position(|e| matches!(e, Entry::Record(r) if r.head.text == *k));
        let c = at.and_then(|i| match &cur.entries[i] {
            Entry::Record(r) => Some(r),
            Entry::Line(_) => None,
        });
        if c == f {
            match (at, t) {
                (Some(i), Some(t)) => cur.entries[i] = Entry::Record(t.clone()),
                (Some(i), None) => {
                    cur.entries.remove(i);
                }
                (None, Some(t)) => {
                    // hinter den nächsten Vorgänger in `to`, der noch da ist
                    let k_at = to_keys.iter().position(|x| *x == k.as_slice()).unwrap_or(0);
                    let after = to_keys[..k_at].iter().rev().find_map(|p| cur.entries.iter().position(|e| matches!(e, Entry::Record(r) if r.head.text == *p)));
                    let i = after.map(|i| i + 1).unwrap_or_else(|| cur.entries.iter().position(|e| matches!(e, Entry::Record(_))).unwrap_or(cur.entries.len()));
                    cur.entries.insert(i, Entry::Record(t.clone()));
                }
                (None, None) => {}
            }
            continue;
        }
        match (c, f, t) {
            (Some(c), Some(f), Some(t)) => match record(c, f, t) {
                Some(r) => cur.entries[at.expect("c kommt von at")] = Entry::Record(r),
                None => conflicts += 1,
            },
            _ => conflicts += 1,
        }
    }
    // die Zahl im Kopf (`SYMBOLS 34`) folgt den Datensätzen
    if cur.head.value().split(|b| *b == b' ').next().is_some_and(|v| std::str::from_utf8(v).ok().and_then(|v| v.trim().parse::<usize>().ok()).is_some()) {
        let n = cur.records().count();
        cur.set_count(n);
    }
    conflicts
}

fn sections(f: &RawFile) -> HashMap<&str, &Section> {
    f.items
        .iter()
        .filter_map(|i| match i {
            Item::Section(s) => Some((s.name(), s)),
            Item::Line(_) => None,
        })
        .collect()
}

fn top_lines(f: &RawFile) -> Vec<Line> {
    f.items
        .iter()
        .filter_map(|i| match i {
            Item::Line(l) => Some(l.clone()),
            Item::Section(_) => None,
        })
        .collect()
}

/// Die Projektdatei von `from` nach `to` führen, wo `cur` noch `from` ist. Liefert die Widersprüche.
pub(super) fn raw(cur: &mut RawFile, from: &RawFile, to: &RawFile) -> usize {
    let mut conflicts = 0;
    if from.header != to.header {
        if cur.header == from.header {
            cur.header = to.header.clone();
        } else {
            conflicts += 1;
        }
    }
    let (lc, lf, lt) = (top_lines(cur), top_lines(from), top_lines(to));
    if lf != lt {
        match lines(&lc, &lf, &lt) {
            Some(new) => {
                let mut it = new.into_iter();
                for i in cur.items.iter_mut() {
                    if let Item::Line(l) = i {
                        *l = it.next().expect("gleich viele Zeilen");
                    }
                }
            }
            None => conflicts += 1,
        }
    }
    let (sf, st) = (sections(from), sections(to));
    let mut names: Vec<&str> = from.items.iter().chain(&to.items).filter_map(|i| if let Item::Section(s) = i { Some(s.name()) } else { None }).collect();
    let mut seen = HashSet::new();
    names.retain(|n| seen.insert(*n));
    for name in names {
        let (f, t) = (sf.get(name).copied(), st.get(name).copied());
        if f == t {
            continue;
        }
        let at = cur.items.iter().position(|i| matches!(i, Item::Section(s) if s.name() == name));
        match (at, f, t) {
            (Some(i), Some(f), Some(t)) => {
                if let Item::Section(c) = &mut cur.items[i] {
                    conflicts += section(c, f, t);
                }
            }
            // ein ganzer Abschnitt kam oder ging
            (Some(i), Some(f), None) => {
                if matches!(&cur.items[i], Item::Section(c) if c == f) {
                    cur.items.remove(i);
                } else {
                    conflicts += 1;
                }
            }
            (None, None, Some(t)) => {
                let order: Vec<&str> = to.items.iter().filter_map(|i| if let Item::Section(s) = i { Some(s.name()) } else { None }).collect();
                let k = order.iter().position(|n| *n == name).unwrap_or(0);
                let after = order[..k].iter().rev().find_map(|p| cur.items.iter().position(|i| matches!(i, Item::Section(s) if s.name() == *p)));
                cur.items.insert(after.map(|i| i + 1).unwrap_or(cur.items.len()), Item::Section(t.clone()));
            }
            _ => conflicts += 1,
        }
    }
    conflicts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(head: &str, lines: &[&str]) -> Record {
        let mut r = Record::new(head);
        r.lines = lines.iter().map(|l| Line::new(*l)).collect();
        r
    }

    fn sec(name: &str, recs: Vec<Record>) -> Section {
        let mut s = Section::new(name);
        s.entries = recs.into_iter().map(Entry::Record).collect();
        let n = s.records().count();
        s.set_count(n);
        s
    }

    #[test]
    fn order_keeps_the_others_and_brings_back_at_the_old_neighbour() {
        let bring: HashSet<u32> = [2].into();
        let drop: HashSet<u32> = [7].into();
        // vorher 1 2 3, die Änderung löschte 2 und setzte 7; ein anderer setzte 9 dazu
        assert_eq!(order(&[1, 3, 7, 9], &drop, &bring, &[1, 2, 3]), vec![1, 2, 3, 9]);
        // ohne Vorgänger nach vorn
        assert_eq!(order(&[3, 9], &HashSet::new(), &[1].into(), &[1, 3]), vec![1, 3, 9]);
    }

    #[test]
    fn records_merge_and_counters_add_up() {
        // die KI setzte Sym 3 und verwendete Ken 1 einmal mehr, der Nutzer setzte Sym 4 und verwendete Ken 1 auch
        let base = sec("SYMBOLS", vec![rec("Ken 1", &["used 2", "txt K1"]), rec("Sym 2", &["ken 1"])]);
        let ai = sec("SYMBOLS", vec![rec("Ken 1", &["used 3", "txt K1"]), rec("Sym 2", &["ken 1"]), rec("Sym 3", &["ken 1"])]);
        let mut cur = sec("SYMBOLS", vec![rec("Ken 1", &["used 4", "txt K1"]), rec("Sym 2", &["ken 1"]), rec("Sym 3", &["ken 1"]), rec("Sym 4", &["ken 1"])]);
        // die Änderung der KI zurücknehmen (von `ai` nach `base`)
        assert_eq!(section(&mut cur, &ai, &base), 0);
        let want = sec("SYMBOLS", vec![rec("Ken 1", &["used 3", "txt K1"]), rec("Sym 2", &["ken 1"]), rec("Sym 4", &["ken 1"])]);
        assert_eq!(cur, want, "Sym 3 weg, Sym 4 bleibt, Ken 1 zählt nur noch die Verwendung des Nutzers dazu");
    }

    #[test]
    fn a_line_both_changed_is_a_conflict_and_keeps_the_current() {
        let from = sec("S", vec![rec("Sym 1", &["txt A"])]);
        let to = sec("S", vec![rec("Sym 1", &["txt B"])]);
        let mut cur = sec("S", vec![rec("Sym 1", &["txt C"])]);
        assert_eq!(section(&mut cur, &from, &to), 1);
        assert_eq!(cur, sec("S", vec![rec("Sym 1", &["txt C"])]));
    }
}
