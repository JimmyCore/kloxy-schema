//! Cabinet views on both stores: the EWF project and its converted kloxy copy give the same answers, the same drawing and
//! one undo step each. The sample has no cabinet and no article sizes: `dimension` gives devices of one sheet an article
//! and the types their sizes, then `cab.new` makes the view.

use kxcore::{exec, exec_arg, Workspace};
use kxdocs::cabinet::{CabGeo, CabinetOverview, MoveReq};
use kxmodel::edit::Edit;
use kxmodel::{CabType, CabinetEdit, Role};
use std::ops::Range;

pub(crate) const SHEET: i64 = 102;
pub(crate) const PLACE: &str = "TZ01";
pub(crate) const VIEW_SHEET: i64 = 110;

/// Gives the devices `which` (by position among the main and part devices of the sheet) an article of one of three types and
/// the three types their sizes (18, 36 and 45 mm wide).
pub(crate) fn dimension(w: &mut Workspace, which: Range<usize>) {
    let m = w.doc.model(SHEET).expect("the sheet");
    let devs = w.doc.devices();
    let picks: Vec<_> = m.devices.iter().filter(|d| d.placement.and_then(|p| devs.placement(p)).is_some_and(|i| matches!(i.role, Role::Main | Role::Part))).map(|d| d.id).collect();
    assert!(picks.len() >= which.end, "the sheet has {} devices", picks.len());
    w.doc
        .edit(SHEET, |s| {
            let sheet = s.open_sheet(SHEET).expect("the sheet");
            for n in which.clone() {
                s.apply(&Edit::SetArticle { sheet, device: picks[n], article: format!("TYP-{}", n % 3) })?;
            }
            for (n, width) in [18.0, 36.0, 45.0].into_iter().enumerate() {
                s.apply_cabinet(&CabinetEdit::SetType { typ: CabType { typ: format!("TYP-{n}"), width, height: 80.0, mounting: String::new(), picture: None } })?;
            }
            Ok(())
        })
        .expect("articles and sizes");
}

/// The EWF project with eight sized devices and its kloxy copy, both open; the sample is deleted on drop.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("cabinet-{tag}"));
    let mut ewf = Workspace::open_ewf(p.path()); // needs the EWF session: the converted project and its source are compared
    assert!(ewf.doc.is_open(), "{:?}", ewf.doc.error);
    dimension(&mut ewf, 0..8);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (ewf, k, p)
}

/// A pair with the view of the place made by `cab.new`.
fn pair_with_view(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let (mut ewf, mut k, p) = pair(tag);
    for w in [&mut ewf, &mut k] {
        let r = exec_arg(w, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET}")));
        assert!(r.ok, "{}", r.message);
    }
    (ewf, k, p)
}

pub(crate) fn overview(w: &mut Workspace) -> CabinetOverview {
    w.doc.cabinet_overview()
}

/// The overview as text: it has no comparison of its own.
pub(crate) fn shown(w: &mut Workspace) -> String {
    serde_json::to_string(&overview(w)).expect("serializes")
}

/// Devices of all rails as tags, rail by rail.
fn order(w: &mut Workspace) -> Vec<Vec<String>> {
    overview(w).views[0].rails.iter().map(|r| r.groups.iter().map(|g| g.tag.clone()).collect()).collect()
}

/// What the page draws, as sorted text: the same view draws the same on both stores.
fn drawn(w: &mut Workspace, num: i64) -> Vec<String> {
    let mut v: Vec<String> = w.doc.page_items(num).iter().map(|i| format!("{:?}", i.prim)).collect();
    v.sort();
    v
}

/// The sheet draws the same on both stores; a difference lists what only one of them draws.
fn same_drawing(k: &mut Workspace, ewf: &mut Workspace, num: i64) {
    let (a, b) = (drawn(k, num), drawn(ewf, num));
    let only = |x: &[String], y: &[String]| -> Vec<String> {
        let mut rest = y.to_vec();
        x.iter().filter(|p| rest.iter().position(|q| q == *p).map(|i| rest.remove(i)).is_none()).take(6).map(|p| p.chars().take(240).collect()).collect()
    };
    assert!(a == b, "{} / {} items\nonly kloxy: {:#?}\nonly EWF: {:#?}", a.len(), b.len(), only(&a, &b), only(&b, &a));
}

