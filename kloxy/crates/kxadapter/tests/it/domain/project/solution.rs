//! A schematic in its project: taking the sidecar over into a project, a second schematic, both schematics unchanged,
//! and reconciling what a schematic changed on its own.

use kxewf::session::Session;
use kxproject::{find_project, AttributeOf, Holder, Id, LocationLevel, PlantScope, Project, Schematic, Value};
use kxsdk::api::project::sidecar::{sidecar_path, KProject};
use kxsdk::api::project::solution::{self as so, Choice, Fact};
use std::collections::BTreeMap;
use std::path::Path;

/// Every file of a schematic folder with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                todo.push(e.path());
            } else {
                out.insert(e.path().strip_prefix(dir).unwrap().to_string_lossy().to_string(), std::fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

/// What the session shows of the values its project keeps.
fn shown(s: &mut Session) -> so::Shown {
    let header = s.project().is_some().then(|| s.project_header());
    so::Shown::of(s, header)
}

fn open(path: &Path) -> Session {
    let mut s = Session::open(path).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    s
}

fn attribute(p: &Project, label: &str) -> Option<String> {
    let (id, _) = p.objects().attributes.iter().find(|(_, a)| a.applies_to == AttributeOf::Project && a.label == label)?;
    match p.value(Holder::Project, id) {
        Some(Value::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

/// The schematic a project took over first.
fn first(p: &Project) -> Option<Id<Schematic>> {
    p.objects().schematics.iter().next().map(|(id, _)| id)
}

/// The schematic of the second test: the second one in the project, else (a copy of the first) the first.
fn s2_of(p: &Project) -> Option<Id<Schematic>> {
    p.objects().schematics.iter().nth(1).or_else(|| p.objects().schematics.iter().next()).map(|(id, _)| id)
}

fn plant_name(p: &Project, code: &str) -> Option<String> {
    p.objects().plants.iter().find(|(_, x)| x.code == code).map(|(_, x)| x.name.clone())
}

#[test]
fn an_ewf_project_moves_into_a_project_with_a_second_schematic_and_both_stay_unchanged() {
    let p1 = kxtest::Projekt::mehrzweckhalle("kxsdk-solution");
    let root = p1.dir();
    // the second schematic lies in a subfolder
    let second = root.join("Schrank 2").join("Halle_Sued.ewf");
    kxtest::copy_dir(p1.path(), &second);
    let before = (files(p1.path()), files(&second));

    let mut s1 = open(p1.path());
    let mut k1 = KProject::load(&sidecar_path(p1.path())).expect("the sample has a sidecar");
    let (mut project, report) = so::take_over(&mut k1, Some(&shown(&mut s1)), "Mehrzweckhalle Nord", "Mehrzweckhalle_Nord.ewf", PlantScope::Project).unwrap();
    // all project data of the sidecar is in the project
    assert_eq!(attribute(&project, "Projektnummer").as_deref(), Some("E-2026-07"));
    assert_eq!(attribute(&project, "Projektname").as_deref(), Some("Mehrzweckhalle Nord"));
    assert_eq!(plant_name(&project, "L01").as_deref(), Some("Lüftung Halle"));
    assert_eq!(report.attributes, k1.attributes.len());
    // every plant and place drawn is a project object
    for g in s1.page_groups() {
        assert!(g.anl.is_empty() || plant_name(&project, g.anl.trim_matches('=')).is_some(), "plant {} drawn", g.anl);
    }
    for d in s1.devices().devices().iter().filter(|d| !d.place.is_empty()) {
        assert!(project.objects().locations.iter().any(|(_, l)| l.level == LocationLevel::Place && l.code == d.place), "place +{} drawn", d.place);
    }
    assert!(report.plants > 0 && report.places > 0, "{}", report.text());
    assert!(so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1))).deviations.is_empty(), "a taken over schematic starts in step");

    // a second schematic without project data joins the project: it takes the project values without asking
    so::add_schematic(&mut project, "Halle Süd", "Schrank 2/Halle_Sued.ewf").unwrap();
    let mut s2 = open(&second);
    let mut k2 = KProject::default();
    let r2 = so::reconcile(&project, s2_of(&project), &k2, Some(&shown(&mut s2)));
    assert!(r2.deviations.is_empty(), "{:?}", r2.deviations);
    assert!(r2.updates.iter().any(|u| u.fact == Fact::PlantName("L01".into()) && u.value == "Lüftung Halle"));
    so::take_updates(&project, &mut k2, &r2.updates);
    assert_eq!(so::reconcile(&project, s2_of(&project), &k2, Some(&shown(&mut s2))), so::Reconcile::default());

    // saved, the project reads back the same and both schematics find it
    let file = root.join("Mehrzweckhalle.kxp");
    project.save(&file).unwrap();
    k1.save(&sidecar_path(p1.path())).unwrap();
    assert_eq!(Project::read(&file).unwrap(), project);
    for (path, name) in [(p1.path().to_path_buf(), "Mehrzweckhalle Nord"), (second.clone(), "Halle Süd")] {
        let found = find_project(&path).unwrap().expect("the schematic finds its project");
        assert_eq!(found.project.objects().schematics.get(found.schematic).unwrap().name, name);
    }
    // the sidecar keeps what it received
    let k1 = KProject::load(&sidecar_path(p1.path())).unwrap();
    assert_eq!(k1.received.get(&Fact::PlantName("L01".into())), Some("Lüftung Halle"));
    assert!(so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1))).deviations.is_empty());

    // being in the project leaves both schematics as they were; their sidecar only gains what it received
    drop((s1, s2));
    assert_eq!((files(p1.path()), files(&second)), before);
    let mut now: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(sidecar_path(p1.path())).unwrap()).unwrap();
    assert!(now.as_object_mut().unwrap().remove("received").is_some());
    assert_eq!(now, serde_json::to_value(KProject::load(&sidecar_path(kxtest::mehrzweckhalle().as_path())).unwrap()).unwrap());
}

