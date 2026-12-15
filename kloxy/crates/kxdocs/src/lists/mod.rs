//! Lists of a project. List sheets come in two kinds: *list objects* (EWF `List`: contents, bill of materials,
//! terminal plan, cable list, cabinet; their rows follow the project, `refresh_lists`) and *table sheets* of text and
//! lines (device list, I/O list, parts list; replaced when written again). Lists as tables point each row at its
//! devices; a change in the table goes through the same session functions as the properties on the sheet.

pub(crate) mod data;
mod def;
mod edit;
pub(crate) mod engine;
mod export;
mod kinds;
mod library;
mod overview;
mod pdf;
mod records;
mod sheets;
mod tablesheets;
mod terminals;

pub use data::{data, data_def, data_of, designation, ewf_edit, io_data, io_data_with, preview, preview_of, preview_problems, preview_runs, records_of, IoEntry, ListData, Preview, RowRef};
pub use def::{shipped, shipped_def, ColumnDef, Cond, DefError, Format, IfValue, ListDef, Lookup, Output, SheetColumn, SortKey, Subtotal, Test, Total, Value};
pub use edit::{apply_cells, apply_set, plan_cells, plan_set, CellRefusal, CellSet, ListField, SetPlan};
pub use engine::{run, Record, Val};
pub use export::{csv_text, device_spec, io_spec, write_csv, write_xlsx};
pub use kinds::{kind_by_id, list_kinds, ListKindInfo, NOT_A_PROJECT};
pub use library::{entries, entry, fields_of, new_id, presets, problems, remove, save, subjects, unknown_attributes, valid_id, DefDirs, DefEntry, FieldChoice, Origin, SubjectChoice, FOLDER};
pub use overview::{overview, overview_of, FamilyStat, ListObj, ListOverview, ListSheet, OverviewSource};
pub use pdf::{table_pages, table_pdf, PdfSheets};
pub use records::field_data;
pub use records::{
    cable_records, conductor_records, core_records, data_point_records, device_records, list_subjects, needs_potentials, numbering, project_article_records, project_subject_records, records,
    sheet_records, typed_cables, with_project_objects, AssignedCore, SheetRow, Sources, ATTRIBUTE, NO_PROJECT_FILE,
};
pub use sheets::{add_sheet, template_page, templates, SheetSource};
pub use tablesheets::{numbers_of, write_table_sheets};
pub use terminals::{sheet_function_records, terminal_records};

/// The headers of a shipped list; empty for a kind without a definition.
pub fn headers(kind: &str) -> Vec<String> {
    shipped_def(kind).map(ListDef::headers).unwrap_or_default()
}

/// A list from its definition: the records of its subject, filtered, grouped, sorted and written into cells. `pot`:
/// the potentials of the project, when the subject [`needs_potentials`].
pub fn list(s: &kxewf::session::Session, pot: Option<&kxewf::session::nets::Potentials>, src: Sources, def: &ListDef) -> Result<ListData, String> {
    let subject = def.subject().map_err(|e| e.to_string())?;
    let recs = records(s, pot, src, subject)?;
    Ok(data::ewf_edit(run(def, &recs)))
}
