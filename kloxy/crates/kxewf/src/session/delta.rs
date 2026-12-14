//! Umkehrbare Änderung: was zwischen zwei Ständen der Sitzung geschah, nach Kennungen statt als ganzer
//! Stand. Je geändertem Blatt nur die Objekte, die neu, weg oder anders sind, und die Zeichenreihenfolge als Liste von
//! Kennungen; dazu Blätter, die dazukamen oder wegfielen, und die Projektdatei, wenn sie sich geändert hat.
//!
//! `Delta::revert` führt vom späteren Stand zum früheren (Rückgängig), `Delta::apply` zurück (Wiederholen). Ein
//! Rückgängig-Schritt hält damit nur, was er geändert hat, nicht eine Kopie jedes geänderten Blatts, und er kann sagen,
//! was er zurücknimmt (`Delta::changes`). Die Kennungen sind fest: Ein Objekt, das Rückgängig zurückbringt, hat
//! wieder seine Kennung, und keine neue Kennung trifft je eine alte.
//!
//! Rückgängig und Wiederholen führen zusammen (`merge`): Hat seither ein anderer am selben Blatt
//! gearbeitet (der Vorschlag der KI neben der Arbeit des Nutzers), nimmt `revert` nur diese Änderung zurück und lässt
//! die des anderen stehen. Was beide geändert haben, bleibt, wie es jetzt ist; `revert` und `apply` zählen es.

use super::merge;
use super::*;
use crate::doc::DocRest;
use kxmodel::op::{self, Change};
use kxmodel::ElementId;
use std::collections::HashSet;
use std::sync::Arc;

/// Ein Objekt mit seiner Kennung.
type Kept = (u32, Obj);

