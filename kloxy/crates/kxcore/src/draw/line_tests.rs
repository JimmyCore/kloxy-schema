//! Tests des Leitungswerkzeugs: die Marken der Vorschau sind genau das, was der Klick tut (Verbindungspunkte,
//! Ende am Anschluss, Kreuzungen), Rückschritt, Doppelklick, Fortsetzen mit dem Stil der bestehenden Leitung und der Hover.

use super::linetool::LineMark;
use super::tools::{InputEv, InputOut, Tool};
use crate::commands::exec;
use crate::workspace::Workspace;
use kxewf::draw::P;

const PAGE: i64 = 12;

fn open_a3() -> Workspace {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let mut w = Workspace::open(&p);
    super::big_test_page(&mut w, PAGE);
    w
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Werkzeug „Leitung“ ohne Raster (die Punkte stehen genau dort, wo der Test sie setzt).
fn line_tool_a3() -> Workspace {
    let mut w = open_a3();
    w.set_grid_snap(false);
    w.set_track(false);
    assert!(exec(&mut w, "tool.line").ok);
    assert_eq!(w.tool(), Tool::Line);
    w
}

fn style(size: &str) -> kxewf::style::Style {
    let mut st = kxewf::session::default_line_style();
    st.set(kxewf::style::Attr::Lsize, size);
    st
}

fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    put_styled(w, a, b, &kxewf::session::default_line_style())
}

fn put_styled(w: &mut Workspace, a: P, b: P, st: &kxewf::style::Style) -> usize {
    w.doc.session.as_mut().unwrap().add_line(PAGE, a, b, st).expect("Leitung");
    w.doc.touch(PAGE);
    count(w) - 1
}

fn count(w: &Workspace) -> usize {
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len()
}

/// Verbindungspunkte (`Point`) ab Objekt `from`.
fn dots_since(w: &Workspace, from: usize) -> Vec<P> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let mut v: Vec<P> = doc.objects[from..].iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt")).map(|p| [p[0], p[1]]).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

fn marks_of(out: &InputOut, kind: &str) -> Vec<P> {
    let mut v: Vec<P> = out.line_marks.iter().filter(|m| m.kind == kind).map(|m| m.p).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

fn down(w: &mut Workspace, x: f64, y: f64) -> InputOut {
    w.input(ev("down", x, y))
}

/// Ein Abzweig, der auf der Mitte einer Leitung endet: die Vorschau zeigt den Verbindungspunkt, der Klick setzt genau den.
#[test]
fn preview_dot_equals_the_click_on_a_branch() {
    let mut w = line_tool_a3();
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6100.0]);
    down(&mut w, 6000.0, 6050.0);
    let out = w.input(ev("move", 6100.0, 6050.0));
    assert_eq!(out.snap, Some([6100.0, 6050.0]));
    assert_eq!(marks_of(&out, "dot"), vec![[6100.0, 6050.0]], "{:?}", out.line_marks);
    assert_eq!(marks_of(&out, "start"), vec![[6000.0, 6050.0]], "der Anfang der Leitung ist ein Ring");
    assert!(marks_of(&out, "cross").is_empty() && marks_of(&out, "end").is_empty());
    let n = count(&w);
    let out = down(&mut w, 6100.0, 6050.0);
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(dots_since(&w, n), vec![[6100.0, 6050.0]], "der Klick setzt genau den Punkt der Vorschau");
}

/// Ein Weg mit Knick, dessen Ecke und Ende auf einer Leitung liegen: beide Punkte stehen in der Vorschau und danach in der Datei.
#[test]
fn preview_of_an_elbow_matches_the_click() {
    let mut w = line_tool_a3();
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6200.0]);
    down(&mut w, 6000.0, 6050.0);
    let out = w.input(ev("move", 6100.0, 6150.0));
    let dots = marks_of(&out, "dot");
    assert!(!dots.is_empty(), "{:?}", out.line_marks);
    let n = count(&w);
    let out = down(&mut w, 6100.0, 6150.0);
    assert!(out.committed.is_some());
    assert_eq!(dots_since(&w, n), dots, "Vorschau == Ergebnis");
}