#[test]
fn a_change_made_without_the_project_is_asked_for_and_reaches_the_other_schematics() {
    let p1 = kxtest::Projekt::mehrzweckhalle("kxsdk-solution-ask");
    let mut s1 = open(p1.path());
    let mut k1 = KProject::load(&sidecar_path(p1.path())).unwrap();
    let (mut project, _) = so::take_over(&mut k1, Some(&shown(&mut s1)), "Mehrzweckhalle Nord", "Mehrzweckhalle_Nord.ewf", PlantScope::Schematic).unwrap();
    let mut k2 = k1.clone();
    let sch = first(&project);

    // edited alone: a plant name and a new plant code
    k1.anlagen.insert("L01".into(), "Lüftung Turnhalle".into());
    k1.anlagen.insert("H13".into(), "Heizung Garderobe".into());
    let r = so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1)));
    let name = r.deviations.iter().find(|d| d.fact == Fact::PlantName("L01".into())).expect("the renamed plant is asked for");
    assert_eq!((name.schematic.as_str(), name.project.as_deref(), name.received.as_deref()), ("Lüftung Turnhalle", Some("Lüftung Halle"), Some("Lüftung Halle")));
    let new = r.deviations.iter().find(|d| d.fact == Fact::PlantName("H13".into())).expect("the new code is asked for");
    assert_eq!(new.project, None);
    assert_eq!(r.deviations.len(), 2, "{:?}", r.deviations);
    assert!(r.updates.is_empty());

    // later: nothing changes, the deviation stays
    assert!(so::resolve(&mut project, sch, &mut k1, new, Choice::Later).unwrap().is_empty());
    assert_eq!(plant_name(&project, "H13"), None);
    // into the project: one step that undo takes back
    let steps = so::resolve(&mut project, sch, &mut k1, name, Choice::IntoProject).unwrap();
    assert_eq!(plant_name(&project, "L01").as_deref(), Some("Lüftung Turnhalle"));
    assert_eq!(so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1))).deviations.len(), 1, "only the new code is left");

    // the other schematic did not change the name: the project change reaches it without asking
    let r2 = so::reconcile(&project, s2_of(&project), &k2, Some(&shown(&mut s1)));
    assert!(r2.deviations.is_empty(), "{:?}", r2.deviations);
    assert_eq!(r2.updates, vec![so::Update { fact: Fact::PlantName("L01".into()), value: "Lüftung Turnhalle".into() }]);
    so::take_updates(&project, &mut k2, &r2.updates);
    assert_eq!(k2.anlagen.get("L01").map(String::as_str), Some("Lüftung Turnhalle"));
    assert_eq!(so::reconcile(&project, s2_of(&project), &k2, Some(&shown(&mut s1))), so::Reconcile::default());

    // undo of the step brings the old name back; for the schematic that is a project change like any other
    for a in steps.iter().rev() {
        project.revert(&a.delta).unwrap();
    }
    assert_eq!(plant_name(&project, "L01").as_deref(), Some("Lüftung Halle"));
    let r = so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1)));
    assert_eq!(r.updates, vec![so::Update { fact: Fact::PlantName("L01".into()), value: "Lüftung Halle".into() }]);

    // use the project value for the new code: the project does not know it, so the schematic drops it
    let new = r.deviations.iter().find(|d| d.fact == Fact::PlantName("H13".into())).unwrap().clone();
    so::resolve(&mut project, sch, &mut k1, &new, Choice::UseProject).unwrap();
    assert!(!k1.anlagen.contains_key("H13"));
    assert!(so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1))).deviations.is_empty());
}

