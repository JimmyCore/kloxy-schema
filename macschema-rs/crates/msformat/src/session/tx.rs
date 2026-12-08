//! Transaktion (Etappe E2.3): der Stand vor einer Reihe von Änderungen. Was seither geschah, liefert `Tx::changes` als
//! Operationen des Modells (`kxmodel::op`); `Tx::rollback` nimmt alles zurück (alles oder nichts).
//!
//! Der Vorschlag der KI ist eine offene Transaktion: Neu, gelöscht und geändert ergeben sich aus den Operationen, nicht
//! aus Zählern der einzelnen Werkzeuge oder aus Plätzen in der Objektliste.
//!
//! `Before` ist der leichte Teil davon: nur die Zeiger auf die geladenen Blätter, ohne Projektdatei. Er kostet kaum etwas
//! und darf darum vor jeder Eingabe der Maus entstehen; die Regeln (`msproject::rules`) lesen daraus, was ein Schritt
//! geändert hat und wie es davor war.

use super::*;
use kxmodel::op::{self, Change};
use kxmodel::{ElementId, Sheet};
use std::sync::{Arc, Mutex};

/// Die geladenen Blätter zu Beginn eines Schritts, nur als geteilte Zeiger (kein Kopieren).
#[derive(Clone, Default)]
pub struct Before {
    pages: Vec<(i64, Arc<Doc>, bool)>,
}

impl Before {
    /// Blatt `page` zu Beginn: geladen aus dem Stand, sonst wie gespeichert; `None` für ein Blatt, das es nicht gab.
    pub fn doc(&self, s: &Session, page: i64) -> Option<Arc<Doc>> {
        if let Some((_, d, _)) = self.pages.iter().find(|p| p.0 == page) {
            return Some(d.clone());
        }
        s.project().and_then(|p| p.load_page(page).ok()).map(Arc::new)
    }

    /// Hat sich Blatt `page` seit Beginn geändert?
    pub fn changed(&self, s: &Session, page: i64) -> bool {
        let Some(cur) = s.pages.get(&page) else { return false };
        match self.pages.iter().find(|p| p.0 == page) {
            Some((_, d, _)) => !Arc::ptr_eq(d, &cur.doc) && d.gen() != cur.doc.gen(),
            // zu Beginn nicht geladen: geändert, wenn es seither bearbeitet wurde
            None => cur.dirty,
        }
    }

    /// Geladene Blätter, die sich seit Beginn geändert haben, aufsteigend.
    pub fn changed_pages(&self, s: &Session) -> Vec<i64> {
        s.pages.keys().copied().filter(|p| self.changed(s, *p)).collect()
    }

    /// Die geänderten Blätter auf den Stand zu Beginn (nur die Blätter, nicht die Projektdatei): für Schritte ohne
    /// Rückgängig-Punkt. Ein Blatt, das zu Beginn nicht geladen war, kommt wieder von der Platte.
    pub fn restore_pages(&self, s: &mut Session) {
        for page in self.changed_pages(s) {
            match self.pages.iter().find(|p| p.0 == page) {
                Some((_, d, dirty)) => {
                    if let Some(p) = s.pages.get_mut(&page) {
                        p.doc = d.clone();
                        p.dirty = *dirty;
                    }
                }
                None => {
                    s.pages.remove(&page);
                }
            }
        }
    }
}

impl Session {
    /// Die geladenen Blätter jetzt, als Zeiger (siehe [`Before`]).
    pub fn before(&self) -> Before {
        Before { pages: self.pages.iter().map(|(n, p)| (*n, p.doc.clone(), p.dirty)).collect() }
    }
}

/// Eine offene Transaktion.
pub struct Tx {
    base: Snapshot,
    /// die geladenen Blätter zu Beginn (dieselben Zeiger wie in `base`)
    before: Before,
    /// Blätter (Nummer, Titel) zu Beginn
    pages: Vec<(i64, String)>,
    /// Modelle der Blätter zu Beginn, einmal gebaut (der Stand ändert sich nicht mehr)
    models: Mutex<HashMap<i64, Option<Arc<Sheet>>>>,
}

