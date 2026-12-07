//! Regeln an einer Stelle (Etappe E2.3c-2, Abschnitt 3.2 in `docs/kloxy-engine-plan.md`).
//!
//! Nach jedem Schritt prüft [`check`] den neuen Stand gegen die Regeln, gleich ob er von der Maus, aus dem Menü oder von
//! einem Werkzeug der KI kam. Verletzt der Schritt eine Regel, nimmt der Aufrufer ihn ganz zurück und zeigt die
//! Fachmeldung ([`Refusal::text`]); Maus und KI bekommen dieselbe. Die Werkzeuge prüfen eine Regel nicht noch einmal
//! selbst: Wer eine neue Regel braucht, ergänzt sie hier.
//!
//! Die Regeln vergleichen den Stand davor ([`Before`]) mit dem jetzigen, über die festen Kennungen der Elemente
//! (`kxmodel::op::diff`).

use crate::locks::Locks;
use kxmodel::op::{self, Act, Elem};
use kxmodel::{ElementId, Placement, Sheet};
use msformat::session::{Before, Session};
use std::collections::HashSet;

/// Eine Regel des Schemas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Vom Nutzer gesperrt (`mod.lock`): bleibt, wo und wie es ist. Texte eines Geräts, die das Programm führt
    /// (Kennzeichen, Klemmennummern, Typ), dürfen sich ändern; die Lage, die Form und freie Texte nicht.
    Locked,
    /// Ausserhalb der Seite: Das Blatt ist die Seite, daneben gibt es keinen Platz (Entscheid des Nutzers 2026-12-07).
    /// Was eine alte Datei schon neben dem Blatt hat, bleibt, solange es sich nicht bewegt.
    OffSheet,
}

/// Ein abgelehnter Schritt: welche Regel, wo, und die Fachmeldung für Nutzer und KI.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub rule: Rule,
    pub page: i64,
    /// die betroffenen Elemente (für die KI: ihre Handles)
    pub ids: Vec<ElementId>,
    pub text: String,
}

/// Prüft, was sich seit `before` geändert hat. `Err` nennt den ersten Verstoss.
pub fn check(s: &Session, before: &Before, locks: &Locks) -> Result<(), Refusal> {
    for page in before.changed_pages(s) {
        if let Some(r) = s.model(page).and_then(|now| off_sheet(s, before, page, &now)) {
            return Err(r);
        }
        if locks.is_empty(page) {
            continue;
        }
        let (Some(old), Some(now)) = (before.doc(s, page), s.model(page)) else { continue };
        let locked = locks.locked_on(page, &old);
        if locked.is_empty() {
            continue;
        }
        let was = msformat::model::sheet(&old);
        if let Some(r) = locked_change(page, &was, &now, &locked) {
            return Err(r);
        }
    }
    Ok(())
}

/// Das erste Element, das der Schritt neben die Seite gelegt hat (neu, verschoben oder grösser geworden).
fn off_sheet(s: &Session, before: &Before, page: i64, now: &Sheet) -> Option<Refusal> {
    let p = now.header.paper;
    if p[2] <= 0.0 || p[3] <= 0.0 {
        return None;
    }
    let out = now.outside([p[0], p[1], p[0] + p[2], p[1] + p[3]]);
    if out.is_empty() {
        return None;
    }
    // nur wenn etwas daneben liegt, den Stand davor lesen: schon vorher genau so da heisst nicht von diesem Schritt
    let was = before.doc(s, page).map(|d| msformat::model::sheet(&d));
    let id = out.into_iter().find(|id| !was.as_ref().is_some_and(|w| w.extent(*id).is_some() && w.extent(*id) == now.extent(*id)))?;
    let elem = op::elem_of(now, id);
    let r1 = |v: f64| (v * 10.0).round() / 10.0;
    Some(Refusal {
        rule: Rule::OffSheet,
        page,
        ids: vec![id],
        text: format!("{elem} läge ausserhalb des Blatts. Das Blatt ist die Seite (x {}..{}, y {}..{}), daneben gibt es keinen Platz.", r1(p[0]), r1(p[0] + p[2]), r1(p[1]), r1(p[1] + p[3])),
    })
}

/// Der erste Eingriff in ein gesperrtes Element von `was` nach `now`.
fn locked_change(page: i64, was: &Sheet, now: &Sheet, locked: &HashSet<ElementId>) -> Option<Refusal> {
    for o in op::diff(was, now).into_iter().filter(|o| locked.contains(&o.id)) {
        let verb = match (&o.elem, &o.act) {
            (_, Act::Add | Act::Reorder) => continue,
            (_, Act::Remove) => "gelöscht",
            (_, Act::Move { .. }) => "verschoben",
            // Kennzeichen und Nummern führt das Programm nach (Nummerieren, Umbenennen)
            (Elem::Device { .. }, Act::SetText { .. }) => continue,
            (Elem::Device { .. }, Act::Change) if !device_reshaped(was, now, o.id) => continue,
            (Elem::Text { .. }, Act::SetText { .. }) => "umgeschrieben",
            (Elem::Form, _) => continue,
            (_, Act::SetText { .. } | Act::Change) => "verändert",
        };
        // das Element, wie es dasteht (nicht, wohin es käme)
        let elem = op::elem_of(was, o.id);
        return Some(Refusal { rule: Rule::Locked, page, ids: vec![o.id], text: format!("{elem} ist gesperrt und würde {verb}. Erst entsperren.") });
    }
    None
}