/// Projektdatei vorher, nachher.
type Mains = Box<(Arc<crate::raw::RawFile>, Arc<crate::raw::RawFile>)>;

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
    /// nur nachher geladen (neues Blatt, oder im Schritt geladen); `changed`: auch geändert, nicht nur gelesen
    Came { num: i64, doc: Arc<Doc>, changed: bool },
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
    a.rec == b.rec && a.style == b.style && a.user_lock == b.user_lock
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
        for (num, db, dirty) in &b.pages {
            if !a.pages.iter().any(|p| p.0 == *num) {
                pages.push(PageDelta::Came { num: *num, doc: db.clone(), changed: *dirty });
            }
        }
        let main = match (&a.main, &b.main) {
            (Some(x), Some(y)) if !Arc::ptr_eq(x, y) && x != y => Some(Box::new((x.clone(), y.clone()))),
            _ => None,
        };
        Delta {
            pages,
            main,
            main_modified: (a.main_modified, b.main_modified),
            removed: (a.removed.clone(), b.removed.clone()),
            delete_files: (a.delete_files.clone(), b.delete_files.clone()),
            page_lists: (page_list_of(a.main.as_deref(), &a.pages), page_list_of(b.main.as_deref(), &b.pages)),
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

    /// Vom späteren Stand zum früheren (Rückgängig). Hat ein anderer seither weitergearbeitet, bleibt dessen Arbeit
    /// stehen; geliefert wird, wie viele Stücke beide geändert haben (sie bleiben, wie sie jetzt sind).
    pub fn revert(&self, s: &mut Session) -> usize {
        let listed = s.listed_pages();
        let n = self.run(s, true);
        s.track_page_files(&listed);
        n
    }

    /// Vom früheren Stand zum späteren (Wiederholen), ebenso zusammengeführt.
    pub fn apply(&self, s: &mut Session) -> usize {
        let listed = s.listed_pages();
        let n = self.run(s, false);
        s.track_page_files(&listed);
        n
    }

    /// Kennungen, die die Änderung angefasst hat (neu, gelöscht, geändert), je Blatt; ein Blatt, das sie brachte oder
    /// nahm, mit allen seinen Objekten.
    pub fn touched(&self) -> Vec<(i64, ElementId)> {
        let mut out = Vec::new();
        for pd in &self.pages {
            match pd {
                PageDelta::Changed { num, gone, new, changed, .. } => {
                    out.extend(gone.iter().chain(new).map(|k| (*num, ElementId::from_u32(k.0))));
                    out.extend(changed.iter().map(|c| (*num, ElementId::from_u32(c.0))));
                }
                PageDelta::Gone { num, doc } | PageDelta::Came { num, doc, changed: true } => out.extend(doc.ids().into_iter().map(|i| (*num, ElementId::from_u32(i)))),
                PageDelta::Came { changed: false, .. } => {}
            }
        }
        out
    }

    /// Gab es Blatt `num` vor der Änderung?
    fn had(&self, num: i64) -> bool {
        self.page_lists.0.iter().any(|p| p.0 == num)
    }

    fn run(&self, s: &mut Session, back: bool) -> usize {
        let mut conflicts = 0;
        let pick = |x: &(BTreeSet<i64>, BTreeSet<i64>)| if back { (x.1.clone(), x.0.clone()) } else { (x.0.clone(), x.1.clone()) };
        if let (Some(m), Some(p)) = (&self.main, s.project_mut()) {
            let (from, to) = if back { (&m.1, &m.0) } else { (&m.0, &m.1) };
            if *p.main == **from {
                p.main = to.clone();
            } else {
                conflicts += merge::raw(Arc::make_mut(&mut p.main), from, to);
            }
            p.reload_pages();
            let modified = if back { self.main_modified.0 } else { self.main_modified.1 };
            if modified || *p.main != **to {
                p.mark_modified();
            }
        }
        for pd in &self.pages {
            match (pd, back) {
                // das Blatt kommt (wieder)
                (PageDelta::Gone { num, doc }, true) | (PageDelta::Came { num, doc, .. }, false) => {
                    let cur = s.pages.get(num).map(|p| p.doc.clone());
                    let read_only = matches!(pd, PageDelta::Came { changed: false, .. });
                    match cur {
                        None => {
                            s.pages.insert(*num, PageState { doc: doc.clone(), dirty: !read_only });
                        }
                        Some(c) if same_doc(&c, doc) || read_only => {}
                        // seither geladen und bearbeitet: vom gespeicherten Stand her nachführen
                        Some(_) => match self.disk(s, *num, !back) {
                            Some(disk) => conflicts += merge_page(s, *num, &disk, doc),
                            None => {
                                s.pages.insert(*num, PageState { doc: doc.clone(), dirty: true });
                            }
                        },
                    }
                }
                // das Blatt geht (wieder)
                (PageDelta::Gone { num, .. }, false) | (PageDelta::Came { num, .. }, true) => {
                    let (PageDelta::Gone { doc, .. } | PageDelta::Came { doc, .. }) = pd else { unreachable!() };
                    let cur = s.pages.get(num).map(|p| p.doc.clone());
                    let read_only = matches!(pd, PageDelta::Came { changed: false, .. });
                    match cur {
                        None => {}
                        // nur gelesen, seither aber bearbeitet: bleibt geladen
                        Some(c) if read_only && !same_doc(&c, doc) => {}
                        // ein geladenes Blatt, das seither ein anderer bearbeitet hat: nur diese Änderung zurück
                        Some(c) if back && !same_doc(&c, doc) => match self.disk(s, *num, true) {
                            Some(disk) => conflicts += merge_page(s, *num, doc, &disk),
                            None => {
                                s.pages.remove(num);
                            }
                        },
                        Some(_) => {
                            s.pages.remove(num);
                        }
                    }
                }
                (PageDelta::Changed { num, .. }, _) => {
                    let Some(st) = s.pages.get_mut(num) else { continue };
                    conflicts += run_page(st, pd, back);
                }
            }
        }
        // gemerkte Symbole und Blattdateien: nur was diese Änderung hinzugab oder wegnahm
        for (sets, cur) in [(&self.removed, &mut s.removed_syms), (&self.delete_files, &mut s.delete_files)] {
            let (from, to) = pick(sets);
            if *cur == from {
                *cur = to;
            } else {
                cur.retain(|x| !from.contains(x) || to.contains(x));
                cur.extend(to.difference(&from).copied());
            }
        }
        conflicts
    }

    /// Blatt `num`, wie es gespeichert ist, wenn es vor der Änderung schon da war (`came`: das Blatt kam mit der
    /// Änderung, nur geladen) und sich laden lässt.
    fn disk(&self, s: &Session, num: i64, came: bool) -> Option<Doc> {
        if !came || !self.had(num) {
            return None;
        }
        s.project().and_then(|p| p.load_page(num).ok())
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

/// Dasselbe Blatt im selben Stand?
fn same_doc(a: &Arc<Doc>, b: &Arc<Doc>) -> bool {
    Arc::ptr_eq(a, b) || a.gen() == b.gen()
}

/// Blatt `num` von `from` nach `to` führen, zusammengeführt mit dem, was jetzt darauf ist.
fn merge_page(s: &mut Session, num: i64, from: &Doc, to: &Doc) -> usize {
    let pd = page_delta(num, from, to, false);
    s.pages.get_mut(&num).map(|st| run_page(st, &pd, false)).unwrap_or(0)
}

/// Eine Änderung an einem geladenen Blatt nachführen (`back`: zurück). Stimmt das Blatt genau mit dem Ausgangsstand
/// überein, ergibt das dieselben Bytes wie vorher; sonst bleibt, was ein anderer seither getan hat.
fn run_page(st: &mut PageState, pd: &PageDelta, back: bool) -> usize {
    let PageDelta::Changed { order, gone, new, changed, rest, .. } = pd else { return 0 };
    let mut conflicts = 0;
    st.dirty = true;
    let d = crate::doc::edit_doc(&mut st.doc);
    let ids = d.ids();
    let mut pool: HashMap<u32, Obj> = ids
        .iter()
        .copied()
        .zip(std::mem::take(&mut d.objects))
        .map(|(id, mut o)| {
            o.id = id;
            (id, o)
        })
        .collect();
    let (from_order, to_order) = if back { (&order.1, &order.0) } else { (&order.0, &order.1) };
    let (drop, bring) = if back { (new, gone) } else { (gone, new) };
    for (id, a, b) in changed {
        let (f, t) = if back { (b, a) } else { (a, b) };
        match pool.get_mut(id) {
            Some(o) if same_obj(o, f) => *o = t.clone(),
            // ein anderer hat es seither geändert: seines bleibt
            Some(_) => conflicts += 1,
            // ein anderer hat es seither gelöscht
            None => {}
        }
    }
    // was diese Änderung neu brachte, geht mit ihr (auch wenn ein anderer es seither angefasst hat)
    let drop: HashSet<u32> = drop.iter().map(|k| k.0).collect();
    for id in &drop {
        pool.remove(id);
    }
    let mut brought = HashSet::new();
    for (id, o) in bring {
        if !pool.contains_key(id) {
            pool.insert(*id, o.clone());
            brought.insert(*id);
        }
    }
    let want = if ids == *from_order { to_order.clone() } else { merge::order(&ids, &drop, &brought, to_order) };
    d.objects = want.iter().filter_map(|id| pool.remove(id)).collect();
    if let Some(r) = rest {
        let (f, t) = if back { (&r.1, &r.0) } else { (&r.0, &r.1) };
        if d.same_rest_as(f) {
            d.set_rest(t.clone());
        } else {
            conflicts += 1;
        }
    }
    conflicts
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

    /// Die KI ändert, danach arbeitet ein anderer am selben Blatt und an der Projektdatei weiter. Ihre Änderung
    /// zurücknehmen lässt seine stehen.
    #[test]
    fn revert_takes_back_only_this_change() {
        let mut s = demo();
        let page = 102;
        s.ensure_loaded(page).unwrap();
        let m0 = s.model(page).unwrap();
        let mut devs = m0.devices.iter().filter(|d| !d.tag().is_empty() && d.text(&kxmodel::Field::Tag).is_some());
        let (moved, removed, renamed) = (devs.next().unwrap().clone(), devs.next().unwrap().clone(), devs.next().unwrap().clone());
        let wire = m0.wires.iter().find(|w| !moved.pins.iter().chain(&removed.pins).any(|p| kxmodel::same(p.at, w.a) || kxmodel::same(p.at, w.b))).unwrap().id;

        // die KI: Gerät verschieben, ein anderes löschen (samt Eintrag in der Projektdatei), Leitung löschen, Punkt setzen
        let a = s.snapshot();
        s.move_objects(page, &moved.members, 20.0, 0.0);
        s.delete_objects(page, &removed.members);
        s.delete_objects(page, &[wire]);
        let ai_point = s.add_point(page, [33.0, 44.0]).unwrap();
        let ai = Delta::between(&a, &s.snapshot());

        // danach der Nutzer: ein Punkt und ein neues Kennzeichen (ändert auch die Projektdatei)
        let user_point = s.add_point(page, [55.0, 66.0]).unwrap();
        s.set_object_text(page, renamed.text(&kxmodel::Field::Tag).unwrap().id, "-Q77");

        assert_eq!(ai.revert(&mut s), 0, "nichts haben beide geändert");
        let m = s.model(page).unwrap();
        let dev = |id| m.devices.iter().find(|d| d.id == id);
        assert_eq!(dev(moved.id).unwrap().at, moved.at, "zurück an seinem Platz");
        assert_eq!(dev(removed.id).map(|d| d.tag()), Some(removed.tag()), "gelöschtes Gerät wieder da, mit Kennzeichen");
        assert!(m.has(wire) && !m.has(ai_point), "Leitung wieder da, Punkt der KI weg");
        assert!(m.has(user_point), "der Punkt des Nutzers bleibt");
        assert_eq!(dev(renamed.id).unwrap().tag(), "-Q77", "das Kennzeichen des Nutzers bleibt");
        // alle Objekte vom Anfang wieder da, dazu genau der Punkt des Nutzers
        let ids = |m: &kxmodel::Sheet| m.devices.len() + m.wires.len() + m.junctions.len() + m.texts.len();
        assert_eq!(ids(&m), ids(&m0) + 1);

        // Wiederholen bringt die Änderung der KI wieder, der Punkt des Nutzers bleibt
        assert_eq!(ai.apply(&mut s), 0);
        let m = s.model(page).unwrap();
        assert!(m.has(ai_point) && m.has(user_point) && !m.has(wire) && !m.has(removed.id));
    }

    /// Hat ein anderer ein Objekt der Änderung seither selbst geändert, bleibt seines.
    #[test]
    fn what_both_changed_stays_as_it_is() {
        let mut s = demo();
        let (page, t) = s
            .page_list()
            .into_iter()
            .find_map(|(n, _)| {
                s.ensure_loaded(n).ok()?;
                Some((n, s.model(n)?.texts.first()?.id))
            })
            .expect("ein Blatt mit freiem Text");
        let a = s.snapshot();
        s.set_object_text(page, t, "von der KI");
        let ai = Delta::between(&a, &s.snapshot());
        s.set_object_text(page, t, "vom Nutzer");
        assert_eq!(ai.revert(&mut s), 1);
        let m = s.model(page).unwrap();
        assert_eq!(m.texts.iter().find(|x| x.id == t).map(|x| x.text.as_str()), Some("vom Nutzer"));
    }

    #[test]
    fn nothing_changed_is_an_empty_delta() {
        let mut s = demo();
        s.ensure_loaded(102).unwrap();
        let a = s.snapshot();
        assert!(Delta::between(&a, &s.snapshot()).is_empty());
    }
}