/// Die Leitung endet an einem Geräteanschluss: Ring „endet hier“ in der Vorschau; der Klick beendet die Leitung.
#[test]
fn end_at_a_pin_shows_a_ring_and_the_click_ends_the_wire() {
    let mut w = line_tool_a3();
    let ix = w.snap_index(PAGE).unwrap();
    // ein Anschluss mit freiem Raum links davon
    let pin = ix
        .pts
        .iter()
        .filter(|c| c.pin)
        .map(|c| c.p)
        .find(|p| {
            let s = [p[0] - 60.0, p[1]];
            !ix.any_within(s, 25.0) && ix.on_line(s, 25.0, None, &[]).is_none() && ix.on_line([p[0] - 30.0, p[1]], 12.0, None, &[]).is_none()
        })
        .expect("Anschluss mit freiem Raum");
    drop(ix);
    let start = [pin[0] - 60.0, pin[1]];
    down(&mut w, start[0], start[1]);
    let out = w.input(ev("move", pin[0] + 0.4, pin[1] - 0.3));
    assert_eq!(out.snap, Some(pin));
    assert_eq!(out.snap_kind, Some(crate::draw::snap::SnapKind::Pin));
    assert_eq!(marks_of(&out, "end"), vec![pin], "{:?}", out.line_marks);
    let out = down(&mut w, pin[0] + 0.4, pin[1] - 0.3);
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(w.tool.line_from.is_none(), "Ende am Anschluss beendet die Leitung");
    assert!(out.line_marks.is_empty(), "keine Leitung mehr, kein Ring");
}

/// Kreuzt die neue Leitung eine andere ohne Verbindung, steht dort die Kreuzungsmarke; nach dem Klick sind beide nicht verbunden.
#[test]
fn a_crossing_is_marked_and_stays_unconnected() {
    let mut w = line_tool_a3();
    let a = put_line(&mut w, [6000.0, 6050.0], [6100.0, 6050.0]);
    down(&mut w, 6050.0, 6000.0);
    let out = w.input(ev("move", 6050.0, 6100.0));
    assert_eq!(marks_of(&out, "cross"), vec![[6050.0, 6050.0]], "{:?}", out.line_marks);
    assert!(marks_of(&out, "dot").is_empty(), "eine Kreuzung bekommt keinen Verbindungspunkt");
    let n = count(&w);
    assert!(down(&mut w, 6050.0, 6100.0).committed.is_some());
    assert!(dots_since(&w, n).is_empty());
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let g = kxewf::session::nets::page_graph(doc);
    let id = |i: usize| kxmodel::ElementId::from_u32(doc.ids()[i]);
    assert_ne!(g.net_of_obj.get(&id(a)), g.net_of_obj.get(&id(n)), "die Leitungen sind nicht verbunden");
}

