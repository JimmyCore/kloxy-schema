//! Tests of the context menu and the commands of package E (typical, rename, folders). Work on a copy of the sample project
//! (sheet 100 principle diagram of plant `L01`, 101 supply, 102 fan power section); the company folder is in a temp folder.

use kxcore::context::{ContextMenu, MenuItem};
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::draw::Prim;
use kxmodel::ElementId;

/// The principle diagram of the sample.
const PRINCIPLE: i64 = 100;
/// The supply sheet: has free texts.
const SUPPLY: i64 = 101;
/// The fan power section: contactors, motors, terminals, wires and junctions.
const POWER: i64 = 102;

/// Working copy of the sample with an own company folder next to it; hold both as `_p` (copy and mark).
fn open(tag: &str) -> (Workspace, (kxtest::Projekt, kxcore::projdata::CompanyDirHere)) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("context-{tag}"));
    let firma = kxcore::projdata::CompanyDirHere::enter(proj.firma());
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, (proj, firma))
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().order.len()
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

/// The symbol of the device with this tag on the sheet.
fn device(w: &Workspace, page: i64, tag: &str) -> ElementId {
    w.doc.model(page).unwrap().devices.iter().find(|d| d.tag() == tag).unwrap_or_else(|| panic!("Gerät {tag} auf Blatt {page}")).symbol
}

/// Spots on the drawing of an element where a click should hit it: the middles of its strokes first, then their corners,
/// for a text its middle.
fn probes(w: &mut Workspace, page: i64, id: ElementId) -> Vec<[f64; 2]> {
    let (mut mids, mut corners) = (Vec::new(), Vec::new());
    for it in w.doc.page_items(page).iter().filter(|i| i.obj == Some(id)) {
        match &it.prim {
            Prim::Path { pts, .. } => {
                mids.extend(pts.windows(2).map(|s| [(s[0][0] + s[1][0]) / 2.0, (s[0][1] + s[1][1]) / 2.0]));
                corners.extend(pts.iter().copied());
            }
            Prim::Text { .. } => {
                let b = kxsdk::api::geom::prim_bbox(&it.prim);
                mids.push([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
            }
            _ => {}
        }
    }
    mids.extend(corners);
    mids
}

/// Right-clicks on the first of the elements (at the first spot of its drawing) that gives a menu `want` accepts.
fn click_on(w: &mut Workspace, page: i64, ids: &[ElementId], tol: f64, want: impl Fn(&ContextMenu, ElementId) -> bool) -> ([f64; 2], ElementId, ContextMenu) {
    for id in ids {
        for p in probes(w, page, *id) {
            let m = w.context_items(page, p, tol);
            if want(&m, *id) {
                return (p, *id, m);
            }
        }
    }
    panic!("kein Rechtsklick auf Blatt {page} trifft eines von {} Elementen wie verlangt", ids.len());
}

/// Right-click on the device with this tag; the menu has the target `target`.
fn click_device(w: &mut Workspace, page: i64, tag: &str, target: &str) -> ([f64; 2], ElementId, ContextMenu) {
    let sym = device(w, page, tag);
    click_on(w, page, &[sym], 2.0, |m, id| m.target == target && m.selection.contains(&id))
}

/// A spot of the sheet where a right click finds nothing: the first on a grid inside the frame.
fn empty_spot(w: &mut Workspace, page: i64) -> [f64; 2] {
    let f = w.doc.model(page).unwrap().header.frame;
    let mut y = f[1] + 30.0;
    while y < f[3] {
        let mut x = f[0] + 30.0;
        while x < f[2] {
            if w.context_items(page, [x, y], 2.0).target == "empty" {
                return [x, y];
            }
            x += 30.0;
        }
        y += 30.0;
    }
    panic!("Blatt {page} hat keine freie Stelle");
}

/// A pipe or wire of the sheet that a click hits as a wire (not a device or another wire over it).
fn wire_point(w: &mut Workspace, page: i64, tol: f64, plain_ok: bool) -> ([f64; 2], ElementId, ContextMenu) {
    let ids: Vec<ElementId> = w.doc.model(page).unwrap().wires.iter().map(|x| x.id).collect();
    click_on(w, page, &ids, tol, |m, id| m.target == "wire" && m.selection == vec![id] && (plain_ok || m.items.iter().any(|i| i.cmd == "pr.arrow")))
}

fn find<'a>(m: &'a ContextMenu, cmd: &str) -> Option<&'a MenuItem> {
    fn walk<'a>(v: &'a [MenuItem], cmd: &str) -> Option<&'a MenuItem> {
        v.iter().find_map(|i| if i.kind == "item" && i.cmd == cmd { Some(i) } else { walk(&i.items, cmd) })
    }
    walk(&m.items, cmd)
}

