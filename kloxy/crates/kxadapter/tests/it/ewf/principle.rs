//! The principle code (text groups, data point marks, reference texts) does the same on an EWF project and on its
//! kloxy copy.

use super::parity::{both_on, compare};
use kxewf::session::chantext::ChanReport;
use kxsdk::api::principle::label::{self, starter_template};
use kxsdk::api::principle::marks;

/// The principle sheet of the sample project.
const PRINCIPLE: i64 = 100;

#[test]
fn text_groups_are_taken_away_and_made_again_alike_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both_on("labels", PRINCIPLE);
    let plant = k.plant().clone();
    let groups: Vec<_> = plant.princ_labels.iter().filter(|l| !l.native && !l.aks.is_empty()).collect();
    assert!(groups.len() >= 4, "the sample has text groups: {}", groups.len());
    for l in groups.iter().copied() {
        assert_eq!(label::remove(&mut s, l), label::remove(&mut k, l), "texts of {}", l.aks);
    }
    compare(&s, &k, sheet, "the groups removed");
    let chan = ChanReport::default();
    let tpl = starter_template();
    for l in groups.iter().copied() {
        let vals = label::values_for(&s, &plant, &chan, &[], &l.aks);
        assert_eq!(vals, label::values_for(&k, &plant, &chan, &[], &l.aks), "values of {}", l.aks);
        let a = label::create(&mut s, PRINCIPLE, l.sym, &l.aks, &tpl, &vals).unwrap();
        let b = label::create(&mut k, PRINCIPLE, l.sym, &l.aks, &tpl, &vals).unwrap();
        assert_eq!(a, b, "record of {}", l.aks);
    }
    compare(&s, &k, sheet, "the groups made again");
}

#[test]
fn data_point_marks_are_shown_and_hidden_alike_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both_on("marks", PRINCIPLE);
    let plant = k.plant().clone();
    let sym = plant.princ_labels[0].sym;
    let points = vec![("S01".to_string(), "Schalter".to_string()), ("B01".to_string(), "Fühler".to_string())];
    let a = marks::create(&mut s, PRINCIPLE, sym, "H12.PU001", &points).unwrap();
    let b = marks::create(&mut k, PRINCIPLE, sym, "H12.PU001", &points).unwrap();
    assert_eq!(a, b);
    compare(&s, &k, sheet, "marks shown");
    assert_eq!(marks::remove(&mut s, &a), 4);
    assert_eq!(marks::remove(&mut k, &b), 4);
    compare(&s, &k, sheet, "marks hidden");
}

#[test]
fn a_principle_symbol_is_linked_given_fields_and_unlinked_alike_on_both_stores() {
    use super::parity::step;
    use kxmodel::edit::{Edit, NewField};
    use kxmodel::{Field, Role};
    let (mut s, mut k, sheet, _p) = both_on("link", PRINCIPLE);
    let m = kxmodel::edit::Store::sheet(&s, sheet).unwrap();
    let view = m.devices.iter().find(|d| d.role == Role::Other && d.placement.is_some()).expect("a principle symbol").symbol;
    let devs = kxmodel::edit::Book::devices(&s);
    let master = devs
        .placements()
        .iter()
        .find(|p| p.role == Role::Main && p.device.is_some() && p.page != PRINCIPLE && !p.location.is_empty() && !p.article.is_empty())
        .expect("a device with location and article")
        .id;
    step(&mut s, &mut k, sheet, &Edit::LinkPrinciple { sheet, view, master });
    let spot = m.devices.iter().find(|d| d.symbol == view).unwrap().at;
    let fields = [Field::Text(3), Field::Tag, Field::Location, Field::Type]
        .into_iter()
        .enumerate()
        .map(|(i, field)| NewField { field, at: [spot[0] + 40.0, spot[1] + 30.0 - 12.0 * i as f64], size: 9.0 })
        .collect();
    let new = step(&mut s, &mut k, sheet, &Edit::AddFields { sheet, view, fields });
    assert_eq!(new.len(), 4, "four fields came");
    // a field it has is left alone
    let again = step(&mut s, &mut k, sheet, &Edit::AddFields { sheet, view, fields: vec![NewField { field: Field::Tag, at: spot, size: 9.0 }] });
    assert!(again.is_empty());
    step(&mut s, &mut k, sheet, &Edit::UnlinkPrinciple { sheet, view });
}
