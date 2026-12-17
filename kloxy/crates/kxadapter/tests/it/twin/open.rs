use kxadapter::ewf::{hash_files, open_twin, twin_path, EwfLink, TwinState, LINK_FILE};
use kxewf::session::Session;
use kxsdk::api::sync::differences;

#[test]
fn an_ewf_project_without_a_twin_is_converted_and_linked() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-made");
    let mut t = open_twin(p.path(), None).expect("the twin");
    assert_eq!(t.state, TwinState::Made);
    assert_eq!(t.kxs, twin_path(p.path()));
    assert!(t.kxs.join(LINK_FILE).is_file() && t.kxs.join("project.json").is_file());
    // the link names the project and every file of it as it is now
    assert_eq!(t.link.ewf, "Mehrzweckhalle_Nord.ewf");
    assert_eq!(t.link.hashes, hash_files(p.path()).unwrap());
    assert!(t.link.hashes.contains_key("main.ewm") && t.link.hashes.contains_key("0102.ewd"), "{:?}", t.link.hashes.keys());
    assert_eq!(EwfLink::read(&t.kxs).unwrap(), Some(t.link.clone()), "the link reads as it was written");
    // the twin reads like the project, element by element
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    let left = differences(&mut t.project, &mut s, &t.link.ids);
    assert!(left.is_empty(), "{}", left.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("\n"));
    assert_eq!(t.project.folder.data.project.sheets.len(), s.page_nums().len());
}

#[test]
fn a_second_opening_reuses_the_twin() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-reused");
    let first = open_twin(p.path(), None).unwrap();
    let before = super::snapshot(&first.kxs);
    let again = open_twin(p.path(), None).expect("the twin again");
    assert_eq!(again.state, TwinState::Reused);
    assert_eq!(again.link, first.link);
    assert_eq!(super::snapshot(&again.kxs), before, "nothing is converted or written again");
}

#[test]
fn an_ewf_file_that_changed_since_the_last_sync_is_reported() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-outside");
    open_twin(p.path(), None).unwrap();
    // as an editor saving the page would leave it
    let page = p.path().join("0102.ewd");
    let mut bytes = std::fs::read(&page).unwrap();
    bytes.extend_from_slice(b"\r\n");
    std::fs::write(&page, bytes).unwrap();
    let t = open_twin(p.path(), None).expect("the twin is opened all the same");
    assert_eq!(t.state, TwinState::ChangedOutside);
}

#[test]
fn a_kloxy_folder_of_that_name_that_is_no_twin_is_left_alone() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-foreign");
    let kxs = twin_path(p.path());
    std::fs::create_dir_all(&kxs).unwrap();
    std::fs::write(kxs.join("project.json"), "{}").unwrap();
    let e = open_twin(p.path(), None).err().expect("refused");
    assert!(e.contains("gehört nicht zu diesem EWF-Schema"), "{e}");
    assert_eq!(std::fs::read_dir(&kxs).unwrap().count(), 1, "nothing was added to it");
    // a link of another project does not make it a twin either
    let other = kxtest::Projekt::mehrzweckhalle("twin-other");
    let mut link = open_twin(other.path(), None).unwrap().link;
    link.ewf = "Other.ewf".into();
    link.write(&kxs).unwrap();
    assert!(open_twin(p.path(), None).err().expect("refused").contains("gehört nicht"));
}

#[test]
fn a_link_in_an_unknown_format_is_refused_with_its_path() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-format");
    let t = open_twin(p.path(), None).unwrap();
    let path = t.kxs.join(LINK_FILE);
    let text = std::fs::read_to_string(&path).unwrap().replace("kloxy-ewf-link", "other");
    std::fs::write(&path, text).unwrap();
    let e = open_twin(p.path(), None).err().expect("refused");
    assert!(e.contains(LINK_FILE), "{e}");
}
