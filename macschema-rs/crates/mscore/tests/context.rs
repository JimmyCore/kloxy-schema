//! Tests des Kontextmenüs und der Befehle aus Paket E (Typical, Umbenennen, Ordner). Arbeitet nur mit einer Kopie des
//! Beispielprojekts Schema_A3 (Blatt 12 Elektro, Blatt 24 Prinzip, dort `H12`); der Firmenordner liegt in einem Temp-Ordner.

use mscore::context::{ContextMenu, MenuItem};
use mscore::{exec, exec_arg, Workspace};
use msformat::draw::Prim;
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

/// Arbeitskopie von Schema_A3.ewf in einem frischen Ordner.
fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dir = std::env::temp_dir().join(format!("mscore-ctx-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

/// Arbeitsbereich, dessen Prinzip-Blatt 24 zur Anlage `H12` gehört; Firmenordner im Temp-Ordner (nie der echte).
fn open(tag: &str) -> Workspace {
    mscore::projdata::set_company_dir(Some(std::env::temp_dir().join(format!("mscore-ctx-firma-{}", std::process::id()))));
    let mut w = Workspace::open(&work_copy(tag));
    assert!(w.is_open(), "{:?}", w.error);
    let s = w.session.as_mut().unwrap();
    let mut ps = s.page_settings(24).expect("Blatt 24");
    ps.anl = "H12".into();
    s.set_page_settings(24, &ps);
    w.save().unwrap();
    w
}

fn count(w: &Workspace, page: i64) -> usize {
    w.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.page_bytes(page).0
}

/// Erster Punkt eines Objekts der Art `kind` (nicht gesperrt) auf dem Blatt; `single`: nicht Teil eines Geräts.
fn point_of(w: &mut Workspace, page: i64, kind: &str, single: bool) -> ([f64; 2], kxmodel::ElementId) {
    points_of(w, page, kind, single).into_iter().next().unwrap_or_else(|| panic!("kein {kind} auf Blatt {page}"))
}

/// Alle Kandidaten (Punkt auf dem Objekt, Nummer) einer Art: bei Pfaden der erste Punkt, bei Texten die Mitte.
fn points_of(w: &mut Workspace, page: i64, kind: &str, single: bool) -> Vec<([f64; 2], kxmodel::ElementId)> {
    let items = w.page_items(page);
    let ok = w.selectable(page);
    let mut out = Vec::new();
    for it in items.iter() {
        let Some(o) = it.obj else { continue };
        let doc = w.session.as_ref().unwrap().doc(page).unwrap();
        let m = w.session.as_ref().unwrap().model(page).unwrap();
        if !ok(o) || doc.obj(o).unwrap().raw_kind() != kind || (single && m.device_of(o).is_some()) {
            continue;
        }
        let p = match &it.prim {
            Prim::Path { pts, .. } if !pts.is_empty() => pts[0],
            Prim::Text { .. } => {
                let b = msproject::geom::prim_bbox(&it.prim);
                [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
            }
            _ => continue,
        };
        out.push((p, o));
    }
    out
}

/// Eine Leitung, die der Rechtsklick auch als Leitung trifft (nicht ein Gerät oder eine andere Leitung darüber).
fn wire_point(w: &mut Workspace, page: i64) -> ([f64; 2], kxmodel::ElementId) {
    for (p, o) in points_of(w, page, "Line", true) {
        // den Punkt etwas in die Leitung hinein: der Anfang liegt oft auf einem Anschluss
        let m = w.context_items(page, p, 0.5);
        if m.target == "wire" && m.selection == vec![o] {
            return (p, o);
        }
    }
    panic!("keine frei liegende Leitung auf Blatt {page}");
}

fn find<'a>(m: &'a ContextMenu, cmd: &str) -> Option<&'a MenuItem> {
    fn walk<'a>(v: &'a [MenuItem], cmd: &str) -> Option<&'a MenuItem> {
        v.iter().find_map(|i| if i.kind == "item" && i.cmd == cmd { Some(i) } else { walk(&i.items, cmd) })
    }
    walk(&m.items, cmd)
}

fn has(m: &ContextMenu, cmd: &str) -> bool {
    find(m, cmd).is_some()
}

fn cmds(m: &ContextMenu) -> Vec<String> {
    m.items.iter().filter(|i| i.kind == "item").map(|i| i.cmd.clone()).collect()
}

