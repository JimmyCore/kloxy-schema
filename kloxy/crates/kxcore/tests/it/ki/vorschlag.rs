//! The AI proposal lies next to the user's work. The user keeps drawing, also on the sheet of the proposal; discarding
//! takes back only the changes of the AI, undo only the user's. On the sample project Mehrzweckhalle Nord.

use kxagents::agents::Store;
use kxcore::settings::SettingsHere;
use kxcore::workspace::PROPOSAL_OPEN;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxmodel::{ElementId, Placement, Sheet};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const PAGE: i64 = 102;

/// Runs `body` on a working copy of the sample project, opened on `PAGE`: once as an EWF project and once as its kloxy
/// twin. The same assertions hold on both; what `body` returns is for the caller to compare between the two.
fn on_both<T>(tag: &str, body: impl Fn(Workspace) -> T) -> (T, T) {
    let _settings = SettingsHere::enter();
    let mut out = Vec::new();
    for kloxy in [false, true] {
        kxcore::settings::update(&json!({ "sheet": { "work_on_kloxy": kloxy } })).expect("settings");
        let p = kxtest::Projekt::mehrzweckhalle(&format!("vorschlag-{tag}-{}", if kloxy { "kxs" } else { "ewf" }));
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

fn model(w: &Workspace) -> Arc<Sheet> {
    w.doc.model(PAGE).unwrap()
}

/// The model as it was at `before` apart from the next element id: ids a discarded proposal used are not given again.
fn same_but_next_id(now: &Sheet, before: &Sheet) -> bool {
    now.next_id >= before.next_id && Sheet { next_id: before.next_id, ..now.clone() } == *before
}

fn device(w: &Workspace, id: ElementId) -> Placement {
    model(w).devices.iter().find(|d| d.id == id).expect("device there").clone()
}

/// Two devices no wire connects (one for the AI, one for the user), and a wire at neither of them.
fn two_devices_and_a_wire(w: &Workspace) -> (Placement, Placement, ElementId) {
    let m = model(w);
    let at = |d: &Placement, p: kxmodel::P| d.pins.iter().any(|q| kxmodel::same(q.at, p));
    let wired = |d: &Placement, x: &kxmodel::Wire| at(d, x.a) || at(d, x.b);
    let devs: Vec<&Placement> = m.devices.iter().filter(|d| !d.tag().is_empty() && !d.pins.is_empty()).collect();
    for a in &devs {
        for b in devs.iter().filter(|b| b.id != a.id) {
            if m.wires.iter().any(|x| wired(a, x) && wired(b, x)) {
                continue;
            }
            if let Some(x) = m.wires.iter().find(|x| !wired(a, x) && !wired(b, x)) {
                return ((*a).clone(), (*b).clone(), x.id);
            }
        }
    }
    panic!("no two separate devices on sheet {PAGE}");
}

/// An arrow key moves by one grid step.
const STEP: f64 = 10.0;

/// The user moves `d` by `dx`, `dy` grid steps with the arrow keys (an undo step of its own).
fn nudge(w: &mut Workspace, d: &Placement, dx: f64, dy: f64) {
    w.set_nudge_age(Duration::from_secs(60));
    w.select_ids(PAGE, d.members.iter().copied());
    let r = exec_arg(w, "edit.nudge", Some(&format!("dx={dx};dy={dy}")));
    assert!(r.ok, "{}", r.message);
    w.view.clear_selection();
}

fn shifted(p: kxmodel::P, dx: f64, dy: f64) -> kxmodel::P {
    [p[0] + dx, p[1] + dy]
}

fn ai_task(w: &mut Workspace) -> u64 {
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = PAGE;
    z
}

/// While a proposal is open the document refuses project-wide work with one message; after discarding it goes on.
#[test]
fn the_document_holds_project_work_while_a_proposal_is_open() {
    on_both("waechter", |mut w| {
        assert!(w.doc.proposal.guard().is_ok() && w.doc.proposal.project_guard().is_ok());
        let z = ai_task(&mut w);
        w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        assert!(w.doc.proposal.is_open() && w.doc.proposal.project_work_waits());
        assert_eq!(w.doc.proposal.guard(), Err(PROPOSAL_OPEN.to_string()));
        assert_eq!(w.doc.proposal.project_guard(), Err(PROPOSAL_OPEN.to_string()));
        assert_eq!(w.rev_start().err().as_deref(), Some(PROPOSAL_OPEN), "revisions wait");
        w.discard_proposal().unwrap();
        assert!(!w.doc.proposal.is_open() && w.doc.proposal.guard().is_ok());
    });
}

#[test]
fn the_user_draws_next_to_the_proposal_and_discard_keeps_the_users_work() {
    on_both("verwerfen", |mut w| {
        let original = model(&w);
        let (ai_dev, mine, wire) = two_devices_and_a_wire(&w);
        let z = ai_task(&mut w);

        // the AI moves its device and places a text
        w.ai_tool(z, "move_objects", &json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 0, "dy": -20})).unwrap();
        let (v, _) = w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        let ai_text = v["handle"].as_u64().or_else(|| v["handles"][0].as_u64());
        assert!(w.proposal_open());

        // the user keeps working next to it, on the same sheet: move, delete, place a text
        nudge(&mut w, &mine, 1.0, 0.0);
        w.select_ids(PAGE, [wire]);
        assert!(exec(&mut w, "mod.delete").ok, "deleting works while a proposal is open");
        assert!(exec(&mut w, "tool.text").ok, "drawing works while a proposal is open");
        let ev = |kind: &str, x: f64, y: f64| InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
        w.input(ev("down", 120.0, 120.0));
        let r = exec_arg(&mut w, "tool.text.commit", Some("10,5\nText des Nutzers"));
        assert!(r.ok, "{}", r.message);
        let user_text = model(&w).texts.iter().find(|t| t.text == "Text des Nutzers").expect("text of the user").id;
        assert!(exec(&mut w, "tool.select").ok);

        // the AI keeps working, the user too (downwards: a second step right would put a pin on the wire of the AI's device)
        w.ai_tool(z, "move_objects", &json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 0, "dy": -10})).unwrap();
        nudge(&mut w, &mine, 0.0, 1.0);

        // only what the AI made new is green, only its changes are counted
        let p = w.ai_snapshot().proposal.expect("proposal open");
        let user_h = kxewf::model::handle(user_text);
        assert!(!p.new.contains(&user_h), "the user's text is not green: {:?}", p.new);
        if let Some(h) = ai_text {
            assert!(p.new.contains(&h), "the AI's text is green: {:?}", p.new);
        }
        assert_eq!((p.new_objects, p.removed), (1, 0), "new only the AI's text, it deleted nothing");

        // undo takes back the user's last step, not the AI's
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0), "only the second nudge is back");
        assert_eq!(device(&w, ai_dev.id).at, shifted(ai_dev.at, 0.0, -30.0), "the AI moved its device further");

        // discarding: gone is only what the AI did
        let msg = w.discard_proposal().expect("proposal open");
        assert!(msg.starts_with("Vorschlag von") && msg.contains(" verworfen.") && !msg.contains("selbst geändert"), "{msg}");
        assert!(!w.proposal_open());
        let m = model(&w);
        assert_eq!(device(&w, ai_dev.id).at, ai_dev.at, "the AI's device is back");
        assert!(!m.texts.iter().any(|t| t.text == "Text der KI"));
        assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0), "the user's nudge stays");
        assert!(!m.has(wire), "the wire stays deleted");
        assert!(m.has(user_text), "the user's text stays");

        // the user takes back the own steps: then everything is as at the start
        for _ in 0..3 {
            assert!(exec(&mut w, "edit.undo").ok);
        }
        assert!(same_but_next_id(&model(&w), &original), "text, wire and nudge of the user back, nothing of the AI left");
        assert!(!w.info().can_undo);
    });
}

