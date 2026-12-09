//! What the preview shows is what the click does: placing, drawing, hovering.

use super::hilfe::*;

/// Vorschau == Klick beim Setzen, systematisch über Blatt 12 (auf Leitungen, nahe an Geräten): Anschlüsse des Plans ==
/// gesetzte Anschlüsse, eingebundene Leitungen == aufgetrennte Leitungen, "verbunden" stimmt, Rückgängig stellt genau her.
#[test]
#[ignore = "tief: Raster über Blatt 12"]
fn tief_place_preview_equals_click() {
    let (mut w, _p) = open("b4");
    let mut fails: Vec<String> = Vec::new();
    let mut checked = 0;
    for name in ["schliesser", "schütz", "motor", "leistungsschalter"] {
        let hits = w.doc.book.search(name, false, 3);
        let Some(h) = hits.first() else {
            eprintln!("kein Symbol {name}");
            continue;
        };
        let id = h.id.clone();
        eprintln!("Symbol {name}: {} ({})", h.name, id);
        for rot in 0..2 {
            let r = exec_arg(&mut w, "tool.place", Some(&id));
            assert!(r.ok, "{}", r.message);
            for _ in 0..rot {
                assert!(exec(&mut w, "tool.place.rotate").ok);
            }
            for p in wire_probe_points(&w, 40) {
                let before = bytes(&mut w);
                let n0 = count(&w);
                let lines0 = lines(&w);
                let mv = w.input(ev("move", p[0], p[1]));
                let Some(plan) = mv.place_plan.clone() else {
                    fails.push(format!("{name} kein Plan bei {p:?}"));
                    continue;
                };
                let out = w.input(ev("down", p[0], p[1]));
                if out.committed.is_none() {
                    // gewollt: ein Abzweig zwischen den Anschlüssen, die Vorschau hat es gesagt (Vorschau == Klick)
                    if !plan.hint.contains("nicht setzbar") {
                        fails.push(format!("{name} bei {p:?}: nicht gesetzt ({})", out.message));
                    }
                    continue;
                }
                checked += 1;
                let sel = w.sel();
                let mut got = pins_in(&w, &sel);
                let mut want: Vec<P> = plan.pins.iter().map(|q| q.p).collect();
                let key = |v: &mut Vec<P>| v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                key(&mut got);
                key(&mut want);
                if got.len() != want.len() || got.iter().zip(&want).any(|(a, b)| !near(*a, *b, 1e-3)) {
                    fails.push(format!("{name} rot{rot} bei {p:?}: Anschlüsse Plan {want:?} != gesetzt {got:?}"));
                }
                let lines1 = lines(&w);
                let changed: Vec<usize> = lines0.iter().filter(|(i, l)| lines1.iter().find(|(j, _)| j == i).map(|(_, m)| rnd(m) != rnd(l)).unwrap_or(true)).map(|(i, _)| *i).collect();
                let new_lines = lines1.iter().filter(|(i, _)| *i >= n0 && !sel.contains(i)).count();
                if changed.len() != plan.wires.len() || new_lines != plan.wires.len() {
                    fails.push(format!("{name} rot{rot} bei {p:?}: Plan bindet {} Leitungen ein, Klick änderte {} und legte {} neu an", plan.wires.len(), changed.len(), new_lines));
                }
                let allp = all_pins(&w);
                for pp in &plan.pins {
                    let ends = lines1.iter().filter(|(i, _)| !sel.contains(i)).filter(|(_, l)| near([l[0], l[1]], pp.p, 0.01) || near([l[2], l[3]], pp.p, 0.01)).count();
                    let other_pins = allp.iter().filter(|q| near(**q, pp.p, 0.01)).count();
                    let conn = ends > 0 || other_pins > 1;
                    if conn != pp.connected {
                        fails.push(format!("{name} rot{rot} bei {p:?}: Anschluss {:?} Plan verbunden={} Ergebnis verbunden={conn}", pp.p, pp.connected));
                    }
                }
                assert!(w.undo());
                if bytes(&mut w) != before {
                    fails.push(format!("{name} bei {p:?}: Rückgängig stellt nicht genau her"));
                }
            }
        }
    }
    eprintln!("geprüft {checked}, Abweichungen {}", fails.len());
    for f in fails.iter().take(40) {
        eprintln!("  {f}");
    }
    assert!(fails.is_empty(), "{} Abweichungen", fails.len());
}

