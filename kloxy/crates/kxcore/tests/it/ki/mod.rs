//! Tools and flows of the AI (without model and without network).

/// Guard against a hanging answer from the local test server; generous, because the parallel run can load the machine fully.
pub(super) const ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

mod ablauf;
mod agenten;
mod artikel;
mod aufbau;
mod auftraege;
mod befehle;
pub(crate) mod both;
mod cables;
mod chat;
mod context;
mod delegated;
mod engineering;
mod forms;
mod geraetetyp;
mod listen;
mod messlatte;
mod pfade;
mod project_objects;
mod projekt;
mod protokoll;
mod public_planning;
mod queries;
mod replay;
pub(crate) use replay::user_note;
mod revisions;
mod rights;
mod skripte;
mod standard;
mod stores;
mod symbole;
mod tageskosten;
mod team;
mod typicals;
mod vorschlag;
mod werkzeuge;
mod zentrale;