#[test]
fn empty_area_offers_paste_select_all_and_sheet_properties() {
    let mut w = open("empty");
    let m = w.context_items(12, [3.0, 3.0], 2.0);
    assert_eq!(m.target, "empty");
    for c in ["edit.paste", "edit.selectall", "edit.undo", "edit.redo", "sheet.props"] {
        assert!(has(&m, c), "{c} fehlt: {:?}", cmds(&m));
    }
    assert!(!find(&m, "edit.paste").unwrap().enabled, "ohne Ablage nichts einzufügen");
    assert!(!find(&m, "edit.undo").unwrap().enabled);
    assert!(!has(&m, "ui.typical"), "Typicals gehören auf Prinzip-Blätter");
    // zuoberst: Symbol an dieser Stelle suchen und setzen (Suchfenster am Zeiger)
    let sym = &m.items[0];
    assert_eq!((sym.cmd.as_str(), sym.arg.as_deref()), ("ui.symbol", Some("12,3,3")));
    assert!(sym.enabled);
    // etwas kopieren: Einfügen wird frei und meint die Stelle des Rechtsklicks
    let (p, _) = point_of(&mut w, 12, "Symb", false);
    let m = w.context_items(12, p, 2.0);
    assert_eq!(m.target, "device");
    assert!(exec(&mut w, "edit.copy").ok);
    let n0 = count(&w, 12);
    let m = w.context_items(12, [300.0, 40.0], 2.0);
    assert_eq!(m.target, "empty");
    let paste = find(&m, "edit.paste").unwrap();
    assert!(paste.enabled);
    assert_eq!(paste.arg.as_deref(), Some("seite=12;x=300;y=40"));
    let r = exec_arg(&mut w, &paste.cmd, paste.arg.as_deref());
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, 12) > n0);
    // Blatt 24 ist ein Prinzip-Blatt: Typical und Aggregat werden angeboten
    let m = w.context_items(24, [3.0, 3.0], 2.0);
    let t = find(&m, "ui.typical").expect("Typical hier einfügen");
    assert_eq!(t.arg.as_deref(), Some("24,3,3"));
    assert!(has(&m, "pr.aggregate") && has(&m, "pr.rename"));
}

#[test]
fn right_click_selects_the_device_and_keeps_a_selection_it_belongs_to() {
    let mut w = open("device");
    let (p, o) = point_of(&mut w, 12, "Symb", false);
    let m = w.context_items(12, p, 2.0);
    assert_eq!(m.target, "device");
    assert!(m.selection.contains(&o) && m.selection.len() > 1, "das ganze Gerät ist gewählt: {:?}", m.selection);
    assert_eq!(w.sel_ids(), m.selection);
    for c in ["edit.rename", "mod.swap", "dev.type", "dev.article", "mod.rotate", "mod.mirror", "edit.copy", "edit.cut", "mod.copy", "mod.delete", "mod.lock", "insert.macro.save", "ui.symsave"] {
        assert!(has(&m, c), "{c} fehlt: {:?}", cmds(&m));
    }
    assert!(m.title.starts_with('-'), "Kennzeichen als Titel: {}", m.title);
    // alles gewählt, Rechtsklick auf ein gewähltes Gerät: die Auswahl bleibt
    assert!(exec(&mut w, "edit.selectall").ok);
    let all = w.selection.len();
    let m = w.context_items(12, p, 2.0);
    assert_eq!((m.target, m.selection.len()), ("many", all));
    assert!(has(&m, "align.left") || m.items.iter().any(|i| i.kind == "sub" && i.items.iter().any(|j| j.cmd == "align.left")));
    // der Eintrag „Löschen“ ist ein Rückgängig-Schritt
    let (p2, _) = point_of(&mut w, 12, "Symb", false);
    let m = w.context_items(12, p2, 2.0);
    let n0 = count(&w, 12);
    let del = find(&m, "mod.delete").unwrap();
    assert!(exec_arg(&mut w, &del.cmd, del.arg.as_deref()).ok);
    assert!(count(&w, 12) < n0);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 12), n0);
}

