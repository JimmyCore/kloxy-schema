//! Values of the line patterns: from the aggregate of the plant model and the electrical device with the same AKS.

use super::{page_of_sym, PrincipleLabel};
use crate::plant::aggregates::PlantModel;
use crate::sync::SyncStore;
use kxewf::library::Article;
use kxewf::session::chantext::{parse_aks, AksRule, ChanReport};
use std::collections::HashMap;

/// Letters and digits of an AKS level (`TF21` → "TF", 21).
fn split_level(l: &str) -> Option<(String, u64)> {
    let letters: String = l.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let digits = &l[letters.len()..];
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    Some((letters.to_ascii_uppercase(), digits.parse().ok()?))
}

/// Tag (empty if the device has none) and type of the electrical device `dev`.
fn tag_and_type<S: SyncStore + ?Sized>(s: &S, dev: kxmodel::PlacementId) -> (String, String) {
    let tag = s.tag_of(dev, page_of_sym(s, dev));
    let tag = if tag.starts_with("Sym ") { String::new() } else { tag };
    (tag, s.devices().placement(dev).map(|p| p.article.trim().to_string()).unwrap_or_default())
}

/// The aggregate of the plant model an AKS names: the plant is the level before the last, code and
/// number are the last (`L01.TF21` → plant `L01`, `TF`, 21).
pub fn aggregate_for<'a>(plant: &'a PlantModel, aks: &str) -> Option<&'a crate::plant::aggregates::Aggregate> {
    let parsed = parse_aks(aks, &AksRule::default())?;
    let (code, num) = parsed.levels.last().and_then(|l| split_level(l))?;
    let anl = parsed.levels.len().checked_sub(2).map(|i| parsed.levels[i].to_ascii_uppercase());
    plant
        .aggregates
        .iter()
        .find(|a| a.code.eq_ignore_ascii_case(&code) && a.num.trim().parse::<u64>().ok() == Some(num) && anl.as_ref().map(|x| a.anl.trim_matches('-').eq_ignore_ascii_case(x)).unwrap_or(true))
}

/// The article values of the patterns: name, maker and every column (`artikel.<column>`).
fn put_article(v: &mut HashMap<String, String>, a: &Article) {
    v.insert("artikel.bezeichnung".into(), a.name.clone());
    v.insert("artikel.hersteller".into(), a.maker.clone());
    for (k, val) in &a.fields {
        v.insert(format!("artikel.{}", k.trim().to_lowercase()), val.clone());
    }
}

/// The values for the patterns of a group with the AKS `aks`.
pub fn values_for<S: SyncStore + ?Sized>(s: &S, plant: &PlantModel, chan: &ChanReport, articles: &[Article], aks: &str) -> HashMap<String, String> {
    let mut v: HashMap<String, String> = HashMap::new();
    v.insert("aks".into(), aks.to_string());
    if let Some(a) = aggregate_for(plant, aks) {
        v.insert("aggregat".into(), a.title());
        v.insert("aggregat.code".into(), a.tag());
        v.insert("aggregat.name".into(), a.name.clone());
        // the catalog product of the aggregate: a principle symbol without an electrical device has an article as well
        if let Some(art) = a.product_id.as_deref().and_then(|pid| articles.iter().find(|x| x.group == format!("katalog:{pid}"))) {
            put_article(&mut v, art);
            v.insert("typ".into(), art.typ.clone());
        }
    }
    // where the electrical devices with this AKS stand: "→ 12.3" (sheet.column of the device)
    let mut places: Vec<String> =
        chan.devices.iter().filter(|(_, a)| a.eq_ignore_ascii_case(aks)).filter_map(|(d, _)| s.devices().placement(*d).map(|p| p.location.clone()).filter(|l| !l.is_empty())).collect();
    places.sort();
    places.dedup();
    if !places.is_empty() {
        v.insert("verweis.elektro".into(), crate::symbols::labels::place_refs(&places));
    }
    // the electrical device that carries this AKS
    if let Some((&dev, _)) = chan.devices.iter().filter(|(_, a)| a.eq_ignore_ascii_case(aks)).min_by_key(|(d, _)| **d) {
        let (tag, typ) = tag_and_type(s, dev);
        if !tag.is_empty() {
            v.insert("bmk".into(), tag);
        }
        if let Some(a) = articles.iter().find(|a| a.typ.trim().eq_ignore_ascii_case(&typ) && !typ.is_empty()) {
            put_article(&mut v, a);
        }
        // the article typed at the device wins over the product of the aggregate
        if !typ.is_empty() {
            v.insert("typ".into(), typ);
        }
    }
    v
}

