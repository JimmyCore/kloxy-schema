//! Umkehrbare Änderung (Etappe E2.3b): was zwischen zwei Ständen der Sitzung geschah, nach Kennungen statt als ganzer
//! Stand. Je geändertem Blatt nur die Objekte, die neu, weg oder anders sind, und die Zeichenreihenfolge als Liste von
//! Kennungen; dazu Blätter, die dazukamen oder wegfielen, und die Projektdatei, wenn sie sich geändert hat.
//!
//! `Delta::revert` führt vom späteren Stand zum früheren (Rückgängig), `Delta::apply` zurück (Wiederholen). Ein
//! Rückgängig-Schritt hält damit nur, was er geändert hat, nicht eine Kopie jedes geänderten Blatts, und er kann sagen,
//! was er zurücknimmt (`Delta::changes`). Die Kennungen sind fest (E2.1): Ein Objekt, das Rückgängig zurückbringt, hat
//! wieder seine Kennung, und keine neue Kennung trifft je eine alte.

use super::*;
use crate::doc::DocRest;
use kxmodel::op::{self, Change};
use std::sync::Arc;

/// Ein Objekt mit seiner Kennung.
type Kept = (u32, Obj);

/// Projektdatei vorher, nachher.
type Mains = Box<(crate::raw::RawFile, crate::raw::RawFile)>;

/// Blätter (Nummer, Titel).
type PageList = Vec<(i64, String)>;

/// Was sich auf einem Blatt geändert hat.
enum PageDelta {
    /// in beiden Ständen geladen: nur die Unterschiede
    Changed {
        num: i64,
        /// Kennungen in Zeichenreihenfolge, vorher und nachher
        order: (Vec<u32>, Vec<u32>),
        /// nur vorher da (gelöscht)
        gone: Vec<Kept>,
        /// nur nachher da (neu)
        new: Vec<Kept>,
        /// in beiden, aber verschieden: vorher, nachher
        changed: Vec<(u32, Obj, Obj)>,
        /// Kopf, Symbolzeichnungen, Vorschau, wenn sie sich geändert haben: vorher, nachher
        rest: Option<Box<(DocRest, DocRest)>>,
        /// was sich geändert hat, als Operationen (für `changes`)
        ops: Vec<op::Op>,
    },
    /// nur vorher geladen (Blatt gelöscht)
    Gone { num: i64, doc: Arc<Doc> },
    /// nur nachher geladen (neues Blatt, oder im Schritt geladen und geändert)
    Came { num: i64, doc: Arc<Doc> },
}

/// Eine umkehrbare Änderung der Sitzung.
pub struct Delta {
    pages: Vec<PageDelta>,
    /// Projektdatei vorher, nachher (Blattliste, Blattnamen), wenn sie sich geändert hat
    main: Option<Mains>,
    main_modified: (bool, bool),
    removed: (BTreeSet<i64>, BTreeSet<i64>),
    delete_files: (BTreeSet<i64>, BTreeSet<i64>),
    /// Blattliste vorher, nachher (für `changes`)
    page_lists: (PageList, PageList),
}

fn same_obj(a: &Obj, b: &Obj) -> bool {
    a.rec == b.rec && a.style == b.style
}

/// Die Objekte eines Blatts mit ihren Kennungen (wie `Doc::ids` sie vergibt).
fn with_ids(d: &Doc) -> Vec<(u32, &Obj)> {
    d.ids().into_iter().zip(&d.objects).collect()
}

/// Ein Objekt zum Aufbewahren, mit seiner Kennung.
fn kept(id: u32, o: &Obj) -> Obj {
    let mut o = o.clone();
    o.id = id;
    o
}

/// Bis zu so vielen geänderten Blättern nennt eine Änderung ihre Operationen (`changes`); darüber (Kennzeichen im
/// ganzen Projekt) nur die Zahl der Blätter, damit das Abschliessen eines Schritts nicht hunderte Modelle baut.
const OPS_PAGES: usize = 8;

fn page_list_of(main: Option<&crate::raw::RawFile>, pages: &[(i64, Arc<Doc>, bool)]) -> Vec<(i64, String)> {
    match main {
        Some(m) => crate::project::page_infos(m).into_iter().map(|p| (p.num, p.txt)).collect(),
        None => pages.iter().map(|p| (p.0, String::new())).collect(),
    }
}

