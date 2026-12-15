//! Cabinet parts list (Bauteilliste je Schaltschrank) and assigning an
//! auxiliary contact block to another coil.
//!
//! Parts: every master device of the project grouped by cabinet (`+Ort` of
//! its tag; devices without an Ort belong to the Ort of their page) and
//! article type. Article data come from EWF's article files
//! (columns Preis, Lieferant, Hersteller, B/H/T [mm], m [kg]); a company
//! price list can fill in or override price and supplier.
//!
//! Sums of widths are a rough guide for the length of the mounting rail,
//! they are not a layout.

use super::xref::{master_of, que_slots};
use super::Session;
use crate::library::Article;
use crate::project::{rec_index, SYM_ORDER};
use std::collections::{BTreeMap, HashMap};

/// Article master entry (company catalog): price per piece, supplier, article number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PriceEntry {
    pub price: Option<f64>,
    pub supplier: String,
    pub etim: String,
    /// order number of the company (`Artikelnr.`)
    pub article_no: String,
    /// name and maker for types that EWF's article data do not know
    pub name: String,
    pub maker: String,
}

/// Parses "1'250.50", "12,50", "12.5 CHF".
pub fn parse_price(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-').collect();
    if t.is_empty() {
        return None;
    }
    // decimal comma only if there is no point after it
    let t = if t.contains(',') && !t.contains('.') { t.replace(',', ".") } else { t.replace(',', "") };
    t.parse().ok()
}

/// One line of the parts list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub supplier: String,
    pub etim: String,
    pub article_no: String,
    pub qty: usize,
    pub price: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub depth: Option<f64>,
    pub mass: Option<f64>,
    pub mount: String,
    pub tags: Vec<String>,
    /// no article data found for this type
    pub unknown: bool,
}

impl Part {
    pub fn total(&self) -> Option<f64> {
        self.price.map(|p| p * self.qty as f64)
    }
}

/// Parts of one cabinet.
#[derive(Clone, Debug, Default)]
pub struct CabinetParts {
    pub cabinet: String,
    pub parts: Vec<Part>,
}

impl CabinetParts {
    pub fn total_price(&self) -> f64 {
        self.parts.iter().filter_map(|p| p.total()).sum::<f64>() + 0.0
    }
    pub fn total_mass(&self) -> f64 {
        self.parts.iter().filter_map(|p| p.mass.map(|m| m * p.qty as f64)).sum::<f64>() + 0.0
    }
    pub fn total_width(&self) -> f64 {
        self.parts.iter().filter_map(|p| p.width.map(|w| w * p.qty as f64)).sum::<f64>() + 0.0
    }
    pub fn missing_price(&self) -> usize {
        self.parts.iter().filter(|p| p.price.is_none()).count()
    }
}

fn num(a: Option<&Article>, col: &str) -> Option<f64> {
    let v = a?.fields.iter().find(|(k, _)| k == col).map(|(_, v)| v.clone())?;
    parse_price(&v)
}

fn field(a: Option<&Article>, col: &str) -> String {
    a.and_then(|a| a.fields.iter().find(|(k, _)| k == col).map(|(_, v)| v.clone())).unwrap_or_default()
}

/// The data of a part of type `typ` from the article data and the article master, with the symbol name `name` when
/// neither names it; quantity and tags still empty.
pub fn part_data(typ: &str, name: &str, art: Option<&Article>, pe: Option<&PriceEntry>) -> Part {
    Part {
        typ: typ.to_string(),
        name: art.map(|a| a.name.clone()).filter(|n| !n.is_empty()).or_else(|| pe.map(|e| e.name.clone()).filter(|n| !n.is_empty())).unwrap_or_else(|| name.to_string()),
        maker: art.map(|a| a.maker.clone()).filter(|m| !m.is_empty()).or_else(|| pe.map(|e| e.maker.clone())).unwrap_or_default(),
        supplier: pe.map(|e| e.supplier.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| field(art, "Lieferant")),
        etim: pe.map(|e| e.etim.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| field(art, "ETIM")),
        article_no: pe.map(|e| e.article_no.clone()).unwrap_or_default(),
        qty: 0,
        price: pe.and_then(|e| e.price).or_else(|| num(art, "Preis")),
        width: num(art, "B [mm]"),
        height: num(art, "H [mm]"),
        depth: num(art, "T [mm]"),
        mass: num(art, "m [kg]"),
        mount: field(art, "Montage"),
        tags: vec![],
        unknown: art.is_none() && !typ.is_empty(),
    }
}

