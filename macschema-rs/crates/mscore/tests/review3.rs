//! Probe-Tests der dritten Begutachtung (2026-11-27): Vorschaubild ETX001, Alles anschliessen, Hilfslinien, Zeiger.
//! Nur Messungen (eprintln) und Nachweise; ändert keinen Code.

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
    let dir: PathBuf = std::env::temp_dir().join(format!("review3-{tag}-{}", std::process::id()));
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
/// setzt das Symbol frei (Alt) bei `at`; liefert die Objekte des neuen Geräts
fn place_at(w: &mut Workspace, at: P) -> Vec<usize> {
    let n0 = count(w);
    w.input(InputEv { alt: true, ..ev("down", at[0], at[1]) });
    w.input(InputEv { alt: true, ..ev("up", at[0], at[1]) });
    (n0..count(w)).collect()
}

#[test]
fn etx001_items() {
    let mut w = open("etx");
    let Some(info) = w.book.find("ETX001") else {
        eprintln!("ETX001 fehlt");
        return;
    };
    eprintln!("ETX001 = {} kind {}", info.name, info.kind);
    let (items, frame) = w.book.items("ETX001").unwrap();
    eprintln!("Rahmen {frame:?}");
    for it in &items {
        match &it.prim {
            msformat::draw::Prim::Path { pts, closed, stroke, fill } => {
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for p in pts {
                    x0 = x0.min(p[0]);
                    y0 = y0.min(p[1]);
                    x1 = x1.max(p[0]);
                    y1 = y1.max(p[1]);
                }
                eprintln!("Path n={} closed={closed} bbox=[{x0:.2},{y0:.2},{x1:.2},{y1:.2}] stroke={stroke:?} fill={fill:?}", pts.len());
            }
            msformat::draw::Prim::Text { text, origin, size, .. } => eprintln!("Text {text:?} at {origin:?} size {size}"),
            p => eprintln!("anderes {p:?}"),
        }
    }
}

/// Alles anschliessen: zwei Schliesser nebeneinander auf gleicher Höhe. Schlägt der Kern eine waagrechte Brücke zwischen ihren
/// oberen (oder unteren) Anschlüssen vor?
#[test]
fn connect_all_bridges_neighbours() {
    let mut w = open("bridge");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let b = place_at(&mut w, [FAR[0] + 40.0, FAR[1]]);
    let pa = pins_in(&w, &a);
    let pb = pins_in(&w, &b);
    eprintln!("Anschlüsse A {pa:?} B {pb:?}");
    exec(&mut w, "tool.select");
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    eprintln!("auto.page: {} ", r.message);
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).collect();
    eprintln!("Vorschläge am Probe-Ort: {mine:?}");
    let bridge = mine.iter().any(|l| {
        (l[1] - l[3]).abs() < 0.01
            && pa.iter().any(|p| (p[0] - l[0]).abs() < 0.01 && (p[1] - l[1]).abs() < 0.01 || (p[0] - l[2]).abs() < 0.01 && (p[1] - l[3]).abs() < 0.01)
            && pb.iter().any(|p| (p[0] - l[0]).abs() < 0.01 && (p[1] - l[1]).abs() < 0.01 || (p[0] - l[2]).abs() < 0.01 && (p[1] - l[3]).abs() < 0.01)
    });
    eprintln!("BRÜCKE zwischen Nachbarn vorgeschlagen: {bridge}");
    assert!(!bridge, "kein Kurzschluss zwischen Nachbarn: {mine:?}");
}

