//! Symbolstil (Plan F3): alte Symbole eines Schemas gegen die Symbole der Firma tauschen, z.B. den
//! Motor als Kreis gegen einen Gerätekasten.
//!
//! Warum das ohne Bruch geht: Jede Seite bettet die Grafik ihrer Symbole ein (`Ext`, darin
//! `symbol <Id>`). „Symbol tauschen“ setzt das neue Symbol an denselben Einfügepunkt und gibt ihm
//! Kennzeichen, Typ, Texte und Kontakte des alten zurück. Liegen die Anschlüsse des neuen Symbols
//! **genau dort, wo das platzierte alte sie hat**, bleiben alle Leitungen dran. EWF zeigt den
//! neuen Stil ebenfalls, denn es zeichnet die eingebettete Grafik.
//!
//! Getauscht wird deshalb nur, wenn Anzahl und Lage der Anschlüsse gleich sind (in der Reihenfolge
//! der Anschlüsse, denn so gibt der Tausch die Anschlusstexte zurück). Sonst wird das Gerät nicht
//! angefasst und erscheint als Befund.

use msformat::doc::Doc;
use msformat::library::SymbolFile;
use msformat::session::swap::compatible;
use msformat::session::Session;
use serde::{Deserialize, Serialize};

/// Eine Zuordnung alt → neu (Symbol-Ids wie `ETM017` → `FAM101`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleMap {
    pub from: String,
    pub to: String,
}

/// Warum ein Gerät nicht getauscht werden kann.
#[derive(Clone, Debug, PartialEq)]
pub enum Skip {
    /// das neue Symbol ist in keiner Bibliothek
    Missing,
    /// andere Symbolgruppe (z.B. Gerät gegen Kontakt)
    Incompatible { old: String, new: String },
    /// Anschlüsse anders: Zahl oder Lage
    Pins(String),
    /// Teilsymbol einer Gruppe (Klemme einer Leiste, Hilfskontakt): hängt über `ref` an seinem Hauptsymbol
    Part,
}

impl Skip {
    pub fn text(&self) -> String {
        match self {
            Skip::Missing => "neues Symbol in keiner Bibliothek".into(),
            Skip::Incompatible { old, new } => format!("andere Symbolgruppe ({old} → {new})"),
            Skip::Pins(t) => format!("Anschlüsse verschieden: {t}"),
            Skip::Part => "Teilsymbol (hängt an einem Hauptsymbol), Einzeltausch würde den Bezug lösen".into(),
        }
    }
}

/// Ein Gerät im alten Stil auf einem Blatt.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub page: i64,
    /// Symb-Objekt (zum Auswählen und als Ziel des Tauschs)
    pub obj: usize,
    pub at: [f64; 2],
    pub tag: String,
    pub from: String,
    pub to: String,
    /// `None` = tauschbar
    pub skip: Option<Skip>,
}

/// Symbol-Id eines platzierten Geräts (aus der eingebetteten Grafik).
pub fn placed_id(doc: &Doc, symb: usize) -> Option<String> {
    let n = doc.objects.get(symb)?.raw_int("ext").filter(|n| *n > 0)? as usize;
    doc.exts.get(n - 1)?.get_str("symbol").map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Anschlüsse eines platzierten Geräts relativ zum Einfügepunkt, in Objektreihenfolge.
fn placed_pins(doc: &Doc, a: usize, b: usize, at: [f64; 2]) -> Vec<(String, [f64; 2])> {
    (a..=b)
        .map(|i| &doc.objects[i])
        .filter(|o| o.raw_kind() == "sAns")
        .filter_map(|o| o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| (o.text().unwrap_or_default().trim().to_string(), [v[0] - at[0], v[1] - at[1]])))
        .collect()
}

/// Vergleicht die Lage der Anschlüsse (Reihenfolge zählt). `None` = gleich.
pub fn pin_difference(old: &[(String, [f64; 2])], new: &[(String, [f64; 2])]) -> Option<String> {
    if old.len() != new.len() {
        return Some(format!("{} statt {} Anschlüsse", new.len(), old.len()));
    }
    for (o, n) in old.iter().zip(new) {
        if (o.1[0] - n.1[0]).abs() > 0.01 || (o.1[1] - n.1[1]).abs() > 0.01 {
            let name = if o.0.is_empty() { n.0.clone() } else { o.0.clone() };
            return Some(format!("{name} liegt bei {}/{} statt {}/{}", fmt(n.1[0]), fmt(n.1[1]), fmt(o.1[0]), fmt(o.1[1])));
        }
    }
    None
}

fn fmt(v: f64) -> String {
    msformat::num::fmt_num(v)
}