/// Rückschritt: ein Stück, mehrere, bis zum Startpunkt; jedes Mal vom vorherigen Punkt weiter. Mit getippter Länge löscht Backspace nur die Ziffer.
#[test]
fn backspace_takes_back_the_last_piece() {
    let mut w = line_tool_a3();
    let n0 = count(&w);
    let a = [6000.0, 6400.0];
    let pts = [a, [6050.0, 6400.0], [6100.0, 6400.0], [6100.0, 6450.0]];
    for p in pts {
        assert!(down(&mut w, p[0], p[1]).message.len() < 200);
    }
    assert_eq!(count(&w), n0 + 3);
    assert_eq!(w.tool.line_trail.len(), 3);
    // Rückschritt 1: das Stück C–D geht, die Leitung läuft von C weiter
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(count(&w), n0 + 2);
    assert_eq!(w.tool.line_from, Some((PAGE, pts[2])));
    assert_eq!(out.snap, Some(pts[2]));
    assert_eq!(marks_of(&out, "start"), vec![a], "der Ring steht weiter am Anfang");
    // weiterzeichnen nach dem Rückschritt: ein anderes Stück von C aus
    assert!(down(&mut w, 6100.0, 6350.0).committed.is_some());
    assert_eq!(count(&w), n0 + 3);
    // zurück, bis nichts mehr da ist
    for _ in 0..3 {
        assert!(w.input(ev("digit", 11.0, 0.0)).committed.is_some());
    }
    assert_eq!(count(&w), n0);
    assert_eq!(w.tool.line_from, Some((PAGE, a)), "alle Stücke weg, der Startpunkt steht noch");
    // noch einmal: der Startpunkt fällt weg
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_none());
    assert!(w.tool.line_from.is_none());
    assert_eq!(count(&w), n0);
}

/// Backspace hat zwei Bedeutungen: mit getippter Länge löscht es eine Ziffer, ohne nimmt es das Stück zurück.
#[test]
fn backspace_with_a_typed_length_only_deletes_the_digit() {
    let mut w = line_tool_a3();
    let n0 = count(&w);
    down(&mut w, 6000.0, 6500.0);
    down(&mut w, 6050.0, 6500.0);
    assert_eq!(count(&w), n0 + 1);
    w.input(ev("digit", 5.0, 0.0));
    assert_eq!(w.tool.line_len, "5");
    // die Ziffer geht, das Stück bleibt
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_none());
    assert_eq!(w.tool.line_len, "");
    assert_eq!(count(&w), n0 + 1);
    // jetzt ohne Ziffer: das Stück geht
    assert!(w.input(ev("digit", 11.0, 0.0)).committed.is_some());
    assert_eq!(count(&w), n0);
}

/// Rückschritt ist ein Rückgängig-Schritt: danach geht Wiederholen (Strg+Y) und Rückgängig (Strg+Z) gilt für das davor.
#[test]
fn back_is_one_undo_step_and_redo_brings_the_piece_back() {
    let mut w = line_tool_a3();
    let n0 = count(&w);
    down(&mut w, 6000.0, 6600.0);
    down(&mut w, 6050.0, 6600.0);
    down(&mut w, 6100.0, 6600.0);
    assert_eq!(count(&w), n0 + 2);
    w.input(ev("digit", 11.0, 0.0));
    assert_eq!(count(&w), n0 + 1);
    assert!(w.redo(), "das zurückgenommene Stück kommt mit Wiederholen zurück");
    assert_eq!(count(&w), n0 + 2);
    assert!(w.undo());
    assert!(w.undo());
    assert_eq!(count(&w), n0);
}

/// Hat sich zwischendurch etwas anderes geändert (Rückgängig von aussen), nimmt der Rückschritt kein falsches Stück zurück.
#[test]
fn back_does_not_take_back_a_foreign_step() {
    let mut w = line_tool_a3();
    let n0 = count(&w);
    down(&mut w, 6000.0, 6700.0);
    down(&mut w, 6050.0, 6700.0);
    assert!(w.undo(), "Rückgängig von aussen (Strg+Z)");
    assert_eq!(count(&w), n0);
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_none(), "kein weiteres Rückgängig");
    assert_eq!(count(&w), n0);
    assert!(w.tool.line_from.is_none());
}

