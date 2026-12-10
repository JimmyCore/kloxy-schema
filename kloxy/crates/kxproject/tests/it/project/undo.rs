use super::fixture::*;
use kxproject::*;

fn rename(s: &mut Sample, name: &str) -> Applied {
    let mut plant = s.p.objects().plants.get(s.plant).expect("plant").clone();
    plant.name = name.into();
    ok(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(plant)))
}

fn plant_name(s: &Sample) -> String {
    s.p.objects().plants.get(s.plant).expect("plant").name.clone()
}

#[test]
fn an_add_is_undone_and_done_again_under_the_same_id() {
    let mut s = sample();
    let a = ok(&mut s.p, Edit::Add(Object::Trade(Trade { code: "L".into(), name: "Lüftung".into(), ..Default::default() })));
    let id = a.new.expect("new id");
    assert_eq!(a.delta.touched(), vec![id]);
    assert_eq!(s.p.revert(&a.delta).expect("undone"), Merged { applied: 1, kept: 0 });
    assert!(!s.p.objects().contains(id));
    s.p.reapply(&a.delta).expect("done again");
    assert_eq!(s.p.get(id).map(|o| o.name()), Some("L Lüftung".into()));
    // a later add does not take the id
    let b = ok(&mut s.p, Edit::Add(Object::Trade(Trade { code: "S".into(), name: "Sanitär".into(), ..Default::default() })));
    assert_ne!(b.new, Some(id));
}

#[test]
fn undo_keeps_what_someone_changed_since() {
    let mut s = sample();
    let mine = rename(&mut s, "Heizgruppe Süd");
    let value_def = add(&mut s.p, Object::AttributeDef(AttributeDef { key: "note".into(), applies_to: ObjectKind::Plant.into(), ..Default::default() }), attribute);
    let note = ok(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: value_def, value: Some(Value::Text("A".into())) });
    // someone else renames the plant after me: undoing my rename leaves theirs
    rename(&mut s, "Heizgruppe West");
    assert_eq!(s.p.revert(&mine.delta).expect("merged"), Merged { applied: 0, kept: 1 });
    assert_eq!(plant_name(&s), "Heizgruppe West");
    // the value is still as my step left it: undone
    s.p.revert(&note.delta).expect("undone");
    assert_eq!(s.p.value(s.plant.into(), value_def), None);
}

#[test]
fn steps_join_into_one_delta() {
    let mut s = sample();
    let before = s.p.clone();
    let a = rename(&mut s, "Eins");
    let b = rename(&mut s, "Zwei");
    let both = a.delta.then(b.delta);
    s.p.revert(&both).expect("undone");
    assert_eq!(s.p, before);
    s.p.reapply(&both).expect("done again");
    assert_eq!(plant_name(&s), "Zwei");
}

#[test]
fn an_undo_that_would_break_a_rule_changes_nothing() {
    let mut s = sample();
    let a = ok(&mut s.p, Edit::Add(Object::Trade(Trade { code: "L".into(), name: "Lüftung".into(), ..Default::default() })));
    let trade = a.new.and_then(|i| match i {
        ObjectId::Trade(t) => Some(t),
        _ => None,
    });
    let mut plant = s.p.objects().plants.get(s.plant).expect("plant").clone();
    plant.trade = trade;
    ok(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(plant)));
    // the trade is used now: taking back its add would leave the plant pointing at nothing
    let before = s.p.clone();
    assert!(s.p.revert(&a.delta).is_err());
    assert_eq!(s.p, before);
}
