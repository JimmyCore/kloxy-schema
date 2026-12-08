//! Drawing wires.

use super::hilfe::*;

/// Rückgängig (Strg+Z) während einer laufenden Leitung: die Leitung läuft vom zurückgenommenen Endpunkt weiter, das nächste
/// Stück hängt frei in der Luft.
#[test]
fn undo_while_drawing_a_line_leaves_a_dangling_start() {
    let (mut w, _p) = open("b16");
    exec(&mut w, "tool.line");
    let a = [FAR[0], FAR[1] + 4.0];
    let b = [FAR[0] + 100.0, FAR[1] + 4.0];
    let c = [FAR[0] + 100.0, FAR[1] + 104.0];
    w.input(ev("down", a[0], a[1]));
    w.input(ev("move", b[0], b[1]));
    w.input(ev("down", b[0], b[1]));
    assert!(exec(&mut w, "edit.undo").ok);
    let mv = w.input(ev("move", c[0], c[1]));
    eprintln!("Vorschau nach Rückgängig: {:?}", mv.preview);
    w.input(ev("down", c[0], c[1]));
    let ls = lines(&w).into_iter().filter(|(_, l)| l[0] >= FAR[0] - 1.0).collect::<Vec<_>>();
    eprintln!("Leitungen: {ls:?}");
    let dangling = ls.iter().any(|(_, l)| near([l[0], l[1]], b, 0.01) || near([l[2], l[3]], b, 0.01)) && !ls.iter().any(|(_, l)| near([l[0], l[1]], a, 0.01) || near([l[2], l[3]], a, 0.01));
    assert!(!dangling, "nach Rückgängig beginnt das nächste Stück frei bei {b:?}");
}
