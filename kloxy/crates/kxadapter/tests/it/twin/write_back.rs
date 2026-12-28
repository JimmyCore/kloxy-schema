use super::{changed, snapshot};
use kxadapter::ewf::{changed_sheets, hash_files, open_twin, terminal_plan_stale, write_back, write_back_with, LossKind, LossList, Twin, WriteBack};
use kxewf::session::Session;
use kxmodel::edit::{Book, Edit, Schematic, Store, Wires};
use kxmodel::{Class, ElementId, FieldKind, Role};

const PAGE: i64 = 102;

/// The motors of the sheet in the twin: element id and place.
fn motor(t: &mut Twin) -> (kxmodel::SheetId, ElementId, kxmodel::P) {
    let sheet = t.project.open_sheet(PAGE).expect("the sheet");
    let m = Store::sheet(&t.project, sheet).unwrap();
    let d = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor) && d.placement.is_some()).expect("a motor");
    (sheet, d.id, d.at)
}

/// Where the EWF project at `p` has the device `id` on the sheet.
fn place_in_ewf(p: &std::path::Path, id: ElementId) -> kxmodel::P {
    let mut s = Session::open(p).unwrap();
    s.ensure_loaded(PAGE).unwrap();
    s.model(PAGE).unwrap().devices.iter().find(|d| d.id == id).expect("the device").at
}

fn backups(p: &kxtest::Projekt) -> usize {
    std::fs::read_dir(p.dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".backup-")).count()
}

#[test]
fn writing_a_twin_back_without_a_change_leaves_every_ewf_file_as_it_is() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-same");
    let mut t = open_twin(p.path(), None).unwrap();
    let before = snapshot(p.path());
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert_eq!(done, WriteBack::Done { saved: false, sheets: 0, losses: LossList::default() });
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "no EWF file changed");
    assert_eq!(backups(&p), 0);
}

#[test]
fn the_terminal_plan_is_rebuilt_only_when_asked_for_and_then_it_is_current() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plan");
    let mut t = open_twin(p.path(), None).unwrap();
    assert!(terminal_plan_stale(&mut t.project, &t.link, None).unwrap(), "the sample keeps a plan that is behind its wiring");
    // without the request the plan stays as it is
    let before = snapshot(p.path());
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(!saved);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
    // with it the main file takes the plan over, nothing else
    let WriteBack::Done { saved, .. } = write_back_with(&mut t.project, &mut t.link, None, true).unwrap() else { panic!("written") };
    assert!(saved);
    assert_eq!(changed(&before, &snapshot(p.path())), vec!["main.ewm".to_string()]);
    assert!(!terminal_plan_stale(&mut t.project, &t.link, None).unwrap());
}

#[test]
fn one_moved_device_changes_its_page_and_what_ewf_derives_and_nothing_else() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-move");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, at) = motor(&mut t);
    assert_eq!(place_in_ewf(p.path(), id), at);
    let before = snapshot(p.path());
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).expect("moved");
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    let WriteBack::Done { saved, sheets, losses } = done else { panic!("written") };
    assert!(saved && sheets == 1 && losses.is_empty(), "saved {saved}, sheets {sheets}, losses {:?}", losses.lines());
    // the page and the main file (date of the change, page record); the other pages keep their bytes
    let files = changed(&before, &snapshot(p.path()));
    assert_eq!(files, ["0102.ewd", "main.ewm"].map(String::from), "{files:?}");
    // the project read directly shows the device where it was moved to
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]]);
    // the link follows the files: written back again without a change touches nothing
    assert_eq!(t.link.hashes, hash_files(p.path()).unwrap());
    let before = snapshot(p.path());
    let again = write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(again, WriteBack::Done { saved: false, sheets: 0, losses: LossList::default() });
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

