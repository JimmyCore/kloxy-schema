use super::{changed, snapshot};
use kxadapter::ewf::{open_twin, reread, resolve, write_back, Choice, SheetChange, Taken, Twin, TwinState, WriteBack};
use kxewf::session::Session;
use kxmodel::edit::{Book, Edit, FormDef, SheetEdit, Splice, Store, Symbol, Wires};
use kxmodel::{Class, ElementId, FieldKind, SheetId, P};
use kxsdk::api::sync::differences;
use std::path::Path;

const PAGE: i64 = 102;

/// The EWF project edited the way MacSchema would: a plain EWF session that saves.
fn in_macschema(ewf: &Path, f: impl FnOnce(&mut Session)) {
    let mut s = Session::open(ewf).unwrap();
    s.router = Some(std::sync::Arc::new(kxsdk::api::wiring::follow::Routing));
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    f(&mut s);
    s.save().unwrap();
}

/// The first motor of a sheet of a store: its id and place.
fn motor_of<X: Store + Book>(x: &mut X, page: i64) -> (SheetId, ElementId, P) {
    let sheet = x.open_sheet(page).expect("the sheet");
    let m = x.sheet(sheet).unwrap();
    let d = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor) && d.placement.is_some()).expect("a motor");
    (sheet, d.id, d.at)
}

fn move_motor<X: Store + Book>(x: &mut X, page: i64, by: P) {
    let (sheet, id, _) = motor_of(x, page);
    x.apply(&Edit::Move { sheet, ids: vec![id], by, wires: Wires::Stay }).expect("moved");
}

/// Where the first motor of a sheet stands in the EWF project at `ewf`.
fn motor_in_ewf(ewf: &Path, page: i64) -> P {
    let mut s = Session::open(ewf).unwrap();
    s.ensure_loaded(page).unwrap();
    motor_of(&mut s, page).2
}

fn tags(x: &mut impl Store, sheet: SheetId) -> Vec<String> {
    x.sheet(sheet).unwrap().devices.iter().map(|d| d.tag()).collect()
}

/// Does the twin read like the EWF project, element by element?
fn same_as_ewf(t: &mut Twin, ewf: &Path) {
    let mut s = Session::open(ewf).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    s.apply_lock_keys(&kxadapter::ewf::companions::load_locks(&s).pages);
    // what only kloxy keeps is no difference here
    let left: Vec<_> = differences(&mut t.project, &mut s, &t.link.ids).into_iter().filter(|d| d.kind != kxsdk::api::sync::DifferenceKind::Attribute).collect();
    assert!(left.is_empty(), "{}", left.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("\n"));
}

/// A twin whose files are written, as after saving.
fn saved(p: &kxtest::Projekt) -> Twin {
    let mut t = open_twin(p.path(), None).unwrap();
    t.project.folder.save().unwrap();
    t
}

