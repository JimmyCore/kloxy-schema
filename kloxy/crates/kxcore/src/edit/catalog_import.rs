//! Katalog-Import aus Tabellen (Excel, CSV) und aus BMEcat/ETIM: Spaltenzuordnung, Vorschau, Übernahme. Gehört zu
//! `catalog_edit.rs` (Liste, Produkte, Export, Befehl `cat.edit`); alle öffentlichen Namen gibt `catalog_edit` weiter aus.

use crate::edit::catalog_edit::*;
use kxcatalog::etim::{self, EtimArticle, EtimMap};
use kxcatalog::import::{self, Field, ImportOptions, ImportPlan, Mapping, MappingMemory, RowOutcome, Table};
use kxcatalog::model::{Meta, Product, Status};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

// ------------------------------------------------------------------ Import aus Tabellen (Excel, CSV)

/// Bedeutung einer Spalte, die der Dialog anbietet: Schlüssel und Beschriftung.
#[derive(Serialize, Clone, Debug)]
pub struct Meaning {
    pub key: String,
    pub label: String,
}

/// Aggregattyp zur Auswahl.
#[derive(Serialize, Clone, Debug)]
pub struct TypeChoice {
    pub id: String,
    pub code: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Counts {
    pub new: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub skipped: usize,
}

/// Was mit einer Zeile (Tabelle) oder einem Artikel (BMEcat) geschehen würde.
#[derive(Serialize, Clone, Debug)]
pub struct PreviewRow {
    /// Zeile in der Datei (wie Excel sie zeigt), bei BMEcat die Nummer des Artikels
    pub row: usize,
    /// `neu`, `geändert`, `unverändert`, `übersprungen`
    pub outcome: String,
    pub title: String,
    pub detail: String,
}

/// Eingabe des Import-Assistenten.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ImportRequest {
    pub preview_id: Option<String>,
    pub file: String,
    /// Tabellenblatt (0-basiert)
    pub sheet: usize,
    /// Kopfzeile (0-basiert innerhalb des Blatts); leer = geraten
    pub header: Option<usize>,
    /// Spalte → Bedeutung (`hersteller`, `typ`, `aggregat`, `artikelnr`, `bezeichnung`, `gruppe`, `preis`, `lieferant`,
    /// `etim`, `datenblatt`, `bemerkung`, `param:<schlüssel>`, `skip`, leer = nach dem Spaltentitel); fehlt das ganze Feld,
    /// gilt die gemerkte Zuordnung dieser Kopfzeile, sonst werden die Titel gelesen
    pub columns: Option<BTreeMap<usize, String>>,
    /// AKS-Code für Zeilen ohne eigenen; leer = Elektroartikel ohne Aggregattyp
    pub default_code: String,
    /// Datum der Preisliste (`2026-12-05`); leer = Änderungsdatum der Datei
    pub price_date: String,
    /// Zeilen (wie in der Vorschau, `PreviewRow::row`), die nicht übernommen werden
    pub skip_rows: Vec<usize>,
    /// BMEcat: Aggregattyp (Kennung) der neuen Produkte; leer = ohne (Elektroartikel)
    pub type_id: String,
    /// BMEcat: neue Produkte gleich freigeben (sonst Entwurf)
    pub release: bool,
    /// BMEcat: die ETIM-Zuordnung der Firma anwenden (Anschlussbild und technische Daten)
    pub apply_map: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportPreview {
    pub preview_id: String,
    /// `tabelle` oder `bmecat`
    pub kind: String,
    pub file: String,
    pub sheets: Vec<String>,
    pub sheet: usize,
    pub header: usize,
    pub headers: Vec<String>,
    /// die ersten Datenzeilen, wie sie in der Datei stehen
    pub sample: Vec<Vec<String>>,
    /// Bedeutung je Spalte (gleich lang wie `headers`)
    pub columns: Vec<String>,
    pub meanings: Vec<Meaning>,
    pub types: Vec<TypeChoice>,
    pub default_code: String,
    /// Datum, das neue Preise bekommen
    pub price_date: String,
    /// die Spalten kommen aus der gemerkten Zuordnung dieser Kopfzeile
    pub remembered: bool,
    pub counts: Counts,
    pub rows: Vec<PreviewRow>,
    /// weitere Zeilen, die nicht in `rows` stehen
    pub rows_more: usize,
    /// BMEcat: Anzahl Artikel in der Datei
    pub articles: usize,
}

/// Ergebnis eines Imports.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ImportDone {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub skipped: usize,
    /// nicht gespeichert (Kennung, Grund)
    pub failed: Vec<(String, String)>,
    pub message: String,
}

