//! Output of sheets: PDF of all sheets or one, DXF of one sheet.

use kxcore::Workspace;

#[test]
fn pdf_and_dxf_export_write_files() {
    let proj = kxtest::Projekt::mehrzweckhalle("export-files");
    let mut w = Workspace::open(proj.path());
    let dir = proj.dir().join("out");
    std::fs::create_dir_all(&dir).unwrap();
    let all = dir.join("alle.pdf");
    let n = w.export_pdf(&all, None).expect("PDF of all sheets");
    assert_eq!(n, w.info().pages.len());
    assert!(std::fs::read(&all).unwrap().starts_with(b"%PDF"));
    let one = dir.join("eins.pdf");
    assert_eq!(w.export_pdf(&one, Some(102)).unwrap(), 1);
    assert!(std::fs::metadata(&one).unwrap().len() < std::fs::metadata(&all).unwrap().len());
    let dxf = dir.join("b102.dxf");
    w.export_dxf(&dxf, 102).expect("DXF");
    assert!(std::fs::metadata(&dxf).unwrap().len() > 100);
    assert_eq!(w.doc.default_output_name(Some(102), "pdf"), "Mehrzweckhalle_Nord_Blatt_102.pdf");
}

#[test]
fn the_references_of_a_kloxy_schematic_are_links_in_its_pdf_as_in_the_ewf_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let mut links = Vec::new();
    for on in [false, true] {
        crate::projekt::twin::switch(on);
        let p = kxtest::Projekt::mehrzweckhalle(&format!("pdf-links-{on}"));
        let mut w = Workspace::open(p.path());
        assert!(w.doc.is_open() && w.doc.kloxy.is_some() == on, "{:?}", w.doc.error);
        let nums = w.doc.page_nums();
        let bytes = w.doc.pdf_bytes(&nums).unwrap();
        let count = |needle: &[u8]| bytes.windows(needle.len()).filter(|x| *x == needle).count();
        links.push(count(b"/Link"));
    }
    assert!(links[0] > 0, "the sample has references");
    assert_eq!(links[0], links[1], "the same links on both stores");
}