#[test]
fn wire_and_text_and_point_get_their_own_entries() {
    let mut w = open("wire-text");
    // Leitung eines Elektro-Blatts: Potential, Leitungen ordnen, Löschen
    let (p, o) = wire_point(&mut w, 12);
    let m = w.context_items(12, p, 0.5);
    assert_eq!(m.target, "wire", "{:?}", cmds(&m));
    assert_eq!(m.selection, vec![o]);
    let pot = find(&m, "ui.potential").expect("Potential zeigen");
    assert!(pot.arg.as_deref().unwrap().starts_with("12,"));
    assert!(has(&m, "arr.wires") && has(&m, "mod.delete"));
    assert!(!has(&m, "pr.medium"), "Medien gibt es nur auf Prinzip-Blättern");
    // freier Text
    let (p, _) = point_of(&mut w, 12, "Text", true);
    let m = w.context_items(12, p, 2.0);
    assert_eq!(m.target, "text");
    assert!(has(&m, "edit.rename") && has(&m, "mod.delete") && has(&m, "mod.lock"));
    // Verbindungspunkt
    let (p, _) = point_of(&mut w, 12, "Point", true);
    let m = w.context_items(12, p, 0.5);
    assert_eq!(m.target, "point");
    assert!(has(&m, "mod.delete") && !has(&m, "edit.rename"));
}

#[test]
fn locked_objects_offer_to_unlock_and_the_entry_works() {
    let mut w = open("locked");
    let (p, _) = point_of(&mut w, 12, "Text", true);
    assert_eq!(w.context_items(12, p, 0.5).target, "text");
    assert!(exec(&mut w, "mod.lock").ok);
    let m = w.context_items(12, p, 0.5);
    assert_eq!(m.target, "locked", "{:?}", cmds(&m));
    assert!(m.selection.is_empty(), "ein gesperrtes Objekt lässt sich nicht wählen");
    let un = find(&m, "mod.unlock").expect("Entsperren");
    assert!(exec_arg(&mut w, &un.cmd, un.arg.as_deref()).ok);
    let m = w.context_items(12, p, 0.5);
    assert_eq!(m.target, "text");
}

#[test]
fn principle_symbol_gets_an_aggregate_and_loses_it_again_with_undo() {
    let mut w = open("principle");
    let (p, _) = point_of(&mut w, 24, "Symb", false);
    let m = w.context_items(24, p, 2.0);
    assert_eq!(m.target, "principle", "{:?}", cmds(&m));
    assert!(!m.items.iter().any(|i| i.kind == "sub" && i.label == "Aggregat zuweisen"), "noch kein Aggregat im Projekt");
    let other = find(&m, "pr.assign").expect("Andere AKS …");
    let pr = other.prompt.as_ref().expect("fragt nach der AKS");
    assert_eq!((pr.key.as_str(), pr.value.as_str()), ("aks", ""));
    // ein Aggregat im Modell (ohne Gerät): der Vorschlag steht zur Wahl
    let r = exec_arg(&mut w, "pr.aggregate", Some("typ=PU;blatt=24;spalte=1;katalog=C:/gibt/es/nicht"));
    assert!(r.ok, "{}", r.message);
    let m = w.context_items(24, p, 2.0);
    let sub = m.items.iter().find(|i| i.kind == "sub" && i.label == "Aggregat zuweisen").expect("Aggregat zuweisen");
    assert_eq!(sub.items.len(), 1, "{:?}", sub.items.iter().map(|i| &i.label).collect::<Vec<_>>());
    let pick = &sub.items[0];
    assert_eq!((pick.cmd.as_str(), pick.arg.as_deref()), ("pr.assign", Some("aks=H12.PU001")), "{}", pick.label);
    let before = bytes(&mut w, 24);
    let n0 = count(&w, 24);
    let r = exec_arg(&mut w, &pick.cmd, pick.arg.as_deref());
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, 24) > n0, "die Textgruppe steht");
    assert_eq!(w.kp.as_ref().unwrap().plant.princ_labels.iter().filter(|l| l.page == 24).count(), 1);
    // jetzt zeigt das Menü das Aggregat
    let m = w.context_items(24, p, 2.0);
    assert!(m.items.iter().any(|i| i.kind == "note" && i.label == "Aggregat H12.PU001"), "{:?}", m.items.iter().map(|i| &i.label).collect::<Vec<_>>());
    let change = find(&m, "pr.assign").expect("AKS ändern");
    assert_eq!(change.prompt.as_ref().unwrap().value, "H12.PU001");
    // andere AKS: die alte Beschriftung wird ersetzt, nicht verdoppelt
    let n1 = count(&w, 24);
    let r = exec_arg(&mut w, "pr.assign", Some("aks=H12.PU002"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().plant.princ_labels.iter().filter(|l| l.page == 24).count(), 1);
    assert!(count(&w, 24) <= n1 + 1);
    // entfernen
    let r = exec_arg(&mut w, "pr.assign", Some("aktion=entfernen"));
    assert!(r.ok, "{}", r.message);
    assert!(w.kp.as_ref().unwrap().plant.princ_labels.iter().all(|l| l.page != 24));
    let r = exec_arg(&mut w, "pr.assign", Some("aktion=entfernen"));
    assert!(!r.ok, "zweites Mal: nichts mehr da");
    // Rückgängig: alles zurück, jeder Befehl ein Schritt
    for _ in 0..3 {
        assert!(exec(&mut w, "edit.undo").ok);
    }
    assert_eq!(bytes(&mut w, 24), before, "nach drei Schritten steht das Blatt wie vor der Zuweisung");
    // eine unlesbare AKS wird abgelehnt und ändert nichts
    let r = exec_arg(&mut w, "pr.assign", Some("aks=???"));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(bytes(&mut w, 24), before);
}

