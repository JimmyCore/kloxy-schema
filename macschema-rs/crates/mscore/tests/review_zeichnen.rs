//! Regressionstests aus der zweiten Begutachtung (2026-11-27): Verschieben mit Schienen und Stichen, Anschluss auf Anschluss,
//! Einbinden mit Abzweig, gemischte Auswahl, Abzweigpunkte, Knick ziehen, Hover an einem T, Doppelklick-Schutz.

use mscore::{exec, exec_arg, InputEv, Workspace};
use msformat::draw::P;
use std::path::{Path, PathBuf};
const PAGE: i64 = 12;
const FAR: P = [6000.0, 6000.0];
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
fn open(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dir: PathBuf = std::env::temp_dir().join(format!("probe-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    big_page(&mut w, PAGE);
    w
}

/// Die Fälle zeichnen auch auf einer Testfläche weit neben dem Formular und dicht am Rand. Das Blatt ist die Seite (Regel
/// `OffSheet` in `msproject::rules`, dort an der echten Seite geprüft); das Testblatt bekommt darum eine Seite, die
/// Formular und Testfläche fasst.
fn big_page(w: &mut Workspace, page: i64) {
    let s = w.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.touch(page);
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}
fn count(w: &Workspace) -> usize {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len()
}
fn lines(w: &Workspace) -> Vec<(usize, [f64; 4])> {
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    (0..doc.objects.len()).filter(|i| doc.objects[*i].raw_kind() == "Line").filter_map(|i| doc.objects[i].raw_nums("line").filter(|v| v.len() >= 4).map(|v| (i, [v[0], v[1], v[2], v[3]]))).collect()
}
fn pins_in(w: &Workspace, ids: &[usize]) -> Vec<P> {
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    ids.iter().filter_map(|i| doc.objects.get(*i)).filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).collect()
}
fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    let st = msformat::session::default_line_style();
    w.session.as_mut().unwrap().add_line(PAGE, a, b, &st).expect("Leitung");
    w.touch(PAGE);
    count(w) - 1
}
fn start_place(w: &mut Workspace, name: &str) -> String {
    let id = w.book.search(name, false, 5).first().unwrap().id.clone();
    assert!(exec_arg(w, "tool.place", Some(&id)).ok);
    id
}
/// Kennung des Objekts an Platz `slot`.
fn id(w: &Workspace, slot: usize) -> kxmodel::ElementId {
    w.session.as_ref().unwrap().model(PAGE).unwrap().at_pos(slot).unwrap()
}

fn near(a: P, b: P, e: f64) -> bool {
    (a[0] - b[0]).abs() < e && (a[1] - b[1]).abs() < e
}
fn on_seg(p: P, l: &[f64; 4]) -> bool {
    let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = (dx * dx + dy * dy).max(1e-9);
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
    (-1e-9..=1.0 + 1e-9).contains(&t) && ((a[0] + t * dx - p[0]).powi(2) + (a[1] + t * dy - p[1]).powi(2)).sqrt() < 0.01
}
fn symb_count(w: &Workspace) -> usize {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb").count()
}

/// P1: Abzweig auf einem Stich: der Stich gleitet, der Abzweig bleibt am alten Ort hängen
#[test]
fn p1_branch_on_slid_stub() {
    let mut w = open("p1");
    let _a = put_line(&mut w, [6000.0, 6004.0], [6400.0, 6004.0]);
    let _b = put_line(&mut w, [6200.0, 6004.0], [6200.0, 6204.0]);
    let m1 = put_line(&mut w, [6200.0, 6204.0], [6100.0, 6204.0]);
    let _c = put_line(&mut w, [6200.0, 6104.0], [6300.0, 6104.0]);
    let s = w.session.as_mut().unwrap();
    s.move_with_wires_slots(PAGE, &[m1], [30.0, 0.0], &mscore::tools::follow_route, true);
    let ls = lines(&w);
    let mine: Vec<_> = ls.iter().filter(|(_, l)| l[0] >= 5999.0 && l[1] >= 6000.0).collect();
    eprintln!("P1 Leitungen: {mine:?}");
    let held = ls
        .iter()
        .filter(|(_, l)| {
            !(near([l[0], l[1]], [6200.0, 6104.0], 0.01) && near([l[2], l[3]], [6300.0, 6104.0], 0.01) || near([l[2], l[3]], [6200.0, 6104.0], 0.01) && near([l[0], l[1]], [6300.0, 6104.0], 0.01))
        })
        .any(|(_, l)| on_seg([6200.0, 6104.0], l));
    assert!(held, "Abzweig (6200, 6104) hängt nach dem Gleiten frei");
}

