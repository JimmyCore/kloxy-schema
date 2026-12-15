//! Tests der Klemmen-, Kabel- und Nummerierbefehle (Modul `terms`), nur auf einer Kopie des Beispielprojekts.

use kxcore::terms;
use kxcore::Workspace;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("terms-{tag}"))
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.page_nums().into_iter().collect();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

/// Befehl ausführen: ein Rückgängig-Schritt, danach sind die Blätter wieder wie vorher.
fn check_undo_step(tag: &str, run: impl Fn(&mut Workspace) -> kxcore::CommandOut) -> (Workspace, kxcore::CommandOut, kxtest::Projekt) {
    check_undo_step_in(open(tag), run)
}

fn check_undo_step_in((mut w, p): (Workspace, kxtest::Projekt), run: impl Fn(&mut Workspace) -> kxcore::CommandOut) -> (Workspace, kxcore::CommandOut, kxtest::Projekt) {
    let before = all_bytes(&mut w);
    let r = run(&mut w);
    assert!(r.ok, "{}", r.message);
    assert!(!r.changed.is_empty(), "keine Änderung gemeldet: {}", r.message);
    assert!(r.flags.as_ref().unwrap().can_undo);
    let after = all_bytes(&mut w);
    assert_ne!(before, after, "{}", r.message);
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w), "ein Rückgängig-Schritt stellt alles wieder her");
    assert!(!w.flags().can_undo, "es war genau ein Schritt");
    assert!(w.redo());
    assert_eq!(after, all_bytes(&mut w));
    (w, r, p)
}

#[test]
fn proj_number_is_one_undo_step_and_idempotent() {
    // with the path rule on the tags stay as the rule has them
    let (mut w, _p) = open("projnum-rule");
    let before = all_bytes(&mut w);
    let r = terms::proj_number(&mut w, None);
    assert!(r.ok && r.changed.is_empty() && r.message.contains("Pfadregel"), "{}", r.message);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);

    // consecutive numbering: switched off the rule, the devices are numbered per letter
    let (mut w, p) = open("projnum");
    assert!(kxcore::exec_arg(&mut w, "proj.tagrule", Some("nummer")).ok);
    w.save().unwrap();
    let w = Workspace::open(p.path());
    let (mut w, r, _p) = check_undo_step_in((w, p), |w| terms::proj_number(w, None));
    assert!(r.message.contains("Kennzeichen neu nummeriert"));
    // zweiter Lauf: nichts mehr zu tun, kein zusätzlicher Rückgängig-Schritt
    let before = all_bytes(&mut w);
    let r2 = terms::proj_number(&mut w, None);
    assert!(r2.ok && r2.changed.is_empty(), "{}", r2.message);
    assert_eq!(before, all_bytes(&mut w));
    assert!(w.undo());
    assert!(!w.flags().can_undo, "der leere Lauf hat keinen Schritt hinterlassen");
}

#[test]
fn terminals_and_cables_number_by_strip() {
    let (mut w, r, _p) = check_undo_step("tnum", |w| terms::term_number(w, Some("leiste=104X2;start=200;nur=ja")));
    assert!(r.message.contains("Anschlüsse neu nummeriert") && r.message.contains("104X2"), "{}", r.message);
    // Kurzform, gleiche Werte noch einmal: nichts zu ändern
    let r2 = terms::term_number(&mut w, Some("104X2;200"));
    assert!(r2.ok && r2.changed.is_empty(), "{}", r2.message);

    let (_, rc, _p) = check_undo_step("cnum", |w| terms::cable_number(w, Some("kabel=104W2;start=7")));
    assert!(rc.message.contains("104W2") && rc.message.contains("ab 7"), "{}", rc.message);
    let (_, ra, _p) = check_undo_step("cnum-all", |w| terms::cable_number(w, Some("start=50")));
    assert!(ra.message.contains("alle"), "{}", ra.message);
}

