//! Checks against the layout: devices at the wrong height.

use super::aufbau::Aufbau;
use super::band::Band;
use super::learn::mode;
use kxewf::doc::Doc;
use kxewf::model;
use std::collections::BTreeMap;

/// Devices (from id `from`) that are not at the height of their kind: (id, message). For checking a proposal:
/// `from` = smallest new id (`Tx::new_from`).
pub fn check(aufbau: &Aufbau, doc: &Doc, from: kxmodel::ElementId) -> Vec<(kxmodel::ElementId, String)> {
    let h = doc.header();
    if h.frame[3] <= 200.0 {
        return Vec::new();
    }
    let rows: Vec<f64> = crate::wiring::feeder::terminal_rows(doc).into_iter().filter(|r| r.1.len() >= 2).map(|r| r.0).collect();
    let page = aufbau.for_page(doc);
    let mut out = Vec::new();
    let m = model::sheet(doc);
    for d in m.devices.iter().filter(|d| d.id >= from) {
        let Some(band) = Band::of(d.class, d.role) else { continue };
        if band == Band::Rails {
            continue;
        }
        let p = d.at;
        let want = page.y(&h, band);
        let ok = (p[1] - want).abs() < 0.5 || (band == Band::Terminals && rows.iter().any(|r| (r - p[1]).abs() < 0.5));
        if !ok {
            let tag = Some(d.tag()).filter(|t| !t.is_empty()).unwrap_or_else(|| "ohne Kennzeichen".into());
            out.push((d.id, format!("Blattaufbau, {}: {tag} liegt auf y {:.0}, richtig ist y {:.0}", band.name(), p[1], want)));
        }
    }
    out
}

/// What lies clearly beside the layout on a sheet (more than 60 pt, so not just a variation), one phrase per band:
/// "Klemmen auf y 834 statt 434 (9)". `None`: nothing. So an agent notices a misdrawn sheet by itself without
/// searching for it.
pub fn deviations(aufbau: &Aufbau, doc: &Doc) -> Option<String> {
    let h = doc.header();
    if h.frame[3] <= 200.0 {
        return None;
    }
    let page = aufbau.for_page(doc);
    let mut by: BTreeMap<Band, Vec<f64>> = BTreeMap::new();
    for d in &model::sheet(doc).devices {
        let Some(band) = Band::of(d.class, d.role) else { continue };
        let p = d.at;
        if p[1] < h.frame[1] || p[1] > h.frame[1] + h.frame[3] {
            continue;
        }
        if (p[1] - page.y(&h, band)).abs() > 60.0 {
            by.entry(band).or_default().push(p[1]);
        }
    }
    let parts: Vec<String> = by
        .into_iter()
        .filter_map(|(band, ys)| {
            let (y, _) = mode(ys.iter().copied())?;
            Some(format!("{} auf y {:.0} statt {:.0} ({})", band.name(), y, page.y(&h, band), ys.len()))
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}
