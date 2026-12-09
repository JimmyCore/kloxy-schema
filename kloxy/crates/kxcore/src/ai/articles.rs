//! Der Artikelstamm als Werkzeuge der KI. Dieselben Funktionen wie der
//! Reiter „Artikel“ (`crate::articles`); hier nur Eingabe und Antwort.
//!
//! - `search_article_master`: Artikel des Katalogs und der Artikeldaten nach Wörtern suchen (liest nur).
//! - `add_article`, `edit_article`: anlegen und Felder ändern; ein Artikel der Artikeldaten wird dabei in den Katalog
//!   übernommen, wie beim Doppelklick in der Tabelle.
//! - `delete_articles`: löschen; im offenen Projekt verwendete werden abgekündigt.
//! - `take_project_articles`: die Typen des Projekts, die der Katalog nicht kennt, als Artikel übernehmen.
//! - `export_articles`: als Excel, CSV oder BMEcat ausgeben, überschreibt nie.
//! - `preview_price_list`, `import_price_list`: eine Preisliste (Excel, CSV, BMEcat) einlesen wie der Import-Assistent:
//!   erst ansehen (Spalten mit Beispielwerten, was je Zeile geschähe), dann mit der Zuordnung der Spalten übernehmen.
//!
//! Der Katalog ist keine Blattänderung: alles ausser der Suche schreibt gleich (kein Vorschlag zum Übernehmen).

use crate::articles::ArtSources;
use crate::catalog_edit::{self as ce, ImportPreview, ImportRequest};
use crate::workspace::{Document, Workspace};
use kxdocs::articles::{self as art, ArtField, ArtOrigin, ArticleItem};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Eingabe von `search_article_master`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct SearchArticles {
    /// z. B. 'Siemens 3RT', 'Schütz', 'Belimo NV24'
    #[serde(default)]
    pub query: String,
}

/// Eingabe von `add_article`.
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

/// Eingabe von `edit_article`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct EditArticle {
    /// 'id' aus search_article_master, sonst der Typ
    pub id: String,
    /// Felder und neue Werte: maker, typ, article_no, name (Bezeichnung), group (Artikelgruppe), price (Zahl; setzt den Preisstand auf heute), price_date, supplier, etim, note, status (entwurf, freigegeben, abgekündigt)
    pub set: Map<String, Value>,
}

/// Eingabe von `delete_articles`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DeleteArticles {
    /// 'id' aus search_article_master
    #[schemars(length(min = 1))]
    pub ids: Vec<String>,
}

/// Eingabe von `export_articles`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ExportArticles {
    /// ganzer Pfad der neuen Datei
    pub to: String,
    /// Kennungen; ohne Angabe alle
    #[serde(default)]
    pub ids: Vec<String>,
}

/// Eingabe von `preview_price_list` und `import_price_list` (gleich, damit die Vorschau genau das zeigt, was übernommen wird).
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

/// so viele Treffer liefert die Suche höchstens
const MAX_HITS: usize = 40;

/// so viele Zeilen der Preisliste zeigt die Vorschau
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

/// Der Artikel zu einer Kennung des Katalogs, sonst zu einem Typ (eindeutig).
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

/// Felder aus `set` ({"price": 12.5, "name": "…"}) in der Reihenfolge der Eingabe.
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

/// Setzt die Felder nacheinander; liefert den Artikel danach (im Katalog).
fn apply(src: &ArtSources, mut a: ArticleItem, fields: &[(ArtField, String)]) -> Result<ArticleItem, String> {
    for (f, v) in fields {
        a = art::article_set(&src.paths(), a.origin, &a.id, a.version, *f, v)?;
    }
    Ok(a)
}

/// Die Anfrage an den Import aus der Eingabe: Datei (ganzer Pfad), Blatt, Kopfzeile, Spalten, Datum, ausgelassene Zeilen.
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

/// Unbekannte Bedeutungen in `columns` sind ein Fehler (der Import überginge sie still).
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

