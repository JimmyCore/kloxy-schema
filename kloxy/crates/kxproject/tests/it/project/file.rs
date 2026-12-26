use super::fixture::*;
use kxproject::*;
use kxtest::Temp;

/// The sample with an offer, a value on a plant and one on the project.
fn full() -> Sample {
    let mut s = sample();
    let warranty = add(
        &mut s.p,
        Object::AttributeDef(AttributeDef { key: "warranty".into(), label: "Garantie bis".into(), applies_to: ObjectKind::Plant.into(), value_type: ValueType::Date, required: false }),
        attribute,
    );
    ok(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: warranty, value: Some(Value::Date(Date::new(2031, 6, 30).expect("day"))) });
    let client = add(&mut s.p, Object::AttributeDef(AttributeDef { key: "client_text".into(), label: "Bauherr".into(), applies_to: AttributeOf::Project, ..Default::default() }), attribute);
    ok(&mut s.p, Edit::SetValue { on: Holder::Project, attribute: client, value: Some(Value::Text("Gemeinde Nord".into())) });
    let position = OfferPosition { number: "1".into(), text: "Schaltgerätekombination".into(), quantity: Quantity::Manual(1.0), price: Price::Manual(Money(1_250_000)), ..Default::default() };
    add(&mut s.p, Object::Offer(Offer { number: "O-1".into(), version: 1, customer: s.client, positions: vec![position], ..Default::default() }), offer);
    s
}

#[test]
fn the_text_reads_back_to_the_same_project_and_the_same_bytes() {
    let s = full();
    let text = s.p.to_text();
    let back = Project::from_text(&text).expect("readable");
    assert_eq!(back, s.p);
    assert_eq!(back.to_text(), text, "canonical: the same project gives the same bytes");
    assert!(text.contains("\"on\": \"project\"") && text.contains("\"2031-06-30\""), "{text}");
}

#[test]
fn an_id_stays_taken_after_the_file_is_read() {
    let mut s = sample();
    let a = ok(&mut s.p, Edit::Add(Object::Trade(Trade { code: "L".into(), name: "Lüftung".into(), ..Default::default() })));
    let gone = a.new.expect("id");
    ok(&mut s.p, Edit::Remove(gone));
    let mut back = Project::from_text(&s.p.to_text()).expect("readable");
    let b = ok(&mut back, Edit::Add(Object::Trade(Trade { code: "S".into(), name: "Sanitär".into(), ..Default::default() })));
    assert!(b.new.expect("id").number() > gone.number(), "the id of the deleted trade is not given again");
}

#[test]
fn a_file_that_breaks_a_rule_or_is_newer_is_refused() {
    let s = sample();
    let text = s.p.to_text();
    let dangling = text.replacen("\"builder\": 2", "\"builder\": 99", 1);
    assert_ne!(dangling, text, "the sample cabinet has a builder");
    assert!(matches!(Project::from_text(&dangling), Err(FileError::Broken(_))));
    let newer = text.replacen("\"format\": 1", "\"format\": 9", 1);
    let e = Project::from_text(&newer).expect_err("newer format");
    assert!(e.to_string().contains("Format 9"), "{e}");
    assert!(matches!(Project::from_text("{}"), Err(FileError::Text(_))));
}

#[test]
fn a_schematic_finds_the_project_above_it_that_lists_it() {
    let t = Temp::new("kxproject-find");
    let cabinet = t.join("Schrank 1");
    std::fs::create_dir_all(&cabinet).unwrap();
    let schematic = cabinet.join("Anlage.ewf");
    let other = cabinet.join("Fremd.ewf");
    std::fs::write(&schematic, "").unwrap();
    std::fs::write(&other, "").unwrap();
    let mut p = Project::new();
    let id = add(&mut p, Object::Schematic(Schematic { name: "Heizung".into(), path: "Schrank 1/Anlage.ewf".into(), ..Default::default() }), |i| match i {
        ObjectId::Schematic(s) => Some(s),
        _ => None,
    });
    p.save(&t.join("Mehrzweckhalle.kxp")).unwrap();
    let found = find_project(&schematic).expect("readable").expect("found");
    assert_eq!((found.schematic, found.file.file_name().map(|n| n.to_owned())), (id, Some("Mehrzweckhalle.kxp".into())));
    assert_eq!(found.project, p);
    // another spelling of the same file
    assert!(find_project(&t.join("schrank 1").join("..").join("Schrank 1").join("ANLAGE.ewf")).expect("readable").is_some());
    // a schematic the project does not list has no project
    assert!(find_project(&other).expect("readable").is_none());
    // a project file on the way that cannot be read is reported, not passed over
    std::fs::write(cabinet.join("Kaputt.kxp"), "kein json").unwrap();
    assert!(find_project(&schematic).is_err());
}

#[test]
fn two_schematics_of_one_project_point_at_different_files() {
    let mut p = Project::new();
    ok(&mut p, Edit::Add(Object::Schematic(Schematic { name: "A".into(), path: "a/Anlage.ewf".into(), ..Default::default() })));
    let e = refused(&mut p, Edit::Add(Object::Schematic(Schematic { name: "B".into(), path: "A\\anlage.ewf".into(), ..Default::default() })));
    assert!(e.to_string().contains("dieselbe Datei"), "{e}");
}

#[test]
fn competing_project_writers_preserve_the_winning_revision() {
    let t = Temp::new("project-writers");
    let path = t.join("Project.kxp");
    Project::new().save(&path).unwrap();
    let start = std::sync::Barrier::new(2);
    let outcomes = std::thread::scope(|scope| {
        let jobs = ["A", "B"].map(|code| {
            let (path, start) = (&path, &start);
            scope.spawn(move || {
                let mut project = Project::read(path).unwrap();
                ok(&mut project, Edit::Add(Object::Trade(Trade { code: code.into(), name: code.into(), ..Default::default() })));
                start.wait();
                (project.save(path), project)
            })
        });
        jobs.map(|job| job.join().unwrap())
    });
    let (winner, loser) = if outcomes[0].0.is_ok() { (0, 1) } else { (1, 0) };
    assert!(outcomes[winner].0.is_ok());
    assert!(outcomes[loser].0.is_err());
    assert!(outcomes[loser].1.save(&path).is_err());
    assert_eq!(Project::read(&path).unwrap(), outcomes[winner].1);
    outcomes[winner].1.save(&path).unwrap();
    assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
}

#[test]
fn undo_creation_only_removes_its_own_revision() {
    let t = Temp::new("project-delete");
    let path = t.join("Project.kxp");
    let project = Project::new();
    project.save(&path).unwrap();
    let mut other = Project::read(&path).unwrap();
    ok(&mut other, Edit::Add(Object::Trade(Trade { code: "H".into(), name: "Heating".into(), ..Default::default() })));
    other.save(&path).unwrap();
    assert!(project.remove_if_unchanged(&path).is_err());
    assert_eq!(Project::read(&path).unwrap(), other);
    other.remove_if_unchanged(&path).unwrap();
    assert!(project.save(&path).is_err());
    other.save(&path).unwrap();
    assert_eq!(Project::read(&path).unwrap(), other);
}
