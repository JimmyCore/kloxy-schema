//! Names of output files.

use kxrender::output::output_name;

#[test]
fn output_names_carry_the_page_number_of_a_single_page() {
    assert_eq!(output_name("Halle.ewf", None, "pdf"), "Halle.pdf");
    assert_eq!(output_name("Halle.ewf", Some(3), "dxf"), "Halle_Blatt_3.dxf");
    assert_eq!(output_name("Halle.kxs", Some(3), "pdf"), "Halle_Blatt_3.pdf");
}
