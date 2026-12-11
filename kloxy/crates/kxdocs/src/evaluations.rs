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
        k("datenpunkte", "Datenpunktliste", "Datenpunkte je Steuergerät und Kanal (Steuergeräte: Befehl MODUL)", false),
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

/// Table sheet of the parts list (all cabinets one below the other).
pub fn parts_table_spec(s: &Session, plant: Option<&KProject>, src: &ArtPaths) -> Result<TableSpec, String> {
    guard(s)?;
    let def = crate::lists::shipped_def("bauteile").expect("the parts list is shipped");
    let d = crate::lists::list(s, None, crate::lists::Sources { plant, articles: src, project: None }, def)?;
    if d.rows.is_empty() {
        return Err("Keine Geräte im Projekt.".into());
    }
    let rows: Vec<Vec<String>> = d.rows.into_iter().map(|r| [0, 1, 2, 3, 5, 6, 7, 10].iter().map(|i| r[*i].clone()).collect()).collect();
    Ok(TableSpec {
        title: "Bauteilliste".into(),
        headers: ["Schrank", "Anz.", "Typ", "Bezeichnung", "Lieferant", "Preis", "Gesamt", "Kennzeichen"].iter().map(|s| s.to_string()).collect(),
        widths: vec![1.3, 0.8, 2.5, 3.5, 2.0, 1.2, 1.2, 4.0],
        rows,
    })
}

/// One evaluation as a table (header and rows), from its definition.
pub fn eval_data(s: &mut Session, plant: Option<&KProject>, id: &str, src: &ArtPaths) -> Result<ListData, String> {
    guard(s)?;
    if !eval_kinds().iter().any(|k| k.id == id) {
        return Err(format!("Auswertung „{id}“ gibt es nicht."));
    }
    crate::lists::data(s, plant, id, src)
}
