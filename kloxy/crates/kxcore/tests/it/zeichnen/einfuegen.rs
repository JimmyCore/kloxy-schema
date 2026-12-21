//! Tests von Einfügen und Tauschen: Netz, Paket, Makro, Datum, Symbol tauschen. Arbeitet mit einer Kopie des Beispielprojekts.

use kxcore::insert;
use kxcore::{exec, Tool, Workspace};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("insert-{tag}"))
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().order.len()
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

fn elektro_pages(w: &Workspace) -> Vec<i64> {
    w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).collect()
}

fn has_rails(w: &Workspace, page: i64) -> bool {
    w.doc.model(page).map(|m| !kxsdk::api::wiring::kits::rails_of(&m).is_empty()).unwrap_or(false)
}

/// Blatt ohne Schienen, auf dem ein Netz geht.
fn page_for_rails(w: &mut Workspace) -> i64 {
    for p in elektro_pages(w) {
        if !has_rails(w, p) {
            w.view.set_sel_page(p);
            return p;
        }
    }
    panic!("kein Blatt ohne Schienen");
}

/// Gerät mit Kennzeichen `tag` auf Blatt `page`: alle seine Teile gewählt.
fn select_device(w: &mut Workspace, page: i64, tag: &str) {
    let m = w.doc.model(page).unwrap();
    let d = m.devices.iter().find(|d| d.tag() == tag).unwrap_or_else(|| panic!("{tag} nicht auf Blatt {page}"));
    w.select_ids(page, d.members.clone());
}

#[test]
fn net_inserts_rails_with_one_undo_step_and_refuses_a_second_time() {
    let proj = work_copy("net");
    let mut w = Workspace::open(proj.path());
    let page = page_for_rails(&mut w);
    let (n0, b0) = (count(&w, page), bytes(&mut w, page));
    let r = insert::insert_net(&mut w, Some("3L + N + PE"));
    assert!(r.ok, "{}", r.message);
    assert!(r.changed.contains(&page), "das Blatt und die Nachbarblaetter melden sich: {:?}", r.changed);
    assert!(count(&w, page) > n0);
    let rails = kxsdk::api::wiring::kits::rails_of(&w.doc.model(page).unwrap());
    let names: Vec<&str> = rails.iter().map(|r| r.name.as_str()).collect();
    for n in ["L1", "L2", "L3", "N", "PE"] {
        assert!(names.contains(&n), "{n} fehlt: {names:?}");
    }
    // zweites Mal: nichts zu tun, kein zusätzlicher Rückgängig-Schritt
    let n1 = count(&w, page);
    let r2 = insert::insert_net(&mut w, Some("0"));
    assert!(!r2.ok);
    assert_eq!(count(&w, page), n1);
    // ein Schritt zurück stellt das Blatt her
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, page), b0);
    // unbekannt
    assert!(!insert::insert_net(&mut w, Some("9 V")).ok);
}

#[test]
fn own_net_roundtrip_saves_the_page_and_inserts_it_elsewhere() {
    let proj = work_copy("ownnet");
    let mut w = Workspace::open(proj.path());
    let page = page_for_rails(&mut w);
    assert!(insert::insert_net(&mut w, Some("3L + PE")).ok);
    // Auswahl leer: ganzes Blatt ohne Formular speichern
    w.view.clear_selection();
    let tmp = kxtest::Temp::new("insert-netdir");
    let dir = tmp.join("netze");
    let r = insert::save_objects(&mut w, &dir, "Testnetz", true);
    assert!(r.ok, "{}", r.message);
    let file = dir.join(format!("Testnetz.{}", kxkxp::drawing::EXTENSION));
    assert!(file.is_file());
    // dasselbe Blatt hat die Schienen schon: abgelehnt
    let r = insert::insert_net(&mut w, Some(&format!("own:{}", file.display())));
    assert!(!r.ok, "{}", r.message);
    assert!(r.message.contains("schon"), "{}", r.message);
    // ein Blatt ohne Schienen nimmt das Netz
    let other = elektro_pages(&w).into_iter().find(|p| *p != page && !has_rails(&w, *p)).expect("zweites Blatt ohne Schienen");
    w.view.set_sel_page(other);
    let n0 = count(&w, other);
    let r = insert::insert_net(&mut w, Some(&format!("own:{}", file.display())));
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, other) > n0);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, other), n0);
}