/// Alles anschliessen: Verbindung zweier übereinander stehender Geräte läuft durch die Fuge einer unbeteiligten Leitung
/// (zwei Stücke, die sich genau auf der Flucht treffen). Bekommt die Fuge nach Enter einen Verbindungspunkt (Kurzschluss)?
#[test]
fn connect_all_through_wire_joint() {
    let mut w = open("joint");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let pa = pins_in(&w, &a);
    let top = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let h = top[1] - low[1];
    // zweites Gerät darüber: sein unterer Anschluss 120 über dem oberen von A
    let b = place_at(&mut w, [FAR[0], FAR[1] + h + 120.0]);
    let pb = pins_in(&w, &b);
    eprintln!("A {pa:?} B {pb:?}");
    exec(&mut w, "tool.select");
    // unbeteiligte waagrechte Leitung aus zwei Stücken, Fuge genau auf der Flucht x = top.x, 60 über A
    let jy = top[1] + 60.0;
    put_line(&mut w, [top[0] - 80.0, jy], [top[0], jy]);
    put_line(&mut w, [top[0], jy], [top[0] + 80.0, jy]);
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).cloned().collect();
    eprintln!("Vorschläge: {mine:?}");
    let through = mine.iter().any(|l| (l[0] - top[0]).abs() < 0.01 && (l[2] - top[0]).abs() < 0.01 && l[1].min(l[3]) < jy && l[1].max(l[3]) > jy);
    eprintln!("Vorschlag läuft durch die Fuge: {through}");
    if through {
        let dots0 = w.session.as_ref().unwrap().doc(PAGE).unwrap().objects.iter().filter(|o| o.raw_kind() == "Point").count();
        assert!(exec(&mut w, "auto.accept").ok);
        let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
        let dot_at_joint = doc.objects.iter().any(|o| o.raw_kind() == "Point" && o.raw_nums("pt").is_some_and(|v| (v[0] - top[0]).abs() < 0.01 && (v[1] - jy).abs() < 0.01));
        let dots1 = doc.objects.iter().filter(|o| o.raw_kind() == "Point").count();
        eprintln!("Punkte vorher {dots0} nachher {dots1}; Verbindungspunkt an der Fuge: {dot_at_joint}");
    }
}

/// Alles anschliessen: Abzweig auf eine Leitung, an der das Gerät schon mit dem anderen Anschluss hängt (überbrückt das Gerät).
#[test]
fn connect_all_branch_on_own_wire() {
    let mut w = open("ownwire");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let pa = pins_in(&w, &a);
    let top = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    exec(&mut w, "tool.select");
    // unterer Anschluss: Leitung nach unten, rechts, dann senkrecht hoch bis über den oberen Anschluss
    let x = top[0] + 60.0;
    put_line(&mut w, low, [low[0], low[1] - 20.0]);
    put_line(&mut w, [low[0], low[1] - 20.0], [x, low[1] - 20.0]);
    put_line(&mut w, [x, low[1] - 20.0], [x, top[1] + 40.0]);
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).cloned().collect();
    eprintln!("top {top:?} low {low:?} Vorschläge: {mine:?}");
    let bypass = mine.iter().any(|l| {
        ((l[0] - top[0]).abs() < 0.01 && (l[1] - top[1]).abs() < 0.01 && (l[2] - x).abs() < 0.01) || ((l[2] - top[0]).abs() < 0.01 && (l[3] - top[1]).abs() < 0.01 && (l[0] - x).abs() < 0.01)
    });
    eprintln!("Abzweig vom oberen Anschluss auf die eigene Leitung (überbrückt den Kontakt): {bypass}");
    assert!(!bypass, "kein Überbrücken des eigenen Kontakts: {mine:?}");
}

/// Hilfslinien: Gerät ziehen, eine Rasterweite neben der Flucht eines fremden Anschlusses. Erreichbar?
#[test]
fn grid_step_beside_a_flight() {
    let mut w = open("beside");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let b = place_at(&mut w, [FAR[0] + 200.0, FAR[1] + 300.0]);
    exec(&mut w, "tool.select");
    let pa = pins_in(&w, &a);
    let pb = pins_in(&w, &b);
    let grid = w.session.as_ref().unwrap().doc(PAGE).unwrap().header().grid;
    eprintln!("Raster {grid:?} A {pa:?} B {pb:?}");
    // B packen (an seinem Anschluss) und so ziehen, dass sein Anschluss genau eine Rasterweite rechts neben A steht
    let grab = pb[0];
    w.select(PAGE, b.clone());
    w.input(ev("down", grab[0], grab[1]));
    let g = if grid > 0.0 { grid } else { 4.0 };
    let mut reached = vec![];
    for k in [0.6, 0.8, 1.0, 1.2, 1.4] {
        let want_x = pa[0][0] + g * k;
        let o = w.input(ev("move", grab[0] + (want_x - pb[0][0]), grab[1]));
        let d = o.drag.as_ref().map(|d| d.d).unwrap_or([0.0, 0.0]);
        reached.push((k, pb[0][0] + d[0] - pa[0][0]));
    }
    eprintln!("Zeiger k·Raster rechts neben der Flucht → Anschluss landet (x - Flucht): {reached:?}");
    w.input(ev("up", 0.0, 0.0));
}

