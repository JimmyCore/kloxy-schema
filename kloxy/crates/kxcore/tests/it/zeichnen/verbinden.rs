//! Connect all (`auto.page`): which links are proposed and drawn.

use super::hilfe::*;

/// Alles anschliessen: zwei Schliesser nebeneinander auf gleicher Höhe. Schlägt der Kern eine waagrechte Brücke zwischen ihren
/// oberen (oder unteren) Anschlüssen vor?
#[test]
fn connect_all_bridges_neighbours() {
    let (mut w, _p) = open("bridge");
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
    let (mut w, _p) = open("joint");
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
        let dots0 = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.iter().filter(|o| o.raw_kind() == "Point").count();
        assert!(exec(&mut w, "auto.accept").ok);
        let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
        let dot_at_joint = doc.objects.iter().any(|o| o.raw_kind() == "Point" && o.raw_nums("pt").is_some_and(|v| (v[0] - top[0]).abs() < 0.01 && (v[1] - jy).abs() < 0.01));
        let dots1 = doc.objects.iter().filter(|o| o.raw_kind() == "Point").count();
        eprintln!("Punkte vorher {dots0} nachher {dots1}; Verbindungspunkt an der Fuge: {dot_at_joint}");
    }
}

/// Alles anschliessen: Abzweig auf eine Leitung, an der das Gerät schon mit dem anderen Anschluss hängt (überbrückt das Gerät).
#[test]
fn connect_all_branch_on_own_wire() {
    let (mut w, _p) = open("ownwire");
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

/// Alles anschliessen: zwei Schliesser genau übereinander (ohne weitere Leitung) – wird der Stich vorgeschlagen?
#[test]
fn connect_all_stacked_plain() {
    let (mut w, _p) = open("stacked");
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
    let items = w.doc.page_items(PAGE);
    let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    let fr = kxsdk::geom::device_frames(&m, &items);
    eprintln!("Rahmen am Probe-Ort: {:?}", fr.iter().filter(|f| f[0] > 5800.0 && f[1] > 5800.0).collect::<Vec<_>>());
}

/// Alles anschliessen (auto.page): ein Gerät unter einer Schiene bekommt einen Abzweig auf die Schiene vorgeschlagen, Enter
/// (auto.accept) zieht ihn mit Verbindungspunkt.
#[test]
fn connect_all_proposes_a_branch_to_the_rail() {
    let (mut w, _p) = open("connectall");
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
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    assert!(doc.objects.iter().any(|o| o.raw_kind() == "Point" && o.raw_nums("pt").is_some_and(|v| (v[0] - top[0]).abs() < 0.01 && (v[1] - rail_y).abs() < 0.01)), "Verbindungspunkt auf der Schiene");
}
