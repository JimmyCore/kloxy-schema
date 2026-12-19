//! The revision folder of a kloxy schematic: the state kept as files, the old state opened, the change list against the
//! open state, and the release files.

use kxdocs::revisions::{kloxy, RevisionFolder};
use kxkxp::io::{folder_files, Files};
use kxmodel::edit::{Book, Edit, Store};
use std::path::PathBuf;

/// Opens an unpacked schematic as the app does, without symbol libraries.
fn open_plain(dir: &std::path::Path) -> Result<kxkxp::store::Project, String> {
    kxadapter::ewf::open_kxs(dir, None)
}

/// The sample converted into a kloxy schematic, with its revision folder started.
fn started(tag: &str) -> (kxtest::Projekt, PathBuf, RevisionFolder) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let dir = p.dir().join("Halle.kxs");
    kxadapter::ewf::convert_project(p.path(), &dir).expect("converted");
    let f = RevisionFolder::beside(&dir).expect("folder beside the schematic");
    f.start(&dir).expect("start");
    (p, dir, f)
}

#[test]
fn start_keeps_the_files_of_the_schematic_as_the_base_state() {
    let (_p, dir, f) = started("kxcore-revkx-start");
    let st = f.store().unwrap();
    assert_eq!((st.revisions.len(), st.revisions[0].frozen), (1, true));
    let snap = f.dir().join("snapshots").join("r001");
    assert_eq!(kloxy::read_snapshot(&snap).unwrap(), folder_files(&dir).unwrap(), "every file, also those in a folder");
    assert!(snap.join("project.json.z").is_file() && snap.join("sheets").is_dir());
    assert_eq!(f.start(&dir).unwrap_err(), "Die Revisionsverwaltung läuft schon.");
}

