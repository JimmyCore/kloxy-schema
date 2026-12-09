//! Placing symbols: double click, rotating, binding into wires, terminals.

use super::hilfe::*;

/// ein Doppelklick (zwei "down" an derselben Stelle) mit dem Symbol-Werkzeug setzt zwei Geräte genau übereinander.
#[test]
fn place_double_click_stacks_two_devices() {
    let (mut w, _p) = open("b1");
    start_place(&mut w, "schliesser");
    let at = [FAR[0], FAR[1]];
    let n0 = symb_count(&w);
    w.input(ev("move", at[0], at[1]));
    w.input(ev("down", at[0], at[1]));
    w.input(ev("up", at[0], at[1]));
    w.input(ev("down", at[0], at[1]));
    w.input(ev("up", at[0], at[1]));
    w.input(ev("double", at[0], at[1]));
    let n = symb_count(&w) - n0;
    assert_eq!(n, 1, "Doppelklick setzt {n} Geräte deckungsgleich übereinander");
}

/// Symbole mit zwei oder mehr Anschlüssen, die kein Gerät sind (`is_device` falsch): der Plan bindet nicht ein (`place_binds`),
/// der Klick (`bind = !alt`, `place_symbol_ops` prüft nur `auto_break`) trennt die Leitung trotzdem auf?
#[test]
fn non_device_symbol_cuts_wires_the_plan_does_not_show() {
    let (mut w, _p) = open("b20");
    let idx = w.doc.book.index();
    let mut found = Vec::new();
    for s in idx.iter() {
        let Some(sym) = w.doc.book.symbol(&s.path) else { continue };
        if !sym.is_device() && sym.pins().len() >= 2 {
            found.push((s.id.clone(), s.name.clone(), sym.pins().len()));
        }
    }
    eprintln!("{} Symbole mit Anschlüssen ohne Gerät: {:?}", found.len(), found.iter().take(101).collect::<Vec<_>>());
    let mut bad = Vec::new();
    for (id, name, _) in found.iter().take(15) {
        let r = exec_arg(&mut w, "tool.place", Some(id));
        if !r.ok {
            continue;
        }
        let mv = w.input(ev("move", FAR[0], FAR[1]));
        let Some(plan) = mv.place_plan else { continue };
        // eine Leitung durch zwei Anschlüsse auf einer Achse legen
        let ps: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
        let pair = ps.iter().enumerate().flat_map(|(i, a)| ps[i + 1..].iter().map(move |b| (*a, *b))).find(|(a, b)| (a[0] - b[0]).abs() < 0.01 || (a[1] - b[1]).abs() < 0.01);
        let Some((a, b)) = pair else { continue };
        let dir = if (a[0] - b[0]).abs() < 0.01 { [0.0, 1.0] } else { [1.0, 0.0] };
        let (lo, hi) = if a[0] + a[1] < b[0] + b[1] { (a, b) } else { (b, a) };
        let n0 = count(&w);
        put_line(&mut w, [lo[0] - dir[0] * 50.0, lo[1] - dir[1] * 50.0], [hi[0] + dir[0] * 50.0, hi[1] + dir[1] * 50.0]);
        let mv = w.input(ev("move", FAR[0], FAR[1]));
        let plan = mv.place_plan.unwrap();
        let ln = count(&w);
        let out = w.input(ev("down", FAR[0], FAR[1]));
        let cut = out.committed.is_some() && lines(&w).iter().filter(|(i, _)| *i >= ln).count() > 0;
        eprintln!("{name} ({id}): Plan bindet {} ein, Klick trennt auf: {cut}", plan.wires.len());
        if cut != plan.bind {
            bad.push(name.clone());
        }
        // aufräumen
        while count(&w) > n0 {
            if !w.undo() {
                break;
            }
        }
        let n = count(&w);
        if n > n0 {
            w.doc.session.as_mut().unwrap().doc_mut(PAGE).unwrap().objects.truncate(n0);
            w.doc.touch(PAGE);
        }
    }
    assert!(bad.is_empty(), "Vorschau != Klick bei {bad:?}");
}

