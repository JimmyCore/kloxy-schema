//! Expected data points of a type: they follow the parameters and are numbered per function.

use crate::common::{params, pump};
use kxcatalog::{seed, Channel};
use std::collections::BTreeMap;

#[test]
fn expected_points_follow_the_parameters_and_number_per_function() {
    let t = pump();
    let codes = |p: &BTreeMap<String, String>| t.expected_points(p).iter().map(|e| e.code.clone()).collect::<Vec<_>>();
    // default = direct start: no speed points
    assert_eq!(codes(&BTreeMap::new()), vec!["S01", "B01", "A01", "B02"]);
    // with frequency converter: Y01 and X01 join
    let fu = params(&[("drive", "fu")]);
    assert_eq!(codes(&fu), vec!["S01", "B01", "A01", "B02", "Y01", "X01"]);
    let pt = t.expected_points(&fu);
    assert_eq!((pt[4].template.channel, pt[4].template.required), (Channel::Ao, true));
    assert_eq!(t.param_value("drive", &BTreeMap::new()), "direkt");
    assert_eq!(t.param_value("power_kw", &BTreeMap::new()), "");
}

#[test]
fn damper_points_depend_on_the_control_type() {
    let kl = seed::default_types().into_iter().find(|t| t.code == "KL").unwrap();
    let text = |c: &str| kl.expected_points(&params(&[("control", c)])).iter().map(|e| format!("{} {}", e.code, e.template.text)).collect::<Vec<_>>();
    assert_eq!(text("auf-zu"), vec!["S01 Auf/Zu", "B01 Endlage Auf", "B02 Endlage Zu"]);
    assert_eq!(text("3-punkt"), vec!["S01 Auf", "S02 Zu", "B01 Endlage Auf", "B02 Endlage Zu"]);
    assert_eq!(text("stetig"), vec!["Y01 Stellung Soll", "B01 Endlage Auf", "B02 Endlage Zu", "X01 Stellung Ist"]);
}
