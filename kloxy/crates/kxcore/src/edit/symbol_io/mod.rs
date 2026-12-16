//! Symbol import and export.
//!
//! * **Export** (`export`): a library, sector, group or symbol as a `.kloxysym` package (ZIP with the `.ewl` folder
//!   including `_index.txt`, plus `_kloxy.json` with origin, pins and checksums) or as an `.ewl` folder that EWF reads.
//! * **Import** (`source`, `target`, `import`): a package, an `.ewl` folder (a customer's library), a single `.ews` or
//!   the symbols embedded in the open project (`Ext` of the sheets: for customer schematics without a library). First
//!   the preview with conflicts (same id: new number, replace, skip), then writing. Target: a new library in the
//!   company folder (ids stay, so projects find their symbols again) or a group of a company library.
//! * **Drawing** (`drawing`): DXF and SVG as shapes for the drawing area of the symbol editor.
//!
//! `kxewf::symio` and `kxprint::drawimport` read and write the files; selection, target and rules live here.

mod drawing;
mod export;
mod import;
mod package;
mod source;
mod target;

pub use drawing::{import_drawing, DrawingImport, DRAWING_MAX};
pub use export::{export_symbols, ExportResult, ExportScope};
pub use import::{import_apply, import_preview, ImportAction, ImportChoice, ImportPlan, ImportResult, ImportRow};
pub use package::{PackageManifest, PackedSymbol, PACKAGE_EXT};
pub use source::ImportSource;
pub use target::{is_writable, ImportTarget};
