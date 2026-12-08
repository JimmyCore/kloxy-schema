//! Blatt-Fakten (Tempo-Plan P4): was Kanalbericht, Beschriftungen und Verweise von einem Blatt lesen, einmal je
//! Blatt-Stand. Vorher durchsuchte jeder Bericht nach jeder Änderung alle Objekte aller Blätter; jetzt liest nur das
//! geänderte Blatt neu, die Projektsicht (`SymTexts`) wird aus den Fakten der Blätter zusammengesetzt.
//!
//! Die Regeln sind die der früheren Suchen, damit die Berichte gleich bleiben: ein Objekt gehört zur Darstellung in
//! seinem eigenen `sym`, auch ausserhalb einer Gruppe; das erste `Symb` einer Darstellung gilt; Gruppen wie
//! `Doc::groups` (offen) und `Doc::all_groups` (auch gesperrt). Nach aussen nur Kennungen und Textarten (Regel M1).

use super::Session;
use crate::devices::placement_id;
use crate::doc::Doc;
use kxmodel::{ElementId, Field, PlacementId};
use std::collections::HashMap;
use std::sync::Arc;

/// Ein Text an einer Darstellung (`sTx1`, `sBez`, `sTyp`, `sKen` … mit `sym`).
#[derive(Clone, Debug, PartialEq)]
pub struct SymText {
    pub page: i64,
    pub obj: ElementId,
    /// Textart, z. B. `Field::Text(1)`
    pub field: Field,
    pub text: String,
}

/// Eine Symbolgruppe mit dem, was die Verweise brauchen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupFacts {
    /// alle Objekte der Gruppe in Zeichenreihenfolge
    pub members: Vec<ElementId>,
    /// Darstellung und Hauptsymbol (`ref`) des ersten Symbols der Gruppe
    pub sym: Option<PlacementId>,
    pub link: Option<PlacementId>,
    /// Verweislagen (`sLge`) und Kontaktspiegel (`sQue`): Objekt und Text
    pub lge: Vec<(ElementId, String)>,
    pub que: Vec<(ElementId, String)>,
}

/// Fakten eines Blatts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageFacts {
    /// je Darstellung das erste Symbol: (Darstellung, Objekt, Einfügepunkt)
    pub symb: Vec<(PlacementId, ElementId, Option<[f64; 2]>)>,
    /// Texte mit Darstellung: (Darstellung, Text)
    pub texts: Vec<(PlacementId, SymText)>,
    /// offene Gruppen (`Doc::groups`)
    pub groups: Vec<GroupFacts>,
    /// alle Gruppen, auch gesperrte (`Doc::all_groups`)
    pub all_groups: Vec<GroupFacts>,
    /// Spaltentitel (Funktionen) von links nach rechts
    pub functions: Vec<super::structure::PageFunction>,
}

impl PageFacts {
    /// Das erste Symbol der Darstellung `p` auf diesem Blatt mit seiner ganzen (offenen) Gruppe.
    pub fn symbol_group(&self, p: PlacementId) -> Option<Vec<ElementId>> {
        let (_, i, _) = self.symb.iter().find(|(s, _, _)| *s == p)?;
        Some(match self.groups.iter().find(|g| g.members.contains(i)) {
            Some(g) => g.members.clone(),
            None => vec![*i],
        })
    }
}

/// Symbole und Texte des ganzen Projekts nach Darstellung, aus den geladenen Blättern in Projektreihenfolge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SymTexts {
    /// das erste Symbol einer Darstellung: (Blatt, Objekt, Einfügepunkt)
    pub symb: HashMap<PlacementId, (i64, ElementId, Option<[f64; 2]>)>,
    /// alle Texte einer Darstellung in Blatt- und Objektreihenfolge
    pub texts: HashMap<PlacementId, Vec<SymText>>,
}

impl SymTexts {
    /// Die Texte einer Darstellung.
    pub fn of(&self, p: PlacementId) -> &[SymText] {
        self.texts.get(&p).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Der erste Text einer Art an der Darstellung `p`.
    pub fn text(&self, p: PlacementId, field: &Field) -> Option<&str> {
        self.of(p).iter().find(|t| t.field == *field).map(|t| t.text.as_str())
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

fn group(doc: &Doc, ids: &[ElementId], a: usize, b: usize) -> GroupFacts {
    let objs = &doc.objects[a..=b];
    let first = objs.iter().find(|o| o.raw_kind() == "Symb");
    let mut g = GroupFacts {
        members: ids[a..=b].to_vec(),
        sym: first.and_then(|o| o.raw_int("sym")).filter(|x| *x > 0).map(placement_id),
        link: first.and_then(|o| o.raw_int("ref")).filter(|x| *x > 0).map(placement_id),
        ..Default::default()
    };
    for (k, o) in objs.iter().enumerate() {
        match o.raw_kind().as_str() {
            "sLge" => g.lge.push((ids[a + k], o.text().unwrap_or_default())),
            "sQue" => g.que.push((ids[a + k], o.text().unwrap_or_default())),
            _ => {}
        }
    }
    g
}

/// Die Fakten eines Blatts aus seinen Objekten.
pub fn page_facts(page: i64, doc: &Doc) -> PageFacts {
    let ids: Vec<ElementId> = doc.ids().into_iter().map(ElementId::from_u32).collect();
    let mut f = PageFacts::default();
    let mut seen = std::collections::HashSet::new();
    for (i, o) in doc.objects.iter().enumerate() {
        let Some(s) = o.raw_int("sym").filter(|s| *s > 0).map(placement_id) else { continue };
        let k = o.raw_kind();
        if k == "Symb" {
            if seen.insert(s) {
                f.symb.push((s, ids[i], o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])));
            }
        } else if k.starts_with('s') {
            let field = crate::model::field_from_kind(&k).unwrap_or(Field::Other(k));
            f.texts.push((s, SymText { page, obj: ids[i], field, text: o.text().unwrap_or_default() }));
        }
    }
    f.groups = doc.groups().into_iter().map(|(a, b)| group(doc, &ids, a, b)).collect();
    f.all_groups = doc.all_groups().into_iter().map(|(a, b)| group(doc, &ids, a, b)).collect();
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

    /// Symbole und Texte aller geladenen Blätter nach Darstellung, einmal je Stand.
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
