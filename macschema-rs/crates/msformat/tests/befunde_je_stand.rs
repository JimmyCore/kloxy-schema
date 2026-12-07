//! Befunde je Blatt-Stand (Tempo-Plan P4, `docs/tempo-plan.md`): die Verbindungsprüfung eines Blatts gilt, bis sich
//! das Blatt ändert; nach einer Änderung gleicht das Ergebnis einer frischen Sitzung. Am Beispielprojekt Mehrzweckhalle
//! Nord.

mod common;
use common::copy_dir;
use msformat::session::Session;
use std::path::{Path, PathBuf};

fn project(tag: &str) -> Option<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/befunde-{tag}-{}", std::process::id())).join("Mehrzweckhalle_Nord.ewf");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    Some(dir)
}

fn open_all(dir: &Path) -> Session {
    let mut s = Session::open(dir).unwrap();
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for n in nums {
        s.ensure_loaded(n).unwrap();
    }
    s
}

#[test]
fn a_removed_wire_changes_the_findings_like_a_fresh_check() {
    let Some(dir) = project("leitung") else { return };
    let mut s = open_all(&dir);
    let before = s.check_connections().unwrap();
    assert_eq!(before, s.check_connections().unwrap(), "ohne Änderung dieselben Befunde");

    // eine Leitung zu einem Gerät verschwindet: offene Enden und Anschlüsse
    let pot = s.potentials().unwrap();
    let (page, wire) = pot
        .graphs
        .iter()
        .filter(|(n, _)| !s.is_principle_sheet(**n))
        .flat_map(|(n, g)| g.nets.iter().filter(|net| !net.pins.is_empty()).filter_map(move |net| net.wires.first().map(|w| (*n, *w))))
        .min()
        .expect("eine Leitung an einem Gerät");
    let snap = s.snapshot();
    s.delete_objects(page, &[wire]);
    let after = s.check_connections().unwrap();
    assert_ne!(after, before, "die Änderung zeigt sich in den Befunden");

    let mut fresh = open_all(&dir);
    fresh.delete_objects(page, &[wire]);
    assert_eq!(after, fresh.check_connections().unwrap());

    s.restore(snap);
    assert_eq!(s.check_connections().unwrap(), before);
}
