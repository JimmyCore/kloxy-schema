//! The sample project opened on both stores, for tests that hold the same on EWF and on its kloxy twin.

use kxagents::agents::Store;
use kxcore::settings::SettingsHere;
use kxcore::Workspace;
use kxmodel::Sheet;
use serde_json::json;
use std::sync::Arc;

/// The sheet the tests work on.
pub(crate) const PAGE: i64 = 102;

/// Runs `body` on a working copy of the sample project, opened on `PAGE`: once as an EWF project and once as its kloxy
/// twin. The same assertions hold on both; what `body` returns is for the caller to compare between the two.
pub(crate) fn on_both<T>(tag: &str, body: impl Fn(Workspace) -> T) -> (T, T) {
    let _settings = SettingsHere::enter();
    let mut out = Vec::new();
    for kloxy in [false, true] {
        kxcore::settings::update(&json!({ "sheet": { "work_on_kloxy": kloxy } })).expect("settings");
        let p = kxtest::Projekt::mehrzweckhalle(&format!("both-{tag}-{}", if kloxy { "kxs" } else { "ewf" }));
        let mut w = Workspace::open(p.path());
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        assert_eq!(w.doc.kloxy.is_some(), kloxy);
        w.ai.agents = Store::default();
        w.ai.store_path = None;
        w.ai.tasks_dir = None;
        if let Some(s) = w.doc.session.as_mut() {
            s.ensure_loaded(PAGE).unwrap();
        }
        out.push(body(w));
    }
    let kloxy = out.pop().expect("kloxy run");
    (out.pop().expect("EWF run"), kloxy)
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