/// P4: Schiene selbst wird neu gelegt (ihr Ende hängt an etwas Bewegtem), der Stich gleitet auf der alten Lage
#[test]
fn p4_rail_rerouted_and_stub() {
    let mut w = open("p4");
    let _a = put_line(&mut w, [6000.0, 6004.0], [6100.0, 6004.0]);
    let m0 = put_line(&mut w, [6100.0, 6004.0], [6100.0, 5904.0]);
    let _b = put_line(&mut w, [6050.0, 6004.0], [6050.0, 6104.0]);
    let m1 = put_line(&mut w, [6050.0, 6104.0], [6000.0, 6104.0]);
    let s = w.session.as_mut().unwrap();
    s.move_with_wires_slots(PAGE, &[m0, m1], [20.0, 200.0], &mscore::tools::follow_route, true);
    let ls = lines(&w);
    let mine: Vec<_> = ls.iter().filter(|(_, l)| l[0] >= 5999.0 && l[1] >= 5900.0).collect();
    eprintln!("P4 Leitungen: {mine:?}");
}

/// P2: Anschluss auf Anschluss, dazu eine Leitung am selben Punkt: Gerät wegziehen
#[test]
fn p2_pin_on_pin_with_wire() {
    let mut w = open("p2");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let pa = pins_in(&w, &w.sel());
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let high = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let at2 = [FAR[0], FAR[1] - (high[1] - low[1])];
    w.input(ev("move", at2[0], at2[1]));
    w.input(ev("down", at2[0], at2[1]));
    let b_sel = w.sel();
    exec(&mut w, "tool.select");
    put_line(&mut w, low, [low[0] + 100.0, low[1]]);
    let s = w.session.as_mut().unwrap();
    let map = s.move_with_wires_slots(PAGE, &b_sel, [40.0, -30.0], &mscore::tools::follow_route, true);
    let nb: Vec<usize> = b_sel.iter().filter_map(|i| map.get(*i).copied().flatten()).collect();
    let pb = pins_in(&w, &nb);
    let b_top = *pb.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let ls = lines(&w);
    let linked = ls.iter().any(|(_, l)| near([l[0], l[1]], b_top, 0.01) || near([l[2], l[3]], b_top, 0.01));
    eprintln!("P2 low {low:?} b_top {b_top:?} Leitungen {:?}", ls.iter().filter(|(_, l)| l[0] > 5900.0).collect::<Vec<_>>());
    assert!(linked, "Anschluss-auf-Anschluss mit Leitung: Verbindung weg");
}

