//! The version folder: first version, recording changes, tags, side branches, loading and putting files back.

use kxdocs::versions::{self as ver, Files, Note, VerKind, VersionFolder, SIDECAR};
use kxewf::session::Session;

/// A project folder with two schema files and an empty version folder beside it.
fn setup(tag: &str) -> (kxtest::Temp, VersionFolder) {
    let t = kxtest::Temp::new(tag);
    std::fs::create_dir_all(t.join("proj")).unwrap();
    std::fs::write(t.join("proj/main.ewm"), b"main").unwrap();
    std::fs::write(t.join("proj/1.ewd"), b"sheet one").unwrap();
    std::fs::write(t.join("proj/notes.txt"), b"not part of the schema").unwrap();
    let f = VersionFolder::inside(&t.join("side"));
    (t, f)
}

fn files(t: &kxtest::Temp) -> Files {
    ver::disk_files(&t.join("proj"), Some(b"{}".to_vec())).unwrap()
}

#[test]
fn disk_files_take_only_schema_files_and_the_plant_model() {
    let (t, _f) = setup("kxdocs-ver-disk");
    let names: Vec<String> = files(&t).into_keys().collect();
    assert_eq!(names, ["1.ewd", "main.ewm", SIDECAR]);
}

#[test]
fn first_version_takes_the_users_text_when_nothing_changed() {
    let (t, f) = setup("kxdocs-ver-root");
    let mut st = f.read().unwrap();
    assert!(st.versions.is_empty());
    let root = f.add_root(&mut st, &files(&t)).unwrap();
    let v = f.commit(&mut st, Some(root.clone()), Note::new(VerKind::Stand, "Anfang", "Du"), &files(&t)).unwrap().unwrap();
    assert_eq!((v.id.as_str(), v.kind, v.message.as_str()), (root.id.as_str(), VerKind::Stand, "Anfang"));
    let st = f.read().unwrap();
    assert_eq!(st.versions.len(), 1);
    assert_eq!(st.head.as_deref(), Some(root.id.as_str()));
}

#[test]
fn a_change_is_a_new_version_on_the_head_and_no_change_is_none() {
    let (t, f) = setup("kxdocs-ver-change");
    let mut st = f.read().unwrap();
    let root = f.add_root(&mut st, &files(&t)).unwrap();
    std::fs::write(t.join("proj/1.ewd"), b"sheet one, changed").unwrap();
    std::fs::write(t.join("proj/2.ewd"), b"sheet two").unwrap();
    let v = f.commit(&mut st, None, Note::new(VerKind::Stand, "zwei Blätter", "Du"), &files(&t)).unwrap().unwrap();
    assert_eq!(v.parents, vec![root.id.clone()]);
    assert_eq!(v.pages, [1, 2]);
    assert!(!v.project);
    assert_eq!(f.read().unwrap().head.as_deref(), Some(v.id.as_str()));
    assert!(f.commit(&mut st, None, Note::new(VerKind::Stand, "nochmal", "Du"), &files(&t)).unwrap().is_none());
    // a tag still lands on the head
    let tagged = Note { tag: Some("A".into()), ..Note::new(VerKind::Freigabe, "x", "Du") };
    let rel = f.commit(&mut st, None, tagged, &files(&t)).unwrap().expect("a release always enters the tree");
    assert_eq!(rel.tag.as_deref(), Some("A"));
    assert_eq!(f.info(false).rows.len(), 3);
}

#[test]
fn a_discarded_proposal_is_a_side_branch() {
    let (t, f) = setup("kxdocs-ver-discard");
    let mut st = f.read().unwrap();
    let root = f.add_root(&mut st, &files(&t)).unwrap();
    let note = Note { ai: true, move_head: false, ..Note::new(VerKind::Verworfen, "Vorschlag", "Agent") };
    let v = f.commit(&mut st, None, note, &files(&t)).unwrap().expect("discarded proposals always enter the tree");
    assert!(v.ai);
    let st = f.read().unwrap();
    assert_eq!(st.head.as_deref(), Some(root.id.as_str()));
    let info = f.info(true);
    assert!(info.available && info.dirty);
    assert_eq!(info.rows.len(), 2);
}

#[test]
fn load_and_put_files_bring_a_version_back() {
    let (t, f) = setup("kxdocs-ver-restore");
    let mut st = f.read().unwrap();
    let root = f.add_root(&mut st, &files(&t)).unwrap();
    std::fs::write(t.join("proj/1.ewd"), b"changed").unwrap();
    std::fs::write(t.join("proj/2.ewd"), b"new").unwrap();
    assert!(!ver::same_files(&root, &files(&t)));
    let data = f.load(&ver::find(&st, &root.id[..5]).unwrap()).unwrap();
    let side = t.join("proj.schemagpt.json");
    ver::put_files(&t.join("proj"), &side, &data).unwrap();
    assert_eq!(std::fs::read(t.join("proj/1.ewd")).unwrap(), b"sheet one");
    assert!(!t.join("proj/2.ewd").exists(), "a sheet the version does not have is removed");
    assert!(t.join("proj/notes.txt").exists(), "other files stay");
    assert_eq!(std::fs::read(&side).unwrap(), b"{}");
    assert!(ver::same_files(&root, &files(&t)));
    f.set_head(&root.id).unwrap();
    assert_eq!(f.read().unwrap().head.as_deref(), Some(root.id.as_str()));
}

#[test]
fn a_missing_or_broken_object_changes_nothing() {
    let (t, f) = setup("kxdocs-ver-broken");
    let mut st = f.read().unwrap();
    let root = f.add_root(&mut st, &files(&t)).unwrap();
    assert_eq!(ver::find(&st, "zzzz").unwrap_err(), "Version „zzzz“ gibt es nicht.");
    let h = root.files["1.ewd"].clone();
    let obj = f.dir().join("objekte").join(format!("{h}.z"));
    std::fs::write(&obj, garbage()).unwrap();
    assert!(f.load(&root).unwrap_err().contains("beschädigt"));
    std::fs::remove_file(&obj).unwrap();
    assert!(f.load(&root).unwrap_err().contains("fehlt"));
    let mut no_schema = root.clone();
    no_schema.files.remove("main.ewm");
    no_schema.files.remove("1.ewd");
    assert!(f.load(&no_schema).unwrap_err().contains("kein Schema"));
}

fn garbage() -> Vec<u8> {
    b"not zlib".to_vec()
}

#[test]
fn memory_files_hold_every_sheet_and_the_project_file() {
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-ver-memory");
    let s = Session::open(p.path()).unwrap();
    let dir = s.project().expect("a project").dir.clone();
    let mem = ver::memory_files(&s, &dir, Some(b"{}".to_vec())).unwrap();
    let disk = ver::disk_files(&dir, Some(b"{}".to_vec())).unwrap();
    assert_eq!(mem.keys().collect::<Vec<_>>(), disk.keys().collect::<Vec<_>>());
    for (name, data) in &mem {
        if name.ends_with(".ewd") {
            assert_eq!(data, &disk[name], "{name}: an unchanged sheet comes from disk");
        }
    }
}