/// Leitung zeichnen, Vorschau == Klick, systematisch: Start an Anschlüssen von Blatt 102, Ende an anderen Anschlüssen und
/// mitten auf Leitungen. Geprüft: Stücke der Vorschau == neue Leitungen, Marken "dot" == neue Punkte.
#[test]
#[ignore = "tief: alle Anschlusspaare von Blatt 12"]
fn tief_line_preview_equals_click() {
    let (mut w, _p) = open("b12");
    let pins = all_pins(&w);
    let probes = wire_probe_points(&w, 30);
    let mut fails = Vec::new();
    let mut checked = 0;
    for (k, a) in pins.iter().step_by(7).take(25).enumerate() {
        let targets = [pins[(k * 13 + 5) % pins.len()], probes[k % probes.len()], [a[0] + 37.0, a[1] - 52.0]];
        for b in targets {
            exec(&mut w, "tool.line");
            let before = bytes(&mut w);
            let n0 = count(&w);
            w.input(ev("move", a[0] + 0.6, a[1] - 0.4));
            w.input(ev("down", a[0] + 0.6, a[1] - 0.4));
            let mv = w.input(ev("move", b[0] + 0.7, b[1] + 0.3));
            let preview = mv.preview.clone();
            let dots: Vec<P> = mv.line_marks.iter().filter(|m| m.kind == "dot").map(|m| m.p).collect();
            let out = w.input(ev("down", b[0] + 0.7, b[1] + 0.3));
            w.input(ev("cancel", 0.0, 0.0));
            if preview.is_empty() {
                continue;
            }
            if out.committed.is_none() {
                fails.push(format!("{a:?}->{b:?}: Vorschau {preview:?} aber nichts gezeichnet ({})", out.message));
                continue;
            }
            checked += 1;
            let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
            let mut new_l: Vec<[i64; 4]> = doc.objects[n0..].iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line").map(|v| rnd(&[v[0], v[1], v[2], v[3]]))).collect();
            let mut new_d: Vec<[i64; 4]> = doc.objects[n0..].iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt").map(|v| rnd(&[v[0], v[1], v[0], v[1]]))).collect();
            let mut want_l: Vec<[i64; 4]> = preview.iter().map(rnd).collect();
            let mut want_d: Vec<[i64; 4]> = dots.iter().map(|p| rnd(&[p[0], p[1], p[0], p[1]])).collect();
            new_l.sort();
            new_d.sort();
            want_l.sort();
            want_d.sort();
            if new_l != want_l {
                fails.push(format!("{a:?}->{b:?}: Leitungen Vorschau {want_l:?} != gezeichnet {new_l:?}"));
            }
            if new_d != want_d {
                fails.push(format!("{a:?}->{b:?}: Punkte Vorschau {want_d:?} != gesetzt {new_d:?}"));
            }
            // Rückgängig (Esc lässt die Stücke stehen): so oft, bis der Stand von vorher wieder da ist
            for _ in 0..3 {
                if bytes(&mut w) == before {
                    break;
                }
                w.undo();
            }
            if bytes(&mut w) != before {
                fails.push(format!("{a:?}->{b:?}: Rückgängig stellt nicht her"));
            }
        }
    }
    eprintln!("geprüft {checked}, Abweichungen {}", fails.len());
    for f in fails.iter().take(30) {
        eprintln!("  {f}");
    }
    assert!(fails.is_empty());
}