fn sheets(w: &Workspace) -> usize {
    w.doc.page_nums().len()
}

pub(crate) fn geometry(w: &mut Workspace, page: i64) -> Vec<CabGeo> {
    w.doc.cabinet_geometry(page)
}

#[test]
fn a_new_view_is_the_same_on_both_stores_and_one_undo_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("new");
    let (before, start) = (shown(&mut ewf), sheets(&ewf));
    assert_eq!(before, shown(&mut k));
    assert!(overview(&mut k).views.is_empty() && overview(&mut k).free_orts == vec![PLACE.to_string()]);
    let mut made = Vec::new();
    // the EWF project already holds the step that sized the types
    let could_undo = [ewf.flags().can_undo, k.flags().can_undo];
    for w in [&mut ewf, &mut k] {
        // as a command: on EWF the tags by path follow after the step, on kloxy inside it
        let o = exec_arg(w, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET};titel=Schrank")));
        assert!(o.ok && o.changed.contains(&VIEW_SHEET), "{}", o.message);
        assert!(o.message.contains("8 Geräte") && o.message.contains(&format!("Blatt {VIEW_SHEET}")), "{}", o.message);
        assert_eq!(sheets(w), start + 1);
        assert!(w.flags().can_undo && w.doc.is_dirty());
        made.push(o.message.clone());
    }
    assert_eq!(made[0], made[1]);
    assert_eq!(shown(&mut ewf), shown(&mut k));
    let view = overview(&mut k).views[0].clone();
    assert_eq!((view.ort.as_str(), view.page), (PLACE, VIEW_SHEET));
    assert!(view.error.is_empty() && view.rails.len() == 3, "{view:?}");
    same_drawing(&mut k, &mut ewf, VIEW_SHEET);
    // the view is its sheet's: no other sheet has it
    assert_eq!(geometry(&mut ewf, VIEW_SHEET), geometry(&mut k, VIEW_SHEET));
    assert!(geometry(&mut k, SHEET).is_empty() && geometry(&mut ewf, SHEET).is_empty());
    // the housing is a device of the project with a tag
    let (de, dk) = (ewf.doc.devices(), k.doc.devices());
    let housing = |d: &kxmodel::Devices| d.placements().iter().filter(|p| p.page == VIEW_SHEET).map(|p| (p.symbol.clone(), d.device_of(p.id).map(|x| x.tag.clone()))).collect::<Vec<_>>();
    assert_eq!(housing(&de)[0].0, "ESA003");
    assert_eq!(housing(&de), housing(&dk));
    // one undo step on each, and it brings everything back
    for (w, could) in [&mut ewf, &mut k].into_iter().zip(could_undo) {
        assert!(w.undo());
        assert_eq!(sheets(w), start);
        assert!(overview(w).views.is_empty());
        assert_eq!(w.flags().can_undo, could, "exactly one undo step");
    }
    assert_eq!(shown(&mut ewf), before);
    assert_eq!(shown(&mut k), before);
    for w in [&mut ewf, &mut k] {
        assert!(w.redo());
        assert_eq!(sheets(w), start + 1);
    }
    assert_eq!(shown(&mut ewf), shown(&mut k));
    same_drawing(&mut k, &mut ewf, VIEW_SHEET);
}

#[test]
fn a_view_that_cannot_be_made_leaves_no_step_on_either_store() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with_view("refuse");
    let start = (shown(&mut k), sheets(&k));
    for w in [&mut ewf, &mut k] {
        let undo = w.flags().can_undo;
        assert!(w.cabinet_add(PLACE, "ESA003", None, None).unwrap_err().contains("gibt es schon"));
        assert!(w.cabinet_add("", "ESA003", None, None).unwrap_err().contains("Ort"));
        assert!(w.cabinet_add("9Z9", "GIBTSNICHT", None, None).unwrap_err().contains("gibt es nicht"));
        assert!(w.cabinet_add("9Z9", "ETR016", None, None).is_err(), "a relay is no housing");
        // too big for the form
        let big = w.doc.cabinet_housings().into_iter().find(|h| h.id == "ESA001").expect("the big housing of the library");
        let e = w.cabinet_add("9Z9", &big.id, None, None).unwrap_err();
        assert!(e.contains("zu gross"), "{e}");
        assert!(w.doc.cabinet_update(Some("9Z9")).unwrap_err().contains("Kein Schaltschrank-Blatt"));
        assert_eq!(w.flags().can_undo, undo, "errors leave no undo step");
        assert_eq!(sheets(w), start.1);
    }
    assert_eq!(shown(&mut k), start.0);
    assert_eq!(shown(&mut ewf), start.0);
}

