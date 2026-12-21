//! The tables of the engineering objects of the project (plants, aggregates, data points, bus segments, bus devices,
//! stations): shown, edited by cell and by row, taken to Excel or CSV and back. Every change is one undo step; the
//! tables write the project file, or the own objects of a schematic without a project.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxcatalog::import::{read_sheets, MappingMemory};
use kxproject::table::{columns, Cell, ColumnType, Input, TABLE_KINDS};
use kxproject::{Delta, Edit, ObjectId, ObjectKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The key of the column that holds the id of the object in an exported file.
const ID_KEY: &str = "id";

/// How the tables are named (plural), by kind.
fn title_of(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Plant => "Anlagen",
        ObjectKind::Aggregate => "Aggregate",
        ObjectKind::DataPoint => "Datenpunkte",
        ObjectKind::BusSegment => "Bussegmente",
        ObjectKind::BusDevice => "Busgeräte",
        _ => "Stationen",
    }
}

fn kind_of(code: &str) -> Result<ObjectKind, String> {
    ObjectKind::from_code(code).filter(|k| TABLE_KINDS.contains(k)).ok_or_else(|| format!("Für „{code}“ gibt es keine Tabelle."))
}

/// A table of the menu.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TableKind {
    pub kind: String,
    pub title: String,
}

/// A column as the grid shows it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TableColumn {
    pub key: String,
    pub label: String,
    /// `text`, `number`, `integer`, `bool`, `choice` or `link`
    pub ty: String,
    /// what a choice or a link offers (labels, short names)
    pub choices: Vec<String>,
    pub writable: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TableRow {
    pub id: ObjectId,
    pub cells: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TableOut {
    pub kind: String,
    pub title: String,
    pub columns: Vec<TableColumn>,
    pub rows: Vec<TableRow>,
}

/// One cell to set, as the grid sends it.
#[derive(Deserialize, Clone, Debug)]
pub struct CellIn {
    pub object: ObjectId,
    pub key: String,
    pub text: String,
}

/// A sheet of a file to take over, as the dialog read it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SheetRead {
    pub sheet: usize,
    pub name: String,
    /// the table it looks like (`aggregate`); empty when none fits
    pub kind: String,
    /// row of the headers, from 0
    pub header_row: usize,
    pub headers: Vec<String>,
    /// per column the key it is read as, `id` for the exported id, empty to leave it out
    pub mapping: Vec<String>,
    pub rows: usize,
    pub sample: Vec<Vec<String>>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ImportRead {
    pub file: String,
    pub sheets: Vec<SheetRead>,
}

/// What of a sheet is taken over.
#[derive(Deserialize, Clone, Debug)]
pub struct SheetSpec {
    pub sheet: usize,
    pub kind: String,
    pub header_row: usize,
    pub mapping: Vec<String>,
}

/// Letters and digits only, lower case, umlauts spelled out: headers match whatever Excel did to them.
fn norm(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c.to_ascii_lowercase() {
            'ä' | 'Ä' => vec!['a', 'e'],
            'ö' | 'Ö' => vec!['o', 'e'],
            'ü' | 'Ü' => vec!['u', 'e'],
            'ß' => vec!['s', 's'],
            c if c.is_alphanumeric() => vec![c.to_lowercase().next().unwrap_or(c)],
            _ => vec![],
        })
        .collect()
}

/// The key of the column of `kind` a header names: by its label or its key; `id` for the exported id.
fn key_of_header(kind: ObjectKind, header: &str) -> Option<&'static str> {
    let h = norm(header);
    if h.is_empty() {
        return None;
    }
    if h == ID_KEY {
        return Some(ID_KEY);
    }
    columns(kind).into_iter().find(|c| norm(c.label) == h || norm(c.key) == h).map(|c| c.key)
}

/// How many headers name a column of `kind`.
fn fit(kind: ObjectKind, headers: &[String]) -> usize {
    headers.iter().filter(|h| key_of_header(kind, h).is_some_and(|k| k != ID_KEY)).count()
}

fn tables_dir() -> std::path::PathBuf {
    crate::docs::projdata::company_dir().join("Tabellen")
}

/// What was chosen for a file with these headers: the table and how its columns are read.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Chosen {
    kind: String,
    mapping: Vec<String>,
}

const MEMORY_FILE: &str = "spalten.json";

