//! Evaluations: lists that have no list sheet of their own (cores, connections, data points) besides the lists with
//! tables, all from their definitions ([`crate::lists::shipped`]); and the parts per cabinet with totals for the cabinet
//! view. The EWF article data and the article master give price, supplier, article number, width and mass.

use crate::articles::{articles_data, price_map, ArtPaths};
use crate::lists::ListData;
use kxewf::session::cabinet::CabinetParts;
use kxewf::session::tables::TableSpec;
use kxewf::session::Session;
use kxsdk::project::sidecar::KProject;
use serde::Serialize;

pub const NOT_A_PROJECT: &str = "Auswertungen gibt es nur für Projekte (.ewf).";

/// An evaluation to choose.
#[derive(Serialize, Clone, Debug)]
pub struct EvalKind {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// can be written into the schema as a table sheet
    pub sheet: bool,
}

pub fn eval_kinds() -> Vec<EvalKind> {
    let k = |id, title, description, sheet| EvalKind { id, title, description, sheet };
    vec![
        k("geraete", "Geräteliste", "ein Eintrag je Kennzeichen mit Anlage, Ort, Benennung, Artikel und Lage", false),
        k("stueck", "Stückliste", "Artikel mit Anzahl, Benennung und Kennzeichen", false),
        k("klemmen", "Klemmen", "Klemmen je Leiste mit Anschluss, Artikel und Lage", false),
        k("kabel", "Kabel", "ein Eintrag je Kabel mit Artikel, Von, Nach, Länge und Lage", false),
        k("anlagen", "Anlagen", "Anlagen, Orte, Blätter und Funktionen", false),
        k("adern", "Kabelliste (Adern)", "Adern der Kabel mit Farbe, Querschnitt und Von / Nach", false),
        k("verbindungen", "Verbindungsliste", "verdrahtete Geräteanschlüsse mit Leiternummer und Adern", false),
        k("datenpunkte", "Datenpunktliste", "Datenpunkte je Steuergerät und Kanal, mit denen der Projektdatei (Steuergeräte: Befehl MODUL)", false),
        k("projektartikel", "Projektartikel", "Ersatzteile, Verschraubungen und Kleinmaterial der Projektdatei, mit Menge, Anlage und Schrank", false),
        k("bauteile", "Bauteilliste", "Bauteile je Schaltschrank mit Preisen, Breite und Masse", true),
    ]
}

// ================================================================== parts per cabinet

/// One row of the parts list.
#[derive(Serialize, Clone, Debug)]
pub struct PartInfo {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub supplier: String,
    pub etim: String,
    /// article number of the article master
    pub article_no: String,
    pub qty: usize,
    pub price: Option<f64>,
    pub total: Option<f64>,
    pub width: Option<f64>,
    pub mass: Option<f64>,
    pub mount: String,
    pub tags: Vec<String>,
    /// the type is not in the article data
    pub unknown: bool,
}

