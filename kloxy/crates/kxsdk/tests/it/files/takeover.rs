use kxsdk::api::files::{companion_dir, companion_file, company_file, user_dir_in, COMPANY_FILE};
use kxtest::Temp;

#[test]
fn the_companion_file_sits_beside_the_schema() {
    let t = Temp::new("files-companion");
    assert_eq!(companion_file(&t.join("Anlage.ewf")), t.join("Anlage.kx.json"));
    // a document keeps its whole file name as the stem
    assert_eq!(companion_file(&t.join("Blatt.ewd")), t.join("Blatt.ewd.kx.json"));
    // the folder is shared by the schema and the document of the same name
    assert_eq!(companion_dir(&t.join("Anlage.ewf")), t.join("Anlage.kx"));
    assert_eq!(companion_dir(&t.join("Anlage.ewd")), t.join("Anlage.kx"));
}

#[test]
fn companion_files_of_former_names_are_taken_over() {
    let t = Temp::new("files-former-companion");
    std::fs::write(t.join("A.schemagpt.json"), "a").unwrap();
    std::fs::write(t.join("B.kloxy.json"), "b").unwrap();
    std::fs::create_dir(t.join("A.schemagpt")).unwrap();
    std::fs::write(t.join("A.schemagpt").join("sperren.json"), "{}").unwrap();
    let a = companion_file(&t.join("A.ewf"));
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a");
    assert!(!t.join("A.schemagpt.json").exists());
    assert_eq!(std::fs::read_to_string(companion_file(&t.join("B.ewf"))).unwrap(), "b");
    let dir = companion_dir(&t.join("A.ewf"));
    assert!(dir.join("sperren.json").is_file() && !t.join("A.schemagpt").exists());
}

#[test]
fn a_file_with_the_current_name_wins_and_the_former_one_stays() {
    let t = Temp::new("files-both");
    std::fs::write(t.join("A.schemagpt.json"), "alt").unwrap();
    std::fs::write(t.join("A.kx.json"), "neu").unwrap();
    assert_eq!(std::fs::read_to_string(companion_file(&t.join("A.ewf"))).unwrap(), "neu");
    assert!(t.join("A.schemagpt.json").exists(), "the former file is left alone");
}

#[test]
fn the_user_folder_of_the_former_name_moves_once() {
    let t = Temp::new("files-user");
    std::fs::create_dir_all(t.join("SchemaGPT").join("auftraege")).unwrap();
    std::fs::write(t.join("SchemaGPT").join("einstellungen.json"), "{}").unwrap();
    let dir = user_dir_in(t.path());
    assert_eq!(dir, t.join("kloxy"));
    assert!(dir.join("einstellungen.json").is_file() && dir.join("auftraege").is_dir());
    assert!(!t.join("SchemaGPT").exists());
    // a later folder of the former name is not merged in
    std::fs::create_dir_all(t.join("SchemaGPT")).unwrap();
    user_dir_in(t.path());
    assert!(t.join("SchemaGPT").exists());
}

#[test]
fn the_company_profile_of_the_former_name_is_renamed() {
    let t = Temp::new("files-company");
    std::fs::write(t.join("schemagpt-firma.json"), "{}").unwrap();
    assert_eq!(company_file(t.path()), t.join(COMPANY_FILE));
    assert!(t.join(COMPANY_FILE).is_file() && !t.join("schemagpt-firma.json").exists());
}
