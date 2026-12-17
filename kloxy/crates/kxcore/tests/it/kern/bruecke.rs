//! Antwort auf Eingaben über die Brücke (`kxcore::wire::InputWire`): unveränderte grosse Felder kommen
//! leer, die Oberfläche setzt sie aus der letzten Antwort ein. Eingesetzt ergibt sich genau die volle Antwort. Am
//! Beispielprojekt: ganzes Blatt wählen und ziehen.

use kxcore::wire::InputWire;
use kxcore::{InputEv, Workspace};
use serde_json::Value;

const PAGE: i64 = 101;
/// Gerät -101Q1 auf Blatt 101
const AT: [f64; 2] = [120.0, 1080.0];

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let copy = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = Workspace::open(copy.path());
    w.follow_pending();
    w.set_view_page(PAGE);
    kxcore::commands::exec(&mut w, "edit.selectall");
    (w, copy)
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Hover, Packen, Ziehen, Loslassen, wieder Hover.
fn events() -> Vec<InputEv> {
    let mut v = vec![ev("move", AT[0] + 40.0, AT[1]), ev("move", AT[0], AT[1]), ev("down", AT[0], AT[1])];
    v.extend((1..=8).map(|i| ev("move", AT[0] + 5.0 * i as f64, AT[1])));
    v.push(ev("up", AT[0] + 40.0, AT[1]));
    v.extend((1..=3).map(|i| ev("move", AT[0] + 60.0 + i as f64, AT[1] + 20.0)));
    v
}

/// Wie `core.input` in `ipc.ts`: die Felder aus `same` aus der Antwort einsetzen, deren Nummer mitging.
fn restore(mut r: Value, prev: Option<&Value>) -> Value {
    let same: Vec<String> = serde_json::from_value(r["same"].clone()).unwrap();
    if let Some(p) = prev {
        for f in &same {
            match f.as_str() {
                "drag.hidden" => r["drag"]["hidden"] = p["drag"]["hidden"].clone(),
                k => r[k] = p[k].clone(),
            }
        }
    }
    r
}

/// Volle Antwort ohne Rechenzeit und ohne die Felder der Brücke.
fn plain(mut v: Value) -> Value {
    let o = v.as_object_mut().unwrap();
    for k in ["core_us", "seq", "same"] {
        o.remove(k);
    }
    v
}

#[test]
fn eingesetzt_gleich_wie_die_volle_antwort() {
    let ((mut wire, _wire), (mut full, _full)) = (open("wire"), open("voll"));
    assert!(wire.view.selection().len() > 3, "Blatt gewählt");
    let mut prev: Option<Value> = None;
    let (mut sent, mut whole, mut stripped) = (0usize, 0usize, Vec::new());
    for (e, f) in events().into_iter().zip(events()) {
        let have = prev.as_ref().map_or(0, |p| p["seq"].as_u64().unwrap());
        let w: InputWire = wire.input_wire(e, have);
        let raw = serde_json::to_value(&w).unwrap();
        sent += raw.to_string().len();
        stripped.extend(w.same.iter().map(|s| s.to_string()));
        let got = restore(raw, prev.as_ref());
        let want = serde_json::to_value(full.input_answer(f)).unwrap();
        whole += want.to_string().len();
        assert_eq!(plain(got.clone()), plain(want), "Antwort {} eingesetzt gleich", w.seq);
        prev = Some(got);
    }
    for f in ["selection", "drag.hidden"] {
        assert!(stripped.iter().any(|s| s == f), "{f} kam beim Ziehen nicht jedes Mal mit");
    }
    assert!(sent * 2 < whole, "über die Brücke deutlich weniger: {sent} statt {whole} Zeichen");
}

#[test]
fn ohne_letzte_antwort_alles_ganz() {
    let (mut w, _copy) = open("ganz");
    let a = w.input_wire(ev("move", AT[0], AT[1]), 0);
    assert!(a.same.is_empty() && !a.out.selection.is_empty());
    // die Oberfläche hat Antwort a, meldet aber eine andere Nummer: nichts weglassen
    let b = w.input_wire(ev("move", AT[0] + 1.0, AT[1]), a.seq + 7);
    assert!(b.same.is_empty() && !b.out.selection.is_empty(), "falsche Nummer: ganze Antwort");
    let c = w.input_wire(ev("move", AT[0] + 2.0, AT[1]), b.seq);
    assert!(c.same.contains(&"selection") && c.out.selection.is_empty(), "passende Nummer: Auswahl weggelassen");
}
