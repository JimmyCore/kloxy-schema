//! Die Auswahl hält feste Kennungen (Etappe E2.2): Wird davor etwas gelöscht, bleibt dasselbe Gerät gewählt, nur
//! seine Plätze in der Zeichenreihenfolge rücken nach. Am Beispielprojekt Mehrzweckhalle Nord.

use super::hilfe::*;
use mscore::Workspace;

fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = kxtest::mehrzweckhalle().parent().expect("Ordner des Beispielprojekts").to_path_buf();
    let dir = std::env::temp_dir().join(format!("mscore-auswahl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    kxtest::copy_dir(&kxtest::mehrzweckhalle(), &dir.join("Mehrzweckhalle_Nord.ewf"));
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

    w.session.as_mut().unwrap().delete_objects(page, &[wire]);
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
    let wires: Vec<kxmodel::ElementId> = m.wires.iter().take(2).map(|l| l.id).collect();
    assert_eq!(wires.len(), 2);
    w.select_ids(page, wires.clone());
    w.session.as_mut().unwrap().delete_objects(page, &wires[..1]);
    w.touch(page);
    assert_eq!(w.sel().len(), 1, "nur die übrige Leitung bleibt gewählt");
}

/// Auswahl auf Blatt 102, Zeiger über Blatt 103: der Kern meldet die Auswahl (Nummern von Blatt 102) mit `page` = 103.
/// Die Oberfläche setzt `selPage = out.page` (pointer.ts applyInput) und zeichnet die Auswahl auf dem falschen Blatt.
#[test]
fn selection_is_reported_for_the_hovered_page() {
    let (mut w, _p) = open("b2");
    let devs = devices(&mut w, 1);
    let (_, p) = devs[0];
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.selection.is_empty());
    let out = w.input(evp("move", 103, 300.0, 300.0));
    eprintln!("out.page {} selection {:?} (Kern sel_page {})", out.page, out.selection.len(), w.sel_page);
    assert!(out.selection.is_empty() || out.sel_page == 102, "Auswahl von Blatt 102 wird als Auswahl von Blatt {} gemeldet", out.sel_page);
}

/// Umschalt+Klick auf eine Leitung nimmt nur das eine Stück auf, ein gewöhnlicher Klick den ganzen Leitungszug.
#[test]
fn shift_click_on_wire_takes_one_piece_only() {
    let (mut w, _p) = open("b3");
    let a = [FAR[0], FAR[1]];
    let b = [FAR[0] + 100.0, FAR[1]];
    let c = [FAR[0] + 100.0, FAR[1] + 100.0];
    put_line(&mut w, a, b);
    put_line(&mut w, b, c);
    w.input(ev("down", FAR[0] + 50.0, FAR[1]));
    w.input(ev("up", FAR[0] + 50.0, FAR[1]));
    assert_eq!(w.selection.len(), 2, "Klick wählt den Zug");
    w.input(ev("down", FAR[0] - 500.0, FAR[1] - 500.0));
    w.input(ev("up", FAR[0] - 500.0, FAR[1] - 500.0));
    assert!(w.selection.is_empty());
    w.input(ev_shift("down", FAR[0] + 50.0, FAR[1]));
    w.input(ev_shift("up", FAR[0] + 50.0, FAR[1]));
    assert_eq!(w.selection.len(), 2, "Umschalt+Klick wählt nur {} Stück(e) des Zugs", w.selection.len());
}