const FIELD_KEYS: [(&str, Field); 13] = [
    ("hersteller", Field::Maker),
    ("typ", Field::Typ),
    ("aggregat", Field::AggregateCode),
    ("artikelnr", Field::ArticleNo),
    ("bezeichnung", Field::Name),
    ("gruppe", Field::Group),
    ("preis", Field::Price),
    ("lieferant", Field::Supplier),
    ("etim", Field::Etim),
    ("datenblatt", Field::Datasheet),
    ("gtin", Field::Gtin),
    ("herstellerbestellnummer", Field::OrderNumber),
    ("bemerkung", Field::Note),
];

fn field_key(f: Field) -> &'static str {
    FIELD_KEYS.iter().find(|(_, x)| *x == f).map(|(k, _)| *k).unwrap_or("")
}

fn meanings_of(cat: &dyn kxcatalog::repository::AggregateTypes) -> Vec<Meaning> {
    let mut v: Vec<Meaning> = vec![Meaning { key: String::new(), label: "nach Spaltentitel".into() }];
    v.extend(FIELD_KEYS.iter().map(|(k, f)| Meaning { key: (*k).into(), label: f.label().into() }));
    let mut seen = BTreeSet::new();
    for t in cat.types() {
        for p in &t.params {
            if seen.insert(p.key.clone()) {
                v.push(Meaning { key: format!("param:{}", p.key), label: if p.unit.is_empty() { format!("Datum: {}", p.label) } else { format!("Datum: {} ({})", p.label, p.unit) } });
            }
        }
    }
    v.push(Meaning { key: "skip".into(), label: "ignorieren".into() });
    v
}

fn type_choices(cat: &dyn kxcatalog::repository::AggregateTypes) -> Vec<TypeChoice> {
    let mut v: Vec<TypeChoice> = cat.types().iter().filter(|t| t.meta.status != Status::Deprecated).map(|t| TypeChoice { id: t.meta.id.clone(), code: t.code.clone(), name: t.name.clone() }).collect();
    v.sort_by(|a, b| (a.code.as_str(), a.id.as_str()).cmp(&(b.code.as_str(), b.id.as_str())));
    v
}

fn mapping_from(columns: &BTreeMap<usize, String>) -> Mapping {
    let mut m = Mapping::default();
    for (i, k) in columns {
        let k = k.trim();
        if let Some((_, f)) = FIELD_KEYS.iter().find(|(key, _)| *key == k) {
            // die erste Spalte einer Art gilt
            if !m.fields.values().any(|v| v == f) {
                m.fields.insert(*i, *f);
            }
        } else if k == "skip" {
            m.skip.insert(*i);
        } else if let Some(p) = k.strip_prefix("param:") {
            m.params.insert(*i, p.to_string());
        }
    }
    m
}

fn columns_of(m: &Mapping, n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            if let Some(f) = m.fields.get(&i) {
                field_key(*f).to_string()
            } else if m.skip.contains(&i) {
                "skip".into()
            } else if let Some(p) = m.params.get(&i) {
                format!("param:{p}")
            } else {
                String::new()
            }
        })
        .collect()
}

const MAX_ROWS: usize = 300;

fn is_bmecat(file: &str, bytes: &[u8]) -> bool {
    let l = file.to_lowercase();
    l.ends_with(".xml") || l.ends_with(".bmecat") || bytes.iter().find(|b| !(b.is_ascii_whitespace() || **b >= 0x80)) == Some(&b'<')
}

fn read_file(file: &str) -> Result<(String, Vec<u8>), String> {
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| file.to_string());
    let bytes = std::fs::read(file).map_err(|e| format!("Datei „{file}“ nicht lesbar: {e}"))?;
    Ok((name, bytes))
}