/// Die Vorschau knapp für das Modell: Spalten mit Bedeutung und Beispielwerten, Zählung, die ersten Zeilen.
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
    /// `search_article_master`: Katalog und Artikeldaten nach Wörtern.
    pub(crate) fn ai_search_articles(&mut self, a: SearchArticles) -> Result<(Value, String), String> {
        let t = art::article_table(&ArtSources::default().paths());
        let words: Vec<String> = a.query.trim().to_lowercase().split_whitespace().map(str::to_string).collect();
        let hits: Vec<&ArticleItem> = t
            .items
            .iter()
            .filter(|a| {
                let hay = format!("{} {} {} {} {} {} {} {}", a.id, a.maker, a.typ, a.article_no, a.name, a.group, a.supplier, a.etim).to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .collect();
        let rows: Vec<Value> = hits.iter().take(MAX_HITS).map(|a| row(a)).collect();
        let n = hits.len();
        Ok((
            json!({ "articles": rows, "found": n, "total": t.items.len(), "read_only": t.read_only, "note": if n > MAX_HITS { format!("{n} Treffer, die ersten {MAX_HITS}: genauer suchen.") } else { String::new() } }),
            format!("Artikel gesucht ({n})"),
        ))
    }

    /// `add_article`: anlegen und Felder setzen.
    pub(crate) fn ai_add_article(&mut self, a: AddArticle) -> Result<(Value, String), String> {
        let src = ArtSources::default();
        let fields = fields_of(&a.set)?;
        let art = art::article_add(&src.paths(), a.maker.trim(), a.typ.trim())?;
        let art = apply(&src, art, &fields)?;
        let line = format!("Artikel {} {} angelegt", art.maker, art.typ);
        Ok((json!({ "ok": true, "article": row(&art) }), line.replace("  ", " ")))
    }

    /// `edit_article`: Felder ändern; ein Artikel der Artikeldaten kommt dabei in den Katalog.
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

    /// `export_articles`: als Excel, CSV oder BMEcat; überschreibt nie.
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

    /// `preview_price_list`: was ein Import täte, ohne zu schreiben.
    pub(crate) fn ai_preview_price_list(&mut self, a: PriceList) -> Result<(Value, String), String> {
        let req = price_request(&a)?;
        let p = ce::import_preview(None, &req)?;
        check_columns(&req, &p)?;
        let c = &p.counts;
        let line = format!("Preisliste {}: {} neu, {} geändert", p.file, c.new, c.changed);
        Ok((preview_json(&p), line))
    }

    /// `import_price_list`: übernehmen wie die letzte Vorschau.
    pub(crate) fn ai_import_price_list(&mut self, a: PriceList) -> Result<(Value, String), String> {
        let req = price_request(&a)?;
        let p = ce::import_preview(None, &req)?;
        check_columns(&req, &p)?;
        if p.kind == "tabelle" && !p.columns.iter().any(|c| c == "typ") {
            return Err("Keine Spalte hat die Bedeutung 'typ': mit 'columns' zuordnen (siehe preview_price_list).".into());
        }
        let d = ce::import_apply(None, &req)?;
        let failed: Vec<Value> = d.failed.iter().take(10).map(|(id, why)| json!({ "id": id, "reason": why })).collect();
        Ok((json!({ "ok": d.failed.is_empty(), "added": d.added, "updated": d.updated, "unchanged": d.unchanged, "skipped": d.skipped, "failed": failed, "message": d.message }), d.message))
    }
}

impl Document {
    /// `delete_articles`: löschen; im Projekt verwendete werden abgekündigt.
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
        let r = art::article_delete(self.session.as_ref(), &src.paths(), &ids)?;
        Ok((json!({ "ok": true, "deleted": r.deleted, "deprecated": r.deprecated, "message": r.message }), r.message))
    }

    /// `take_project_articles`: die Typen des Projekts, die der Katalog nicht kennt.
    pub(crate) fn ai_take_project_articles(&mut self) -> Result<(Value, String), String> {
        let n = art::article_take_project(self.session.as_ref().ok_or(kxdocs::evaluations::NOT_A_PROJECT)?, &ArtSources::default().paths())?;
        let m = if n == 0 { "Alle Typen des Projekts stehen schon im Artikelstamm.".to_string() } else { format!("{n} Typen des Projekts als Artikel übernommen.") };
        Ok((json!({ "ok": true, "added": n, "message": m }), m))
    }
}