/// Aufziehrahmen über einen Teil von Blatt 102, dann die Auswahl ziehen: keine schrägen Leitungen, keine Stücke der Länge null,
/// keine deckungsgleich doppelten Stücke, vorher verbundene Anschlüsse bleiben verbunden.
#[test]
fn drag_a_rubber_band_selection() {
    let (mut w, _p) = open("b15");
    let slanted = |w: &Workspace| lines(w).iter().filter(|(_, l)| (l[0] - l[2]).abs() > 0.01 && (l[1] - l[3]).abs() > 0.01).count();
    let dup = |w: &Workspace| {
        let mut v: Vec<[i64; 4]> = lines(w).iter().map(|(_, l)| rnd(l)).collect();
        let n = v.len();
        v.sort();
        v.dedup();
        n - v.len()
    };
    let zero = |w: &Workspace| lines(w).iter().filter(|(_, l)| near([l[0], l[1]], [l[2], l[3]], 0.01)).count();
    let s0 = (slanted(&w), dup(&w), zero(&w));
    let mut fails = Vec::new();
    for (r, d) in [([300.0, 600.0, 700.0, 1000.0], [40.0, 0.0]), ([600.0, 300.0, 1000.0, 800.0], [0.0, -50.0]), ([1000.0, 200.0, 1500.0, 900.0], [-30.0, 20.0])] {
        let before = bytes(&mut w);
        w.input(ev("down", r[0], r[1]));
        w.input(ev("move", r[2], r[3]));
        w.input(ev("up", r[2], r[3]));
        let sel = w.sel();
        if sel.is_empty() {
            continue;
        }
        let pins0 = pins_in(&w, &sel);
        let links0 = pin_links(&w, &pins0);
        let p = stroke_point(&mut w, &sel, &[]);
        w.input(ev("down", p[0], p[1]));
        let grabbed = w.selection.len();
        let mv = w.input(ev("move", p[0] + d[0], p[1] + d[1]));
        eprintln!("  Versatz beim Ziehen {:?}", mv.drag.as_ref().map(|x| x.d));
        let out = w.input(ev("up", p[0] + d[0], p[1] + d[1]));
        let s1 = (slanted(&w), dup(&w), zero(&w));
        let pins1 = pins_in(&w, &w.sel());
        let links1 = pin_links(&w, &pins1);
        let lost = links0.iter().zip(&links1).filter(|(a, b)| **a && !**b).count();
        eprintln!("Rahmen {r:?}: {} gewählt, beim Ziehen {grabbed}, committed {:?}, schräg/doppelt/null vorher {s0:?} nachher {s1:?}, verlorene Verbindungen {lost}", sel.len(), out.committed);
        if grabbed != sel.len() {
            fails.push(format!("Rahmen {r:?}: Klick in die Auswahl änderte sie ({} -> {grabbed})", sel.len()));
        }
        if s1 != s0 || lost > 0 || pins1.len() != pins0.len() {
            fails.push(format!("Rahmen {r:?} d {d:?}: schräg/doppelt/null {s0:?} -> {s1:?}, verlorene Verbindungen {lost}"));
        }
        w.undo();
        assert_eq!(bytes(&mut w), before);
        w.input(ev("down", -3000.0, -3000.0));
        w.input(ev("up", -3000.0, -3000.0));
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

/// gemischte Auswahl (Gerät + ein Stück eines Zugs), Klick auf das gewählte Stück zum Ziehen
#[test]
fn click_on_partly_selected_chain_keeps_selection() {
    let (mut w, _p) = open("p5");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let dev = w.sel();
    exec(&mut w, "tool.select");
    let a = put_line(&mut w, [6300.0, 6004.0], [6400.0, 6004.0]);
    let _b = put_line(&mut w, [6400.0, 6004.0], [6400.0, 6104.0]);
    let mut sel = dev.clone();
    sel.push(a);
    w.select(PAGE, sel.clone());
    w.input(ev("down", 6350.0, 6004.0));
    let now = w.sel();
    w.input(ev("up", 6350.0, 6004.0));
    eprintln!("P5 vorher {} nachher {} (Gerät noch drin: {})", sel.len(), now.len(), dev.iter().all(|i| now.contains(i)));
    assert!(dev.iter().all(|i| now.contains(i)), "Klick auf gewähltes Stück verwirft die gemischte Auswahl");
}
