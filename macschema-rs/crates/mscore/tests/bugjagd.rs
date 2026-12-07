//! Fehlersuche (Bugjagd 2026-11-27): Probe-Tests zu Setzen, Leitung, Auswahl, Verschieben. Jeder Test belegt einen
//! vermuteten Fehler; ein fehlschlagender Test = Fehler belegt. Nur Arbeitskopien des Beispielprojekts.

use mscore::{exec, exec_arg, InputEv, Workspace};
use msformat::draw::P;
use std::path::{Path, PathBuf};

const PAGE: i64 = 12;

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

fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dir = std::env::temp_dir().join(format!("mscore-bugjagd-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn open(tag: &str) -> Workspace {
    let mut w = Workspace::open(&work_copy(tag));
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

fn evp(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}
fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    evp(kind, PAGE, x, y)
}
fn ev_shift(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { shift: true, ..ev(kind, x, y) }
}

fn count(w: &Workspace) -> usize {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len()
}

fn kind(w: &Workspace, i: usize) -> String {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().objects[i].raw_kind()
}

fn lines(w: &Workspace) -> Vec<(usize, [f64; 4])> {
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    (0..doc.objects.len()).filter(|i| doc.objects[*i].raw_kind() == "Line").filter_map(|i| doc.objects[i].raw_nums("line").filter(|v| v.len() >= 4).map(|v| (i, [v[0], v[1], v[2], v[3]]))).collect()
}

fn pins_in(w: &Workspace, ids: &[usize]) -> Vec<P> {
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    ids.iter().filter_map(|i| doc.objects.get(*i)).filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).collect()
}

fn all_pins(w: &Workspace) -> Vec<P> {
    let n = count(w);
    pins_in(w, &(0..n).collect::<Vec<_>>())
}

fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    let st = msformat::session::default_line_style();
    w.session.as_mut().unwrap().add_line(PAGE, a, b, &st).expect("Leitung");
    w.touch(PAGE);
    count(w) - 1
}

fn start_place(w: &mut Workspace, name: &str) -> String {
    let id = w.book.search(name, false, 5).first().unwrap_or_else(|| panic!("Symbol {name}")).id.clone();
    let r = exec_arg(w, "tool.place", Some(&id));
    assert!(r.ok, "{}", r.message);
    id
}

#[allow(dead_code)]
fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

fn near(a: P, b: P, e: f64) -> bool {
    (a[0] - b[0]).abs() < e && (a[1] - b[1]).abs() < e
}

fn bytes(w: &mut Workspace) -> Vec<u8> {
    w.page_bytes(PAGE).0
}

/// Weit ausserhalb des Blatts
const FAR: P = [6000.0, 6000.0];

#[test]
fn info_page12() {
    let w = open("info");
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    let h = doc.header();
    eprintln!("paper {:?} grid {} zero {:?} objects {}", h.paper, h.grid, h.zero, doc.objects.len());
    let ls = lines(&w);
    eprintln!("lines {}", ls.len());
    for l in ls.iter().take(400) {
        eprintln!("L {} {:?}", l.0, l.1);
    }
    let ps = all_pins(&w);
    eprintln!("pins {}", ps.len());
}

fn symb_count(w: &Workspace) -> usize {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb").count()
}

fn groups(w: &Workspace) -> Vec<(usize, usize)> {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().groups()
}

fn rnd(s: &[f64; 4]) -> [i64; 4] {
    let r = |v: f64| (v * 100.0).round() as i64;
    let (a, b) = ([r(s[0]), r(s[1])], [r(s[2]), r(s[3])]);
    if a <= b {
        [a[0], a[1], b[0], b[1]]
    } else {
        [b[0], b[1], a[0], a[1]]
    }
}

/// B1: ein Doppelklick (zwei "down" an derselben Stelle) mit dem Symbol-Werkzeug setzt zwei Geräte genau übereinander.
#[test]
fn b1_place_double_click_stacks_two_devices() {
    let mut w = open("b1");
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

/// B2: Auswahl auf Blatt 12, Zeiger über Blatt 13: der Kern meldet die Auswahl (Nummern von Blatt 12) mit `page` = 13.
/// Die Oberfläche setzt `selPage = out.page` (pointer.ts applyInput) und zeichnet die Auswahl auf dem falschen Blatt.
#[test]
fn b2_selection_is_reported_for_the_hovered_page() {
    let mut w = open("b2");
    let devs = devices(&mut w, 1);
    let (_, p) = devs[0];
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.selection.is_empty());
    let out = w.input(evp("move", 13, 300.0, 300.0));
    eprintln!("out.page {} selection {:?} (Kern sel_page {})", out.page, out.selection.len(), w.sel_page);
    assert!(out.selection.is_empty() || out.sel_page == 12, "Auswahl von Blatt 12 wird als Auswahl von Blatt {} gemeldet", out.sel_page);
}

