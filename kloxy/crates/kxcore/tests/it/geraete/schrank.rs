//! Cabinet views through the workspace: reading, moving with preview, pointer for dragging, updating, adding,
//! commands. Works only on copies of the projects (sheet 18 of Schema_A3 is the cabinet view).

use kxcore::{exec_arg, Workspace};
use kxdocs::cabinet::{CabinetOverview, MoveReq};

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("cabinet-{tag}"))
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("cabinet-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn overview(w: &mut Workspace) -> CabinetOverview {
    w.doc.cabinet_overview()
}

/// Devices of all rails as tags, rail by rail.
fn order(o: &CabinetOverview) -> Vec<Vec<String>> {
    o.views[0].rails.iter().map(|r| r.groups.iter().map(|g| g.tag.clone()).collect()).collect()
}

#[test]
fn reads_the_cabinet_view_of_the_sample() {
    let (mut w, _p) = open_a3("read");
    let o = overview(&mut w);
    assert!(o.is_project);
    assert_eq!(o.views.len(), 1, "{:?}", o.views.iter().map(|v| &v.ort).collect::<Vec<_>>());
    let v = &o.views[0];
    assert_eq!(v.page, 18);
    assert!(v.error.is_empty(), "{}", v.error);
    assert!(!v.rails.is_empty());
    let n: usize = v.rails.iter().map(|r| r.groups.len()).sum();
    assert!(n >= 2, "zu wenige Geräte auf den Schienen: {n}");
    assert!(v.rails.iter().all(|r| r.length_mm > 0.0 && r.used_mm >= 0.0));
    let _ = &order(&o);
}

#[test]
fn planner_previews_without_changing_anything_and_move_is_one_undo_step() {
    let (mut w, _p) = open_a3("move");
    let o = overview(&mut w);
    let v = &o.views[0];
    let ort = v.ort.clone();
    // a device that can move right on its rail
    let (ri, g) = v.rails.iter().enumerate().find_map(|(ri, r)| (r.groups.len() >= 2).then(|| (ri, r.groups[0].clone()))).expect("eine Schiene mit zwei Geräten");
    let before = all_bytes(&mut w);
    let gen = w.doc.gen;
    let req = MoveReq { ort: ort.clone(), sym: g.sym, mode: "right".into(), rail: 0, index: 0 };
    let plan = w.doc.cabinet_plan_move(&req);
    assert!(plan.ok, "{}", plan.error);
    assert!(!plan.same);
    assert_eq!((plan.from_rail, plan.to_rail), (ri, ri));
    assert_eq!((plan.position, plan.tag.as_str()), (1, g.tag.as_str()));
    // the preview changes nothing: schema, counters, undo
    assert_eq!(all_bytes(&mut w), before);
    assert_eq!(w.doc.gen, gen);
    assert!(!w.flags().can_undo);
    assert_eq!(overview(&mut w).views[0].rails, v.rails);
    // moving: one step, the order changes as in the preview
    let o2 = w.doc.cabinet_move(&req).unwrap();
    assert!(o2.message.contains("rechts"), "{}", o2.message);
    assert_eq!(o2.overview.views[0].rails, plan.rails);
    assert_eq!(o2.overview.views[0].rails[ri].groups[1].sym, g.sym);
    assert_ne!(all_bytes(&mut w), before);
    assert!(w.flags().can_undo && w.doc.session.as_ref().unwrap().is_dirty());
    assert!(w.undo());
    assert_eq!(overview(&mut w).views[0].rails, v.rails);
    assert!(!w.flags().can_undo, "genau ein Rückgängig-Schritt");
}

