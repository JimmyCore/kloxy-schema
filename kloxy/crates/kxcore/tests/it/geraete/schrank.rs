//! Cabinet views on a kloxy project: the answers, the drawing and one undo step each. The sample has no cabinet and no
//! article sizes: `dimension` gives devices of one sheet an article and the types their sizes, then `cab.new` makes the view.

use kxcore::{exec_arg, Workspace};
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

/// The sample as a kloxy project with eight sized devices; the sample is deleted on drop.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("cabinet-{tag}"));
    let mut k = crate::projekt::kxs_of(p.path());
    dimension(&mut k, 0..8);
    (k, p)
}

/// A project with the view of the place made by `cab.new`.
fn open_with_view(tag: &str) -> (Workspace, kxtest::Projekt) {
    let (mut k, p) = open(tag);
    let r = exec_arg(&mut k, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET}")));
    assert!(r.ok, "{}", r.message);
    (k, p)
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

fn sheets(w: &Workspace) -> usize {
    w.doc.page_nums().len()
}

pub(crate) fn geometry(w: &mut Workspace, page: i64) -> Vec<CabGeo> {
    w.doc.cabinet_geometry(page)
}

#[test]
fn a_new_view_is_one_undo_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("new");
    let (before, start) = (shown(&mut k), sheets(&k));
    assert!(overview(&mut k).views.is_empty() && overview(&mut k).free_orts == vec![PLACE.to_string()]);
    // the step that sized the types is already there
    let could_undo = k.flags().can_undo;
    let o = exec_arg(&mut k, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET};titel=Schrank")));
    assert!(o.ok && o.changed.contains(&VIEW_SHEET), "{}", o.message);
    assert!(o.message.contains("8 Geräte") && o.message.contains(&format!("Blatt {VIEW_SHEET}")), "{}", o.message);
    assert_eq!(sheets(&k), start + 1);
    assert!(k.flags().can_undo && k.doc.is_dirty());
    let view = overview(&mut k).views[0].clone();
    assert_eq!((view.ort.as_str(), view.page), (PLACE, VIEW_SHEET));
    assert!(view.error.is_empty() && view.rails.len() == 3, "{view:?}");
    let drawn = k.doc.page_items(VIEW_SHEET).len();
    assert!(drawn > 0);
    // the view is its sheet's: no other sheet has it
    assert!(!geometry(&mut k, VIEW_SHEET).is_empty());
    assert!(geometry(&mut k, SHEET).is_empty());
    // the housing is a device of the project with a tag
    let de = k.doc.devices();
    let housing = |d: &kxmodel::Devices| d.placements().iter().filter(|p| p.page == VIEW_SHEET).map(|p| (p.symbol.clone(), d.device_of(p.id).map(|x| x.tag.clone()))).collect::<Vec<_>>();
    assert_eq!(housing(&de)[0].0, "ESA003");
    // one undo step, and it brings everything back
    assert!(k.undo());
    assert_eq!(sheets(&k), start);
    assert!(overview(&mut k).views.is_empty());
    assert_eq!(k.flags().can_undo, could_undo, "exactly one undo step");
    assert_eq!(shown(&mut k), before);
    assert!(k.redo());
    assert_eq!(sheets(&k), start + 1);
    assert_eq!(k.doc.page_items(VIEW_SHEET).len(), drawn, "the same drawing after redo");
}

#[test]
fn a_view_that_cannot_be_made_leaves_no_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open_with_view("refuse");
    let start = (shown(&mut w), sheets(&w));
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
    assert_eq!(sheets(&w), start.1);
    assert_eq!(shown(&mut w), start.0);
}

#[test]
fn a_view_can_be_made_again_after_its_sheet_was_deleted() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open_with_view("again");
    let start = sheets(&k);
    // the sheet goes, the view with it: no sheet shows it and the place has none
    k.pages_remove(&[VIEW_SHEET]).expect("sheet removed");
    assert_eq!(sheets(&k), start - 1);
    assert!(overview(&mut k).views.is_empty() && overview(&mut k).free_orts == vec![PLACE.to_string()]);
    assert!(k.doc.cabinet_page(PLACE).is_none());
    assert!(k.doc.cabinet_update(Some(PLACE)).unwrap_err().contains("Kein Schaltschrank-Blatt"));
    // a new view of the place is made, as on EWF
    let r = exec_arg(&mut k, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sheets(&k), start);
    let view = overview(&mut k).views[0].clone();
    assert_eq!((view.ort.as_str(), view.page), (PLACE, VIEW_SHEET));
    assert!(view.error.is_empty() && view.rails.len() == 3, "{view:?}");
    assert_eq!(overview(&mut k).views.len(), 1, "one view of the place, not the old one beside the new one");
    // one undo step takes the new view away again
    assert!(k.undo());
    assert!(overview(&mut k).views.is_empty());
    assert_eq!(sheets(&k), start - 1);
}

#[test]
fn every_housing_of_the_library_gives_a_view() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("housings");
    let housings = k.doc.cabinet_housings();
    assert!(housings.len() >= 4, "{housings:?}");
    for h in housings.iter().filter(|h| h.id != "ESA001") {
        let r = exec_arg(&mut k, "cab.new", Some(&format!("ort={PLACE};gehaeuse={};blatt={VIEW_SHEET}", h.id)));
        assert!(r.ok, "{}: {}", h.id, r.message);
        assert!(overview(&mut k).views[0].rails.len() >= 2, "{}", h.id);
        assert!(k.undo());
    }
}