/// A write-back syncs the sheets that changed since the last one, not the project: a sheet whose file changed, the
/// sheet of a placement that changed in the register; a change of the book or the symbols reaches every sheet.
#[test]
fn only_the_sheets_changed_since_the_last_write_back_are_synced() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-scope");
    let mut t = open_twin(p.path(), None).unwrap();
    assert_eq!(changed_sheets(&t.project, &t.link), Some(vec![]), "a new twin is in step");
    // Incomplete change tracking requires a full sync.
    for (key, value) in [("ü", "value"), ("", "value"), ("d?", "value"), ("p42", "missing-sheet")] {
        let mut damaged = t.link.clone();
        damaged.twin_records.insert(key.into(), value.into());
        assert_eq!(changed_sheets(&t.project, &damaged), None, "{key}");
    }
    let (sheet, id, at) = motor(&mut t);
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).expect("moved");
    assert_eq!(changed_sheets(&t.project, &t.link), Some(vec![sheet]));
    let WriteBack::Done { saved, sheets, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved && sheets == 1);
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]]);
    assert_eq!(changed_sheets(&t.project, &t.link), Some(vec![]), "the link follows what was written");
    // an article set in the register alone: the sheet of the placement
    let pid = Store::sheet(&t.project, sheet).unwrap().devices.iter().find(|d| d.id == id).and_then(|d| d.placement).unwrap();
    t.project.folder.data.placements.iter_mut().find(|r| r.id == pid.as_i64()).unwrap().article = "ART-1".into();
    assert_eq!(changed_sheets(&t.project, &t.link), Some(vec![sheet]));
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(changed_sheets(&t.project, &t.link), Some(vec![]));
    let mut extra = t.project.folder.data.symbols[0].clone();
    extra.name = "NEW_UNUSED_DEFINITION".into();
    t.project.folder.data.symbols.push(extra);
    assert_eq!(changed_sheets(&t.project, &t.link), Some(vec![]));
    t.project.folder.data.symbols.pop();
    // the symbols the project keeps reach every sheet
    t.project.folder.data.symbols.pop();
    assert_eq!(changed_sheets(&t.project, &t.link), None);
}

#[test]
fn the_first_write_copies_the_project_and_later_writes_do_not() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-backup");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    for _ in 0..2 {
        t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [10.0, 0.0], wires: Wires::Follow }).unwrap();
        write_back(&mut t.project, &mut t.link, None).unwrap();
    }
    assert!(t.link.backed_up);
    assert_eq!(backups(&p), 1);
}

#[test]
fn nothing_is_written_when_the_ewf_project_changed_since_the_last_sync() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-guard");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    // somebody saved the main file in MacSchema
    let main = p.path().join("main.ewm");
    let mut bytes = std::fs::read(&main).unwrap();
    bytes.extend_from_slice(b"\r\n");
    std::fs::write(&main, bytes).unwrap();
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).unwrap();
    let before = snapshot(p.path());
    assert_eq!(write_back(&mut t.project, &mut t.link, None).unwrap(), WriteBack::Outside);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn what_ewf_cannot_keep_is_listed_with_its_element_and_the_rest_is_written() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-left");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).unwrap();
    // a terminal kind the person set in the kloxy project
    let term = t.project.folder.data.placements.iter_mut().find(|x| x.terminal.is_some()).expect("a terminal");
    let placement = kxmodel::PlacementId::from_i64(term.id);
    term.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    let WriteBack::Done { saved, losses, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved);
    assert_eq!(losses.len(), 1, "{:?}", losses.lines());
    let l = &losses.entries[0];
    assert_eq!(l.kind, LossKind::Attribute);
    // the loss names the terminal on its sheet
    let on_sheet = t.project.open_sheet(l.sheet.unwrap()).unwrap();
    let m = Store::sheet(&t.project, on_sheet).unwrap();
    assert_eq!(m.devices.iter().find(|d| Some(d.id) == l.element).and_then(|d| d.placement), Some(placement), "{l:?}");
}

#[test]
fn a_deleted_device_and_the_moves_after_it_reach_the_right_elements() {
    // EWF numbers elements by their place in the file: after a deletion the numbers of a saved project are not those of
    // the session that saved it
    let p = kxtest::Projekt::mehrzweckhalle("twin-delete");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, at) = motor(&mut t);
    let q = Store::sheet(&t.project, sheet).unwrap().devices.iter().find(|d| d.class == Class::Protection && d.placement.is_some()).map(|d| (d.id, d.tag())).unwrap();
    t.project.apply(&Edit::Delete { sheet, ids: vec![q.0] }).expect("deleted");
    assert!(matches!(write_back(&mut t.project, &mut t.link, None).unwrap(), WriteBack::Done { saved: true, .. }));
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).unwrap();
    assert!(matches!(write_back(&mut t.project, &mut t.link, None).unwrap(), WriteBack::Done { saved: true, .. }));
    // the EWF project has the deletion and the move, and the device that moved is the motor
    let mut s = Session::open(p.path()).unwrap();
    s.ensure_loaded(PAGE).unwrap();
    let m = s.model(PAGE).unwrap();
    assert!(!m.devices.iter().any(|d| d.tag() == q.1), "{} is gone", q.1);
    let moved = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor) && d.placement.is_some()).unwrap();
    assert_eq!(moved.at, [at[0] + 20.0, at[1]]);
    // nothing is left to write
    let again = write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(again, WriteBack::Done { saved: false, sheets: 0, losses: LossList::default() });
}