fn outcome_row(o: &RowOutcome) -> PreviewRow {
    match o {
        RowOutcome::New { row, product } => PreviewRow {
            row: *row,
            outcome: "neu".into(),
            title: format!("{} {}", product.maker, product.typ).trim().to_string(),
            detail: [product.aggregate_type.clone(), product.name.clone(), product.price.map(|p| format!("{p:.2}")).unwrap_or_default()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
        },
        RowOutcome::Changed { row, product, fields } => {
            PreviewRow { row: *row, outcome: "geändert".into(), title: format!("{} {}", product.maker, product.typ).trim().to_string(), detail: fields.join(", ") }
        }
        RowOutcome::Unchanged { row, id } => PreviewRow { row: *row, outcome: "unverändert".into(), title: id.clone(), detail: String::new() },
        RowOutcome::Skipped { row, reason } => PreviewRow { row: *row, outcome: "übersprungen".into(), title: format!("Zeile {row}"), detail: reason.clone() },
    }
}

fn counts_of(plan: &ImportPlan) -> Counts {
    let (new, changed, unchanged, skipped) = plan.counts();
    Counts { new, changed, unchanged, skipped }
}

/// Tabelle und Plan zu einer Anfrage (Tabellenblatt, Kopfzeile, Spaltenzuordnung).
struct Prepared {
    sheets: Vec<String>,
    sheet: usize,
    header: usize,
    table: Table,
    mapping: Mapping,
    plan: ImportPlan,
    remembered: bool,
    price_date: String,
}

/// `2026-12-05` aus der Änderungszeit der Datei (Stand der Preisliste), sonst heute.
pub(crate) fn file_date(file: &str) -> String {
    let t = std::fs::metadata(file).and_then(|m| m.modified()).unwrap_or_else(|_| std::time::SystemTime::now());
    let days = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
    // Tage seit 1970 → Datum (Howard Hinnant, civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn prepare_table(cat: &dyn kxcatalog::repository::CatalogView, memory: &MappingMemory, path: &str, file: &str, bytes: &[u8], req: &ImportRequest) -> Result<Prepared, String> {
    let sheets = import::read_sheets(file, bytes)?;
    if sheets.is_empty() {
        return Err("Die Datei enthält kein Tabellenblatt.".into());
    }
    let sheet = req.sheet.min(sheets.len() - 1);
    let mut rows = sheets[sheet].rows.clone();
    // Textdateien: der Schutz-Apostroph des eigenen Exports (`'-K1`) gehört nicht in die Daten
    let is_xlsx = file.to_lowercase().ends_with(".xlsx") || file.to_lowercase().ends_with(".xlsm") || bytes.starts_with(b"PK\x03\x04");
    if !is_xlsx {
        for r in rows.iter_mut() {
            for c in r.iter_mut() {
                *c = kxcatalog::pricelist::unguard_cell(c);
            }
        }
    }
    let header = req.header.unwrap_or_else(|| import::guess_header(&rows));
    let table = Table::from_rows(rows, header);
    let (mapping, remembered) = match (&req.columns, memory.for_source(path, &table.headers)) {
        (Some(c), _) => (mapping_from(c), false),
        (None, Some(c)) => (mapping_from(c), true),
        (None, None) => (import::auto_mapping(&table.headers), false),
    };
    let code = Some(req.default_code.trim().to_string()).filter(|c| !c.is_empty());
    let price_date = Some(req.price_date.trim().to_string()).filter(|d| !d.is_empty()).unwrap_or_else(|| file_date(path));
    let plan = import::plan(cat, &table, &ImportOptions { mapping: mapping.clone(), default_code: code, price_date: Some(price_date.clone()) });
    Ok(Prepared { sheets: sheets.iter().map(|s| s.name.clone()).collect(), sheet, header, table, mapping, plan, remembered, price_date })
}

/// Ein Produkt aus BMEcat und was damit geschieht.
#[derive(Serialize)]
struct BmeItem {
    product: Product,
    /// Stand, von dem das Speichern ausgeht (`None` = neu)
    expected: Option<u32>,
    changed: bool,
}

/// BMEcat-Artikel → Produkte: neue (Entwurf oder freigegeben), bei vorhandenen wird ergänzt, was fehlt (ETIM-Klasse,
/// Merkmale, Artikelnummer, per Zuordnung Anschlussbild und Daten); was jemand eingetragen hat, bleibt.
fn bme_items(cat: &dyn kxcatalog::repository::Articles, articles: &[EtimArticle], type_id: &str, map: &EtimMap, release: bool, price_date: &str) -> Result<Vec<BmeItem>, String> {
    use kxcatalog::identity::{ArticleKey, Resolution};
    let mut v = Vec::new();
    let mut ids = BTreeSet::new();
    let mut keys = kxcatalog::identity::ImportKeys::default();
    for a in articles {
        let id = import::product_id(&a.maker, &a.typ);
        let key = ArticleKey { maker: a.maker.clone(), gtin: a.gtin.clone(), order_number: a.order_number.clone() };
        if key.maker.trim().is_empty() && !key.order_number.trim().is_empty() {
            return Err(format!("Hersteller zur Bestellnummer {} fehlt.", key.order_number));
        }
        let current = match cat.resolve_article("", &key) {
            Resolution::Found(p) => Some(p),
            Resolution::Missing => {
                let candidate = cat.product(&id);
                if candidate.is_some_and(|p| !key.is_empty() && !p.article_key().is_empty() || !p.typ.eq_ignore_ascii_case(&a.typ) || !p.maker.eq_ignore_ascii_case(&a.maker)) {
                    return Err(format!("Widersprüchlicher Artikelschlüssel für {}", a.typ));
                }
                candidate
            }
            _ => return Err(format!("Artikelschlüssel für {} ist nicht eindeutig.", a.typ)),
        };
        let (mut p, expected) = match current {
            Some(p) => (p.clone(), Some(p.meta.version)),
            None => {
                let mut meta = Meta::new(&id);
                if release {
                    meta.status = Status::Released;
                }
                (
                    Product {
                        meta,
                        maker: a.maker.clone(),
                        typ: a.typ.clone(),
                        aggregate_type: type_id.to_string(),
                        article_no: a.pid.clone(),
                        supplier: String::new(),
                        price: None,
                        etim: String::new(),
                        datasheet: String::new(),
                        data: BTreeMap::new(),
                        connection: None,
                        features: Vec::new(),
                        ..Default::default()
                    },
                    None,
                )
            }
        };
        if !ids.insert(p.meta.id.clone()) || keys.record(&key, v.len() + 1).is_err() {
            return Err(format!("Doppelter Artikelschlüssel für {}.", a.typ));
        }
        let before = p.clone();
        if p.gtin.is_empty() {
            p.gtin.clone_from(&a.gtin);
        }
        if p.order_number.is_empty() {
            p.order_number.clone_from(&a.order_number);
        }
        if p.etim.is_empty() {
            p.etim = a.class.clone();
        }
        if p.features.is_empty() {
            p.features = a.features.clone();
        }
        if p.article_no.is_empty() {
            p.article_no = a.pid.clone();
        }
        if p.name.is_empty() {
            p.name = a.name.clone();
        }
        // ein Preis in der Datei ist der aktuelle (mit dem Datum der Datei)
        if let Some(np) = a.price {
            if p.price.map(|o| (o - np).abs() > 1e-9).unwrap_or(true) {
                p.price = Some(np);
                p.price_date = price_date.to_string();
            }
        }
        p.fill_from_etim(map);
        let changed = expected.is_none() || p != before;
        v.push(BmeItem { product: p, expected, changed });
    }
    Ok(v)
}

/// The dialog sends back the plan it saw. Recompute it before the first write so a
/// changed file, mapping or product version cannot silently change the accepted rows.
fn preview_id(bytes: &[u8], plan: &impl Serialize) -> Result<String, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut state = DefaultHasher::new();
    bytes.hash(&mut state);
    serde_json::to_vec(plan).map_err(|e| e.to_string())?.hash(&mut state);
    Ok(format!("{:016x}", state.finish()))
}