#[test]
fn accepted_the_proposal_is_one_step_of_its_own() {
    on_both("annehmen", |mut w| {
        let original = model(&w);
        let (ai_dev, mine, _) = two_devices_and_a_wire(&w);
        let z = ai_task(&mut w);
        w.ai_tool(z, "move_objects", &json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 0, "dy": -20})).unwrap();
        nudge(&mut w, &mine, 1.0, 0.0);
        w.accept_proposal_with(true).unwrap();

        // the accepted proposal is the top step; below it the user's nudge
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(device(&w, ai_dev.id).at, ai_dev.at, "the proposal is back");
        assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0), "the user's nudge stays");
        assert!(exec(&mut w, "edit.undo").ok);
        assert!(same_but_next_id(&model(&w), &original));
        // and again
        assert!(exec(&mut w, "edit.redo").ok && exec(&mut w, "edit.redo").ok);
        assert_eq!(device(&w, ai_dev.id).at, shifted(ai_dev.at, 0.0, -20.0));
        assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0));
    });
}

/// The gate counts only what the proposal brought: a device the user bridges next to it does not block accepting; the
/// AI's bridge does. The gate changes nothing.
#[test]
fn the_gate_counts_only_what_the_proposal_brought() {
    on_both("tor", |mut w| {
        // circuit breakers: pole 1–2 vertical, not bridged yet
        let m = model(&w);
        let pin = |d: &Placement, n: &str| d.pins.iter().find(|p| p.name == n).map(|p| p.at);
        let pole = |d: &Placement| pin(d, "1").zip(pin(d, "2")).filter(|(a, b)| (a[0] - b[0]).abs() < 0.01);
        let mut two = m.devices.iter().filter(|d| !d.tag().is_empty() && pole(d).is_some());
        let (ai_dev, mine) = (two.next().expect("device for the AI").clone(), two.next().expect("device for the user").clone());
        let short = |w: &mut Workspace, d: &Placement| {
            let f = w.doc.connection_findings().unwrap();
            f.iter().any(|x| x.page == PAGE && x.text.starts_with("Kurzschluss") && x.text.contains(&format!("{} ", d.tag())))
        };
        assert!(!short(&mut w, &ai_dev) && !short(&mut w, &mine));
        let z = ai_task(&mut w);

        // the AI bridges its device
        let (a, b) = pole(&ai_dev).unwrap();
        w.ai_tool(z, "draw_wire", &json!({"points": [a, b]})).unwrap();
        assert!(short(&mut w, &ai_dev), "the AI's wire bridges the device");

        // the user bridges the own one next to it, with the mouse
        assert!(exec(&mut w, "tool.line").ok);
        let ev = |kind: &str, p: kxmodel::P| InputEv { kind: kind.into(), page: PAGE, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false };
        let (a, b) = pole(&mine).unwrap();
        w.input_answer(ev("down", a));
        w.input_answer(ev("down", b));
        w.input_answer(ev("cancel", [0.0, 0.0]));
        assert!(exec(&mut w, "tool.select").ok);
        assert!(short(&mut w, &mine), "the user's wire bridges the user's device");

        let gate = |w: &mut Workspace| w.gate_state().err().unwrap_or_default();
        let before = (model(&w), w.doc.is_dirty());
        let found = gate(&mut w);
        assert!(found.iter().any(|f| f.contains(&format!("{} ", ai_dev.tag()))), "the AI's short circuit blocks: {found:?}");
        assert!(!found.iter().any(|f| f.contains(&format!("{} ", mine.tag()))), "the user's does not: {found:?}");
        assert_eq!((model(&w), w.doc.is_dirty()), before, "the gate changes nothing");

        // the AI keeps working (the user worked between two tools): same result
        w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        assert_eq!(gate(&mut w), found);
        // accepting works only once the AI takes its bridge away
        assert!(w.accept_proposal().is_err());
        let bridge = w.ai_snapshot().proposal.expect("proposal open").new.into_iter().find(|h| model(&w).wires.iter().any(|x| kxewf::model::handle(x.id) == *h)).expect("wire of the AI");
        w.ai_tool(z, "delete_objects", &json!({"handles": [bridge]})).unwrap();
        assert!(w.gate_state().is_ok(), "{:?}", w.gate_state());
        assert!(w.accept_proposal().is_ok());
        assert!(short(&mut w, &mine), "the user's work stays");
    });
}