#[test]
fn a_snapshot_is_put_back_as_the_files_it_was_made_of() {
    let (_p, dir, f) = started("kxcore-revkx-restore");
    let before = folder_files(&dir).unwrap();
    let snap = f.dir().join("snapshots").join("r001");
    let other = kxtest::Temp::new("kxcore-revkx-restore-out");
    kloxy::extract_snapshot(&snap, &other.join("x")).unwrap();
    assert_eq!(folder_files(&other.join("x")).unwrap(), before);
    // the schematic changed, a sheet is added: restoring removes what the state did not have
    let sheet = before.keys().find(|n| n.starts_with("sheets/")).cloned().unwrap();
    std::fs::write(dir.join(&sheet), b"{}\n").unwrap();
    std::fs::write(dir.join("sheets").join("999.jsonl"), b"{}\n").unwrap();
    assert_ne!(folder_files(&dir).unwrap(), before);
    kloxy::restore_snapshot(&snap, &dir).unwrap();
    assert_eq!(folder_files(&dir).unwrap(), before);
    // a damaged snapshot is an error, an empty one too
    let empty = other.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert!(kloxy::read_snapshot(&empty).is_err());
    let broken = other.join("broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("project.json.z"), b"not zlib").unwrap();
    assert!(kloxy::read_snapshot(&broken).is_err());
}

#[test]
fn the_changes_against_the_released_state_name_the_sheets_that_changed() {
    let (_p, dir, f) = started("kxcore-revkx-changes");
    let new = kxadapter::ewf::open_kxs(&dir, None).unwrap();
    let (old, tmp) = f.old_kloxy("r001", &open_plain).unwrap();
    assert!(kloxy::changes(&old, &new, &[]).is_empty(), "nothing changed");
    let _ = std::fs::remove_dir_all(&tmp);

    // a device removed from one sheet, a text reworded on another
    let mut new = kxadapter::ewf::open_kxs(&dir, None).unwrap();
    let (page, device) = new
        .sheets()
        .iter()
        .find_map(|s| {
            let m = new.sheet(new.sheet_numbered(s.number)?)?;
            m.devices.first().map(|d| (s.number, d.symbol))
        })
        .expect("a device");
    let id = new.sheet_numbered(page).unwrap();
    new.apply(&Edit::Delete { sheet: id, ids: vec![device] }).unwrap();
    let (old, tmp) = f.old_kloxy("r001", &open_plain).unwrap();
    let list = kloxy::changes(&old, &new, &[]);
    assert!(!list.is_empty() && list.iter().all(|c| c.page == page), "{list:?}");
    assert!(list.iter().any(|c| c.kind == "entfallen" && c.old_box.is_some() && c.new_box.is_none()), "{list:?}");
    assert!(kloxy::changes(&old, &new, &[page]).is_empty(), "a skipped sheet is left out");

    // the list in the store: refreshed again it keeps what was written by hand and an entry taken out of the table
    f.begin("Test", None, None).unwrap();
    let mut st = f.store().unwrap();
    let n = f.refresh_in_kloxy(&new, &mut st, &open_plain).unwrap();
    assert_eq!(n, list.len());
    let open = st.revisions.len() - 1;
    st.revisions[open].changes[0].excluded = true;
    f.write(&st).unwrap();
    f.add_manual_if(|n| n == page, page, "von Hand", None).unwrap();
    assert!(f.add_manual_if(|_| false, 777, "x", None).is_err(), "a sheet that does not exist");
    let mut st = f.store().unwrap();
    f.refresh_in_kloxy(&new, &mut st, &open_plain).unwrap();
    let kept = &st.revisions[open].changes;
    assert!(kept.iter().any(|c| c.manual && c.what == "von Hand") && kept.iter().any(|c| c.excluded), "{kept:?}");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_release_swaps_the_state_in_and_undo_puts_the_files_back() {
    let (_p, dir, f) = started("kxcore-revkx-release");
    f.begin("", None, None).unwrap();
    let before = folder_files(&dir).unwrap();
    let mut files = f.release_begin("r002", &dir).unwrap();
    let sheet = before.keys().find(|n| n.starts_with("sheets/")).cloned().unwrap();
    std::fs::write(dir.join(&sheet), b"{}\n").unwrap();
    files.swap_in().unwrap();
    let released: Files = kloxy::read_snapshot(&f.dir().join("snapshots").join("r002")).unwrap();
    assert_eq!(released, folder_files(&dir).unwrap(), "the released state is what the schematic holds");
    assert!(files.undo().is_empty());
    assert_eq!(folder_files(&dir).unwrap(), before);
    let snaps: Vec<String> = std::fs::read_dir(f.dir().join("snapshots")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(snaps, vec!["r001".to_string()], "no leftovers");
}

#[test]
fn delivery_interrupted_workshop_swap_restores_the_drawing_and_removes_the_unreleased_issue() {
    let (_p, dir, f) = started("delivery-interrupted");
    f.begin("Werkstatt", None, None).unwrap();
    let before = folder_files(&dir).unwrap();
    let mut files = f.release_begin("r002", &dir).unwrap();
    let sheet = before.keys().find(|n| n.starts_with("sheets/")).unwrap();
    std::fs::write(dir.join(sheet), b"{}").unwrap();
    files.swap_in_with_issue(Some(b"uncommitted issue")).unwrap();
    std::mem::forget(files);
    let snapshot = f.dir().join("snapshots").join("r002");
    assert!(snapshot.join("Werkstatt.zip").is_file());
    assert!(f.workshop("r002").is_err());
    let store = f.store().unwrap();
    f.recover(&store, &dir).unwrap();
    assert_eq!(folder_files(&dir).unwrap(), before);
    assert!(!snapshot.exists());
    assert!(f.release_ready(&store).is_ok());
}

#[test]
fn an_interrupted_release_of_a_kloxy_schematic_is_taken_back() {
    let (_p, dir, f) = started("kxcore-revkx-crash");
    f.begin("", None, None).unwrap();
    let before = folder_files(&dir).unwrap();
    let files = f.release_begin("r002", &dir).unwrap();
    std::mem::forget(files);
    let sheet = before.keys().find(|n| n.starts_with("sheets/")).cloned().unwrap();
    std::fs::write(dir.join(&sheet), b"half written").unwrap();
    let st = f.store().unwrap();
    assert!(f.release_ready(&st).unwrap_err().contains("r002"));
    let (ids, n) = f.recover(&st, &dir).unwrap();
    assert_eq!((ids, n > 0), (vec!["r002".to_string()], true));
    assert_eq!(folder_files(&dir).unwrap(), before);
    assert!(f.release_ready(&st).is_ok());
}
