//! Lists as AI tools. The same functions as the tab
//! "Listen" (`crate::lists`, `crate::listtable`); only input and answer are here.
//!
//! - `read_list`: without kind the list kinds, list sheets and whether their rows suffice; with kind the table (header, which
//!   column can be changed, rows with their devices), filtered by words on request, and on request its definition (read
//!   only).
//! - `set_list_cells`: set article, designation or terminal number of the devices of rows, as in the grid, and in kloxy
//!   projects the data of a cable (length, ends, laying …) also without a symbol: one value for all rows, or several
//!   cells with their own values in one step.
//! - `add_cables`, `rename_cable`, `delete_cables`: cables of a kloxy project that are not drawn yet, as the buttons of
//!   the cable list add, rename and delete them.
//! - `add_list_sheets`: create a list sheet or append sheets until the rows suffice.
//! - `export_lists`: output lists as Excel, never overwrites.
//!
//! What changes the schematic goes into the proposal of the task (`ai_in_proposal`): the user accepts or discards it.

use crate::docs::listrows::{NewCable, NewRow};
use crate::workspace::{Document, Workspace};
use kxdocs::lists::list_kinds;
use kxdocs::lists::{CellSet, ListField, RowRef};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

/// Input of `read_list`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ReadList {
    /// Listenart: geraete, stueck, klemmen, kabel, eingabe, bauteile, anlagen, datenpunkte, projektartikel; leer = Übersicht
    #[serde(default)]
    pub kind: String,
    /// z. B. '-X1', 'Schütz', '3RT2015'
    #[serde(default)]
    pub query: String,
    /// auch die Definition der Liste: Quelle, Bereich, Filter, Gruppen, Sortierung, Spalten
    #[serde(default)]
    pub definition: bool,
}

/// Input of `set_list_cells`: one value for the devices of `syms`, or `cells` with a value each.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct SetListCells {
    #[serde(default)]
    #[schemars(with = "Option<Field>")]
    pub field: Option<ListField>,
    /// 'syms' der Zeilen aus read_list
    #[serde(default)]
    #[schemars(with = "Vec<i64>")]
    pub syms: Vec<kxmodel::PlacementId>,
    /// 'cable' der Zeile aus read_list (Kabelliste); nötig für die Felder cable_…
    #[serde(default)]
    pub cable: Option<i64>,
    /// 'objects' der Zeilen aus read_list (Projektartikel, Datenpunkte des Projekts), z. B. 'data_point:3'
    #[serde(default)]
    pub objects: Vec<String>,
    #[serde(default)]
    pub value: String,
    /// mehrere Zellen in einem Schritt, jede mit eigenem Wert (statt field/syms/value)
    #[serde(default)]
    pub cells: Vec<CellIn>,
}

/// One cell of `set_list_cells`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct CellIn {
    #[schemars(with = "Field")]
    pub field: ListField,
    /// 'syms' der Zeile aus read_list; leer bei einem Kabel ohne Symbol
    #[serde(default)]
    #[schemars(with = "Vec<i64>")]
    pub syms: Vec<kxmodel::PlacementId>,
    /// 'cable' der Zeile aus read_list (Kabelliste)
    #[serde(default)]
    pub cable: Option<i64>,
    /// 'objects' der Zeile aus read_list (Projektartikel, Datenpunkte des Projekts)
    #[serde(default)]
    pub objects: Vec<String>,
    pub value: String,
}

// How the model sees `field` (the column that can be changed); schema only.
#[derive(JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)] // schema only
enum Field {
    Typ,
    Bezeichnung,
    Klemme,
    CableText,
    CableCores,
    CableCrossSection,
    CableShielded,
    CableDiameter,
    CableFrom,
    CableTo,
    CableLength,
    CableLaying,
    CablePurpose,
    Quantity,
    Unit,
    Text,
    Purpose,
    Signal,
    AlarmClass,
    Bacnet,
    BacnetInstance,
}

/// The objects of the project file named by their codes (`data_point:3`).
fn objects_of(codes: &[String]) -> Result<Vec<kxproject::ObjectId>, String> {
    codes.iter().map(|c| kxproject::ObjectId::from_code(c.trim()).ok_or_else(|| format!("«{c}» ist kein Objekt wie 'data_point:3'."))).collect()
}

