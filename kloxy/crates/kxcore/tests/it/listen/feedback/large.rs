//! Exercise the native lazy reader on an isolated project. No timing threshold.
use serde_json::{json, Value};
pub(super) fn collect() -> Value {
    let temp = kxtest::Temp::new("bounded-native-read");
    let _settings = kxcore::settings::SettingsHere::enter();
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("company"));
    drop(kxcore::jobs::open_training_copy(temp.path(), "scale", "h01-ch").unwrap());
    let dir = temp.path().join("scale/Project.kxs");
    let open = || kxkxp::Folder::open(&dir).unwrap();
    let mut folder = open();
    let first = folder.data.project.sheets[0].id;
    let mut blank = folder.read(first).unwrap().clone();
    blank.items.clear();
    for i in folder.data.project.sheets.len()..500 {
        let id = 10000 + i as u32;
        let number = i64::from(id);
        blank.head.id = id;
        blank.head.number = number;
        folder.data.project.sheets.push(kxkxp::file::SheetEntry { id, number });
        folder.put_sheet(blank.clone());
    }
    folder.save().unwrap();
    drop(folder);
    let file = dir.with_extension("kxp");
    let original = crate::projekt::twin::snapshot(dir.parent().unwrap());
    let draft = kxcore::jobs::ProjectDraft::open(&file).unwrap();
    let base = draft.revision();
    let job = draft.session(&base).unwrap();
    let id = job.info()["drawings"][0]["id"].clone();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let operations = vec![json!({"op":"rename","drawing":id,"name":"Pending"}), json!({"op":"history"})];
    let staged = kxcore::ai::worker::native::stage_batch(job, operations, stop.clone(), |op| {
        if op == kxcore::jobs::NativeAccess::History {
            stop.store(true, std::sync::atomic::Ordering::Release);
        }
        true
    });
    let cancelled = staged.is_err() && stop.load(std::sync::atomic::Ordering::Acquire);
    drop(staged);
    let unchanged = crate::projekt::twin::changed(&original, &crate::projekt::twin::snapshot(dir.parent().unwrap())).is_empty() && kxcore::jobs::ProjectDraft::open(&file).unwrap().revision() == base;
    let mut reader = open();
    let count = reader.data.project.sheets.len();
    let before = reader.loaded_sheets().count();
    let last = reader.data.project.sheets.last().unwrap().id;
    let next = reader.read(last).unwrap().head.next_id;
    reader.sheet(last).unwrap().head.next_id += 1;
    drop(reader);
    let mut reader = open();
    assert_eq!(reader.read(last).unwrap().head.next_id, next);
    let loaded = reader.loaded_sheets().count();
    reader.sheet(last).unwrap().head.next_id += 1;
    let saved = reader.save().unwrap();
    assert!(saved.removed.is_empty() && saved.renamed.is_empty());
    drop(reader);
    assert_eq!(open().read(last).unwrap().head.next_id, next + 1);
    json!({"sheets":count,"initial":before,"loaded":loaded,"written":saved.written.len(),"cancelled":cancelled,"unchanged":unchanged})
}
pub(super) fn consistent(result: &Value) -> bool {
    result == &json!({"sheets":500,"initial":0,"loaded":1,"written":1,"cancelled":true,"unchanged":true})
}
