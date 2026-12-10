//! Revisions of a schema: index scheme, frozen snapshots, change detection
//! against a snapshot, and the generated change sheet.
//!
//! Nothing here changes what EWF stores except through functions the
//! caller invokes explicitly (page index via `set_page_settings`, the
//! change sheet is an ordinary page of text objects).

mod boxes;
mod changes;
mod devices;
mod diff;
mod index;
mod sheet;
mod snapshot;

pub use changes::{Change, ChangeKind};
pub use diff::diff_docs;
pub use index::IndexScheme;
pub use sheet::SheetRevision;
pub use snapshot::{extract_snapshot, restore_snapshot, write_snapshot};
