//! The article master as AI tools. The same functions as the
//! tab "Artikel" (`crate::articles`); only input and answer are here.
//!
//! - `search_article_master`: search articles of the catalog and the article data by words (read only).
//! - `add_article`, `edit_article`: create and change fields; an article of the article data is taken into the catalog
//!   in the process, like a double click in the table.
//! - `delete_articles`: delete; articles used in the open project are marked discontinued.
//! - `take_project_articles`: take the project's types the catalog does not know as articles.
//! - `export_articles`: output as Excel, CSV or BMEcat, never overwrites.
//! - `preview_price_list`, `import_price_list`: read a price list (Excel, CSV, BMEcat) like the import assistant:
//!   first look (columns with example values, what would happen per row), then take over with the column mapping.
//!
//! The catalog is not a sheet change: everything except the search writes at once (no proposal to accept).

use crate::articles::ArtSources;
use crate::catalog_edit::{self as ce, ImportPreview, ImportRequest};
use crate::workspace::{Document, Workspace};
use kxdocs::articles::{self as art, ArtField, ArtOrigin, ArticleItem};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Input of `search_article_master`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct SearchArticles {
    /// z. B. 'Siemens 3RT', 'Schütz', 'Belimo NV24'
    #[serde(default)]
    pub query: String,
}

/// Input of `add_article`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddArticle {
    /// Hersteller
    #[serde(default)]
    pub maker: String,
    /// Typ (mit dem Hersteller eindeutig)
    pub typ: String,
    /// Felder und neue Werte: maker, typ, article_no, name (Bezeichnung), group (Artikelgruppe), price (Zahl; setzt den Preisstand auf heute), price_date, supplier, etim, note, status (entwurf, freigegeben, abgekündigt)
    #[serde(default)]
    pub set: Map<String, Value>,
}

/// Input of `edit_article`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct EditArticle {
    /// 'id' aus search_article_master, sonst der Typ
    pub id: String,
    /// Felder und neue Werte: maker, typ, article_no, name (Bezeichnung), group (Artikelgruppe), price (Zahl; setzt den Preisstand auf heute), price_date, supplier, etim, note, status (entwurf, freigegeben, abgekündigt)
    pub set: Map<String, Value>,
}

/// Input of `delete_articles`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DeleteArticles {
    /// 'id' aus search_article_master
    #[schemars(length(min = 1))]
    pub ids: Vec<String>,
}

/// Input of `export_articles`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ExportArticles {
    /// ganzer Pfad der neuen Datei
    pub to: String,
    /// Kennungen; ohne Angabe alle
    #[serde(default)]
    pub ids: Vec<String>,
}

/// Input of `preview_price_list` and `import_price_list` (the same, so that the preview shows exactly what is taken over).
#[derive(Deserialize, JsonSchema)]
pub(crate) struct PriceList {
    /// ganzer Pfad der Preisliste
    pub file: String,
    /// Tabellenblatt, 0 = erstes
    #[serde(default)]
    pub sheet: Option<usize>,
    /// Zeile mit den Spaltentiteln (0-basiert im Blatt); fehlt = geraten
    #[serde(default)]
    pub header_row: Option<usize>,
    /// Spaltennummer ('col') → Bedeutung ('key' aus meanings, z. B. hersteller, typ, artikelnr, bezeichnung, preis, lieferant, skip). Fehlt = gemerkte oder nach Titel geratene Zuordnung
    #[serde(default)]
    pub columns: Option<BTreeMap<String, String>>,
    /// Stand der Preise, z. B. 2027-01-15; fehlt = Datum der Datei
    #[serde(default)]
    pub price_date: String,
    /// Aggregattyp (AKS-Code) für Zeilen ohne eigenen; meist leer
    #[serde(default)]
    pub default_code: String,
    /// Zeilen ('row' der Vorschau), die nicht übernommen werden
    #[serde(default)]
    pub skip_rows: Vec<usize>,
}

/// at most this many hits the search returns
const MAX_HITS: usize = 40;

/// this many rows of the price list the preview shows
const MAX_PREVIEW: usize = 30;

