//! Katalog-Import aus Tabellen (Excel, CSV) und aus BMEcat/ETIM: Spaltenzuordnung, Vorschau, Übernahme. Gehört zu
//! `catalog_edit.rs` (Liste, Produkte, Export, Befehl `cat.edit`); alle öffentlichen Namen gibt `catalog_edit` weiter aus.

use crate::edit::catalog_edit::*;
use mscatalog::etim::{self, EtimArticle, EtimMap};
use mscatalog::import::{self, Field, ImportOptions, ImportPlan, Mapping, RowOutcome, Table};
use mscatalog::model::{Meta, Product, Status};
use mscatalog::Catalog;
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
    pub file: String,
    /// Tabellenblatt (0-basiert)
    pub sheet: usize,
    /// Kopfzeile (0-basiert innerhalb des Blatts); leer = geraten
    pub header: Option<usize>,
    /// Spalte → Bedeutung (`hersteller`, `typ`, `aggregat`, `artikelnr`, `preis`, `lieferant`, `etim`, `datenblatt`,
    /// `param:<schlüssel>`, `skip`, leer = nach dem Spaltentitel); fehlt das ganze Feld, werden die Titel gelesen
    pub columns: Option<BTreeMap<usize, String>>,
    /// AKS-Code für Zeilen ohne eigenen
    pub default_code: String,
    /// BMEcat: Aggregattyp (Kennung) der neuen Produkte
    pub type_id: String,
    /// BMEcat: neue Produkte gleich freigeben (sonst Entwurf)
    pub release: bool,
    /// BMEcat: die ETIM-Zuordnung der Firma anwenden (Anschlussbild und technische Daten)
    pub apply_map: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportPreview {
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

const FIELD_KEYS: [(&str, Field); 8] = [
    ("hersteller", Field::Maker),
    ("typ", Field::Typ),
    ("aggregat", Field::AggregateCode),
    ("artikelnr", Field::ArticleNo),
    ("preis", Field::Price),
    ("lieferant", Field::Supplier),
    ("etim", Field::Etim),
    ("datenblatt", Field::Datasheet),
];

fn field_key(f: Field) -> &'static str {
    FIELD_KEYS.iter().find(|(_, x)| *x == f).map(|(k, _)| *k).unwrap_or("")
}

fn meanings_of(cat: &Catalog) -> Vec<Meaning> {
    let mut v: Vec<Meaning> = vec![Meaning { key: String::new(), label: "nach Spaltentitel".into() }];
    v.extend(FIELD_KEYS.iter().map(|(k, f)| Meaning { key: (*k).into(), label: f.label().into() }));
    let mut seen = BTreeSet::new();
    for t in &cat.types {
        for p in &t.params {
            if seen.insert(p.key.clone()) {
                v.push(Meaning { key: format!("param:{}", p.key), label: if p.unit.is_empty() { format!("Datum: {}", p.label) } else { format!("Datum: {} ({})", p.label, p.unit) } });
            }
        }
    }
    v.push(Meaning { key: "skip".into(), label: "ignorieren".into() });
    v
}

fn type_choices(cat: &Catalog) -> Vec<TypeChoice> {
    let mut v: Vec<TypeChoice> = cat.types.iter().filter(|t| t.meta.status != Status::Deprecated).map(|t| TypeChoice { id: t.meta.id.clone(), code: t.code.clone(), name: t.name.clone() }).collect();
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
            title: format!("{} {}", product.maker, product.typ),
            detail: format!("{}{}", product.aggregate_type, product.price.map(|p| format!(", {p:.2}")).unwrap_or_default()),
        },
        RowOutcome::Changed { row, product, fields } => PreviewRow { row: *row, outcome: "geändert".into(), title: format!("{} {}", product.maker, product.typ), detail: fields.join(", ") },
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
}

fn prepare_table(cat: &Catalog, file: &str, bytes: &[u8], req: &ImportRequest) -> Result<Prepared, String> {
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
                *c = msformat::pricelist::unguard_cell(c);
            }
        }
    }
    let header = req.header.unwrap_or_else(|| import::guess_header(&rows));
    let table = Table::from_rows(rows, header);
    let mapping = match &req.columns {
        Some(c) => mapping_from(c),
        None => import::auto_mapping(&table.headers),
    };
    let code = Some(req.default_code.trim().to_string()).filter(|c| !c.is_empty());
    let plan = import::plan(cat, &table, &ImportOptions { mapping: mapping.clone(), default_code: code });
    Ok(Prepared { sheets: sheets.iter().map(|s| s.name.clone()).collect(), sheet, header, table, mapping, plan })
}