/// Doppelklick beendet die Leitung, ohne einen zusätzlichen Punkt zu setzen.
#[test]
fn double_click_ends_the_wire_without_an_extra_point() {
    let mut w = line_tool_a3();
    let n0 = count(&w);
    down(&mut w, 6000.0, 6800.0);
    down(&mut w, 6050.0, 6800.0);
    // zweiter Klick des Doppelklicks: gleicher Ort, nichts passiert
    let out = down(&mut w, 6050.0, 6800.0);
    assert!(out.committed.is_none());
    assert_eq!(count(&w), n0 + 1);
    let out = w.input(ev("double", 6050.0, 6800.0));
    assert!(w.tool.line_from.is_none(), "{}", out.message);
    assert_eq!(count(&w), n0 + 1);
    assert!(out.line_marks.is_empty());
    // Esc dagegen verwirft nichts, was schon gesetzt ist
    down(&mut w, 6000.0, 6900.0);
    down(&mut w, 6050.0, 6900.0);
    w.input(ev("cancel", 0.0, 0.0));
    assert_eq!(count(&w), n0 + 2);
}

/// Fortsetzen am Ende einer Leitung hat deren Stil (hier dicker), ein Anfang im freien Raum den Standardstil.
#[test]
fn continuing_a_wire_takes_its_style() {
    let mut w = line_tool_a3();
    let thick = put_styled(&mut w, [6000.0, 7000.0], [6100.0, 7000.0], &style("2"));
    assert!((w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects[thick].style.lsize() - 2.0).abs() < 1e-9);
    let n = count(&w);
    // am Ende beginnen und weiterzeichnen (auch mit Länge getippt)
    let out = down(&mut w, 6100.0, 7000.0);
    assert_eq!(out.snap_kind, Some(crate::draw::snap::SnapKind::End));
    assert_eq!(marks_of(&out, "start"), vec![[6100.0, 7000.0]], "der Anfang der Fortsetzung ist ein Ring");
    assert!(down(&mut w, 6100.0, 7050.0).committed.is_some());
    assert!(down(&mut w, 6150.0, 7050.0).committed.is_some());
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    for i in n..doc.objects.len() {
        if doc.objects[i].raw_kind() == "Line" {
            assert!((doc.objects[i].style.lsize() - 2.0).abs() < 1e-9, "Stück {i} hat den Stil der Leitung");
        }
    }
    w.input(ev("cancel", 0.0, 0.0));
    // ein Anfang im freien Raum: Standardstil
    let n = count(&w);
    down(&mut w, 6000.0, 7200.0);
    assert!(down(&mut w, 6050.0, 7200.0).committed.is_some());
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    assert!((doc.objects[n].style.lsize() - 1.0).abs() < 1e-9);
    // auch ein Abzweig aus der Mitte einer dicken Leitung übernimmt den Stil
    w.input(ev("cancel", 0.0, 0.0));
    let n = count(&w);
    down(&mut w, 6050.0, 7000.0);
    assert!(down(&mut w, 6050.0, 7080.0).committed.is_some());
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let branch = (n..doc.objects.len()).find(|i| doc.objects[*i].raw_kind() == "Line").unwrap();
    assert!((doc.objects[branch].style.lsize() - 2.0).abs() < 1e-9);
}

/// Hover auf einer Leitung: beide Enden als Marke, offen oder verbunden; Auskunft „Leitung, Länge“.
#[test]
fn hover_on_a_wire_marks_its_ends() {
    let mut w = open_a3();
    let a = put_line(&mut w, [6000.0, 7500.0], [6100.0, 7500.0]);
    // eine zweite Leitung beginnt am rechten Ende der ersten: dieses Ende ist verbunden
    put_line(&mut w, [6100.0, 7500.0], [6100.0, 7600.0]);
    let (marks, text) = w.hover_info(PAGE, &[w.doc.id_at(PAGE, a)]);
    assert_eq!(marks.len(), 2, "{marks:?}");
    assert!(marks.contains(&LineMark { p: [6000.0, 7500.0], kind: "end_open" }), "{marks:?}");
    assert!(marks.contains(&LineMark { p: [6100.0, 7500.0], kind: "end_joined" }), "{marks:?}");
    let text = text.expect("Auskunft");
    assert!(text.starts_with("Leitung, 100 pt") && text.contains("offenes Ende"), "{text}");
    // über das Auswahl-Werkzeug: der Hover zeigt, was ein Klick packt, den ganzen Zug (beide Stücke); Marken an seinen Enden
    assert!(exec(&mut w, "tool.select").ok);
    let out = w.input(ev("move", 6050.0, 7500.0));
    let mut hv = out.hover.clone();
    hv.sort();
    assert_eq!(hv, vec![w.doc.id_at(PAGE, a), w.doc.id_at(PAGE, a + 1)]);
    assert_eq!(out.hover_marks.len(), 2, "{:?}", out.hover_marks);
    assert!(out.hover_marks.contains(&LineMark { p: [6100.0, 7600.0], kind: "end_open" }), "{:?}", out.hover_marks);
    assert!(out.hover_text.as_deref().is_some_and(|t| t.starts_with("Leitung, 200 pt")), "{:?}", out.hover_text);
    // daneben: nichts
    let out = w.input(ev("move", 6050.0, 7540.0));
    assert!(out.hover.is_empty() && out.hover_marks.is_empty() && out.hover_text.is_none());
}