#[test]
fn move_to_another_rail_and_errors_leave_no_step() {
    let (mut w, _p) = open_a3("rail");
    let o = overview(&mut w);
    let v = o.views[0].clone();
    if v.rails.len() < 2 {
        return;
    }
    let from = v.rails.iter().position(|r| !r.groups.is_empty()).unwrap();
    let to = (from + 1) % v.rails.len();
    let g = v.rails[from].groups[0].clone();
    let plan = w.doc.cabinet_plan_move(&MoveReq { ort: v.ort.clone(), sym: g.sym, mode: "rail".into(), rail: to, index: 0 });
    assert!(plan.ok && plan.to_rail == to && plan.rails[to].groups.iter().any(|x| x.sym == g.sym), "{plan:?}");
    assert_eq!(plan.rails[from].groups.len() + 1, v.rails[from].groups.len());
    let o2 = w.doc.cabinet_move(&MoveReq { ort: v.ort.clone(), sym: g.sym, mode: "at".into(), rail: to, index: 0 }).unwrap();
    assert_eq!(o2.overview.views[0].rails[to].groups[0].sym, g.sym);
    assert!(w.undo());
    // errors: unknown device, rail or place: no step
    let n = w.flags().can_undo;
    assert!(w.doc.cabinet_move(&MoveReq { ort: v.ort.clone(), sym: kxewf::devices::placement_id(999_999), mode: "left".into(), rail: 0, index: 0 }).is_err());
    assert!(w.doc.cabinet_move(&MoveReq { ort: v.ort.clone(), sym: g.sym, mode: "rail".into(), rail: 99, index: 0 }).is_err());
    assert!(w.doc.cabinet_move(&MoveReq { ort: "gibtsnicht".into(), sym: g.sym, mode: "left".into(), rail: 0, index: 0 }).is_err());
    assert_eq!(w.flags().can_undo, n);
    let bad = w.doc.cabinet_plan_move(&MoveReq { ort: v.ort.clone(), sym: kxewf::devices::placement_id(999_999), mode: "left".into(), rail: 0, index: 0 });
    assert!(!bad.ok && !bad.error.is_empty());
}

#[test]
fn pointer_queries_find_the_device_and_the_drop_target() {
    let (mut w, _p) = open_a3("geo");
    let geo = w.doc.cabinet_geometry(18);
    assert_eq!(geo.len(), 1);
    let g = &geo[0];
    assert!(!g.rails.is_empty() && !g.devices.is_empty());
    assert!(w.doc.cabinet_geometry(1).is_empty(), "ein Blatt ohne Schaltschrank hat keine Geometrie");
    let d = g.devices[0].clone();
    let c = [(d.rect[0] + d.rect[2]) / 2.0, (d.rect[1] + d.rect[3]) / 2.0];
    let hit = w.doc.cabinet_hit(18, c[0], c[1]).expect("Gerät unter dem Zeiger");
    assert_eq!((hit.ort.as_str(), hit.master), (g.ort.as_str(), d.master));
    assert!(hit.rect[0] <= d.rect[0] + 0.01 && hit.rect[2] >= d.rect[2] - 0.01);
    assert!(w.doc.cabinet_hit(18, -500.0, -500.0).is_none());
    // target: far left on the rail = position 0, far right = after all others
    let rail = g.rails[d.rail];
    let ym = (rail[1] + rail[3]) / 2.0;
    let left = w.doc.cabinet_target(18, &g.ort, d.master, rail[0] - 1.0, ym).expect("Ziel links");
    assert_eq!((left.rail, left.index), (d.rail, 0));
    let right = w.doc.cabinet_target(18, &g.ort, d.master, rail[2] + 400.0, ym).expect("Ziel rechts");
    let others = g.devices.iter().filter(|x| x.rail == d.rail).map(|x| x.master).filter(|m| *m != d.master).collect::<std::collections::BTreeSet<_>>().len();
    assert_eq!((right.rail, right.index), (d.rail, others));
    assert!(right.x >= left.x);
    // too far from every rail: no target
    assert!(w.doc.cabinet_target(18, &g.ort, d.master, rail[0], ym + 5000.0).is_none());
    assert!(w.doc.cabinet_target(18, "gibtsnicht", d.master, rail[0], ym).is_none());
    // dragging: target -> move like the panel
    let t = w.doc.cabinet_target(18, &g.ort, d.master, rail[2] + 400.0, ym).unwrap();
    let o = w.doc.cabinet_move(&MoveReq { ort: g.ort.clone(), sym: d.master, mode: "at".into(), rail: t.rail, index: t.index }).unwrap();
    let last = o.overview.views[0].rails[t.rail].groups.last().unwrap();
    assert_eq!(last.sym, d.master, "das Gerät steht jetzt ganz rechts");
}