/// The EWF project at `p` opened directly, with its locks.
fn locked_in_ewf(p: &std::path::Path) -> std::collections::HashSet<ElementId> {
    let mut s = Session::open(p).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    s.apply_lock_keys(&kxadapter::ewf::companions::load_locks(&s).pages);
    s.model(PAGE).unwrap().user_locked.clone()
}

#[test]
fn a_lock_set_on_the_twin_is_kept_beside_the_ewf_project_and_follows_the_link() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-lock");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    assert!(locked_in_ewf(p.path()).is_empty());
    t.project.apply(&Edit::SetLock { sheet, ids: vec![id], on: true }).expect("locked");
    let WriteBack::Done { saved, losses, .. } = write_back(&mut t.project, &mut t.link, None).expect("written back") else { panic!("written") };
    assert!(saved && losses.is_empty(), "{:?}", losses.lines());
    // the project opened directly shows the device locked, with all its parts
    let locked = locked_in_ewf(p.path());
    let parts = Store::sheet(&t.project, sheet).unwrap().devices.iter().find(|d| d.id == id).map(|d| d.members.len()).unwrap();
    assert_eq!(locked.len(), parts, "the device as a whole");
    assert!(locked.contains(&id));
    assert!(kxsdk::api::editing::locks::locks_path(p.path()).is_file());
    // the link follows the file; written again without a change touches nothing
    assert_eq!(t.link.hashes, hash_files(p.path()).unwrap());
    assert!(t.link.is_current(&t.kxs));
    let before = snapshot(p.path());
    let again = write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(again, WriteBack::Done { saved: false, sheets: 0, losses: LossList::default() });
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
    // unlocked again: the file is gone
    t.project.apply(&Edit::SetLock { sheet, ids: vec![id], on: false }).expect("unlocked");
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert!(locked_in_ewf(p.path()).is_empty());
    assert!(!kxsdk::api::editing::locks::locks_path(p.path()).exists());
}

#[test]
fn a_new_twin_takes_the_locks_kept_beside_the_ewf_project() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-lock-new");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    t.project.apply(&Edit::SetLock { sheet, ids: vec![id], on: true }).expect("locked");
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    let locked = locked_in_ewf(p.path());
    assert!(locked.contains(&id));
    // the twin is gone (deleted, or the project copied without it): the new one keeps the locks of the file beside it
    let kxs = t.kxs.clone();
    drop(t);
    std::fs::remove_dir_all(&kxs).unwrap();
    let mut t = open_twin(p.path(), None).unwrap();
    assert_eq!(Store::sheet(&t.project, sheet).unwrap().user_locked, locked, "the new twin has the locks");
    // and writing it back keeps them in the file
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(locked_in_ewf(p.path()), locked);
}

/// Renames the first four tagged devices against their path (`-M90`, `-K91` ...) on any store.
fn spoil(s: &mut dyn Schematic) {
    let devs = s.devices();
    let mains: Vec<(i64, kxmodel::PlacementId, String)> = devs
        .placements()
        .iter()
        .filter(|p| p.role == Role::Main)
        .filter_map(|p| devs.device(p.device?).filter(|d| !matches!(d.class, Class::Break | Class::Cable | Class::Terminal)).map(|d| (p.page, p.id, kxmodel::placing::split_tag(&d.tag).0)))
        .filter(|(_, _, letter)| !letter.is_empty() && letter.chars().all(|c| c.is_ascii_alphabetic()))
        .take(4)
        .collect();
    assert_eq!(mains.len(), 4, "the sample has tagged devices");
    for (i, (page, placement, letter)) in mains.into_iter().enumerate() {
        let sheet = s.open_sheet(page).unwrap();
        let view = s.sheet(sheet).unwrap().devices.iter().find(|d| d.placement == Some(placement)).unwrap().id;
        s.apply(&Edit::RenameDevice { sheet, device: view, tag: format!("-{letter}{}", 90 + i) }).unwrap();
    }
}

/// Every device of the EWF project at `p` with its tag.
fn ewf_tags(p: &std::path::Path) -> Vec<(i64, String)> {
    let mut s = Session::open(p).unwrap();
    for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(n).unwrap();
    }
    let mut v: Vec<(i64, String)> = s.devices().devices().iter().map(|d| (d.id.as_i64(), d.tag.clone())).collect();
    v.sort();
    v
}

