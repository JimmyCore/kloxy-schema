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
pub(crate) use kloxy::symbol as test_symbol;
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
pub(crate) mod solution;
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
    w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, make)).unwrap_or_else(|e| panic!("edit on sheet {page}: {e:?}")).value.new
}

/// The EWF project `ewf` read afresh through the adapter, as a kloxy schematic of its own (not the twin the project may
/// have); hold the folder as `_t`.
pub(crate) fn ewf_read(ewf: &std::path::Path) -> (kxtest::Temp, kxkxp::store::Project) {
    let t = kxtest::Temp::new("ewf-read");
    let to = t.join("read.kxs");
    kxadapter::ewf::convert_project(ewf, &to).unwrap_or_else(|e| panic!("{e}"));
    let k = kxadapter::ewf::open_kxs(&to, None).unwrap_or_else(|e| panic!("{e}"));
    (t, k)
}

/// The model of sheet `page` of the EWF project `ewf`, read afresh through the adapter.
pub(crate) fn ewf_model(ewf: &std::path::Path, page: i64) -> std::sync::Arc<kxmodel::Sheet> {
    use kxmodel::edit::{Book, Store};
    let (_t, mut k) = ewf_read(ewf);
    let sheet = k.open_sheet(page).unwrap_or_else(|| panic!("sheet {page}"));
    Store::sheet(&k, sheet).expect("the model of the sheet")
}

/// Put a coil and its linked contact on different sheets.
pub(crate) fn mirrored_contact(w: &mut kxcore::Workspace) {
    use kxmodel::edit::{Edit, Splice, Symbol};
    let symbol = w.doc.book.search("sch\u{fc}tz -11", false, 3).first().unwrap().id.clone();
    for (page, name) in [(102, symbol), (103, "ET1002".into())] {
        let tag = if page == 102 { "-K50".to_string() } else { w.doc.model(102).unwrap().devices.iter().find(|d| d.text(&kxmodel::Field::Source).is_some()).unwrap().tag().trim().to_string() };
        apply_edit(w, page, |sheet| Edit::Place { sheet, symbol: Symbol::Named(name), at: [1400.0, 500.0], tag: Some(tag), turn: vec![], splice: Splice::default() });
    }
}