fn has(m: &ContextMenu, cmd: &str) -> bool {
    find(m, cmd).is_some()
}

fn cmds(m: &ContextMenu) -> Vec<String> {
    m.items.iter().filter(|i| i.kind == "item").map(|i| i.cmd.clone()).collect()
}

fn labels(w: &Workspace) -> usize {
    w.doc.plant_model().unwrap().princ_labels.iter().filter(|l| l.page == PRINCIPLE).count()
}

/// The middle for a typical of size `size` on the principle sheet: below its drawing, where nothing stands.
fn typical_mid(w: &mut Workspace, size: [f64; 2]) -> [f64; 2] {
    let items = w.doc.page_items(PRINCIPLE);
    let m = w.doc.model(PRINCIPLE).unwrap();
    let (mut x0, mut x1, mut y1) = (f64::MAX, f64::MIN, f64::MIN);
    for it in items.iter().filter(|i| i.obj.is_some_and(|o| !matches!(m.what(o), kxmodel::What::Form))) {
        let b = kxsdk::api::geom::prim_bbox(&it.prim);
        if b.iter().all(|v| v.is_finite()) {
            (x0, x1, y1) = (x0.min(b[0]), x1.max(b[2]), y1.max(b[3]));
        }
    }
    [((x0 + x1) / 20.0).round() * 10.0, ((y1 + size[1] / 2.0 + 60.0) / 10.0).round() * 10.0]
}

#[test]
fn empty_area_offers_paste_select_all_and_sheet_properties() {
    let (mut w, _p) = open("empty");
    let spot = empty_spot(&mut w, POWER);
    let m = w.context_items(POWER, spot, 2.0);
    assert_eq!(m.target, "empty");
    for c in ["edit.paste", "edit.selectall", "edit.undo", "edit.redo", "sheet.props"] {
        assert!(has(&m, c), "{c} fehlt: {:?}", cmds(&m));
    }
    assert!(!find(&m, "edit.paste").unwrap().enabled, "ohne Ablage nichts einzufügen");
    assert!(!find(&m, "edit.undo").unwrap().enabled);
    assert!(!has(&m, "ui.typical"), "Typicals gehören auf Prinzip-Blätter");
    // on top: search and place a symbol at this spot (search window at the pointer)
    let sym = &m.items[0];
    assert_eq!((sym.cmd.as_str(), sym.arg.as_deref()), ("ui.symbol", Some(format!("{POWER},{},{}", spot[0], spot[1]).as_str())));
    assert!(sym.enabled);
    // copy something: paste becomes available and means the spot of the right click
    let (_, _, m) = click_device(&mut w, POWER, "-102Q2", "device");
    assert_eq!(m.target, "device");
    assert!(exec(&mut w, "edit.copy").ok);
    let n0 = count(&w, POWER);
    let m = w.context_items(POWER, spot, 2.0);
    assert_eq!(m.target, "empty");
    let paste = find(&m, "edit.paste").unwrap();
    assert!(paste.enabled);
    assert_eq!(paste.arg.as_deref(), Some(format!("seite={POWER};x={};y={}", spot[0], spot[1]).as_str()));
    let r = exec_arg(&mut w, &paste.cmd, paste.arg.as_deref());
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, POWER) > n0);
    // the principle sheet: typical and unit are offered
    let spot = empty_spot(&mut w, PRINCIPLE);
    let m = w.context_items(PRINCIPLE, spot, 2.0);
    let t = find(&m, "ui.typical").expect("Typical hier einfügen");
    assert_eq!(t.arg.as_deref(), Some(format!("{PRINCIPLE},{},{}", spot[0], spot[1]).as_str()));
    assert!(has(&m, "pr.aggregate") && has(&m, "pr.rename"));
}