/// Ein Produkt aus BMEcat und was damit geschieht.
struct BmeItem {
    product: Product,
    /// Stand, von dem das Speichern ausgeht (`None` = neu)
    expected: Option<u32>,
    changed: bool,
}

/// BMEcat-Artikel → Produkte: neue (Entwurf oder freigegeben), bei vorhandenen wird ergänzt, was fehlt (ETIM-Klasse,
/// Merkmale, Artikelnummer, per Zuordnung Anschlussbild und Daten); was jemand eingetragen hat, bleibt.
fn bme_items(cat: &Catalog, articles: &[EtimArticle], type_id: &str, map: &EtimMap, release: bool) -> Vec<BmeItem> {
    let mut v = Vec::new();
    for a in articles {
        let id = import::product_id(&a.maker, &a.typ);
        let (mut p, expected) = match cat.product(&id) {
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
                    },
                    None,
                )
            }
        };
        let before = p.clone();
        if p.etim.is_empty() {
            p.etim = a.class.clone();
        }
        if p.features.is_empty() {
            p.features = a.features.clone();
        }
        if p.article_no.is_empty() {
            p.article_no = a.pid.clone();
        }
        p.fill_from_etim(map);
        let changed = expected.is_none() || p != before;
        v.push(BmeItem { product: p, expected, changed });
    }
    v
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
    let cat = Catalog::open(&root);
    let (name, bytes) = read_file(&req.file)?;
    let (meanings, types) = (meanings_of(&cat), type_choices(&cat));
    if is_bmecat(&name, &bytes) {
        let articles = etim::parse_bmecat(&String::from_utf8_lossy(&bytes))?;
        let type_id = if req.type_id.is_empty() { types.first().map(|t| t.id.clone()).unwrap_or_default() } else { req.type_id.clone() };
        if cat.aggregate_type(&type_id).is_none() {
            return Err("Für den Import einen Aggregattyp wählen (der Katalog hat keinen passenden).".into());
        }
        let items = bme_items(&cat, &articles, &type_id, &bme_map(&root, req), req.release);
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
            counts,
            rows: rows.into_iter().take(MAX_ROWS).collect(),
            rows_more: more,
            articles: articles.len(),
        });
    }
    let p = prepare_table(&cat, &name, &bytes, req)?;
    let rows: Vec<PreviewRow> = p.plan.outcomes.iter().map(outcome_row).collect();
    let more = rows.len().saturating_sub(MAX_ROWS);
    let n = p.table.headers.len();
    Ok(ImportPreview {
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
        counts: counts_of(&p.plan),
        rows: rows.into_iter().take(MAX_ROWS).collect(),
        rows_more: more,
        articles: 0,
    })
}

/// Führt den Import aus: neue und geänderte Produkte werden gespeichert (leere Zellen löschen nie etwas).
pub fn import_apply(dir: Option<&Path>, req: &ImportRequest) -> Result<ImportDone, String> {
    let root = dir_or_default(dir);
    let mut cat = Catalog::open(&root);
    let (name, bytes) = read_file(&req.file)?;
    let who = author();
    let mut done = ImportDone::default();
    if is_bmecat(&name, &bytes) {
        let articles = etim::parse_bmecat(&String::from_utf8_lossy(&bytes))?;
        if cat.aggregate_type(&req.type_id).is_none() {
            return Err("Für den Import einen Aggregattyp wählen.".into());
        }
        let items = bme_items(&cat, &articles, &req.type_id, &bme_map(&root, req), req.release);
        for it in items {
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
    let p = prepare_table(&cat, &name, &bytes, req)?;
    let c = counts_of(&p.plan);
    let r = import::apply(&mut cat, &p.plan, &who, &name);
    done.added = r.added;
    done.updated = r.updated;
    done.failed = r.failed;
    done.unchanged = c.unchanged;
    done.skipped = c.skipped;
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