#[test]
fn what_the_user_reworked_stays_when_the_proposal_goes() {
    on_both("nacharbeit", |mut w| {
        let (ai_dev, _, _) = two_devices_and_a_wire(&w);
        let z = ai_task(&mut w);
        w.ai_tool(z, "move_objects", &json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 0, "dy": -20})).unwrap();
        // the user moves the AI's device further
        nudge(&mut w, &ai_dev, 1.0, 0.0);
        let msg = w.discard_proposal().unwrap();
        assert!(msg.contains("selbst geändert"), "{msg}");
        assert_eq!(device(&w, ai_dev.id).at, shifted(ai_dev.at, STEP, -20.0), "it stays where the user left it");
    });
}

/// The state report names the open proposal with what is new in it; saving waits until it is accepted, and the accepted
/// proposal is one undo step.
#[test]
fn the_snapshot_names_the_open_proposal_saving_waits_and_accepting_is_one_undo_step() {
    on_both("zustandsbild", |mut w| {
        let z = ai_task(&mut w);
        let n0 = model(&w).order.len();
        let sym = w.doc.book.search("schütz", false, 3).first().unwrap().id.clone();
        let (v, line) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": sym, "x": 300, "y": 400})).expect("place_symbol");
        assert!(line.contains("platziert"), "{line}");
        assert!(v["handle"].is_number());
        assert!(w.proposal_open());
        let snap = w.ai_snapshot();
        let p = snap.proposal.expect("proposal in the state report");
        // the new objects are green (they start at place n0)
        let mut new: Vec<u64> = model(&w).order[n0..].iter().map(|i| kxewf::model::handle(*i)).collect();
        new.sort();
        assert_eq!((p.page, p.new), (PAGE, new));
        assert!(p.new_objects > 0);
        assert!(snap.changed.contains(&PAGE), "the sheet counts as changed");
        // meanwhile the user may not save (but may draw, see above)
        assert!(!exec(&mut w, "file.save").ok);
        // accept: one undo step
        let r = w.accept_proposal();
        assert!(r.is_ok(), "{r:?}");
        assert!(!w.proposal_open());
        assert!(model(&w).order.len() > n0);
        assert!(w.info().can_undo);
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(model(&w).order.len(), n0, "a single undo step takes the proposal back");
    });
}