#[test]
fn pipe_entries_set_medium_arrow_and_label_with_one_undo_step_each() {
    let mut w = open("pipe");
    let (p, o) = wire_point(&mut w, 24);
    let m = w.context_items(24, p, 0.5);
    assert_eq!(m.target, "wire");
    assert!(m.items.iter().any(|i| i.kind == "note" && i.label.contains("Heizung")), "das Rohr hat ein Medium: {:?}", m.items.iter().map(|i| &i.label).collect::<Vec<_>>());
    let arrows: Vec<&MenuItem> = m.items.iter().filter(|i| i.cmd == "pr.arrow").collect();
    assert_eq!(arrows.len(), 2);
    assert!(arrows[0].arg.as_deref().unwrap().starts_with(&format!("obj={o};")));
    let n0 = count(&w, 24);
    let r = exec_arg(&mut w, &arrows[0].cmd, arrows[0].arg.as_deref());
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, 24) > n0, "der Pfeil steht");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 24), n0);
    let label = find(&m, "pr.label").unwrap();
    let r = exec_arg(&mut w, &label.cmd, label.arg.as_deref());
    assert!(r.ok && count(&w, 24) > n0, "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    // Medium ändern: die Leitung wird zur gewöhnlichen
    let sub = m.items.iter().find(|i| i.kind == "sub").expect("Medium ändern");
    assert!(sub.items.len() > 2 && sub.items[0].arg.as_deref() == Some("medium=leitung"));
    let before = bytes(&mut w, 24);
    w.context_items(24, p, 0.5);
    let r = exec_arg(&mut w, "pr.medium", Some("medium=leitung"));
    assert!(r.ok, "{}", r.message);
    assert_ne!(bytes(&mut w, 24), before);
    let m = w.context_items(24, p, 0.5);
    assert!(!m.items.iter().any(|i| i.cmd == "pr.arrow"), "jetzt ohne Medium: keine Pfeile");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 24), before);
    // ein bestimmtes Medium wählen, Unbekanntes melden
    let name = &sub.items[1].arg.as_deref().unwrap()["medium=".len()..];
    w.context_items(24, p, 0.5);
    assert!(exec_arg(&mut w, "pr.medium", Some(&format!("medium={name}"))).ok);
    assert!(!exec_arg(&mut w, "pr.medium", Some("medium=Gibt es nicht")).ok);
    // Arrow auf einer gewöhnlichen Leitung geht nicht
    w.context_items(24, p, 0.5);
    assert!(exec_arg(&mut w, "pr.medium", Some("medium=leitung")).ok);
    let r = exec_arg(&mut w, "pr.arrow", Some(&format!("obj={o};x={};y={};weg=1", p[0], p[1])));
    assert!(!r.ok, "{}", r.message);
}

