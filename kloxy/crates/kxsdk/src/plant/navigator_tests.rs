//! The device navigator: natural order and grouping by plant.

use super::*;

#[test]
fn natural_order() {
    let mut v = vec!["L01.TF30", "L01.TF4", "L01.TF21", "L01.PU01", "L02.TF1"];
    v.sort_by_key(|s| natural_key(s));
    assert_eq!(v, ["L01.PU01", "L01.TF4", "L01.TF21", "L01.TF30", "L02.TF1"]);
}

#[test]
fn rows_are_grouped_by_plant_in_natural_order() {
    let row = |aks: &str| NavRow { aks: aks.into(), ..Default::default() };
    let rows = vec![row("L10.TF01"), row("L2.PU01"), row("TF9"), row("L2.TF03"), row("L10.PU02")];
    let g = group_by_anlage(&rows);
    let names: Vec<&str> = g.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(names, ["L2", "L10", ""]);
    assert_eq!(g[0].1, vec![1, 3]);
    assert_eq!(g[1].1, vec![0, 4]);
    assert_eq!(g[2].1, vec![2]);
}