fn memory() -> BTreeMap<String, Chosen> {
    std::fs::read_to_string(tables_dir().join(MEMORY_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn remember(headers: &[String], chosen: Chosen) -> Result<(), String> {
    let mut all = memory();
    all.insert(MappingMemory::signature(headers), chosen);
    let dir = tables_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(MEMORY_FILE), serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn rank(kind: ObjectKind) -> usize {
    TABLE_KINDS.iter().position(|k| *k == kind).unwrap_or(usize::MAX)
}

impl Document {
    /// The tables of the menu, in the order an import takes them over.
    pub fn engineering_tables(&self) -> Vec<TableKind> {
        TABLE_KINDS.iter().map(|k| TableKind { kind: k.code().into(), title: title_of(*k).into() }).collect()
    }

    /// The table of `kind` for the open schematic.
    pub fn engineering_table(&self, kind: &str) -> Result<TableOut, String> {
        let kind = kind_of(kind)?;
        let p = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let mut offered: BTreeMap<ObjectKind, Vec<String>> = BTreeMap::new();
        let columns = columns(kind)
            .into_iter()
            .map(|c| {
                let (ty, choices) = match &c.ty {
                    ColumnType::Text => ("text", vec![]),
                    ColumnType::Number => ("number", vec![]),
                    ColumnType::Integer => ("integer", vec![]),
                    ColumnType::Bool => ("bool", vec!["Ja".to_string(), "Nein".to_string()]),
                    ColumnType::Choice(options) => ("choice", options.iter().map(|(_, label)| label.to_string()).collect()),
                    ColumnType::Link(to) => {
                        let names = offered.entry(*to).or_insert_with(|| {
                            let mut names: Vec<String> = match to {
                                ObjectKind::Plant => p.plants_of(schematic).map(|(i, _)| p.cell_name(ObjectId::from(i))).collect(),
                                _ => p.objects().all().into_iter().filter(|(id, _)| id.kind() == *to).map(|(id, _)| p.cell_name(id)).collect(),
                            };
                            names.retain(|n| !n.is_empty());
                            names.sort();
                            names
                        });
                        ("link", names.clone())
                    }
                };
                TableColumn { key: c.key.into(), label: c.label.into(), ty: ty.into(), choices, writable: c.writable }
            })
            .collect();
        let rows = p.table(kind, schematic).into_iter().map(|r| TableRow { id: r.id, cells: r.cells }).collect();
        Ok(TableOut { kind: kind.code().into(), title: title_of(kind).into(), columns, rows })
    }

    /// Sets cells of the tables in one undo step; nothing is set when one is refused.
    pub fn engineering_cells_set(&mut self, cells: Vec<CellIn>) -> Result<String, String> {
        if cells.is_empty() {
            return Ok("Nichts zu setzen.".into());
        }
        let cells: Vec<Cell> = cells.into_iter().map(|c| Cell { object: c.object, key: c.key, text: c.text }).collect();
        self.objects_commit(|p, schematic| {
            let articles = cells.iter().any(|c| c.key == "article" && c.object.kind() == ObjectKind::Aggregate).then(super::engineering::article_source);
            let deltas = p.set_cells_with_articles(schematic, &cells, articles.as_ref().map(|a| a as &dyn kxcatalog::repository::Articles))?;
            let message = match (cells.len(), deltas.len()) {
                (_, 0) => "Nichts geändert.".to_string(),
                (1, _) => "Zelle gesetzt.".to_string(),
                (n, m) => format!("{n} Zellen gesetzt, {m} Objekte geändert."),
            };
            Ok((deltas, message))
        })
    }

    /// Adds one object per row in one undo step. Gives the new ids and the message.
    pub fn engineering_rows_add(&mut self, kind: &str, rows: Vec<Vec<(String, String)>>) -> Result<(Vec<ObjectId>, String), String> {
        let kind = kind_of(kind)?;
        let mut made = Vec::new();
        let message = self.objects_commit(|p, schematic| {
            let articles = (kind == ObjectKind::Aggregate).then(super::engineering::article_source);
            let added = p.add_rows_with_articles(schematic, kind, &rows, articles.as_ref().map(|a| a as &dyn kxcatalog::repository::Articles))?;
            made = added.ids;
            Ok((added.deltas, if made.len() == 1 { format!("{} angelegt.", kind.label()) } else { format!("{} {} angelegt.", made.len(), title_of(kind)) }))
        })?;
        Ok((made, message))
    }

    /// Removes objects of the tables in one undo step: what hangs on another goes first, an object still used by
    /// something else is refused with its users named.
    pub fn engineering_rows_remove(&mut self, ids: &[ObjectId]) -> Result<String, String> {
        if let Some(id) = ids.iter().find(|i| !TABLE_KINDS.contains(&i.kind())) {
            return Err(format!("{} hat keine Tabelle.", id.code()));
        }
        let mut ids = ids.to_vec();
        // data points, bus devices, aggregates, segments, stations, plants: the order of the objects that refer to one another
        ids.sort_by_key(|i| match i.kind() {
            ObjectKind::DataPoint => 0,
            ObjectKind::BusDevice => 1,
            ObjectKind::Aggregate => 2,
            ObjectKind::BusSegment => 3,
            ObjectKind::Station => 4,
            _ => 5,
        });
        let n = ids.len();
        self.objects_commit(|p, _| {
            let mut deltas = Vec::new();
            for id in ids {
                deltas.push(p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta);
            }
            Ok((deltas, if n == 1 { "Zeile gelöscht.".to_string() } else { format!("{n} Zeilen gelöscht.") }))
        })
    }

    /// Copies a plant with its aggregates, their bus devices and its data points in one undo step; gives the new plant.
    pub fn engineering_plant_copy(&mut self, plant: ObjectId, code: &str, name: &str) -> Result<(ObjectId, String), String> {
        let ObjectId::Plant(from) = plant else { return Err(format!("{} ist keine Anlage.", plant.code())) };
        let mut made = None;
        let message = self.objects_commit(|p, _| {
            let (new, deltas) = p.copy_plant(from, code, name)?;
            made = Some(ObjectId::from(new));
            let aggregates = p.objects().aggregates.iter().filter(|(_, a)| a.plant == new).count();
            Ok((deltas, format!("Anlage ={} kopiert, {aggregates} Aggregate.", code.trim().trim_start_matches('='))))
        })?;
        Ok((made.ok_or("Die Anlage wurde nicht kopiert.")?, message))
    }

    /// The tables as the sheets of a workbook, or one table as CSV; the first column holds the id of each row.
    pub fn engineering_export(&self, file: &Path, only: Option<&str>) -> Result<String, String> {
        let kinds: Vec<ObjectKind> = match only {
            Some(code) => vec![kind_of(code)?],
            None => TABLE_KINDS.to_vec(),
        };
        let mut sheets = Vec::new();
        for kind in kinds {
            let table = self.engineering_table(kind.code())?;
            let mut rows = vec![std::iter::once("Id".to_string()).chain(table.columns.iter().map(|c| c.label.clone())).collect::<Vec<_>>()];
            rows.extend(table.rows.iter().map(|r| std::iter::once(r.id.code()).chain(r.cells.iter().cloned()).collect()));
            sheets.push(kxcatalog::xlsx::Sheet { name: table.title, rows });
        }
        let rows: usize = sheets.iter().map(|s| s.rows.len() - 1).sum();
        let csv = file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        if csv {
            let [one] = sheets.as_slice() else { return Err("Eine CSV-Datei hält eine Tabelle: erst eine Tabelle wählen.".into()) };
            let mut text = String::from("\u{feff}");
            for r in &one.rows {
                text.push_str(&r.iter().map(|c| kxcatalog::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
                text.push_str("\r\n");
            }
            std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        } else {
            std::fs::write(file, kxcatalog::xlsx_write::write(&sheets)).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        Ok(format!("{rows} Zeilen nach {} geschrieben.", file.display()))
    }

    /// Reads a file to take over: its sheets, which table each looks like and how its columns are read (what was
    /// chosen for the same headers once, else by the names of the headers).
    pub fn engineering_import_read(&self, file: &Path) -> Result<ImportRead, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let memory = memory();
        let mut sheets = Vec::new();
        for (index, sheet) in read_sheets(name, &bytes)?.into_iter().enumerate() {
            let header_row = sheet.rows.iter().position(|r| r.iter().any(|c| !c.trim().is_empty())).unwrap_or(0);
            let headers: Vec<String> = sheet.rows.get(header_row).cloned().unwrap_or_default();
            let known = memory.get(&MappingMemory::signature(&headers)).filter(|c| kind_of(&c.kind).is_ok() && c.mapping.len() == headers.len());
            let by_name = TABLE_KINDS.iter().copied().find(|k| norm(title_of(*k)) == norm(&sheet.name) || norm(k.label()) == norm(&sheet.name));
            let best = TABLE_KINDS.iter().copied().map(|k| (fit(k, &headers), k)).filter(|(n, _)| *n >= 2).max_by_key(|(n, _)| *n).map(|(_, k)| k);
            let (kind, mapping) = match known {
                // what was chosen for these headers before
                Some(c) => (kind_of(&c.kind).ok(), c.mapping.clone()),
                None => {
                    let kind = by_name.or(best);
                    let mapping = match kind {
                        Some(k) => headers.iter().map(|h| key_of_header(k, h).map(str::to_string).unwrap_or_default()).collect(),
                        None => vec![String::new(); headers.len()],
                    };
                    (kind, mapping)
                }
            };
            let data: Vec<&Vec<String>> = sheet.rows.iter().skip(header_row + 1).filter(|r| r.iter().any(|c| !c.trim().is_empty())).collect();
            sheets.push(SheetRead {
                sheet: index,
                name: sheet.name,
                kind: kind.map(|k| k.code().to_string()).unwrap_or_default(),
                header_row,
                headers,
                mapping,
                rows: data.len(),
                sample: data.iter().take(5).map(|r| (*r).clone()).collect(),
            });
        }
        Ok(ImportRead { file: file.display().to_string(), sheets })
    }

    /// Takes the chosen sheets over in one undo step, the tables in the order plants, aggregates … (a row names its
    /// object by its id or its key; other rows are added; nothing is removed), and remembers how the columns were read.
    pub fn engineering_import_apply(&mut self, file: &Path, specs: &[SheetSpec]) -> Result<String, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let sheets = read_sheets(name, &bytes)?;
        let mut work = Vec::new();
        for spec in specs {
            let kind = kind_of(&spec.kind)?;
            let sheet = sheets.get(spec.sheet).ok_or_else(|| format!("Das Blatt {} gibt es in der Datei nicht.", spec.sheet + 1))?;
            let writable: Vec<&str> = columns(kind).into_iter().filter(|c| c.writable).map(|c| c.key).collect();
            let mut inputs = Vec::new();
            for row in sheet.rows.iter().skip(spec.header_row + 1).filter(|r| r.iter().any(|c| !c.trim().is_empty())) {
                let mut input = Input::default();
                for (i, key) in spec.mapping.iter().enumerate() {
                    let text = row.get(i).map(String::as_str).unwrap_or_default();
                    if key == ID_KEY {
                        input.id = ObjectId::from_code(text.trim());
                    } else if writable.contains(&key.as_str()) {
                        input.cells.push((key.clone(), text.to_string()));
                    }
                }
                inputs.push(input);
            }
            work.push((kind, sheet.name.clone(), spec, inputs, sheet.rows.get(spec.header_row).cloned().unwrap_or_default()));
        }
        work.sort_by_key(|(kind, ..)| rank(*kind));
        let message = self.objects_commit(|p, schematic| {
            let mut deltas: Vec<Delta> = Vec::new();
            let (mut added, mut changed, mut same) = (0, 0, 0);
            for (kind, sheet, _, inputs, _) in &work {
                let articles = (*kind == ObjectKind::Aggregate).then(super::engineering::article_source);
                let done = p.upsert_rows_with_articles(schematic, *kind, inputs, articles.as_ref().map(|a| a as &dyn kxcatalog::repository::Articles)).map_err(|e| format!("{sheet}: {e}"))?;
                added += done.added.len();
                changed += done.changed;
                same += done.same;
                deltas.extend(done.deltas);
            }
            Ok((deltas, format!("{added} angelegt, {changed} geändert, {same} unverändert.")))
        })?;
        for (kind, _, spec, _, headers) in &work {
            // the memory only helps the next import: a folder that cannot be written does not undo this one
            let _ = remember(headers, Chosen { kind: kind.code().into(), mapping: spec.mapping.clone() });
        }
        Ok(message)
    }
}

/// The commands of the tables as the UI calls them: the answer carries the state after the change.
impl Workspace {
    pub(crate) fn engineering_answer(&self, done: Result<String, String>) -> CommandOut {
        match done {
            Ok(message) => out(self, true, message, vec![]),
            Err(e) => out(self, false, e, vec![]),
        }
    }

    pub fn engineering_cells(&mut self, cells: Vec<CellIn>) -> CommandOut {
        let done = self.doc.engineering_cells_set(cells);
        self.engineering_answer(done)
    }

    pub fn engineering_rows(&mut self, kind: &str, rows: Vec<Vec<(String, String)>>) -> CommandOut {
        let done = self.doc.engineering_rows_add(kind, rows).map(|(_, message)| message);
        self.engineering_answer(done)
    }

    pub fn engineering_remove(&mut self, ids: Vec<ObjectId>) -> CommandOut {
        let done = self.doc.engineering_rows_remove(&ids);
        self.engineering_answer(done)
    }

    pub fn engineering_copy(&mut self, plant: ObjectId, code: &str, name: &str) -> CommandOut {
        let done = self.doc.engineering_plant_copy(plant, code, name).map(|(_, message)| message);
        self.engineering_answer(done)
    }

    pub fn engineering_import(&mut self, file: &Path, specs: &[SheetSpec]) -> CommandOut {
        let done = self.doc.engineering_import_apply(file, specs);
        self.engineering_answer(done)
    }
}