/// P3: gesetzt, R gedrückt, an derselben Stelle klicken
#[test]
fn p3_rotate_then_click_same_spot() {
    let mut w = open("p3");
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

/// P5: gemischte Auswahl (Gerät + ein Stück eines Zugs), Klick auf das gewählte Stück zum Ziehen
#[test]
fn p5_click_on_partly_selected_chain_keeps_selection() {
    let mut w = open("p5");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let dev = w.sel();
    exec(&mut w, "tool.select");
    let a = put_line(&mut w, [6300.0, 6004.0], [6400.0, 6004.0]);
    let _b = put_line(&mut w, [6400.0, 6004.0], [6400.0, 6104.0]);
    let mut sel = dev.clone();
    sel.push(a);
    w.select(PAGE, sel.clone());
    w.input(ev("down", 6350.0, 6004.0));
    let now = w.sel();
    w.input(ev("up", 6350.0, 6004.0));
    eprintln!("P5 vorher {} nachher {} (Gerät noch drin: {})", sel.len(), now.len(), dev.iter().all(|i| now.contains(i)));
    assert!(dev.iter().all(|i| now.contains(i)), "Klick auf gewähltes Stück verwirft die gemischte Auswahl");
}

/// P6: Kreuzung mit Punkt: Klick genau auf den Punkt und ziehen
#[test]
fn p6_drag_on_junction_dot() {
    let mut w = open("p6");
    exec(&mut w, "tool.line");
    // waagrechte Leitung, dann eine senkrechte, die mitten darauf beginnt (Punkt kommt)
    let y = 6004.0;
    w.input(ev("down", 6000.0, y));
    w.input(ev("move", 6200.0, y));
    w.input(ev("down", 6200.0, y));
    w.input(ev("cancel", 0.0, 0.0));
    exec(&mut w, "tool.line");
    w.input(ev("down", 6100.0, y));
    w.input(ev("move", 6100.0, y + 100.0));
    w.input(ev("down", 6100.0, y + 100.0));
    w.input(ev("cancel", 0.0, 0.0));
    exec(&mut w, "tool.select");
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    let dots: Vec<P> = doc.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).filter(|p| p[0] > 5990.0).collect();
    eprintln!("P6 Punkte {dots:?}");
    let hv = w.input(ev("move", 6100.0, y)).hover;
    let kinds: Vec<String> = hv.iter().map(|i| w.session.as_ref().unwrap().doc(PAGE).unwrap().obj(*i).unwrap().raw_kind()).collect();
    w.input(ev("down", 6100.0, y));
    w.input(ev("move", 6130.0, y + 30.0));
    w.input(ev("up", 6130.0, y + 30.0));
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    let dots1: Vec<P> = doc.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).filter(|p| p[0] > 5990.0).collect();
    assert!(kinds.iter().all(|k| k == "Line"), "auf dem Abzweigpunkt zeigt der Hover die Leitung: {kinds:?}");
    eprintln!("P6 Hover {kinds:?} Punkte nachher {dots1:?} Leitungen {:?}", lines(&w).into_iter().filter(|(_, l)| l[0] > 5990.0).collect::<Vec<_>>());
}

/// P7: Knick ziehen (zwei Leitungen), eine Rasterzeile quer, tol 5
#[test]
fn p7_corner_drag_one_grid_line() {
    let mut w = open("p7");
    let t = 5.0;
    let evt = |k: &str, x: f64, y: f64| InputEv { tol: t, ..ev(k, x, y) };
    put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    put_line(&mut w, [5900.0, 6104.0], [5900.0, 6204.0]);
    w.input(evt("down", 5850.0, 6104.0));
    w.input(evt("up", 5850.0, 6104.0));
    w.input(evt("down", 5900.0, 6104.0));
    w.input(evt("move", 5905.0, 6110.0));
    let mv = w.input(evt("move", 5910.0, 6114.0));
    eprintln!("P7 Fang {:?}", mv.snap);
    w.input(evt("up", 5910.0, 6114.0));
    let ls: Vec<_> = lines(&w).into_iter().filter(|(_, l)| l[0] >= 5799.0 && l[1] > 6000.0).collect();
    eprintln!("P7 Leitungen {ls:?}");
    assert!(ls.iter().any(|(_, l)| near([l[0], l[1]], [5910.0, 6114.0], 0.01) || near([l[2], l[3]], [5910.0, 6114.0], 0.01)), "Knick klebt am alten Ort");
}

/// P8: Hover auf einem Stich, der mitten auf einer Schiene endet (T ohne Punkt)
#[test]
fn p8_hover_t_without_dot() {
    let mut w = open("p8");
    put_line(&mut w, [6000.0, 6004.0], [6200.0, 6004.0]);
    put_line(&mut w, [6100.0, 6004.0], [6100.0, 6104.0]);
    let out = w.input(ev("move", 6100.0, 6054.0));
    eprintln!("P8 Hover {:?} Text {:?} Marken {:?}", out.hover, out.hover_text, out.hover_marks.iter().map(|m| (m.p, m.kind)).collect::<Vec<_>>());
}