/// Geräte eines Blatts, die nach der Zuordnung getauscht werden sollen.
pub fn scan_page(doc: &Doc, page: i64, map: &[StyleMap], find: &dyn Fn(&str) -> Option<SymbolFile>) -> Vec<Hit> {
    let mut out = Vec::new();
    if map.is_empty() {
        return out;
    }
    for (a, b) in doc.groups() {
        let Some(si) = (a..=b).find(|i| doc.objects[*i].raw_kind() == "Symb") else { continue };
        let o = &doc.objects[si];
        if o.is_locked() {
            continue;
        }
        let Some(id) = placed_id(doc, si) else { continue };
        let Some(m) = map.iter().find(|m| m.from.trim().eq_ignore_ascii_case(&id) && !m.to.trim().is_empty()) else { continue };
        let Some(at) = o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]) else { continue };
        let tag = (a..=b).map(|i| &doc.objects[i]).find(|x| x.raw_kind() == "sKen").and_then(|x| x.text()).map(|t| t.trim().to_string()).unwrap_or_default();
        let skip = match find(m.to.trim()) {
            _ if o.raw_int("ref").is_some_and(|r| r > 0) => Some(Skip::Part),
            None => Some(Skip::Missing),
            Some(new) => {
                let old_kind = o.raw_get("kind").unwrap_or_default().trim().to_string();
                if !compatible(&old_kind, &new.kind()) {
                    Some(Skip::Incompatible { old: old_kind, new: new.kind().trim().to_string() })
                } else {
                    pin_difference(&placed_pins(doc, a, b, at), &new.pins()).map(Skip::Pins)
                }
            }
        };
        out.push(Hit { page, obj: si, at, tag, from: id, to: m.to.trim().to_string(), skip });
    }
    out
}