/// Discarding is no undo step and leaves nothing to save.
#[test]
fn discarding_restores_the_sheet_and_is_no_undo_step() {
    on_both("verwerfen-stand", |mut w| {
        let z = ai_task(&mut w);
        let before = w.doc.page_bytes(PAGE).0;
        let n0 = model(&w).order.len();
        let sym = w.doc.book.search("schütz", false, 3).first().unwrap().id.clone();
        w.ai_tool(z, "place_symbol", &json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
        w.ai_tool(z, "draw_wire", &json!({"points": [[300, 400], [300, 500]]})).unwrap();
        assert!(model(&w).order.len() > n0);
        assert!(w.discard_proposal().is_some());
        assert_eq!(model(&w).order.len(), n0);
        assert_eq!(w.doc.page_bytes(PAGE).0, before, "discarding restores the sheet");
        assert!(!w.info().can_undo, "discarding is no undo step");
        assert!(!w.info().dirty, "nothing to save");
        assert!(w.discard_proposal().is_none());
    });
}

/// What a proposal shows of itself: the counts of the state report and how many elements are green.
fn shown(w: &mut Workspace) -> (usize, usize, usize, bool) {
    let p = w.ai_snapshot().proposal.expect("proposal open");
    (p.new_objects, p.removed, p.modified, !p.new.is_empty())
}

/// Every tool the proposal tests use gives the same on both stores: what opens the proposal, what the state report counts,
/// what the gate finds, and that discarding gives the sheet back as it was.
#[test]
fn every_ai_tool_proposes_the_same_on_both_stores() {
    let (ewf, kloxy) = on_both("werkzeuge", |mut w| {
        let original = model(&w);
        let (ai_dev, _, wire) = two_devices_and_a_wire(&w);
        let z = ai_task(&mut w);
        let mut seen = Vec::new();

        // reading opens no proposal
        let (v, _) = w.ai_tool(z, "list_pages", &json!({})).unwrap();
        assert!(v.to_string().contains("102"));
        let (v, _) = w.ai_tool(z, "get_page", &json!({"page": PAGE, "overview": true})).unwrap();
        seen.push(v["devices"].as_array().map(|d| d.len()));
        assert!(!w.proposal_open());

        let sym = w.doc.book.search("schütz", false, 3).first().unwrap().id.clone();
        for (name, input) in [
            ("place_symbol", json!({"symbol_id": sym, "x": 300, "y": 400})),
            ("add_text", json!({"x": 300, "y": 300, "text": "Text der KI"})),
            ("add_junction", json!({"x": 500, "y": 300})),
            ("draw_wire", json!({"points": [[300, 400], [300, 500]]})),
            ("move_objects", json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 0, "dy": -20})),
            ("delete_objects", json!({"handles": [kxewf::model::handle(wire)]})),
        ] {
            let (v, line) = w.ai_tool(z, name, &input).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(w.proposal_open(), "{name} opens the proposal");
            seen.push(Some(v.get("changes").and_then(|c| c.as_array()).map_or(0, |c| c.len())));
            assert!(!line.is_empty());
        }
        let counts = shown(&mut w);
        let (v, _) = w.ai_tool(z, "check_consistency", &json!({})).unwrap();
        let new = v["new_findings"].as_array().map(|f| f.len());
        // the AI placed and drew: new things, a deleted wire, a moved device
        assert!(counts.0 >= 4 && counts.1 == 1 && counts.2 >= 1 && counts.3, "{counts:?}");
        // the sheet the AI worked on reads back
        let (v, _) = w.ai_tool(z, "get_page", &json!({"page": PAGE})).unwrap();
        assert!(v["texts"].to_string().contains("Text der KI"));
        seen.push(new);

        w.discard_proposal().unwrap();
        assert!(same_but_next_id(&model(&w), &original), "discarding gives the sheet back");
        assert!(!w.info().can_undo && !w.info().dirty);
        (seen, counts)
    });
    assert_eq!(ewf, kloxy, "the same proposal on both stores");
}

