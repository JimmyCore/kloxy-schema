//! Native delivery must survive removal of the authoring environment.
use kxcore::{
    exec,
    jobs::ProjectDraft,
    pages::{create_workspace, ProjectFormat},
    Workspace,
};
use std::{collections::BTreeMap, fs, path::Path};

fn sheets(w: &mut Workspace) -> BTreeMap<i64, Vec<u8>> {
    let pages: Vec<_> = w.doc.page_nums().into_iter().collect();
    pages.into_iter().map(|page| (page, w.doc.page_bytes(page).0)).collect()
}

pub(super) fn manual_edit(w: &mut Workspace) -> usize {
    w.set_view_page(1);
    let before = w.doc.page_bytes(1).0;
    let count = w.doc.model(1).unwrap().order.len();
    let result = w.studio_command("insert.net", Some("24 V DC (L+ / M)"));
    assert!(result.ok, "{}", result.message);
    let after = w.doc.page_bytes(1).0;
    let added = w.doc.model(1).unwrap().order.len() - count;
    assert!(added > 0);
    assert!(exec(w, "edit.undo").ok);
    assert_eq!(w.doc.page_bytes(1).0, before);
    assert!(exec(w, "edit.redo").ok);
    assert_eq!(w.doc.page_bytes(1).0, after);
    w.save().unwrap();
    added
}

// A just-exited Windows executable can still be locked. Only retry sharing violations.
fn remove_authoring_tree(path: &Path) -> std::io::Result<()> {
    let start = std::time::Instant::now();
    loop {
        match fs::remove_dir_all(path) {
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(32) && start.elapsed() < std::time::Duration::from_secs(3) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

pub(super) fn handoff(target: &Path, root: &Path) {
    let _settings = kxcore::settings::SettingsHere::enter();
    let original = ProjectDraft::open(&target.join("Project.kxp")).unwrap().project().clone();
    let mut prior = Workspace::open(&target.join("Project.kxs"));
    let before = sheets(&mut prior);
    assert!(!before.is_empty());
    assert!(original.planning().items().contains_key("H01.PU001"));
    drop(prior);
    let authoring = target.parent().unwrap();
    assert_eq!(authoring.parent(), root.parent());
    assert_ne!(authoring, root);
    remove_authoring_tree(authoring).unwrap();
    assert!(!authoring.exists());
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    let drawing = root.join("Project.kxs");
    let mut w = Workspace::open(&drawing);
    assert_eq!(&w.doc.project.as_ref().unwrap().project, &original);
    assert_eq!(sheets(&mut w), before);
    let edited = manual_edit(&mut w);
    let after = sheets(&mut w);
    assert_ne!(before, after);
    drop(w);
    let mut reopened = Workspace::open(&drawing);
    assert_eq!(sheets(&mut reopened), after);
    assert_eq!(reopened.doc.project.as_ref().unwrap().project.planning(), original.planning());
    let linked = ProjectDraft::open(&root.join("Project.kxp")).unwrap();
    assert_eq!(linked.project(), &reopened.doc.project.as_ref().unwrap().project);
    let manual = root.parent().unwrap().join("Manuell");
    fs::create_dir(&manual).unwrap();
    let empty = Path::new("");
    let mut reference = create_workspace("Project", &manual, empty, empty, "Schule", ProjectFormat::Kloxy, true).unwrap();
    assert_eq!(manual_edit(&mut reference), edited);
    drop(reference);
    let manual = Workspace::open(&manual.join("Project.kxs"));
    assert_eq!(manual.doc.model(1).unwrap().order.len(), reopened.doc.model(1).unwrap().order.len());
}

pub(super) fn training(root: &Path, preset: &str) {
    let _settings = kxcore::settings::SettingsHere::enter();
    let drawing = root.join("Project.kxs");
    let project = ProjectDraft::open(&root.join("Project.kxp")).unwrap().project().clone();
    let mut original = Workspace::open(&drawing);
    let before = sheets(&mut original);
    assert!(!before.is_empty());
    drop(original);
    let job = root.join("job.json");
    if job.exists() {
        fs::remove_file(job).unwrap();
    }
    let mut reopened = Workspace::open(&drawing);
    assert_eq!(&reopened.doc.project.as_ref().unwrap().project, &project);
    assert_eq!(sheets(&mut reopened), before);
    if preset.starts_with("h01-") {
        let review = kxcore::ai::evidence::heating::review(&mut reopened, preset).unwrap();
        assert!(review.verified && !review.issued);
    } else {
        let review = kxcore::ai::evidence::training::review(&mut reopened, preset).unwrap();
        assert!(!review.issued && !review.paths.is_empty());
    }
    copy_sheet(root, reopened);
}

pub(super) fn edit_published_copy(root: &Path) {
    let _settings = kxcore::settings::SettingsHere::enter();
    let drawing = root.join("Project.kxs");
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    let w = Workspace::open(&drawing);
    assert_eq!(w.doc.project.as_ref().unwrap().project.planning().items()["L03"].name, "Test");
    copy_sheet(root, w);
}

fn copy_sheet(root: &Path, mut w: Workspace) {
    let drawing = root.join("Project.kxs");
    let project = w.doc.project.as_ref().unwrap().project.clone();
    let before = sheets(&mut w);
    let page = w.doc.next_page_num();
    w.pages_copy(&[*before.keys().next().unwrap()], Some(page), &[]).unwrap();
    assert!(w.doc.model(page).is_some());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(sheets(&mut w), before);
    assert!(exec(&mut w, "edit.redo").ok);
    w.save().unwrap();
    drop(w);
    let mut cold = Workspace::open(&drawing);
    assert_eq!(cold.doc.project.as_ref().unwrap().project.planning(), project.planning());
    let mut saved = sheets(&mut cold);
    assert!(saved.remove(&page).is_some());
    assert_eq!(saved, before);
}