#[test]
fn right_click_selects_the_device_and_keeps_a_selection_it_belongs_to() {
    let (mut w, _p) = open("device");
    let (p, o, m) = click_device(&mut w, POWER, "-102Q2", "device");
    assert_eq!(m.target, "device");
    assert!(m.selection.contains(&o) && m.selection.len() > 1, "das ganze Gerät ist gewählt: {:?}", m.selection);
    assert_eq!(w.sel_ids(), m.selection);
    for c in ["edit.rename", "mod.swap", "dev.type", "dev.article", "mod.rotate", "mod.mirror", "edit.copy", "edit.cut", "mod.copy", "mod.delete", "mod.lock", "insert.macro.save", "ui.symsave"] {
        assert!(has(&m, c), "{c} fehlt: {:?}", cmds(&m));
    }
    assert!(m.title.starts_with('-'), "Kennzeichen als Titel: {}", m.title);
    // everything selected, right click on a selected device: the selection stays
    assert!(exec(&mut w, "edit.selectall").ok);
    let all = w.view.selection().len();
    let m = w.context_items(POWER, p, 2.0);
    assert_eq!((m.target, m.selection.len()), ("many", all));
    assert!(has(&m, "align.left") || m.items.iter().any(|i| i.kind == "sub" && i.items.iter().any(|j| j.cmd == "align.left")));
    // the entry "Löschen" is one undo step
    w.view.clear_selection();
    let (_, _, m) = click_device(&mut w, POWER, "-102Q4", "device");
    let n0 = count(&w, POWER);
    let del = find(&m, "mod.delete").unwrap();
    assert!(exec_arg(&mut w, &del.cmd, del.arg.as_deref()).ok);
    assert!(count(&w, POWER) < n0);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, POWER), n0);
}

#[test]
fn wire_and_text_and_point_get_their_own_entries() {
    let (mut w, _p) = open("wire-text");
    // wire of an electrical sheet: potential, arrange wires, delete
    let (_, o, m) = wire_point(&mut w, POWER, 0.5, true);
    assert_eq!(m.target, "wire", "{:?}", cmds(&m));
    assert_eq!(m.selection, vec![o]);
    let pot = find(&m, "ui.potential").expect("Potential zeigen");
    assert!(pot.arg.as_deref().unwrap().starts_with(&format!("{POWER},")));
    assert!(has(&m, "arr.wires") && has(&m, "mod.delete"));
    assert!(!has(&m, "pr.medium"), "Medien gibt es nur auf Prinzip-Blättern");
    // free text
    let texts: Vec<ElementId> = w.doc.model(SUPPLY).unwrap().texts.iter().map(|t| t.id).collect();
    let (_, _, m) = click_on(&mut w, SUPPLY, &texts, 2.0, |m, _| m.target == "text");
    assert_eq!(m.target, "text");
    assert!(has(&m, "edit.rename") && has(&m, "mod.delete") && has(&m, "mod.lock"));
    // junction
    let junctions: Vec<[f64; 2]> = w.doc.model(POWER).unwrap().junctions.iter().map(|j| j.at).collect();
    let m = junctions.iter().map(|at| w.context_items(POWER, *at, 0.5)).find(|m| m.target == "point").expect("ein Verbindungspunkt, den der Rechtsklick trifft");
    assert_eq!(m.target, "point");
    assert!(has(&m, "mod.delete") && !has(&m, "edit.rename"));
}

#[test]
fn locked_objects_offer_to_unlock_and_the_entry_works() {
    let (mut w, _p) = open("locked");
    let texts: Vec<ElementId> = w.doc.model(SUPPLY).unwrap().texts.iter().map(|t| t.id).collect();
    let (p, _, _) = click_on(&mut w, SUPPLY, &texts, 0.5, |m, _| m.target == "text");
    assert_eq!(w.context_items(SUPPLY, p, 0.5).target, "text");
    assert!(exec(&mut w, "mod.lock").ok);
    let m = w.context_items(SUPPLY, p, 0.5);
    assert_eq!(m.target, "locked", "{:?}", cmds(&m));
    assert!(m.selection.is_empty(), "ein gesperrtes Objekt lässt sich nicht wählen");
    let un = find(&m, "mod.unlock").expect("Entsperren");
    assert!(exec_arg(&mut w, &un.cmd, un.arg.as_deref()).ok);
    let m = w.context_items(SUPPLY, p, 0.5);
    assert_eq!(m.target, "text");
}

/// A principle symbol the sample has no unit label for.
fn bare_principle_symbol(w: &Workspace) -> ElementId {
    let labelled: Vec<kxmodel::PlacementId> = w.doc.plant_model().unwrap().princ_labels.iter().map(|l| l.sym).collect();
    let m = w.doc.model(PRINCIPLE).unwrap();
    m.devices.iter().find(|d| d.tag().is_empty() && d.master.is_none() && d.placement.is_some_and(|p| !labelled.contains(&p))).expect("ein Prinzip-Symbol ohne Aggregat").symbol
}