#[test]
fn every_housing_of_the_library_gives_the_same_view_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("housings");
    let housings = ewf.doc.cabinet_housings();
    assert!(housings.len() >= 4, "{housings:?}");
    for h in housings.iter().filter(|h| h.id != "ESA001") {
        for w in [&mut ewf, &mut k] {
            let r = exec_arg(w, "cab.new", Some(&format!("ort={PLACE};gehaeuse={};blatt={VIEW_SHEET}", h.id)));
            assert!(r.ok, "{}: {}", h.id, r.message);
        }
        assert_eq!(shown(&mut ewf), shown(&mut k), "{}", h.id);
        same_drawing(&mut k, &mut ewf, VIEW_SHEET);
        assert!(overview(&mut k).views[0].rails.len() >= 2, "{}", h.id);
        for w in [&mut ewf, &mut k] {
            assert!(w.undo());
        }
    }
}

#[test]
fn an_update_completes_the_view_on_both_stores_and_leaves_no_step_when_nothing_is_missing() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with_view("update");
    // nothing is missing: no step, an answer
    for w in [&mut ewf, &mut k] {
        let o = w.doc.cabinet_update(None).expect("updated");
        assert!(o.changed.is_empty() && o.message.contains("nichts zu ergänzen"), "{}", o.message);
        assert!(w.undo(), "the view is the last step, the update left none");
        assert!(overview(w).views.is_empty());
        assert!(w.redo());
    }
    // four more devices get a size: the update puts them on the rails
    for w in [&mut ewf, &mut k] {
        dimension(w, 8..12);
    }
    let before = shown(&mut k);
    let msgs: Vec<String> = [&mut ewf, &mut k].into_iter().map(|w| w.doc.cabinet_update(Some(&format!("+{PLACE}"))).expect("updated").message).collect();
    assert_eq!(msgs[0], msgs[1]);
    assert!(msgs[0].starts_with(&format!("+{PLACE}: -")) && msgs[0].contains("auf Schiene"), "{}", msgs[0]);
    assert_eq!(shown(&mut ewf), shown(&mut k));
    assert_ne!(shown(&mut k), before);
    same_drawing(&mut k, &mut ewf, VIEW_SHEET);
    // a second run adds nothing and leaves no step; undo takes back the one update
    for w in [&mut ewf, &mut k] {
        assert!(w.doc.cabinet_update(None).expect("updated").changed.is_empty());
        assert!(w.undo());
        assert_eq!(shown(w), before, "the one update step is gone");
        assert!(w.redo());
    }
    assert_eq!(shown(&mut ewf), shown(&mut k));
}