fn row(a: &ArticleItem) -> Value {
    let origin = match a.origin {
        ArtOrigin::Katalog => "katalog",
        ArtOrigin::Artikeldaten => "artikeldaten",
    };
    json!({
        "id": a.id, "origin": origin, "maker": a.maker, "typ": a.typ, "article_no": a.article_no, "name": a.name,
        "group": a.group, "price": a.price, "price_date": a.price_date, "supplier": a.supplier, "etim": a.etim,
        "note": a.note, "status": a.status.label(), "aggregate": a.aggregate
    })
}

/// The article for an id of the catalog, else for a type (unique).
fn find(items: &[ArticleItem], key: &str) -> Result<ArticleItem, String> {
    if let Some(a) = items.iter().find(|a| a.origin == ArtOrigin::Katalog && a.id.eq_ignore_ascii_case(key)) {
        return Ok(a.clone());
    }
    let by_typ: Vec<&ArticleItem> = items.iter().filter(|a| a.typ.trim().eq_ignore_ascii_case(key)).collect();
    match by_typ.as_slice() {
        [a] => Ok((*a).clone()),
        [] => Err(format!("Artikel „{key}“ gibt es nicht. Suche ihn mit search_article_master.")),
        many => Err(format!("„{key}“ ist mehrdeutig ({}). Nimm die Kennung 'id' aus search_article_master.", many.iter().map(|a| format!("{} {}", a.maker, a.id)).collect::<Vec<_>>().join(", "))),
    }
}

/// Fields from `set` ({"price": 12.5, "name": "…"}) in the order of the input.
fn fields_of(set: &Map<String, Value>) -> Result<Vec<(ArtField, String)>, String> {
    set.iter()
        .map(|(k, v)| {
            let f: ArtField =
                serde_json::from_value(json!(k)).map_err(|_| format!("Feld „{k}“ gibt es nicht: maker, typ, article_no, name, group, price, price_date, supplier, etim, note, status."))?;
            let v = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            Ok((f, v))
        })
        .collect()
}

/// Sets the fields one after the other; returns the article afterwards (in the catalog).
fn apply(src: &ArtSources, mut a: ArticleItem, fields: &[(ArtField, String)]) -> Result<ArticleItem, String> {
    for (f, v) in fields {
        a = art::article_set(&src.paths(), a.origin, &a.id, a.version, *f, v)?;
    }
    Ok(a)
}

/// The request to the import from the input: file (whole path), sheet, header row, columns, date, skipped rows.
fn price_request(a: &PriceList) -> Result<ImportRequest, String> {
    let file = a.file.trim();
    if !Path::new(file).is_absolute() {
        return Err("Parameter 'file': ganzer Pfad der Preisliste (.xlsx, .csv oder BMEcat .xml).".into());
    }
    let columns = match &a.columns {
        None => None,
        Some(o) => {
            let mut m = BTreeMap::new();
            for (k, v) in o {
                let i: usize = k.trim().parse().map_err(|_| format!("Parameter 'columns': Schlüssel „{k}“ ist keine Spaltennummer ('col' aus preview_price_list)."))?;
                m.insert(i, v.trim().to_string());
            }
            Some(m)
        }
    };
    Ok(ImportRequest {
        file: file.to_string(),
        sheet: a.sheet.unwrap_or(0),
        header: a.header_row,
        columns,
        default_code: a.default_code.trim().to_string(),
        price_date: a.price_date.trim().to_string(),
        skip_rows: a.skip_rows.clone(),
        ..Default::default()
    })
}

/// Unknown meanings in `columns` are an error (the import would silently skip them).
fn check_columns(req: &ImportRequest, p: &ImportPreview) -> Result<(), String> {
    let Some(cols) = &req.columns else { return Ok(()) };
    for (i, k) in cols {
        if p.kind == "tabelle" && *i >= p.headers.len() {
            return Err(format!("Spalte {i} gibt es nicht: die Tabelle hat {} Spalten (0 bis {}).", p.headers.len(), p.headers.len().saturating_sub(1)));
        }
        if !k.is_empty() && !p.meanings.iter().any(|m| m.key == *k) {
            return Err(format!("Bedeutung „{k}“ gibt es nicht: {}.", p.meanings.iter().filter(|m| !m.key.is_empty()).map(|m| m.key.as_str()).collect::<Vec<_>>().join(", ")));
        }
    }
    Ok(())
}

