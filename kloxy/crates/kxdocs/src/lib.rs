//! Project documents without the workspace: what is derived from a project and kept beside it: revisions, versions,
//! lists, evaluations and the article master. Functions work on the store traits and on paths; undo steps, saving and answers to the UI are the caller's.

pub mod articles;
pub mod blocks;
pub mod cabinet;
pub mod evaluations;
pub mod function_output;
pub mod lists;
pub mod offers;
pub mod project;
pub mod revisions;
pub mod revview;
pub mod versions;

pub mod ga;