#[test]
fn principle_symbol_gets_an_aggregate_and_loses_it_again_with_undo() {
    let (mut w, _p) = open("principle");
    let sym = bare_principle_symbol(&w);
    let (p, _, m) = click_on(&mut w, PRINCIPLE, &[sym], 2.0, |m, id| m.target == "principle" && m.selection.contains(&id));
    assert_eq!(m.target, "principle", "{:?}", cmds(&m));
    // the units of the sample are offered, none is a new one yet
    let offered = |m: &ContextMenu| m.items.iter().find(|i| i.kind == "sub" && i.label == "Aggregat zuweisen").map(|s| s.items.clone()).unwrap_or_default();
    let before_offer = offered(&m);
    assert!(!before_offer.is_empty() && !before_offer.iter().any(|i| i.arg.as_deref() == Some("aks=L01.PU001")), "{:?}", before_offer.iter().map(|i| &i.label).collect::<Vec<_>>());
    let other = m.items.iter().find(|i| i.cmd == "pr.assign" && i.prompt.is_some()).expect("Andere AKS …");
    let pr = other.prompt.as_ref().expect("fragt nach der AKS");
    assert_eq!((pr.key.as_str(), pr.value.as_str()), ("aks", ""));
    // a unit in the model (without a device): it is among the units to choose
    let r = exec_arg(&mut w, "pr.aggregate", Some(&format!("typ=PU;blatt={PRINCIPLE};spalte=1;katalog=C:/gibt/es/nicht")));
    assert!(r.ok, "{}", r.message);
    let m = w.context_items(PRINCIPLE, p, 2.0);
    let list = offered(&m);
    assert_eq!(list.len(), before_offer.len() + 1, "{:?}", list.iter().map(|i| &i.label).collect::<Vec<_>>());
    let pick = list.iter().find(|i| i.arg.as_deref() == Some("aks=L01.PU001")).expect("das neue Aggregat steht zur Wahl");
    assert_eq!(pick.cmd, "pr.assign", "{}", pick.label);
    let before = bytes(&mut w, PRINCIPLE);
    let n0 = count(&w, PRINCIPLE);
    let labels0 = labels(&w);
    let r = exec_arg(&mut w, &pick.cmd, pick.arg.as_deref());
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, PRINCIPLE) > n0, "die Textgruppe steht");
    assert_eq!(labels(&w), labels0 + 1);
    // now the menu shows the unit
    let m = w.context_items(PRINCIPLE, p, 2.0);
    assert!(m.items.iter().any(|i| i.kind == "note" && i.label == "Aggregat L01.PU001"), "{:?}", m.items.iter().map(|i| &i.label).collect::<Vec<_>>());
    let change = m.items.iter().find(|i| i.cmd == "pr.assign" && i.prompt.is_some()).expect("AKS ändern");
    assert_eq!(change.prompt.as_ref().unwrap().value, "L01.PU001");
    // another AKS: the old label is replaced, not doubled
    let n1 = count(&w, PRINCIPLE);
    let r = exec_arg(&mut w, "pr.assign", Some("aks=L01.PU002"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(labels(&w), labels0 + 1);
    assert!(count(&w, PRINCIPLE) <= n1 + 1);
    // remove
    let r = exec_arg(&mut w, "pr.assign", Some("aktion=entfernen"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(labels(&w), labels0);
    let r = exec_arg(&mut w, "pr.assign", Some("aktion=entfernen"));
    assert!(!r.ok, "zweites Mal: nichts mehr da");
    // undo: everything back, every command one step
    for _ in 0..3 {
        assert!(exec(&mut w, "edit.undo").ok);
    }
    assert_eq!(bytes(&mut w, PRINCIPLE), before, "nach drei Schritten steht das Blatt wie vor der Zuweisung");
    // an unreadable AKS is rejected and changes nothing
    let r = exec_arg(&mut w, "pr.assign", Some("aks=???"));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(bytes(&mut w, PRINCIPLE), before);
}

#[test]
fn pipe_entries_set_medium_arrow_and_label_with_one_undo_step_each() {
    let (mut w, _p) = open("pipe");
    let (p, o, m) = wire_point(&mut w, PRINCIPLE, 0.5, false);
    assert_eq!(m.target, "wire");
    let media = kxcore::principle::media(None);
    assert!(m.items.iter().any(|i| i.kind == "note" && media.iter().any(|x| x.name == i.label)), "das Rohr hat ein Medium: {:?}", m.items.iter().map(|i| &i.label).collect::<Vec<_>>());
    let arrows: Vec<&MenuItem> = m.items.iter().filter(|i| i.cmd == "pr.arrow").collect();
    assert_eq!(arrows.len(), 2);
    assert!(arrows[0].arg.as_deref().unwrap().starts_with(&format!("obj={};", kxmodel::handle(o))));
    let n0 = count(&w, PRINCIPLE);
    let r = exec_arg(&mut w, &arrows[0].cmd, arrows[0].arg.as_deref());
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, PRINCIPLE) > n0, "der Pfeil steht");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, PRINCIPLE), n0);
    let label = find(&m, "pr.label").unwrap();
    let r = exec_arg(&mut w, &label.cmd, label.arg.as_deref());
    assert!(r.ok && count(&w, PRINCIPLE) > n0, "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    // change the medium: the pipe becomes an ordinary wire
    let sub = m.items.iter().find(|i| i.kind == "sub").expect("Medium ändern");
    assert!(sub.items.len() > 2 && sub.items[0].arg.as_deref() == Some("medium=leitung"));
    let before = bytes(&mut w, PRINCIPLE);
    w.context_items(PRINCIPLE, p, 0.5);
    let r = exec_arg(&mut w, "pr.medium", Some("medium=leitung"));
    assert!(r.ok, "{}", r.message);
    assert_ne!(bytes(&mut w, PRINCIPLE), before);
    let m = w.context_items(PRINCIPLE, p, 0.5);
    assert!(!m.items.iter().any(|i| i.cmd == "pr.arrow"), "jetzt ohne Medium: keine Pfeile");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, PRINCIPLE), before);
    // choose a given medium, report an unknown one
    let name = &sub.items[1].arg.as_deref().unwrap()["medium=".len()..];
    w.context_items(PRINCIPLE, p, 0.5);
    assert!(exec_arg(&mut w, "pr.medium", Some(&format!("medium={name}"))).ok);
    assert!(!exec_arg(&mut w, "pr.medium", Some("medium=Gibt es nicht")).ok);
    // an arrow on an ordinary wire does not work
    w.context_items(PRINCIPLE, p, 0.5);
    assert!(exec_arg(&mut w, "pr.medium", Some("medium=leitung")).ok);
    let r = exec_arg(&mut w, "pr.arrow", Some(&format!("obj={};x={};y={};weg=1", kxmodel::handle(o), p[0], p[1])));
    assert!(!r.ok, "{}", r.message);
}