/// Hover == Klick im Auswahl-Werkzeug? Über ein Punktgitter von Blatt 12: was der Hover hervorhebt und was ein Klick dann wählt.
#[test]
#[ignore = "tief: Raster 12600 Punkte"]
fn tief_hover_equals_click() {
    let (mut w, _p) = open("b18");
    let (mut dev_vs_wire, mut seg_vs_chain, mut none_vs_some, mut some_vs_none, mut other, mut n) = (0, 0, 0, 0, 0, 0);
    let mut examples: Vec<String> = Vec::new();
    for gx in 0..140 {
        for gy in 0..90 {
            let p = [100.0 + gx as f64 * 10.3, 120.0 + gy as f64 * 10.7];
            // jede Stelle ohne Auswahl von vorher (sonst fangen deren Griffe den Klick)
            w.input(ev("down", -3000.0, -3000.0));
            w.input(ev("up", -3000.0, -3000.0));
            let hv = w.input(ev("move", p[0], p[1])).hover;
            w.input(ev("down", p[0], p[1]));
            w.input(ev("up", p[0], p[1]));
            let mut sel = w.sel();
            sel.sort();
            let mut h: Vec<usize> = hv.iter().map(|i| pos(&w, *i)).collect();
            h.sort();
            n += 1;
            if h == sel {
                continue;
            }
            let is_wire = |v: &[usize]| !v.is_empty() && v.iter().all(|i| kind(&w, *i) == "Line");
            let cat = if h.is_empty() {
                none_vs_some += 1;
                "Hover leer, Klick wählt"
            } else if sel.is_empty() {
                some_vs_none += 1;
                "Hover zeigt, Klick wählt nichts"
            } else if is_wire(&h) && is_wire(&sel) && h.iter().all(|i| sel.contains(i)) {
                seg_vs_chain += 1;
                "Hover ein Stück, Klick ganzer Zug"
            } else if !is_wire(&h) && is_wire(&sel) {
                dev_vs_wire += 1;
                "Hover Gerät/Text, Klick Leitung"
            } else {
                other += 1;
                "anders"
            };
            if examples.iter().filter(|e| e.starts_with(cat)).count() < 3 {
                examples.push(format!(
                    "{cat}: bei {p:?} Hover {:?} Klick {:?}",
                    h.iter().take(3).map(|i| kind(&w, *i)).collect::<Vec<_>>(),
                    sel.iter().take(3).map(|i| kind(&w, *i)).collect::<Vec<_>>()
                ));
            }
            // Auswahl leeren
            w.input(ev("down", -3000.0, -3000.0));
            w.input(ev("up", -3000.0, -3000.0));
        }
    }
    eprintln!("{n} Stellen: Hover Gerät/Klick Leitung {dev_vs_wire}, Stück/Zug {seg_vs_chain}, leer/gewählt {none_vs_some}, gezeigt/nichts {some_vs_none}, anders {other}");
    for e in &examples {
        eprintln!("  {e}");
    }
    assert_eq!(dev_vs_wire + none_vs_some + some_vs_none + other, 0, "Hover zeigt etwas anderes, als der Klick wählt");
}

/// Placing under a rail: the click proposes the links the resting preview showed; resting elsewhere afterwards keeps
/// them and proposes nothing new.
#[test]
fn place_preview_vs_click_proposals() {
    let (mut w, _p) = open("pvc");
    let rail_y = FAR[1] + 40.0;
    put_line(&mut w, [FAR[0] - 200.0, rail_y], [FAR[0] + 200.0, rail_y]);
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    let d = w.input(ev("dwell", FAR[0], FAR[1]));
    let preview = d.place_plan.as_ref().map(|p| p.auto.clone()).expect("plan while resting");
    assert!(!preview.is_empty(), "a link to the rail is proposed");
    let c = w.input(ev("down", FAR[0], FAR[1]));
    assert_eq!(c.auto_links, preview);
    w.input(ev("move", FAR[0] + 300.0, FAR[1] - 200.0));
    let d2 = w.input(ev("dwell", FAR[0] + 300.0, FAR[1] - 200.0));
    assert_eq!(d2.auto_links, preview);
    assert_eq!(d2.place_plan.as_ref().map(|p| p.auto.len()), Some(0));
}