#[test]
fn context_commands_wait_for_an_open_ai_proposal() {
    let mut w = open("proposal");
    // ohne Vorschlag laufen sie; mit offenem Vorschlag stehen sie in der Sperrliste von `exec_arg`
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs")).unwrap();
    // die Liste von `const PROJECT_WIDE` bis zur schliessenden Klammer (über mehrere Zeilen, wie rustfmt sie umbricht)
    let start = src.find("const PROJECT_WIDE").expect("const PROJECT_WIDE");
    let blocked = &src[start..start + src[start..].find("];").expect("Ende von PROJECT_WIDE")];
    for id in ["pr.typical", "pr.rename", "pr.assign", "pr.medium", "pr.arrow", "pr.label"] {
        assert!(blocked.contains(&format!("\"{id}\"")), "{id} fehlt in PROJECT_WIDE");
        assert!(mscore::commands::implemented().contains(&id), "{id} fehlt in IMPLEMENTED");
    }
    assert!(mscore::commands::implemented().contains(&"app.settings") && mscore::commands::implemented().contains(&"proj.folders"));
    assert!(exec_arg(&mut w, "pr.assign", Some("aks=")).message.contains("Kein"));
}

// ------------------------------------------------------------------ Typical

#[test]
fn typical_is_placed_on_a_principle_sheet_as_one_undo_step() {
    let mut w = open("typical");
    w.set_view_page(24);
    let list = w.typical_list();
    assert!(list.typicals.len() >= 3 && list.is_project);
    assert_eq!(list.default_plant, "H12", "Anlage des Blatts");
    let id = list.typicals[0].id.clone();
    let before = bytes(&mut w, 24);
    let n0 = count(&w, 24);
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};anlage=H12;blatt=24;mitte=600,300")));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("eingefügt"), "{}", r.message);
    assert!(count(&w, 24) > n0 + 10);
    assert_eq!(w.selection.len(), count(&w, 24) - n0, "das Ergebnis ist gewählt");
    let tags: Vec<String> = w.kp.as_ref().unwrap().plant.aggregates.iter().map(|a| a.tag()).collect();
    assert!(!tags.is_empty() && list.typicals[0].aggregates.len() == tags.len(), "{tags:?}");
    // der Mittelpunkt lag auf dem Zeiger: das Typical sitzt dort (Rahmen der Auswahl umschliesst ihn)
    let items = w.page_items(24);
    let sel = w.sel_ids();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for it in items.iter().filter(|i| i.obj.map(|o| sel.contains(&o)).unwrap_or(false)) {
        let b = msproject::geom::prim_bbox(&it.prim);
        if b.iter().all(|v| v.is_finite()) {
            x0 = x0.min(b[0]);
            y0 = y0.min(b[1]);
            x1 = x1.max(b[2]);
            y1 = y1.max(b[3]);
        }
    }
    assert!(x0 < 600.0 && x1 > 600.0 && y0 < 300.0 && y1 > 300.0, "Rahmen {x0},{y0},{x1},{y1}");
    // ein Rückgängig-Schritt nimmt alles vom Blatt
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 24), before);
    assert!(w.flags().can_redo);
    // zweites Typical: die Nummern laufen weiter
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};anlage=H12;blatt=24;x=100;y=100")));
    assert!(r.ok, "{}", r.message);
    assert!(w.kp.as_ref().unwrap().plant.aggregates.len() >= tags.len());
}

#[test]
fn typical_refuses_wrong_sheets_and_unknown_ones() {
    let mut w = open("typical-no");
    let id = w.typical_list().typicals[0].id.clone();
    let before = bytes(&mut w, 12);
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};anlage=H12;blatt=12")));
    assert!(!r.ok && r.message.contains("Prinzip"), "{}", r.message);
    assert!(!exec_arg(&mut w, "pr.typical", Some("typ=gibtsnicht;blatt=24")).ok);
    assert!(!exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};blatt=99"))).ok);
    assert_eq!(bytes(&mut w, 12), before);
    assert!(!w.flags().can_undo, "ein abgelehntes Typical lässt keinen Schritt liegen");
}

// ------------------------------------------------------------------ Aggregat umbenennen