#[test]
fn moves_and_their_preview_are_the_same_on_both_stores_and_one_undo_step_each() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with_view("move");
    let start = order(&mut k);
    assert_eq!(start, order(&mut ewf));
    let (rail, g) = overview(&mut k).views[0].rails.iter().enumerate().find_map(|(ri, r)| (r.groups.len() >= 2).then(|| (ri, r.groups[0].clone()))).expect("a rail with two devices");
    let req = |mode: &str, rail: usize, index: usize| MoveReq { ort: PLACE.into(), sym: g.sym, mode: mode.into(), rail, index };
    // the preview changes nothing
    let gen = (ewf.doc.gen, k.doc.gen);
    let plans = [&mut ewf, &mut k].map(|w| w.doc.cabinet_plan_move(&req("right", 0, 0)));
    assert!(plans[0].ok && !plans[0].same, "{}", plans[0].error);
    assert_eq!(serde_json::to_string(&plans[0]).unwrap(), serde_json::to_string(&plans[1]).unwrap());
    assert_eq!((plans[0].from_rail, plans[0].to_rail, plans[0].position, plans[0].tag.as_str()), (rail, rail, 1, g.tag.as_str()));
    assert_eq!((ewf.doc.gen, k.doc.gen), gen);
    assert_eq!((order(&mut ewf), order(&mut k)), (start.clone(), start.clone()));
    // the move: one step, the order of the preview
    for w in [&mut ewf, &mut k] {
        let o = w.doc.cabinet_move(&req("right", 0, 0)).expect("moved");
        assert!(o.message.contains("rechts"), "{}", o.message);
        assert_eq!(o.overview.views[0].rails, plans[0].rails);
    }
    same_drawing(&mut k, &mut ewf, VIEW_SHEET);
    // to another rail, then the errors: unknown device, rail and place
    let to = (rail + 1) % 3;
    for w in [&mut ewf, &mut k] {
        let o = w.doc.cabinet_move(&req("at", to, 0)).expect("moved");
        assert_eq!(o.overview.views[0].rails[to].groups[0].sym, g.sym);
    }
    assert_eq!(order(&mut ewf), order(&mut k));
    same_drawing(&mut k, &mut ewf, VIEW_SHEET);
    for w in [&mut ewf, &mut k] {
        let steps = w.flags().can_undo;
        let unknown = kxewf::devices::placement_id(999_999);
        assert!(w.doc.cabinet_move(&MoveReq { sym: unknown, ..req("left", 0, 0) }).is_err());
        assert!(w.doc.cabinet_move(&req("rail", 99, 0)).is_err());
        assert!(w.doc.cabinet_move(&MoveReq { ort: "gibtsnicht".into(), ..req("left", 0, 0) }).is_err());
        assert!(w.doc.cabinet_move(&req("quer", 0, 0)).is_err());
        let bad = w.doc.cabinet_plan_move(&MoveReq { sym: unknown, ..req("left", 0, 0) });
        assert!(!bad.ok && !bad.error.is_empty());
        assert_eq!(w.flags().can_undo, steps, "errors leave no step");
    }
    // undo takes both moves back, one step each, then the view
    // (the EWF project still has the step that sized the devices, its copy starts clean)
    for (w, sized) in [&mut ewf, &mut k].into_iter().zip([true, false]) {
        assert!(w.undo() && w.undo());
        assert_eq!(order(w), start);
        assert!(w.undo(), "the view is the step before");
        assert!(overview(w).views.is_empty());
        assert_eq!(w.flags().can_undo, sized);
        assert!(w.redo() && w.redo() && w.redo());
    }
    assert_eq!(order(&mut ewf), order(&mut k));
}

#[test]
fn the_commands_give_the_same_answers_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with_view("commands");
    let g = overview(&mut k).views[0].rails.iter().find(|r| r.groups.len() >= 2).map(|r| r.groups[0].clone()).expect("a rail with two devices");
    let calls = [
        format!("ort={PLACE};geraet={};rechts", g.tag),
        format!("ort={PLACE};geraet={};links", g.tag),
        format!("ort={PLACE};geraet={};schiene=1;platz=1", g.sym),
        format!("ort={PLACE};geraet={}", g.sym),
        format!("ort={PLACE};geraet=-K99;links"),
        "ort=gibtsnicht;geraet=1;links".into(),
    ];
    for arg in &calls {
        let (a, b) = (exec_arg(&mut ewf, "cab.move", Some(arg)), exec_arg(&mut k, "cab.move", Some(arg)));
        assert_eq!((a.ok, &a.message), (b.ok, &b.message), "{arg}");
        assert_eq!(a.changed, b.changed, "{arg}");
        assert_eq!(order(&mut ewf), order(&mut k), "{arg}");
    }
    assert!(exec_arg(&mut k, "cab.move", Some(&calls[4])).message.contains("steht nicht"));
    assert!(exec_arg(&mut k, "cab.move", Some(&calls[3])).message.contains("Wohin"));
    let (a, b) = (exec_arg(&mut ewf, "cab.update", None), exec_arg(&mut k, "cab.update", None));
    assert!(a.ok && b.ok && a.message == b.message, "{} / {}", a.message, b.message);
    for w in [&mut ewf, &mut k] {
        while w.flags().can_undo {
            assert!(w.undo());
        }
        assert!(overview(w).views.is_empty(), "every step is taken back, the view with them");
    }
    for id in ["cab.new", "cab.update", "cab.move"] {
        assert!(kxcore::commands::spec(id).is_some_and(|s| s.kloxy), "{id} works on a kloxy project");
    }
}