/// Hover auf einem Gerät: seine Anschlüsse als Marken (belegt oder offen) wie die Anschlusspunkte des Blatts, dazu Kennzeichen und Zähler.
#[test]
fn hover_on_a_device_marks_its_pins() {
    let w = open_a3();
    let s = w.doc.session.as_ref().unwrap();
    let doc = s.doc(PAGE).unwrap();
    let pin_marks = w.doc.pin_marks(PAGE);
    let mut checked = 0;
    for (i, o) in doc.objects.iter().enumerate() {
        if o.raw_kind() != "sAns" || o.raw_int("sym").is_none_or(|v| v <= 0) {
            continue;
        }
        let ids = s.expand_groups(PAGE, &[w.doc.id_at(PAGE, i)]);
        let (marks, text) = w.hover_info(PAGE, &ids);
        let n_pins = ids.iter().filter(|j| doc.obj(**j).unwrap().raw_kind() == "sAns").count();
        assert_eq!(marks.len(), n_pins);
        let text = text.expect("Auskunft");
        assert!(text.contains(&format!("von {n_pins} Anschlüssen belegt")), "{text}");
        // dieselbe Auskunft wie die Anschlusspunkte des Blatts (offen = orange, belegt = grün)
        for m in &marks {
            let want = pin_marks.iter().filter(|(p, _)| (p[0] - m.p[0]).abs() < 0.05 && (p[1] - m.p[1]).abs() < 0.05).any(|(_, c)| *c);
            assert_eq!(m.kind == "pin_joined", want, "Anschluss {:?} in {text}", m.p);
        }
        checked += 1;
        if checked >= 25 {
            break;
        }
    }
    assert!(checked >= 10, "zu wenige Geräte geprüft: {checked}");
}

/// Rückschritt nach einem Abzweig nimmt auch den Verbindungspunkt zurück (ein Rückgängig-Schritt, nichts bleibt liegen).
#[test]
fn back_removes_the_junction_dot_too() {
    let mut w = line_tool_a3();
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6100.0]);
    let n = count(&w);
    down(&mut w, 6000.0, 6050.0);
    assert!(down(&mut w, 6100.0, 6050.0).committed.is_some());
    assert_eq!(dots_since(&w, n), vec![[6100.0, 6050.0]]);
    assert!(w.input(ev("digit", 11.0, 0.0)).committed.is_some());
    assert_eq!(count(&w), n, "Leitung und Punkt sind weg");
    assert_eq!(w.tool.line_from, Some((PAGE, [6000.0, 6050.0])));
    // zwischendurch wurde nichts auf die Wiederholen-Liste gelegt, was nicht dorthin gehört: ein Schritt
    assert!(w.redo());
    assert_eq!(dots_since(&w, n), vec![[6100.0, 6050.0]]);
}