impl Delta {
    /// Die Änderung vom Stand `a` zum Stand `b` (beide von derselben Sitzung).
    pub fn between(a: &Snapshot, b: &Snapshot) -> Delta {
        let mut pages = Vec::new();
        let mut changed: Vec<(i64, &Doc, &Doc)> = Vec::new();
        for (num, da, _) in &a.pages {
            match b.pages.iter().find(|p| p.0 == *num) {
                None => pages.push(PageDelta::Gone { num: *num, doc: da.clone() }),
                Some((_, db, _)) if Arc::ptr_eq(da, db) || da.gen() == db.gen() => {}
                Some((_, db, _)) => changed.push((*num, da, db)),
            }
        }
        let with_ops = changed.len() <= OPS_PAGES;
        pages.extend(changed.into_iter().map(|(num, da, db)| page_delta(num, da, db, with_ops)));
        for (num, db, _) in &b.pages {
            if !a.pages.iter().any(|p| p.0 == *num) {
                pages.push(PageDelta::Came { num: *num, doc: db.clone() });
            }
        }
        let main = match (&a.main, &b.main) {
            (Some(x), Some(y)) if x != y => Some(Box::new((x.clone(), y.clone()))),
            _ => None,
        };
        Delta {
            pages,
            main,
            main_modified: (a.main_modified, b.main_modified),
            removed: (a.removed.clone(), b.removed.clone()),
            delete_files: (a.delete_files.clone(), b.delete_files.clone()),
            page_lists: (page_list_of(a.main.as_ref(), &a.pages), page_list_of(b.main.as_ref(), &b.pages)),
        }
    }

    /// Hat sich nichts geändert?
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty() && self.main.is_none() && self.removed.0 == self.removed.1 && self.delete_files.0 == self.delete_files.1
    }

    /// Wie viele Blätter die Änderung betrifft (geändert, neu, weg).
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Blätter, die die Änderung betrifft.
    pub fn pages(&self) -> Vec<i64> {
        self.pages
            .iter()
            .map(|p| match p {
                PageDelta::Changed { num, .. } | PageDelta::Gone { num, .. } | PageDelta::Came { num, .. } => *num,
            })
            .collect()
    }

    /// Vom späteren Stand zum früheren (Rückgängig). Die Sitzung muss im späteren Stand sein.
    pub fn revert(&self, s: &mut Session) {
        self.run(s, true);
    }

    /// Vom früheren Stand zum späteren (Wiederholen). Die Sitzung muss im früheren Stand sein.
    pub fn apply(&self, s: &mut Session) {
        self.run(s, false);
    }

    fn run(&self, s: &mut Session, back: bool) {
        let pick = |x: &(BTreeSet<i64>, BTreeSet<i64>)| if back { x.0.clone() } else { x.1.clone() };
        if let (Some(m), Some(p)) = (&self.main, s.project_mut()) {
            p.main = if back { m.0.clone() } else { m.1.clone() };
            p.reload_pages();
            let modified = if back { self.main_modified.0 } else { self.main_modified.1 };
            if modified {
                p.mark_modified();
            }
        }
        for pd in &self.pages {
            match (pd, back) {
                (PageDelta::Gone { num, doc }, true) | (PageDelta::Came { num, doc }, false) => {
                    s.pages.insert(*num, PageState { doc: doc.clone(), dirty: true });
                }
                (PageDelta::Gone { num, .. }, false) | (PageDelta::Came { num, .. }, true) => {
                    s.pages.remove(num);
                }
                (PageDelta::Changed { num, order, gone, new, changed, rest, .. }, _) => {
                    let Some(st) = s.pages.get_mut(num) else { continue };
                    st.dirty = true;
                    let d = crate::doc::edit_doc(&mut st.doc);
                    let ids = d.ids();
                    let mut pool: HashMap<u32, Obj> = ids
                        .into_iter()
                        .zip(std::mem::take(&mut d.objects))
                        .map(|(id, mut o)| {
                            o.id = id;
                            (id, o)
                        })
                        .collect();
                    for (id, a, b) in changed {
                        pool.insert(*id, if back { a.clone() } else { b.clone() });
                    }
                    for (id, o) in if back { gone } else { new } {
                        pool.insert(*id, o.clone());
                    }
                    let want = if back { &order.0 } else { &order.1 };
                    debug_assert!(want.iter().all(|id| pool.contains_key(id)), "Blatt {num}: der Stand passt nicht zur Änderung");
                    d.objects = want.iter().filter_map(|id| pool.remove(id)).collect();
                    if let Some(r) = rest {
                        d.set_rest(if back { r.0.clone() } else { r.1.clone() });
                    }
                }
            }
        }
        s.removed_syms = pick(&self.removed);
        s.delete_files = pick(&self.delete_files);
    }

    /// Was die Änderung getan hat (vom früheren zum späteren Stand), als Operationen.
    pub fn changes(&self) -> Vec<Change> {
        let (la, lb) = &self.page_lists;
        let mut out = Vec::new();
        for (n, t) in la {
            match lb.iter().find(|p| p.0 == *n) {
                None => out.push(Change::RemovePage { page: *n, title: t.clone() }),
                Some((_, nt)) if nt != t => out.push(Change::RenamePage { page: *n, from: t.clone(), to: nt.clone() }),
                _ => {}
            }
        }
        for (n, t) in lb {
            if !la.iter().any(|p| p.0 == *n) {
                out.push(Change::AddPage { page: *n, title: t.clone() });
            }
        }
        for pd in &self.pages {
            if let PageDelta::Changed { num, ops, .. } = pd {
                if !ops.is_empty() {
                    out.push(Change::Page { page: *num, ops: ops.clone() });
                }
            }
        }
        out
    }
}