/// Parts of one cabinet with totals.
#[derive(Serialize, Clone, Debug)]
pub struct PartsCabinet {
    /// place without `+`, empty: devices without a place
    pub cabinet: String,
    pub label: String,
    pub parts: Vec<PartInfo>,
    pub total_price: f64,
    pub total_mass: f64,
    pub total_width: f64,
    pub missing_price: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct PartsOverview {
    pub cabinets: Vec<PartsCabinet>,
    /// number of types in the article master
    pub price_entries: usize,
    /// number of articles in the manufacturers' article data
    pub articles: usize,
}

fn cab_label(c: &str) -> String {
    if c.is_empty() {
        "(ohne Ort)".to_string()
    } else {
        format!("+{c}")
    }
}

fn cabinets_of(list: Vec<CabinetParts>) -> Vec<PartsCabinet> {
    list.into_iter()
        .map(|c| PartsCabinet {
            label: cab_label(&c.cabinet),
            total_price: c.total_price(),
            total_mass: c.total_mass(),
            total_width: c.total_width(),
            missing_price: c.missing_price(),
            parts: c
                .parts
                .iter()
                .map(|p| PartInfo {
                    typ: p.typ.clone(),
                    name: p.name.clone(),
                    maker: p.maker.clone(),
                    supplier: p.supplier.clone(),
                    etim: p.etim.clone(),
                    article_no: p.article_no.clone(),
                    qty: p.qty,
                    price: p.price,
                    total: p.total(),
                    width: p.width,
                    mass: p.mass,
                    mount: p.mount.clone(),
                    tags: p.tags.clone(),
                    unknown: p.unknown,
                })
                .collect(),
            cabinet: c.cabinet,
        })
        .collect()
}

fn guard(s: &Session) -> Result<(), String> {
    if s.project().is_none() {
        return Err(NOT_A_PROJECT.into());
    }
    Ok(())
}

/// Parts per cabinet with prices (EWF article data and article master).
pub fn parts_overview(s: &Session, src: &ArtPaths) -> Result<PartsOverview, String> {
    guard(s)?;
    let arts = articles_data(src);
    let prices = price_map(src);
    let list = s.cabinet_parts(&arts, &prices);
    Ok(PartsOverview { cabinets: cabinets_of(list), price_entries: prices.len(), articles: arts.len() })
}

/// Parts per cabinet from the device records of a schematic (the records a list over devices reads), the same parts
/// the session lists: the main symbols of the devices that are no cable, channel or break, by place and type.
pub fn parts_overview_of(recs: &[crate::lists::Record], src: &ArtPaths) -> PartsOverview {
    use std::collections::BTreeMap;
    let text = |r: &crate::lists::Record, path: &str| match r.get(path) {
        Some(crate::lists::Val::Text(t)) => t.trim().to_string(),
        _ => String::new(),
    };
    let arts = articles_data(src);
    let prices = price_map(src);
    let by_typ: std::collections::HashMap<&str, &kxewf::library::Article> = arts.iter().map(|a| (a.typ.trim(), a)).collect();
    let mut out: BTreeMap<String, BTreeMap<String, kxewf::session::cabinet::Part>> = BTreeMap::new();
    // the main symbols of devices, and the project articles
    for r in recs.iter().filter(|r| (r.object.is_some() || text(r, "role") == "main") && !matches!(text(r, "class").as_str(), "cable" | "plc-channel" | "break")) {
        let place = Some(text(r, "place.code")).filter(|p| !p.is_empty()).unwrap_or_else(|| text(r, "sheet.location.code")).trim_matches('-').to_string();
        let (typ, name) = (text(r, "article"), text(r, "symbol"));
        let key = if typ.is_empty() { format!("({name})") } else { typ.clone() };
        let part = out.entry(place).or_default().entry(key).or_insert_with(|| kxewf::session::cabinet::part_data(&typ, &name, by_typ.get(typ.as_str()).copied(), prices.get(typ.as_str())));
        // a part is counted in whole pieces
        part.qty += r.weight().ceil().max(0.0) as usize;
        let tag = text(r, "tag");
        if !tag.is_empty() {
            let tag = format!("-{}", tag.trim_start_matches('-'));
            if !part.tags.contains(&tag) {
                part.tags.push(tag);
            }
        }
    }
    let list = out.into_iter().map(|(cabinet, parts)| CabinetParts { cabinet, parts: parts.into_values().collect() }).collect();
    PartsOverview { cabinets: cabinets_of(list), price_entries: prices.len(), articles: arts.len() }
}

/// Table sheet of the parts list (all cabinets one below the other).
pub fn parts_table_spec(s: &Session, plant: Option<&KProject>, src: &ArtPaths) -> Result<TableSpec, String> {
    guard(s)?;
    let def = crate::lists::shipped_def("bauteile").expect("the parts list is shipped");
    let d = crate::lists::list(s, None, crate::lists::Sources { plant, articles: src, project: None, channels: None, schematic: None }, def)?;
    if d.rows.is_empty() {
        return Err("Keine Geräte im Projekt.".into());
    }
    Ok(d.table_spec())
}

/// One evaluation as a table (header and rows), from its definition.
pub fn eval_data(s: &mut Session, plant: Option<&KProject>, id: &str, src: &ArtPaths) -> Result<ListData, String> {
    guard(s)?;
    if !eval_kinds().iter().any(|k| k.id == id) {
        return Err(format!("Auswertung „{id}“ gibt es nicht."));
    }
    crate::lists::data(s, plant, id, src)
}
