//! Lists of a project. List sheets come in two kinds: *list objects* (EWF `List`: contents, bill of materials,
//! terminal plan, cable list, cabinet; their rows follow the project, `refresh_lists`) and *table sheets* of text and
//! lines (device list, I/O list, parts list; replaced when written again). Lists as tables point each row at its
//! devices; a change in the table goes through the same session functions as the properties on the sheet.

mod columns;
mod data;
mod edit;
mod export;
mod kinds;
mod overview;
mod sheets;

pub use columns::{columns, headers, unresolved, Column, ListColumns, Source, LISTS};
pub use data::{data, designation, io_data, table, IoEntry, ListData, RowRef};
pub use edit::{apply_set, plan_set, ListField, SetPlan};
pub use export::{csv_text, device_spec, io_spec, write_csv, write_xlsx};
pub use kinds::{kind_by_id, list_kinds, ListKindInfo, NOT_A_PROJECT};
pub use overview::{overview, FamilyStat, ListObj, ListOverview, ListSheet};
pub use sheets::{add_sheet, template_page, templates, SheetSource};
