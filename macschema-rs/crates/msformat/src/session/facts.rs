//! Blatt-Fakten (Tempo-Plan P4): was Kanalbericht, Beschriftungen und Verweise von einem Blatt lesen, einmal je
//! Blatt-Stand. Vorher durchsuchte jeder Bericht nach jeder Änderung alle Objekte aller Blätter; jetzt liest nur das
//! geänderte Blatt neu, die Projektsicht (`SymTexts`) wird aus den Fakten der Blätter zusammengesetzt.
//!
//! Die Regeln sind die der früheren Suchen, damit die Berichte gleich bleiben: ein Objekt gehört zum Verweis in seinem
//! eigenen `sym`, auch ausserhalb einer Gruppe; das erste `Symb` eines Verweises gilt; Gruppen wie `Doc::groups`
//! (offen) und `Doc::all_groups` (auch gesperrt).

use super::Session;
use crate::doc::Doc;
use std::collections::HashMap;
use std::sync::Arc;

/// Ein Text an einem Verweis (`sTx1`, `sBez`, `sTyp`, `sKen` … mit `sym`).
#[derive(Clone, Debug, PartialEq)]
pub struct SymText {
    pub page: i64,
    pub obj: usize,
    /// Objektart, z. B. `sTx1`
    pub kind: String,
    pub text: String,
}

/// Eine Symbolgruppe mit dem, was die Verweise brauchen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupFacts {
    /// erstes und letztes Objekt der Gruppe
    pub span: (usize, usize),
    /// `sym` und `ref` des ersten Symbols der Gruppe (nur > 0)
    pub sym: Option<i64>,
    pub link: Option<i64>,
    /// Verweislagen (`sLge`) und Kontaktspiegel (`sQue`): Objekt und Text
    pub lge: Vec<(usize, String)>,
    pub que: Vec<(usize, String)>,
}

/// Fakten eines Blatts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageFacts {
    /// je Verweis das erste Symbol: (sym, Objekt, Einfügepunkt)
    pub symb: Vec<(i64, usize, Option<[f64; 2]>)>,
    /// Texte mit Verweis: (sym, Text)
    pub texts: Vec<(i64, SymText)>,
    /// offene Gruppen (`Doc::groups`)
    pub groups: Vec<GroupFacts>,
    /// alle Gruppen, auch gesperrte (`Doc::all_groups`)
    pub all_groups: Vec<GroupFacts>,
    /// Spaltentitel (Funktionen) von links nach rechts
    pub functions: Vec<super::structure::PageFunction>,
}

impl PageFacts {
    /// Das erste Symbol des Verweises `sym` auf diesem Blatt mit seiner ganzen (offenen) Gruppe.
    pub fn symbol_group(&self, sym: i64) -> Option<Vec<usize>> {
        let (_, i, _) = self.symb.iter().find(|(s, _, _)| *s == sym)?;
        Some(match self.groups.iter().find(|g| g.span.0 <= *i && *i <= g.span.1) {
            Some(g) => (g.span.0..=g.span.1).collect(),
            None => vec![*i],
        })
    }
}

/// Symbole und Texte des ganzen Projekts nach Verweis, aus den geladenen Blättern in Projektreihenfolge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SymTexts {
    /// das erste Symbol eines Verweises: (Blatt, Objekt, Einfügepunkt)
    pub symb: HashMap<i64, (i64, usize, Option<[f64; 2]>)>,
    /// alle Texte eines Verweises in Blatt- und Objektreihenfolge
    pub texts: HashMap<i64, Vec<SymText>>,
}