/// The preview in short form for the model: columns with meaning and example values, count, the first rows.
fn preview_json(p: &ImportPreview) -> Value {
    let columns: Vec<Value> = p
        .headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let sample: Vec<&str> = p.sample.iter().filter_map(|r| r.get(i)).map(String::as_str).filter(|c| !c.trim().is_empty()).take(3).collect();
            json!({ "col": i, "title": h, "meaning": p.columns.get(i).cloned().unwrap_or_default(), "sample": sample })
        })
        .collect();
    let rows: Vec<Value> = p.rows.iter().take(MAX_PREVIEW).map(|r| json!({ "row": r.row, "outcome": r.outcome, "title": r.title, "detail": r.detail })).collect();
    let more = p.rows.len().saturating_sub(MAX_PREVIEW) + p.rows_more;
    json!({
        "kind": p.kind, "file": p.file, "sheets": p.sheets, "sheet": p.sheet, "header_row": p.header, "columns": columns,
        "remembered": p.remembered, "meanings": p.meanings.iter().filter(|m| !m.key.is_empty()).map(|m| json!({ "key": m.key, "label": m.label })).collect::<Vec<_>>(),
        "price_date": p.price_date, "counts": p.counts, "rows": rows, "rows_more": more, "articles": p.articles
    })
}

impl Workspace {
    /// `search_article_master`: catalog and article data by words.
    pub(crate) fn ai_search_articles(&mut self, a: SearchArticles) -> Result<(Value, String), String> {
        let t = art::article_table(&ArtSources::default().paths());
        let hits = art::ArticleIndex::new(&t).query(&a.query);
        let rows: Vec<Value> = hits
            .iter()
            .take(MAX_HITS)
            .map(|hit| {
                let mut r = row(hit.item);
                r["match"] = json!({"order":hit.order(),"review":hit.review(),"approximate":hit.approximate,"ambiguous":hit.ambiguous,"reason":hit.reason,"score":hit.score,"clarification":hit.clarification()});
                r
            })
            .collect();
        let n = hits.len();
        let note = if n == 0 && !a.query.trim().is_empty() {
            "Kein Artikel erfüllt alle Suchbegriffe. Welche Bestellnummer und Schnittstelle sind belegt?".to_owned()
        } else if n > MAX_HITS {
            format!("{n} Treffer, die ersten {MAX_HITS}: genauer suchen.")
        } else {
            String::new()
        };
        Ok((json!({ "articles": rows, "found": n, "total": t.items.len(), "read_only": t.read_only, "note": note }), format!("Artikel gesucht ({n})")))
    }

    /// `add_article`: create and set fields.
    pub(crate) fn ai_add_article(&mut self, a: AddArticle) -> Result<(Value, String), String> {
        let src = ArtSources::default();
        let fields = fields_of(&a.set)?;
        let art = art::article_add(&src.paths(), a.maker.trim(), a.typ.trim())?;
        let art = apply(&src, art, &fields)?;
        let line = format!("Artikel {} {} angelegt", art.maker, art.typ);
        Ok((json!({ "ok": true, "article": row(&art) }), line.replace("  ", " ")))
    }

    /// `edit_article`: change fields; an article of the article data goes into the catalog.
    pub(crate) fn ai_edit_article(&mut self, a: EditArticle) -> Result<(Value, String), String> {
        let src = ArtSources::default();
        let fields = fields_of(&a.set)?;
        if fields.is_empty() {
            return Err("Parameter 'set' fehlt: welche Felder auf welchen Wert?".into());
        }
        let t = art::article_table(&src.paths());
        let art = find(&t.items, a.id.trim())?;
        let taken = art.origin == ArtOrigin::Artikeldaten;
        let art = apply(&src, art, &fields)?;
        let note = if taken { "Der Artikel stand nur in den Artikeldaten und ist jetzt im Katalog." } else { "" };
        Ok((json!({ "ok": true, "article": row(&art), "note": note }), format!("Artikel {} geändert", art.typ)))
    }