/// Springt der Fang beim zweiten Klick eines Doppelklicks auf einen anderen Punkt und setzt dort ein Stück, nimmt der Doppelklick
/// es zurück (auch aus der Wiederholen-Liste): die Leitung endet am Punkt des ersten Klicks.
#[test]
fn double_click_takes_back_the_piece_of_its_second_click() {
    // mit Raster: der erste Klick liegt kurz vor der Mitte zwischen zwei Rasterpunkten, der zweite 3 Einheiten daneben dahinter
    let mut w = line_tool_a3();
    w.set_grid_snap(true);
    let n0 = count(&w);
    let s0 = down(&mut w, 6000.0, 6800.0).snap.unwrap();
    let out = down(&mut w, s0[0] + 54.9, s0[1]);
    assert!(out.committed.is_some());
    let p2 = out.snap.unwrap();
    // zweiter Klick: ausserhalb der Reichweite des Leitungsendes, der Fang springt auf den nächsten Rasterpunkt
    let out = down(&mut w, s0[0] + 57.9, s0[1]);
    assert!(out.committed.is_some(), "der zweite Klick setzt ein Stück: {}", out.message);
    assert!(out.snap.unwrap()[0] > p2[0] + 1.0);
    assert_eq!(count(&w), n0 + 2);
    let out = w.input(ev("double", s0[0] + 57.9, s0[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(count(&w), n0 + 1, "nur das Stück des ersten Klicks bleibt");
    assert!(w.tool.line_from.is_none() && w.tool.line_trail.is_empty() && w.tool.line_downs.is_empty());
    assert!(!w.redo(), "das zurückgenommene Stück liegt nicht in der Wiederholen-Liste");
    // ein einziges Rückgängig nimmt das erste Stück, nicht noch ein weiteres
    assert!(w.undo());
    assert_eq!(count(&w), n0);
}

/// Zwei Klicks weiter auseinander (kein Doppelklick im Sinn der 4 Pixel) oder ein Doppelklick gleich nach dem Anfang lassen alles stehen.
#[test]
fn double_click_keeps_far_pieces_and_the_first_piece_after_the_start() {
    let mut w = line_tool_a3();
    let n0 = count(&w);
    down(&mut w, 6000.0, 6900.0);
    down(&mut w, 6050.0, 6900.0);
    down(&mut w, 6100.0, 6900.0);
    assert_eq!(count(&w), n0 + 2);
    w.input(ev("double", 6100.0, 6900.0));
    assert_eq!(count(&w), n0 + 2, "weit auseinander: beide Stücke bleiben");
    // Anfang, dann gleich ein Doppelklick daneben: das erste Stück ist gewollt (kein zweiter Punkt davor)
    let n1 = count(&w);
    down(&mut w, 6000.0, 7000.0);
    down(&mut w, 6002.0, 7000.0);
    w.input(ev("double", 6002.0, 7000.0));
    assert_eq!(count(&w), n1 + 1);
    assert!(w.tool.line_from.is_none());
}

/// Hover auf einer Gruppe mehrerer Geräte nennt kein einzelnes Kennzeichen.
#[test]
fn hover_on_several_devices_counts_them() {
    let w = open_a3();
    let s = w.doc.session.as_ref().unwrap();
    let doc = s.doc(PAGE).unwrap();
    let mut ids: Vec<kxmodel::ElementId> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (i, o) in doc.objects.iter().enumerate() {
        if o.raw_kind() == "sAns" {
            if let Some(sym) = o.raw_int("sym").filter(|v| *v > 0) {
                if seen.insert(sym) {
                    ids.extend(s.expand_groups(PAGE, &[w.doc.id_at(PAGE, i)]));
                }
            }
        }
        if seen.len() == 2 {
            break;
        }
    }
    assert_eq!(seen.len(), 2);
    ids.sort_unstable();
    ids.dedup();
    let (_, text) = w.hover_info(PAGE, &ids);
    assert!(text.is_some_and(|t| t.starts_with("2 Geräte, ")));
}
