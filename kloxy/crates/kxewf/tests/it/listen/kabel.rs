//! Cable list, connection list, wire numbers.

use crate::common::*;
use kxewf::session::Session;
use kxmodel::wirelist::*;
use std::collections::HashMap;

#[test]
fn cables_connections_numbers() {
    let (_b, dir) = setup("wl").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let cores = s.cable_cores(&HashMap::new()).unwrap();
    for c in cores.iter().take(14) {
        println!("{} {} core {} {} | {} -> {} | pot [{}] p{}", c.cable, c.section, c.core, c.color, c.from, c.to, c.potential, c.page);
    }
    println!("{} cores", cores.len());
    assert!(cores.len() >= 20, "{} cores", cores.len());
    let w2: Vec<&CableCore> = cores.iter().filter(|c| c.cable.ends_with("W2")).collect();
    assert!(!w2.is_empty());
    assert!(w2.iter().all(|c| c.section.contains("2,5")), "section from the cable text");
    assert!(cores.iter().any(|c| !c.from.is_empty() && !c.to.is_empty()), "ends found");
    // a hand colour wins
    let key = cores[0].key();
    let mut ov = HashMap::new();
    ov.insert(key.clone(), "orange".to_string());
    let c2 = s.cable_cores(&ov).unwrap();
    assert_eq!(c2.iter().find(|c| c.key() == key).unwrap().color, "orange");

    let conns = s.connections(&Numbering::default()).unwrap();
    println!("{} connections", conns.len());
    for c in conns.iter().take(8) {
        println!("p{} #{} [{}] {} -> {} cores [{}]", c.page, c.number, c.potential, c.from, c.to, c.cores);
    }
    assert!(conns.len() > 30);
    assert!(conns.iter().all(|c| c.from != c.to));

    // wire numbers: placed, found again, replaced, removed
    let n = s.place_wire_numbers(&Numbering { prefix: "".into(), start: 100, keep_names: true }).unwrap();
    assert!(n > 20, "{n} labels");
    let n2 = s.place_wire_numbers(&Numbering { prefix: "".into(), start: 100, keep_names: true }).unwrap();
    assert_eq!(n, n2, "regenerated, not doubled");
    s.save().unwrap();
    verify(&dir, 0);
    let mut s2 = Session::open(&dir).unwrap();
    let removed = s2.remove_wire_numbers().unwrap();
    assert_eq!(removed, n);
    // after removal the pages are as before (no stale texts)
    assert_eq!(s2.remove_wire_numbers().unwrap(), 0);
    s2.save().unwrap();
    verify(&dir, 0);
}
