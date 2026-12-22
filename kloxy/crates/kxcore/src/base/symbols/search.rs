//! Search, quick pick, families and the article-group lookup.

use super::book::{rev, SymbolBook};
use super::hit::{SymHit, SymVariant};
use super::paths::{is_own_library, library_label};
use kxsdk::api::symbols::find::{self, Origin, Prepared, Query};
use kxsdk::api::symbols::libs;
use kxsdk::api::tools::SymInfo;
use std::collections::HashMap;
use std::rc::Rc;

pub(super) type ArticleGroups = HashMap<String, Vec<String>>;

fn group_key(name: &str) -> String {
    name.trim().trim_start_matches('<').trim_end_matches('>').trim().to_lowercase()
}

impl SymbolBook {
    /// The index prepared for the search (once per index and state of the libraries).
    pub fn prepared(&mut self) -> Rc<Vec<Prepared>> {
        let idx = self.index();
        let key = (Rc::as_ptr(&idx), rev());
        if let Some((p, r, prep)) = &self.prep {
            if (*p, *r) == key && prep.len() == idx.len() {
                return prep.clone();
            }
        }
        let prep = Rc::new(find::prepare_with(&idx, &self.einordnung(), &self.origins(&idx)));
        self.prep = Some((key.0, key.1, prep.clone()));
        prep
    }

    /// An explicit name must also identify just one available device.
    pub fn article_device(&mut self, id: &str) -> Result<String, String> {
        let idx = self.index();
        let prepared = self.prepared();
        let mut choices = idx.iter().zip(prepared.iter()).filter(|(s, p)| s.device && !p.off && p.shadowed_by.is_none() && s.id.eq_ignore_ascii_case(id));
        let (info, _) = choices.next().ok_or_else(|| format!("Gerätesymbol {id} fehlt."))?;
        if choices.next().is_some() || self.find(id).is_none_or(|s| s.path != info.path) {
            return Err(format!("Gerätesymbol {id} ist nicht eindeutig."));
        }
        Ok(info.id.clone())
    }

    /// Never choose a drawing by library order. Return all visible alternatives.
    pub fn article_symbols(&mut self, group: &str) -> &[String] {
        let r = rev();
        if self.groups.as_ref().is_none_or(|(k, _)| *k != r) {
            let idx = self.index();
            let prep = self.prepared();
            let mut groups = ArticleGroups::new();
            for (info, entry) in idx.iter().zip(prep.iter()) {
                if info.device && !entry.off && entry.shadowed_by.is_none() {
                    if let Some(g) = self.symbol(&info.path).and_then(|f| f.article_group_name()) {
                        groups.entry(group_key(&g)).or_default().push(info.id.clone());
                    }
                }
            }
            for ids in groups.values_mut() {
                ids.sort();
            }
            self.groups = Some((r, Rc::new(groups)));
        }
        self.groups.as_ref().and_then(|(_, m)| m.get(&group_key(group))).map_or(&[], Vec::as_slice)
    }

    /// Origin per symbol of the index: library (own, position, name, off) and whether an own version replaces it
    /// (`libs::own_versions`; only own libraries that are offered replace, and only without the setting «show
    /// duplicates»).
    fn origins(&self, idx: &[SymInfo]) -> Vec<Origin> {
        let arr = self.arranged();
        let show = self.library_prefs().1;
        let mut out: Vec<Origin> = idx
            .iter()
            .map(|s| match self.library_of(&s.path) {
                Some(l) => Origin { own: is_own_library(&self.libs[l].root), rank: arr[l].rank, library: arr[l].name.clone(), off: arr[l].off, shadowed_by: None, field: arr[l].field },
                None => Origin { own: is_own_library(&s.path), rank: self.libs.len(), library: library_label(&s.path), ..Default::default() },
            })
            .collect();
        if !show {
            let mine: Vec<bool> = out.iter().map(|o| o.own && !o.off).collect();
            for (o, by) in out.iter_mut().zip(libs::own_versions(idx, &mine)) {
                o.shadowed_by = by;
            }
        }
        out
    }

