//! The ERP as Excel files: orders of a project written and replaced by number, customers read with their number.

use super::fixture::*;
use kxproject::erp::{self, Erp, ExcelErp};
use kxproject::*;

#[test]
fn orders_go_to_the_erp_list_and_replace_themselves_by_number() {
    let mut s = sample();
    let main = add(&mut s.p, Object::Order(Order { number: "A-1".into(), customer: s.client, plants: vec![s.plant], amount: Some(Money(1_250_000)), ..Default::default() }), order);
    add(&mut s.p, Object::Order(Order { number: "A-1-N1".into(), kind: OrderKind::ChangeOrder, parent: Some(main), customer: s.client, amount: Some(Money(-10_000)), ..Default::default() }), order);
    let orders = erp::orders_of(&s.p);
    assert_eq!(orders.len(), 2);
    let change = orders.iter().find(|o| o.number == "A-1-N1").unwrap();
    assert_eq!((change.kind.as_str(), change.parent.as_str(), change.status.as_str()), ("Nachtrag", "A-1", "Offen"));
    assert!(orders[0].plants.starts_with('='), "{}", orders[0].plants);

    let t = kxtest::Temp::new("kxproject-erp");
    let mut e = ExcelErp::in_company(t.path());
    assert_eq!(e.write_orders(&orders).unwrap(), (2, 0));
    let mut done = orders.clone();
    done[0].status = "Abgeschlossen".into();
    assert_eq!(e.write_orders(&done[..1]).unwrap(), (0, 1));
    let rows = kxcatalog::xlsx::read(&std::fs::read(e.dir.join(ExcelErp::ORDERS)).unwrap()).unwrap().remove(0).rows;
    assert_eq!(rows.len(), 3, "header and two orders");
    assert_eq!(rows[0][1], "Auftrag");
    assert!(rows.iter().any(|r| r[1] == "A-1" && r[10] == "Abgeschlossen" && r[8].parse::<f64>() == Ok(12500.0)), "{rows:?}");
}

#[test]
fn customers_come_from_the_erp_list_with_their_number() {
    let t = kxtest::Temp::new("kxproject-erp-customers");
    let e = ExcelErp::in_company(t.path());
    assert!(e.customers().unwrap_err().contains("Kundenliste"));
    std::fs::create_dir_all(&e.dir).unwrap();
    std::fs::write(e.dir.join("kunden.csv"), "Firma;Ort;Kundennummer\nGemeinde Nord;Nordhausen;D-1001\nBau AG;Bern;D-1002\n").unwrap();
    let book = e.customers().unwrap();
    assert_eq!(book.companies.len(), 2);
    assert!(book.companies.iter().any(|c| c.company.name == "Gemeinde Nord" && c.company.erp_number == "D-1001"));
}
