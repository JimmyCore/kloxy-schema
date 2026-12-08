//! Antwort auf Eingaben über die Brücke (Tempo-Plan P5, `mscore::wire::InputWire`): unveränderte grosse Felder kommen
//! leer, die Oberfläche setzt sie aus der letzten Antwort ein. Eingesetzt ergibt sich genau die volle Antwort. Am
//! Beispielprojekt: ganzes Blatt wählen und ziehen.

use mscore::wire::InputWire;
use mscore::{InputEv, Workspace};
use serde_json::Value;
use std::path::Path;

const PAGE: i64 = 101;
/// Gerät -101Q1 auf Blatt 101
const AT: [f64; 2] = [120.0, 1080.0];

fn open(tag: &str) -> Option<Workspace> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/bruecke-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Mehrzweckhalle_Nord.ewf");
    copy_dir(&src, &dst);
    let _ = std::fs::copy(src.with_extension("schemagpt.json"), dst.with_extension("schemagpt.json"));
    let mut w = Workspace::open(&dst);
    w.follow_pending();
    w.set_view_page(PAGE);
    mscore::commands::exec(&mut w, "edit.selectall");
    Some(w)
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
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
    let (Some(mut wire), Some(mut full)) = (open("wire"), open("voll")) else { return };
    assert!(wire.selection.len() > 3, "Blatt gewählt");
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
    let Some(mut w) = open("ganz") else { return };
    let a = w.input_wire(ev("move", AT[0], AT[1]), 0);
    assert!(a.same.is_empty() && !a.out.selection.is_empty());
    // die Oberfläche hat Antwort a, meldet aber eine andere Nummer: nichts weglassen
    let b = w.input_wire(ev("move", AT[0] + 1.0, AT[1]), a.seq + 7);
    assert!(b.same.is_empty() && !b.out.selection.is_empty(), "falsche Nummer: ganze Antwort");
    let c = w.input_wire(ev("move", AT[0] + 2.0, AT[1]), b.seq);
    assert!(c.same.contains(&"selection") && c.out.selection.is_empty(), "passende Nummer: Auswahl weggelassen");
}