fn check_preview(req: &ImportRequest, bytes: &[u8], plan: &impl Serialize) -> Result<(), String> {
    if let Some(expected) = &req.preview_id {
        if *expected != preview_id(bytes, plan)? {
            return Err("Die Datei oder der Katalog hat sich geändert. Bitte die Vorschau aktualisieren.".into());
        }
    }
    Ok(())
}

fn bme_map(root: &Path, req: &ImportRequest) -> EtimMap {
    if req.apply_map {
        EtimMap::load(root)
    } else {
        EtimMap::default()
    }
}

/// Liest die Datei und sagt, was ein Import täte. Schreibt nichts. Tabellen (Excel, CSV): Blätter, Kopfzeile, Spalten mit
/// ihrer Bedeutung (nach Titel geraten, vom Dialog änderbar) und je Zeile neu / geändert / unverändert / übersprungen.
/// BMEcat (XML): die Artikel und was daraus würde.
pub fn import_preview(dir: Option<&Path>, req: &ImportRequest) -> Result<ImportPreview, String> {
    let root = dir_or_default(dir);
    preview_from(&kxcatalog::store::company(&root), &root, req)
}

fn preview_from(cat: &dyn kxcatalog::repository::CatalogView, root: &Path, req: &ImportRequest) -> Result<ImportPreview, String> {
    let (name, bytes) = read_file(&req.file)?;
    let (meanings, types) = (meanings_of(cat), type_choices(cat));
    if is_bmecat(&name, &bytes) {
        let articles = etim::parse_bmecat(&String::from_utf8_lossy(&bytes))?;
        let type_id = req.type_id.trim().to_string();
        if !type_id.is_empty() && cat.aggregate_type(&type_id).is_none() {
            return Err(format!("Aggregattyp „{type_id}“ gibt es im Katalog nicht."));
        }
        let price_date = Some(req.price_date.trim().to_string()).filter(|d| !d.is_empty()).unwrap_or_else(|| file_date(&req.file));
        let items = bme_items(cat, &articles, &type_id, &bme_map(root, req), req.release, &price_date)?;
        let mut counts = Counts::default();
        let rows: Vec<PreviewRow> = items
            .iter()
            .zip(articles.iter())
            .enumerate()
            .map(|(n, (it, a))| {
                let outcome = match (it.expected, it.changed) {
                    (None, _) => {
                        counts.new += 1;
                        "neu"
                    }
                    (Some(_), true) => {
                        counts.changed += 1;
                        "geändert"
                    }
                    (Some(_), false) => {
                        counts.unchanged += 1;
                        "unverändert"
                    }
                };
                PreviewRow {
                    row: n + 1,
                    outcome: outcome.into(),
                    title: format!("{} {}", a.maker, a.typ),
                    detail: format!("{}, {} Merkmale", if a.class.is_empty() { "ohne ETIM-Klasse" } else { &a.class }, a.features.len()),
                }
            })
            .collect();
        let more = rows.len().saturating_sub(MAX_ROWS);
        return Ok(ImportPreview {
            preview_id: preview_id(&bytes, &items)?,
            kind: "bmecat".into(),
            file: name,
            sheets: vec![],
            sheet: 0,
            header: 0,
            headers: vec![],
            sample: vec![],
            columns: vec![],
            meanings,
            types,
            default_code: String::new(),
            price_date,
            remembered: false,
            counts,
            rows: rows.into_iter().take(MAX_ROWS).collect(),
            rows_more: more,
            articles: articles.len(),
        });
    }
    let p = prepare_table(cat, &MappingMemory::load(root), &req.file, &name, &bytes, req)?;
    let rows: Vec<PreviewRow> = p.plan.outcomes.iter().map(outcome_row).collect();
    let more = rows.len().saturating_sub(MAX_ROWS);
    let n = p.table.headers.len();
    Ok(ImportPreview {
        preview_id: preview_id(&bytes, &p.plan)?,
        kind: "tabelle".into(),
        file: name,
        sheets: p.sheets,
        sheet: p.sheet,
        header: p.header,
        columns: columns_of(&p.mapping, n),
        headers: p.table.headers.clone(),
        sample: p.table.rows.iter().take(5).cloned().collect(),
        meanings,
        types,
        default_code: req.default_code.clone(),
        price_date: p.price_date.clone(),
        remembered: p.remembered,
        counts: counts_of(&p.plan),
        rows: rows.into_iter().take(MAX_ROWS).collect(),
        rows_more: more,
        articles: 0,
    })
}