/// Input of `add_cables`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddCables {
    #[schemars(length(min = 1))]
    pub cables: Vec<NewCableIn>,
}

/// One cable of `add_cables`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct NewCableIn {
    /// Kennzeichen ohne '-', z. B. W12; leer = nächste freie W-Nummer an Anlage und Ort
    #[serde(default)]
    pub tag: String,
    /// Anlage ohne '='; mit 'place' leer: die des Blatts 'page'
    #[serde(default)]
    pub plant: String,
    /// Ort ohne '+'
    #[serde(default)]
    pub place: String,
    /// Blatt, dessen Anlage und Ort das Kabel bekommt; fehlt = das Blatt des Auftrags
    #[serde(default)]
    pub page: Option<i64>,
    /// Daten des Kabels: je 'field' (typ oder cable_…) und 'value'
    #[serde(default)]
    pub data: Vec<CableValue>,
}

/// One value of a new cable.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct CableValue {
    #[schemars(with = "Field")]
    pub field: ListField,
    pub value: String,
}

/// Input of `rename_cable`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct RenameCable {
    /// 'cable' der Zeile aus read_list (Kabelliste)
    pub cable: i64,
    /// neues Kennzeichen ohne '-', z. B. W12
    pub tag: String,
}

/// Input of `delete_cables`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DeleteCables {
    /// 'cable' der Zeilen aus read_list (Kabelliste)
    #[schemars(length(min = 1))]
    pub cables: Vec<i64>,
}

/// Input of `add_project_articles`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddProjectArticles {
    #[schemars(length(min = 1))]
    pub articles: Vec<ArticleIn>,
}

/// One article of `add_project_articles`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ArticleIn {
    /// Artikelnummer aus dem Artikelstamm
    #[serde(default)]
    pub article: String,
    /// Menge; fehlt = 1
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Einheit, z. B. Stk oder m
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub text: String,
    /// spare-part (Ersatzteil), gland (Verschraubung), small-material (Kleinmaterial), other
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub purpose: Option<kxproject::ArticlePurpose>,
    /// Anlage ohne '='; leer = keine
    #[serde(default)]
    pub plant: String,
}

/// Input of `add_data_points`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddDataPoints {
    #[schemars(length(min = 1))]
    pub points: Vec<PointIn>,
}

/// One data point of `add_data_points`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct PointIn {
    /// Anlage ohne '=', muss im Projekt stehen
    pub plant: String,
    /// Aggregat, z. B. PU001
    pub aggregate: String,
    /// AKS-Funktion: A (Alarm), B (Betrieb), R (Rückmeldung), S (Schaltbefehl), X (Messwert), Y (Stellbefehl)
    #[schemars(with = "String")]
    pub function: kxproject::PointFunction,
    /// über einen Bus statt einen Hardware-Kanal
    #[serde(default)]
    pub bus: bool,
    /// Signal des Feldgeräts, z. B. Pt1000, 0-10V
    #[serde(default)]
    pub signal: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub alarm_class: String,
}

/// Input of `delete_project_objects`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DeleteProjectObjects {
    /// 'objects' der Zeilen aus read_list projektartikel oder datenpunkte
    #[schemars(length(min = 1))]
    pub objects: Vec<String>,
}

/// Input of `add_list_sheets`.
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

/// Input of `export_lists`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ExportLists {
    /// Listenarten wie bei read_list
    #[schemars(length(min = 1))]
    pub kinds: Vec<String>,
    /// ganzer Pfad der neuen .xlsx-Datei
    pub to: String,
}

/// the list whose rows are cables
const CABLE_LIST: &str = "kabel";

/// at most this many rows `read_list` returns
const MAX_ROWS: usize = 60;

