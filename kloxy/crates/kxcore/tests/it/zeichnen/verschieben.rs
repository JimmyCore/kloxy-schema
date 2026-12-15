//! Dragging devices and wires: what follows, what tears off, preview equals result.

use super::hilfe::*;
use kxcore::Tool;

/// Two devices placed pin on pin (the plan reports "connected"); dragging one away: no wire follows, the link is
/// silently gone.
#[test]
fn direct_pin_to_pin_link_is_torn_off_by_dragging() {
    let (mut w, _p) = open("b13");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let a_sel = w.sel();
    let pa = pins_in(&w, &a_sel);
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let high = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    // second device right below: its upper pin on the lower pin of the first
    let at2 = [FAR[0], FAR[1] - (high[1] - low[1])];
    let mv = w.input(ev("move", at2[0], at2[1]));
    let plan = mv.place_plan.unwrap();
    let joined = plan.pins.iter().any(|p| p.connected && near(p.p, low, 0.01));
    eprintln!("Plan verbunden am Anschluss {low:?}: {joined}");
    w.input(ev("down", at2[0], at2[1]));
    let b_sel = w.sel();
    exec(&mut w, "tool.select");
    let dp = stroke_point(&mut w, &b_sel, &pa);
    w.input(ev("down", dp[0], dp[1]));
    assert!(w.sel().iter().any(|i| b_sel.contains(i)));
    w.input(ev("move", dp[0] + 40.0, dp[1] - 30.0));
    let out = w.input(ev("up", dp[0] + 40.0, dp[1] - 30.0));
    assert!(out.committed.is_some());
    let pb = pins_in(&w, &w.sel());
    let b_top = *pb.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let linked = lines(&w).iter().any(|(_, l)| near([l[0], l[1]], low, 0.01) || near([l[2], l[3]], low, 0.01))
        && lines(&w).iter().any(|(_, l)| near([l[0], l[1]], b_top, 0.01) || near([l[2], l[3]], b_top, 0.01));
    assert!(linked, "die direkte Verbindung {low:?} ist nach dem Verschieben ohne Leitung weg (oberer Anschluss jetzt {b_top:?})");
}

/// A branch on a stub: the stub slides, the branch stays attached at the old place. Planned with the blind L-route,
/// so the outcome does not depend on the router of the sheet.
#[test]
fn branch_on_slid_stub() {
    let (mut w, _p) = open("p1");
    let _a = put_line(&mut w, [6000.0, 6004.0], [6400.0, 6004.0]);
    let _b = put_line(&mut w, [6200.0, 6004.0], [6200.0, 6204.0]);
    let m1 = put_line(&mut w, [6200.0, 6204.0], [6100.0, 6204.0]);
    let _c = put_line(&mut w, [6200.0, 6104.0], [6300.0, 6104.0]);
    let m1 = id(&w, m1);
    let m = model(&w);
    let moved: std::collections::HashSet<_> = [m1].into_iter().collect();
    let plan = kxmodel::follow::plan_move(&kxmodel::follow::Fabric::of(&m), &moved, [30.0, 0.0], &kxcore::tools::follow_route);
    // the lines after the move: the moved one, the changed ones, the new ones
    let mut ls: Vec<(Option<kxmodel::ElementId>, [f64; 4])> = lines(&w).iter().map(|(i, l)| (m.at_pos(*i), *l)).collect();
    ls.retain(|(i, _)| !i.is_some_and(|i| plan.remove.contains(&i)));
    for (i, l) in ls.iter_mut() {
        if *i == Some(m1) {
            *l = [l[0] + 30.0, l[1], l[2] + 30.0, l[3]];
        }
        if let Some(c) = plan.change.iter().find(|(c, _)| Some(*c) == *i) {
            *l = c.1;
        }
    }
    ls.extend(plan.add.iter().map(|l| (None, *l)));
    let held = ls
        .iter()
        .filter(|(_, l)| {
            !(near([l[0], l[1]], [6200.0, 6104.0], 0.01) && near([l[2], l[3]], [6300.0, 6104.0], 0.01) || near([l[2], l[3]], [6200.0, 6104.0], 0.01) && near([l[0], l[1]], [6300.0, 6104.0], 0.01))
        })
        .any(|(_, l)| on_seg([6200.0, 6104.0], l));
    assert!(held, "Abzweig (6200, 6104) hängt nach dem Gleiten frei: {ls:?}");
}