#[test]
fn a_device_moved_in_macschema_is_taken_over_and_what_only_kloxy_keeps_stays() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-move");
    let mut t = saved(&p);
    let (_, _, at) = motor_of(&mut t.project, PAGE);
    // a terminal kind the person set in the kloxy project
    let term = t.project.folder.data.placements.iter_mut().find(|x| x.terminal.is_some()).expect("a terminal");
    term.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    t.project.folder.save().unwrap();
    drop(t);
    in_macschema(p.path(), |s| move_motor(s, PAGE, [20.0, 0.0]));
    let mut t = open_twin(p.path(), None).unwrap();
    assert_eq!(t.state, TwinState::ChangedOutside);
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert_eq!(r.taken, vec![Taken { number: PAGE, change: SheetChange::Changed }], "{r:?}");
    assert!(r.kept.is_empty() && r.conflicts.is_empty() && r.left.is_empty(), "{r:?}");
    assert_eq!(motor_of(&mut t.project, PAGE).2, [at[0] + 20.0, at[1]], "the twin shows the move");
    assert!(t.link.is_current(&t.kxs), "the link follows the EWF files");
    assert!(t.project.folder.data.placements.iter().any(|x| x.terminal.as_ref().is_some_and(|k| k.value == kxkxp::file::TerminalKind::Fuse)), "kloxy-only data stays");
    same_as_ewf(&mut t, p.path());
    // nothing goes back: the EWF project already has it
    let before = snapshot(p.path());
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(!saved);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn a_device_deleted_and_one_placed_in_macschema_come_over_and_the_ids_are_found_again() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-delete");
    let mut t = saved(&p);
    let sheet = t.project.open_sheet(PAGE).unwrap();
    let before = tags(&mut t.project, sheet);
    let q = t.project.sheet(sheet).unwrap().devices.iter().find(|d| d.class == Class::Protection && d.placement.is_some()).unwrap().clone();
    let def = t.project.folder.data.symbols.iter().find(|r| r.name == q.symbol_name).and_then(|r| r.definition()).expect("the symbol");
    drop(t);
    let (gone, at) = (q.tag(), [q.at[0], q.at[1] + 120.0]);
    in_macschema(p.path(), |s| {
        let sheet = s.open_sheet(PAGE).unwrap();
        let id = s.sheet(sheet).unwrap().devices.iter().find(|d| d.tag() == gone).unwrap().id;
        s.apply(&Edit::Delete { sheet, ids: vec![id] }).expect("deleted");
        s.apply(&Edit::Place { sheet, symbol: Symbol::Defined(def.into()), at, tag: Some("-9Q9".into()), turn: vec![], splice: Splice::Lay }).expect("placed");
    });
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).unwrap();
    assert!(r.taken.contains(&Taken { number: PAGE, change: SheetChange::Changed }), "{r:?}");
    assert!(r.conflicts.is_empty() && r.kept.is_empty(), "{r:?}");
    let sheet = t.project.open_sheet(PAGE).unwrap();
    let now = tags(&mut t.project, sheet);
    assert!(!now.contains(&gone) && now.iter().any(|x| x.contains("9Q9")) && now.len() == before.len(), "{before:?} -> {now:?}");
    // the pairs are found again: the twin reads like the EWF project, and writing back changes nothing
    same_as_ewf(&mut t, p.path());
    let snap = snapshot(p.path());
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(!saved);
    assert_eq!(changed(&snap, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn a_sheet_added_and_a_sheet_deleted_in_macschema_come_over() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-book");
    let t = saved(&p);
    let form: FormDef = t.project.folder.data.forms.iter().find_map(|f| f.definition()).expect("a form");
    drop(t);
    in_macschema(p.path(), |s| {
        let gone = s.open_sheet(105).unwrap();
        s.apply_sheet(&SheetEdit::Delete { sheet: gone }).expect("deleted");
        s.apply_sheet(&SheetEdit::Add { number: 200, title: "Neu in MacSchema".into(), form: form.into() }).expect("added");
    });
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).unwrap();
    assert!(r.taken.contains(&Taken { number: 200, change: SheetChange::Added }) && r.taken.contains(&Taken { number: 105, change: SheetChange::Deleted }), "{r:?}");
    assert!(r.conflicts.is_empty(), "{r:?}");
    let numbers: Vec<i64> = t.project.sheets().iter().map(|i| i.number).collect();
    assert!(numbers.contains(&200) && !numbers.contains(&105), "{numbers:?}");
    let new = t.project.open_sheet(200).unwrap();
    assert_eq!(t.project.head(new).unwrap().title, "Neu in MacSchema");
    same_as_ewf(&mut t, p.path());
}

