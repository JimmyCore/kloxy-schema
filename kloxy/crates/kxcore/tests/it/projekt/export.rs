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
