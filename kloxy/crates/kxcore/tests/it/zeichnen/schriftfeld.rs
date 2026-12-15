//! Title block: hover, dialogs, editing fields in place.

use super::hilfe::*;

/// Schriftfeld: Hover über ein Feld (Projekt, Blatttitel …) zeigt es mit Namen und Wert, ein Klick öffnet die passende Angabe.
#[test]
fn title_block_fields_show_and_open_their_dialog() {
    let (mut w, _p) = open("formfields");
    let m = w.doc.model(PAGE).unwrap();
    let find = |key: &str| m.form_items.iter().find(|f| f.kind == kxmodel::FormKind::Field(key.into())).unwrap_or_else(|| panic!("{key}")).id;
    let (pro, tit) = (find("Pro_1"), find("Pge_tit_0"));
    let items = w.doc.page_items(PAGE);
    let center = |o: kxmodel::ElementId| {
        let it = items.iter().find(|it| it.obj == Some(o)).unwrap();
        let r = kxsdk::geom::prim_bbox(&it.prim);
        [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]
    };
    let targets = [(center(pro), "Projekt", "proj.data"), (center(tit), "Blatttitel", "sheet.props")];
    for (c, label, cmd) in targets {
        let out = w.input(ev("move", c[0], c[1]));
        let f = out.field.clone().unwrap_or_else(|| panic!("Feld {label} unter dem Zeiger"));
        assert_eq!(f.label, label);
        assert_eq!(f.cmd, cmd);
        assert_eq!(out.cursor, Some("link"));
        assert!(out.hover_text.as_deref().is_some_and(|t| t.contains(label)), "{:?}", out.hover_text);
        w.input(ev("down", c[0], c[1]));
        let up = w.input(ev("up", c[0], c[1]));
        // Projekt und Blatttitel lassen sich direkt am Feld ändern: der Klick öffnet dort ein Eingabefeld (sonst den Dialog)
        assert!(up.edit_field.as_ref().is_some_and(|e| e.cmd == cmd && e.editable) || up.open_cmd == Some(cmd), "Klick öffnet die Angabe");
        assert!(w.view.selection().is_empty(), "das Formular wird nicht gewählt");
    }
}

/// The title and the place of a sheet change at the field on a kloxy sheet, as the properties dialog does it.
#[test]
fn title_block_title_and_place_can_be_changed() {
    let (mut w, _p) = open("formtitle");
    let field = |w: &Workspace, key: &str| {
        let m = w.doc.model(PAGE).unwrap();
        m.form_items.iter().find(|f| f.kind == kxmodel::FormKind::Field(key.into())).and_then(|f| f.text.clone()).unwrap_or_default()
    };
    let res = kxcore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld=Pge_tit_0;wert=Neuer Titel")));
    assert!(res.ok, "{}", res.message);
    assert_eq!(field(&w, "Pge_tit_0"), "Neuer Titel");
    let res = kxcore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld=Pge_ort;wert=+Q9")));
    assert!(res.ok, "{}", res.message);
    assert_eq!(w.doc.page_props(PAGE).map(|p| p.ort), Some("Q9".to_string()));
    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    assert_ne!(w.doc.page_props(PAGE).map(|p| p.ort), Some("Q9".to_string()), "Rückgängig");
}

/// Schriftfeld direkt ändern (Formular der Mehrzweckhalle: Datum mit vierstelligem Jahr): das Datum (Erstellt am) des Blatts und ein freies Feld wie „Gepr.“ (auf allen Blättern).
#[test]
fn title_block_date_and_free_field_can_be_changed() {
    let proj = work_copy("formedit");
    // needs created date, project texts and free fields as operations of the kloxy form store (they exist only on the EWF session)
    let mut w = Workspace::open_ewf(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let field = |w: &Workspace, page: i64, key: &str| {
        let m = w.doc.model(page).unwrap();
        m.form_items.iter().filter(|f| f.kind == kxmodel::FormKind::Field(key.into())).filter_map(|f| Some((kxmodel::form::xywh(f.bbox?), f.text.clone().unwrap_or_default()))).collect::<Vec<_>>()
    };
    // Datum: Klick auf das Feld meldet es als änderbar
    let (r, _) = field(&w, PAGE, "Pge_cre_dd.MM.yyyy")[0].clone();
    let c = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
    w.input(ev("down", c[0], c[1]));
    let up = w.input(ev("up", c[0], c[1]));
    let f = up.edit_field.expect("Datum lässt sich direkt ändern");
    assert!(f.key.starts_with("Pge_cre"));
    let res = kxcore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld={};wert=01.02.2025", f.key)));
    assert!(res.ok, "{}", res.message);
    assert_eq!(field(&w, PAGE, "Pge_cre_dd.MM.yyyy")[0].1, "01.02.2025");
    assert!(!kxcore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld={};wert=gestern", f.key))).ok, "kein Datum: Fehler");
    // freies Feld (Kennung 0): alle Blätter mit diesem Feld bekommen den Wert
    let free = field(&w, PAGE, "0");
    let (fr, _) = free.iter().find(|(_, t)| t.trim().is_empty()).cloned().expect("ein leeres freies Feld (z. B. Gepr.)");
    let res = kxcore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld=0;rect={},{},{},{};wert=AW", fr[0], fr[1], fr[2], fr[3])));
    assert!(res.ok, "{}", res.message);
    for pg in [101, 102, 103] {
        assert!(field(&w, pg, "0").iter().any(|(r, t)| (r[0] - fr[0]).abs() < 0.6 && (r[1] - fr[1]).abs() < 0.6 && t == "AW"), "Blatt {pg}");
    }
    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    assert!(field(&w, PAGE, "0").iter().any(|(r, t)| (r[0] - fr[0]).abs() < 0.6 && t.trim().is_empty()), "Rückgängig");
}