/// Pin on pin plus a wire at the same point: drag the device away.
#[test]
fn pin_on_pin_with_wire() {
    let (mut w, _p) = open("p2");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let pa = pins_in(&w, &w.sel());
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let high = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let at2 = [FAR[0], FAR[1] - (high[1] - low[1])];
    w.input(ev("move", at2[0], at2[1]));
    w.input(ev("down", at2[0], at2[1]));
    let b_ids = w.sel_ids();
    exec(&mut w, "tool.select");
    put_line(&mut w, low, [low[0] + 100.0, low[1]]);
    move_with_wires(&mut w, &b_ids, [40.0, -30.0]);
    let nb: Vec<usize> = b_ids.iter().map(|i| pos(&w, *i)).collect();
    let pb = pins_in(&w, &nb);
    let b_top = *pb.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let ls = lines(&w);
    let linked = ls.iter().any(|(_, l)| near([l[0], l[1]], b_top, 0.01) || near([l[2], l[3]], b_top, 0.01));
    eprintln!("P2 low {low:?} b_top {b_top:?} Leitungen {:?}", ls.iter().filter(|(_, l)| l[0] > 5900.0).collect::<Vec<_>>());
    assert!(linked, "Anschluss-auf-Anschluss mit Leitung: Verbindung weg");
}

