//! Project documents without the workspace: what is derived from a project and kept beside it (revisions and their
//! snapshots). Functions work on a `Session` and on paths; undo steps, saving and answers to the UI are the caller's.

pub mod revisions;
pub mod versions;