#[test]
fn rename_changes_model_and_titles_in_one_step_and_refuses_duplicates() {
    let mut w = open("rename");
    assert!(exec_arg(&mut w, "pr.aggregate", Some("typ=PU;blatt=24;spalte=1;katalog=C:/gibt/es/nicht")).ok);
    assert!(exec_arg(&mut w, "pr.aggregate", Some("typ=PU;blatt=24;spalte=2;katalog=C:/gibt/es/nicht")).ok);
    let info = w.rename_info();
    assert!(info.is_project && info.rows.len() == 2 && info.selected.is_some(), "{info:?}");
    let a = info.rows.iter().find(|r| r.tag == "PU001").expect("PU001");
    let b = info.rows.iter().find(|r| r.tag == "PU002").expect("PU002");
    // Vorschau: nichts ändert sich
    let before = bytes(&mut w, 24);
    let p = w.rename_preview(a.id, Some("5".into()), Some("Umwälzpumpe".into()));
    assert!(p.ok && p.new_tag == "PU005" && p.new_name == "Umwälzpumpe" && p.edits.len() == 1, "{p:?}");
    assert_eq!(bytes(&mut w, 24), before);
    // doppelt, kaputt, nichts zu tun
    let dup = w.rename_preview(a.id, Some("2".into()), None);
    assert!(!dup.ok && dup.message.contains("gibt es in dieser Anlage schon"), "{dup:?}");
    assert!(!w.rename_preview(a.id, Some("x".into()), None).ok);
    assert!(!w.rename_preview(a.id, None, None).ok);
    // umbenennen: ein Schritt
    let r = exec_arg(&mut w, "pr.rename", Some(&format!("id={};nummer=5;name=Umwälzpumpe", a.id)));
    assert!(r.ok, "{}", r.message);
    let titles: Vec<String> = w.session.as_ref().unwrap().page_functions(24).into_iter().map(|f| f.title).collect();
    assert!(titles.iter().any(|t| t.starts_with("PU005 Umwälzpumpe")), "{titles:?}");
    assert!(w.kp.as_ref().unwrap().plant.get(a.id).map(|x| x.tag() == "PU005").unwrap_or(false));
    // die alte Nummer wird nicht noch einmal vergeben
    let again = w.rename_preview(b.id, Some("1".into()), None);
    assert!(!again.ok && again.message.contains("früher vergeben"), "{again:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    let titles: Vec<String> = w.session.as_ref().unwrap().page_functions(24).into_iter().map(|f| f.title).collect();
    assert!(titles.iter().any(|t| t.starts_with("PU001")) && !titles.iter().any(|t| t.starts_with("PU005")), "{titles:?}");
    // ein abgelehnter Befehl lässt nichts liegen
    let n = w.flags().can_undo;
    assert!(!exec_arg(&mut w, "pr.rename", Some(&format!("id={};nummer=2", a.id))).ok);
    assert_eq!(w.flags().can_undo, n);
    assert!(!exec_arg(&mut w, "pr.rename", Some("nummer=3")).ok);
}

// ------------------------------------------------------------------ Ordner der Blätter

#[test]
fn folders_tree_is_kept_next_to_the_schema_and_follows_the_pages() {
    let mut w = open("folders");
    let t = w.folders_tree();
    assert!(t.available && t.roots.is_empty());
    assert_eq!(t.unsorted.len(), t.pages.len(), "ohne Ordner liegt alles ausserhalb");
    let file = msproject::folders::folders_path(w.path.as_ref().unwrap());
    assert!(!file.exists());
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=standard")).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some("aktion=standard")).ok, "nur in eine leere Liste");
    let t = w.folders_tree();
    assert_eq!(t.roots.len(), 5);
    assert!(file.exists(), "die Datei liegt neben dem Schema");
    let leistung = t.roots[0].id;
    let steuerung = t.roots[1].id;
    // Blatt ablegen, doppelt, ein unbekanntes
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={leistung};blatt=12"))).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={leistung};blatt=999"))).ok);
    let t = w.folders_tree();
    assert_eq!(t.roots[0].pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![12]);
    assert!(!t.unsorted.iter().any(|p| p.num == 12));
    // umlegen und entfernen
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_umlegen;von_ordner={leistung};id={steuerung};blatt=12"))).ok);
    let t = w.folders_tree();
    assert!(t.roots[0].pages.is_empty() && t.roots[1].pages.len() == 1);
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_weg;id={steuerung};blatt=12"))).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_weg;id={steuerung};blatt=12"))).ok);
    // intelligenter Ordner: Regel statt Blätter
    let r = exec_arg(&mut w, "proj.folders", Some("aktion=intelligent;name=Anlage H12;anl=H12"));
    assert!(r.ok, "{}", r.message);
    let t = w.folders_tree();
    let smart = t.roots.last().unwrap();
    assert!(smart.smart && smart.name == "Anlage H12" && smart.pages.iter().any(|p| p.num == 24), "{smart:?}");
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={};blatt=12", smart.id))).ok, "in intelligente Ordner legt man nichts");
    assert!(!exec_arg(&mut w, "proj.folders", Some("aktion=intelligent;name=leer")).ok, "eine Regel ohne Merkmal");
    // Unterordner, umbenennen, verschieben (nicht in sich selbst), löschen
    let sid = smart.id;
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=neu;name=Unter;eltern={leistung}"))).ok);
    let t = w.folders_tree();
    let sub = t.roots[0].children[0].id;
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=umbenennen;id={sub};name=Kabel"))).ok);
    assert!(!exec_arg(&mut w, "proj.folders", Some(&format!("aktion=verschieben;id={leistung};eltern={sub}"))).ok);
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=verschieben;id={sub};eltern={steuerung}"))).ok);
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=regel;id={sid};anl=H12;von=20;bis=30"))).ok);
    let t = w.folders_tree();
    assert_eq!(t.roots[1].children[0].name, "Kabel");
    assert_eq!(t.roots.last().unwrap().rule_text, "=H12, 20–30");
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=loeschen;id={steuerung}"))).ok);
    assert_eq!(w.folders_tree().roots.len(), 5, "der Ordner samt Unterordner ist weg, die Blätter nicht");
    assert_eq!(w.session.as_ref().unwrap().page_list().len(), 13);
    // Ordner sind kein Rückgängig-Schritt und verändern das Schema nicht
    assert!(!w.flags().can_undo && !w.flags().dirty);
    // ein neu geöffnetes Projekt liest dieselben Ordner
    let path = w.path.clone().unwrap();
    let mut w2 = Workspace::open(&path);
    assert_eq!(w2.folders_tree().roots.len(), 5);
}

