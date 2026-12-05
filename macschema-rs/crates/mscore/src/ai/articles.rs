//! Der Artikelstamm als Werkzeuge der KI (Plan `docs/symbolbibliothek-plan.md`, S6). Dieselben Funktionen wie der
//! Reiter „Artikel“ (`crate::articles`); hier nur Eingabe und Antwort.
//!
//! - `search_article_master`: Artikel des Katalogs und der Artikeldaten nach Wörtern suchen (liest nur).
//! - `add_article`, `edit_article`: anlegen und Felder ändern; ein Artikel der Artikeldaten wird dabei in den Katalog
//!   übernommen, wie beim Doppelklick in der Tabelle.
//! - `delete_articles`: löschen; im offenen Projekt verwendete werden abgekündigt.
//! - `take_project_articles`: die Typen des Projekts, die der Katalog nicht kennt, als Artikel übernehmen.
//! - `export_articles`: als Excel, CSV oder BMEcat ausgeben, überschreibt nie.
//!
//! Der Katalog ist keine Blattänderung: alles ausser der Suche schreibt gleich (kein Vorschlag zum Übernehmen).

use crate::articles::{self as art, ArtField, ArtOrigin, ArtSources, ArticleItem};
use crate::workspace::Workspace;
use serde_json::{json, Value};
use std::path::Path;

/// Die Werkzeuge dieses Moduls; das erste liest nur.
pub(crate) const ARTICLE_TOOLS: [&str; 6] = ["search_article_master", "add_article", "edit_article", "delete_articles", "take_project_articles", "export_articles"];

/// so viele Treffer liefert die Suche höchstens
const MAX_HITS: usize = 40;

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(|v| v.as_str()).map(str::trim).unwrap_or("")
}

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
fn fields_of(input: &Value) -> Result<Vec<(ArtField, String)>, String> {
    let Some(set) = input.get("set") else { return Ok(Vec::new()) };
    let obj = set.as_object().ok_or("Parameter 'set': ein Objekt aus Feld und Wert, z. B. {\"price\": 12.5}.")?;
    obj.iter()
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
        a = art::article_set(src, a.origin, &a.id, a.version, *f, v)?;
    }
    Ok(a)
}

impl Workspace {
    /// Werkzeuge der KI für den Artikelstamm (siehe Modulkopf).
    pub(crate) fn ai_article_tool(&mut self, name: &str, input: &Value) -> Result<(Value, String), String> {
        let src = ArtSources::default();
        match name {
            "search_article_master" => {
                let t = art::article_table(&src);
                let words: Vec<String> = text(input, "query").to_lowercase().split_whitespace().map(str::to_string).collect();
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
            "add_article" => {
                let fields = fields_of(input)?;
                let a = art::article_add(&src, text(input, "maker"), text(input, "typ"))?;
                let a = apply(&src, a, &fields)?;
                let line = format!("Artikel {} {} angelegt", a.maker, a.typ);
                Ok((json!({ "ok": true, "article": row(&a) }), line.replace("  ", " ")))
            }
            "edit_article" => {
                let fields = fields_of(input)?;
                if fields.is_empty() {
                    return Err("Parameter 'set' fehlt: welche Felder auf welchen Wert?".into());
                }
                let t = art::article_table(&src);
                let a = find(&t.items, text(input, "id"))?;
                let taken = a.origin == ArtOrigin::Artikeldaten;
                let a = apply(&src, a, &fields)?;
                let note = if taken { "Der Artikel stand nur in den Artikeldaten und ist jetzt im Katalog." } else { "" };
                Ok((json!({ "ok": true, "article": row(&a), "note": note }), format!("Artikel {} geändert", a.typ)))
            }
            "delete_articles" => {
                let t = art::article_table(&src);
                let keys: Vec<&str> = input.get("ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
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
                let r = art::article_delete(Some(&*self), &src, &ids)?;
                Ok((json!({ "ok": true, "deleted": r.deleted, "deprecated": r.deprecated, "message": r.message }), r.message))
            }
            "take_project_articles" => {
                let n = art::article_take_project(self, &src)?;
                let m = if n == 0 { "Alle Typen des Projekts stehen schon im Artikelstamm.".to_string() } else { format!("{n} Typen des Projekts als Artikel übernommen.") };
                Ok((json!({ "ok": true, "added": n, "message": m }), m))
            }
            "export_articles" => {
                let to = Path::new(text(input, "to"));
                if !to.is_absolute() {
                    return Err("Parameter 'to': ganzer Pfad auf .xlsx, .csv oder .xml (BMEcat).".into());
                }
                if to.exists() {
                    return Err(format!("{} gibt es schon: einen anderen Namen wählen.", to.display()));
                }
                let t = art::article_table(&src);
                let mut ids = Vec::new();
                for k in input.get("ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>()).unwrap_or_default() {
                    ids.push(find(&t.items, k.trim())?.id);
                }
                let n = art::article_export(&src, &ids, to)?;
                let m = format!("{n} Artikel nach {} ausgegeben.", to.display());
                Ok((json!({ "ok": true, "articles": n, "path": to.display().to_string(), "message": m }), m))
            }
            _ => Err(format!("Unbekanntes Werkzeug {name}")),
        }
    }
}
