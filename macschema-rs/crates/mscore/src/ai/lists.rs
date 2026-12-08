//! Listen als Werkzeuge der KI (Plan `docs/symbolbibliothek-plan.md`, S5). Dieselben Funktionen wie der Reiter
//! „Listen“ (`crate::lists`, `crate::listtable`); hier nur Eingabe und Antwort.
//!
//! - `read_list`: ohne Art die Listenarten, Listenblätter und ob ihre Zeilen reichen; mit Art die Tabelle (Kopf, welche
//!   Spalte sich ändern lässt, Zeilen mit ihren Geräten), auf Wunsch nach Wörtern gefiltert (liest nur).
//! - `set_list_cells`: Artikel, Bezeichnung oder Klemmennummer der Geräte von Zeilen setzen, wie im Reiter.
//! - `add_list_sheets`: ein Listenblatt anlegen oder Blätter anhängen, bis die Zeilen reichen.
//! - `export_lists`: Listen als Excel ausgeben, überschreibt nie.
//!
//! Was das Schema ändert, geht in den Vorschlag des Auftrags (`ai_in_proposal`): der Nutzer übernimmt oder verwirft.

use crate::docs::listtable::ListField;
use crate::lists::list_kinds;
use crate::workspace::Workspace;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

/// Eingabe von `read_list`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ReadList {
    /// Listenart: geraete, stueck, klemmen, kabel, eingabe, bauteile, anlagen; leer = Übersicht
    #[serde(default)]
    pub kind: String,
    /// z. B. '-X1', 'Schütz', '3RT2015'
    #[serde(default)]
    pub query: String,
}

/// Eingabe von `set_list_cells`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct SetListCells {
    #[schemars(with = "Field")]
    pub field: ListField,
    /// 'syms' der Zeilen aus read_list
    #[schemars(with = "Vec<i64>", length(min = 1))]
    pub syms: Vec<kxmodel::PlacementId>,
    pub value: String,
}

// So sieht das Modell `field` (die Spalte, die sich ändern lässt). (nur Schema; Kommentar mit // geht nicht ins Schema)
#[derive(JsonSchema)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code)] // nur Schema
enum Field {
    Typ,
    Bezeichnung,
    Klemme,
}

/// Eingabe von `add_list_sheets`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddListSheets {
    /// inhalt, stueck, klemmen oder kabel
    #[serde(default)]
    pub kind: String,
    /// Blätter anhängen, bis die Zeilen aller Listen reichen
    #[serde(default)]
    pub fill: bool,
    /// Blattnummer; fehlt = nächste freie
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub title: String,
}

/// Eingabe von `export_lists`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ExportLists {
    /// Listenarten wie bei read_list
    #[schemars(length(min = 1))]
    pub kinds: Vec<String>,
    /// ganzer Pfad der neuen .xlsx-Datei
    pub to: String,
}

/// so viele Zeilen liefert `read_list` höchstens
const MAX_ROWS: usize = 60;

fn field_name(f: ListField) -> &'static str {
    match f {
        ListField::Typ => "typ",
        ListField::Bezeichnung => "bezeichnung",
        ListField::Klemme => "klemme",
    }
}

/// Listenarten mit Daten, für Meldungen.
fn data_kinds() -> String {
    list_kinds().iter().filter(|k| k.has_data).map(|k| k.id).collect::<Vec<_>>().join(", ")
}