#[test]
fn a_header_text_changed_by_another_program_is_a_deviation() {
    let p1 = kxtest::Projekt::mehrzweckhalle("kxsdk-solution-header");
    let mut s1 = open(p1.path());
    let mut k1 = KProject::load(&sidecar_path(p1.path())).unwrap();
    let (project, _) = so::take_over(&mut k1, Some(&shown(&mut s1)), "Mehrzweckhalle Nord", "Mehrzweckhalle_Nord.ewf", PlantScope::Schematic).unwrap();
    assert!(s1.set_project_header(0, "E-2026-08").unwrap());
    let r = so::reconcile(&project, first(&project), &k1, Some(&shown(&mut s1)));
    assert_eq!(r.deviations.len(), 1, "{:?}", r.deviations);
    assert_eq!(r.deviations[0].fact, Fact::Attribute("Projektnummer".into()));
    assert_eq!(r.deviations[0].schematic, "E-2026-08");
}

#[test]
fn a_plant_code_is_unique_per_schematic_unless_the_project_says_in_the_whole_project() {
    let p1 = kxtest::Projekt::mehrzweckhalle("kxsdk-solution-scope");
    let mut s1 = open(p1.path());
    let mut k1 = KProject::load(&sidecar_path(p1.path())).unwrap();
    let (mut project, _) = so::take_over(&mut k1, Some(&shown(&mut s1)), "Mehrzweckhalle Nord", "Mehrzweckhalle_Nord.ewf", PlantScope::Schematic).unwrap();
    let one = first(&project).unwrap();
    let l01 = project.plant_of("L01", Some(one)).expect("the plant the first schematic draws");
    assert_eq!(project.objects().plants.get(l01).unwrap().schematic, Some(one), "a plant drawn in a schematic is that schematic's");

    // a second schematic that draws =L01 too: its own plant, the first one's stays as it was
    let two = match so::add_schematic(&mut project, "Halle Süd", "Halle_Sued.ewf").unwrap().new {
        Some(kxproject::ObjectId::Schematic(id)) => id,
        other => panic!("{other:?}"),
    };
    assert_eq!(project.plant_of("L01", Some(two)), None, "the second schematic does not see the first one's plant");
    let mut k2 = KProject::default();
    k2.anlagen.insert("L01".into(), "Lüftung Süd".into());
    let (done, report) = so::join_new(&mut project, Some(two), &k2, None).unwrap();
    assert_eq!((report.plants, done.is_empty()), (1, false), "its own L01 comes in when it joins");
    so::mark_received(&project, Some(two), &mut k2, None);
    assert_eq!(so::reconcile(&project, Some(two), &k2, None), so::Reconcile::default(), "nothing to ask");
    let theirs = project.plant_of("L01", Some(two)).expect("now in the project");
    assert_ne!(theirs, l01);
    assert_eq!(project.objects().plants.get(l01).unwrap().name, "Lüftung Halle");
    assert_eq!(project.objects().plants.get(theirs).unwrap().name, "Lüftung Süd");
    assert!(project.plant_clashes(PlantScope::Schematic).is_empty());

    // codes unique in the whole project: the two L01 clash, so the project refuses the rule
    let clashes = project.plant_clashes(PlantScope::Project);
    assert_eq!(clashes.len(), 1, "{clashes:?}");
    assert!(clashes[0].starts_with("=L01"), "{clashes:?}");
    let mut head = project.head().clone();
    head.plant_scope = PlantScope::Project;
    assert!(project.apply(&kxproject::Edit::SetHead(head)).is_err(), "two L01 under codes unique in the project");
}

#[test]
fn a_joining_schematic_with_codes_unique_in_the_project_asks_only_for_names_that_differ() {
    let p1 = kxtest::Projekt::mehrzweckhalle("kxsdk-solution-join-project");
    let mut s1 = open(p1.path());
    let mut k1 = KProject::load(&sidecar_path(p1.path())).unwrap();
    let (mut project, _) = so::take_over(&mut k1, Some(&shown(&mut s1)), "Mehrzweckhalle Nord", "Mehrzweckhalle_Nord.ewf", PlantScope::Project).unwrap();
    let plants = project.objects().plants.iter().count();
    let two = match so::add_schematic(&mut project, "Halle Süd", "Halle_Sued.ewf").unwrap().new {
        Some(kxproject::ObjectId::Schematic(id)) => id,
        other => panic!("{other:?}"),
    };
    let mut k2 = KProject::default();
    k2.anlagen.insert("L01".into(), "Lüftung Süd".into());
    k2.anlagen.insert("K07".into(), "Kälte".into());
    let (_, report) = so::join_new(&mut project, Some(two), &k2, None).unwrap();
    assert_eq!(report.plants, 1, "only K07 is new");
    assert_eq!(project.objects().plants.iter().count(), plants + 1);
    assert_eq!(project.objects().plants.get(project.plant_of("K07", Some(two)).unwrap()).unwrap().schematic, None, "codes unique in the project: the plant is the project's");
    let r = so::reconcile(&project, Some(two), &k2, None);
    assert_eq!(r.deviations.iter().map(|d| d.fact.clone()).collect::<Vec<_>>(), vec![Fact::PlantName("L01".into())], "the L01 of the project has another name");
}