/// Gerät in eine Leitung einbinden, deren herausgeschnittenes Stück einen Abzweig (Punkt) trägt: der Abzweig hängt danach
/// frei im Gerät, ohne Hinweis in der Vorschau.
#[test]
fn binding_cuts_off_a_branch_inside_the_device() {
    let (mut w, _p) = open("b21");
    start_place(&mut w, "schliesser");
    let plan = w.input(ev("move", FAR[0], FAR[1])).place_plan.unwrap();
    let ps: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
    let (lo, hi) = if ps[0][1] < ps[1][1] { (ps[0], ps[1]) } else { (ps[1], ps[0]) };
    assert!((lo[0] - hi[0]).abs() < 0.01, "senkrechter Schliesser erwartet: {ps:?}");
    exec(&mut w, "tool.select");
    // senkrechte Leitung durch beide Anschlüsse, Abzweig nach rechts aus der Mitte (mit dem Leitungswerkzeug, damit der Punkt kommt)
    let x = lo[0];
    put_line(&mut w, [x, lo[1] - 60.0], [x, hi[1] + 60.0]);
    let mid = [x, ((lo[1] + hi[1]) / 2.0 / 10.0).round() * 10.0 + 4.0];
    exec(&mut w, "tool.line");
    w.input(ev("down", mid[0], mid[1]));
    w.input(ev("move", mid[0] + 100.0, mid[1]));
    w.input(ev("down", mid[0] + 100.0, mid[1]));
    w.input(ev("cancel", 0.0, 0.0));
    let start = start_place(&mut w, "schliesser");
    let _ = start;
    let mv = w.input(ev("move", FAR[0], FAR[1]));
    let plan = mv.place_plan.unwrap();
    eprintln!("Plan: bind {} gaps {:?} hint {:?}", plan.bind, plan.gaps, plan.hint);
    w.input(ev("down", FAR[0], FAR[1]));
    // hängt der Abzweig noch an etwas?
    let ls = lines(&w);
    let carried = ls.iter().filter(|(_, l)| !(l[1] == mid[1] && l[3] == mid[1])).any(|(_, l)| {
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);

        (a[0] - mid[0]).abs() < 0.01 && (b[0] - mid[0]).abs() < 0.01 && mid[1] >= a[1].min(b[1]) - 0.01 && mid[1] <= a[1].max(b[1]) + 0.01
    });
    eprintln!("Abzweig bei {mid:?} hängt noch an einer Leitung: {carried}");
    assert!(carried || plan.hint.contains("Abzweig"), "der Abzweig bei {mid:?} ist nach dem Einbinden abgeschnitten, die Vorschau sagt nichts ({:?})", plan.hint);
}

/// gesetzt, R gedrückt, an derselben Stelle klicken
#[test]
fn rotate_then_click_same_spot() {
    let (mut w, _p) = open("p3");
    start_place(&mut w, "schliesser");
    let n0 = symb_count(&w);
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    w.input(ev("up", FAR[0], FAR[1]));
    assert!(exec(&mut w, "tool.place.rotate").ok);
    w.input(ev("move", FAR[0], FAR[1]));
    let out = w.input(ev("down", FAR[0], FAR[1]));
    eprintln!("P3 Meldung {:?} committed {:?}", out.message, out.committed);
    assert_eq!(symb_count(&w) - n0, 2, "gedrehtes zweites Gerät an derselben Stelle wird still nicht gesetzt");
}