#[test]
fn kit_plan_then_apply_sets_wires_devices_terminals_as_one_step() {
    let proj = work_copy("kit");
    let mut w = Workspace::open(proj.path());
    let page = page_for_rails(&mut w);
    let (n0, b0) = (count(&w, page), bytes(&mut w, page));
    // Wahl prüft nur
    let r = insert::insert_kit(&mut w, Some("Abgang 1~"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w, page), n0);
    assert!(!insert::insert_kit(&mut w, Some("Gibtsnicht")).ok);
    // Plan ohne Schienen: sie kommen mit
    let plan = insert::kit_plan(&mut w, page, 0, 305.0).unwrap();
    assert!(plan.new_rails.is_some() && !plan.rails_preview.is_empty());
    assert_eq!(plan.syms.len(), 2);
    assert_eq!(plan.terms.len(), 3);
    assert_eq!(count(&w, page), n0);
    let r = insert::apply_kit_at(&mut w, page, [305.0, 0.0], 0);
    assert!(r.ok, "{}", r.message);
    let n1 = count(&w, page);
    assert!(n1 > n0 + 10, "{n0} -> {n1}");
    assert!(!w.view.selection().is_empty());
    assert!(!w.doc.model(page).unwrap().devices.is_empty());
    // ein Rückgängig-Schritt für alles, auch die neuen Schienen
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, page), b0);
    // sofort setzen mit Name@x, Motorabgang 3~ (3 Leiter + PE)
    let r = insert::insert_kit(&mut w, Some("Motorabgang 3~@400"));
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, page) > n0);
    // ausserhalb der Schiene: Fehler, nichts geändert
    let n2 = count(&w, page);
    let r = insert::apply_kit_at(&mut w, page, [5000.0, 0.0], 1);
    assert!(!r.ok);
    assert_eq!(count(&w, page), n2);
}

/// Ein Motor oder eine Heizung steht im Feld: das Paket setzt wie der Feldabgang ein Kabel zwischen Klemmen und
/// Verbraucher, eine Ader je Leiter (U V W PE), nummeriert 1–4, von der Klemme zum Motor. Ein Abgang hat keines.
#[test]
fn adding_a_kit_to_existing_rails_syncs_only_its_sheet() {
    let proj = work_copy("kit-scope");
    let mut w = Workspace::open(proj.path());
    let page = page_for_rails(&mut w);
    let rails = kxcore::exec_arg(&mut w, "insert.net", Some(""));
    assert!(rails.ok, "{}", rails.message);
    w.save().unwrap();
    let changed = |w: &Workspace| kxadapter::ewf::changed_sheets(w.doc.kloxy.as_ref().unwrap(), &w.doc.twin.as_ref().unwrap().link);
    assert_eq!(changed(&w), Some(vec![]));
    use crate::projekt::twin::{changed as changed_files, snapshot};
    let disk = snapshot(proj.path());
    let rails = w.doc.model(page).unwrap();
    w.doc.kloxy.as_mut().unwrap().trace_sheet_reads();
    let counts = w.doc.resource_counts();
    let placed = insert::apply_kit_at(&mut w, page, [305.0, 0.0], 0);
    let trace = w.doc.kloxy.as_mut().unwrap().take_sheet_reads();
    use kxkxp::store::SheetRead::{Batch, Graph};
    let sheet = w.doc.sheet_id(page).unwrap();
    assert_eq!(trace, [Batch(sheet), Graph(sheet)]);
    let next = w.doc.resource_counts();
    assert_eq!(next.placements - counts.placements, 1);
    assert_eq!(next.tagging - counts.tagging, 1);
    assert!(placed.ok, "{}", placed.message);
    assert_eq!(changed(&w), Some(vec![sheet]));
    let placed = w.doc.model(page).unwrap();
    assert!(w.undo());
    // Undo preserves the allocator high-water mark so deleted identifiers stay retired.
    let mut restored = (*w.doc.model(page).unwrap()).clone();
    assert!(restored.next_id.as_u32() >= rails.next_id.as_u32());
    restored.next_id = rails.next_id;
    assert!(restored == *rails);
    assert!(w.redo());
    assert!(*placed == *w.doc.model(page).unwrap());
    assert_eq!(changed(&w), Some(vec![sheet]));
    w.save().unwrap();
    assert_eq!(changed(&w), Some(vec![]));
    let sheets: Vec<_> = changed_files(&disk, &snapshot(proj.path())).into_iter().filter(|n| n.ends_with(".ewd")).collect();
    assert_eq!(sheets, [format!("{page:04}.ewd")]);
}