fn page_delta(num: i64, a: &Doc, b: &Doc, with_ops: bool) -> PageDelta {
    let (ka, kb) = (with_ids(a), with_ids(b));
    let ia: HashMap<u32, &Obj> = ka.iter().copied().collect();
    let ib: HashMap<u32, &Obj> = kb.iter().copied().collect();
    let gone: Vec<Kept> = ka.iter().filter(|(i, _)| !ib.contains_key(i)).map(|(i, o)| (*i, kept(*i, o))).collect();
    let new: Vec<Kept> = kb.iter().filter(|(i, _)| !ia.contains_key(i)).map(|(i, o)| (*i, kept(*i, o))).collect();
    let changed: Vec<(u32, Obj, Obj)> = kb.iter().filter_map(|(i, o)| ia.get(i).filter(|x| !same_obj(x, o)).map(|x| (*i, kept(*i, x), kept(*i, o)))).collect();
    let rest = (!a.same_rest(b)).then(|| Box::new((a.rest(), b.rest())));
    PageDelta::Changed {
        num,
        order: (ka.iter().map(|k| k.0).collect(), kb.iter().map(|k| k.0).collect()),
        gone,
        new,
        changed,
        rest,
        ops: if with_ops { op::diff(&crate::model::sheet(a), &crate::model::sheet(b)) } else { Vec::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Session {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        Session::open(&p).expect("Beispielprojekt Mehrzweckhalle Nord")
    }

    type Pages = Vec<(i64, Vec<u8>, Vec<u32>)>;

    /// Bytes und Kennungen aller geladenen Blätter, dazu die Blattliste.
    fn state(s: &Session) -> (Pages, Vec<(i64, String)>) {
        let mut v: Pages = s.pages.iter().map(|(n, p)| (*n, p.doc.to_bytes(), p.doc.ids())).collect();
        v.sort_by_key(|x| x.0);
        (v, s.page_list())
    }

    #[test]
    fn revert_and_apply_give_the_same_bytes_as_the_snapshots() {
        let mut s = demo();
        for p in [102, 104] {
            s.ensure_loaded(p).unwrap();
        }
        let a = s.snapshot();
        let before = state(&s);
        // verschieben, löschen, Text, neuer Punkt, Reihenfolge, neues Blatt
        let m = s.model(102).unwrap();
        let dev = m.devices.iter().find(|d| !d.tag().is_empty()).unwrap().clone();
        s.move_objects(102, &dev.members, 20.0, 0.0);
        s.delete_objects(102, &[m.wires[0].id]);
        let t = s.model(104).unwrap().texts.first().map(|t| t.id);
        if let Some(t) = t {
            s.set_object_text(104, t, "geändert");
        }
        s.add_point(104, [33.0, 44.0]);
        let mut doc = s.doc(102).unwrap().clone();
        doc.objects.retain(|o| o.is_locked());
        let num = s.page_list().iter().map(|p| p.0).max().unwrap() + 1;
        s.add_page_doc(num, doc, "Neu").unwrap();
        s.add_point(num, [100.0, 100.0]);
        let b = s.snapshot();
        let after = state(&s);

        let d = Delta::between(&a, &b);
        assert!(!d.is_empty());
        let lines = op::lines(&d.changes(), 50);
        assert!(lines.iter().any(|l| l.contains("verschoben um (20, 0)")) && lines.iter().any(|l| l.starts_with("neues Blatt")), "{lines:?}");
        d.revert(&mut s);
        assert!(state(&s) == before, "Rückgängig ergibt dieselben Bytes und Kennungen");
        d.apply(&mut s);
        assert!(state(&s) == after, "Wiederholen ergibt dieselben Bytes und Kennungen");
        // eine neue Kennung nach dem Wiederholen trifft keine alte
        let n = s.add_point(102, [1.0, 1.0]).unwrap();
        let ids = s.doc(102).unwrap().ids();
        assert_eq!(ids.iter().filter(|i| **i == n.as_u32()).count(), 1);
    }

    #[test]
    fn nothing_changed_is_an_empty_delta() {
        let mut s = demo();
        s.ensure_loaded(102).unwrap();
        let a = s.snapshot();
        assert!(Delta::between(&a, &s.snapshot()).is_empty());
    }
}
