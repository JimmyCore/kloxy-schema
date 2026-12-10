//! Registered devices of a page and the pairing of old and new devices.

use crate::doc::Doc;
use crate::session::nav::role_of;
use std::collections::BTreeMap;

/// Texts of a device group by kind: ("sKen" → "-K11", "sAns" → "A1,A2" …).
pub(super) fn group_texts(doc: &Doc, s: usize, e: usize) -> BTreeMap<String, String> {
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for o in &doc.objects[s..=e] {
        let k = o.raw_kind();
        if k.starts_with('s') && k != "sLge" && k != "sQue" {
            if let Some(t) = o.text() {
                m.entry(k).or_default().push(t.replace('\n', " ").trim().to_string());
            }
        }
    }
    m.into_iter().map(|(k, v)| (k, v.join(","))).collect()
}

pub(super) fn symb(doc: &Doc, s: usize, e: usize) -> Option<&crate::doc::Obj> {
    doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb")
}

fn tag_of(texts: &BTreeMap<String, String>) -> String {
    texts.get("sKen").cloned().unwrap_or_default()
}

pub(super) fn device_label(kind: &str, texts: &BTreeMap<String, String>, typ: &str) -> String {
    let mut s = role_of(kind).to_string();
    let t = tag_of(texts);
    if !t.is_empty() {
        s.push(' ');
        s.push_str(&t.replace(' ', ""));
    }
    if !typ.trim().is_empty() {
        s.push_str(&format!(" ({})", typ.trim()));
    }
    s
}

pub(super) const TEXT_LABELS: &[(&str, &str)] =
    &[("sKen", "Kennzeichen"), ("sBez", "Bezeichnung"), ("sTyp", "Artikeltyp"), ("sAns", "Anschluss"), ("sTx1", "Text"), ("sTx2", "Text"), ("sTx3", "Text"), ("sTx4", "Text"), ("sOrt", "Ort")];

pub(super) struct Dev {
    pub(super) g: (usize, usize),
    pub(super) kind: String,
    pub(super) sig: String,
    pub(super) pt: [f64; 2],
}

/// Registered devices (Sym > 0) of a page. The signature is what the user
/// sees (kind, tag, connection texts) – not the Sym number, which EWF
/// renumbers when devices are deleted.
pub(super) fn devices(doc: &Doc) -> Vec<Dev> {
    let mut v = Vec::new();
    for g in doc.groups() {
        let Some(sy) = symb(doc, g.0, g.1) else { continue };
        if sy.raw_int("sym").unwrap_or(0) <= 0 {
            continue;
        }
        let t = group_texts(doc, g.0, g.1);
        let pt = sy.raw_nums("pt").filter(|p| p.len() >= 2).map(|p| [p[0], p[1]]).unwrap_or([0.0, 0.0]);
        let kind = sy.raw_get("kind").unwrap_or_default();
        let sig = format!("{}|{}|{}", kind.trim(), t.get("sKen").cloned().unwrap_or_default().replace(' ', ""), t.get("sAns").cloned().unwrap_or_default());
        v.push(Dev { g, kind, sig, pt });
    }
    v
}

pub(super) fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Pairs old and new devices: same signature (nearest first), then same
/// kind at the same place (tag changed), then same kind with the same Sym.
pub(super) fn match_devices(old: &[Dev], new: &[Dev], old_doc: &Doc, new_doc: &Doc) -> Vec<(usize, usize)> {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut used_o = vec![false; old.len()];
    let mut used_n = vec![false; new.len()];
    // 1. signature
    let mut cands: Vec<(f64, usize, usize)> = Vec::new();
    for (ni, n) in new.iter().enumerate() {
        for (oi, o) in old.iter().enumerate() {
            if o.sig == n.sig {
                cands.push((dist(o.pt, n.pt), oi, ni));
            }
        }
    }
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, oi, ni) in cands {
        if !used_o[oi] && !used_n[ni] {
            used_o[oi] = true;
            used_n[ni] = true;
            pairs.push((oi, ni));
        }
    }
    // 2. same kind, same place
    for ni in 0..new.len() {
        if used_n[ni] {
            continue;
        }
        if let Some(oi) = (0..old.len()).find(|&oi| !used_o[oi] && old[oi].kind == new[ni].kind && dist(old[oi].pt, new[ni].pt) < 0.05) {
            used_o[oi] = true;
            used_n[ni] = true;
            pairs.push((oi, ni));
        }
    }
    // 3. same kind and same Sym (tag and place both changed)
    let sym = |d: &Doc, g: (usize, usize)| symb(d, g.0, g.1).and_then(|o| o.raw_int("sym")).unwrap_or(-1);
    for ni in 0..new.len() {
        if used_n[ni] {
            continue;
        }
        let sn = sym(new_doc, new[ni].g);
        if let Some(oi) = (0..old.len()).find(|&oi| !used_o[oi] && old[oi].kind == new[ni].kind && sym(old_doc, old[oi].g) == sn) {
            used_o[oi] = true;
            used_n[ni] = true;
            pairs.push((oi, ni));
        }
    }
    pairs
}
