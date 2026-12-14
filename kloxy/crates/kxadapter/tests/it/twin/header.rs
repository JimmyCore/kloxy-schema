//! The settings of the project header (standard, tag format, highest sheet, options, hidden items) in the twin: the same
//! values as the header of the EWF project, and a change on either side reaches the other.

use super::{changed, snapshot};
use kxadapter::ewf::{open_twin, reread, write_back, WriteBack};
use kxewf::session::Session;
use kxkxp::file::ProjectHeader;

fn header_lines(dir: &std::path::Path) -> Vec<(String, String)> {
    let s = Session::open(dir).unwrap();
    let p = s.project().unwrap();
    ["norm", "bmk", "pages", "option", "hide"].iter().map(|k| (k.to_string(), p.header(k).unwrap_or_default().trim().to_string())).collect()
}

#[test]
fn the_twin_has_the_header_settings_of_the_ewf_project() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-header-made");
    let t = open_twin(p.path(), None).unwrap();
    let h = t.project.header().expect("the sample is a project with a header");
    let lines = header_lines(p.path());
    let get = |k: &str| lines.iter().find(|l| l.0 == k).unwrap().1.clone();
    assert_eq!((h.norm.clone(), h.tag_format.clone(), h.hide.clone()), (get("norm"), get("bmk"), get("hide")));
    assert_eq!(h.max_pages.to_string(), get("pages"));
    assert_eq!(h.options.join(" "), get("option"));
    assert!(!h.norm.is_empty() && !h.tag_format.is_empty());
    // opened again from the files
    assert_eq!(open_twin(p.path(), None).unwrap().project.header(), Some(h));
}

#[test]
fn a_changed_header_record_goes_into_the_header_of_the_main_file_and_nothing_else() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-header-back");
    let mut t = open_twin(p.path(), None).unwrap();
    let was = header_lines(p.path());
    let mut h: ProjectHeader = t.project.header().cloned().unwrap();
    h.norm = "IEC 61346".into();
    h.max_pages = 500;
    h.options = vec!["grid".into(), "snap".into()];
    assert!(t.project.set_header(Some(h)));
    let before = snapshot(p.path());
    let WriteBack::Done { saved, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved);
    assert_eq!(changed(&before, &snapshot(p.path())), vec!["main.ewm".to_string()]);
    let now = header_lines(p.path());
    let diff: Vec<&str> = now.iter().zip(&was).filter(|(a, b)| a != b).map(|(a, _)| a.0.as_str()).collect();
    assert_eq!(diff, vec!["norm", "pages", "option"]);
    assert_eq!((now[0].1.as_str(), now[2].1.as_str(), now[3].1.as_str()), ("IEC 61346", "500", "grid snap"));
    // written again: nothing more changes
    let before = snapshot(p.path());
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn a_header_changed_in_macschema_is_taken_over() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-header-read");
    let mut t = open_twin(p.path(), None).unwrap();
    t.project.folder.save().unwrap();
    drop(t);
    {
        let mut s = Session::open(p.path()).unwrap();
        let pr = s.project_mut().unwrap();
        pr.main_mut().section_mut("HEADER").unwrap().set("norm", "IEC 61346");
        pr.mark_modified();
        s.save().unwrap();
    }
    let mut t = open_twin(p.path(), None).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert!(r.left.is_empty() && r.conflicts.is_empty(), "{r:?}");
    assert_eq!(t.project.header().unwrap().norm, "IEC 61346");
    assert!(r.project_taken.iter().any(|x| x.contains("Projektkopf")), "{:?}", r.project_taken);
}
