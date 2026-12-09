//! Helpers for the drawing tests: a working copy of the Mehrzweckhalle Nord with an enlarged sheet 102, input events,
//! objects of the test sheet.

pub(super) use kxcore::{exec, exec_arg, InputEv, Workspace};
pub(super) use kxewf::draw::P;

/// Test sheet: Leistungsteil Ventilatoren.
pub(super) const PAGE: i64 = 102;

/// Far off the form, on the enlarged test page.
pub(super) const FAR: P = [6000.0, 6000.0];

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
pub(super) fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("zeichnen-{tag}"))
}

pub(super) fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, PAGE);
    (w, proj)
}

/// Die Fälle zeichnen auch auf einer Testfläche weit neben dem Formular und dicht am Rand. Das Blatt ist die Seite (Regel
/// `OffSheet` in `kxsdk::rules`, dort an der echten Seite geprüft); das Testblatt bekommt darum eine Seite, die
/// Formular und Testfläche fasst.
pub(super) fn big_page(w: &mut Workspace, page: i64) {
    let s = w.doc.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.doc.touch(page);
}

pub(super) fn evp(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

pub(super) fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    evp(kind, PAGE, x, y)
}

pub(super) fn ev_shift(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { shift: true, ..ev(kind, x, y) }
}

pub(super) fn count(w: &Workspace) -> usize {
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len()
}

pub(super) fn kind(w: &Workspace, i: usize) -> String {
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects[i].raw_kind()
}

pub(super) fn lines(w: &Workspace) -> Vec<(usize, [f64; 4])> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    (0..doc.objects.len()).filter(|i| doc.objects[*i].raw_kind() == "Line").filter_map(|i| doc.objects[i].raw_nums("line").filter(|v| v.len() >= 4).map(|v| (i, [v[0], v[1], v[2], v[3]]))).collect()
}

pub(super) fn pins_in(w: &Workspace, ids: &[usize]) -> Vec<P> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    ids.iter().filter_map(|i| doc.objects.get(*i)).filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).collect()
}

pub(super) fn all_pins(w: &Workspace) -> Vec<P> {
    let n = count(w);
    pins_in(w, &(0..n).collect::<Vec<_>>())
}

pub(super) fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    let st = kxewf::session::default_line_style();
    w.doc.session.as_mut().unwrap().add_line(PAGE, a, b, &st).expect("Leitung");
    w.doc.touch(PAGE);
    count(w) - 1
}

pub(super) fn start_place(w: &mut Workspace, name: &str) -> String {
    let id = w.doc.book.search(name, false, 5).first().unwrap_or_else(|| panic!("Symbol {name}")).id.clone();
    let r = exec_arg(w, "tool.place", Some(&id));
    assert!(r.ok, "{}", r.message);
    id
}

pub(super) fn near(a: P, b: P, e: f64) -> bool {
    (a[0] - b[0]).abs() < e && (a[1] - b[1]).abs() < e
}

pub(super) fn bytes(w: &mut Workspace) -> Vec<u8> {
    w.doc.page_bytes(PAGE).0
}

pub(super) fn symb_count(w: &Workspace) -> usize {
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb").count()
}

pub(super) fn groups(w: &Workspace) -> Vec<(usize, usize)> {
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().groups()
}

pub(super) fn rnd(s: &[f64; 4]) -> [i64; 4] {
    let r = |v: f64| (v * 100.0).round() as i64;
    let (a, b) = ([r(s[0]), r(s[1])], [r(s[2]), r(s[3])]);
    if a <= b {
        [a[0], a[1], b[0], b[1]]
    } else {
        [b[0], b[1], a[0], a[1]]
    }
}

/// Punkte auf den Leitungen von Blatt 12 (Mitten und Drittel) als Zeigerlagen, leicht daneben.
pub(super) fn wire_probe_points(w: &Workspace, max: usize) -> Vec<P> {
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

/// Platz eines Objekts in der Zeichenreihenfolge (die Prüfungen hier rechnen mit Plätzen).
pub(super) fn pos(w: &Workspace, id: kxmodel::ElementId) -> usize {
    w.doc.session.as_ref().unwrap().model(PAGE).unwrap().pos_of(id).unwrap_or(usize::MAX)
}

/// Geräte des Blatts: (erstes Objekt der Gruppe, ein Punkt auf einem Strich des Geräts, mehr als 6 pt von jeder Leitung).
pub(super) fn devices(w: &mut Workspace, max: usize) -> Vec<(usize, P)> {
    let items = w.doc.page_items(PAGE);
    let gs = groups(w);
    let ls = lines(w);
    let mut out: Vec<(usize, P)> = Vec::new();
    for (s, e) in gs {
        if !(s..=e).any(|i| kind(w, i) == "sAns") {
            continue;
        }
        let pt = items.iter().find_map(|it| match (&it.prim, it.obj) {
            (kxewf::draw::Prim::Path { pts, .. }, Some(o)) if (s..=e).contains(&pos(w, o)) && pts.len() >= 2 => {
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
pub(super) fn pin_links(w: &Workspace, pins: &[P]) -> Vec<bool> {
    let ls = lines(w);
    pins.iter().map(|p| ls.iter().any(|(_, l)| near([l[0], l[1]], *p, 0.01) || near([l[2], l[3]], *p, 0.01))).collect()
}

pub(super) fn ev_tol(kind: &str, x: f64, y: f64, tol: f64) -> InputEv {
    InputEv { tol, ..ev(kind, x, y) }
}

/// Raster des Blatts: Weite 10, Nullpunkt (40, 94): Rasterzeilen bei y = …4.
pub(super) fn on_page_grid(p: P) -> bool {
    let f = |v: f64, z: f64| (((v - z) / 10.0) - ((v - z) / 10.0).round()).abs() < 1e-6;
    f(p[0], 40.0) && f(p[1], 94.0)
}

/// Ein Punkt auf einem Strich der Objekte `sel`, der nicht auf `avoid` liegt.
pub(super) fn stroke_point(w: &mut Workspace, sel: &[usize], avoid: &[P]) -> P {
    let items = w.doc.page_items(PAGE);
    items
        .iter()
        .find_map(|it| match (&it.prim, it.obj) {
            (kxewf::draw::Prim::Path { pts, .. }, Some(o)) if sel.contains(&pos(w, o)) && pts.len() >= 2 => {
                let m = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
                avoid.iter().all(|a| !near(*a, m, 4.0)).then_some(m)
            }
            _ => None,
        })
        .expect("Strich")
}

/// setzt das Symbol frei (Alt) bei `at`; liefert die Objekte des neuen Geräts
pub(super) fn place_at(w: &mut Workspace, at: P) -> Vec<usize> {
    let n0 = count(w);
    w.input(InputEv { alt: true, ..ev("down", at[0], at[1]) });
    w.input(InputEv { alt: true, ..ev("up", at[0], at[1]) });
    (n0..count(w)).collect()
}

/// Kennung des Objekts an Platz `slot`.
pub(super) fn id(w: &Workspace, slot: usize) -> kxmodel::ElementId {
    w.doc.session.as_ref().unwrap().model(PAGE).unwrap().at_pos(slot).unwrap()
}

pub(super) fn on_seg(p: P, l: &[f64; 4]) -> bool {
    let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = (dx * dx + dy * dy).max(1e-9);
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
    (-1e-9..=1.0 + 1e-9).contains(&t) && ((a[0] + t * dx - p[0]).powi(2) + (a[1] + t * dy - p[1]).powi(2)).sqrt() < 0.01
}