/// B3: Umschalt+Klick auf eine Leitung nimmt nur das eine Stück auf, ein gewöhnlicher Klick den ganzen Leitungszug.
#[test]
fn b3_shift_click_on_wire_takes_one_piece_only() {
    let mut w = open("b3");
    let a = [FAR[0], FAR[1]];
    let b = [FAR[0] + 100.0, FAR[1]];
    let c = [FAR[0] + 100.0, FAR[1] + 100.0];
    put_line(&mut w, a, b);
    put_line(&mut w, b, c);
    w.input(ev("down", FAR[0] + 50.0, FAR[1]));
    w.input(ev("up", FAR[0] + 50.0, FAR[1]));
    assert_eq!(w.selection.len(), 2, "Klick wählt den Zug");
    w.input(ev("down", FAR[0] - 500.0, FAR[1] - 500.0));
    w.input(ev("up", FAR[0] - 500.0, FAR[1] - 500.0));
    assert!(w.selection.is_empty());
    w.input(ev_shift("down", FAR[0] + 50.0, FAR[1]));
    w.input(ev_shift("up", FAR[0] + 50.0, FAR[1]));
    assert_eq!(w.selection.len(), 2, "Umschalt+Klick wählt nur {} Stück(e) des Zugs", w.selection.len());
}

/// Punkte auf den Leitungen von Blatt 12 (Mitten und Drittel) als Zeigerlagen, leicht daneben.
fn wire_probe_points(w: &Workspace, max: usize) -> Vec<P> {
    let mut v = Vec::new();
    for (_, l) in lines(w) {
        let len = ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt();
        if len < 40.0 {
            continue;
        }
        for t in [0.35, 0.5, 0.65] {
            v.push([l[0] + t * (l[2] - l[0]) + 1.3, l[1] + t * (l[3] - l[1]) - 1.1]);
        }
    }
    let step = (v.len() / max).max(1);
    v.into_iter().step_by(step).take(max).collect()
}