#[test]
fn a_sheet_changed_on_both_sides_waits_for_a_choice_and_nothing_is_written_meanwhile() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-conflict");
    let mut t = saved(&p);
    let (_, _, at) = motor_of(&mut t.project, PAGE);
    move_motor(&mut t.project, PAGE, [0.0, 30.0]);
    t.project.folder.save().unwrap();
    drop(t);
    in_macschema(p.path(), |s| move_motor(s, PAGE, [20.0, 0.0]));
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).unwrap();
    assert!(r.taken.is_empty() && r.kept.is_empty(), "{r:?}");
    assert_eq!(r.conflicts.len(), 1, "{r:?}");
    assert_eq!((r.conflicts[0].number, r.conflicts[0].ewf), (PAGE, SheetChange::Changed));
    assert_eq!(motor_of(&mut t.project, PAGE).2, [at[0], at[1] + 30.0], "the twin is as it was");
    let snap = snapshot(p.path());
    assert_eq!(write_back(&mut t.project, &mut t.link, None).unwrap(), WriteBack::Outside, "the link is not brought up while a conflict is open");
    assert_eq!(changed(&snap, &snapshot(p.path())), Vec::<String>::new());
}

/// A twin and an EWF project that both moved the motor of the sheet, and the conflict that follows.
fn conflict(tag: &str) -> (kxtest::Projekt, Twin, Vec<kxadapter::ewf::Conflict>, P) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut t = saved(&p);
    let (_, _, at) = motor_of(&mut t.project, PAGE);
    move_motor(&mut t.project, PAGE, [0.0, 30.0]);
    t.project.folder.save().unwrap();
    drop(t);
    in_macschema(p.path(), |s| move_motor(s, PAGE, [20.0, 0.0]));
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).unwrap();
    (p, t, r.conflicts, at)
}

#[test]
fn choosing_the_ewf_sheet_makes_the_twin_read_like_it_and_the_project_is_current() {
    let (p, mut t, mut pending, at) = conflict("reread-ewf");
    let left = resolve(&mut t.project, &mut t.link, &mut pending, PAGE, Choice::Ewf, None).unwrap();
    assert!(left.is_empty() && pending.is_empty(), "{left:?}");
    assert_eq!(motor_of(&mut t.project, PAGE).2, [at[0] + 20.0, at[1]]);
    assert!(t.link.is_current(&t.kxs));
    same_as_ewf(&mut t, p.path());
    t.project.folder.save().unwrap();
    let snap = snapshot(p.path());
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(!saved, "the EWF sheet needs no write");
    assert_eq!(changed(&snap, &snapshot(p.path())), Vec::<String>::new());
    assert_eq!(motor_in_ewf(p.path(), PAGE), [at[0] + 20.0, at[1]]);
}

#[test]
fn choosing_the_kloxy_sheet_writes_it_into_the_ewf_project_with_the_next_save() {
    let (p, mut t, mut pending, at) = conflict("reread-kloxy");
    resolve(&mut t.project, &mut t.link, &mut pending, PAGE, Choice::Kloxy, None).unwrap();
    assert!(pending.is_empty() && t.link.is_current(&t.kxs));
    assert_eq!(motor_in_ewf(p.path(), PAGE), [at[0] + 20.0, at[1]], "not written yet");
    let WriteBack::Done { saved, sheets, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved && sheets == 1);
    assert_eq!(motor_in_ewf(p.path(), PAGE), [at[0], at[1] + 30.0], "the kloxy sheet is the EWF sheet now");
    assert_eq!(motor_of(&mut t.project, PAGE).2, [at[0], at[1] + 30.0]);
    same_as_ewf(&mut t, p.path());
}

#[test]
fn an_unknown_conflict_is_refused_and_leaves_everything_as_it_is() {
    let (_p, mut t, mut pending, _) = conflict("reread-unknown");
    let e = resolve(&mut t.project, &mut t.link, &mut pending, 999, Choice::Ewf, None).unwrap_err();
    assert!(e.contains("999"), "{e}");
    assert_eq!(pending.len(), 1);
}