/// A tool that breaks a rule is taken back whole, on both stores; what the AI did before stays. A proposal only that tool
/// opened is gone again.
#[test]
fn a_refused_tool_is_rolled_back_on_both_stores() {
    on_both("verweigert", |mut w| {
        let original = model(&w);
        let (ai_dev, _, _) = two_devices_and_a_wire(&w);
        let z = ai_task(&mut w);
        let beside = json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 5000, "dy": 0});
        let err = w.ai_tool(z, "move_objects", &beside).unwrap_err();
        assert!(err.contains("ausserhalb des Blatts"), "{err}");
        assert!(!w.proposal_open(), "the refused tool leaves no proposal");
        assert!(same_but_next_id(&model(&w), &original));

        // inside a proposal: the earlier work stays, the refused step is gone
        w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        let with_text = model(&w);
        let err = w.ai_tool(z, "move_objects", &beside).unwrap_err();
        assert!(err.contains("ausserhalb des Blatts"), "{err}");
        assert!(w.proposal_open());
        assert!(same_but_next_id(&model(&w), &with_text), "only the refused step is taken back");
        w.discard_proposal().unwrap();
        assert!(same_but_next_id(&model(&w), &original));
    });
}

/// An AI command runs inside the proposal on both stores: it is not a step of the user, discarding takes it back,
/// accepting is one undo step.
#[test]
fn an_ai_command_runs_inside_the_proposal_on_both_stores() {
    on_both("befehl", |mut w| {
        let before = w.doc.page_bytes(PAGE).0;
        let z = ai_task(&mut w);
        w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        let (v, _) = w.ai_tool(z, "run_command", &json!({"id": "term.number", "all": true})).unwrap();
        assert_eq!(v["command"], "term.number");
        assert!(w.proposal_open() && !w.info().can_undo, "the command's step goes into the proposal");
        w.discard_proposal().unwrap();
        assert_eq!(w.doc.page_bytes(PAGE).0, before, "discarding takes the command back with the rest");
        assert!(!w.info().can_undo && !w.info().dirty);

        w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        w.ai_tool(z, "run_command", &json!({"id": "term.number", "all": true})).unwrap();
        w.accept_proposal().unwrap();
        assert!(w.info().can_undo);
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(w.doc.page_bytes(PAGE).0, before);
        assert!(!w.info().can_undo, "exactly one step");
    });
}

/// What a sheet shows, apart from the ids: the devices with their tag and place, the texts, the count of wires and junctions.
type Digest = (Vec<(String, [i64; 2])>, Vec<(String, [i64; 2])>, usize, usize);

fn digest(m: &Sheet) -> Digest {
    let round = |p: kxmodel::P| [p[0].round() as i64, p[1].round() as i64];
    let mut devices: Vec<_> = m.devices.iter().map(|d| (d.tag(), round(d.at))).collect();
    let mut texts: Vec<_> = m.texts.iter().map(|t| (t.text.clone(), round(t.at))).collect();
    devices.sort();
    texts.sort();
    (devices, texts, m.wires.len(), m.junctions.len())
}

/// A kloxy twin with an accepted proposal writes back to the EWF project what the same accepted proposal gives on EWF.
#[test]
fn a_twin_with_an_accepted_proposal_writes_back_what_the_proposal_gives_on_ewf() {
    let (ewf, twin) = on_both("rueckschreiben", |mut w| {
        let (ai_dev, _, _) = two_devices_and_a_wire(&w);
        let z = ai_task(&mut w);
        w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
        w.ai_tool(z, "move_objects", &json!({"handles": [kxewf::model::handle(ai_dev.id)], "dx": 0, "dy": -20})).unwrap();
        w.ai_tool(z, "draw_wire", &json!({"points": [[300, 400], [300, 500]]})).unwrap();
        w.accept_proposal().unwrap();
        w.save().expect("saved");
        assert!(!w.info().dirty);
        // the EWF project as it is on disk now
        let path = std::path::PathBuf::from(w.info().path.expect("path"));
        let mut s = kxewf::session::Session::open(&path).expect("EWF project");
        s.ensure_loaded(PAGE).unwrap();
        digest(&s.model(PAGE).unwrap())
    });
    assert!(ewf.1.iter().any(|t| t.0 == "Text der KI"));
    assert_eq!(twin, ewf, "the written EWF project is the same");
}
