//! Lists, evaluations, revisions and project data: everything that derives documents, tables and company master
//! data from the project (lists, revisions, macros, cabinet, articles, terms, output).

pub mod articles;
pub mod attributes;
pub mod buildings;
pub mod cabinet;
mod company;
pub mod cores;
pub(crate) mod devicescopes;
pub mod documents;
pub mod engineering;
pub mod evaluations;
pub mod formedit;
pub mod kloxy;
pub mod listcells;
pub mod listdefs;
pub mod listrows;
pub mod lists;
pub mod listtable;
pub mod macros;
pub(crate) mod offerdevices;
pub mod offers;
pub mod orders;
pub mod output;
pub mod parties;
pub(crate) mod pathguard;
pub mod projdata;
pub mod projecttree;
mod projsettings;
pub mod projtrans;
pub mod recent;
pub mod revisions;
pub(crate) mod revrelease;
pub mod revview;
pub mod solution;
pub mod terms;
pub mod versions;
