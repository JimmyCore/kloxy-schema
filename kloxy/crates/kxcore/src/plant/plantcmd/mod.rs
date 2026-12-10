//! Insert a typical, rename a unit and the folder tree of the pages as core commands. The domain logic is in
//! `kxsdk::{principle::typical, plant::rename, project::folders}`; here are the data for the windows, the arguments and the undo rules.
//!
//! * `pr.typical`: `typ=<id>;anlage=H12;blatt=24` and the spot: `x=..;y=..` (origin lower left) or `mitte=x,y`
//!   (the pointer is the middle). Without a spot it sits lower left at (90, 260). One undo step for page and model,
//!   afterwards the typical is selected (movable). Only on principle pages.
//! * `pr.rename`: `id=<unit>;nummer=5;name=Umwälzpumpe`. One undo step for column titles and model; the old
//!   number is not given again.
//! * `proj.folders`: folders of the pages (`<Name>.schemagpt/ordner.json`, not in the schematic, not in the undo history),
//!   `aktion=neu|intelligent|umbenennen|loeschen|verschieben|blatt_dazu|blatt_weg|blatt_umlegen|regel|standard|abgleich`.

mod folders;
mod rename;
mod typical;

pub use folders::{folders_cmd, FolderNode, FolderPage, FolderTree};
pub use rename::{rename_cmd, rename_info, rename_preview, AggRow, RenameEdit, RenameInfo, RenamePreview};
pub(crate) use typical::princ_templates;
pub use typical::{tool_typical, typical_cmd, typical_list, TypicalInfo, TypicalList};