impl Session {
    /// Beginnt eine Transaktion: merkt den jetzigen Stand (Zeiger auf die geteilten Blätter, kaum Kosten).
    pub fn begin(&self) -> Tx {
        Tx { base: self.snapshot(), before: self.before(), pages: self.page_list(), models: Mutex::new(HashMap::new()) }
    }
}

impl Tx {
    /// Gab es das Blatt zu Beginn?
    pub fn had_page(&self, page: i64) -> bool {
        self.pages.iter().any(|p| p.0 == page)
    }

    /// Der Stand zu Beginn.
    pub fn start(&self) -> &Snapshot {
        &self.base
    }

    /// Nummern der Blätter zu Beginn.
    pub fn base_pages(&self) -> impl Iterator<Item = i64> + '_ {
        self.pages.iter().map(|p| p.0)
    }

    /// Die geladenen Blätter zu Beginn.
    pub fn before(&self) -> &Before {
        &self.before
    }

    /// Das Blatt zu Beginn: aus dem Stand, sonst von der Platte (ein Blatt, das zu Beginn nicht geladen war, ist das
    /// gespeicherte).
    fn base_doc(&self, s: &Session, page: i64) -> Option<Arc<Doc>> {
        if !self.had_page(page) {
            return None;
        }
        self.before.doc(s, page)
    }

    fn base_model(&self, s: &Session, page: i64) -> Option<Arc<Sheet>> {
        let mut m = self.models.lock().unwrap_or_else(|e| e.into_inner());
        m.entry(page).or_insert_with(|| self.base_doc(s, page).map(|d| Arc::new(crate::model::sheet(&d)))).clone()
    }

    /// Ab dieser Kennung ist auf `page` alles neu: Kennungen werden nie wieder vergeben, neue sind grösser als alle zu
    /// Beginn. Auf einem neuen Blatt ist alles neu.
    pub fn new_from(&self, s: &Session, page: i64) -> ElementId {
        ElementId::from_u32(self.base_doc(s, page).map(|d| d.next_free_id()).unwrap_or(0))
    }

    /// Operationen auf Blatt `page` seit Beginn (leer, wenn es das Blatt nicht mehr gibt).
    pub fn page_ops(&self, s: &Session, page: i64) -> Vec<op::Op> {
        if !self.before.changed(s, page) {
            return Vec::new();
        }
        let Some(after) = s.model(page) else { return Vec::new() };
        match self.base_model(s, page) {
            Some(before) => op::diff(&before, &after),
            None => op::diff(&Sheet::default(), &after),
        }
    }

    /// Alles, was seit Beginn geschah: Blätter neu, gelöscht, umbenannt, und die Operationen je geändertem Blatt.
    pub fn changes(&self, s: &Session) -> Vec<Change> {
        let now = s.page_list();
        let mut out = Vec::new();
        for (n, t) in &self.pages {
            match now.iter().find(|p| p.0 == *n) {
                None => out.push(Change::RemovePage { page: *n, title: t.clone() }),
                Some((_, nt)) if nt != t => out.push(Change::RenamePage { page: *n, from: t.clone(), to: nt.clone() }),
                _ => {}
            }
        }
        for (n, t) in &now {
            if !self.had_page(*n) {
                out.push(Change::AddPage { page: *n, title: t.clone() });
            }
            let ops = self.page_ops(s, *n);
            if !ops.is_empty() {
                out.push(Change::Page { page: *n, ops });
            }
        }
        out
    }

    /// Nimmt alles seit Beginn zurück; die Blätter sind danach genau wie zu Beginn (auch nicht als geändert markiert).
    pub fn rollback(self, s: &mut Session) {
        s.restore_exact(self.base);
    }

    /// Was seit Beginn geschah, als umkehrbare Änderung (für den Vorschlag der KI: je Werkzeug eine).
    pub fn delta(&self, s: &Session) -> Delta {
        Delta::between(&self.base, &s.snapshot())
    }

    /// Blätter und Projektdatei, die wieder genau wie zu Beginn sind, gelten nicht mehr als geändert (nach dem Verwerfen
    /// eines Vorschlags; solange er offen ist, wird nicht gespeichert, der Stand auf der Platte ist also noch der von
    /// Beginn).
    pub fn settle(&self, s: &mut Session) {
        for (n, d, dirty) in &self.base.pages {
            if let Some(p) = s.pages.get_mut(n) {
                if !*dirty && p.dirty && (Arc::ptr_eq(&p.doc, d) || (p.doc.ids() == d.ids() && p.doc.to_bytes() == d.to_bytes())) {
                    p.dirty = false;
                }
            }
        }
        if let (Some(m), false) = (&self.base.main, self.base.main_modified) {
            if let Some(p) = s.project_mut().filter(|p| p.main == *m) {
                p.clear_modified();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::op::{Act, Elem};

    /// Beispielprojekt Mehrzweckhalle Nord (nur im Speicher geändert, nie gespeichert).
    fn demo() -> Session {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        Session::open(&p).expect("Beispielprojekt Mehrzweckhalle Nord")
    }

    #[test]
    fn a_transaction_names_what_changed_and_rolls_back() {
        let mut s = demo();
        let page = 102;
        s.ensure_loaded(page).unwrap();
        let m = s.model(page).unwrap();
        let dev = m.devices.iter().find(|d| !d.tag().is_empty() && d.role == kxmodel::Role::Main).unwrap().clone();
        let wire = m.wires[0].id;
        let tx = s.begin();
        assert!(tx.changes(&s).is_empty(), "noch nichts geändert");
        s.move_objects(page, &dev.members, 20.0, 0.0);
        s.delete_objects(page, &[wire]);
        s.add_point(page, [33.0, 44.0]);
        let ops = tx.page_ops(&s, page);
        let acts: Vec<(&Elem, &Act)> = ops.iter().map(|o| (&o.elem, &o.act)).collect();
        assert!(acts.iter().any(|(e, a)| matches!(e, Elem::Device { tag, .. } if *tag == dev.tag()) && **a == Act::Move { by: [20.0, 0.0] }), "{ops:?}");
        assert!(ops.iter().any(|o| o.id == wire && o.act == Act::Remove), "{ops:?}");
        let new = ops.iter().find(|o| o.act == Act::Add).expect("neuer Verbindungspunkt");
        assert_eq!(new.elem, Elem::Junction { at: [33.0, 44.0] });
        assert!(new.id >= tx.new_from(&s, page), "neue Kennungen liegen über allen alten");
        let c = op::count(&tx.changes(&s));
        // das Gerät und die Leitungen, deren Enden an seinen Anschlüssen mitgehen
        let stretched = ops.iter().filter(|o| matches!(o.elem, Elem::Wire { .. }) && o.act == Act::Change).count();
        assert!(stretched > 0, "{ops:?}");
        assert_eq!((c.added, c.removed, c.changed, c.pages), (1, 1, 1 + stretched, 0));
        tx.rollback(&mut s);
        assert!(!s.pages[&page].dirty, "zurückgenommen ist nichts zu speichern");
        assert_eq!(*s.model(page).unwrap(), *m, "alles zurück");
    }

    #[test]
    fn a_new_page_is_one_change_with_its_content() {
        let mut s = demo();
        let like = 102;
        s.ensure_loaded(like).unwrap();
        let tx = s.begin();
        let mut doc = s.doc(like).unwrap().clone();
        doc.objects.retain(|o| o.is_locked());
        let num = s.page_list().iter().map(|p| p.0).max().unwrap() + 1;
        s.add_page_doc(num, doc, "Neu").unwrap();
        s.add_point(num, [100.0, 100.0]);
        let ch = tx.changes(&s);
        assert!(ch.contains(&Change::AddPage { page: num, title: "Neu".into() }), "{ch:?}");
        assert_eq!(tx.new_from(&s, num), ElementId::from_u32(0), "auf einem neuen Blatt ist alles neu");
        assert_eq!(op::count(&ch).added, 1, "das Formular zählt nicht, der Punkt schon: {ch:?}");
        tx.rollback(&mut s);
        assert!(!s.page_list().iter().any(|p| p.0 == num));
    }
}