#[test]
fn a_motor_kit_runs_a_cable_from_the_terminals_to_the_motor() {
    let proj = work_copy("kitkabel");
    let mut w = Workspace::open(proj.path());
    let page = page_for_rails(&mut w);
    let on_page = |w: &mut Workspace| kxcore::terms::cable_cores(w).into_iter().filter(|c| c.page == page).collect::<Vec<_>>();
    let before = on_page(&mut w).len();
    let plan = insert::kit_plan(&mut w, page, 2, 400.0).unwrap();
    assert_eq!(plan.cores.len(), 4, "eine Ader je Leiter");
    assert!(plan.cores.iter().zip(&plan.terms).all(|(c, t)| c[0] == t.1[0] && c[1] < t.1[1]), "unter den Klemmen: {:?} / {:?}", plan.cores, plan.terms);
    assert!(insert::kit_plan(&mut w, page, 0, 400.0).unwrap().cores.is_empty(), "Abgang 1~ ohne Kabel");

    let r = insert::insert_kit(&mut w, Some("Motorabgang 3~@400"));
    assert!(r.ok, "{}", r.message);
    let cores = on_page(&mut w);
    let new: Vec<_> = cores.iter().filter(|c| !c.cable.is_empty()).collect();
    assert_eq!(cores.len(), before + 4, "{cores:?}");
    let cable = &new.last().unwrap().cable;
    let mut nums: Vec<&str> = new.iter().filter(|c| &c.cable == cable).map(|c| c.core.as_str()).collect();
    nums.sort_unstable();
    assert_eq!(nums, ["1", "2", "3", "4"], "Adern von {cable}");
    assert!(new.iter().filter(|c| &c.cable == cable).all(|c| c.from.contains('X') && c.to.contains('M')), "von der Klemme zum Motor: {new:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(on_page(&mut w).len(), before, "ein Rückgängig-Schritt nimmt das Kabel mit");
}

#[test]
fn kit_is_refused_on_principle_sheets() {
    let proj = work_copy("kitno");
    let mut w = Workspace::open(proj.path());
    let p = w.info().pages.iter().find(|p| p.kind == "prinzip").map(|p| p.num).unwrap();
    w.view.set_sel_page(p);
    assert!(!insert::insert_kit(&mut w, Some("Abgang 1~")).ok);
    assert!(!insert::insert_net(&mut w, None).ok);
}

#[test]
fn date_text_opens_text_tool_or_inserts_at_a_point() {
    let proj = work_copy("date");
    let mut w = Workspace::open(proj.path());
    let page = elektro_pages(&w)[0];
    w.view.set_sel_page(page);
    let d = insert::date_text(&w, page);
    assert!(!d.is_empty() && d.contains('.'), "{d}");
    let r = insert::insert_date(&mut w, None);
    assert!(r.ok && r.message.contains(&d), "{}", r.message);
    assert_eq!(w.tool(), Tool::Text);
    exec(&mut w, "tool.select");
    let (n0, b0) = (count(&w, page), bytes(&mut w, page));
    let r = insert::insert_date(&mut w, Some("200,300"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w, page), n0 + 1);
    let m = w.doc.model(page).unwrap();
    let text = |id| match m.what(id) {
        kxmodel::What::Text(i) => Some(m.texts[*i].text.clone()),
        _ => None,
    };
    assert_eq!(text(w.sel_ids()[0]).as_deref(), Some(d.as_str()));
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, page), b0);
    assert!(!insert::insert_date(&mut w, Some("abc")).ok);
}

