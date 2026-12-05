//! Tests der Klemmen-, Kabel- und Nummerierbefehle (Modul `terms`), nur auf einer Kopie des Beispielprojekts.

use mscore::terms;
use mscore::Workspace;
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dir = std::env::temp_dir().join(format!("mscore-terms-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn open(tag: &str) -> Workspace {
    let w = Workspace::open(&work_copy(tag));
    assert!(w.is_open(), "{:?}", w.error);
    w
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.page_bytes(n).0).collect()
}

/// Befehl ausführen: ein Rückgängig-Schritt, danach sind die Blätter wieder wie vorher.
fn check_undo_step(tag: &str, run: impl Fn(&mut Workspace) -> mscore::CommandOut) -> (Workspace, mscore::CommandOut) {
    let mut w = open(tag);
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
    (w, r)
}

#[test]
fn proj_number_is_one_undo_step_and_idempotent() {
    let (mut w, r) = check_undo_step("projnum", |w| terms::proj_number(w, None));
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
    let (mut w, r) = check_undo_step("tnum", |w| terms::term_number(w, Some("leiste=-X1;start=100;nur=ja")));
    assert!(r.message.contains("Anschlüsse neu nummeriert") && r.message.contains("X1"), "{}", r.message);
    // Kurzform, gleiche Werte noch einmal: nichts zu ändern
    let r2 = terms::term_number(&mut w, Some("X1;100"));
    assert!(r2.ok && r2.changed.is_empty(), "{}", r2.message);

    let (_, rc) = check_undo_step("cnum", |w| terms::cable_number(w, Some("kabel=-W1;start=7")));
    assert!(rc.message.contains("W1") && rc.message.contains("ab 7"), "{}", rc.message);
    let (_, ra) = check_undo_step("cnum-all", |w| terms::cable_number(w, None));
    assert!(ra.message.contains("alle"), "{}", ra.message);
}

#[test]
fn numbering_rejects_bad_input_without_a_step() {
    let mut w = open("bad");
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
    let (mut w, r) = check_undo_step("wirenum", |w| terms::cable_wirenums(w, Some("vorsatz=W;start=10")));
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
    let mut w = open("quiet");
    // das Beispielprojekt aus EWF: Klemmenplan in der Reihenfolge des Einfügens
    w.list_set_terminal_order(true).unwrap();
    for (name, f) in [("plan", terms::term_plan as fn(&mut Workspace, Option<&str>) -> mscore::CommandOut), ("breaks", terms::term_breaks), ("refresh", terms::sheet_refresh)] {
        let r = f(&mut w, None);
        assert!(r.ok, "{name}: {}", r.message);
    }
    // die Beispielanlage ist aktuell: kein Schritt entsteht
    assert!(!w.flags().can_undo);
}

#[test]
fn refresh_and_plan_repair_a_stale_project() {
    // nach dem Umnummerieren der Geräte stehen Listen und Verweise falsch: Aktualisieren zieht sie nach
    let mut w = open("stale");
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
    let mut w = open("read");
    let before = all_bytes(&mut w);
    let r = terms::cable_cable(&mut w, None);
    assert!(r.ok && r.message.contains("Kabel") && r.message.contains("Adern"), "{}", r.message);
    assert!(!terms::cable_cores(&mut w).is_empty());
    let f = terms::cable_cable(&mut w, Some("-W2"));
    assert!(f.message.starts_with("1 Kabel"), "{}", f.message);
    let none = terms::cable_cable(&mut w, Some("gibtesnicht"));
    assert!(none.ok && none.message.contains("Keine"), "{}", none.message);
    let c = terms::check_connections(&mut w, None);
    assert!(c.ok && c.message.starts_with("Verbindungen geprüft"), "{}", c.message);
    assert!(c.message.contains("Warnungen"), "{}", c.message);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
}
