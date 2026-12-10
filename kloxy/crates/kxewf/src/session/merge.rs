//! Merging: take a change back or bring it again, also when someone else worked on the same sheet or the project file
//! since. The AI proposal lies next to the user's work: discarding takes back only the AI's changes, undo only the
//! user's.
//!
//! The rule is the same everywhere: what the change took from `from` to `to` is carried over where the current state is
//! still `from`. If someone else changed the same piece differently since, theirs stays (a conflict, counted). Counters
//! the program keeps up (`used`, `cnt` in the project file) get both changes.

use crate::raw::{Entry, Item, Line, RawFile, Record, Section};
use std::collections::{HashMap, HashSet};

/// Lines of the project file that count (uses of a tag, devices in the cabinet).
const COUNTERS: &[&[u8]] = &[b"used", b"cnt"];

pub(super) use kxmodel::edit::merge_order as order;

/// Line by line: what only one side changed holds; counters get both changes. `None` on a conflict (the same line
/// different on both sides, or another number of lines).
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

/// A section of the project file, record by record (by head line, e.g. `Sym 12`). Gives the number of conflicts.
fn section(cur: &mut Section, from: &Section, to: &Section) -> usize {
    let mut conflicts = 0;
    // loose lines (rare): in their place
    let (lc, lf, lt) = (loose_lines(cur), loose_lines(from), loose_lines(to));
    if lf != lt {
        match lines(&lc, &lf, &lt) {
            Some(new) => {
                let mut it = new.into_iter();
                for e in cur.entries.iter_mut() {
                    if let Entry::Line(l) = e {
                        *l = it.next().expect("as many lines");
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
                    // behind the nearest predecessor in `to` that is still there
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
                Some(r) => cur.entries[at.expect("c comes from at")] = Entry::Record(r),
                None => conflicts += 1,
            },
            _ => conflicts += 1,
        }
    }
    // the number in the head (`SYMBOLS 34`) follows the records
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

/// Takes the project file from `from` to `to` where `cur` is still `from`. Gives the number of conflicts.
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
                        *l = it.next().expect("as many lines");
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
            // a whole section came or went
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
    fn records_merge_and_counters_add_up() {
        // the AI placed Sym 3 and used Ken 1 once more, the user placed Sym 4 and used Ken 1 too
        let base = sec("SYMBOLS", vec![rec("Ken 1", &["used 2", "txt K1"]), rec("Sym 2", &["ken 1"])]);
        let ai = sec("SYMBOLS", vec![rec("Ken 1", &["used 3", "txt K1"]), rec("Sym 2", &["ken 1"]), rec("Sym 3", &["ken 1"])]);
        let mut cur = sec("SYMBOLS", vec![rec("Ken 1", &["used 4", "txt K1"]), rec("Sym 2", &["ken 1"]), rec("Sym 3", &["ken 1"]), rec("Sym 4", &["ken 1"])]);
        // take back the AI's change (from `ai` to `base`)
        assert_eq!(section(&mut cur, &ai, &base), 0);
        let want = sec("SYMBOLS", vec![rec("Ken 1", &["used 3", "txt K1"]), rec("Sym 2", &["ken 1"]), rec("Sym 4", &["ken 1"])]);
        assert_eq!(cur, want, "Sym 3 gone, Sym 4 stays, Ken 1 counts only the use of the user on top");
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