#[test]
fn macro_save_and_insert_gives_new_tags_with_one_undo_step() {
    let proj = work_copy("macro");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 102, "-102M2");
    let tmp = kxtest::Temp::new("insert-macros");
    let dir = tmp.join("makros");
    let r = insert::save_objects(&mut w, &dir, "Motor", false);
    assert!(r.ok, "{}", r.message);
    let file = dir.join(format!("Motor.{}", kxkxp::drawing::EXTENSION));
    assert!(file.is_file());
    assert_eq!(insert::ewd_files(&dir), vec![file.clone()]);
    // ohne Auswahl wird nichts gespeichert
    w.view.clear_selection();
    assert!(!insert::save_objects(&mut w, &dir, "Leer", false).ok);
    let (n0, b0) = (count(&w, 102), bytes(&mut w, 102));
    w.view.set_sel_page(102);
    let r = insert::insert_macro(&mut w, Some(&format!("{}@600,200", file.display())));
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, 102) > n0);
    let tags: Vec<String> = w.doc.model(102).unwrap().devices.iter().map(|d| d.tag()).collect();
    let m1 = tags.iter().filter(|t| t.as_str() == "-102M2").count();
    assert_eq!(m1, 1, "das Original behält sein Kennzeichen, die Kopie bekommt ein neues: {tags:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), b0);
    assert!(!insert::insert_macro(&mut w, Some("GibtEsNicht")).ok);
    assert!(!insert::insert_macro(&mut w, None).ok);
}

#[test]
fn swap_replaces_the_device_keeping_tag_with_one_undo_step() {
    let proj = work_copy("swap");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 102, "-102M2");
    let (n0, b0) = (count(&w, 102), bytes(&mut w, 102));
    let cands = insert::swap_candidates(&mut w, "", false, 80);
    assert!(cands.len() >= 2, "{cands:?}");
    let old = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102M2").map(|d| d.symbol_name.clone()).unwrap_or_default();
    let other = cands.iter().find(|c| c.id != "ETM017" && c.id != old).unwrap();
    let r = insert::swap(&mut w, Some(&other.id));
    assert!(r.ok, "{}", r.message);
    let m = w.doc.model(102).unwrap();
    let tags: Vec<String> = m.devices.iter().filter(|d| d.members.iter().any(|i| w.sel_ids().contains(i))).map(|d| d.tag()).collect();
    assert_eq!(tags, vec!["-102M2".to_string()]);
    assert_ne!(bytes(&mut w, 102), b0);
    let _ = n0;
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), b0);
}

#[test]
fn swap_reports_problems_without_changing_anything() {
    let proj = work_copy("swapno");
    let mut w = Workspace::open(proj.path());
    // nichts gewählt
    assert!(!insert::swap(&mut w, Some("ETM017")).ok);
    select_device(&mut w, 102, "-102M2");
    let b0 = bytes(&mut w, 102);
    assert!(!insert::swap(&mut w, None).ok);
    assert!(!insert::swap(&mut w, Some("GIBTSNICHT")).ok);
    // andere Gruppe (Schütz statt Motor): abgelehnt, Zustand und Rückgängig unverändert
    let contactor = w.doc.book.search("schütz -11", false, 3).first().expect("Schütz").id.clone();
    let can_undo_before = w.flags().can_undo;
    let r = insert::swap(&mut w, Some(&contactor));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(bytes(&mut w, 102), b0);
    assert_eq!(w.flags().can_undo, can_undo_before);
    // mehrere Geräte gewählt
    let (m, locked) = (w.doc.model(102).unwrap(), w.doc.locked_set(102));
    w.select_ids(102, m.order.iter().copied().filter(|id| !locked.contains(id)));
    assert!(!insert::swap(&mut w, Some(&contactor)).ok);
}

#[test]
fn kit_tool_previews_under_the_pointer_places_on_click_and_esc_ends_it() {
    use kxcore::{InputEv, Tool};
    let proj = work_copy("kittool");
    let mut w = Workspace::open(proj.path());
    let page = page_for_rails(&mut w);
    w.view.set_sel_page(page);
    let (n0, b0) = (count(&w, page), bytes(&mut w, page));
    let r = kxcore::exec_arg(&mut w, "insert.kit", Some("Abgang 1~"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.tool(), Tool::Kit);
    let ev = |kind: &str, x: f64| InputEv { kind: kind.into(), page, x, y: 300.0, tol: 3.0, shift: false, alt: false, ctrl: false };
    let out = w.input(ev("move", 305.0));
    assert!(!out.preview.is_empty() || out.hint.is_some(), "Vorschau oder Grund fehlt");
    let out = w.input(ev("down", 305.0));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w, page) > n0);
    assert_eq!(w.tool(), Tool::Kit, "Werkzeug bleibt aktiv");
    w.input(ev("cancel", 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, page), b0);
}