impl SymTexts {
    /// Die Texte eines Verweises.
    pub fn of(&self, sym: i64) -> &[SymText] {
        self.texts.get(&sym).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

/// Stand aller geladenen Blätter: (Blatt, Blatt-Stand) in Projektreihenfolge.
type Stamp = Vec<(i64, u64)>;

/// Zwischenspeicher der Fakten einer Sitzung.
#[derive(Default)]
pub(crate) struct FactsCache {
    pages: HashMap<i64, (u64, Arc<PageFacts>)>,
    texts: Option<(Stamp, Arc<SymTexts>)>,
}

fn group(doc: &Doc, a: usize, b: usize) -> GroupFacts {
    let objs = &doc.objects[a..=b];
    let first = objs.iter().find(|o| o.raw_kind() == "Symb");
    let mut g = GroupFacts { span: (a, b), sym: first.and_then(|o| o.raw_int("sym")).filter(|x| *x > 0), link: first.and_then(|o| o.raw_int("ref")).filter(|x| *x > 0), ..Default::default() };
    for (k, o) in objs.iter().enumerate() {
        match o.raw_kind().as_str() {
            "sLge" => g.lge.push((a + k, o.text().unwrap_or_default())),
            "sQue" => g.que.push((a + k, o.text().unwrap_or_default())),
            _ => {}
        }
    }
    g
}

/// Die Fakten eines Blatts aus seinen Objekten.
pub fn page_facts(page: i64, doc: &Doc) -> PageFacts {
    let mut f = PageFacts::default();
    let mut seen = std::collections::HashSet::new();
    for (i, o) in doc.objects.iter().enumerate() {
        let Some(s) = o.raw_int("sym").filter(|s| *s > 0) else { continue };
        let k = o.raw_kind();
        if k == "Symb" {
            if seen.insert(s) {
                f.symb.push((s, i, o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])));
            }
        } else if k.starts_with('s') {
            f.texts.push((s, SymText { page, obj: i, kind: k, text: o.text().unwrap_or_default() }));
        }
    }
    f.groups = doc.groups().into_iter().map(|(a, b)| group(doc, a, b)).collect();
    f.all_groups = doc.all_groups().into_iter().map(|(a, b)| group(doc, a, b)).collect();
    f.functions = super::structure::functions_of(doc);
    f
}

impl Session {
    /// Die Fakten eines geladenen Blatts, aus dem Zwischenspeicher, solange sich das Blatt nicht geändert hat.
    pub fn page_facts(&self, num: i64) -> Option<Arc<PageFacts>> {
        let doc = self.doc(num)?;
        if let Some((gen, f)) = self.facts_cache.lock().unwrap_or_else(|e| e.into_inner()).pages.get(&num) {
            if *gen == doc.gen() {
                return Some(f.clone());
            }
        }
        // ausserhalb der Sperre rechnen (geteilt mit Lese-Kopien, `Session::read_view`)
        let f = Arc::new(page_facts(num, doc));
        self.facts_cache.lock().unwrap_or_else(|e| e.into_inner()).pages.insert(num, (doc.gen(), f.clone()));
        Some(f)
    }

    /// Symbole und Texte aller geladenen Blätter nach Verweis, einmal je Stand.
    pub fn sym_texts(&self) -> Arc<SymTexts> {
        let stamp: Stamp = self.page_list().iter().filter_map(|(n, _)| self.doc(*n).map(|d| (*n, d.gen()))).collect();
        if let Some((st, t)) = &self.facts_cache.lock().unwrap_or_else(|e| e.into_inner()).texts {
            if *st == stamp {
                return t.clone();
            }
        }
        let mut out = SymTexts::default();
        for (n, _) in &stamp {
            let Some(f) = self.page_facts(*n) else { continue };
            for (s, i, at) in &f.symb {
                out.symb.entry(*s).or_insert((*n, *i, *at));
            }
            for (s, t) in &f.texts {
                out.texts.entry(*s).or_default().push(t.clone());
            }
        }
        let out = Arc::new(out);
        let mut cache = self.facts_cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.pages.retain(|n, _| stamp.iter().any(|(m, _)| m == n));
        cache.texts = Some((stamp, out.clone()));
        out
    }
}