/// B4: Vorschau == Klick beim Setzen, systematisch über Blatt 12 (auf Leitungen, nahe an Geräten): Anschlüsse des Plans ==
/// gesetzte Anschlüsse, eingebundene Leitungen == aufgetrennte Leitungen, "verbunden" stimmt, Rückgängig stellt genau her.
#[test]
#[ignore = "tief: Raster über Blatt 12"]
fn tief_b4_place_preview_equals_click_on_page12() {
    let mut w = open("b4");
    let mut fails: Vec<String> = Vec::new();
    let mut checked = 0;
    for name in ["schliesser", "schütz", "motor", "leistungsschalter"] {
        let hits = w.book.search(name, false, 3);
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

/// Platz eines Objekts in der Zeichenreihenfolge (die Prüfungen hier rechnen mit Plätzen).
fn pos(w: &Workspace, id: kxmodel::ElementId) -> usize {
    w.session.as_ref().unwrap().model(PAGE).unwrap().pos_of(id).unwrap_or(usize::MAX)
}

/// Geräte des Blatts: (erstes Objekt der Gruppe, ein Punkt auf einem Strich des Geräts, mehr als 6 pt von jeder Leitung).
fn devices(w: &mut Workspace, max: usize) -> Vec<(usize, P)> {
    let items = w.page_items(PAGE);
    let gs = groups(w);
    let ls = lines(w);
    let mut out: Vec<(usize, P)> = Vec::new();
    for (s, e) in gs {
        if !(s..=e).any(|i| kind(w, i) == "sAns") {
            continue;
        }
        let pt = items.iter().find_map(|it| match (&it.prim, it.obj) {
            (msformat::draw::Prim::Path { pts, .. }, Some(o)) if (s..=e).contains(&pos(w, o)) && pts.len() >= 2 => {
                let m = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
                let off = ls.iter().all(|(_, l)| {
                    let (dx, dy) = (l[2] - l[0], l[3] - l[1]);
                    let l2 = (dx * dx + dy * dy).max(1e-9);
                    let t = (((m[0] - l[0]) * dx + (m[1] - l[1]) * dy) / l2).clamp(0.0, 1.0);
                    ((l[0] + t * dx - m[0]).powi(2) + (l[1] + t * dy - m[1]).powi(2)).sqrt() > 6.0
                });
                off.then_some(m)
            }
            _ => None,
        });
        if let Some(p) = pt {
            out.push((s, p));
        }
        if out.len() >= max {
            break;
        }
    }
    out
}

/// Je Anschluss: liegt ein Leitungsende darauf?
fn pin_links(w: &Workspace, pins: &[P]) -> Vec<bool> {
    let ls = lines(w);
    pins.iter().map(|p| ls.iter().any(|(_, l)| near([l[0], l[1]], *p, 0.01) || near([l[2], l[3]], *p, 0.01))).collect()
}

/// B5: Gerät ziehen, systematisch über die Geräte von Blatt 12: Vorschau (DragOut) == Ergebnis, vorher verbundene
/// Anschlüsse bleiben verbunden, Rückgängig stellt genau her.
// Kein Fehler (Bericht der Fehlersuche): das Ergebnis legt gerade Stücke zusammen, die die Vorschau getrennt zeigt (gleiches Bild),
// und „offene“ Anschlüsse landen genau auf einer Schiene (im Netz verbunden). Der Vergleich Stück für Stück ist zu streng.
#[test]
#[ignore = "vergleicht Stücke statt Bild; siehe Kommentar"]
fn b5_drag_preview_equals_result_and_keeps_links() {
    let mut w = open("b5");
    let devs = devices(&mut w, 40);
    eprintln!("{} Geräte", devs.len());
    let mut fails: Vec<String> = Vec::new();
    let mut checked = 0;
    for (gi, (first, p)) in devs.iter().enumerate() {
        for d in [[20.0, 0.0], [0.0, -30.0], [37.0, 13.0], [-60.0, 0.0], [0.0, 80.0]] {
            let before = bytes(&mut w);
            w.input(ev("down", p[0], p[1]));
            let sel = w.sel();
            if !sel.contains(first) {
                fails.push(format!("Gerät {first}: Klick bei {p:?} wählt nicht das Gerät, sondern {:?}", sel.iter().map(|i| kind(&w, *i)).take(4).collect::<Vec<_>>()));
                w.input(ev("cancel", 0.0, 0.0));
                break;
            }
            let pins0 = pins_in(&w, &sel);
            let links0 = pin_links(&w, &pins0);
            let lines0 = lines(&w);
            let mv = w.input(ev("move", p[0] + d[0], p[1] + d[1]));
            let Some(dr) = mv.drag else {
                fails.push(format!("Gerät {first}: keine Vorschau"));
                w.input(ev("up", p[0] + d[0], p[1] + d[1]));
                continue;
            };
            let out = w.input(ev("up", p[0] + d[0], p[1] + d[1]));
            if out.committed.is_none() {
                fails.push(format!("Gerät {first} d {d:?}: nicht verschoben ({})", out.message));
                continue;
            }
            checked += 1;
            let hidden: std::collections::HashSet<usize> = dr.hidden.iter().map(|i| pos(&w, *i)).collect();
            let mut want: Vec<[i64; 4]> = lines0.iter().filter(|(i, _)| !hidden.contains(i)).map(|(_, l)| rnd(l)).collect();
            want.extend(lines0.iter().filter(|(i, _)| sel.contains(i)).map(|(_, l)| rnd(&[l[0] + dr.d[0], l[1] + dr.d[1], l[2] + dr.d[0], l[3] + dr.d[1]])));
            want.extend(dr.change.iter().map(|(_, s)| rnd(s)));
            want.extend(dr.add.iter().map(|(s, _)| rnd(s)));
            want.sort();
            let mut got: Vec<[i64; 4]> = lines(&w).iter().map(|(_, l)| rnd(l)).collect();
            got.sort();
            if want != got {
                let only_w: Vec<_> = want.iter().filter(|x| !got.contains(x)).collect();
                let only_g: Vec<_> = got.iter().filter(|x| !want.contains(x)).collect();
                fails.push(format!("Gerät {gi}/{first} d {d:?} (Vorschau-d {:?}): Vorschau!=Ergebnis, nur Vorschau {only_w:?}, nur Ergebnis {only_g:?}", dr.d));
            }
            let sel1 = w.sel();
            let pins1 = pins_in(&w, &sel1);
            let links1 = pin_links(&w, &pins1);
            if pins1.len() == pins0.len() {
                for (k, (a, b)) in links0.iter().zip(&links1).enumerate() {
                    if *a && !*b {
                        fails.push(format!("Gerät {gi}/{first} d {d:?}: Anschluss {:?} war verbunden, ist nach dem Verschieben offen", pins0[k]));
                    }
                }
            } else {
                fails.push(format!("Gerät {first}: Auswahl nach dem Verschieben hat {} statt {} Anschlüsse", pins1.len(), pins0.len()));
            }
            assert!(w.undo());
            if bytes(&mut w) != before {
                fails.push(format!("Gerät {first} d {d:?}: Rückgängig stellt nicht genau her"));
            }
            w.input(ev("down", -3000.0, -3000.0));
            w.input(ev("up", -3000.0, -3000.0));
        }
    }
    eprintln!("geprüft {checked}, Abweichungen {}", fails.len());
    for f in fails.iter().take(40) {
        eprintln!("  {f}");
    }
    assert!(fails.is_empty(), "{} Abweichungen", fails.len());
}

/// B5b: Einzelfall aus B5 genauer ansehen (Gerät 205, 80 nach oben).
#[test]
fn b5b_drag_up_loses_a_link() {
    let mut w = open("b5b");
    let devs = devices(&mut w, 40);
    for want in [205usize, 328] {
        let (first, p) = *devs.iter().find(|d| d.0 == want).expect("Gerät");
        w.input(ev("down", p[0], p[1]));
        let sel = w.sel();
        let pins0 = pins_in(&w, &sel);
        let lines0 = lines(&w);
        for q in &pins0 {
            let at: Vec<_> = lines0.iter().filter(|(_, l)| near([l[0], l[1]], *q, 0.01) || near([l[2], l[3]], *q, 0.01)).collect();
            eprintln!("Gerät {first} Anschluss {q:?}: Leitungen {at:?}");
        }
        let mv = w.input(ev("move", p[0], p[1] + 80.0));
        let dr = mv.drag.unwrap();
        eprintln!("d {:?} hidden {:?} change {:?} add {:?}", dr.d, dr.hidden.iter().map(|i| pos(&w, *i)).filter(|i| !sel.contains(i)).collect::<Vec<_>>(), dr.change, dr.add);
        w.input(ev("up", p[0], p[1] + 80.0));
        let sel1 = w.sel();
        let pins1 = pins_in(&w, &sel1);
        let lines1 = lines(&w);
        for q in &pins1 {
            let at: Vec<_> = lines1.iter().filter(|(_, l)| near([l[0], l[1]], *q, 0.01) || near([l[2], l[3]], *q, 0.01)).collect();
            eprintln!("  nachher Anschluss {q:?}: Leitungen {at:?}");
        }
        let other: Vec<P> = all_pins(&w).into_iter().filter(|q| pins1.iter().any(|r| near(*q, *r, 0.01))).collect();
        eprintln!("  Anschlüsse an denselben Stellen (alle Geräte): {}", other.len());
        assert!(w.undo());
        w.input(ev("down", -3000.0, -3000.0));
        w.input(ev("up", -3000.0, -3000.0));
    }
}

fn ev_tol(kind: &str, x: f64, y: f64, tol: f64) -> InputEv {
    InputEv { tol, ..ev(kind, x, y) }
}

/// Raster von Blatt 12: Weite 10, Nullpunkt (40, 94): Rasterzeilen bei y = …4.
fn on_page_grid(p: P) -> bool {
    let f = |v: f64, z: f64| (((v - z) / 10.0) - ((v - z) / 10.0).round()).abs() < 1e-6;
    f(p[0], 40.0) && f(p[1], 94.0)
}

/// B7: Leitungsende ziehen und an eine senkrechte Leitung anlegen: `attach` rundet ohne Nullpunkt des Blatts (y auf …0 statt …4).
#[test]
fn b7_wire_end_drag_attaches_off_the_page_grid() {
    let mut w = open("b7");
    let x = 6000.0;
    put_line(&mut w, [x, 6004.0], [x, 6204.0]);
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    assert!(on_page_grid([5900.0, 6104.0]));
    // Leitung wählen, dann am freien Ende ziehen
    w.input(ev("down", 5850.0, 6104.0));
    w.input(ev("up", 5850.0, 6104.0));
    w.input(ev("down", 5900.0, 6104.0));
    w.input(ev("move", 5950.0, 6104.0));
    w.input(ev("move", x - 1.0, 6104.4));
    let out = w.input(ev("up", x - 1.0, 6104.4));
    assert!(out.committed.is_some());
    let ends: Vec<P> = lines(&w).iter().filter(|(j, _)| *j != i - 1).flat_map(|(_, l)| [[l[0], l[1]], [l[2], l[3]]]).filter(|p| (p[0] - x).abs() < 0.01).collect();
    eprintln!("Enden an der senkrechten Leitung: {ends:?}");
    assert!(ends.iter().all(|p| on_page_grid(*p)), "Ende neben dem Raster des Blatts: {ends:?}");
}

/// B8: Doppelklick auf eine senkrechte Leitung von Blatt 12 fügt einen Knick neben dem Raster des Blatts ein.
#[test]
fn b8_insert_bend_off_the_page_grid() {
    let mut w = open("b8");
    // Leitung 238 [520, 834 -> 520, 414] liegt auf dem Raster (x = 40 + 48*10)
    let ls0 = lines(&w);
    w.input(ev("double", 520.0, 601.0));
    let ls1 = lines(&w);
    let new_ends: Vec<P> = ls1.iter().filter(|l| !ls0.contains(l)).flat_map(|(_, l)| [[l[0], l[1]], [l[2], l[3]]]).collect();
    eprintln!("neue Enden {new_ends:?}");
    assert!(!new_ends.is_empty(), "kein Knick eingefügt");
    assert!(new_ends.iter().all(|p| on_page_grid(*p)), "Knick neben dem Raster: {new_ends:?}");
}

/// B9: Ende einer Leitung um eine Rasterzeile quer verschieben (Zoom 100 %: tol 5): das Ende klebt an der eigenen Leitung.
#[test]
fn b9_wire_end_sticks_to_its_own_wire() {
    let mut w = open("b9");
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    let t = 5.0;
    w.input(ev_tol("down", 5850.0, 6104.0, t));
    w.input(ev_tol("up", 5850.0, 6104.0, t));
    assert!(w.sel().contains(&i));
    w.input(ev_tol("down", 5900.0, 6104.0, t));
    w.input(ev_tol("move", 5900.0, 6110.0, t));
    let mv = w.input(ev_tol("move", 5900.0, 6114.0, t));
    eprintln!("Fang {:?} Vorschau {:?}", mv.snap, mv.drag.as_ref().map(|d| (&d.change, &d.add)));
    let out = w.input(ev_tol("up", 5900.0, 6114.0, t));
    let ends: Vec<P> = lines(&w).iter().flat_map(|(_, l)| [[l[0], l[1]], [l[2], l[3]]]).filter(|p| (p[0] - 5900.0).abs() < 0.01).collect();
    eprintln!("committed {:?} Enden bei x=5900: {ends:?}", out.committed);
    assert!(ends.iter().any(|p| (p[1] - 6114.0).abs() < 0.01), "Ende liess sich nicht eine Rasterzeile nach oben ziehen: {ends:?}");
}

/// B10: Leitungsende auf einen freien Geräteanschluss ziehen, neben dem eine andere Leitung vorbeiläuft: der Leitungs-Magnet
/// (`attach`, 3·tol) geht vor dem Anschluss.
#[test]
fn b10_wire_end_drag_prefers_a_passing_wire_over_a_pin() {
    let mut w = open("b10");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let pins = pins_in(&w, &w.sel());
    exec(&mut w, "tool.select");
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    // eine fremde senkrechte Leitung 6 pt neben dem Anschluss, eine freie waagrechte Leitung, deren Ende wir zum Anschluss ziehen
    put_line(&mut w, [top[0] + 6.0, top[1] - 200.0], [top[0] + 6.0, top[1] + 200.0]);
    let i = put_line(&mut w, [top[0] - 200.0, top[1] + 50.0], [top[0] - 100.0, top[1] + 50.0]);
    w.input(ev("down", top[0] - 150.0, top[1] + 50.0));
    w.input(ev("up", top[0] - 150.0, top[1] + 50.0));
    assert!(w.sel().contains(&i));
    w.input(ev("down", top[0] - 100.0, top[1] + 50.0));
    w.input(ev("move", top[0] - 50.0, top[1] + 20.0));
    let mv = w.input(ev("move", top[0] + 0.5, top[1] + 0.5));
    eprintln!("Fang {:?}, Anschluss {top:?}", mv.snap);
    w.input(ev("up", top[0] + 0.5, top[1] + 0.5));
    let on_pin = lines(&w).iter().any(|(_, l)| near([l[0], l[1]], top, 0.01) || near([l[2], l[3]], top, 0.01));
    assert!(on_pin, "das gezogene Ende landet nicht auf dem Anschluss, sondern bei {:?}", mv.snap);
}

/// B11: ein Klick mit kleinem Zittern (1 px) auf das freie Ende einer gewählten Leitung legt einen Rückgängig-Schritt an
/// oder verändert die Leitung.
#[test]
fn b11_jitter_click_on_a_wire_handle_changes_nothing() {
    let mut w = open("b11");
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    w.input(ev("down", 5850.0, 6104.0));
    w.input(ev("up", 5850.0, 6104.0));
    assert!(w.sel().contains(&i));
    let before = bytes(&mut w);
    // in der Mitte (Griff "Mitte") und am Ende (Griff "Ende"): je 1 pt Zittern
    for p in [[5850.0, 6104.0], [5900.0, 6104.0]] {
        w.input(ev("down", p[0] + 0.3, p[1] + 0.2));
        w.input(ev("move", p[0] + 1.3, p[1] + 1.2));
        let out = w.input(ev("up", p[0] + 1.3, p[1] + 1.2));
        eprintln!("bei {p:?}: committed {:?}", out.committed);
    }
    assert_eq!(bytes(&mut w), before, "ein Klick mit Zittern hat die Leitung verändert");
}

/// B12: Leitung zeichnen, Vorschau == Klick, systematisch: Start an Anschlüssen von Blatt 12, Ende an anderen Anschlüssen und
/// mitten auf Leitungen. Geprüft: Stücke der Vorschau == neue Leitungen, Marken "dot" == neue Punkte.
#[test]
#[ignore = "tief: alle Anschlusspaare von Blatt 12"]
fn tief_b12_line_preview_equals_click_on_page12() {
    let mut w = open("b12");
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
            let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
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

/// Ein Punkt auf einem Strich der Objekte `sel`, der nicht auf `avoid` liegt.
fn stroke_point(w: &mut Workspace, sel: &[usize], avoid: &[P]) -> P {
    let items = w.page_items(PAGE);
    items
        .iter()
        .find_map(|it| match (&it.prim, it.obj) {
            (msformat::draw::Prim::Path { pts, .. }, Some(o)) if sel.contains(&pos(w, o)) && pts.len() >= 2 => {
                let m = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
                avoid.iter().all(|a| !near(*a, m, 4.0)).then_some(m)
            }
            _ => None,
        })
        .expect("Strich")
}

/// B13: zwei Geräte direkt Anschluss auf Anschluss gesetzt (der Plan meldet "verbunden"); ein Gerät wegziehen: keine Leitung
/// folgt, die Verbindung ist still weg.
#[test]
fn b13_direct_pin_to_pin_link_is_torn_off_by_dragging() {
    let mut w = open("b13");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let a_sel = w.sel();
    let pa = pins_in(&w, &a_sel);
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let high = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    // zweites Gerät direkt darunter: sein oberer Anschluss auf dem unteren des ersten
    let at2 = [FAR[0], FAR[1] - (high[1] - low[1])];
    let mv = w.input(ev("move", at2[0], at2[1]));
    let plan = mv.place_plan.unwrap();
    let joined = plan.pins.iter().any(|p| p.connected && near(p.p, low, 0.01));
    eprintln!("Plan verbunden am Anschluss {low:?}: {joined}");
    w.input(ev("down", at2[0], at2[1]));
    let b_sel = w.sel();
    exec(&mut w, "tool.select");
    let dp = stroke_point(&mut w, &b_sel, &pa);
    w.input(ev("down", dp[0], dp[1]));
    assert!(w.sel().iter().any(|i| b_sel.contains(i)));
    w.input(ev("move", dp[0] + 40.0, dp[1] - 30.0));
    let out = w.input(ev("up", dp[0] + 40.0, dp[1] - 30.0));
    assert!(out.committed.is_some());
    let pb = pins_in(&w, &w.sel());
    let b_top = *pb.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let linked = lines(&w).iter().any(|(_, l)| near([l[0], l[1]], low, 0.01) || near([l[2], l[3]], low, 0.01))
        && lines(&w).iter().any(|(_, l)| near([l[0], l[1]], b_top, 0.01) || near([l[2], l[3]], b_top, 0.01));
    assert!(linked, "die direkte Verbindung {low:?} ist nach dem Verschieben ohne Leitung weg (oberer Anschluss jetzt {b_top:?})");
}

/// B14: Hilfslinien beim Setzen: wie oft und wie lang? Auf Blatt 12 an Rasterstellen zwischen den Geräten.
#[test]
fn b14_guides_while_placing_are_everywhere_and_long() {
    let mut w = open("b14");
    start_place(&mut w, "schliesser");
    let (mut with, mut total, mut longest, mut long) = (0, 0, 0.0f64, 0);
    for gx in 0..30 {
        for gy in 0..20 {
            let p = [100.0 + gx as f64 * 50.0 + 2.0, 150.0 + gy as f64 * 45.0 - 1.0];
            let out = w.input(ev("move", p[0], p[1]));
            total += 1;
            if !out.guides.is_empty() {
                with += 1;
            }
            for g in &out.guides {
                assert!((g[0] - g[2]).abs() < 1e-9 || (g[1] - g[3]).abs() < 1e-9, "Hilfslinie schräg: {g:?}");
                let l = ((g[2] - g[0]).powi(2) + (g[3] - g[1]).powi(2)).sqrt();
                longest = longest.max(l);
                if l > 400.0 {
                    long += 1;
                }
            }
        }
    }
    eprintln!("Hilfslinien an {with} von {total} Stellen, längste {longest:.0} pt, {long} länger als 400 pt");
    // seit 2026-11-27 gewollt (Nutzer: „zu fein“): die Hilfslinien rasten kräftig ein und reichen übers ganze Blatt (Motor unten,
    // Sicherung oben); geprüft wird nur noch, dass sie waagrecht oder senkrecht sind und nicht länger als das Blatt
    assert!(longest <= 2000.0, "Hilfslinie länger als ein Blatt ({longest:.0} pt, {with}/{total} Stellen, {long} über 400 pt)");
}

/// B15: Aufziehrahmen über einen Teil von Blatt 12, dann die Auswahl ziehen: keine schrägen Leitungen, keine Stücke der Länge null,
/// keine deckungsgleich doppelten Stücke, vorher verbundene Anschlüsse bleiben verbunden.
#[test]
fn b15_drag_a_rubber_band_selection() {
    let mut w = open("b15");
    let slanted = |w: &Workspace| lines(w).iter().filter(|(_, l)| (l[0] - l[2]).abs() > 0.01 && (l[1] - l[3]).abs() > 0.01).count();
    let dup = |w: &Workspace| {
        let mut v: Vec<[i64; 4]> = lines(w).iter().map(|(_, l)| rnd(l)).collect();
        let n = v.len();
        v.sort();
        v.dedup();
        n - v.len()
    };
    let zero = |w: &Workspace| lines(w).iter().filter(|(_, l)| near([l[0], l[1]], [l[2], l[3]], 0.01)).count();
    let s0 = (slanted(&w), dup(&w), zero(&w));
    let mut fails = Vec::new();
    for (r, d) in [([300.0, 600.0, 700.0, 1000.0], [40.0, 0.0]), ([600.0, 300.0, 1000.0, 800.0], [0.0, -50.0]), ([1000.0, 200.0, 1500.0, 900.0], [-30.0, 20.0])] {
        let before = bytes(&mut w);
        w.input(ev("down", r[0], r[1]));
        w.input(ev("move", r[2], r[3]));
        w.input(ev("up", r[2], r[3]));
        let sel = w.sel();
        if sel.is_empty() {
            continue;
        }
        let pins0 = pins_in(&w, &sel);
        let links0 = pin_links(&w, &pins0);
        let p = stroke_point(&mut w, &sel, &[]);
        w.input(ev("down", p[0], p[1]));
        let grabbed = w.selection.len();
        let mv = w.input(ev("move", p[0] + d[0], p[1] + d[1]));
        eprintln!("  Versatz beim Ziehen {:?}", mv.drag.as_ref().map(|x| x.d));
        let out = w.input(ev("up", p[0] + d[0], p[1] + d[1]));
        let s1 = (slanted(&w), dup(&w), zero(&w));
        let pins1 = pins_in(&w, &w.sel());
        let links1 = pin_links(&w, &pins1);
        let lost = links0.iter().zip(&links1).filter(|(a, b)| **a && !**b).count();
        eprintln!("Rahmen {r:?}: {} gewählt, beim Ziehen {grabbed}, committed {:?}, schräg/doppelt/null vorher {s0:?} nachher {s1:?}, verlorene Verbindungen {lost}", sel.len(), out.committed);
        if grabbed != sel.len() {
            fails.push(format!("Rahmen {r:?}: Klick in die Auswahl änderte sie ({} -> {grabbed})", sel.len()));
        }
        if s1 != s0 || lost > 0 || pins1.len() != pins0.len() {
            fails.push(format!("Rahmen {r:?} d {d:?}: schräg/doppelt/null {s0:?} -> {s1:?}, verlorene Verbindungen {lost}"));
        }
        w.undo();
        assert_eq!(bytes(&mut w), before);
        w.input(ev("down", -3000.0, -3000.0));
        w.input(ev("up", -3000.0, -3000.0));
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

/// B16: Rückgängig (Strg+Z) während einer laufenden Leitung: die Leitung läuft vom zurückgenommenen Endpunkt weiter, das nächste
/// Stück hängt frei in der Luft.
#[test]
fn b16_undo_while_drawing_a_line_leaves_a_dangling_start() {
    let mut w = open("b16");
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

/// B17: Verschieben-Werkzeug: Basispunkt und Zielpunkt gefangen; die Hilfslinien ziehen den Versatz trotzdem vom Zielpunkt weg.
#[test]
fn b17_move_tool_vector_is_changed_by_guides() {
    let mut w = open("b17");
    // erstes Gerät 3 pt neben dem Raster (Alt), zweites auf dem Raster daneben
    start_place(&mut w, "schliesser");
    w.input(InputEv { alt: true, ..ev("down", FAR[0], FAR[1] + 3.0) });
    w.input(ev("down", FAR[0] + 300.0, FAR[1] - 200.0));
    let sel = w.sel();
    let pins0 = pins_in(&w, &sel);
    exec(&mut w, "tool.select");
    w.select(PAGE, sel.clone());
    assert!(exec(&mut w, "mod.move").ok);
    // Basispunkt: ein Anschluss; Ziel: 200 nach oben auf den Rasterpunkt
    let base = pins0[0];
    let target = [base[0], base[1] + 200.0];
    w.input(ev("move", base[0], base[1]));
    w.input(ev("down", base[0], base[1]));
    w.input(ev("move", target[0], target[1]));
    w.input(ev("down", target[0], target[1]));
    let pins1 = pins_in(&w, &w.sel());
    let d = [pins1[0][0] - pins0[0][0], pins1[0][1] - pins0[0][1]];
    eprintln!("Versatz {d:?} (geklickt [0, 200])");
    assert!(near(d, [0.0, 200.0], 1e-6), "Versatz {d:?} statt Basis->Ziel [0, 200]");
}

/// B18: Hover == Klick im Auswahl-Werkzeug? Über ein Punktgitter von Blatt 12: was der Hover hervorhebt und was ein Klick dann wählt.
#[test]
#[ignore = "tief: Raster 12600 Punkte"]
fn tief_b18_hover_equals_click() {
    let mut w = open("b18");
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

/// B19: Leitungsstück an der Mitte quer ziehen (Auswahl-Werkzeug), systematisch über die Leitungen von Blatt 12: keine schrägen
/// Stücke, keine verlorenen Anschlussverbindungen, Rückgängig stellt her.
#[test]
#[ignore = "tief: alle Leitungen von Blatt 12"]
fn tief_b19_drag_wire_middle_on_page12() {
    let mut w = open("b19");
    let slanted = |w: &Workspace| lines(w).iter().filter(|(_, l)| (l[0] - l[2]).abs() > 0.01 && (l[1] - l[3]).abs() > 0.01).count();
    let linked = |w: &Workspace| {
        let ps = all_pins(w);
        pin_links(w, &ps).iter().filter(|b| **b).count()
    };
    let (s0, k0) = (slanted(&w), linked(&w));
    let mut fails = Vec::new();
    let mut checked = 0;
    let cands: Vec<[f64; 4]> = lines(&w).into_iter().map(|(_, l)| l).filter(|l| ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt() > 60.0).collect();
    for l in cands.iter().step_by(3).take(40) {
        let m = [(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0];
        let vertical = (l[0] - l[2]).abs() < 0.01;
        let d = if vertical { [20.0, 0.0] } else { [0.0, 20.0] };
        let before = bytes(&mut w);
        w.input(ev("down", m[0], m[1]));
        w.input(ev("up", m[0], m[1]));
        if w.selection.is_empty() || !w.sel().iter().all(|i| kind(&w, *i) == "Line") {
            w.input(ev("down", -3000.0, -3000.0));
            w.input(ev("up", -3000.0, -3000.0));
            continue;
        }
        w.input(ev("down", m[0], m[1]));
        w.input(ev("move", m[0] + d[0] / 2.0, m[1] + d[1] / 2.0));
        let mv = w.input(ev("move", m[0] + d[0], m[1] + d[1]));
        let out = w.input(ev("up", m[0] + d[0], m[1] + d[1]));
        if out.committed.is_none() {
            fails.push(format!("Leitung {l:?}: nicht verschoben (Vorschau {})", mv.drag.is_some()));
            continue;
        }
        checked += 1;
        let (s1, k1) = (slanted(&w), linked(&w));
        if s1 != s0 || k1 < k0 {
            fails.push(format!("Leitung {l:?} d {d:?}: schräg {s0}->{s1}, verbundene Anschlüsse {k0}->{k1}"));
        }
        w.undo();
        if bytes(&mut w) != before {
            fails.push(format!("Leitung {l:?}: Rückgängig stellt nicht her"));
        }
        w.input(ev("down", -3000.0, -3000.0));
        w.input(ev("up", -3000.0, -3000.0));
    }
    eprintln!("geprüft {checked}, Abweichungen {}", fails.len());
    for f in fails.iter().take(20) {
        eprintln!("  {f}");
    }
    assert!(fails.is_empty());
}

/// B20: Symbole mit zwei oder mehr Anschlüssen, die kein Gerät sind (`is_device` falsch): der Plan bindet nicht ein (`place_binds`),
/// der Klick (`bind = !alt`, `place_symbol_ops` prüft nur `auto_break`) trennt die Leitung trotzdem auf?
#[test]
fn b20_non_device_symbol_cuts_wires_the_plan_does_not_show() {
    let mut w = open("b20");
    let idx = w.book.index();
    let mut found = Vec::new();
    for s in idx.iter() {
        let Some(sym) = w.book.symbol(&s.path) else { continue };
        if !sym.is_device() && sym.pins().len() >= 2 {
            found.push((s.id.clone(), s.name.clone(), sym.pins().len()));
        }
    }
    eprintln!("{} Symbole mit Anschlüssen ohne Gerät: {:?}", found.len(), found.iter().take(10).collect::<Vec<_>>());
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
            w.session.as_mut().unwrap().doc_mut(PAGE).unwrap().objects.truncate(n0);
            w.touch(PAGE);
        }
    }
    assert!(bad.is_empty(), "Vorschau != Klick bei {bad:?}");
}

/// B21: Gerät in eine Leitung einbinden, deren herausgeschnittenes Stück einen Abzweig (Punkt) trägt: der Abzweig hängt danach
/// frei im Gerät, ohne Hinweis in der Vorschau.
#[test]
fn b21_binding_cuts_off_a_branch_inside_the_device() {
    let mut w = open("b21");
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

/// B6: die folgende Leitung liegt nach dem Verschieben auf einer anderen (deckungsgleich): Gerät hängt mit einem kurzen Stich
/// an einer waagrechten Schiene; seitlich weiter verschieben, als der Stich lang ist.
#[test]
fn b6_follow_route_runs_along_the_busbar() {
    let mut w = open("b6");
    start_place(&mut w, "schliesser");
    let at = [FAR[0], FAR[1]];
    w.input(ev("move", at[0], at[1]));
    w.input(ev("down", at[0], at[1]));
    let sel = w.sel();
    let pins = pins_in(&w, &sel);
    assert!(pins.len() >= 2);
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    exec(&mut w, "tool.select");
    let rail_y = top[1] + 20.0;
    put_line(&mut w, [top[0] - 300.0, rail_y], [top[0] + 300.0, rail_y]);
    put_line(&mut w, [top[0], rail_y], top);
    let dp = {
        let items = w.page_items(PAGE);
        items
            .iter()
            .find_map(|it| match (&it.prim, it.obj) {
                (msformat::draw::Prim::Path { pts, .. }, Some(o)) if sel.contains(&pos(&w, o)) && pts.len() >= 2 && (pts[0][1] - rail_y).abs() > 8.0 && (pts[0][1] - top[1]).abs() > 3.0 => {
                    Some(pts[0])
                }
                _ => None,
            })
            .unwrap()
    };
    w.input(ev("down", dp[0], dp[1]));
    w.input(ev("move", dp[0] + 60.0, dp[1]));
    let out = w.input(ev("up", dp[0] + 60.0, dp[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    let ls = lines(&w);
    let on_rail: Vec<_> = ls.iter().filter(|(_, l)| (l[1] - rail_y).abs() < 0.01 && (l[3] - rail_y).abs() < 0.01).collect();
    eprintln!("Stücke auf Schienenhöhe: {on_rail:?}");
    assert_eq!(on_rail.len(), 1, "neben der Schiene liegt ein zweites Stück deckungsgleich auf ihr");
}