/// Hat sich die Lage oder Form des Geräts `id` geändert (Symbol, Einfügepunkt, Rahmen, Lage der Anschlüsse)?
fn device_reshaped(was: &Sheet, now: &Sheet, id: ElementId) -> bool {
    let shape = |d: &Placement| (d.symbol_name.clone(), d.at, d.frame, d.pins.iter().map(|p| (p.id, p.at)).collect::<Vec<_>>());
    match (was.devices.iter().find(|d| d.id == id), now.devices.iter().find(|d| d.id == id)) {
        (Some(a), Some(b)) => shape(a) != shape(b),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beispielprojekt Mehrzweckhalle Nord (nur im Speicher geändert, nie gespeichert).
    fn demo() -> Session {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        Session::open(&p).expect("Beispielprojekt Mehrzweckhalle Nord")
    }

    /// Ein Gerät mit Kennzeichen und eine Leitung, die nicht daran hängt, auf Blatt `page`.
    fn device_and_wire(s: &mut Session, page: i64) -> (Placement, ElementId) {
        s.ensure_loaded(page).unwrap();
        let m = s.model(page).unwrap();
        let dev = m.devices.iter().find(|d| !d.tag().is_empty() && !d.pins.is_empty()).expect("ein Gerät").clone();
        let wire = m.wires.iter().find(|w| !dev.pins.iter().any(|p| kxmodel::same(p.at, w.a) || kxmodel::same(p.at, w.b))).expect("eine Leitung").id;
        (dev, wire)
    }

    #[test]
    fn a_locked_element_stays_where_and_how_it_is() {
        let mut s = demo();
        let page = 102;
        let (dev, wire) = device_and_wire(&mut s, page);
        let mut locks = Locks::default();
        locks.set(page, &s.doc(page).unwrap().clone(), &[dev.id, wire], true);

        // nichts geändert, oder nur anderes: in Ordnung
        let before = s.before();
        assert_eq!(check(&s, &before, &locks), Ok(()));
        s.add_point(page, [33.0, 44.0]);
        assert_eq!(check(&s, &before, &locks), Ok(()), "Neues neben Gesperrtem");

        // verschieben, löschen: abgelehnt, mit dem Element in der Meldung
        let before = s.before();
        s.move_objects(page, &dev.members, 20.0, 0.0);
        let r = check(&s, &before, &locks).unwrap_err();
        assert_eq!((r.rule, r.page, r.ids.clone()), (Rule::Locked, page, vec![dev.id]));
        assert!(r.text.starts_with(&format!("Gerät {}", dev.tag())) && r.text.contains("würde verschoben"), "{}", r.text);
        before.restore_pages(&mut s);
        assert_eq!(check(&s, &before, &locks), Ok(()), "zurückgesetzt ist nichts mehr geändert");
        s.delete_objects(page, &[wire]);
        let r = check(&s, &before, &locks).unwrap_err();
        assert!(r.text.starts_with("Leitung") && r.text.ends_with("würde gelöscht. Erst entsperren."), "{}", r.text);
        before.restore_pages(&mut s);

        // das Kennzeichen führt das Programm: erlaubt
        let tag = dev.text(&kxmodel::Field::Tag).expect("Kennzeichen").id;
        s.set_object_text(page, tag, "-Q99");
        assert_eq!(check(&s, &before, &locks), Ok(()));
    }

    /// Das Blatt ist die Seite: Neues oder Verschobenes neben der Seite lehnt die Regel ab, Altes daneben bleibt.
    #[test]
    fn nothing_goes_beside_the_sheet() {
        let mut s = demo();
        let page = 102;
        let (dev, _) = device_and_wire(&mut s, page);
        let locks = Locks::default();
        let p = s.model(page).unwrap().header.paper;
        let (right, top) = (p[0] + p[2], p[1] + p[3]);

        // auf der Seite: in Ordnung, auch am Rand
        let before = s.before();
        s.add_point(page, [right - 1.0, top - 1.0]);
        assert_eq!(check(&s, &before, &locks), Ok(()));

        // ein Punkt neben der Seite: abgelehnt, mit den Grenzen der Seite in der Meldung
        let before = s.before();
        let off = s.add_point(page, [right + 30.0, p[1] + 50.0]).expect("Punkt");
        let r = check(&s, &before, &locks).unwrap_err();
        assert_eq!((r.rule, r.page, r.ids.clone()), (Rule::OffSheet, page, vec![off]));
        assert!(r.text.contains("ausserhalb des Blatts") && r.text.contains(&format!("x {}..", p[0])), "{}", r.text);

        // ein Gerät, das über den Rand geschoben wird: abgelehnt, das Gerät ist genannt
        before.restore_pages(&mut s);
        let before = s.before();
        s.move_objects(page, &dev.members, right, 0.0);
        let r = check(&s, &before, &locks).unwrap_err();
        assert_eq!((r.rule, r.ids.clone()), (Rule::OffSheet, vec![dev.id]));
        assert!(r.text.starts_with(&format!("Gerät {}", dev.tag())), "{}", r.text);
        before.restore_pages(&mut s);

        // was eine alte Datei schon neben dem Blatt hat, hält andere Schritte nicht auf, bewegt sich aber nicht weiter weg
        let old = s.add_point(page, [right + 30.0, p[1] + 50.0]).expect("Punkt");
        let before = s.before();
        s.add_point(page, [p[0] + 40.0, p[1] + 40.0]);
        assert_eq!(check(&s, &before, &locks), Ok(()), "Altes neben dem Blatt bleibt");
        let before = s.before();
        s.move_objects(page, &[old], 10.0, 0.0);
        assert_eq!(check(&s, &before, &locks).map_err(|r| r.ids), Err(vec![old]));
    }
}