#[test]
fn folder_entries_find_a_renumbered_sheet_by_its_title() {
    let mut w = open("folders-renumber");
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=neu;name=Test")).ok);
    let id = w.folders_tree().roots[0].id;
    assert!(exec_arg(&mut w, "proj.folders", Some(&format!("aktion=blatt_dazu;id={id};blatt=24"))).ok);
    // das Blatt bekommt eine neue Nummer (die Datei erinnert sich an Nummer und Titel)
    w.page_move(24, 50).expect("Blatt verschieben");
    let t = w.folders_tree();
    assert_eq!(t.roots[0].pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![50], "über den Titel wiedergefunden");
    assert_eq!(t.missing, 0);
    // ein entferntes Blatt: der Eintrag bleibt als fehlend stehen, „abgleich“ räumt auf
    w.page_remove(50).expect("Blatt entfernen");
    let t = w.folders_tree();
    assert_eq!(t.missing, 1);
    assert!(t.roots[0].pages[0].missing);
    assert!(exec_arg(&mut w, "proj.folders", Some("aktion=abgleich;fehlende=ja")).ok);
    assert!(w.folders_tree().roots[0].pages.is_empty());
}

#[test]
fn typical_tool_previews_at_the_pointer_and_places_on_click() {
    use mscore::tools::InputEv;
    let mut w = open("typical-tool");
    w.set_view_page(24);
    let id = w.typical_list().typicals[0].id.clone();
    let r = exec_arg(&mut w, "tool.typical", Some(&format!("typ={id};anlage=H12")));
    assert!(r.ok, "{}", r.message);
    let ev = |kind: &str| InputEv { kind: kind.into(), page: 24, x: 600.0, y: 300.0, tol: 3.0, shift: false, alt: false, ctrl: false };
    let n0 = count(&w, 24);
    let out = w.input(ev("move"));
    assert!(out.preview.len() > 8, "Vorschau am Zeiger: {} Stücke", out.preview.len());
    assert_eq!(count(&w, 24), n0, "die Vorschau ändert nichts");
    let out = w.input(ev("down"));
    assert!(out.committed.is_some());
    assert!(count(&w, 24) > n0 + 10, "Typical gesetzt");
    // Werkzeug bleibt aktiv, Esc beendet es
    assert!(!w.input(ev("move")).preview.is_empty());
    w.input(ev("cancel"));
    assert!(w.input(ev("move")).preview.is_empty());
    // Rückgängig: ein Schritt
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 24), n0);
    // unbekanntes Typical und Blatt ohne Prinzip
    assert!(!exec_arg(&mut w, "tool.typical", Some("typ=gibtsnicht")).ok);
}