#[test]
fn changes_on_different_sheets_on_both_sides_are_both_kept() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-both");
    let mut t = saved(&p);
    let (_, _, at102) = motor_of(&mut t.project, PAGE);
    // the person moved the sensor sheet's device in kloxy
    let sheet = t.project.open_sheet(104).unwrap();
    let id = t.project.sheet(sheet).unwrap().devices.iter().find(|d| d.placement.is_some() && d.class == Class::Terminal).unwrap().id;
    let old = t.project.sheet(sheet).unwrap().devices.iter().find(|d| d.id == id).unwrap().at;
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [0.0, 10.0], wires: Wires::Stay }).unwrap();
    t.project.folder.save().unwrap();
    drop(t);
    in_macschema(p.path(), |s| move_motor(s, PAGE, [20.0, 0.0]));
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(r.taken, vec![Taken { number: PAGE, change: SheetChange::Changed }], "{r:?}");
    assert_eq!(r.kept, vec![104], "{r:?}");
    assert!(r.conflicts.is_empty(), "{r:?}");
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved);
    // the EWF project has the move of MacSchema and the move of kloxy
    assert_eq!(motor_in_ewf(p.path(), PAGE), [at102[0] + 20.0, at102[1]]);
    let mut s = Session::open(p.path()).unwrap();
    s.ensure_loaded(104).unwrap();
    let sheet = s.open_sheet(104).unwrap();
    let there = s.sheet(sheet).unwrap().devices.iter().find(|d| d.class == Class::Terminal && d.placement.is_some() && (d.at[0] - old[0]).abs() < 0.1).unwrap().at;
    assert_eq!(there, [old[0], old[1] + 10.0]);
    same_as_ewf(&mut t, p.path());
}

#[test]
fn a_change_of_the_main_file_alone_is_taken_over_for_the_sheets_it_changes() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-main");
    let mut t = saved(&p);
    let sheet = t.project.open_sheet(103).unwrap();
    let head = t.project.head(sheet).unwrap();
    drop(t);
    in_macschema(p.path(), |s| {
        let sheet = s.open_sheet(103).unwrap();
        s.apply_sheet(&SheetEdit::SetHead { sheet, head: kxmodel::edit::HeadData { title: "SPS umbenannt".into(), ..head } }).unwrap();
    });
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).unwrap();
    assert!(r.taken.iter().any(|x| x.number == 103), "{r:?}");
    assert!(r.conflicts.is_empty(), "{r:?}");
    let sheet = t.project.open_sheet(103).unwrap();
    assert_eq!(t.project.head(sheet).unwrap().title, "SPS umbenannt");
}

#[test]
fn a_lock_set_on_the_ewf_project_is_taken_over_and_one_the_twin_set_goes_back() {
    let p = kxtest::Projekt::mehrzweckhalle("reread-lock");
    let mut t = saved(&p);
    let (sheet, id, _) = motor_of(&mut t.project, PAGE);
    assert!(Store::sheet(&t.project, sheet).unwrap().user_locked.is_empty());
    drop(t);
    // the EWF project is opened by kloxy directly: the motor is locked and the lock file saved
    {
        let mut s = Session::open(p.path()).unwrap();
        for n in s.page_nums() {
            s.ensure_loaded(n).unwrap();
        }
        let (sheet, id, _) = motor_of(&mut s, PAGE);
        s.apply(&Edit::SetLock { sheet, ids: vec![id], on: true }).unwrap();
        s.save().unwrap();
        kxadapter::ewf::companions::save_locks(&s).unwrap();
    }
    let mut t = open_twin(p.path(), None).unwrap();
    assert_eq!(t.state, TwinState::ChangedOutside, "the lock file counts as a change of the EWF project");
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert_eq!(r.taken, vec![Taken { number: PAGE, change: SheetChange::Changed }], "{r:?}");
    assert!(r.kept.is_empty() && r.conflicts.is_empty() && r.left.is_empty(), "{r:?}");
    let m = Store::sheet(&t.project, sheet).unwrap();
    assert!(m.user_locked.contains(&id) && m.devices.iter().any(|d| d.id == id && d.members.iter().all(|i| m.user_locked.contains(i))), "the twin shows the lock");
    assert!(t.link.is_current(&t.kxs));
    same_as_ewf(&mut t, p.path());
    // nothing goes back: the EWF project already has it
    let before = snapshot(p.path());
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(!saved);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}