/// The name of a column the model writes, as `set_list_cells` takes it.
fn field_name(f: ListField) -> String {
    serde_json::to_value(f).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn cable_tag(id: Option<i64>) -> Option<kxmodel::TagId> {
    id.map(|c| kxmodel::TagId::Cable(kxmodel::CableId::from_i64(c)))
}

/// List kinds with data, for messages.
impl Document {
    /// The ids of the lists with data: the kinds of lists, the evaluations and the own lists of company and project.
    fn data_kinds(&self) -> String {
        let mut ids: Vec<String> = list_kinds().iter().filter(|k| k.has_data).map(|k| k.id.to_string()).collect();
        for e in self.list_defs() {
            if !ids.contains(&e.def.id) && e.def.id != "inhalt" {
                ids.push(e.def.id);
            }
        }
        ids.join(", ")
    }
}

impl Workspace {
    /// `set_list_cells`: article, designation or terminal number of the devices of rows, as a proposal.
    pub(crate) fn ai_set_list_cells(&mut self, si: usize, a: SetListCells) -> Result<(Value, String), String> {
        self.doc.lists_here()?;
        let cells: Vec<CellSet> = if a.cells.is_empty() {
            let Some(field) = a.field else { return Err("Parameter 'field' fehlt (typ, bezeichnung, klemme oder cable_…), oder 'cells' mit je field, syms/cable und value.".into()) };
            if a.syms.is_empty() && a.cable.is_none() && a.objects.is_empty() {
                return Err("Parameter 'syms' fehlt: die 'syms' der Zeilen aus read_list (bei einem Kabel 'cable').".into());
            }
            vec![CellSet { field, syms: a.syms, value: a.value, tag: cable_tag(a.cable), wires: vec![], objects: objects_of(&a.objects)?, page: 0 }]
        } else {
            let mut cells = Vec::new();
            for c in a.cells {
                cells.push(CellSet { field: c.field, syms: c.syms, value: c.value, tag: cable_tag(c.cable), wires: vec![], objects: objects_of(&c.objects)?, page: 0 });
            }
            cells
        };
        let out = self.ai_in_proposal(si, "Liste ändern", |w| {
            let out = w.doc.list_set_cells(&cells, false)?;
            // nothing set when a cell is refused: the model corrects them and sends again
            match out.refused.as_slice() {
                [] => Ok(out),
                [one] if cells.len() == 1 => Err(one.reason.clone()),
                refused => Err(format!("Nichts gesetzt. {}", refused.iter().map(|r| format!("cells[{}]: {}", r.index, r.reason)).collect::<Vec<_>>().join(" "))),
            }
        })?;
        let m = out.message;
        Ok((json!({ "ok": true, "set": out.set, "message": m, "next": "Mit read_list prüfen; der Nutzer übernimmt den Vorschlag." }), m))
    }

    /// `add_cables`: cables without a symbol with their data, one step of the proposal.
    pub(crate) fn ai_add_cables(&mut self, si: usize, a: AddCables) -> Result<(Value, String), String> {
        self.doc.lists_here()?;
        let page = self.ai.sessions[si].ctx_page;
        let new: Vec<NewCable> = a
            .cables
            .into_iter()
            .map(|c| NewCable {
                row: NewRow { tag: c.tag, plant: c.plant, place: c.place, page: c.page.unwrap_or(page), ..NewRow::default() },
                data: c.data.into_iter().map(|v| (v.field, v.value)).collect(),
            })
            .collect();
        let (ids, m) = self.ai_in_proposal(si, "Kabel anlegen", |w| w.doc.cables_add(&new))?;
        let cables: Vec<i64> = ids.iter().map(|c| c.as_i64()).collect();
        Ok((json!({ "ok": true, "cables": cables, "message": m, "next": "Mit read_list kabel prüfen; der Nutzer übernimmt den Vorschlag." }), m))
    }

    /// `rename_cable`: the tag of a cable, every view follows; one step of the proposal.
    pub(crate) fn ai_rename_cable(&mut self, si: usize, a: RenameCable) -> Result<(Value, String), String> {
        self.doc.lists_here()?;
        let row = RowRef { tag: cable_tag(Some(a.cable)), ..RowRef::default() };
        let out = self.ai_in_proposal(si, "Kabel umbenennen", |w| w.doc.list_row_rename(CABLE_LIST, &row, &a.tag))?;
        Ok((json!({ "ok": true, "message": out.message }), out.message))
    }

    /// `delete_cables`: cables with their symbols and cores on the sheets; one step of the proposal.
    pub(crate) fn ai_delete_cables(&mut self, si: usize, a: DeleteCables) -> Result<(Value, String), String> {
        self.doc.lists_here()?;
        let rows: Vec<RowRef> = a.cables.iter().map(|c| RowRef { tag: cable_tag(Some(*c)), ..RowRef::default() }).collect();
        let touch = self.doc.list_rows_touch(CABLE_LIST, &rows)?;
        let out = self.ai_in_proposal(si, "Kabel löschen", |w| w.doc.list_rows_delete(CABLE_LIST, &rows))?;
        let drawn: Vec<String> = touch.iter().filter(|t| !t.symbols.is_empty() || !t.cores.is_empty()).map(|t| format!("-{}", t.tag)).collect();
        let m = match drawn.as_slice() {
            [] => out.message,
            d => format!("{} Mit Kabelsymbol und Adern auf den Blättern: {}.", out.message, d.join(", ")),
        };
        Ok((json!({ "ok": true, "message": m }), m))
    }

    /// `add_project_articles`: articles of the project file besides the devices, one step of the proposal.
    pub(crate) fn ai_add_project_articles(&mut self, si: usize, a: AddProjectArticles) -> Result<(Value, String), String> {
        let plants = self.doc.project_plants()?;
        let mut objects = Vec::new();
        for x in a.articles {
            let plant = match x.plant.trim().trim_start_matches('=') {
                "" => None,
                code => Some(*plants.get(code).ok_or_else(|| format!("Die Anlage ={code} steht nicht im Projekt."))?),
            };
            let quantity = x.quantity.unwrap_or(1.0);
            objects.push(kxproject::Object::ProjectArticle(kxproject::ProjectArticle {
                article: x.article.trim().into(),
                quantity,
                unit: x.unit.trim().into(),
                text: x.text.trim().into(),
                purpose: x.purpose.unwrap_or_default(),
                plant,
                cabinet: None,
            }));
        }
        let (ids, m) = self.ai_in_proposal(si, "Projektartikel anlegen", |w| w.doc.project_objects_add(objects))?;
        let ids: Vec<String> = ids.iter().map(|i| i.code()).collect();
        Ok((json!({ "ok": true, "objects": ids, "message": m, "next": "Mit read_list projektartikel oder stueck prüfen; der Nutzer übernimmt den Vorschlag." }), m))
    }

    /// `add_data_points`: data points of plants in the project file, one step of the proposal.
    pub(crate) fn ai_add_data_points(&mut self, si: usize, a: AddDataPoints) -> Result<(Value, String), String> {
        let plants = self.doc.project_plants()?;
        let mut objects = Vec::new();
        for x in a.points {
            let code = x.plant.trim().trim_start_matches('=');
            let plant = *plants.get(code).ok_or_else(|| format!("Die Anlage ={code} steht nicht im Projekt."))?;
            let io = if x.bus { kxproject::IoKind::Bus } else { x.function.io() };
            objects.push(kxproject::Object::DataPoint(kxproject::DataPoint {
                plant,
                aggregate: x.aggregate.trim().to_uppercase(),
                function: x.function,
                io,
                signal: x.signal.trim().into(),
                text: x.text.trim().into(),
                alarm_class: x.alarm_class.trim().into(),
                ..Default::default()
            }));
        }
        let (ids, m) = self.ai_in_proposal(si, "Datenpunkte anlegen", |w| w.doc.project_objects_add(objects))?;
        let ids: Vec<String> = ids.iter().map(|i| i.code()).collect();
        Ok((json!({ "ok": true, "objects": ids, "message": m, "next": "Mit read_list datenpunkte prüfen; an einen Kanal binden mit run_command plc.assign (dp=<Adresse>)." }), m))
    }

    /// `delete_project_objects`: project articles and data points, one step of the proposal.
    pub(crate) fn ai_delete_project_objects(&mut self, si: usize, a: DeleteProjectObjects) -> Result<(Value, String), String> {
        let ids = objects_of(&a.objects)?;
        let m = self.ai_in_proposal(si, "Projektobjekte löschen", |w| w.doc.project_objects_remove(&ids))?;
        Ok((json!({ "ok": true, "message": m }), m))
    }

    /// `add_list_sheets`: create a list sheet or append sheets until the rows suffice, as a proposal.
    pub(crate) fn ai_add_list_sheets(&mut self, si: usize, a: AddListSheets) -> Result<(Value, String), String> {
        self.doc.lists_here()?;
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

    /// `export_lists`: as Excel, never overwrites.
    pub(crate) fn ai_export_lists(&mut self, a: ExportLists) -> Result<(Value, String), String> {
        self.doc.lists_here()?;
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
            return Err(format!("Parameter 'kinds' fehlt: welche Listen ({})?", self.doc.data_kinds()));
        }
        let n = self.doc.list_export_xlsx(&kinds, to)?;
        let m = format!("{} Listen mit {n} Zeilen nach {} ausgegeben.", kinds.len(), to.display());
        Ok((json!({ "ok": true, "rows": n, "path": to.display().to_string(), "message": m }), m))
    }
}

impl Document {
    /// `read_list`: the overview without kind, the table with kind.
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
            let own: Vec<Value> = self
                .list_defs()
                .into_iter()
                .filter(|e| e.origin != kxdocs::lists::Origin::Shipped)
                .map(|e| json!({ "kind": e.def.id, "title": e.def.title, "of": e.origin.label(), "problems": e.problems }))
                .collect();
            return Ok((
                json!({ "kinds": kinds, "own_lists": own, "sheets": sheets, "rows": stats, "terminals_by_strip": self.list_terminals_sorted() }),
                if short > 0 { format!("Listen: {} Blätter, {short} Arten zu kurz", ov.sheets.len()) } else { format!("Listen: {} Blätter", ov.sheets.len()) },
            ));
        }
        let d = self.table_data(kind).map_err(|e| format!("{e} Listen mit Daten: {}.", self.data_kinds()))?;
        let words: Vec<String> = a.query.trim().to_lowercase().split_whitespace().map(str::to_string).collect();
        let hits: Vec<usize> = (0..d.rows.len()).filter(|&i| words.iter().all(|w| d.rows[i].join(" ").to_lowercase().contains(w))).collect();
        let rows: Vec<Value> = hits
            .iter()
            .take(MAX_ROWS)
            .map(|&i| {
                let r = d.refs.get(i);
                let mut row = json!({ "row": i + 1, "cells": d.rows[i], "syms": r.map(|r| r.syms.clone()).unwrap_or_default(), "page": r.map(|r| r.page).unwrap_or(0) });
                if let Some(kxmodel::TagId::Cable(c)) = r.and_then(|r| r.tag) {
                    row["cable"] = json!(c.as_i64());
                }
                if let Some(r) = r.filter(|r| !r.objects.is_empty()) {
                    row["objects"] = json!(r.objects.iter().map(|o| o.code()).collect::<Vec<_>>());
                }
                row
            })
            .collect();
        let editable: Vec<Value> = d.edit.iter().enumerate().filter_map(|(i, f)| f.map(|f| json!({ "col": i, "title": d.headers[i], "field": field_name(f) }))).collect();
        let n = hits.len();
        let note = if n > MAX_ROWS { format!("{n} Zeilen, die ersten {MAX_ROWS}: mit 'query' genauer filtern.") } else { String::new() };
        let mut out = json!({ "kind": d.kind, "title": d.title, "headers": d.headers, "editable": editable, "rows": rows, "found": n, "total": d.rows.len(), "note": note });
        if a.definition {
            out["definition"] = kxdocs::lists::entry(&self.list_dirs(), kind).and_then(|e| serde_json::to_value(e.def).ok()).unwrap_or(Value::Null);
        }
        Ok((out, format!("{} gelesen ({n})", d.title)))
    }

    fn lists_here(&self) -> Result<(), String> {
        match self.has_project() {
            true => Ok(()),
            false => Err("Listen gibt es nur in einem Schema, nicht im Einzelblatt.".into()),
        }
    }
}