impl Workspace {
    fn lists_here(&self) -> Result<(), String> {
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur in Projekten (.ewf).".into());
        }
        Ok(())
    }

    /// `read_list`: ohne Art die Übersicht, mit Art die Tabelle.
    pub(crate) fn ai_read_list(&mut self, a: ReadList) -> Result<(Value, String), String> {
        self.lists_here()?;
        let kind = a.kind.trim();
        if kind.is_empty() {
            let ov = self.list_overview();
            let kinds: Vec<Value> =
                list_kinds().iter().map(|k| json!({ "kind": k.id, "title": k.title, "has_data": k.has_data, "can_create": k.can_create && k.how == "objekt", "description": k.description })).collect();
            let sheets: Vec<Value> = ov.sheets.iter().map(|s| json!({ "page": s.page, "title": s.title, "kind": s.kind })).collect();
            let stats: Vec<Value> = ov.stats.iter().map(|s| json!({ "kind": s.kind, "needed": s.needed, "capacity": s.capacity, "fits": s.fits })).collect();
            let short = ov.stats.iter().filter(|s| !s.fits).count();
            return Ok((
                json!({ "kinds": kinds, "sheets": sheets, "rows": stats, "terminals_by_strip": self.list_terminals_sorted() }),
                if short > 0 { format!("Listen: {} Blätter, {short} Arten zu kurz", ov.sheets.len()) } else { format!("Listen: {} Blätter", ov.sheets.len()) },
            ));
        }
        let d = self.list_data(kind).map_err(|e| format!("{e} Arten mit Daten: {}.", data_kinds()))?;
        let words: Vec<String> = a.query.trim().to_lowercase().split_whitespace().map(str::to_string).collect();
        let hits: Vec<usize> = (0..d.rows.len()).filter(|&i| words.iter().all(|w| d.rows[i].join(" ").to_lowercase().contains(w))).collect();
        let rows: Vec<Value> = hits
            .iter()
            .take(MAX_ROWS)
            .map(|&i| {
                let r = d.refs.get(i);
                json!({ "row": i + 1, "cells": d.rows[i], "syms": r.map(|r| r.syms.clone()).unwrap_or_default(), "page": r.map(|r| r.page).unwrap_or(0) })
            })
            .collect();
        let editable: Vec<Value> = d.edit.iter().enumerate().filter_map(|(i, f)| f.map(|f| json!({ "col": i, "title": d.headers[i], "field": field_name(f) }))).collect();
        let n = hits.len();
        let note = if n > MAX_ROWS { format!("{n} Zeilen, die ersten {MAX_ROWS}: mit 'query' genauer filtern.") } else { String::new() };
        Ok((
            json!({ "kind": d.kind, "title": d.title, "headers": d.headers, "editable": editable, "rows": rows, "found": n, "total": d.rows.len(), "note": note }),
            format!("{} gelesen ({n})", d.title),
        ))
    }

    /// `set_list_cells`: Artikel, Bezeichnung oder Klemmennummer der Geräte von Zeilen, als Vorschlag.
    pub(crate) fn ai_set_list_cells(&mut self, si: usize, a: SetListCells) -> Result<(Value, String), String> {
        self.lists_here()?;
        if a.syms.is_empty() {
            return Err("Parameter 'syms' fehlt: die 'syms' der Zeilen aus read_list.".into());
        }
        let m = self.ai_in_proposal(si, "Liste ändern", |w| w.list_set(a.field, &a.syms, &a.value))?;
        Ok((json!({ "ok": true, "message": m, "next": "Mit read_list prüfen; der Nutzer übernimmt den Vorschlag." }), m))
    }

    /// `add_list_sheets`: ein Listenblatt anlegen oder Blätter anhängen, bis die Zeilen reichen, als Vorschlag.
    pub(crate) fn ai_add_list_sheets(&mut self, si: usize, a: AddListSheets) -> Result<(Value, String), String> {
        self.lists_here()?;
        let kind = a.kind.trim().to_string();
        let title = a.title.trim().to_string();
        let out = self.ai_in_proposal(si, "Listenblatt", |w| {
            if a.fill {
                w.list_fill(Some(kind.as_str()).filter(|k| !k.is_empty()))
            } else if kind.is_empty() {
                Err("Parameter 'kind' fehlt: inhalt, stueck, klemmen oder kabel (oder 'fill': true).".into())
            } else {
                w.list_add_sheet(&kind, a.page, Some(title.as_str()), None)
            }
        })?;
        if out.page != 0 {
            self.ai.pages_dirty = true;
        }
        Ok((json!({ "ok": true, "page": out.page, "message": out.message }), out.message))
    }

    /// `export_lists`: als Excel, überschreibt nie.
    pub(crate) fn ai_export_lists(&mut self, a: ExportLists) -> Result<(Value, String), String> {
        self.lists_here()?;
        let to = Path::new(a.to.trim());
        if !to.is_absolute() || !to.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) {
            return Err("Parameter 'to': ganzer Pfad auf eine neue .xlsx-Datei.".into());
        }
        if to.exists() {
            return Err(format!("{} gibt es schon: einen anderen Namen wählen.", to.display()));
        }
        crate::docs::projdata::path_allowed(self, to)?;
        let kinds: Vec<String> = a.kinds.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if kinds.is_empty() {
            return Err(format!("Parameter 'kinds' fehlt: welche Listen ({})?", data_kinds()));
        }
        let n = self.list_export_xlsx(&kinds, to)?;
        let m = format!("{} Listen mit {n} Zeilen nach {} ausgegeben.", kinds.len(), to.display());
        Ok((json!({ "ok": true, "rows": n, "path": to.display().to_string(), "message": m }), m))
    }
}
