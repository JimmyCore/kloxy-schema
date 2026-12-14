//! Kennzeichnung über die Projekt-Einstellungen: der Kopf `bmk` ist der Schalter der Pfadregel (`bks` = 101M2, `kbs` =
//! M1012, wie EWF ihn schreibt). Umstellen benennt sofort um, in einem Rückgängig-Schritt; zurück auf `knn`
//! lässt die Kennzeichen stehen. Muster, Index, Leisten und Kabel stellen sich im selben Dialog ein.

use kxcore::{exec_arg, Workspace};

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("kennz-{tag}"));
    (Workspace::open_ewf(proj.path()), proj)
}

fn tags(w: &Workspace) -> Vec<String> {
    let mut v: Vec<String> = w.doc.session.as_ref().unwrap().project().unwrap().kens().filter_map(|r| r.get_str("txt")).map(|t| t.trim().to_string()).collect();
    v.sort();
    v
}

fn header(w: &Workspace) -> String {
    w.doc.session.as_ref().unwrap().project().unwrap().header("bmk").unwrap_or_default()
}

fn set(w: &mut Workspace, pairs: &[(&str, &str)]) -> kxcore::CommandOut {
    let v: Vec<(String, String)> = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    w.project_settings_set(&v)
}

#[test]
fn header_mode_switches_the_rule() {
    let (mut w, _p) = open("kopf");
    // die Mehrzweckhalle ist nach Pfad gekennzeichnet: erst auf fortlaufend stellen und durchnummerieren
    let suffix: String = header(&w).split_once('_').map(|x| x.1.to_string()).unwrap_or_default();
    let fmt = format!("knn_{suffix}");
    assert!(set(&mut w, &[("kennzeichen", &fmt)]).ok);
    assert!(kxcore::terms::proj_number(&mut w, None).ok);
    assert!(!w.doc.tag_rule_on());
    let before = tags(&w);
    assert!(!before.contains(&"102M4".to_string()), "{before:?}");
    let r = set(&mut w, &[("kennzeichen", &format!("bks_{suffix}"))]);
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.tag_rule_on());
    assert!(tags(&w).contains(&"102M4".to_string()), "{:?}", tags(&w));
    assert!(r.message.contains("umbenannt"), "{}", r.message);
    // ein Schritt zurück: alles wie vorher, Regel aus
    assert!(w.undo());
    assert_eq!(tags(&w), before);
    assert!(!w.doc.tag_rule_on(), "Kopf nach Rückgängig: {}", header(&w));
    assert!(w.redo());
    assert!(w.doc.tag_rule_on());
    // Buchstabe vorne
    let r = set(&mut w, &[("kennzeichen", &format!("kbs_{suffix}"))]);
    assert!(r.ok, "{}", r.message);
    assert!(tags(&w).contains(&"M1024".to_string()), "{:?}", tags(&w));
    // zurück auf fortlaufend: Kennzeichen bleiben, Regel aus
    let now = tags(&w);
    let r = set(&mut w, &[("kennzeichen", &fmt)]);
    assert!(r.ok, "{}", r.message);
    assert!(!w.doc.tag_rule_on());
    assert_eq!(tags(&w), now);
}

/// Ein Klick, der Geräte setzt (Feldabgang), meldet auch, was die Pfadregel danach umbenannt hat: die Kennzeichen in der
/// Meldung des Werkzeugs sind die vor der Regel (früher blieb nur «Klemmen -X5 …» stehen, gesetzt war 102X…).
#[test]
fn a_click_reports_the_tags_after_the_path_rule() {
    let (mut w, _p) = open("klick");
    assert!(w.doc.tag_rule_on(), "die Mehrzweckhalle ist nach Pfad gekennzeichnet: {}", header(&w));
    let devs = w.doc.field_devices();
    let name = devs.first().map(|d| d.name.clone()).expect("Feldgeräte in den Bibliotheken (vendor/)");
    let paper = w.info().pages.iter().find(|p| p.num == 102).expect("Blatt 102").paper;
    assert!(exec_arg(&mut w, "tool.feeder", Some(&name)).ok);
    let (x, y) = (paper[0] + paper[2] * 0.75, paper[1] + paper[3] * 0.4);
    let ev = |kind: &str| kxcore::InputEv { kind: kind.into(), page: 102, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
    let out = w.input(ev("down"));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(out.message.contains("gesetzt") && out.message.contains("Nachgeführt") && out.message.contains("→ 102"), "{}", out.message);
}

#[test]
fn ribbon_switch_writes_the_header_and_options_apply() {
    let (mut w, _p) = open("schalter");
    let r = exec_arg(&mut w, "proj.tagrule", Some("pfad"));
    assert!(r.ok, "{}", r.message);
    assert!(header(&w).starts_with("bks"), "{}", header(&w));
    // Kabel nach Pfad ist Standard; fortlaufend lässt sie, wie sie dann sind
    assert!(!tags(&w).contains(&"W1".to_string()), "{:?}", tags(&w));
    let r = set(&mut w, &[("index", "neu"), ("leisten", "aufteilen")]);
    assert!(r.ok, "{}", r.message);
    let s = w.doc.project_settings();
    assert!(s.tag_reorder && s.tag_split_strips && !s.tag_cables_serial);
    assert!(w.undo());
    let s = w.doc.project_settings();
    assert!(!s.tag_reorder && !s.tag_split_strips, "Rückgängig nimmt die Optionen mit");
    // eigenes Muster mit Buchstabe vorne stellt den Kopf auf kbs
    let r = set(&mut w, &[("muster", "{bk}{blatt}.{pfad}")]);
    assert!(r.ok, "{}", r.message);
    assert!(header(&w).starts_with("kbs"), "{}", header(&w));
    assert!(tags(&w).contains(&"M102.4".to_string()), "{:?}", tags(&w));
    let r = exec_arg(&mut w, "proj.tagrule", Some("nummer"));
    assert!(r.ok, "{}", r.message);
    assert!(header(&w).starts_with("knn") && !w.doc.tag_rule_on(), "{}", header(&w));
    // falsche Angaben ändern nichts
    assert!(!set(&mut w, &[("index", "irgendwie")]).ok);
    assert!(!set(&mut w, &[("kennzeichen", "xyz_pre")]).ok);
}
