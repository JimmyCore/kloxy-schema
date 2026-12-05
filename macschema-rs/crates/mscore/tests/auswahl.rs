//! Die Auswahl hält feste Kennungen (Etappe E2.2): Wird davor etwas gelöscht, bleibt dasselbe Gerät gewählt, nur
//! seine Plätze in der Zeichenreihenfolge rücken nach. Am Beispielprojekt Mehrzweckhalle Nord.

use mscore::Workspace;
use std::path::Path;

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

fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("mscore-auswahl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.is_open(), "{:?}", w.error);
    w
}

#[test]
fn selection_stays_on_the_device_when_objects_before_it_are_deleted() {
    let mut w = mehrzweckhalle("loeschen");
    let page = 102;
    let m = w.session.as_ref().unwrap().model(page).expect("Blatt 102");
    // ein Gerät, vor dem eine Leitung liegt
    let (dev, wire) = m
        .devices
        .iter()
        .find_map(|d| {
            let first = d.members.iter().filter_map(|id| m.pos_of(*id)).min()?;
            let wire = m.wires.iter().filter(|l| m.pos_of(l.id).is_some_and(|p| p < first)).map(|l| l.id).next()?;
            Some((d.clone(), wire))
        })
        .expect("Gerät mit einer Leitung davor");
    let mut before: Vec<usize> = dev.members.iter().filter_map(|id| m.pos_of(*id)).collect();
    before.sort_unstable();
    w.select(page, before.clone());
    let ids = w.selection.clone();
    assert_eq!(ids.len(), before.len());
    assert_eq!(w.sel(), before);

    let slot = m.pos_of(wire).unwrap();
    w.session.as_mut().unwrap().delete_objects(page, &[slot]);
    w.touch(page);

    assert_eq!(w.selection, ids, "die Kennungen der Auswahl bleiben");
    let after = w.sel();
    assert_eq!(after, before.iter().map(|p| p - 1).collect::<Vec<_>>(), "die Plätze rücken um eins nach vorn");
    let m2 = w.session.as_ref().unwrap().model(page).unwrap();
    assert!(after.iter().all(|p| m2.at_pos(*p).is_some_and(|id| dev.members.contains(&id))), "dasselbe Gerät ist gewählt");
    assert!(!m2.has(wire));
}

#[test]
fn deleted_objects_drop_out_of_the_selection() {
    let mut w = mehrzweckhalle("weg");
    let page = 102;
    let m = w.session.as_ref().unwrap().model(page).expect("Blatt 102");
    let wires: Vec<usize> = m.wires.iter().take(2).filter_map(|l| m.pos_of(l.id)).collect();
    assert_eq!(wires.len(), 2);
    w.select(page, wires.clone());
    w.session.as_mut().unwrap().delete_objects(page, &wires[..1]);
    w.touch(page);
    assert_eq!(w.sel().len(), 1, "nur die übrige Leitung bleibt gewählt");
}