/// The following wire must not end up on another one: a device hangs on a horizontal rail with a short stub and is
/// moved sideways further than the stub is long.
#[test]
fn follow_route_runs_along_the_busbar() {
    let (mut w, _p) = open("b6");
    start_place(&mut w, "schliesser");
    let at = [FAR[0], FAR[1]];
    w.input(ev("move", at[0], at[1]));
    w.input(ev("down", at[0], at[1]));
    let sel = w.sel();
    let pins = pins_in(&w, &sel);
    assert!(pins.len() >= 2);
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    exec(&mut w, "tool.select");
    let rail_y = top[1] + 20.0;
    put_line(&mut w, [top[0] - 300.0, rail_y], [top[0] + 300.0, rail_y]);
    put_line(&mut w, [top[0], rail_y], top);
    let dp = {
        let items = w.doc.page_items(PAGE);
        items
            .iter()
            .find_map(|it| match (&it.prim, it.obj) {
                (kxmodel::draw::Prim::Path { pts, .. }, Some(o)) if sel.contains(&pos(&w, o)) && pts.len() >= 2 && (pts[0][1] - rail_y).abs() > 8.0 && (pts[0][1] - top[1]).abs() > 3.0 => Some(pts[0]),
                _ => None,
            })
            .unwrap()
    };
    w.input(ev("down", dp[0], dp[1]));
    w.input(ev("move", dp[0] + 60.0, dp[1]));
    let out = w.input(ev("up", dp[0] + 60.0, dp[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    let ls = lines(&w);
    let on_rail: Vec<_> = ls.iter().filter(|(_, l)| (l[1] - rail_y).abs() < 0.01 && (l[3] - rail_y).abs() < 0.01).collect();
    eprintln!("Stücke auf Schienenhöhe: {on_rail:?}");
    assert_eq!(on_rail.len(), 1, "neben der Schiene liegt ein zweites Stück deckungsgleich auf ihr");
}

/// Nets of `before` that share a net in `after`, by the pins in them: each entry names two pins whose nets the step
/// joined.
fn joined_nets(before: &kxmodel::Sheet, after: &kxmodel::Sheet) -> Vec<(kxmodel::ElementId, kxmodel::ElementId)> {
    let mut first: std::collections::HashMap<usize, (Option<usize>, kxmodel::ElementId)> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for pin in before.devices.iter().flat_map(|d| d.pins.iter()) {
        let (Some(was), Some(now)) = (before.net_of(pin.id), after.net_of(pin.id)) else { continue };
        match first.get(&now) {
            None => {
                first.insert(now, (Some(was), pin.id));
            }
            Some((Some(w), other)) if *w != was => out.push((*other, pin.id)),
            _ => {}
        }
    }
    out
}

/// Does a pin of the moved device (`members`) land on a pin or a wire of another net? Then the step joins nets by the
/// pin itself, not by a wire that follows.
fn pin_lands_on_foreign(before: &kxmodel::Sheet, after: &kxmodel::Sheet, members: &[kxmodel::ElementId]) -> bool {
    let Some(dev) = before.devices.iter().find(|d| d.members == members) else { return false };
    let on_wire = |p: kxmodel::P, w: &kxmodel::Wire| {
        (p[0] >= w.a[0].min(w.b[0]) - 0.01 && p[0] <= w.a[0].max(w.b[0]) + 0.01 && p[1] >= w.a[1].min(w.b[1]) - 0.01 && p[1] <= w.a[1].max(w.b[1]) + 0.01) && (w.horizontal() || w.vertical())
    };
    dev.pins.iter().any(|pin| {
        let Some(new) = after.pins().find(|(_, q)| q.id == pin.id).map(|(_, q)| q.at) else { return false };
        let net = before.net_of(pin.id);
        let on_pin = before.pins().any(|(d, q)| d.id != dev.id && kxmodel::same(q.at, new) && before.net_of(q.id) != net);
        on_pin || before.wires.iter().any(|w| on_wire(new, w) && before.net_of(w.id) != net)
    })
}

/// Moving a device with the arrow keys lays its following wires around the other nets: they never run along a foreign
/// wire or over a foreign pin. The steps are off the pin grid of the neighbours, so no pin lands on another one.
#[test]
fn following_wires_of_a_nudged_device_join_no_nets() {
    let (mut w, _p) = open("folgeleitungen");
    for (page, tag, step) in [(102, "102Q2", "dx=3;dy=5"), (102, "102M2", "dx=3;dy=5"), (103, "103A2", "dx=0;dy=2"), (104, "104R2", "dx=3;dy=5")] {
        let before = w.doc.model(page).unwrap();
        let dev = before.devices.iter().find(|d| d.tag().trim_start_matches('-') == tag).unwrap_or_else(|| panic!("device -{tag}"));
        w.select_ids(page, dev.members.iter().copied());
        let r = exec_arg(&mut w, "edit.nudge", Some(step));
        assert!(r.ok, "-{tag} {step}: {}", r.message);
        let after = w.doc.model(page).unwrap();
        assert_ne!(after, before, "-{tag} moved");
        assert!(joined_nets(&before, &after).is_empty(), "-{tag} {step} joined nets: {:?}", joined_nets(&before, &after));
        assert!(w.undo());
    }
}

/// Every device of every wiring sheet of the sample, moved with the arrow keys like a user does: no step may join two
/// nets. A step the rules refuse leaves the sheet as it was.
#[test]
#[ignore = "tief: moves every device of the sample project several times"]
fn tief_moving_devices_on_the_sample_joins_no_nets() {
    let (mut w, _p) = open("alle-geraete");
    let pages: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).collect();
    let (mut moved, mut refused, mut joined, mut landed) = (0, 0, Vec::new(), 0);
    let (mut slowest_move, mut slowest_refusal) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for page in pages {
        let m = w.doc.model(page).unwrap();
        let devs: Vec<(String, Vec<kxmodel::ElementId>)> =
            m.devices.iter().filter(|d| d.pins.iter().any(|p| m.net_of(p.id).is_some_and(|n| m.nets[n].pins.len() > 1))).map(|d| (d.tag().to_string(), d.members.clone())).collect();
        for (tag, members) in devs {
            for step in ["dx=2;dy=0", "dx=0;dy=2", "dx=-2;dy=0", "dx=0;dy=-2", "dx=3;dy=5"] {
                let before = w.doc.model(page).unwrap();
                w.select_ids(page, members.iter().copied());
                let t = std::time::Instant::now();
                let r = exec_arg(&mut w, "edit.nudge", Some(step));
                let took = t.elapsed();
                let after = w.doc.model(page).unwrap();
                if !r.ok {
                    slowest_refusal = slowest_refusal.max(took);
                } else {
                    slowest_move = slowest_move.max(took);
                }
                if !r.ok {
                    refused += 1;
                    assert_eq!(after, before, "a refused step changes nothing ({})", r.message);
                    continue;
                }
                moved += 1;
                let j = joined_nets(&before, &after);
                if !j.is_empty() {
                    let by_pin = pin_lands_on_foreign(&before, &after, &members);
                    landed += by_pin as usize;
                    let name =
                        |id: kxmodel::ElementId| before.devices.iter().find_map(|d| d.pins.iter().find(|p| p.id == id).map(|p| format!("{}:{}@{:?}", d.tag(), p.name, p.at))).unwrap_or_default();
                    let pairs: Vec<String> = j.iter().take(3).map(|(a, b)| format!("{} + {}", name(*a), name(*b))).collect();
                    joined.push(format!(
                        "sheet {page}, {tag} {step}: {} joined ({}), e.g. {}",
                        j.len(),
                        if by_pin { "pin landed on a foreign pin or wire" } else { "following wire" },
                        pairs.join("; ")
                    ));
                }
                assert!(w.undo());
            }
        }
    }
    eprintln!(
        "moved {moved}, refused {refused}, joined {} (pin landed on foreign pin or wire: {landed}, following wire: {}); slowest move {slowest_move:?}, slowest refusal {slowest_refusal:?}",
        joined.len(),
        joined.len() - landed
    );
    for j in joined.iter().take(30) {
        eprintln!("  {j}");
    }
    assert!(joined.is_empty(), "{} of {moved} moves joined nets", joined.len());
}

/// Pairs of wires of different nets in the test area that lie on top of each other along a stretch.
fn foreign_overlaps(w: &Workspace) -> Vec<(kxmodel::ElementId, kxmodel::ElementId)> {
    let m = w.doc.model(PAGE).unwrap();
    let ws: Vec<&kxmodel::Wire> = m.wires.iter().filter(|x| x.a[0] > 5900.0 && x.a[1] > 5800.0).collect();
    let pairs = (0..ws.len()).flat_map(|i| (i + 1..ws.len()).map(move |j| (i, j)));
    pairs.filter(|&(i, j)| ws[i].overlap(ws[j]) > 0.01 && m.net_of(ws[i].id) != m.net_of(ws[j].id)).map(|(i, j)| (ws[i].id, ws[j].id)).collect()
}

fn net(w: &Workspace, id: kxmodel::ElementId) -> Option<usize> {
    w.doc.model(PAGE).unwrap().net_of(id)
}

/// Number of nets the wires of the test area belong to.
fn nets_in_area(w: &Workspace) -> usize {
    let m = w.doc.model(PAGE).unwrap();
    m.wires.iter().filter(|x| x.a[0] > 5900.0 && x.a[1] > 5800.0).filter_map(|x| m.net_of(x.id)).collect::<std::collections::BTreeSet<_>>().len()
}

/// A rail and a bent stub of another net whose end lies on the rail without a dot (a T without a dot: not connected).
fn rail_and_bent_stub(w: &mut Workspace) -> (kxmodel::ElementId, kxmodel::ElementId) {
    let rail = put_line(w, [6000.0, 6004.0], [6200.0, 6004.0]);
    put_line(w, [6100.0, 6004.0], [6100.0, 6104.0]);
    let bend = put_line(w, [6100.0, 6104.0], [6150.0, 6104.0]);
    let (rail, bend) = (id(w, rail), id(w, bend));
    let m = w.doc.model(PAGE).unwrap();
    assert_eq!(m.conductor_of(bend).map(|c| (c.a, c.b)), Some((kxmodel::End::OnWire(rail), kxmodel::End::Free)), "the T without a dot is not connected");
    assert_ne!(net(w, rail), net(w, bend));
    (rail, bend)
}

/// Moving a piece of a stub onto the rail of another net is refused, with the mouse and with the arrow keys: nothing
/// lies on top of each other, the nets stay apart, no undo step is left.
#[test]
fn moving_a_wire_onto_another_is_refused() {
    let (mut w, _p) = open("auf-schiene");
    let (rail, bend) = rail_and_bent_stub(&mut w);
    let before = w.doc.model(PAGE).unwrap();
    let steps = w.info().can_undo;

    // arrow keys: 2 grid steps right, 10 down puts the bend onto the rail
    w.select_ids(PAGE, [bend]);
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=2;dy=-10"));
    assert!(!r.ok && r.message.starts_with("Leitung ") && r.message.contains(" läge auf Leitung "), "{}", r.message);

    // mouse: grab the bend in the middle and drop it on the rail
    exec(&mut w, "tool.select");
    w.select_ids(PAGE, [bend]);
    w.input(ev("down", 6125.0, 6104.0));
    for k in 1..=4 {
        w.input(ev("move", 6125.0 + 5.0 * k as f64, 6104.0 - 25.0 * k as f64));
    }
    let up = w.input(ev("up", 6145.0, 6004.0));
    assert!(up.message.contains(" läge auf Leitung "), "{}", up.message);

    // ids are never given again, so only the id the next element gets differs
    let same = |m: &kxmodel::Sheet| kxmodel::Sheet { next_id: Default::default(), ..m.clone() };
    assert_eq!(same(&w.doc.model(PAGE).unwrap()), same(&before), "nothing changed");
    assert!(foreign_overlaps(&w).is_empty() && net(&w, rail) != net(&w, bend));
    assert_eq!(w.info().can_undo, steps, "a refused step leaves no undo step");
}

/// Moving the rail and a stub with the arrow keys: the stub is not connected (a T without a dot), so it does not
/// follow; whatever the step does, no wire ends up on a wire of another net and the nets stay apart.
#[test]
fn nudging_wires_lays_no_wire_on_another_net() {
    let (mut w, _p) = open("schiene-stich");
    let rail = put_line(&mut w, [6000.0, 6004.0], [6100.0, 6004.0]);
    let up = put_line(&mut w, [6100.0, 6004.0], [6100.0, 5904.0]);
    let stub = put_line(&mut w, [6050.0, 6004.0], [6050.0, 6104.0]);
    let bend = put_line(&mut w, [6050.0, 6104.0], [6000.0, 6104.0]);
    let (rail, up, stub, bend) = (id(&w, rail), id(&w, up), id(&w, stub), id(&w, bend));
    assert_ne!(net(&w, rail), net(&w, stub));
    assert_eq!(nets_in_area(&w), 2);
    w.select_ids(PAGE, [up, bend]);
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=2;dy=20"));
    assert!(r.ok || r.message.contains(" läge auf Leitung "), "{}", r.message);
    assert!(foreign_overlaps(&w).is_empty(), "{:?} ({})", foreign_overlaps(&w), r.message);
    assert_eq!(nets_in_area(&w), 2, "the nets stay apart ({})", r.message);
}

/// Dragging a device is one step with a preview; undo restores the sheet exactly, redo brings the move back.
#[test]
fn drag_moves_device_and_undo_restores_exactly() {
    let (mut w, _p) = open("drag");
    let before = bytes(&mut w);
    let p = device_point(&mut w, PAGE);
    w.input(ev("down", p[0], p[1]));
    let mv = w.input(ev("move", p[0] + 40.0, p[1] + 20.0));
    assert!(mv.drag.is_some(), "no drag preview");
    let up = w.input(ev("up", p[0] + 40.0, p[1] + 20.0));
    assert!(up.committed.is_some());
    assert!(w.info().dirty && w.info().can_undo);
    let after = bytes(&mut w);
    assert_ne!(before, after, "the sheet did not change");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), before, "undo must restore the sheet");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(bytes(&mut w), after);
}

