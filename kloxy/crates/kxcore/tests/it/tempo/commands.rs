//! The core commands, each timed over repeats on a copy of the generated project: opening, the first model, drawing,
//! undo, the work after a change, nets, lists, search, saving and one PDF sheet.

use super::project::{Generated, SCRATCH_SHEET};
use super::replay::{settle, Kind, Recording};
use super::stats::{ms, repeat, timed, Stat};
use kxcore::search::SearchQuery;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxmodel::edit::Edit;
use kxmodel::ElementId;

/// A command of the core that has a budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cmd {
    /// open a kloxy project
    OpenKloxy,
    /// open an EWF project that has no twin yet: conversion included
    OpenTwinCold,
    /// open an EWF project whose twin is there and in step
    OpenTwinWarm,
    /// the model of the first sheet asked for, right after opening
    FirstModel,
    /// the press of the symbol tool
    Place,
    /// a kit placed below the rails (`insert.kit`): devices, terminals, cable and wires in one step
    Kit,
    /// release of a drag of a device, up to the answer
    MoveRelease,
    /// the picture of the sheet after the release
    Picture,
    /// the connect command on two devices
    Connect,
    Undo,
    Redo,
    /// the follow-up after a change: the reports and the follow itself
    FollowUp,
    /// navigator, findings and I/O list after a change
    ProjectLists,
    /// potentials of the whole project after a change
    Potentials,
    /// the table sheets written again from the project
    ListTables,
    /// find a text on all sheets
    Search,
    /// save a kloxy project
    SaveKloxy,
    /// save a twin as the app does: the kloxy project, the write-back into the EWF project left to a worker
    SaveBehind,
    /// save a twin: the kloxy project and the write-back into the EWF project
    SaveWriteBack,
    /// save a twin after a sheet of new kits: the write-back of several hundred new elements
    SaveKits,
    /// the first save of a twin, which also copies the EWF project once
    SaveFirstWriteBack,
    /// one sheet as PDF
    PdfSheet,
    /// a pointer move of the recorded everyday input, to the answer
    ReplayMove,
    ReplayPress,
    ReplayRelease,
    ReplayCommand,
    /// the idle work after a change of the recorded input
    ReplaySettle,
    ReplayPicture,
}

impl Cmd {
    /// Every command, in the order of the table.
    pub const ALL: [Cmd; 28] = [
        Cmd::OpenKloxy,
        Cmd::OpenTwinCold,
        Cmd::OpenTwinWarm,
        Cmd::FirstModel,
        Cmd::Place,
        Cmd::Kit,
        Cmd::MoveRelease,
        Cmd::Picture,
        Cmd::Connect,
        Cmd::Undo,
        Cmd::Redo,
        Cmd::FollowUp,
        Cmd::ProjectLists,
        Cmd::Potentials,
        Cmd::ListTables,
        Cmd::Search,
        Cmd::SaveKloxy,
        Cmd::SaveBehind,
        Cmd::SaveWriteBack,
        Cmd::SaveKits,
        Cmd::SaveFirstWriteBack,
        Cmd::PdfSheet,
        Cmd::ReplayMove,
        Cmd::ReplayPress,
        Cmd::ReplayRelease,
        Cmd::ReplayCommand,
        Cmd::ReplaySettle,
        Cmd::ReplayPicture,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Cmd::OpenKloxy => "open kloxy project",
            Cmd::OpenTwinCold => "open EWF project, convert to twin",
            Cmd::OpenTwinWarm => "open EWF project, twin in step",
            Cmd::FirstModel => "first model access",
            Cmd::Place => "place a symbol (the press)",
            Cmd::Kit => "place a kit",
            Cmd::MoveRelease => "release of a drag, to the answer",
            Cmd::Picture => "picture of the sheet after a change",
            Cmd::Connect => "connect two devices",
            Cmd::Undo => "undo",
            Cmd::Redo => "redo",
            Cmd::FollowUp => "follow-up after a change",
            Cmd::ProjectLists => "navigator, findings, I/O list",
            Cmd::Potentials => "potentials of the project",
            Cmd::ListTables => "rebuild list sheets",
            Cmd::Search => "search all sheets",
            Cmd::SaveKloxy => "save kloxy",
            Cmd::SaveBehind => "save, write-back on a worker",
            Cmd::SaveWriteBack => "save with EWF write-back",
            Cmd::SaveKits => "save with EWF write-back of new kits",
            Cmd::SaveFirstWriteBack => "first save with EWF write-back",
            Cmd::PdfSheet => "PDF of one sheet",
            Cmd::ReplayMove => "replay: pointer move",
            Cmd::ReplayPress => "replay: button press",
            Cmd::ReplayRelease => "replay: button release",
            Cmd::ReplayCommand => "replay: command",
            Cmd::ReplaySettle => "replay: follow-up and lists",
            Cmd::ReplayPicture => "replay: picture of the sheet",
        }
    }
}

