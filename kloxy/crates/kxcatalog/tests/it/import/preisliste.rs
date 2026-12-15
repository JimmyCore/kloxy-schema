//! ETIM-Klassen prüfen und in die übliche Form bringen.

use kxcatalog::pricelist::*;

#[test]
fn etim_format() {
    assert_eq!(check_etim(""), None);
    assert_eq!(check_etim("EC000042"), None);
    assert!(check_etim("EC42").is_some());
    assert!(check_etim("EX000042").is_some());
    assert!(check_etim("EC00004a").is_some());
    assert_eq!(tidy_etim("ec 42"), "EC000042");
    assert_eq!(tidy_etim("42"), "EC000042");
    assert_eq!(tidy_etim("EC000066"), "EC000066");
    assert_eq!(tidy_etim("etwas anderes"), "etwasanderes");
}