#[test]
fn click_without_movement_changes_nothing() {
    let (mut w, _p) = open("noop");
    let p = device_point(&mut w, PAGE);
    w.input(ev("down", p[0], p[1]));
    let up = w.input(ev("up", p[0], p[1]));
    assert!(up.committed.is_none());
    assert!(!w.info().can_undo, "a click is no undo step");
}

/// The move command: base point click, preview, target click; one undo step; Esc cancels.
#[test]
fn move_command_takes_base_and_target_clicks_and_is_one_undo_step() {
    let (mut w, _p) = open("movecmd");
    // refused without a selection
    assert!(!exec(&mut w, "mod.move").ok);
    let p = device_point(&mut w, PAGE);
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let before = bytes(&mut w);
    assert!(exec(&mut w, "mod.move").ok);
    assert_eq!(w.tool(), Tool::Move);
    assert!(!w.view.selection().is_empty(), "the selection stays for the move");
    // base point, then preview, then a target 30 pt further right
    w.input(ev("down", p[0], p[1]));
    let out = w.input(ev("move", p[0] + 30.0, p[1]));
    assert!(out.drag.is_some(), "preview as when dragging");
    let out = w.input(ev("down", p[0] + 30.0, p[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(w.tool(), Tool::Select);
    assert_ne!(bytes(&mut w), before);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), before);
    // Esc cancels, nothing moves
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(exec(&mut w, "mod.move").ok);
    w.input(ev("down", p[0], p[1]));
    w.input(ev("move", p[0] + 30.0, p[1]));
    w.input(ev("cancel", 0.0, 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert_eq!(bytes(&mut w), before);
}