#[test]
fn tags_given_by_the_rule_in_a_twin_reach_the_ewf_project_as_the_ewf_rule_gives_them() {
    let none = std::collections::HashSet::new();
    let opts = kxmodel::pathtags::PathTagOptions::default();
    // two copies of the sample with tags against their path
    let spoiled = |tag: &str| {
        let p = kxtest::Projekt::mehrzweckhalle(tag);
        let mut s = Session::open(p.path()).unwrap();
        for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
            s.ensure_loaded(n).unwrap();
        }
        spoil(&mut s);
        s.save().unwrap();
        p
    };
    // the rule on the EWF project itself
    let a = spoiled("twin-rule-ewf");
    let mut s = Session::open(a.path()).unwrap();
    for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(n).unwrap();
    }
    let spoiled_tags = ewf_tags(a.path());
    let want = s.apply_path_tags(&none, &opts).unwrap();
    assert!(!want.renamed.is_empty());
    let expected: Vec<(i64, String)> = s.devices().devices().iter().map(|d| (d.id.as_i64(), d.tag.clone())).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    assert_ne!(expected, spoiled_tags, "the rule changes tags");
    // the rule in the twin, written back
    let b = spoiled("twin-rule-twin");
    let mut t = open_twin(b.path(), None).unwrap();
    assert_eq!(ewf_tags(b.path()), spoiled_tags);
    let got = kxsdk::api::pathtags::apply(&mut t.project, &none, &opts).unwrap();
    assert_eq!(got.renamed.len(), want.renamed.len());
    let WriteBack::Done { saved, losses, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved && losses.is_empty(), "saved {saved}: {:?}", losses.lines());
    assert_eq!(ewf_tags(b.path()), expected, "the tags of the EWF project after the write-back");
}

/// A strip split by the rule in a twin and written back reads in the EWF project as the rule splits it on the EWF project
/// itself: a terminal apart, and a second main terminal of the strip in another path.
#[test]
fn a_strip_split_in_a_twin_reaches_the_ewf_project_as_the_ewf_rule_splits_it() {
    use crate::ewf::pathtags::{strip_apart, strip_with, terminals, Apart};
    let none = std::collections::HashSet::new();
    let opts = kxmodel::pathtags::PathTagOptions { split_strips: true, ..Default::default() };
    type Make = fn(&str) -> (Session, kxtest::Projekt);
    let cases: [(&str, Make); 2] = [
        ("apart", |tag| {
            let (s, p, ..) = strip_apart(tag);
            (s, p)
        }),
        ("mains", |tag| strip_with(tag, false, Apart::Main(2120.0))),
    ];
    for (what, make) in cases {
        // the rule on the EWF project itself
        let (mut s, a) = make(&format!("twin-split-{what}-ewf"));
        s.save().unwrap();
        let mut s = Session::open(a.path()).unwrap();
        let before = terminals(&mut s);
        s.apply_path_tags(&none, &opts).unwrap();
        let after = terminals(&mut s);
        assert_ne!(after, before, "{what}: the rule splits a strip");
        // the rule in the twin, written back
        let (mut s, b) = make(&format!("twin-split-{what}-twin"));
        s.save().unwrap();
        let mut t = open_twin(b.path(), None).unwrap();
        kxsdk::api::pathtags::apply(&mut t.project, &none, &opts).unwrap();
        let WriteBack::Done { saved, losses, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
        assert!(saved && losses.is_empty(), "{what}: saved {saved}: {:?}", losses.lines());
        let mut written = Session::open(b.path()).unwrap();
        for n in written.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
            written.ensure_loaded(n).unwrap();
        }
        assert_eq!(terminals(&mut written), after, "{what}: tags and numbers of the terminals in the EWF project after the write-back");
    }
}

#[test]
fn a_core_assigned_to_a_conductor_of_the_twin_is_named_as_a_loss_at_its_conductor() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-core");
    let mut t = open_twin(p.path(), None).unwrap();
    let add = kxmodel::edit::RegisterEdit::AddCable { tag: "W90".into(), plant: String::new(), place: String::new(), attrs: kxmodel::CableAttrs::default() };
    let cable = t.project.apply_register(&add).expect("a cable").expect("its id");
    let sheet = t.project.open_sheet(PAGE).expect("the sheet");
    let conductor = Store::sheet(&t.project, sheet).unwrap().conductors[0].id;
    let core = kxmodel::CoreRef { cable, core: "1".into() };
    t.project.apply(&Edit::SetCore { sheet, conductor, core: Some(core) }).expect("assigned in the twin");
    let WriteBack::Done { losses, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    let l = losses.entries.iter().find(|l| l.text.contains("Ader 1")).unwrap_or_else(|| panic!("{:?}", losses.lines()));
    assert_eq!((l.kind, l.element), (LossKind::Attribute, Some(conductor)));
}
