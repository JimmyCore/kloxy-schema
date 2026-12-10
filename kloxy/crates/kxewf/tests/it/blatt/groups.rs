//! Groups: the model expands an element to the same whole device, and a wire to the same run, as the sheet does.

use kxewf::session::Session;

#[test]
fn the_model_expands_every_element_to_the_group_the_sheet_has() {
    let p = kxtest::Projekt::mehrzweckhalle("groups");
    let mut s = Session::open(p.path()).expect("sample project");
    let mut grouped = 0;
    for num in s.page_nums() {
        s.ensure_loaded(num).unwrap();
        let m = s.model(num).unwrap();
        for &id in &m.order {
            let sheet = s.expand_groups(num, &[id]);
            assert_eq!(m.expand_groups(&[id]), sheet, "element {id} on sheet {num}");
            grouped += usize::from(sheet.len() > 1);
        }
        let all = s.expand_groups(num, &m.order);
        assert_eq!(m.expand_groups(&m.order), all, "all elements of sheet {num}");
    }
    assert!(grouped > 100, "the sample has devices with parts: {grouped}");
}

#[test]
fn a_wire_run_is_the_conductor_of_the_model() {
    let p = kxtest::Projekt::mehrzweckhalle("chains");
    let mut s = Session::open(p.path()).expect("sample project");
    let mut lines = 0;
    for num in s.page_nums() {
        s.ensure_loaded(num).unwrap();
        let m = s.model(num).unwrap();
        for &id in m.order.iter().filter(|i| m.is_line(**i)) {
            let mut wires = m.conductor_of(id).map(|c| c.wires.clone()).unwrap_or_default();
            wires.sort_by_key(|i| m.pos_of(*i));
            assert_eq!(wires, s.wire_chain(num, id), "wire {id} on sheet {num}");
            lines += 1;
        }
    }
    assert!(lines > 50, "the sample has wires: {lines}");
}