/// P9: Stich quer über die Schiene hinaus verschieben (Nulllänge)
#[test]
fn p9_slide_zero_length() {
    let mut w = open("p9");
    put_line(&mut w, [6000.0, 6004.0], [6200.0, 6004.0]);
    put_line(&mut w, [6100.0, 6004.0], [6100.0, 6104.0]);
    let m = put_line(&mut w, [6100.0, 6104.0], [6150.0, 6104.0]);
    let s = w.session.as_ref().unwrap();
    let plan = s.plan_move_attached_slots(PAGE, &[m], [20.0, -100.0], &mscore::tools::follow_route);
    eprintln!("P9 Plan change {:?} add {:?}", plan.change, plan.add);
    let s = w.session.as_mut().unwrap();
    s.move_with_wires_slots(PAGE, &[m], [20.0, -100.0], &mscore::tools::follow_route, true);
    eprintln!("P9 nachher {:?}", lines(&w).into_iter().filter(|(_, l)| l[0] > 5990.0).collect::<Vec<_>>());
}

/// P10: Einbinden mit Abzweig zwischen den Anschlüssen: die Leitung bleibt ganz, das Gerät sitzt darauf
#[test]
fn p10_keep_bridges_device() {
    let mut w = open("p10");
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

/// Alles anschliessen (auto.page): ein Gerät unter einer Schiene bekommt einen Abzweig auf die Schiene vorgeschlagen, Enter
/// (auto.accept) zieht ihn mit Verbindungspunkt.
#[test]
fn connect_all_proposes_a_branch_to_the_rail() {
    let mut w = open("connectall");
    start_place(&mut w, "schliesser");
    let n0 = count(&w);
    w.input(InputEv { alt: true, ..ev("down", FAR[0], FAR[1]) });
    let pins = pins_in(&w, &(n0..count(&w)).collect::<Vec<_>>());
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    exec(&mut w, "tool.select");
    let rail_y = top[1] + 40.0;
    put_line(&mut w, [top[0] - 200.0, rail_y], [top[0] + 200.0, rail_y]);
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    assert!(r.ok, "{}", r.message);
    let links = r.auto_links.clone().expect("Vorschläge").1;
    assert!(
        links.iter().any(|l| (l[0] - top[0]).abs() < 0.01 && (l[1] - top[1]).abs() < 0.01 && (l[3] - rail_y).abs() < 0.01
            || (l[2] - top[0]).abs() < 0.01 && (l[3] - top[1]).abs() < 0.01 && (l[1] - rail_y).abs() < 0.01),
        "Abzweig vom oberen Anschluss auf die Schiene: {links:?}"
    );
    let before = lines(&w).len();
    assert!(exec(&mut w, "auto.accept").ok);
    assert!(lines(&w).len() > before, "Leitung gezogen");
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    assert!(doc.objects.iter().any(|o| o.raw_kind() == "Point" && o.raw_nums("pt").is_some_and(|v| (v[0] - top[0]).abs() < 0.01 && (v[1] - rail_y).abs() < 0.01)), "Verbindungspunkt auf der Schiene");
}

/// Klemmen-Werkzeug auf einer Leitung: die Klemme (ein Anschluss in der Mitte, weiss gefüllter Kreis) sitzt auf der Leitung und
/// ist damit verbunden; gezeichnet wird sie über der Leitung, auch wenn die Leitung später kommt (die Füllung deckt sie ab).
#[test]
fn terminal_tool_sits_in_the_wire_and_covers_it() {
    let mut w = open("termbind");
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
    let items = w.page_items(PAGE);
    let pos = |o: usize| items.iter().position(|it| it.obj == Some(id(&w, o))).unwrap();
    let term = *sel.iter().find(|i| items.iter().any(|it| it.obj == Some(id(&w, **i)))).unwrap();
    assert!(pos(wire) < pos(term) && pos(later) < pos(term), "Leitungen unter der Klemme");
}

#[test]
#[ignore]
fn probe_terminal_symbol_prims() {
    let mut w = open("termprobe");
    for id in ["ETX001", "ETX002"] {
        if let Some(info) = w.book.find(id) {
            let sym = w.book.symbol(&info.path).unwrap();
            eprintln!("{id} {} kind {:?} pins {:?}", info.name, sym.kind(), sym.pins());
            for p in msformat::draw::symbol_prims_ops(&sym, [0.0, 0.0], &[]) {
                eprintln!("  {:?}", p);
            }
        }
    }
}

#[test]
#[ignore]
fn probe_term_plan() {
    let mut w = open("termplanprobe");
    let r = mscore::terms::term_plan(&mut w, None);
    eprintln!("term.plan: {} changed {:?}", r.message, r.changed);
}

/// Schriftfeld: Hover über ein Feld (Projekt, Blatttitel …) zeigt es mit Namen und Wert, ein Klick öffnet die passende Angabe.
#[test]
fn title_block_fields_show_and_open_their_dialog() {
    let mut w = open("formfields");
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    let find = |key: &str| doc.objects.iter().position(|o| o.raw_kind().starts_with("Feld") && o.raw_get("kind").is_some_and(|k| k.trim() == key)).expect(key);
    let (pro, tit) = (find("Pro_1"), find("Pge_tit_0"));
    let items = w.page_items(PAGE);
    let center = |o: usize| {
        let it = items.iter().find(|it| it.obj == Some(id(&w, o))).unwrap();
        let r = msproject::geom::prim_bbox(&it.prim);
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
        assert!(w.selection.is_empty(), "das Formular wird nicht gewählt");
    }
}

/// Schriftfeld direkt ändern: das Datum (Erstellt am) des Blatts und ein freies Feld wie „Gepr.“ (auf allen Blättern).
#[test]
fn title_block_date_and_free_field_can_be_changed() {
    let mut w = open("formedit");
    let field = |w: &Workspace, page: i64, key: &str| {
        let doc = w.session.as_ref().unwrap().doc(page).unwrap();
        doc.objects
            .iter()
            .filter(|o| o.raw_kind().starts_with("Feld") && o.raw_get("kind").is_some_and(|k| k.trim() == key))
            .map(|o| (o.raw_nums("rect").unwrap(), o.text().unwrap_or_default()))
            .collect::<Vec<_>>()
    };
    // Datum: Klick auf das Feld meldet es als änderbar
    let (r, _) = field(&w, PAGE, "Pge_cre_dd.MM.yy")[0].clone();
    let c = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
    w.input(ev("down", c[0], c[1]));
    let up = w.input(ev("up", c[0], c[1]));
    let f = up.edit_field.expect("Datum lässt sich direkt ändern");
    assert!(f.key.starts_with("Pge_cre"));
    let res = mscore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld={};wert=01.02.25", f.key)));
    assert!(res.ok, "{}", res.message);
    assert_eq!(field(&w, PAGE, "Pge_cre_dd.MM.yy")[0].1, "01.02.25");
    assert!(!mscore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld={};wert=gestern", f.key))).ok, "kein Datum: Fehler");
    // freies Feld (Kennung 0): alle Blätter mit diesem Feld bekommen den Wert
    let free = field(&w, PAGE, "0");
    let (fr, _) = free.iter().find(|(_, t)| t.trim().is_empty()).cloned().expect("ein leeres freies Feld (z. B. Gepr.)");
    let res = mscore::exec_arg(&mut w, "form.field", Some(&format!("blatt={PAGE};feld=0;rect={},{},{},{};wert=AW", fr[0], fr[1], fr[2], fr[3])));
    assert!(res.ok, "{}", res.message);
    for pg in [10, 11, 12] {
        assert!(field(&w, pg, "0").iter().any(|(r, t)| (r[0] - fr[0]).abs() < 0.6 && (r[1] - fr[1]).abs() < 0.6 && t == "AW"), "Blatt {pg}");
    }
    assert!(mscore::exec(&mut w, "edit.undo").ok);
    assert!(field(&w, PAGE, "0").iter().any(|(r, t)| (r[0] - fr[0]).abs() < 0.6 && t.trim().is_empty()), "Rückgängig");
}
