//! Writing symbols (`.ews`) and symbol libraries (`.ewl` folders) in EWF's own format.
//!
//! Format as read from EWF's libraries (EWF 6):
//! * 256 byte header: `\0\0\x01\0xSymv100STRP\n` + date, number, author, program, copyright,
//!   system, user lines, padded with `\0`; then `PREVIEW pdf` / `END` (empty preview).
//! * `GRAPHIC`: `symbol <id>`, `secs` (seconds since 1904), `kind`, `unit pt`, `scale 0`, `frame`,
//!   `name`, `stream` + drawing (`pt 0 0`, `Line`, `Rect`, `Oval`, texts with `rect` + `Text N`), `End`.
//! * `OBJECTS n`: `Obj Symb` (kind, rect = frame, `typ <group>`), then the text fields (`sKen`,
//!   `sOrt`, `sTyp`, `sBez`, `sTx1` …, `sLge`) and the connections `sAns` (`pt`, `kind` = running
//!   index, label `text N`). Style values in the list are sticky; every object here states its own.
//! * `TYPES n` with the article group placeholder.
//! * Library folder: `_index.txt` with `SECTORS`, per sector `GROUPS`, per group `SYMBOLS` (`item`).
//!   Symbol id = sector code + group code + item (`FHB001`).
//!
//! Symbols written here have not been opened in a real EWF yet (Mac test list).

mod bytes;
mod fromfile;
mod library;
mod spec;

pub use bytes::{graphic_bytes, symbol_bytes};
pub(crate) use bytes::{header, now};
pub use fromfile::spec_from_file;
pub(crate) use fromfile::FIELD_KINDS;
pub use library::{drop_groups, drop_items, read_groups, read_items, save_symbol, write_library, GroupSpec, MANIFEST};
pub(crate) use library::{read_text, timeless};
pub use spec::{DrawText, FieldSpec, PinSpec, SymbolSpec};
