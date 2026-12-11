//! Sheet facts: what the channel report, the labels and the references read of a sheet, once per state of the sheet. Only
//! the changed sheet is read again; the project view (`SymTexts`) is put together from the facts of the sheets.
//!
//! An object belongs to the placement in its own `sym`, also outside a group; the first `Symb` of a placement counts; groups
//! as `Doc::groups` (open) and `Doc::all_groups` (locked too). Outwards only ids and kinds of text.

use super::Session;
use crate::devices::placement_id;
use crate::doc::Doc;
pub use kxmodel::symtexts::{SymText, SymTexts};
use kxmodel::{ElementId, Field, PlacementId};
use std::collections::HashMap;
use std::sync::Arc;

/// A symbol group with what the references need.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupFacts {
    /// all objects of the group in drawing order
    pub members: Vec<ElementId>,
    /// placement and main symbol (`ref`) of the first symbol of the group
    pub sym: Option<PlacementId>,
    pub link: Option<PlacementId>,
    /// reference places (`sLge`) and contact mirrors (`sQue`): object and text
    pub lge: Vec<(ElementId, String)>,
    pub que: Vec<(ElementId, String)>,
}

/// Facts of a sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageFacts {
    /// the first symbol of each placement: (placement, object, insertion point)
    pub symb: Vec<(PlacementId, ElementId, Option<[f64; 2]>)>,
    /// texts with a placement: (placement, text)
    pub texts: Vec<(PlacementId, SymText)>,
    /// open groups (`Doc::groups`)
    pub groups: Vec<GroupFacts>,
    /// all groups, locked ones too (`Doc::all_groups`)
    pub all_groups: Vec<GroupFacts>,
    /// column titles (functions) from left to right
    pub functions: Vec<super::structure::PageFunction>,
}

impl PageFacts {
    /// The first symbol of placement `p` on this sheet with its whole (open) group.
    pub fn symbol_group(&self, p: PlacementId) -> Option<Vec<ElementId>> {
        let (_, i, _) = self.symb.iter().find(|(s, _, _)| *s == p)?;
        Some(match self.groups.iter().find(|g| g.members.contains(i)) {
            Some(g) => g.members.clone(),
            None => vec![*i],
        })
    }
}

/// State of all loaded sheets: (sheet, state of the sheet) in project order.
type Stamp = Vec<(i64, u64)>;

/// Cache of the facts of a session.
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

/// The facts of a sheet from its objects.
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
    /// The facts of a loaded sheet, from the cache while the sheet has not changed.
    pub fn page_facts(&self, num: i64) -> Option<Arc<PageFacts>> {
        let doc = self.doc(num)?;
        if let Some((gen, f)) = self.facts_cache.lock().unwrap_or_else(|e| e.into_inner()).pages.get(&num) {
            if *gen == doc.gen() {
                return Some(f.clone());
            }
        }
        // computed outside the lock (shared with read copies, `Session::read_view`)
        let f = Arc::new(page_facts(num, doc));
        self.facts_cache.lock().unwrap_or_else(|e| e.into_inner()).pages.insert(num, (doc.gen(), f.clone()));
        Some(f)
    }

    /// Symbols and texts of all loaded sheets by placement, once per state.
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