#[test]
fn update_adds_nothing_twice_and_new_view_needs_a_known_housing() {
    let (mut w, _p) = open_a3("upd");
    let o = w.doc.cabinet_update(None).unwrap();
    // the sample is current or completed in one step; a second run changes nothing and leaves no step
    let undo_before = w.flags().can_undo;
    let o2 = w.doc.cabinet_update(None).unwrap();
    assert!(o2.changed.is_empty(), "{}", o2.message);
    assert_eq!(w.flags().can_undo, undo_before);
    let _ = o;
    // errors: exists already, no place, unknown housing
    let ort = overview(&mut w).views[0].ort.clone();
    assert!(w.cabinet_add(&ort, "ESA003", None, None).unwrap_err().contains("gibt es schon"));
    assert!(w.cabinet_add("", "ESA003", None, None).is_err());
    assert!(w.cabinet_add("9Z9", "GIBTSNICHT", None, None).is_err());
    assert!(w.doc.cabinet_update(Some("9Z9")).is_err());
    assert_eq!(w.flags().can_undo, undo_before, "Fehler hinterlassen keinen Rückgängig-Schritt");
}

#[test]
fn a_new_cabinet_view_is_created_in_one_step() {
    let (mut w, _p) = open("new");
    let housings = w.doc.cabinet_housings();
    let Some(h) = housings.first().cloned() else { return };
    let pages_before = w.doc.session.as_ref().unwrap().page_list().len();
    let before = all_bytes(&mut w);
    let r = w.cabinet_add("9Z9", &h.id, None, Some("Schrank 9Z9"));
    let Ok(o) = r else {
        // the housing does not fit the form: error without an undo step
        eprintln!("Anlegen nicht möglich: {}", r.unwrap_err());
        assert!(!w.flags().can_undo);
        return;
    };
    let p = o.page.expect("neues Blatt");
    assert!(o.overview.views.iter().any(|v| v.ort == "9Z9" && v.page == p));
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().len(), pages_before + 1);
    assert!(w.cabinet_add("9Z9", &h.id, None, None).is_err(), "zweimal für denselben Ort geht nicht");
    assert!(w.undo());
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().len(), pages_before);
    assert_eq!(all_bytes(&mut w), before);
    assert!(!w.flags().can_undo);
}

#[test]
fn commands_cab_update_and_cab_move() {
    let (mut w, _p) = open_a3("cmd");
    let o = overview(&mut w);
    let v = &o.views[0];
    let g = v.rails.iter().find(|r| r.groups.len() >= 2).map(|r| r.groups[0].clone()).unwrap();
    let r = exec_arg(&mut w, "cab.move", Some(&format!("ort={};geraet={};rechts", v.ort, g.tag)));
    assert!(r.ok, "{}", r.message);
    assert!(!r.changed.is_empty() && r.message.contains("rechts"));
    assert!(w.undo());
    let r = exec_arg(&mut w, "cab.move", Some(&format!("ort={};geraet={};schiene=1;platz=1", v.ort, g.sym)));
    assert!(r.ok, "{}", r.message);
    assert!(w.undo());
    let r = exec_arg(&mut w, "cab.move", Some("ort=gibtsnicht;geraet=1;links"));
    assert!(!r.ok);
    let r = exec_arg(&mut w, "cab.move", Some(&format!("ort={};geraet=-K99;links", v.ort)));
    assert!(!r.ok && r.message.contains("steht nicht"), "{}", r.message);
    let r = exec_arg(&mut w, "cab.move", Some(&format!("ort={};geraet={}", v.ort, g.sym)));
    assert!(!r.ok && r.message.contains("Wohin"));
    let r = exec_arg(&mut w, "cab.update", None);
    assert!(r.ok, "{}", r.message);
    assert!(kxcore::commands::spec("cab.move").is_some() && kxcore::commands::spec("cab.new").is_some());
}