    /// `export_articles`: as Excel, CSV or BMEcat; never overwrites.
    pub(crate) fn ai_export_articles(&mut self, a: ExportArticles) -> Result<(Value, String), String> {
        let src = ArtSources::default();
        let to = Path::new(a.to.trim());
        if !to.is_absolute() {
            return Err("Parameter 'to': ganzer Pfad auf .xlsx, .csv oder .xml (BMEcat).".into());
        }
        if to.exists() {
            return Err(format!("{} gibt es schon: einen anderen Namen wählen.", to.display()));
        }
        let t = art::article_table(&src.paths());
        let mut ids = Vec::new();
        for k in &a.ids {
            ids.push(find(&t.items, k.trim())?.id);
        }
        let n = art::article_export(&src.paths(), &ids, to)?;
        let m = format!("{n} Artikel nach {} ausgegeben.", to.display());
        Ok((json!({ "ok": true, "articles": n, "path": to.display().to_string(), "message": m }), m))
    }

    /// `preview_price_list`: what an import would do, without writing.
    pub(crate) fn ai_preview_price_list(&mut self, a: PriceList) -> Result<(Value, String), String> {
        let req = price_request(&a)?;
        let p = ce::import_preview(None, &req)?;
        check_columns(&req, &p)?;
        let c = &p.counts;
        let line = format!("Preisliste {}: {} neu, {} geändert", p.file, c.new, c.changed);
        Ok((preview_json(&p), line))
    }

    /// `import_price_list`: take over like the last preview.
    pub(crate) fn ai_import_price_list(&mut self, a: PriceList) -> Result<(Value, String), String> {
        let req = price_request(&a)?;
        let p = ce::import_preview(None, &req)?;
        check_columns(&req, &p)?;
        if p.kind == "tabelle" && !p.columns.iter().any(|c| c == "typ") {
            return Err("Keine Spalte hat die Bedeutung 'typ': mit 'columns' zuordnen (siehe preview_price_list).".into());
        }
        let d = ce::import_apply(None, &ImportRequest { preview_id: Some(p.preview_id), ..req })?;
        let failed: Vec<Value> = d.failed.iter().take(10).map(|(id, why)| json!({ "id": id, "reason": why })).collect();
        Ok((json!({ "ok": d.failed.is_empty(), "added": d.added, "updated": d.updated, "unchanged": d.unchanged, "skipped": d.skipped, "failed": failed, "message": d.message }), d.message))
    }
}

impl Document {
    /// `delete_articles`: delete; articles used in the project are marked discontinued.
    pub(crate) fn ai_delete_articles(&mut self, a: DeleteArticles) -> Result<(Value, String), String> {
        let src = ArtSources::default();
        let t = art::article_table(&src.paths());
        let keys: Vec<&str> = a.ids.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if keys.is_empty() {
            return Err("Parameter 'ids' fehlt: Kennungen aus search_article_master.".into());
        }
        let mut ids = Vec::new();
        for k in keys {
            let a = find(&t.items, k)?;
            if a.origin != ArtOrigin::Katalog {
                return Err(format!("{} {} steht nur in den Artikeldaten des Herstellers und lässt sich nicht löschen.", a.maker, a.typ));
            }
            ids.push(a.id);
        }
        let used = self.used_article_types(&src);
        let r = art::article_delete_used(&used, &src.paths(), &ids)?;
        Ok((json!({ "ok": true, "deleted": r.deleted, "deprecated": r.deprecated, "message": r.message }), r.message))
    }

    /// `take_project_articles`: the project's types the catalog does not know.
    pub(crate) fn ai_take_project_articles(&mut self) -> Result<(Value, String), String> {
        let n = self.take_project_articles(&ArtSources::default())?;
        let m = if n == 0 { "Alle Typen des Schemas stehen schon im Artikelstamm.".to_string() } else { format!("{n} Typen des Schemas als Artikel übernommen.") };
        Ok((json!({ "ok": true, "added": n, "message": m }), m))
    }
}