/// How often each kind of command is repeated.
#[derive(Clone, Copy, Debug)]
pub struct Reps {
    pub open: usize,
    pub work: usize,
    pub save: usize,
}

/// The few repeats of the check.
pub const QUICK: Reps = Reps { open: 2, work: 5, save: 2 };
/// The repeats of the reference run.
pub const FULL_REPS: Reps = Reps { open: 3, work: 8, save: 3 };

/// Everything measured, in the order of [`Cmd`].
pub fn measure(g: &Generated, reps: Reps) -> Vec<(Cmd, Stat)> {
    let mut out = Vec::new();
    for (name, group) in [("opening", opening as fn(&Generated, Reps) -> Vec<(Cmd, Stat)>), ("working", working), ("saving", saving), ("replay", replay)] {
        let t = std::time::Instant::now();
        let part = group(g, reps);
        let line: Vec<String> = part.iter().map(|(c, s)| format!("{} {:.0}", c.label(), s.median_ms)).collect();
        eprintln!("tempo {name} done after {:.1?} (median ms): {}", t.elapsed(), line.join(", "));
        out.extend(part);
    }
    out.sort_by_key(|(c, _)| *c);
    out
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Opening in the three ways, and the first model of a sheet after each open of the twin.
fn opening(g: &Generated, reps: Reps) -> Vec<(Cmd, Stat)> {
    let sheet = g.middle_plant().sheet(102);
    let kloxy = repeat(reps.open, |_| {
        let p = g.working_copy("tempo-open-kloxy");
        let (w, t) = timed(|| Workspace::open(&p.kxs()));
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        t
    });
    let cold = repeat(reps.open, |_| {
        let p = g.working_copy("tempo-open-cold");
        p.forget_twin();
        let (w, t) = timed(|| Workspace::open(&p.ewf()));
        assert!(w.doc.is_open() && w.doc.twin.is_some(), "{:?}", w.doc.error);
        t
    });
    let mut first = Vec::new();
    let warm = repeat(reps.open, |_| {
        let p = g.working_copy("tempo-open-warm");
        let (w, t) = timed(|| Workspace::open(&p.ewf()));
        assert!(w.doc.is_open() && w.doc.twin.is_some(), "{:?}", w.doc.error);
        let (m, f) = timed(|| w.doc.model(sheet));
        assert!(m.is_some(), "sheet {sheet}");
        first.push(f);
        t
    });
    vec![(Cmd::OpenKloxy, kloxy), (Cmd::OpenTwinCold, cold), (Cmd::OpenTwinWarm, warm), (Cmd::FirstModel, Stat::of(first))]
}

/// A contactor symbol of the symbol book.
fn contactor(w: &mut Workspace) -> String {
    w.doc.book.search("Schütz", false, 5).first().expect("a contactor symbol").id.clone()
}

/// Press and release with the symbol tool at `at`; the milliseconds of the press, and the new device's elements.
fn place(w: &mut Workspace, symbol: &str, page: i64, at: [f64; 2]) -> (f64, Vec<ElementId>) {
    assert!(exec_arg(w, "tool.place", Some(symbol)).ok, "the symbol tool");
    w.input_answer(ev("move", page, at[0], at[1]));
    let before = w.doc.model(page).map_or(0, |m| m.devices.len());
    // the symbol is placed on the press
    let (down, t) = timed(|| w.input_answer(ev("down", page, at[0], at[1])));
    w.input_answer(ev("up", page, at[0], at[1]));
    assert!(down.committed.is_some(), "placing at {at:?} on sheet {page}: {:?}", down.message);
    assert!(exec(w, "tool.select").ok);
    let m = w.doc.model(page).expect("the sheet");
    assert!(m.devices.len() > before, "a device was placed");
    let new = m.devices.iter().max_by_key(|d| d.id).map(|d| d.members.clone()).unwrap_or_default();
    (t, new)
}

/// The paper of a sheet: x, y, width, height.
fn paper(w: &Workspace, page: i64) -> [f64; 4] {
    w.info().pages.iter().find(|p| p.num == page).unwrap_or_else(|| panic!("sheet {page}")).paper
}

/// The empty sheet the kits are placed on, made in the working copy.
const KIT_SHEET: i64 = 9001;
/// The kit placed, and how far apart its places are.
const KIT: &str = "Abgang 1~";
const KIT_STEP: f64 = 100.0;

/// Adds the empty kit sheet to the open project.
fn add_kit_sheet(w: &mut Workspace) {
    let form = w.doc.structure_info().default_form;
    w.page_new(KIT_SHEET, "Pakete", &form).unwrap_or_else(|e| panic!("kit sheet: {e}"));
    w.set_view_page(KIT_SHEET);
    w.view.set_sel_page(KIT_SHEET);
}

/// Places kit number `k` on the kit sheet, left to right; the milliseconds of the command.
fn put_kit(w: &mut Workspace, k: usize) -> f64 {
    let x = paper(w, KIT_SHEET)[0] + 150.0 + KIT_STEP * k as f64;
    let (r, t) = timed(|| exec_arg(w, "insert.kit", Some(&format!("{KIT}@{x}"))));
    assert!(r.ok, "kit {k} at {x}: {}", r.message);
    t
}

/// A device of the sample plant that moves by path when dragged to the right: its place on sheet 101.
const DRAG_FROM: [f64; 2] = [120.0, 1080.0];
const DRAG_BY: f64 = 200.0;

/// Drags the device at [`DRAG_FROM`] by `by` to the right; the milliseconds of the release.
fn drag(w: &mut Workspace, page: i64, from: f64, by: f64) -> f64 {
    let (x, y) = (from, DRAG_FROM[1]);
    w.input_answer(ev("move", page, x, y));
    w.input_answer(ev("down", page, x, y));
    w.input_answer(ev("move", page, x + by / 2.0, y));
    w.input_answer(ev("move", page, x + by, y));
    let (up, t) = timed(|| w.input_answer(ev("up", page, x + by, y)));
    assert!(up.committed.is_some(), "the drag was refused: {}", up.message);
    t
}

/// The commands on a twin that is open: drawing, undo, follow-up, lists, nets, search.
fn working(g: &Generated, reps: Reps) -> Vec<(Cmd, Stat)> {
    let p = g.working_copy("tempo-work");
    let mut w = Workspace::open(&p.ewf());
    assert!(w.doc.is_open() && w.doc.twin.is_some(), "{:?}", w.doc.error);
    let plant = g.middle_plant().clone();
    let page = plant.sheet(101);
    let symbol = contactor(&mut w);
    let area = paper(&w, SCRATCH_SHEET);
    w.set_view_page(SCRATCH_SHEET);
    w.view.set_sel_page(SCRATCH_SHEET);
    // what the core thread has done when the project was opened
    w.follow_pending();
    settle(&mut w);

    let (mut places, mut connects, mut undos, mut redos, mut tables) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..reps.work {
        let (col, row) = ((k % 6) as f64, (k / 6) as f64);
        // inside the frame of the form, each pair of contactors on a place of its own
        let at = [area[0] + 300.0 + col * 150.0, area[1] + 300.0 + row * 200.0];
        // between two actions of the user the core thread has done its idle work: the follow-up and the lists
        let (t1, a) = place(&mut w, &symbol, SCRATCH_SHEET, at);
        settle(&mut w);
        let (t2, b) = place(&mut w, &symbol, SCRATCH_SHEET, [at[0], at[1] + 50.0]);
        settle(&mut w);
        places.extend([t1, t2]);
        w.select_ids(SCRATCH_SHEET, a.into_iter().chain(b));
        let (r, t) = timed(|| exec(&mut w, "arr.connect"));
        assert!(r.ok, "{}", r.message);
        connects.push(t);
        settle(&mut w);
        let (r, t) = timed(|| exec(&mut w, "edit.undo"));
        assert!(r.ok, "{}", r.message);
        undos.push(t);
        settle(&mut w);
        let (r, t) = timed(|| exec(&mut w, "edit.redo"));
        assert!(r.ok, "{}", r.message);
        redos.push(t);
        settle(&mut w);
        // the lists written as table sheets follow the devices that came
        let (done, t) = timed(|| w.doc.list_rebuild());
        done.unwrap_or_else(|e| panic!("lists: {e}"));
        tables.push(t);
        settle(&mut w);
    }

    // a drag of a device on a sheet of the plant: release, the new picture, then what follows
    w.set_view_page(page);
    w.view.set_sel_page(page);
    let _ = w.doc.page_bytes(page);
    let (mut releases, mut pictures, mut follows, mut lists, mut nets) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..reps.work {
        let (from, by) = if k % 2 == 0 { (DRAG_FROM[0], DRAG_BY) } else { (DRAG_FROM[0] + DRAG_BY, -DRAG_BY) };
        releases.push(drag(&mut w, page, from, by));
        pictures.push(timed(|| w.doc.page_bytes(page)).1);
        if k % 2 == 1 {
            // the nets right after a change, before anything cached them
            nets.push(timed(|| w.doc.potentials().map(|_| ())).1);
        }
        let t = std::time::Instant::now();
        if let Some(job) = w.follow_ahead_job() {
            if let Some(a) = job.run() {
                w.doc.take_ahead(a);
            }
        }
        w.follow_pending();
        follows.push(ms(t.elapsed()));
        let t = std::time::Instant::now();
        if let Some(job) = w.lists_job() {
            w.doc.take_lists(job.run());
        }
        lists.push(ms(t.elapsed()));
    }
    // kits below the rails of an empty sheet, one step each
    add_kit_sheet(&mut w);
    settle(&mut w);
    let mut kits = Vec::new();
    for k in 0..reps.work {
        kits.push(put_kit(&mut w, k));
        settle(&mut w);
    }
    let query = SearchQuery { text: "Q1".into(), ..Default::default() };
    let search = repeat(reps.work, |_| {
        let (r, t) = timed(|| w.doc.search(&query));
        assert!(!r.hits.is_empty(), "the search finds the contactors");
        t
    });
    let pdf_dir = kxtest::Temp::new("tempo-pdf");
    let pdf = repeat(reps.save, |k| {
        let sheet = plant.sheet(100 + (k as i64 % 5));
        let (r, t) = timed(|| w.export_pdf(&pdf_dir.join(format!("{sheet}.pdf")), Some(sheet)));
        r.unwrap_or_else(|e| panic!("PDF of sheet {sheet}: {e}"));
        t
    });

    vec![
        (Cmd::Place, Stat::of(places)),
        (Cmd::Kit, Stat::of(kits)),
        (Cmd::MoveRelease, Stat::of(releases)),
        (Cmd::Picture, Stat::of(pictures)),
        (Cmd::Connect, Stat::of(connects)),
        (Cmd::Undo, Stat::of(undos)),
        (Cmd::Redo, Stat::of(redos)),
        (Cmd::FollowUp, Stat::of(follows)),
        (Cmd::ProjectLists, Stat::of(lists)),
        (Cmd::Potentials, Stat::of(nets)),
        (Cmd::ListTables, Stat::of(tables)),
        (Cmd::Search, search),
        (Cmd::PdfSheet, pdf),
    ]
}

/// A free text on the scratch sheet: a change that saving has to write.
fn touch(w: &mut Workspace, k: usize) {
    w.doc
        .edit(SCRATCH_SHEET, |s| kxsdk::api::ops::apply(s, SCRATCH_SHEET, |sheet| Edit::AddText { sheet, at: [100.0 + k as f64 * 7.0, 100.0], text: format!("Messung {k}"), size: 9.0 }))
        .expect("a text");
}

/// How many kits the sheet has that [`Cmd::SaveKits`] writes into the EWF project.
const KITS_SAVED: usize = 8;

/// Saving a kloxy project, a twin, and the first save of a twin.
fn saving(g: &Generated, reps: Reps) -> Vec<(Cmd, Stat)> {
    let p = g.working_copy("tempo-save-kloxy");
    let mut w = Workspace::open(&p.kxs());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let kloxy = repeat(reps.save, |k| {
        touch(&mut w, k);
        settle(&mut w);
        let (r, t) = timed(|| w.save());
        r.unwrap_or_else(|e| panic!("save: {e}"));
        t
    });

    let first = repeat(reps.save.min(3), |_| {
        let p = g.working_copy("tempo-save-first");
        let mut w = Workspace::open(&p.ewf());
        assert!(w.doc.twin.is_some(), "{:?}", w.doc.error);
        touch(&mut w, 0);
        settle(&mut w);
        let (r, t) = timed(|| w.save());
        r.unwrap_or_else(|e| panic!("save: {e}"));
        t
    });

    let p = g.working_copy("tempo-save-twin");
    let mut w = Workspace::open(&p.ewf());
    assert!(w.doc.twin.is_some(), "{:?}", w.doc.error);
    // the copy of the EWF project that the first write makes is not part of the saves after it
    touch(&mut w, 0);
    w.save().unwrap_or_else(|e| panic!("save: {e}"));
    let twin = repeat(reps.save, |k| {
        touch(&mut w, k + 1);
        settle(&mut w);
        let (r, t) = timed(|| w.save());
        r.unwrap_or_else(|e| panic!("save: {e}"));
        t
    });
    // as the app saves: the write-back goes to a worker, the core waits only for the kloxy project
    let behind = repeat(reps.save, |k| {
        touch(&mut w, k + 100);
        settle(&mut w);
        w.write_behind = true;
        let (r, t) = timed(|| w.save());
        r.unwrap_or_else(|e| panic!("save: {e}"));
        let job = w.write_back_job().expect("the write-back is left to the worker");
        w.take_write_back(job.run());
        w.write_behind = false;
        t
    });
    // a sheet of new kits written into the EWF project
    let kits = repeat(reps.save, |_| {
        let p = g.working_copy("tempo-save-kits");
        let mut w = Workspace::open(&p.ewf());
        assert!(w.doc.twin.is_some(), "{:?}", w.doc.error);
        touch(&mut w, 0);
        w.save().unwrap_or_else(|e| panic!("save: {e}"));
        add_kit_sheet(&mut w);
        for k in 0..KITS_SAVED {
            put_kit(&mut w, k);
        }
        settle(&mut w);
        let (r, t) = timed(|| w.save());
        r.unwrap_or_else(|e| panic!("save: {e}"));
        t
    });
    vec![(Cmd::SaveKloxy, kloxy), (Cmd::SaveBehind, behind), (Cmd::SaveWriteBack, twin), (Cmd::SaveKits, kits), (Cmd::SaveFirstWriteBack, first)]
}

/// The recorded everyday input, played on the project a few times; the cost of its steps by kind.
pub fn replay(g: &Generated, reps: Reps) -> Vec<(Cmd, Stat)> {
    let recording = Recording::parse(include_str!("everyday.json"));
    let p = g.working_copy("tempo-replay");
    let mut w = Workspace::open(&p.ewf());
    assert!(w.doc.is_open() && w.doc.twin.is_some(), "{:?}", w.doc.error);
    w.follow_pending();
    settle(&mut w);
    let mut costs: Vec<(Kind, f64)> = Vec::new();
    for _ in 0..reps.save.max(2) {
        let played = recording.play(&mut w, g.middle_plant());
        assert!(played.failed.is_empty(), "the recording does not run through: {:?}", played.failed);
        costs.extend(played.costs);
    }
    let of = |kind: Kind| Stat::of(costs.iter().filter(|(k, _)| *k == kind).map(|(_, c)| *c).collect());
    vec![
        (Cmd::ReplayMove, of(Kind::PointerMove)),
        (Cmd::ReplayPress, of(Kind::PointerPress)),
        (Cmd::ReplayRelease, of(Kind::PointerRelease)),
        (Cmd::ReplayCommand, of(Kind::Command)),
        (Cmd::ReplaySettle, of(Kind::Settle)),
        (Cmd::ReplayPicture, of(Kind::Picture)),
    ]
}
