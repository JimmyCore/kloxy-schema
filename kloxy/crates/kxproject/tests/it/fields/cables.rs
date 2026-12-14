use kxmodel::{CableAttrs, CableEnd, DeviceId, Origin};
use kxproject::fields::{catalog, set_cable_value, Access, ModelWrite, Subject};

#[test]
fn typed_cable_values_land_in_the_record_as_set_by_hand() {
    let mut a = CableAttrs::default();
    let device = |tag: &str| (tag == "A1").then(|| DeviceId::from_i64(7));
    set_cable_value(&mut a, "length_m", "12,5 m", &device).unwrap();
    set_cable_value(&mut a, "cores", "5", &device).unwrap();
    set_cable_value(&mut a, "shielded", "Ja", &device).unwrap();
    set_cable_value(&mut a, "from", "-A1", &device).unwrap();
    set_cable_value(&mut a, "to", "+UV2", &device).unwrap();
    set_cable_value(&mut a, "laying", "Kabeltrasse", &device).unwrap();
    assert_eq!(a.length_m.map(|k| (k.value, k.origin)), Some((12.5, Origin::Set)));
    assert_eq!(a.cores.map(|k| k.value), Some(5));
    assert_eq!(a.shielded.map(|k| k.value), Some(true));
    assert_eq!(a.from.clone().map(|k| k.value), Some(CableEnd::Device(DeviceId::from_i64(7))));
    assert_eq!(a.to.clone().map(|k| k.value), Some(CableEnd::Place("UV2".into())));
    assert_eq!(a.laying.clone().map(|k| k.value).as_deref(), Some("Kabeltrasse"));

    set_cable_value(&mut a, "length_m", " ", &device).unwrap();
    assert_eq!(a.length_m, None, "empty clears");
    assert!(set_cable_value(&mut a, "length_m", "lang", &device).is_err());
    assert!(set_cable_value(&mut a, "cores", "0", &device).is_err());
    assert!(set_cable_value(&mut a, "shielded", "vielleicht", &device).is_err());
    assert!(set_cable_value(&mut a, "symbol", "x", &device).is_err(), "not kept in the record");
}

#[test]
fn the_record_fields_of_a_cable_are_written_through_the_register() {
    let c = catalog();
    for key in ["text", "cores", "cross_section_mm2", "shielded", "outer_diameter_mm", "from", "to", "length_m", "laying", "purpose"] {
        let f = c.field(Subject::Cable, key).expect("cable field");
        assert_eq!(f.access, Access::Model(ModelWrite::Register), "{key}");
    }
}
