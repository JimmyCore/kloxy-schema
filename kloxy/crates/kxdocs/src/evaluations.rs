//! Evaluations: tables (header, rows) from the project for the window, CSV and, for the parts list, a table sheet.
//!
//! * From [`crate::lists::data`]: device list, bill of materials, terminals, cables, plants.
//! * Cable list with cores (`adern`), connection list (`verbindungen`), data point list (`datenpunkte`, the controllers
//!   come from the plant model).
//! * Parts per cabinet with prices (`bauteile`): the EWF article data and the article master give price, supplier,
//!   article number, width and mass.

use crate::articles::{articles_data, price_map, ArtPaths};
use crate::lists::ListData;
use kxewf::session::cabinet::CabinetParts;
use kxewf::session::tables::TableSpec;
use kxewf::session::wirelist::Numbering;
use kxewf::session::Session;
use kxsdk::project::sidecar::{core_overrides, io_patterns, KProject};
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
        k("kabel", "Kabel", "ein Eintrag je Kabel (Gerät) mit Artikel und Lage", false),
        k("anlagen", "Anlagen", "Anlagen, Orte, Blätter und Funktionen", false),
        k("adern", "Kabelliste (Adern)", "Adern der Kabel mit Farbe, Querschnitt und Von / Nach", false),
        k("verbindungen", "Verbindungsliste", "verdrahtete Geräteanschlüsse mit Leiternummer und Adern", false),
        k("datenpunkte", "Datenpunktliste", "Datenpunkte je Steuergerät und Kanal (Steuergeräte: Befehl MODUL)", false),
        k("bauteile", "Bauteilliste", "Bauteile je Schaltschrank mit Preisen, Breite und Masse", true),
    ]
}

fn money(v: f64) -> String {
    format!("{v:.2}")
}

pub(crate) fn data(id: &str, title: &str, headers: &[&str], rows: Vec<Vec<String>>) -> ListData {
    ListData { kind: id.to_string(), title: title.to_string(), headers: headers.iter().map(|s| s.to_string()).collect(), widths: vec![1.0; headers.len()], rows, ..Default::default() }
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

/// Table rows of the parts list (cabinet, count, type, name, maker, supplier, price, total, width,
/// mass, tags, ETIM, article number) with a total row per cabinet.
pub fn parts_rows(cabs: &[PartsCabinet]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for c in cabs {
        for p in &c.parts {
            rows.push(vec![
                c.label.clone(),
                p.qty.to_string(),
                p.typ.clone(),
                p.name.clone(),
                p.maker.clone(),
                p.supplier.clone(),
                p.price.map(money).unwrap_or_default(),
                p.total.map(money).unwrap_or_default(),
                p.width.map(|w| format!("{w:.0}")).unwrap_or_default(),
                p.mass.map(|m| format!("{m:.2}")).unwrap_or_default(),
                p.tags.join(" "),
                p.etim.clone(),
                p.article_no.clone(),
            ]);
        }
        rows.push(vec![
            c.label.clone(),
            String::new(),
            "Summe".into(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            money(c.total_price),
            format!("{:.0}", c.total_width),
            format!("{:.2}", c.total_mass),
            if c.missing_price > 0 { format!("{} ohne Preis", c.missing_price) } else { String::new() },
            String::new(),
            String::new(),
        ]);
    }
    rows
}

pub const PARTS_HEAD: [&str; 13] = ["Schrank", "Anzahl", "Typ", "Bezeichnung", "Hersteller", "Lieferant", "Preis", "Gesamt", "Breite mm", "Masse kg", "Kennzeichen", "ETIM", "Artikelnr."];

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
pub fn parts_table_spec(s: &Session, src: &ArtPaths) -> Result<TableSpec, String> {
    let ov = parts_overview(s, src)?;
    if ov.cabinets.is_empty() {
        return Err("Keine Geräte im Projekt.".into());
    }
    let rows: Vec<Vec<String>> =
        parts_rows(&ov.cabinets).into_iter().map(|r| vec![r[0].clone(), r[1].clone(), r[2].clone(), r[3].clone(), r[5].clone(), r[6].clone(), r[7].clone(), r[10].clone()]).collect();
    Ok(TableSpec {
        title: "Bauteilliste".into(),
        headers: ["Schrank", "Anz.", "Typ", "Bezeichnung", "Lieferant", "Preis", "Gesamt", "Kennzeichen"].iter().map(|s| s.to_string()).collect(),
        widths: vec![1.3, 0.8, 2.5, 3.5, 2.0, 1.2, 1.2, 4.0],
        rows,
    })
}

/// One evaluation as a table (header and rows).
pub fn eval_data(s: &mut Session, plant: Option<&KProject>, id: &str, src: &ArtPaths) -> Result<ListData, String> {
    guard(s)?;
    match id {
        "geraete" | "stueck" | "klemmen" | "kabel" | "anlagen" => crate::lists::data(s, plant, id, src),
        "adern" => {
            let cores = s.cable_cores(&core_overrides(plant)).unwrap_or_default();
            let rows = cores
                .iter()
                .map(|c| vec![c.cable.clone(), c.typ.clone(), c.section.clone(), c.core.clone(), c.color.clone(), c.from.clone(), c.to.clone(), c.potential.clone(), c.page.to_string()])
                .collect();
            Ok(data(id, "Kabelliste (Adern)", &["Kabel", "Typ", "Querschnitt", "Ader", "Farbe", "Von", "Nach", "Potential", "Blatt"], rows))
        }
        "verbindungen" => {
            let num = match plant.map(|k| &k.numbering) {
                Some(n) if n.start > 0 => Numbering { prefix: n.prefix.clone(), start: n.start, keep_names: !n.no_names },
                _ => Numbering::default(),
            };
            let conns = s.connections(&num).map_err(|e| format!("Verbindungen konnten nicht gebildet werden: {e}"))?;
            let rows = conns.iter().map(|c| vec![c.page.to_string(), c.number.clone(), c.potential.clone(), c.from.clone(), c.to.clone(), c.cores.clone()]).collect();
            Ok(data(id, "Verbindungsliste", &["Blatt", "Nr.", "Potential", "Von", "Nach", "Adern"], rows))
        }
        "datenpunkte" => {
            let pts = s.data_points(&io_patterns(plant)).map_err(|e| format!("Datenpunkte konnten nicht gebildet werden: {e}"))?;
            let mut all = kxewf::session::datapoints::rows_for_csv(&pts);
            let head = all.remove(0);
            Ok(ListData { kind: id.to_string(), title: "Datenpunktliste".into(), widths: vec![1.0; head.len()], headers: head, rows: all, ..Default::default() })
        }
        "bauteile" => {
            let ov = parts_overview(s, src)?;
            Ok(data(id, "Bauteilliste", &PARTS_HEAD, parts_rows(&ov.cabinets)))
        }
        other => Err(format!("Auswertung „{other}“ gibt es nicht.")),
    }
}
