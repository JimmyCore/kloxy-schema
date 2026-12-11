//! Letter profiles written through operations.

use kxewf::session::Session;
use kxsdk::plant::designation::{apply_profile, check_register, Profile};

fn open(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("desig-{tag}"));
    let mut s = Session::open(p.path()).expect("sample project");
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (s, p)
}

#[test]
fn a_profile_gives_every_device_its_letters_and_a_second_run_changes_nothing() {
    let (mut s, _p) = open("apply");
    let profile = Profile::from_id("81346-2009");
    let issues = check_register(&s.devices(), profile).len();
    assert!(issues > 0, "the sample does not follow the profile yet");
    let changed = apply_profile(&mut s, profile, false).expect("applied");
    assert_eq!(changed, issues);
    assert!(check_register(&s.devices(), profile).is_empty());
    assert_eq!(apply_profile(&mut s, profile, false).expect("applied again"), 0);
}