/// Einbinden mit Abzweig zwischen den Anschlüssen: die Leitung bleibt ganz, das Gerät sitzt darauf
#[test]
fn keep_bridges_device() {
    let (mut w, _p) = open("p10");
    start_place(&mut w, "schliesser");
    let plan = w.input(ev("move", FAR[0], FAR[1])).place_plan.unwrap();
    let ps: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
    let (lo, hi) = if ps[0][1] < ps[1][1] { (ps[0], ps[1]) } else { (ps[1], ps[0]) };
    exec(&mut w, "tool.select");
    let x = lo[0];
    put_line(&mut w, [x, lo[1] - 60.0], [x, hi[1] + 60.0]);
    let mid = [x, ((lo[1] + hi[1]) / 2.0 / 10.0).round() * 10.0 + 4.0];
    exec(&mut w, "tool.line");
    w.input(ev("down", mid[0], mid[1]));
    w.input(ev("move", mid[0] + 100.0, mid[1]));
    w.input(ev("down", mid[0] + 100.0, mid[1]));
    w.input(ev("cancel", 0.0, 0.0));
    start_place(&mut w, "schliesser");
    // leicht daneben: zieht der Magnet das Gerät auf die Leitung?
    let mv = w.input(ev("move", FAR[0] + 4.0, FAR[1]));
    let plan = mv.place_plan.unwrap();
    eprintln!("P10 Plan at {:?} magnet {} hint {:?} pins {:?}", plan.at, plan.magnet, plan.hint, plan.pins.iter().map(|p| (p.p, p.connected)).collect::<Vec<_>>());
    w.input(ev("down", FAR[0] + 4.0, FAR[1]));
    let pins = pins_in(&w, &w.sel());
    let ls = lines(&w);
    for p in &pins {
        eprintln!("P10 Anschluss {p:?} auf Leitung: {}", ls.iter().any(|(_, l)| on_seg(*p, l)));
    }
    exec(&mut w, "tool.select");
    let hv = w.input(ev("move", plan.at[0] + 1.0, plan.at[1] + 1.0));
    eprintln!("P10 Hover-Text {:?}", hv.hover_text);
    // nicht gesetzt (sonst läge das Gerät kurzgeschlossen auf der ungeteilten Leitung); die Vorschau sagt es
    assert!(plan.hint.contains("nicht setzbar"), "{}", plan.hint);
    assert!(pins.iter().all(|p| !ls.iter().any(|(_, l)| on_seg(*p, l))), "kein Anschluss liegt auf der Leitung: {pins:?}");
}

/// Klemmen-Werkzeug auf einer Leitung: die Klemme (ein Anschluss in der Mitte, weiss gefüllter Kreis) sitzt auf der Leitung und
/// ist damit verbunden; gezeichnet wird sie über der Leitung, auch wenn die Leitung später kommt (die Füllung deckt sie ab).
#[test]
fn terminal_tool_sits_in_the_wire_and_covers_it() {
    let (mut w, _p) = open("termbind");
    let r = exec(&mut w, "tool.terminal");
    assert!(r.ok, "{}", r.message);
    let x = FAR[0];
    let wire = put_line(&mut w, [x, FAR[1] - 200.0], [x, FAR[1] + 200.0]);
    let out = w.input(ev("down", x + 1.0, FAR[1] + 3.0));
    assert!(out.committed.is_some(), "{}", out.message);
    let sel = w.sel();
    let pins = pins_in(&w, &sel);
    assert!(!pins.is_empty());
    for p in &pins {
        assert!((p[0] - x).abs() < 0.01, "Anschluss {p:?} auf der Leitung");
    }
    // eine Leitung, die erst danach durch die Klemme gezogen wird, liegt in der Zeichenliste trotzdem darunter
    let later = put_line(&mut w, [x - 100.0, pins[0][1]], [x + 100.0, pins[0][1]]);
    let items = w.doc.page_items(PAGE);
    let pos = |o: usize| items.iter().position(|it| it.obj == Some(id(&w, o))).unwrap();
    let term = *sel.iter().find(|i| items.iter().any(|it| it.obj == Some(id(&w, **i)))).unwrap();
    assert!(pos(wire) < pos(term) && pos(later) < pos(term), "Leitungen unter der Klemme");
}