#[test]
fn context_commands_wait_for_an_open_ai_proposal() {
    let (mut w, _p) = open("proposal");
    // they run without a proposal; with an open one they wait (scope project in the register)
    for id in ["pr.typical", "pr.rename", "pr.assign", "pr.medium", "pr.arrow", "pr.label"] {
        assert_eq!(kxcore::commands::spec(id).map(|c| c.scope), Some(kxcore::commands::Scope::Project), "{id}");
    }
    assert!(kxcore::commands::implemented().contains(&"app.settings") && kxcore::commands::implemented().contains(&"proj.folders"));
    assert!(exec_arg(&mut w, "pr.assign", Some("aks=")).message.contains("Kein"));
}

// ------------------------------------------------------------------ Typical

#[test]
fn typical_is_placed_on_a_principle_sheet_as_one_undo_step() {
    let (mut w, _p) = open("typical");
    w.set_view_page(PRINCIPLE);
    let list = w.typical_list();
    assert!(list.typicals.len() >= 3 && list.is_project);
    assert_eq!(list.default_plant, "L01", "Anlage des Blatts");
    let (id, size) = (list.typicals[0].id.clone(), list.typicals[0].size);
    let start = w.doc.plant_model().unwrap().aggregates.len();
    let mid = typical_mid(&mut w, size);
    let before = bytes(&mut w, PRINCIPLE);
    let n0 = count(&w, PRINCIPLE);
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};anlage=L01;blatt={PRINCIPLE};mitte={},{}", mid[0], mid[1])));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("eingefügt"), "{}", r.message);
    assert!(count(&w, PRINCIPLE) > n0 + 10);
    assert_eq!(w.view.selection().len(), count(&w, PRINCIPLE) - n0, "das Ergebnis ist gewählt");
    let tags: Vec<String> = w.doc.plant_model().unwrap().aggregates.iter().skip(start).map(|a| a.tag()).collect();
    assert!(!tags.is_empty() && list.typicals[0].aggregates.len() == tags.len(), "{tags:?}");
    // the middle lay on the pointer: the typical sits there (the frame of the selection encloses it)
    let items = w.doc.page_items(PRINCIPLE);
    let sel = w.sel_ids();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for it in items.iter().filter(|i| i.obj.map(|o| sel.contains(&o)).unwrap_or(false)) {
        let b = kxsdk::api::geom::prim_bbox(&it.prim);
        if b.iter().all(|v| v.is_finite()) {
            x0 = x0.min(b[0]);
            y0 = y0.min(b[1]);
            x1 = x1.max(b[2]);
            y1 = y1.max(b[3]);
        }
    }
    assert!(x0 < mid[0] && x1 > mid[0] && y0 < mid[1] && y1 > mid[1], "Rahmen {x0},{y0},{x1},{y1} um {mid:?}");
    // one undo step takes everything off the sheet
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, PRINCIPLE), before);
    assert!(w.flags().can_redo);
    // second typical: the numbers run on
    let frame = w.doc.model(PRINCIPLE).unwrap().header.frame;
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};anlage=L01;blatt={PRINCIPLE};x={};y={}", frame[0] + 60.0, frame[1] + 60.0)));
    assert!(r.ok, "{}", r.message);
    let all: Vec<String> = w.doc.plant_model().unwrap().aggregates.iter().skip(start).map(|a| a.tag()).collect();
    // the undo took the first units out of the model: its numbers are free again, as on a kloxy project
    assert_eq!(all, tags);
}