/// Führt den Import aus: neue und geänderte Produkte werden gespeichert (leere Zellen löschen nie etwas).
pub fn import_apply(dir: Option<&Path>, req: &ImportRequest) -> Result<ImportDone, String> {
    let root = dir_or_default(dir);
    apply_to(&mut kxcatalog::store::company(&root), &root, req)
}

fn apply_to(cat: &mut dyn kxcatalog::repository::CatalogEditor, root: &Path, req: &ImportRequest) -> Result<ImportDone, String> {
    let (name, bytes) = read_file(&req.file)?;
    let who = author();
    let mut done = ImportDone::default();
    if is_bmecat(&name, &bytes) {
        let articles = etim::parse_bmecat(&String::from_utf8_lossy(&bytes))?;
        let type_id = req.type_id.trim();
        if !type_id.is_empty() && cat.aggregate_type(type_id).is_none() {
            return Err(format!("Aggregattyp „{type_id}“ gibt es im Katalog nicht."));
        }
        let price_date = Some(req.price_date.trim().to_string()).filter(|d| !d.is_empty()).unwrap_or_else(|| file_date(&req.file));
        let items = bme_items(cat, &articles, type_id, &bme_map(root, req), req.release, &price_date)?;
        check_preview(req, &bytes, &items)?;
        for (n, it) in items.into_iter().enumerate() {
            if req.skip_rows.contains(&(n + 1)) {
                done.skipped += 1;
                continue;
            }
            if !it.changed {
                done.unchanged += 1;
                continue;
            }
            let id = it.product.meta.id.clone();
            match cat.save_product(it.product, it.expected, &who, &format!("BMEcat {name}")) {
                Ok(_) if it.expected.is_some() => done.updated += 1,
                Ok(_) => done.added += 1,
                Err(e) => done.failed.push((id, e.to_string())),
            }
        }
        done.message = format!(
            "BMEcat {name}: {} neue Produkte, {} ergänzt, {} unverändert{}.",
            done.added,
            done.updated,
            done.unchanged,
            if done.failed.is_empty() { String::new() } else { format!(", {} nicht gespeichert", done.failed.len()) }
        );
        return Ok(done);
    }
    let mut p = prepare_table(cat, &MappingMemory::load(root), &req.file, &name, &bytes, req)?;
    check_preview(req, &bytes, &p.plan)?;
    // Only apply the checked rows.
    let off = |o: &RowOutcome| {
        let row = match o {
            RowOutcome::New { row, .. } | RowOutcome::Changed { row, .. } | RowOutcome::Unchanged { row, .. } | RowOutcome::Skipped { row, .. } => *row,
        };
        req.skip_rows.contains(&row) && matches!(o, RowOutcome::New { .. } | RowOutcome::Changed { .. })
    };
    let unchecked = p.plan.outcomes.iter().filter(|o| off(o)).count();
    p.plan.outcomes.retain(|o| !off(o));
    let c = counts_of(&p.plan);
    let r = import::apply(cat, &p.plan, &who, &name);
    // die Zuordnung von Hand gilt beim nächsten Mal für dieselbe Kopfzeile
    if let Some(cols) = &req.columns {
        let cols: BTreeMap<usize, String> = cols.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (*k, v.trim().to_string())).collect();
        if !cols.is_empty() {
            let _ = MappingMemory::remember_source(root, &req.file, &p.table.headers, cols);
        }
    }
    done.added = r.added;
    done.updated = r.updated;
    done.failed = r.failed;
    done.unchanged = c.unchanged;
    done.skipped = c.skipped + unchecked;
    done.message = format!(
        "{name}: {} neue Produkte, {} geändert, {} unverändert, {} übersprungen{}.",
        done.added,
        done.updated,
        done.unchanged,
        done.skipped,
        if done.failed.is_empty() { String::new() } else { format!(", {} nicht gespeichert", done.failed.len()) }
    );
    Ok(done)
}