/// Alles anschliessen: zwei Schliesser genau übereinander (ohne weitere Leitung) – wird der Stich vorgeschlagen?
#[test]
fn connect_all_stacked_plain() {
    let mut w = open("stacked");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let pa = pins_in(&w, &a);
    let h = pa.iter().map(|p| p[1]).fold(f64::MIN, f64::max) - pa.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let b = place_at(&mut w, [FAR[0], FAR[1] + h + 120.0]);
    exec(&mut w, "tool.select");
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).cloned().collect();
    eprintln!("A {pa:?} B {:?} Vorschläge {mine:?}", pins_in(&w, &b));
    assert!(!mine.is_empty(), "Geräte übereinander bekommen eine Verbindung vorgeschlagen");
    // Rahmen der Geräte (mit Texten)
    let items = w.page_items(PAGE);
    let m = w.session.as_ref().unwrap().model(PAGE).unwrap();
    let fr = msproject::geom::device_frames(&m, &items);
    eprintln!("Rahmen am Probe-Ort: {:?}", fr.iter().filter(|f| f[0] > 5800.0 && f[1] > 5800.0).collect::<Vec<_>>());
}

#[test]
fn schliesser_items_bbox() {
    let mut w = open("sbox");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let items = w.page_items(PAGE);
    let m = w.session.as_ref().unwrap().model(PAGE).unwrap();
    for it in items.iter().filter(|it| it.obj.and_then(|o| m.pos_of(o)).is_some_and(|o| a.contains(&o))) {
        let b = msproject::geom::prim_bbox(&it.prim);
        let k = match &it.prim {
            msformat::draw::Prim::Path { .. } => "Path".to_string(),
            msformat::draw::Prim::Text { text, .. } => format!("Text {text:?}"),
            _ => "?".into(),
        };
        eprintln!("{k} {b:?}");
    }
}

/// Zeiger: Hover nahe dem Ende einer NICHT gewählten Leitung meldet „move“ (ganzer Zug); was packt der Klick?
#[test]
fn cursor_near_end_of_unselected_wire() {
    let mut w = open("cursor");
    exec(&mut w, "tool.select");
    let l = put_line(&mut w, [6000.0, 6000.0], [6100.0, 6000.0]);
    let _m = put_line(&mut w, [6100.0, 6000.0], [6100.0, 6100.0]);
    w.selection.clear();
    let h = w.input(ev("move", 6003.0, 6000.0));
    eprintln!("Hover: cursor {:?} hover {:?} grip_hover {:?} text {:?}", h.cursor, h.hover, h.grip_hover, h.hover_text);
    let d = w.input(ev("down", 6003.0, 6000.0));
    eprintln!("Down: cursor {:?} sel {:?}", d.cursor, d.selection);
    let m = w.input(ev("move", 6003.0, 6040.0));
    eprintln!("Move: cursor {:?} drag {:?}", m.cursor, m.drag.as_ref().map(|d| (d.d, d.wire, d.change.clone(), d.add.clone())));
    let u = w.input(ev("up", 6003.0, 6040.0));
    eprintln!("Up: cursor {:?} committed {:?}", u.cursor, u.committed);
    let doc = w.session.as_ref().unwrap().doc(PAGE).unwrap();
    let ls: Vec<_> = doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).filter(|v| v[0] > 5900.0 && v[1] > 5900.0).collect();
    eprintln!("Leitungen danach {ls:?} (vorher Stück {l})");
}

/// Symbol-Werkzeug: Vorschau der Verbindungen (Zeiger ruht) gegen die Vorschläge nach dem Klick, unter einer Schiene.
#[test]
fn place_preview_vs_click_proposals() {
    let mut w = open("pvc");
    // Geometrie des Schliessers: oberer Anschluss bei FAR (siehe andere Proben)
    let rail_y = FAR[1] + 40.0;
    put_line(&mut w, [FAR[0] - 200.0, rail_y], [FAR[0] + 200.0, rail_y]);
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    let d = w.input(ev("dwell", FAR[0], FAR[1]));
    let pv = d.place_plan.as_ref().map(|p| (p.at, p.auto.clone()));
    eprintln!("Vorschau (ruht): {pv:?} hint {:?}", d.place_plan.as_ref().map(|p| p.hint.clone()));
    let c = w.input(ev("down", FAR[0], FAR[1]));
    eprintln!("nach dem Klick: auto_links {:?} hint {:?}", c.auto_links, c.place_plan.as_ref().map(|p| p.hint.clone()));
    // weiter: Zeiger woanders ruhen lassen – zwei Sätze Vorschläge?
    w.input(ev("move", FAR[0] + 300.0, FAR[1] - 200.0));
    let d2 = w.input(ev("dwell", FAR[0] + 300.0, FAR[1] - 200.0));
    eprintln!("zweite Lage: plan.auto {:?} auto_links {:?} hint {:?}", d2.place_plan.as_ref().map(|p| p.auto.clone()), d2.auto_links, d2.place_plan.as_ref().map(|p| p.hint.clone()));
}
