//! Drawing wires, junctions and texts.

use super::fx::Fx;
use serde_json::json;

#[test]
fn draw_wire_accepts_orthogonal_paths_only() {
    let mut fx = Fx::new_a3("at-wire");
    let (v, line) = fx.ok("draw_wire", json!({"points": [[300, 400], [300, 500], [300, 500], [400, 500]]}));
    assert_eq!((v, line.as_str()), (json!({"segments": 2}), "Leitung gezeichnet (2 Segmente)"));
    assert_eq!(fx.err("draw_wire", json!({})), "Parameter 'points' fehlt");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400]]})), "Mindestens zwei Punkte nötig");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [400, 500]]})), "Segment (300, 400) → (400, 500) ist nicht rechtwinklig");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [300]]})), "Falsche Anzahl (1), erwartet 2 Werte");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [300, "a"]]})), "Falscher Wert (string \"a\"), erwartet eine Zahl");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [300, 5000]]})), "Punkt (300, 5000) liegt ausserhalb des Blatts (x 0..1680, y 0..1188)");
}

#[test]
fn junction_and_text_are_added() {
    let mut fx = Fx::new_a3("at-text");
    let n = fx.objects();
    let (_, line) = fx.ok("add_junction", json!({"x": 300, "y": 500}));
    assert_eq!(line, "Verbindungspunkt (300, 500)");
    let (_, line) = fx.ok("add_text", json!({"x": 500, "y": 500, "text": "Gross\nZwei", "size": 100}));
    assert_eq!(line, "Text „Gross Zwei“");
    assert_eq!(fx.objects(), n + 2);
    assert_eq!(fx.err("add_junction", json!({"x": 300})), "Parameter 'y' fehlt");
    assert_eq!(fx.err("add_junction", json!({"x": -5, "y": 500})), "Punkt (-5, 500) liegt ausserhalb des Blatts (x 0..1680, y 0..1188)");
    assert_eq!(fx.err("add_text", json!({"x": 5, "y": 5, "text": "  "})), "Parameter 'text' fehlt oder ist leer");
    // the added text is the object right after the junction and can be changed
    let h = fx.handle_at(n + 1);
    let (_, line) = fx.ok("set_text", json!({"handle": h, "text": "Neu\nText"}));
    assert_eq!(line, "Text geändert: „Neu Text“");
    // a text the proposal added and then changed is still just new
    assert_eq!(fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap()), kxmodel::op::Count { added: 2, ..Default::default() });
    assert_eq!(fx.session.as_ref().unwrap().doc(10).unwrap().objects[n + 1].text().as_deref(), Some("Neu\nText"));
    assert_eq!(fx.err("set_text", json!({"handle": 99999, "text": "x"})), "Handle 99999 gibt es auf Blatt 10 nicht");
    let (form, junction) = (fx.handle_at(0), fx.handle_at(n));
    assert_eq!(fx.err("set_text", json!({"handle": form, "text": "x"})), "Das ist kein änderbarer Text (Formularteile sind gesperrt)");
    assert_eq!(fx.err("set_text", json!({"handle": junction, "text": "x"})), "Das ist kein änderbarer Text (Formularteile sind gesperrt)");
}