#[test]
fn the_pointer_queries_find_the_same_device_and_drop_target_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair_with_view("pointer");
    let gk = geometry(&mut k, VIEW_SHEET);
    assert_eq!(geometry(&mut ewf, VIEW_SHEET), gk);
    assert_eq!(gk.len(), 1);
    let g = &gk[0];
    assert!(!g.rails.is_empty() && !g.devices.is_empty());
    let d = g.devices[0].clone();
    let c = [(d.rect[0] + d.rect[2]) / 2.0, (d.rect[1] + d.rect[3]) / 2.0];
    let hit = k.doc.cabinet_hit(VIEW_SHEET, c[0], c[1]).expect("a device under the pointer");
    assert_eq!(Some(&hit), ewf.doc.cabinet_hit(VIEW_SHEET, c[0], c[1]).as_ref());
    assert_eq!((hit.ort.as_str(), hit.master), (g.ort.as_str(), d.master));
    assert!(k.doc.cabinet_hit(VIEW_SHEET, -500.0, -500.0).is_none());
    // far left on the rail is position 0, far right is behind all the others
    let rail = g.rails[d.rail];
    let ym = (rail[1] + rail[3]) / 2.0;
    let left = k.doc.cabinet_target(VIEW_SHEET, &g.ort, d.master, rail[0] - 1.0, ym).expect("a target on the left");
    assert_eq!((left.rail, left.index), (d.rail, 0));
    let right = k.doc.cabinet_target(VIEW_SHEET, &g.ort, d.master, rail[2] + 400.0, ym).expect("a target on the right");
    let others = g.devices.iter().filter(|x| x.rail == d.rail).map(|x| x.master).filter(|m| *m != d.master).collect::<std::collections::BTreeSet<_>>().len();
    assert_eq!((right.rail, right.index), (d.rail, others));
    assert_eq!(Some(&right), ewf.doc.cabinet_target(VIEW_SHEET, &g.ort, d.master, rail[2] + 400.0, ym).as_ref());
    assert!(k.doc.cabinet_target(VIEW_SHEET, &g.ort, d.master, rail[0], ym + 5000.0).is_none());
    assert!(k.doc.cabinet_target(VIEW_SHEET, "gibtsnicht", d.master, rail[0], ym).is_none());
    // dragging: the target gives the move like the panel does
    for w in [&mut ewf, &mut k] {
        let o = w.doc.cabinet_move(&MoveReq { ort: g.ort.clone(), sym: d.master, mode: "at".into(), rail: right.rail, index: right.index }).expect("moved");
        assert_eq!(o.overview.views[0].rails[right.rail].groups.last().expect("a device").sym, d.master, "the device stands at the right end now");
    }
    assert_eq!(geometry(&mut ewf, VIEW_SHEET), geometry(&mut k, VIEW_SHEET));
}

#[test]
fn a_box_without_a_work_object_is_taken_over_by_the_next_view_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("cabinet-box");
    let mut ewf = Workspace::open_ewf(p.path()); // needs the EWF session: the converted project and its source are compared
    dimension(&mut ewf, 0..8);
    assert!(exec_arg(&mut ewf, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET}"))).ok);
    // the sheet of the housing goes, the list of the place stays in the project
    ewf.page_remove(VIEW_SHEET).expect("the sheet is removed");
    assert!(overview(&mut ewf).views.is_empty());
    ewf.save().expect("saved");
    let boxes = |dir: &std::path::Path| String::from_utf8_lossy(&std::fs::read(dir.join("main.ewm")).expect("the project file")).matches("Box TZ01").count();
    assert_eq!(boxes(p.path()), 1, "the list of the place is left behind");
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    assert!(overview(&mut k).views.is_empty());
    // a new view for the place: no refusal, the same view on both stores
    for w in [&mut ewf, &mut k] {
        let r = exec_arg(w, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET}")));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(shown(&mut ewf), shown(&mut k));
    assert_eq!(overview(&mut k).views.len(), 1);
    assert!(overview(&mut k).views[0].rails.iter().map(|r| r.groups.len()).sum::<usize>() >= 2, "the devices of the place are on the rails");
    same_drawing(&mut k, &mut ewf, VIEW_SHEET);
    // EWF took the list over instead of making a second one, and writes one
    ewf.save().expect("saved");
    assert_eq!(boxes(p.path()), 1, "one list for the place");
}
