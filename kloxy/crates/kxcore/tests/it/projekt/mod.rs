//! The project as a whole: data, settings, structure, tags, search, references, checks, sheet layout.

mod addressbook;
mod attributes;
mod baum;
mod company_logo;
mod company_standard;
mod csv;
mod daten;
mod documents;
mod einschalten;
mod einstellungen;
mod export;
mod fixed_rules;
mod fixes;
mod follow_texts;
mod form_editor;
mod form_texts;
mod gates;
mod gebaeude;
mod kennzeichnung;
mod kennzeichnung_hand;
mod kennzeichnung_last;
mod kloxy;
mod kloxy_locks;
mod kloxy_makro;
mod kloxy_scale;
mod kloxy_undo;
mod kontextmenue;
mod kopf_beide;
mod norm;
mod norm_rules;
mod offers;
mod orders;
mod pages;
mod pipeline;
mod pipeline_layers;
mod problems;
mod projdata_fields;
mod pruefungen;
mod registry;
mod registry_firm;
mod release_marks;
mod revisions;
mod save;
mod setting_effect;
mod settings_ratchet;
mod sheet_forms;
mod sheet_layout;
mod solution;
mod struktur;
mod suche;
mod templates;
mod title_fields;
pub(crate) mod twin;
pub(crate) mod twin_commands;
mod twin_prinzip;
mod twin_schrank;
mod twin_sheet;
mod users;
mod verweise;
mod xref_findings;

/// The EWF project at `path` converted to a KXS schematic next to it (`.kxs` instead of `.ewf`), opened as that.
pub(crate) fn kxs_of(path: &std::path::Path) -> kxcore::Workspace {
    let to = path.with_extension("kxs");
    kxadapter::ewf::convert_project(path, &to).unwrap_or_else(|e| panic!("{e}"));
    let w = kxcore::Workspace::open(&to);
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    w
}

/// Applies the edit `make` builds for the sheet `page` through the store-neutral write path, as one undo step, and gives
/// the ids it added.
pub(crate) fn apply_edit(w: &mut kxcore::Workspace, page: i64, make: impl FnOnce(kxmodel::SheetId) -> kxmodel::edit::Edit) -> Vec<kxmodel::ElementId> {
    w.doc.edit(page, |s| kxsdk::ops::apply(s, page, make)).unwrap_or_else(|e| panic!("edit on sheet {page}: {e:?}")).value.new
}
