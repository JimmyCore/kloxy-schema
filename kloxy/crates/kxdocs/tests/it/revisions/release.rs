//! The release files on disk: backup, swap, undo, and taking back an interrupted release.

use kxdocs::revisions::RevisionFolder;

fn read_all(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> =
        std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().is_file()).map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read(e.path()).unwrap())).collect();
    v.sort();
    v
}

#[test]
fn undo_puts_the_schema_files_and_the_old_state_back() {
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-rel-undo");
    let f = RevisionFolder::beside(p.path()).unwrap();
    f.start(p.path()).unwrap();
    let before = read_all(p.path());
    let mut files = f.release_begin("r001", p.path()).unwrap();
    let main = std::fs::read_dir(p.path()).unwrap().flatten().find(|e| e.path().is_file()).unwrap().path();
    std::fs::write(&main, b"changed").unwrap();
    files.swap_in().unwrap();
    assert!(files.undo().is_empty());
    assert_eq!(read_all(p.path()), before);
    let snaps: Vec<String> = std::fs::read_dir(f.dir().join("snapshots")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(snaps, vec!["r001".to_string()], "no leftovers");
}

#[test]
fn an_interrupted_release_blocks_the_next_and_is_taken_back() {
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-rel-crash");
    let f = RevisionFolder::beside(p.path()).unwrap();
    f.start(p.path()).unwrap();
    f.begin("", None, None).unwrap();
    let before = read_all(p.path());
    // crash after the backup: the files are left as they are
    let files = f.release_begin("r002", p.path()).unwrap();
    std::mem::forget(files);
    let main = std::fs::read_dir(p.path()).unwrap().flatten().find(|e| e.path().is_file()).unwrap().path();
    std::fs::write(&main, b"half written").unwrap();
    let st = f.store().unwrap();
    assert!(f.release_ready(&st).unwrap_err().contains("r002"));
    assert!(f.info().interrupted);
    let (ids, n) = f.recover(&st, p.path()).unwrap();
    assert_eq!(ids, vec!["r002".to_string()]);
    assert!(n > 0);
    assert_eq!(read_all(p.path()), before);
    assert!(f.release_ready(&st).is_ok());
    assert_eq!(f.recover(&st, p.path()).unwrap_err(), "Keine unterbrochene Freigabe: nichts wiederherzustellen.");
}
