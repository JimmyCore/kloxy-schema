//! Tests von „Schema einschalten“ und „Bereich prüfen“ (Modul `sim`). Arbeitet nur mit einer Kopie des Beispielprojekts.

use kxcore::{exec, exec_arg, Workspace};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("sim-{tag}"))
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("sim-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

const ELEKTRO: [i64; 5] = [101, 102, 103, 104, 105];
/// Die Elektro-Blätter von Schema_A3 (für den Test, der noch dort läuft).
const ELEKTRO_A3: [i64; 5] = [10, 11, 12, 13, 15];

fn live_groups(v: &kxcore::sim::SimView) -> usize {
    v.pages.iter().flat_map(|p| p.wires.iter()).filter(|g| !g.live.is_empty()).count()
}

fn devices(w: &mut Workspace) -> Vec<kxcore::sim::SimDevice> {
    devices_on(w, &ELEKTRO)
}

fn devices_on(w: &mut Workspace, pages: &[i64]) -> Vec<kxcore::sim::SimDevice> {
    let mut v = Vec::new();
    for p in pages {
        v.extend(w.sim_devices(*p, None).unwrap());
    }
    v
}

#[test]
fn switching_on_colours_wires_by_potential() {
    let (mut w, _p) = open("colour");
    // aus: nichts zu färben
    let v = w.sim_view().unwrap();
    assert!(!v.on && v.pages.is_empty());
    assert!(!w.doc.sim_on());
    w.sim_set(true).unwrap();
    assert!(w.doc.sim_on());
    let v = w.sim_view().unwrap();
    assert!(v.on && v.stable && v.gen == w.doc.gen);
    assert!(v.pages.len() >= ELEKTRO.len(), "{} Blätter", v.pages.len());
    let live = live_groups(&v);
    assert!(live > 0, "die Steuerspannung erreicht Leitungen");
    // jede Gruppe hat eine Farbe und Objekte; tote Leitungen sind grau
    for g in v.pages.iter().flat_map(|p| p.wires.iter()) {
        assert!(g.color.starts_with('#') && g.color.len() == 7 && !g.objs.is_empty(), "{g:?}");
        if g.live.is_empty() {
            assert!(g.color == "#bebebe" || g.name.to_ascii_uppercase().contains("PE"), "{g:?}");
        }
    }
    assert!(v.pages.iter().flat_map(|p| p.wires.iter()).any(|g| g.live.iter().any(|l| l == "L1")), "L1 speist Leitungen");
    // Färben ändert nichts am Schema
    assert!(!w.info().dirty && !w.info().can_undo);
    // ausschalten
    w.sim_set(false).unwrap();
    assert!(!w.sim_view().unwrap().on);
}

#[test]
fn operating_devices_changes_the_potentials_and_reset_restores_them() {
    let (mut w, _p) = open("operate");
    w.sim_set(true).unwrap();
    let idle = w.sim_view().unwrap();
    let devs = devices(&mut w);
    println!("{} Geräte:", devs.len());
    for d in &devs {
        println!("  {} {} {} {}", d.page, d.tag, d.kind, d.state);
    }
    // die Steuersicherung -F2 auslösen: weniger Leitungen unter Spannung, Spulen fallen ab
    let f2 = devs.iter().find(|d| d.kind == "schutz" && d.tag.ends_with("F2")).expect("-F2");
    assert_eq!(f2.state, "ein");
    let r = w.sim_operate(f2.sym, f2.page, false).unwrap();
    assert!(r.handled && r.message.contains("ausgeschaltet"), "{}", r.message);
    let off = w.sim_view().unwrap();
    assert!(live_groups(&off) < live_groups(&idle), "{} → {}", live_groups(&idle), live_groups(&off));
    let after = devices(&mut w);
    assert_eq!(after.iter().find(|d| d.sym == f2.sym).unwrap().state, "aus / ausgelöst");
    assert!(after.iter().filter(|d| d.kind == "last" && d.active).count() <= devs.iter().filter(|d| d.kind == "last" && d.active).count());
    // die Geräte tragen die Farbe des Zustands (ausgelöst = Markierung am Gerät)
    assert!(off.pages.iter().flat_map(|p| p.devices.iter()).any(|m| m.color == "#d63031" && !m.objs.is_empty()), "ausgelöstes Gerät ist markiert");
    // wieder einschalten (zweiter Klick)
    let r = w.sim_operate(f2.sym, f2.page, false).unwrap();
    assert!(r.message.contains("eingeschaltet"), "{}", r.message);
    assert_eq!(live_groups(&w.sim_view().unwrap()), live_groups(&idle));
    // Ausgangszustand
    w.sim_operate(f2.sym, f2.page, false).unwrap();
    assert!(live_groups(&w.sim_view().unwrap()) < live_groups(&idle));
    let r = exec(&mut w, "sim.reset");
    assert!(r.ok);
    assert_eq!(live_groups(&w.sim_view().unwrap()), live_groups(&idle));
    assert!(!w.info().dirty && !w.info().can_undo, "Schalten ändert das Schema nicht");
}

#[test]
fn forced_contacts_and_selector_switch_and_coils() {
    let (mut w, _p) = open_a3("force");
    w.sim_set(true).unwrap();
    // Kontakt von Hand umschalten (Alt+Klick) und zurück
    let r = w.sim_operate(kxewf::devices::placement_id(80), 12, true).unwrap();
    assert!(r.handled && r.message.contains("von Hand umgeschaltet"), "{}", r.message);
    assert!(w.sim_view().unwrap().stable);
    let r = w.sim_operate(kxewf::devices::placement_id(80), 12, true).unwrap();
    assert!(r.message.contains("wieder normal"), "{}", r.message);
    // Wahlschalter S1 (Sym 77): 0 → 1 → 2 → 0
    for want in [1, 2, 0] {
        let r = w.sim_operate(kxewf::devices::placement_id(77), 12, false).unwrap();
        assert!(r.handled && r.message.contains(&format!("Stellung {want}")), "{}", r.message);
    }
    // eine Spule bedient man nicht: sie folgt dem Stromkreis
    let devs = devices_on(&mut w, &ELEKTRO_A3);
    let coil = devs.iter().find(|d| d.kind == "spule").expect("eine Spule");
    let r = w.sim_operate(coil.sym, coil.page, false).unwrap();
    assert!(r.handled && r.message.contains("folgen dem Stromkreis"), "{}", r.message);
}

#[test]
fn pointer_click_operates_a_device_or_shows_the_potential_over_all_sheets() {
    let (mut w, _p) = open("pointer");
    // ausgeschaltet: ein Klick tut nichts
    let r = w.sim_pointer(102, 100.0, 100.0, 5.0, false).unwrap();
    assert!(!r.handled);
    w.sim_set(true).unwrap();
    // eine Leitung, die über mehrere Blätter geht (die Netzschiene)
    let v = w.sim_view().unwrap();
    let rail = v.pages.iter().flat_map(|p| p.wires.iter()).filter(|g| g.live.iter().any(|l| l == "L1")).max_by_key(|g| g.objs.len()).expect("Potential L1").clone();
    let (page, obj) = v.pages.iter().find_map(|p| p.wires.iter().find(|g| g.pot == rail.pot).map(|g| (p.page, g.objs[0]))).unwrap();
    // ein Punkt auf der Leitung
    let items = w.doc.page_items(page);
    let pt = items.iter().find_map(|it| match (&it.prim, it.obj) {
        (kxewf::draw::Prim::Path { pts, .. }, Some(o)) if o == obj && pts.len() >= 2 => Some([(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0]),
        _ => None,
    });
    let pt = pt.expect("Punkt auf der Leitung");
    let r = w.sim_pointer(page, pt[0], pt[1], 2.0, false).unwrap();
    assert!(r.handled && r.message.starts_with("Potential"), "{}", r.message);
    let v2 = w.sim_view().unwrap();
    let f = v2.focus.expect("gewähltes Potential");
    assert_eq!(f.pot, rail.pot);
    assert!(f.live.iter().any(|l| l == "L1"));
    assert!(v2.pages.iter().flat_map(|p| p.wires.iter()).any(|g| g.focus && g.pot == f.pot));
    let n_pages = v2.pages.iter().filter(|p| p.wires.iter().any(|g| g.focus)).count();
    assert_eq!(n_pages, f.pages.len(), "das Potential wird auf allen Blättern hervorgehoben");
    println!("L1 liegt auf Blättern {:?}", f.pages);
    // irgendein Potential, das über mehrere Blätter läuft (Abbruchstellen): alle Blätter werden hervorgehoben
    let mut multi = None;
    for pg in &v.pages {
        for g in &pg.wires {
            if let Some(f) = w.sim_focus(pg.page, g.objs[0]).unwrap() {
                if f.pages.len() > 1 {
                    multi = Some((pg.page, g.objs[0], f));
                }
            }
        }
    }
    if let Some((pg, o, f)) = multi {
        w.sim_focus(pg, o).unwrap();
        let hl = w.sim_view().unwrap();
        let pages: Vec<i64> = hl.pages.iter().filter(|p| p.wires.iter().any(|g| g.focus && g.pot == f.pot)).map(|p| p.page).collect();
        assert_eq!(pages, f.pages, "Potential von Blatt {pg} Objekt {o}");
        println!("Potential {:?} läuft über Blätter {:?}", f.name, f.pages);
    } else {
        println!("kein Potential über mehrere Blätter im Beispiel");
    }
    w.sim_focus(page, obj).unwrap();
    // Potential an einem Punkt (ohne Wahl)
    let at = w.sim_potential_at(page, pt[0], pt[1], 2.0).unwrap().expect("Potential");
    assert_eq!(at.pot, f.pot);
    // ein Klick ins Leere hebt die Wahl auf
    let r = w.sim_pointer(page, -500.0, -500.0, 1.0, false).unwrap();
    assert!(!r.handled);
    assert!(w.sim_view().unwrap().focus.is_none());
    // ein Klick auf ein Schutzgerät schaltet es: Punkt auf einem Teil von -F2
    let devs = devices(&mut w);
    let f2 = devs.iter().find(|d| d.kind == "schutz" && d.tag.ends_with("F2")).unwrap().clone();
    let doc_obj = {
        let doc = w.doc.session.as_ref().unwrap().doc(f2.page).unwrap();
        doc.groups().into_iter().find_map(|(s, e)| {
            let id = doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym"))?;
            (kxewf::devices::placement_id(id) == f2.sym).then_some((s, e))
        })
    };
    let (s, e) = doc_obj.expect("Gruppe von -F2");
    let items = w.doc.page_items(f2.page);
    let m = w.doc.session.as_ref().unwrap().model(f2.page).unwrap();
    let p = items.iter().find_map(|it| match (&it.prim, it.obj.and_then(|o| m.pos_of(o))) {
        (kxewf::draw::Prim::Path { pts, closed: true, .. }, Some(o)) if o >= s && o <= e && pts.len() >= 3 => Some(pts[0]),
        _ => None,
    });
    if let Some(p) = p {
        let r = w.sim_pointer(f2.page, p[0], p[1], 0.5, false).unwrap();
        println!("Klick auf -F2: {}", r.message);
        assert!(r.handled);
    }
}

#[test]
fn area_of_the_selection_lists_the_devices_inside() {
    let (mut w, _p) = open("area");
    // ohne Auswahl kein Bereich
    assert!(w.sim_area_of_selection().is_none());
    w.sim_set(true).unwrap();
    let all = w.sim_devices(102, None).unwrap();
    assert!(!all.is_empty());
    // alles wählen: der Bereich deckt das Blatt ab
    w.set_view_page(102);
    assert!(exec(&mut w, "edit.selectall").ok);
    let (page, b) = w.sim_area_of_selection().expect("Bereich");
    assert_eq!(page, 102);
    assert!(b[0] < b[2] && b[1] < b[3]);
    let inside = w.sim_devices(102, Some(b)).unwrap();
    assert_eq!(inside.len(), all.len());
    // ein winziger Bereich ohne Geräte
    assert!(w.sim_devices(102, Some([-100.0, -100.0, -90.0, -90.0])).unwrap().is_empty());
    // Zeitrelais (falls vorhanden) lassen sich ablaufen lassen
    let timers = w.sim_timers().unwrap();
    for t in &timers {
        w.sim_timer_elapsed(t.sym).unwrap();
    }
}

#[test]
fn commands_toggle_the_simulation_and_the_view_follows_edits() {
    let (mut w, _p) = open("cmds");
    let r = exec(&mut w, "sim.toggle");
    assert!(r.ok && w.doc.sim_on(), "{}", r.message);
    let r = exec_arg(&mut w, "sim.toggle", Some("ein"));
    assert!(r.ok && w.doc.sim_on(), "ein bleibt ein");
    let r = exec_arg(&mut w, "sim.toggle", Some("aus"));
    assert!(r.ok && !w.doc.sim_on() && r.message.contains("ausgeschaltet"));
    exec(&mut w, "sim.toggle");
    // eine Änderung am Schema (Leitung gelöscht): die Färbung folgt dem neuen Stand
    let v0 = w.sim_view().unwrap();
    let wire = v0.pages.iter().find(|p| p.page == 102).and_then(|p| p.wires.iter().find(|g| !g.live.is_empty())).and_then(|g| g.objs.first().copied()).unwrap();
    w.select_ids(102, vec![wire]);
    assert!(exec(&mut w, "mod.delete").ok);
    let v1 = w.sim_view().unwrap();
    assert_eq!(v1.gen, w.doc.gen);
    assert!(v1.gen > v0.gen);
    assert_ne!(
        v0.pages.iter().find(|p| p.page == 102).map(|p| p.wires.iter().map(|g| g.objs.len()).sum::<usize>()),
        v1.pages.iter().find(|p| p.page == 102).map(|p| p.wires.iter().map(|g| g.objs.len()).sum::<usize>())
    );
    // rückgängig: wie vorher
    assert!(exec(&mut w, "edit.undo").ok);
    let v2 = w.sim_view().unwrap();
    assert_eq!(live_groups(&v2), live_groups(&v0));
    // ohne Schema nichts zu schalten
    let mut empty = Workspace::default();
    assert!(!exec(&mut empty, "sim.toggle").ok);
}

#[test]
fn a_closed_contact_between_a_phase_and_a_return_is_a_short_circuit_and_no_coil_pulls_in() {
    use kxewf::session::nets::Potentials;
    use kxewf::session::sim::{simulate, SimState};
    use std::collections::BTreeSet;
    let id = kxewf::devices::placement_id;
    let mut pot = Potentials::default();
    // zwei Potentiale auf Blatt 1: Netz 0 = L+, Netz 1 = 0V
    pot.of_net.insert((1, 0), 0);
    pot.of_net.insert((1, 1), 1);
    pot.names.insert(0, BTreeSet::from(["L+".to_string()]));
    pot.names.insert(1, BTreeSet::from(["0V".to_string()]));
    // Schliesser -S1 (Taster) zwischen den beiden Netzen
    pot.kinds.insert(id(10), "SKon_T".into());
    pot.sym_names.insert(id(10), "Schliesser".into());
    pot.sym_pins.insert(id(10), vec![(1, 0, "13".into()), (1, 1, "14".into())]);
    // Spule -K1 zwischen L+ und 0V
    pot.kinds.insert(id(20), "SKon_K".into());
    pot.sym_names.insert(id(20), "Spule".into());
    pot.sym_pins.insert(id(20), vec![(1, 0, "A1".into()), (1, 1, "A2".into())]);
    // Spule -K2 mit beiden Anschlüssen am selben Netz (L+)
    pot.kinds.insert(id(30), "SKon_K".into());
    pot.sym_names.insert(id(30), "Spule".into());
    pot.sym_pins.insert(id(30), vec![(1, 0, "A1".into()), (1, 0, "A2".into())]);

    // Taster offen: kein Kurzschluss, -K1 zieht an, -K2 (beide Seiten am selben Netz) nicht
    let r = simulate(&pot, &SimState::default());
    assert!(r.shorts.is_empty());
    assert!(r.energized.contains(&id(20)) && !r.energized.contains(&id(30)), "{:?}", r.energized);
    // Taster betätigt: L+ und 0V sind verbunden
    let mut st = SimState::default();
    st.actuated.insert(id(10));
    let r = simulate(&pot, &st);
    assert_eq!(r.shorts.len(), 1, "{:?}", r.shorts);
    let s = &r.shorts[0];
    assert_eq!(s.potentials, vec!["0V".to_string(), "L+".to_string()]);
    assert_eq!(s.contacts, vec![(id(10), "13".to_string(), "14".to_string())]);
    assert!(!r.energized.contains(&id(20)) && !r.energized.contains(&id(30)), "im Kurzschluss zieht keine Spule an: {:?}", r.energized);
    assert!(r.stable);
}

#[test]
fn the_simulation_view_lists_short_circuits_of_the_schema_with_wires_and_a_message() {
    let proj = work_copy_a3("short");
    let mut w = Workspace::open(proj.path());
    w.sim_set(true).unwrap();
    assert!(w.sim_view().unwrap().shorts.is_empty(), "das Beispiel ist im Ruhezustand kurzschlussfrei");
    // jedes Schaltglied einmal von Hand umschalten: wo daraus ein Kurzschluss wird, muss die Ansicht ihn zeigen
    let mut syms: Vec<(i64, kxmodel::PlacementId)> = Vec::new();
    for p in [10i64, 11, 12, 13, 15] {
        let doc = w.doc.session.as_ref().unwrap().doc(p).unwrap();
        for (a, b) in doc.groups() {
            if let Some(id) = doc.objects[a..=b].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")) {
                syms.push((p, kxewf::devices::placement_id(id)));
            }
        }
    }
    let mut found = None;
    for (p, id) in syms {
        w.sim_operate(id, p, true).unwrap();
        let v = w.sim_view().unwrap();
        if let Some(sh) = v.shorts.first() {
            found = Some(sh.clone());
            break;
        }
        w.sim_operate(id, p, true).unwrap();
    }
    if let Some(sh) = found {
        assert!(sh.potentials.len() >= 2 && sh.message.starts_with("Kurzschluss zwischen "), "{}", sh.message);
        assert!(!sh.pages.is_empty() && sh.pages.iter().all(|p| !p.objs.is_empty()));
    } else {
        eprintln!("im Beispielprojekt ergibt kein einzelnes erzwungenes Schaltglied einen Kurzschluss: nur die Rechnung ist geprüft");
    }
}