#[test]
fn numbering_rejects_bad_input_without_a_step() {
    let (mut w, _p) = open("bad");
    let r = terms::term_number(&mut w, Some("leiste=Y9"));
    assert!(!r.ok && r.message.contains("X1"), "nennt die vorhandenen Leisten: {}", r.message);
    let r = terms::term_number(&mut w, Some("start=abc"));
    assert!(!r.ok && r.message.contains("Zahl"), "{}", r.message);
    let r = terms::cable_wirenums(&mut w, Some("start=x"));
    assert!(!r.ok, "{}", r.message);
    assert!(!w.flags().can_undo, "Fehleingaben legen keinen Schritt an");
}

#[test]
fn wire_numbers_set_and_remove() {
    let (mut w, r, _p) = check_undo_step("wirenum", |w| terms::cable_wirenums(w, Some("vorsatz=W;start=10")));
    assert!(r.message.contains("Leiternummern gesetzt"), "{}", r.message);
    // erneutes Setzen ersetzt die alten Nummern: gleiche Zahl an Texten wie nach dem ersten Mal
    let texts = |w: &mut Workspace| -> usize { all_bytes(w).iter().map(|b| b.len()).sum() };
    let first = texts(&mut w);
    let r2 = terms::cable_wirenums(&mut w, Some("vorsatz=W;start=10"));
    assert!(r2.ok, "{}", r2.message);
    assert_eq!(first, texts(&mut w), "ersetzt statt zu verdoppeln");
    // entfernen: ein Schritt, danach ist nichts mehr zu entfernen
    let r3 = terms::cable_wirenums(&mut w, Some("entfernen"));
    assert!(r3.ok && r3.message.contains("entfernt") && !r3.changed.is_empty(), "{}", r3.message);
    let r4 = terms::cable_wirenums(&mut w, Some("entfernen"));
    assert!(r4.ok && r4.changed.is_empty(), "{}", r4.message);
}

#[test]
fn plan_breaks_refresh_are_quiet_when_current() {
    let (mut w, _p) = open("quiet");
    let steps = [("plan", terms::term_plan as fn(&mut Workspace, Option<&str>) -> kxcore::CommandOut), ("breaks", terms::term_breaks), ("refresh", terms::sheet_refresh)];
    // erster Lauf: bringt Pläne und Verweise auf den Stand
    for (name, f) in steps {
        let r = f(&mut w, None);
        assert!(r.ok, "{name}: {}", r.message);
    }
    // die Anlage ist jetzt aktuell: ein zweiter Lauf ändert nichts
    let before = all_bytes(&mut w);
    for (name, f) in steps {
        let r = f(&mut w, None);
        assert!(r.ok && r.changed.is_empty(), "{name}: {}", r.message);
    }
    assert_eq!(before, all_bytes(&mut w));
}

#[test]
fn refresh_and_plan_repair_a_stale_project() {
    // nach dem Umnummerieren der Geräte stehen Listen und Verweise falsch: Aktualisieren zieht sie nach
    let (mut w, _p) = open("stale");
    assert!(terms::proj_number(&mut w, None).ok);
    let r = terms::sheet_refresh(&mut w, None);
    assert!(r.ok, "{}", r.message);
    let r = terms::term_plan(&mut w, None);
    assert!(r.ok, "{}", r.message);
    let again = terms::sheet_refresh(&mut w, None);
    assert!(again.changed.is_empty(), "Aktualisieren ist idempotent: {}", again.message);
}

#[test]
fn cable_overview_and_connection_check_are_read_only() {
    let (mut w, _p) = open("read");
    let before = all_bytes(&mut w);
    let r = terms::cable_cable(&mut w, None);
    assert!(r.ok && r.message.contains("Kabel") && r.message.contains("Adern"), "{}", r.message);
    assert!(!terms::cable_cores(&mut w).is_empty());
    let f = terms::cable_cable(&mut w, Some("104W2"));
    assert!(f.message.starts_with("1 Kabel"), "{}", f.message);
    let none = terms::cable_cable(&mut w, Some("gibtesnicht"));
    assert!(none.ok && none.message.contains("Keine"), "{}", none.message);
    let c = terms::check_connections(&mut w, None);
    assert!(c.ok && c.message.starts_with("Verbindungen geprüft"), "{}", c.message);
    assert!(c.message.contains("Warnungen"), "{}", c.message);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
}