/// Tauscht auf einem Blatt alle tauschbaren Geräte. Die Geräte werden nach jedem Tausch neu
/// gesucht (die Objektnummern verschieben sich). Gibt (getauscht, Fehler) zurück.
pub fn apply_page(s: &mut Session, page: i64, map: &[StyleMap], find: &dyn Fn(&str) -> Option<SymbolFile>) -> (usize, Vec<String>) {
    let mut done = 0;
    let mut errors = Vec::new();
    // Geräte, deren Tausch abgelehnt wurde, über ihren Einfügepunkt merken
    let mut refused: Vec<[f64; 2]> = Vec::new();
    let limit = s.doc(page).map(|d| d.groups().len()).unwrap_or(0) + 1;
    for _ in 0..limit {
        let Some(doc) = s.doc(page) else { break };
        let next = scan_page(doc, page, map, find).into_iter().find(|h| h.skip.is_none() && !refused.iter().any(|p| (p[0] - h.at[0]).abs() < 0.01 && (p[1] - h.at[1]).abs() < 0.01));
        let Some(h) = next else { break };
        let Some(new) = find(&h.to) else { break };
        match s.swap_symbol(page, h.obj, &new) {
            Ok(_) => done += 1,
            Err(e) => {
                errors.push(format!("{} ({}): {e}", if h.tag.is_empty() { h.from.clone() } else { h.tag.clone() }, h.to));
                refused.push(h.at);
            }
        }
    }
    (done, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;
    use msformat::symwrite::{spec_from_file, symbol_bytes};

    /// Kasten-Variante eines Bibliothekssymbols: gleiche Anschlüsse, neue Grafik.
    fn boxed(old: &SymbolFile, id: &str, move_pin: Option<f64>) -> SymbolFile {
        let mut spec = spec_from_file(old);
        spec.id = id.into();
        spec.name = format!("{} (Kasten)", spec.name);
        spec.raw_stream.clear();
        // gezeichnete Formen hätten Vorrang vor `stream` (symwrite): hier gilt nur die neue Grafik
        spec.shapes = None;
        let xs: Vec<f64> = spec.pins.iter().map(|p| p.pt[0]).collect();
        let (x0, x1) = (xs.iter().cloned().fold(f64::MAX, f64::min) - 10.0, xs.iter().cloned().fold(f64::MIN, f64::max) + 10.0);
        spec.stream = vec![format!("Rect {} -40 {} 30", fmt(x0), fmt(x1 - x0))];
        for p in &spec.pins.clone() {
            spec.stream.push(format!("Line {} {} {} -10", fmt(p.pt[0]), fmt(p.pt[1]), fmt(p.pt[0])));
        }
        if let Some(dx) = move_pin {
            spec.pins[0].pt[0] += dx;
        }
        SymbolFile::parse(&symbol_bytes(&spec)).unwrap()
    }

    #[test]
    fn motor_becomes_a_box_and_keeps_its_wires() {
        let (Some((_b, dir)), Some(lib)) = (testutil::setup("symstyle"), testutil::library()) else { return };
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(11).unwrap();
        let old = SymbolFile::load(&lib.find("ETM017").expect("Motor in der Bibliothek")).unwrap();
        let new = boxed(&old, "FAM101", None);
        let find = |id: &str| if id == "FAM101" { Some(new.clone()) } else { lib.find(id).and_then(|p| SymbolFile::load(&p).ok()) };
        let map = vec![StyleMap { from: "ETM017".into(), to: "FAM101".into() }];
        let hits = scan_page(s.doc(11).unwrap(), 11, &map, &find);
        assert!(!hits.is_empty(), "Blatt 11 hat einen Motor ETM017");
        assert!(hits.iter().all(|h| h.skip.is_none()), "{hits:#?}");
        let tags: Vec<String> = hits.iter().map(|h| h.tag.clone()).collect();
        let open_before = s.check_connections().unwrap().len();
        let (n, err) = apply_page(&mut s, 11, &map, &find);
        assert_eq!((n, err.len()), (hits.len(), 0), "{err:?}");
        // nichts mehr im alten Stil, Kennzeichen und Verbindungen wie vorher
        let doc = s.doc(11).unwrap();
        assert!(scan_page(doc, 11, &map, &find).is_empty());
        let now: Vec<String> = doc
            .groups()
            .iter()
            .filter_map(|(a, b)| {
                let si = (*a..=*b).find(|i| doc.objects[*i].raw_kind() == "Symb")?;
                (placed_id(doc, si).as_deref() == Some("FAM101"))
                    .then(|| (*a..=*b).map(|i| &doc.objects[i]).find(|x| x.raw_kind() == "sKen").and_then(|x| x.text()).unwrap_or_default().trim().to_string())
            })
            .collect();
        assert_eq!(now.len(), tags.len());
        for t in &tags {
            assert!(now.contains(t), "Kennzeichen {t} fehlt nach dem Tausch: {now:?}");
        }
        assert_eq!(s.check_connections().unwrap().len(), open_before, "keine neuen Befunde (keine offenen Leitungen)");
    }

    #[test]
    fn different_pins_are_not_swapped() {
        let (Some((_b, dir)), Some(lib)) = (testutil::setup("symstyle-pins"), testutil::library()) else { return };
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(11).unwrap();
        let old = SymbolFile::load(&lib.find("ETM017").unwrap()).unwrap();
        let bad = boxed(&old, "FAM102", Some(5.0));
        let find = |id: &str| if id == "FAM102" { Some(bad.clone()) } else { None };
        let map = vec![StyleMap { from: "etm017".into(), to: "FAM102".into() }];
        let hits = scan_page(s.doc(11).unwrap(), 11, &map, &find);
        assert!(!hits.is_empty() && hits.iter().all(|h| matches!(h.skip, Some(Skip::Pins(_)))), "{hits:#?}");
        let (n, _) = apply_page(&mut s, 11, &map, &find);
        assert_eq!(n, 0);
        // fehlendes Symbol
        let none = |_: &str| None;
        assert!(scan_page(s.doc(11).unwrap(), 11, &map, &none).iter().all(|h| h.skip == Some(Skip::Missing)));
    }

    #[test]
    fn standard_reports_and_fixes_the_old_style() {
        use crate::standard::{apply_fixes_with, check_with, Standard, StdFix, StdRule};
        let (Some((_b, dir)), Some(lib)) = (testutil::setup("symstyle-std"), testutil::library()) else { return };
        let mut s = Session::open(&dir).unwrap();
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        let old = SymbolFile::load(&lib.find("ETM017").unwrap()).unwrap();
        let new = boxed(&old, "FAM101", None);
        let find = |id: &str| if id == "FAM101" { Some(new.clone()) } else { lib.find(id).and_then(|p| SymbolFile::load(&p).ok()) };
        let std = Standard { check_texts: false, symbol_map: vec![StyleMap { from: "ETM017".into(), to: "FAM101".into() }], ..Default::default() };
        let f = check_with(&std, &s, &find);
        let sym: Vec<_> = f.iter().filter(|x| x.rule == StdRule::Symbol).collect();
        assert!(!sym.is_empty() && sym.iter().all(|x| matches!(x.fix, Some(StdFix::SymbolStyle { .. }))), "{f:#?}");
        assert!(sym[0].text.contains("ETM017 → FAM101"));
        let fixes: Vec<StdFix> = sym.iter().filter_map(|x| x.fix.clone()).collect();
        let (n, err) = apply_fixes_with(&mut s, &fixes, &|a, b, _| vec![a, b], false, &find).unwrap();
        assert!(n > 0 && err.is_empty(), "{err:?}");
        assert!(check_with(&std, &s, &find).iter().all(|x| x.rule != StdRule::Symbol));
        // ohne Zuordnung keine Befunde
        assert!(check_with(&Standard::default(), &s, &find).iter().all(|x| x.rule != StdRule::Symbol));
    }

    #[test]
    fn pin_difference_texts() {
        let a = vec![("U1".to_string(), [-20.0, 0.0]), ("V1".to_string(), [0.0, 0.0])];
        assert_eq!(pin_difference(&a, &a), None);
        assert_eq!(pin_difference(&a, &a[..1]).unwrap(), "1 statt 2 Anschlüsse");
        let b = vec![("U1".to_string(), [-20.0, 0.0]), ("V1".to_string(), [0.0, 5.0])];
        assert_eq!(pin_difference(&a, &b).unwrap(), "V1 liegt bei 0/5 statt 0/0");
    }
}