#[test]
fn typical_refuses_wrong_sheets_and_unknown_ones() {
    let (mut w, _p) = open("typical-no");
    let id = w.typical_list().typicals[0].id.clone();
    let before = bytes(&mut w, POWER);
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};anlage=L01;blatt={POWER}")));
    assert!(!r.ok && r.message.contains("Prinzip"), "{}", r.message);
    assert!(!exec_arg(&mut w, "pr.typical", Some(&format!("typ=gibtsnicht;blatt={PRINCIPLE}"))).ok);
    assert!(!exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};blatt=99"))).ok);
    assert_eq!(bytes(&mut w, POWER), before);
    assert!(!w.flags().can_undo, "ein abgelehntes Typical lässt keinen Schritt liegen");
}

// ------------------------------------------------------------------ Rename a unit

#[test]
fn rename_changes_model_and_titles_in_one_step_and_refuses_duplicates() {
    let (mut w, _p) = open("rename");
    let start = w.rename_info().rows.len();
    assert!(exec_arg(&mut w, "pr.aggregate", Some(&format!("typ=PU;blatt={PRINCIPLE};spalte=1;katalog=C:/gibt/es/nicht"))).ok);
    assert!(exec_arg(&mut w, "pr.aggregate", Some(&format!("typ=PU;blatt={PRINCIPLE};spalte=2;katalog=C:/gibt/es/nicht"))).ok);
    let info = w.rename_info();
    assert!(info.is_project && info.rows.len() == start + 2 && info.selected.is_some(), "{info:?}");
    let a = info.rows.iter().find(|r| r.tag == "PU001").expect("PU001");
    let b = info.rows.iter().find(|r| r.tag == "PU002").expect("PU002");
    // preview: nothing changes
    let before = bytes(&mut w, PRINCIPLE);
    let p = w.rename_preview(a.id, Some("5".into()), Some("Umwälzpumpe".into()));
    assert!(p.ok && p.new_tag == "PU005" && p.new_name == "Umwälzpumpe" && p.edits.len() == 1, "{p:?}");
    assert_eq!(bytes(&mut w, PRINCIPLE), before);
    // duplicate, broken, nothing to do
    let dup = w.rename_preview(a.id, Some("2".into()), None);
    assert!(!dup.ok && dup.message.contains("gibt es in dieser Anlage schon"), "{dup:?}");
    assert!(!w.rename_preview(a.id, Some("x".into()), None).ok);
    assert!(!w.rename_preview(a.id, None, None).ok);
    // rename: one step
    let r = exec_arg(&mut w, "pr.rename", Some(&format!("id={};nummer=5;name=Umwälzpumpe", a.id)));
    assert!(r.ok, "{}", r.message);
    let titles: Vec<String> = kxsdk::api::plant::sheets::page_functions(w.doc.store().unwrap(), PRINCIPLE).into_iter().map(|f| f.title).collect();
    assert!(titles.iter().any(|t| t.starts_with("PU005 Umwälzpumpe")), "{titles:?}");
    assert!(w.doc.plant_model().unwrap().get(a.id).map(|x| x.tag() == "PU005").unwrap_or(false));
    // the old number is not given again
    let again = w.rename_preview(b.id, Some("1".into()), None);
    assert!(!again.ok && again.message.contains("früher vergeben"), "{again:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    let titles: Vec<String> = kxsdk::api::plant::sheets::page_functions(w.doc.store().unwrap(), PRINCIPLE).into_iter().map(|f| f.title).collect();
    assert!(titles.iter().any(|t| t.starts_with("PU001")) && !titles.iter().any(|t| t.starts_with("PU005")), "{titles:?}");
    // a refused command leaves nothing behind
    let n = w.flags().can_undo;
    assert!(!exec_arg(&mut w, "pr.rename", Some(&format!("id={};nummer=2", a.id))).ok);
    assert_eq!(w.flags().can_undo, n);
    assert!(!exec_arg(&mut w, "pr.rename", Some("nummer=3")).ok);
}

// ------------------------------------------------------------------ Folders of the sheets

#[test]
fn folders_tree_is_kept_next_to_the_schema_and_follows_the_pages() {
    let (mut w, _p) = open("folders");
    let pages = w.doc.page_nums().len();
    let t = w.doc.folders_tree();
    assert!(t.available && t.roots.is_empty());
    assert_eq!(t.unsorted.len(), t.pages.len(), "ohne Ordner liegt alles ausserhalb");
    let file = kxsdk::api::project::folders::folders_path(w.doc.path.as_ref().unwrap());
    assert!(!file.exists());
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=standard")).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some("aktion=standard")).ok, "nur in eine leere Liste");
    let t = w.doc.folders_tree();
    assert_eq!(t.roots.len(), 5);
    assert!(file.exists(), "die Datei liegt neben dem Schema");
    let leistung = t.roots[0].id;
    let steuerung = t.roots[1].id;
    // file a sheet, twice, an unknown one
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={leistung};blatt={POWER}"))).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={leistung};blatt=999"))).ok);
    let t = w.doc.folders_tree();
    assert_eq!(t.roots[0].pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![POWER]);
    assert!(!t.unsorted.iter().any(|p| p.num == POWER));
    // move and remove
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_umlegen;von_ordner={leistung};id={steuerung};blatt={POWER}"))).ok);
    let t = w.doc.folders_tree();
    assert!(t.roots[0].pages.is_empty() && t.roots[1].pages.len() == 1);
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_weg;id={steuerung};blatt={POWER}"))).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_weg;id={steuerung};blatt={POWER}"))).ok);
    // smart folder: a rule instead of sheets
    let r = exec_arg(&mut w, "proj.folders", Some("aktion=intelligent;name=Anlage L01;anl=L01"));
    assert!(r.ok, "{}", r.message);
    let t = w.doc.folders_tree();
    let smart = t.roots.last().unwrap();
    assert!(smart.smart && smart.name == "Anlage L01" && smart.pages.iter().any(|p| p.num == PRINCIPLE), "{smart:?}");
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={};blatt={POWER}", smart.id))).ok, "in intelligente Ordner legt man nichts");
    assert!(!exec_arg(&mut w, "proj.folders", Some("aktion=intelligent;name=leer")).ok, "eine Regel ohne Merkmal");
    // subfolder, rename, move (not into itself), delete
    let sid = smart.id;
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=neu;name=Unter;eltern={leistung}"))).ok);
    let t = w.doc.folders_tree();
    let sub = t.roots[0].children[0].id;
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=umbenennen;id={sub};name=Kabel"))).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=verschieben;id={leistung};eltern={sub}"))).ok);
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=verschieben;id={sub};eltern={steuerung}"))).ok);
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=regel;id={sid};anl=L01;von=100;bis=105"))).ok);
    let t = w.doc.folders_tree();
    assert_eq!(t.roots[1].children[0].name, "Kabel");
    assert_eq!(t.roots.last().unwrap().rule_text, "=L01, 100–105");
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=loeschen;id={steuerung}"))).ok);
    assert_eq!(w.doc.folders_tree().roots.len(), 5, "der Ordner samt Unterordner ist weg, die Blätter nicht");
    assert_eq!(w.doc.page_nums().len(), pages);
    // folders are no undo step and do not change the schematic
    assert!(!w.flags().can_undo && !w.flags().dirty);
    // a project opened anew reads the same folders
    let path = w.doc.path.clone().unwrap();
    let w2 = Workspace::open(&path);
    assert_eq!(w2.doc.folders_tree().roots.len(), 5);
}

