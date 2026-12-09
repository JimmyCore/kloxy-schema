//! Output of pages as PDF and DXF.

use kxewf::session::Session;
use kxrender::output::{dxf, output_name, pdf, svg, SymbolLinks};
use kxrender::picture::page_items;
use std::sync::Arc;

#[test]
fn output_names_carry_the_page_number_of_a_single_page() {
    assert_eq!(output_name("Halle.ewf", None, "pdf"), "Halle.pdf");
    assert_eq!(output_name("Halle.ewf", Some(3), "dxf"), "Halle_Blatt_3.dxf");
}

#[test]
fn loaded_pages_become_a_pdf_and_a_dxf() {
    let p = kxtest::Projekt::mehrzweckhalle("render-output");
    let mut s = Session::open(p.path()).unwrap();
    let nums: Vec<i64> = s.page_nums().into_iter().take(2).collect();
    let mut pages = Vec::new();
    for n in &nums {
        s.ensure_loaded(*n).unwrap();
        pages.push((*n, Arc::new(page_items(&s, *n, || Arc::new(Vec::new())))));
    }
    let bytes = pdf(&mut s, &pages, &SymbolLinks::new()).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
    let d = dxf(&s, nums[0], &pages[0].1).unwrap();
    assert!(String::from_utf8_lossy(&d).contains("SECTION"));
    assert!(pdf(&mut s, &[], &SymbolLinks::new()).is_err(), "no pages, no PDF");
    let text = svg(&s, nums[0], || Arc::new(Vec::new())).unwrap();
    assert!(text.contains("<svg"));
    assert!(svg(&s, -1, || Arc::new(Vec::new())).is_err(), "no such page");
}
