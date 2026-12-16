//! The sample project opened for the AI and sheet tests.

use kxagents::agents::Store;
use kxcore::settings::SettingsHere;
use kxcore::Workspace;
use kxmodel::Sheet;
use std::sync::Arc;

/// The sheet the tests work on.
pub(crate) const PAGE: i64 = 102;

/// Runs `body` on a working copy of the sample project, opened as its kloxy twin, with no stored agents or tasks.
pub(crate) fn on_sample<T>(tag: &str, body: impl Fn(Workspace) -> T) -> T {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle(&format!("both-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.doc.is_open() && w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    body(without_agents(w))
}

/// Like [`on_sample`], with the sample converted once into a kloxy schematic of its own: no EWF project is written back
/// when saving.
pub(crate) fn on_kloxy_sample<T>(tag: &str, body: impl Fn(Workspace) -> T) -> T {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle(&format!("kxs-{tag}"));
    body(without_agents(crate::projekt::kxs_of(p.path())))
}

fn without_agents(mut w: Workspace) -> Workspace {
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w
}

pub(crate) fn model(w: &Workspace) -> Arc<Sheet> {
    w.doc.model(PAGE).unwrap()
}

/// A new AI task working on `PAGE`.
pub(crate) fn ai_task(w: &mut Workspace) -> u64 {
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = PAGE;
    z
}