#[test]
fn folder_commands_reject_invalid_destinations() {
    let (mut w, _p) = open("invalid-folder-targets");
    let file = kxsdk::api::project::folders::folders_path(w.doc.path.as_deref().unwrap());
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=standard")).ok);
    let id = w.doc.folders_tree().roots[0].id;
    let original = std::fs::read(&file).unwrap();
    for arg in [
        format!("aktion=verschieben;id={id};eltern=abc"),
        format!("aktion=verschieben;id={id};vor=-1"),
        "aktion=neu;name=Test;eltern=999".to_string(),
        "aktion=intelligent;anl=L01;parent=999".to_string(),
    ] {
        assert!(!exec_arg(&mut w, "proj.folders", Some(&arg)).ok, "{arg}");
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }
}

#[test]
fn folder_commands_preserve_an_unreadable_tree() {
    let (mut w, _p) = open("broken-folders");
    let file = kxsdk::api::project::folders::folders_path(w.doc.path.as_deref().unwrap());
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=standard")).ok);
    let original = std::fs::read(&file).unwrap();
    std::fs::write(&file, b"{").unwrap();
    let tree = w.doc.folders_tree();
    assert!(!tree.available && tree.error.unwrap().contains("ordner.json"));
    let result = exec_arg(&mut w, "proj.folders", Some("aktion=neu;name=Test"));
    assert!(!result.ok && result.message.contains("ordner.json"), "{}", result.message);
    assert_eq!(std::fs::read(&file).unwrap(), b"{");
    std::fs::write(&file, original).unwrap();
    assert_eq!(w.doc.folders_tree().roots.len(), 5);
}

