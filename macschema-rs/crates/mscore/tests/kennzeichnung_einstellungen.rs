//! Kennzeichnung über die Projekt-Einstellungen: der Kopf `bmk` ist der Schalter der Pfadregel (`bks` = 101M2, `kbs` =
//! M1012, wie EWF ihn schreibt). Umstellen benennt sofort um, in einem Rückgängig-Schritt; zurück auf `knn`
//! lässt die Kennzeichen stehen. Muster, Index, Leisten und Kabel stellen sich im selben Dialog ein.

use mscore::{exec_arg, Workspace};
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn open(tag: &str) -> Option<Workspace> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    if !src.exists() {
        return None;
    }
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/kennz-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    Some(Workspace::open(&dst))
}

fn tags(w: &Workspace) -> Vec<String> {
    let mut v: Vec<String> = w.session.as_ref().unwrap().project().unwrap().kens().filter_map(|r| r.get_str("txt")).map(|t| t.trim().to_string()).collect();
    v.sort();
    v
}

fn header(w: &Workspace) -> String {
    w.session.as_ref().unwrap().project().unwrap().header("bmk").unwrap_or_default()
}

fn set(w: &mut Workspace, pairs: &[(&str, &str)]) -> mscore::CommandOut {
    let v: Vec<(String, String)> = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    w.project_settings_set(&v)
}

#[test]
fn header_mode_switches_the_rule() {
    let Some(mut w) = open("kopf") else { return };
    assert!(!w.tag_rule_on());
    let before = tags(&w);
    let fmt = header(&w);
    let suffix: String = fmt.split_once('_').map(|x| x.1.to_string()).unwrap_or_default();
    let r = set(&mut w, &[("kennzeichen", &format!("bks_{suffix}"))]);
    assert!(r.ok, "{}", r.message);
    assert!(w.tag_rule_on());
    assert!(tags(&w).contains(&"11M4".to_string()), "{:?}", tags(&w));
    assert!(r.message.contains("umbenannt"), "{}", r.message);
    // ein Schritt zurück: alles wie vorher, Regel aus
    assert!(w.undo());
    assert_eq!(tags(&w), before);
    assert!(!w.tag_rule_on(), "Kopf nach Rückgängig: {}", header(&w));
    assert!(w.redo());
    assert!(w.tag_rule_on());
    // Buchstabe vorne
    let r = set(&mut w, &[("kennzeichen", &format!("kbs_{suffix}"))]);
    assert!(r.ok, "{}", r.message);
    assert!(tags(&w).contains(&"M114".to_string()), "{:?}", tags(&w));
    // zurück auf fortlaufend: Kennzeichen bleiben, Regel aus
    let now = tags(&w);
    let r = set(&mut w, &[("kennzeichen", &fmt)]);
    assert!(r.ok, "{}", r.message);
    assert!(!w.tag_rule_on());
    assert_eq!(tags(&w), now);
}

#[test]
fn ribbon_switch_writes_the_header_and_options_apply() {
    let Some(mut w) = open("schalter") else { return };
    let r = exec_arg(&mut w, "proj.tagrule", Some("pfad"));
    assert!(r.ok, "{}", r.message);
    assert!(header(&w).starts_with("bks"), "{}", header(&w));
    // Kabel nach Pfad ist Standard; fortlaufend lässt sie, wie sie dann sind
    assert!(!tags(&w).contains(&"W1".to_string()), "{:?}", tags(&w));
    let r = set(&mut w, &[("index", "neu"), ("leisten", "aufteilen")]);
    assert!(r.ok, "{}", r.message);
    let s = w.project_settings();
    assert!(s.tag_reorder && s.tag_split_strips && !s.tag_cables_serial);
    assert!(w.undo());
    let s = w.project_settings();
    assert!(!s.tag_reorder && !s.tag_split_strips, "Rückgängig nimmt die Optionen mit");
    // eigenes Muster mit Buchstabe vorne stellt den Kopf auf kbs
    let r = set(&mut w, &[("muster", "{bk}{blatt}.{pfad}")]);
    assert!(r.ok, "{}", r.message);
    assert!(header(&w).starts_with("kbs"), "{}", header(&w));
    assert!(tags(&w).contains(&"M11.4".to_string()), "{:?}", tags(&w));
    let r = exec_arg(&mut w, "proj.tagrule", Some("nummer"));
    assert!(r.ok, "{}", r.message);
    assert!(header(&w).starts_with("knn") && !w.tag_rule_on(), "{}", header(&w));
    // falsche Angaben ändern nichts
    assert!(!set(&mut w, &[("index", "irgendwie")]).ok);
    assert!(!set(&mut w, &[("kennzeichen", "xyz_pre")]).ok);
}