/// The AKS addresses of the electrical devices of the project (to choose from).
pub fn device_aks(chan: &ChanReport) -> Vec<String> {
    let mut v: Vec<String> = chan.devices.values().cloned().collect();
    v.sort();
    v.dedup();
    v
}

/// Values per AKS (upper case) for [`follow`]: for the AKS of every group and of every rename. They
/// are made beforehand because [`follow`] changes the sheet while the values read it.
pub fn collect_values<S: SyncStore + ?Sized>(
    s: &S,
    plant: &PlantModel,
    chan: &ChanReport,
    articles: &[Article],
    labels: &[PrincipleLabel],
    renames: &[(String, String)],
) -> HashMap<String, HashMap<String, String>> {
    let mut out = HashMap::new();
    for aks in labels.iter().filter(|l| l.ken.is_none() && !l.native).map(|l| l.aks.as_str()).chain(renames.iter().map(|r| r.1.as_str())) {
        out.entry(aks.to_ascii_uppercase()).or_insert_with(|| values_for(s, plant, chan, articles, aks));
    }
    for l in labels.iter().filter(|l| !l.native) {
        if let Some(ken) = l.ken {
            out.entry(label_key(l)).or_insert_with(|| values_for_ken(s, plant, chan, articles, &l.aks, ken));
        }
    }
    out
}

/// Key of the values of a group: the AKS (upper case) or, for a link through the device, `#KEN<n>`.
pub fn label_key(l: &PrincipleLabel) -> String {
    match l.ken {
        Some(k) => format!("#KEN{k}"),
        None => l.aks.to_ascii_uppercase(),
    }
}

/// Values of a group linked through the device (`Ken`): like [`values_for`] with the AKS (if there is one), plus
/// tag, type and reference from the device itself.
pub fn values_for_ken<S: SyncStore + ?Sized>(s: &S, plant: &PlantModel, chan: &ChanReport, articles: &[Article], aks: &str, ken: kxmodel::DeviceId) -> HashMap<String, String> {
    let mut v = if aks.trim().is_empty() { HashMap::new() } else { values_for(s, plant, chan, articles, aks) };
    let syms = crate::principle::xrefs::syms_of_ken(s, ken);
    let Some(&dev) = syms.first() else {
        v.remove("bmk");
        v.remove("verweis.elektro");
        return v;
    };
    let (tag, typ) = tag_and_type(s, dev);
    if !tag.is_empty() {
        v.insert("bmk".into(), tag);
    }
    if !typ.is_empty() {
        if let Some(a) = articles.iter().find(|a| a.typ.trim().eq_ignore_ascii_case(&typ)) {
            put_article(&mut v, a);
        }
        v.insert("typ".into(), typ);
    }
    let devs = s.devices();
    let mut places: Vec<String> = syms.iter().filter_map(|d| devs.placement(*d).map(|p| p.location.clone())).filter(|l| !l.is_empty()).collect();
    places.sort();
    places.dedup();
    let r = crate::symbols::labels::place_refs(&places);
    if r.is_empty() {
        v.remove("verweis.elektro");
    } else {
        v.insert("verweis.elektro".into(), r);
    }
    v
}