#[test]
fn folder_entries_find_a_renumbered_sheet_by_its_title() {
    let (mut w, _p) = open("folders-renumber");
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=neu;name=Test")).ok);
    let id = w.doc.folders_tree().roots[0].id;
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={id};blatt={PRINCIPLE}"))).ok);
    // the sheet gets a new number (the file remembers number and title)
    let file = kxsdk::api::project::folders::folders_path(w.doc.path.as_deref().unwrap());
    let saved = std::fs::read(&file).unwrap();
    w.page_move(PRINCIPLE, 150).expect("Blatt verschieben");
    let t = w.doc.folders_tree();
    assert_eq!(std::fs::read(&file).unwrap(), saved, "reading unsaved changes must not rewrite the folder file");
    assert_eq!(t.roots[0].pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![150], "über den Titel wiedergefunden");
    assert_eq!(t.missing, 0);
    // a removed sheet: the entry stays as missing, "abgleich" cleans up
    w.page_remove(150).expect("Blatt entfernen");
    let t = w.doc.folders_tree();
    assert_eq!(t.missing, 1);
    assert!(t.roots[0].pages[0].missing);
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=abgleich;fehlende=ja")).ok);
    assert!(w.doc.folders_tree().roots[0].pages.is_empty());
}

#[test]
fn typical_tool_previews_at_the_pointer_and_places_on_click() {
    use kxcore::tools::InputEv;
    let (mut w, _p) = open("typical-tool");
    w.set_view_page(PRINCIPLE);
    let list = w.typical_list();
    let (id, size) = (list.typicals[0].id.clone(), list.typicals[0].size);
    let mid = typical_mid(&mut w, size);
    let r = exec_arg(&mut w, "tool.typical", Some(&format!("typ={id};anlage=L01")));
    assert!(r.ok, "{}", r.message);
    let ev = |kind: &str| InputEv { kind: kind.into(), page: PRINCIPLE, x: mid[0], y: mid[1], tol: 3.0, shift: false, alt: false, ctrl: false };
    let n0 = count(&w, PRINCIPLE);
    let out = w.input(ev("move"));
    assert!(out.preview.len() > 8, "Vorschau am Zeiger: {} Stücke", out.preview.len());
    assert_eq!(count(&w, PRINCIPLE), n0, "die Vorschau ändert nichts");
    let out = w.input(ev("down"));
    assert!(out.committed.is_some());
    assert!(count(&w, PRINCIPLE) > n0 + 10, "Typical gesetzt");
    // the tool stays active, Esc ends it
    assert!(!w.input(ev("move")).preview.is_empty());
    w.input(ev("cancel"));
    assert!(w.input(ev("move")).preview.is_empty());
    // undo: one step
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, PRINCIPLE), n0);
    // unknown typical
    assert!(!exec_arg(&mut w, "tool.typical", Some("typ=gibtsnicht")).ok);
}
