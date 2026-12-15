use kxadapter::ewf::EwfAdapter;
use kxadapter::{Adapter, Basis, Capability, Registry};

#[test]
fn ewf_says_what_it_holds_and_what_it_cannot() {
    let held = EwfAdapter.holds();
    for c in [Capability::Sheets, Capability::Devices, Capability::Symbols, Capability::Forms] {
        assert!(held.contains(&c), "{c:?}");
    }
    for c in [Capability::Attributes, Capability::Levels, Capability::PathTags] {
        assert!(!held.contains(&c), "{c:?} is kloxy only");
    }
    assert_eq!((EwfAdapter.format().name, EwfAdapter.format().extension), ("EWF", "ewf"));
}

#[test]
fn reading_the_sample_through_the_registry_gives_its_sheets_and_devices() {
    let p = kxtest::Projekt::mehrzweckhalle("adapter-read");
    let r = Registry::standard();
    let c = r.find(p.path()).expect("the sample is an EWF project").read(p.path()).expect("read");
    assert!(c.report.sheets > 1 && c.report.devices > 0, "{:?}", c.report);
    assert_eq!(c.sheets.len(), c.report.sheets);
    assert_eq!(c.data.project.sheets.len(), c.sheets.len());
}

#[test]
fn reading_a_file_that_is_not_there_is_an_error_with_the_path() {
    let p = kxtest::Projekt::mehrzweckhalle("adapter-missing");
    let missing = p.dir().join("Nothing.ewf");
    let e = EwfAdapter.read(&missing).unwrap_err();
    assert!(e.contains("Nothing.ewf"), "{e}");
}

#[test]
fn writing_needs_a_template_and_a_form() {
    let p = kxtest::Projekt::mehrzweckhalle("adapter-basis");
    let c = EwfAdapter.read(p.path()).unwrap();
    let target = p.dir().join("Out.ewf");
    let none = EwfAdapter.write(&c.data, &c.sheets, &target, &Basis::default()).unwrap_err();
    assert!(none.contains("Schemavorlage"), "{none}");
    let no_form = Basis { template: Some(p.path().to_path_buf()), form: None };
    assert!(EwfAdapter.write(&c.data, &c.sheets, &target, &no_form).unwrap_err().contains("Formular"));
    assert!(!target.exists(), "nothing is written when the basis is incomplete");
}

#[test]
fn a_project_written_and_read_again_keeps_its_sheets_and_names_what_was_lost() {
    let p = kxtest::Projekt::mehrzweckhalle("adapter-write");
    let c = EwfAdapter.read(p.path()).unwrap();
    let target = p.dir().join("Out.ewf");
    let basis = Basis { template: Some(p.path().to_path_buf()), form: Some(kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp")) };
    let report = EwfAdapter.write(&c.data, &c.sheets, &target, &basis).expect("written");
    assert_eq!(report.sheets, c.report.sheets);
    assert!(report.notes.iter().any(|n| n.contains("Formular")), "{:?}", report.notes);
    let back = EwfAdapter.read(&target).expect("read again");
    assert_eq!(back.report.sheets, c.report.sheets);
}