impl Session {
    /// The cabinet listing (head of the `CABINET` section) that holds placement `p` or its main symbol.
    pub fn cabinet_listing(&self, p: kxmodel::PlacementId) -> Option<String> {
        let pr = self.project()?;
        let master = self.devices().placement(p).and_then(|x| x.master).unwrap_or(p).as_i64();
        let sym = p.as_i64();
        pr.main.section("CABINET").and_then(|sec| {
            sec.records()
                .find(|bx| bx.lines.iter().filter(|l| l.key() == b"sym").filter_map(|l| l.value_str().trim().parse::<i64>().ok()).any(|id| id == sym || id == master))
                .map(|bx| bx.head_value().trim().to_string())
        })
    }

    /// Parts per cabinet.
    pub fn cabinet_parts(&self, articles: &[Article], prices: &HashMap<String, PriceEntry>) -> Vec<CabinetParts> {
        let Some(p) = self.project() else { return vec![] };
        let page_ort: HashMap<i64, String> = p
            .pages
            .iter()
            .filter_map(|pg| Some((pg.index, p.main.section("PAGES")?.records().find(|r| rec_index(r) == pg.index)?.get_str("ort").unwrap_or_default().trim().trim_matches('-').to_string())))
            .collect();
        let by_typ: HashMap<&str, &Article> = articles.iter().map(|a| (a.typ.trim(), a)).collect();
        // cabinet -> typ -> part
        let mut out: BTreeMap<String, BTreeMap<String, Part>> = BTreeMap::new();
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default();
            let kind = kind.trim();
            if !kind.starts_with('M') || kind.contains("Kab") || kind.contains("Abb") {
                continue;
            }
            let ken = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k));
            let ort = ken
                .and_then(|k| k.get_str("ort"))
                .map(|o| o.trim().trim_matches('-').to_string())
                .filter(|o| !o.is_empty())
                .or_else(|| s.get_str("pge").and_then(|g| g.trim().parse::<i64>().ok()).and_then(|g| page_ort.get(&g).cloned()))
                .unwrap_or_default();
            let typ = s.get_str("typ").unwrap_or_default().trim().to_string();
            let name = s.get_str("name").unwrap_or_default().trim().to_string();
            let key = if typ.is_empty() { format!("({name})") } else { typ.clone() };
            let tag = ken.and_then(|k| k.get_str("txt")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).map(|t| self.tag_text(&t)).unwrap_or_default();
            let art = by_typ.get(typ.as_str()).copied();
            let entry = out.entry(ort).or_default().entry(key).or_insert_with(|| part_data(&typ, &name, art, prices.get(typ.as_str())));
            entry.qty += 1;
            if !tag.is_empty() && !entry.tags.contains(&tag) {
                entry.tags.push(tag);
            }
        }
        out.into_iter().map(|(cabinet, parts)| CabinetParts { cabinet, parts: parts.into_values().collect() }).collect()
    }

    /// Devices of the kind family that could be the master of the auxiliary
    /// block `sub` (same family: `mKon_K` → `MKon_K`), as (Sym, tag, page).
    pub fn master_candidates(&self, sub: kxmodel::PlacementId) -> Vec<(kxmodel::PlacementId, String, i64)> {
        let sub = sub.as_i64();
        let Some(p) = self.project() else { return vec![] };
        let Some(r) = p.sym(sub) else { return vec![] };
        let kind = r.get_str("kind").unwrap_or_default();
        let fam = kind.trim().get(1..).unwrap_or("").to_string();
        let mut out = Vec::new();
        for s in p.symbols() {
            let k = s.get_str("kind").unwrap_or_default();
            if !k.trim().starts_with('M') || k.trim().get(1..) != Some(fam.as_str()) {
                continue;
            }
            let page = s.get_str("pge").and_then(|g| g.trim().parse::<i64>().ok()).and_then(|g| p.page_by_index(g)).map(|x| x.num).unwrap_or(0);
            out.push((crate::devices::placement_id(rec_index(s)), self.tag_of_sym(rec_index(s), page), page));
        }
        out
    }

    /// Hands the auxiliary block `sub` (lower-case kind, e.g. `mKon_K`) to
    /// another master device of the same family. The block and the contacts
    /// assigned to it take over the master's tag.
    pub fn assign_master(&mut self, sub: kxmodel::PlacementId, master: kxmodel::PlacementId) -> Result<(), String> {
        let (sub, master) = (sub.as_i64(), master.as_i64());
        let p = self.project().ok_or("Das gibt es nur in einem Schema, nicht im Einzelblatt.")?;
        let sr = p.sym(sub).ok_or("Teilsymbol nicht gefunden.")?.clone();
        let mr = p.sym(master).ok_or("Gerät nicht gefunden.")?.clone();
        let (sk, mk) = (sr.get_str("kind").unwrap_or_default(), mr.get_str("kind").unwrap_or_default());
        if !sk.trim().starts_with('m') || !mk.trim().starts_with('M') || sk.trim().get(1..) != mk.trim().get(1..) {
            return Err(format!("{} gehört nicht zu {}: gleiche Familie nötig (z.B. mKon_K → MKon_K).", sk.trim(), mk.trim()));
        }
        let new_ken = mr.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).ok_or("Das Gerät hat kein Kennzeichen.")?;
        if master_of(&sr) == Some(master) {
            return Ok(());
        }
        let affected: Vec<i64> = std::iter::once(sub).chain(que_slots(&sr).into_iter().filter_map(|(_, c)| c)).collect();
        let mut changes: Vec<(i64, Option<i64>)> = Vec::new();
        for id in &affected {
            let old = p.sym(*id).and_then(|r| r.get_str("ken")).and_then(|k| k.trim().parse::<i64>().ok());
            changes.push((*id, old));
        }
        {
            let p = self.project_mut().ok_or("kein Projekt")?;
            for (id, old) in &changes {
                let Some(mut r) = p.sym(*id).cloned() else { continue };
                if *id == sub {
                    r.set_ordered("sym", &master.to_string(), SYM_ORDER);
                }
                r.set_ordered("ken", &new_ken.to_string(), SYM_ORDER);
                p.put_sym(r);
                if let Some(o) = old {
                    p.ken_used_delta(*o, -1);
                }
                p.ken_used_delta(new_ken, 1);
            }
        }
        // pages: reference of the block and the tag texts
        let nums: Vec<i64> = self.page_list().iter().map(|x| x.0).collect();
        for n in &nums {
            self.ensure_loaded(*n).map_err(|e| e.to_string())?;
        }
        let ken_rec = self.project().and_then(|p| p.ken(new_ken).cloned());
        for n in nums {
            let Some(doc) = self.doc(n) else { continue };
            let mut refs: Vec<usize> = Vec::new();
            let mut texts: Vec<(usize, String)> = Vec::new();
            for (i, o) in doc.objects.iter().enumerate() {
                let Some(sid) = o.raw_int("sym") else { continue };
                if !affected.contains(&sid) {
                    continue;
                }
                if o.raw_kind() == "Symb" && sid == sub {
                    refs.push(i);
                }
                if o.raw_kind() == "sKen" {
                    if let Some(k) = &ken_rec {
                        texts.push((i, self.display_tag(k, n)));
                    }
                }
            }
            if refs.is_empty() && texts.is_empty() {
                continue;
            }
            let doc = self.doc_mut(n).ok_or("Blatt nicht geladen")?;
            let enc = doc.enc;
            for i in refs {
                doc.objects[i].rec.set("ref", &master.to_string());
            }
            for (i, t) in texts {
                let o = &mut doc.objects[i];
                o.set_text(&t, enc);
                super::fit_rect(o, &t);
            }
        }
        let _ = self.refresh_contact_mirror();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        assert_eq!(parse_price("12,50"), Some(12.5));
        assert_eq!(parse_price("1'250.50"), Some(1250.5));
        assert_eq!(parse_price("CHF 99"), Some(99.0));
        assert_eq!(parse_price("1,250.50"), Some(1250.5));
        assert_eq!(parse_price(""), None);
    }
}