/// Ein Netz führt nur nach rechts weiter, wenn ein späteres Blatt es hat; sonst hätte die Unterbrechungsstelle kein
/// Gegenstück (in der Messlatte meldete die Prüfung sie, und der Agent räumte sie von Hand weg; im Alltag meldete jedes
/// neue Leistungsblatt fünf Befunde). Bekommt ein späteres Blatt das Netz, führt das frühere nachträglich weiter.
#[test]
fn a_net_leads_onward_only_to_a_later_sheet_with_that_net() {
    let _p = kxtest::Projekt::mehrzweckhalle("insert-last");
    let mut w = Workspace::open(_p.path());
    let breaks = |w: &Workspace, page: i64| w.doc.model(page).unwrap().devices.iter().filter(|d| d.class == kxmodel::Class::Break).count();
    let lone = |w: &mut Workspace, pages: &[i64]| -> Vec<String> {
        w.doc.connection_findings().unwrap().into_iter().filter(|f| pages.contains(&f.page) && f.text.contains("ohne Gegenstück")).map(|f| format!("{}: {}", f.page, f.text)).collect()
    };
    let pages = elektro_pages(&w);
    let last = *pages.last().unwrap();
    let before = pages.iter().rev().copied().find(|p| *p != last && !has_rails(&w, *p) && breaks(&w, *p) == 0).expect("ein Blatt ohne Schienen vor dem letzten");
    assert!(!has_rails(&w, last), "das letzte Blatt des Beispiels ist leer");
    // zuerst das frühere Blatt: kein späteres hat 24 V, also nur die Stellen nach links
    w.view.set_sel_page(before);
    let r = insert::insert_net(&mut w, Some("24 V DC (L+ / M)"));
    assert!(r.ok && r.message.contains("ohne Weiterführung"), "{}", r.message);
    assert_eq!(breaks(&w, before), 2, "L+ und M nur vom Blatt davor");
    assert_eq!(lone(&mut w, &[before]), Vec::<String>::new());
    // dann das letzte: es nimmt die Stellen nach links, das frühere führt jetzt nach rechts weiter
    w.view.set_sel_page(last);
    let r = insert::insert_net(&mut w, Some("24 V DC (L+ / M)"));
    assert!(r.ok && r.message.contains("ohne Weiterführung"), "{}", r.message);
    assert_eq!((breaks(&w, before), breaks(&w, last)), (4, 2), "das frühere Blatt nach beiden Seiten, das letzte nach links");
    assert_eq!(lone(&mut w, &[before, last]), Vec::<String>::new());
    // die Schienen des letzten enden rechts frei: das meldet die Verbindungsprüfung nicht
    let found: Vec<String> = w.doc.connection_findings().unwrap().into_iter().filter(|f| f.page == last).map(|f| f.text).collect();
    assert!(found.is_empty(), "{found:?}");
    // ein Rückgängig nimmt beides zurück, auch die nachträgliche Stelle auf dem früheren Blatt
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!((breaks(&w, before), breaks(&w, last)), (2, 0));
    // jetzt mit einem späteren Blatt, das das Netz schon hat: Verweise nach beiden Seiten
    assert!(exec(&mut w, "edit.undo").ok);
    w.view.set_sel_page(last);
    assert!(insert::insert_net(&mut w, Some("24 V DC (L+ / M)")).ok);
    w.view.set_sel_page(before);
    let r = insert::insert_net(&mut w, Some("24 V DC (L+ / M)"));
    assert!(r.ok && r.message.contains("Nachbarblätter"), "{}", r.message);
    assert_eq!(breaks(&w, before), 4, "L+ und M nach beiden Seiten");
    assert_eq!(lone(&mut w, &[before, last]), Vec::<String>::new());
}