    /// The variants of the family of a symbol (id, name of the variant), including this one; empty if it stands alone.
    /// The symbol tool switches with them at the pointer (Tab).
    pub fn variants(&mut self, id: &str) -> Vec<SymVariant> {
        let idx = self.index();
        let prep = self.prepared();
        let Some(i) = idx.iter().position(|s| s.id.eq_ignore_ascii_case(id.trim())) else { return vec![] };
        find::variant_list(&idx, &prep, i).into_iter().map(|(id, label)| SymVariant { id, label }).collect()
    }

    /// Family of a symbol (`None`: stands alone).
    pub fn family(&mut self, id: &str) -> Option<kxsdk::api::symbols::family::Member> {
        let idx = self.index();
        let prep = self.prepared();
        idx.iter().position(|s| s.id.eq_ignore_ascii_case(id.trim())).and_then(|i| prep[i].family.clone())
    }

    fn hit_at(idx: &[SymInfo], prep: &[Prepared], i: usize, label: &str) -> SymHit {
        let variants = find::variant_list(idx, prep, i).into_iter().map(|(id, label)| SymVariant { id, label }).collect();
        SymHit { family: prep[i].family.as_ref().map(|m| m.title.clone()).unwrap_or_default(), variants, ..Self::hit(&idx[i], &prep[i], label) }
    }

    fn hit(s: &SymInfo, p: &Prepared, label: &str) -> SymHit {
        SymHit {
            id: s.id.clone(),
            name: s.name.clone(),
            group: s.group.clone(),
            meaning: p.meaning,
            principle: p.principle,
            device: s.device,
            label: label.into(),
            fach: p.fach.into(),
            own: p.own,
            library: if p.library.is_empty() { library_label(&s.path) } else { p.library.clone() },
            via: String::new(),
            aside: false,
            family: String::new(),
            variants: vec![],
        }
    }

    /// Search (`kxsdk::api::symbols::find`, the same for explorer, insert, picker and AI): own libraries before foreign ones,
    /// symbols of the sheet kind before the others, then how well the words match and how often the symbol was placed.
    pub fn search(&mut self, query: &str, principle: bool, max: usize) -> Vec<SymHit> {
        self.find_symbols(query, Some(principle), max)
    }

    /// Like [`Self::search`]; `principle`: `None` if the sheet kind does not matter. `max` 0: all hits.
    pub fn find_symbols(&mut self, query: &str, principle: Option<bool>, max: usize) -> Vec<SymHit> {
        let idx = self.index();
        let prep = self.prepared();
        let uses = self.uses_mut().clone();
        find::search(&idx, &prep, &Query { text: query, principle, max, uses: Some(&uses) }).into_iter().map(|f| SymHit { via: f.via, aside: f.aside, ..Self::hit_at(&idx, &prep, f.i, "") }).collect()
    }

    /// Without search text: the last placed, then the everyday symbols of the sheet kind.
    pub fn quick(&mut self, principle: bool) -> Vec<SymHit> {
        let idx = self.index();
        let prep = self.prepared();
        let at = |s: &SymInfo| idx.iter().position(|x| std::ptr::eq(x, s)).map(|i| prep[i].clone());
        let mut out: Vec<SymHit> = Vec::new();
        for id in self.recent.clone() {
            if let Some(i) = idx.iter().position(|s| s.id == id) {
                if prep[i].principle == principle {
                    out.push(Self::hit(&idx[i], &prep[i], "Zuletzt"));
                }
            }
        }
        // the roles of the sheet kind: the same symbol as the terminal tool, the parts bar and the field feeder
        let chosen = self.chosen_roles().clone();
        for r in kxsdk::api::symbols::roles::ROLES.iter().filter(|r| r.principle == principle && !r.short.is_empty()) {
            if let Some(s) = kxsdk::api::symbols::roles::resolve(&idx, &chosen, r.key) {
                if let Some(p) = at(s).filter(|_| !out.iter().any(|h| h.id == s.id)) {
                    out.push(Self::hit(s, &p, if principle { "Häufig" } else { r.short }));
                }
            }
        }
        out
    }
}
