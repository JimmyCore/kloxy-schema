//! Export of the products as CSV.

use super::access::dir_or_default;
use super::list::list;
use kxcatalog::Catalog;
use std::path::Path;

/// Writes the products (filtered by search and type) as CSV for Excel (semicolon, UTF-8 with BOM). The column titles
/// are the ones the import recognises: the file can be read in again after editing (changing only what changed).
/// Returns the number of rows.
pub fn export_csv(dir: Option<&Path>, file: &Path, query: &str, type_id: Option<&str>, include_deprecated: bool) -> Result<usize, String> {
    let root = dir_or_default(dir);
    let cat = Catalog::open(&root);
    let l = list(Some(&root), query, type_id, include_deprecated);
    // technical data: one column per parameter (title = label of the first type that has it)
    let mut params: Vec<(String, String)> = Vec::new();
    for t in &cat.types {
        for p in &t.params {
            if !params.iter().any(|(k, _)| *k == p.key) {
                params.push((p.key.clone(), p.label.clone()));
            }
        }
    }
    let mut text = String::from("\u{feff}");
    let mut head: Vec<String> = ["Hersteller", "Typ", "Aggregat", "Artikel-Nr.", "Lieferant", "Preis", "ETIM-Klasse", "Datenblatt", "Status", "Stand"].iter().map(|s| s.to_string()).collect();
    head.extend(params.iter().map(|(_, l)| l.clone()));
    text.push_str(&head.iter().map(|c| kxcatalog::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
    text.push('\n');
    for p in &l.products {
        let code = cat.aggregate_type(&p.aggregate_type).map(|t| t.code.clone()).unwrap_or_default();
        let mut cells = vec![
            p.maker.clone(),
            p.typ.clone(),
            code,
            p.article_no.clone(),
            p.supplier.clone(),
            p.price.map(|v| format!("{v:.2}")).unwrap_or_default(),
            p.etim.clone(),
            p.datasheet.clone(),
            p.status.label().to_string(),
            p.version.to_string(),
        ];
        cells.extend(params.iter().map(|(k, _)| p.data.get(k).cloned().unwrap_or_default()));
        text.push_str(&cells.iter().map(|c| kxcatalog::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
        text.push('\n');
    }
    if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", parent.display()))?;
    }
    std::fs::write(file, text).map_err(|e| format!("Datei {} nicht schreibbar: {e}", file.display()))?;
    Ok(l.products.len())
}
