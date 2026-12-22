//! Lists as table sheets, CSV and Excel.

use super::data::{designation, ListData};
use kxmodel::table::TableSpec;
use kxsdk::api::project::sidecar::KProject;
use std::path::Path;

/// Table sheet of the device list: tag with full designation, description, article, location.
pub fn device_spec(d: &ListData, plant: Option<&KProject>) -> TableSpec {
    // description of the device, else the name of the symbol
    let rows: Vec<Vec<String>> = d.rows.iter().map(|r| vec![designation(plant, &r[1], &r[2], &r[0]), if r[3].is_empty() { r[6].clone() } else { r[3].clone() }, r[4].clone(), r[5].clone()]).collect();
    TableSpec {
        title: "Geräteliste".into(),
        headers: ["Kennzeichen", "Bezeichnung", "Artikel", "Lage"].iter().map(|s| s.to_string()).collect(),
        widths: vec![3.0, 4.0, 2.5, 1.5],
        rows,
        output: d.table_output(),
    }
}

/// Table sheet of the I/O list.
pub fn io_spec(d: ListData) -> Result<TableSpec, String> {
    if d.rows.is_empty() {
        return Err("Keine Datenpunkte gefunden. Steuergeräte (DDC/SPS) müssen im Projekt benannt sein.".into());
    }
    let output = d.table_output();
    Ok(TableSpec { title: "E/A-Liste".into(), headers: d.headers, widths: d.widths, rows: d.rows, output })
}

/// The list as CSV text (semicolon, UTF-8 with BOM, for Excel).
pub fn csv_text(d: &ListData) -> String {
    let mut text = String::from("\u{feff}");
    for r in std::iter::once(&d.headers).chain(d.rows.iter()) {
        text.push_str(&csv_record(r));
        text.push_str("\r\n");
    }
    text
}

/// Writes the list as CSV. Returns the number of data rows.
pub fn write_csv(d: &ListData, to: &Path) -> Result<usize, String> {
    std::fs::write(to, csv_text(d)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(d.rows.len())
}

/// Writes lists as one Excel file, each list a worksheet. Returns the number of data rows.
pub fn write_xlsx(lists: Vec<ListData>, to: &Path) -> Result<usize, String> {
    if lists.is_empty() {
        return Err("Keine Liste gewählt.".into());
    }
    let n = lists.iter().map(|d| d.rows.len()).sum();
    let sheets: Vec<kxcatalog::xlsx::Sheet> = lists
        .into_iter()
        .map(|d| {
            let mut rows = vec![d.headers];
            rows.extend(d.rows);
            kxcatalog::xlsx::Sheet { name: d.title, rows }
        })
        .collect();
    std::fs::write(to, kxcatalog::xlsx_write::write(&sheets)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(n)
}

pub(crate) fn csv_record(row: &[String]) -> String {
    row.iter().map(|c| kxcatalog::pricelist::csv_field(c)).collect::<Vec<_>>().join(";")
}