#[test]
fn an_update_completes_the_view_and_leaves_no_step_when_nothing_is_missing() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open_with_view("update");
    // nothing is missing: no step, an answer
    let o = w.doc.cabinet_update(None).expect("updated");
    assert!(o.changed.is_empty() && o.message.contains("nichts zu ergänzen"), "{}", o.message);
    assert!(w.undo(), "the view is the last step, the update left none");
    assert!(overview(&mut w).views.is_empty());
    assert!(w.redo());
    // four more devices get a size: the update puts them on the rails
    dimension(&mut w, 8..12);
    let before = shown(&mut w);
    let msg = w.doc.cabinet_update(Some(&format!("+{PLACE}"))).expect("updated").message;
    assert!(msg.starts_with(&format!("+{PLACE}: -")) && msg.contains("auf Schiene"), "{msg}");
    assert_ne!(shown(&mut w), before);
    // a second run adds nothing and leaves no step; undo takes back the one update
    assert!(w.doc.cabinet_update(None).expect("updated").changed.is_empty());
    assert!(w.undo());
    assert_eq!(shown(&mut w), before, "the one update step is gone");
    assert!(w.redo());
}

#[test]
fn moves_and_their_preview_are_one_undo_step_each() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open_with_view("move");
    let start = order(&mut k);
    let (rail, g) = overview(&mut k).views[0].rails.iter().enumerate().find_map(|(ri, r)| (r.groups.len() >= 2).then(|| (ri, r.groups[0].clone()))).expect("a rail with two devices");
    let req = |mode: &str, rail: usize, index: usize| MoveReq { ort: PLACE.into(), sym: g.sym, mode: mode.into(), rail, index };
    // the preview changes nothing
    let gen = k.doc.gen;
    let plan = k.doc.cabinet_plan_move(&req("right", 0, 0));
    assert!(plan.ok && !plan.same, "{}", plan.error);
    assert_eq!((plan.from_rail, plan.to_rail, plan.position, plan.tag.as_str()), (rail, rail, 1, g.tag.as_str()));
    assert_eq!(k.doc.gen, gen);
    assert_eq!(order(&mut k), start);
    // the move: one step, the order of the preview
    let o = k.doc.cabinet_move(&req("right", 0, 0)).expect("moved");
    assert!(o.message.contains("rechts"), "{}", o.message);
    assert_eq!(o.overview.views[0].rails, plan.rails);
    // to another rail, then the errors: unknown device, rail and place
    let to = (rail + 1) % 3;
    let o = k.doc.cabinet_move(&req("at", to, 0)).expect("moved");
    assert_eq!(o.overview.views[0].rails[to].groups[0].sym, g.sym);
    let steps = k.flags().can_undo;
    let unknown = kxmodel::PlacementId::from_i64(999_999);
    assert!(k.doc.cabinet_move(&MoveReq { sym: unknown, ..req("left", 0, 0) }).is_err());
    assert!(k.doc.cabinet_move(&req("rail", 99, 0)).is_err());
    assert!(k.doc.cabinet_move(&MoveReq { ort: "gibtsnicht".into(), ..req("left", 0, 0) }).is_err());
    assert!(k.doc.cabinet_move(&req("quer", 0, 0)).is_err());
    let bad = k.doc.cabinet_plan_move(&MoveReq { sym: unknown, ..req("left", 0, 0) });
    assert!(!bad.ok && !bad.error.is_empty());
    assert_eq!(k.flags().can_undo, steps, "errors leave no step");
    // undo takes both moves back, one step each, then the view (the step that sized the devices stays)
    assert!(k.undo() && k.undo());
    assert_eq!(order(&mut k), start);
    assert!(k.undo(), "the view is the step before");
    assert!(overview(&mut k).views.is_empty());
    assert!(k.flags().can_undo);
    assert!(k.redo() && k.redo() && k.redo());
}

#[test]
fn the_commands_answer_and_take_back_to_the_start() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open_with_view("commands");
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
        let _ = exec_arg(&mut k, "cab.move", Some(arg));
    }
    assert!(exec_arg(&mut k, "cab.move", Some(&calls[4])).message.contains("steht nicht"));
    assert!(exec_arg(&mut k, "cab.move", Some(&calls[3])).message.contains("Wohin"));
    let a = exec_arg(&mut k, "cab.update", None);
    assert!(a.ok, "{}", a.message);
    while k.flags().can_undo {
        assert!(k.undo());
    }
    assert!(overview(&mut k).views.is_empty(), "every step is taken back, the view with them");
    for id in ["cab.new", "cab.update", "cab.move"] {
        assert!(kxcore::commands::spec(id).is_some_and(|s| s.kloxy), "{id} works on a kloxy project");
    }
}

#[test]
fn the_pointer_queries_find_the_device_and_drop_target() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open_with_view("pointer");
    let gk = geometry(&mut k, VIEW_SHEET);
    assert_eq!(gk.len(), 1);
    let g = &gk[0];
    assert!(!g.rails.is_empty() && !g.devices.is_empty());
    let d = g.devices[0].clone();
    let c = [(d.rect[0] + d.rect[2]) / 2.0, (d.rect[1] + d.rect[3]) / 2.0];
    let hit = k.doc.cabinet_hit(VIEW_SHEET, c[0], c[1]).expect("a device under the pointer");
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
    assert!(k.doc.cabinet_target(VIEW_SHEET, &g.ort, d.master, rail[0], ym + 5000.0).is_none());
    assert!(k.doc.cabinet_target(VIEW_SHEET, "gibtsnicht", d.master, rail[0], ym).is_none());
    // dragging: the target gives the move like the panel does
    let o = k.doc.cabinet_move(&MoveReq { ort: g.ort.clone(), sym: d.master, mode: "at".into(), rail: right.rail, index: right.index }).expect("moved");
    assert_eq!(o.overview.views[0].rails[right.rail].groups.last().expect("a device").sym, d.master, "the device stands at the right end now");
}
