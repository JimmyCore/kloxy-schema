//! Verbinden nach Namen: `-K1:13` → `-X1:5`, oder an eine Schiene (`L+`). Wer verbindet, nennt Anschlüsse, nicht Koordinaten; den Weg
//! legt die Engine ([`crate::wiring::linemode::route_clear`]): um Geräte herum, andere Leitungen nur kreuzend, fremde Anschlüsse
//! und Punkte meidend, im Zeichenrahmen. Danach prüft sie am Modell, dass der neue Leiter genau die beiden Anschlüsse
//! verbindet und kein anderes Netz berührt; sonst bleibt das Blatt, wie es war.

use crate::geom::P;
use crate::wiring::linemode::{route_clear, Keep};
use kxewf::session::Session;
use kxmodel::{ElementId, End, Sheet};

/// Ein Anschluss auf dem Blatt.
#[derive(Clone, Debug, PartialEq)]
pub struct PinAt {
    pub id: ElementId,
    pub at: P,
    /// wie er heisst: `-K1:13`
    pub name: String,
}

/// Kennzeichen zum Vergleichen: ohne Vorzeichen `-`, ohne Leerzeichen, gross.
fn norm(tag: &str) -> String {
    tag.trim().trim_start_matches('-').replace([' ', '\n'], "").to_uppercase()
}

/// Kennzeichen einer Darstellung auf dem Blatt: das eigene, sonst das des Geräts (Kontakte zeigen keines).
fn tag_of(s: &Session, page: i64, d: &kxmodel::Placement) -> String {
    let own = d.tag();
    if !own.is_empty() {
        return own;
    }
    d.placement.map(|p| s.tag_of(p, page)).filter(|t| !t.starts_with("Sym ")).unwrap_or_default()
}

/// Die Anschlüsse, die `name` (`-K1:13`, `K1:13`) auf dem Blatt meint. Eine Klemme kann denselben Namen oben und unten
/// haben; dann sind es zwei. Hängt am Anschluss ein Leiter mit freiem Ende (die Leitungen über den Klemmen eines
/// Feldabgangs), liegt der Punkt dort: angeschlossen wird am offenen Ende. Ein Fehler sagt, welche Geräte oder
/// Anschlüsse es gibt.
pub fn find_pins(s: &Session, page: i64, m: &Sheet, name: &str) -> Result<Vec<PinAt>, String> {
    let (tag, pin) = name.rsplit_once(':').ok_or_else(|| format!("'{name}': Anschluss als Kennzeichen:Anschluss angeben, z. B. '-K1:13'"))?;
    let (want, pin) = (norm(tag), pin.trim());
    if want.is_empty() || pin.is_empty() {
        return Err(format!("'{name}': Anschluss als Kennzeichen:Anschluss angeben, z. B. '-K1:13'"));
    }
    let devs: Vec<(&kxmodel::Placement, String)> = m.devices.iter().map(|d| (d, tag_of(s, page, d))).collect();
    let mine: Vec<&(&kxmodel::Placement, String)> = devs.iter().filter(|(_, t)| norm(t) == want).collect();
    if mine.is_empty() {
        let mut tags: Vec<String> = devs.iter().map(|(_, t)| t.clone()).filter(|t| !t.is_empty()).collect();
        tags.sort();
        tags.dedup();
        let shown = tags.iter().take(40).cloned().collect::<Vec<_>>().join(", ");
        return Err(format!("Kein Gerät '{}' auf Blatt {page}. Geräte: {shown}", tag.trim()));
    }
    let hits: Vec<PinAt> = mine
        .iter()
        .flat_map(|(d, t)| {
            d.pins.iter().filter(|p| p.name.trim().eq_ignore_ascii_case(pin)).map(move |p| PinAt { id: p.id, at: open_end(m, p.id).unwrap_or(p.at), name: format!("{t}:{}", p.name.trim()) })
        })
        .collect();
    if hits.is_empty() {
        let mut names: Vec<String> = mine.iter().flat_map(|(d, _)| d.pins.iter().map(|p| p.name.trim().to_string())).collect();
        names.dedup();
        return Err(format!("{} hat keinen Anschluss '{pin}'. Anschlüsse: {}", mine[0].1, names.join(", ")));
    }
    Ok(hits)
}

/// Das freie Ende eines Leiters, der am Anschluss `pin` hängt (an einem Ende oder mitten drauf).
fn open_end(m: &Sheet, pin: ElementId) -> Option<P> {
    m.conductors_at(End::Pin(pin)).find_map(|c| match (c.a, c.b) {
        (End::Free, _) => c.path.first().copied(),
        (_, End::Free) => c.path.last().copied(),
        _ => None,
    })
}

/// Was eine Verbindung gezeichnet hat.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub from: String,
    pub to: String,
    /// Knickpunkte von `from` nach `to`
    pub path: Vec<P>,
    /// die neuen Leitungsstücke und, an einer Schiene, der neue Verbindungspunkt
    pub wires: Vec<ElementId>,
}

/// Ein Ende, wie es genannt wurde: Anschlüsse (`-K1:13`) oder eine Schiene des Blatts (`L+`).
enum Named {
    Pins(Vec<PinAt>),
    Rail(crate::wiring::kits::Rail),
}

fn named(s: &Session, page: i64, m: &Sheet, rails: &[crate::wiring::kits::Rail], name: &str) -> Result<Named, String> {
    if name.contains(':') {
        return find_pins(s, page, m, name).map(Named::Pins);
    }
    let want = name.trim();
    match rails.iter().find(|r| r.name.trim().eq_ignore_ascii_case(want)) {
        Some(r) => Ok(Named::Rail(r.clone())),
        None => {
            let mut names: Vec<&str> = rails.iter().map(|r| r.name.trim()).collect();
            names.dedup();
            let have = if names.is_empty() { "keine".to_string() } else { names.join(", ") };
            Err(format!("'{want}' ist weder ein Anschluss (Kennzeichen:Anschluss, z. B. '-K1:13') noch eine Schiene des Blatts (Schienen: {have})"))
        }
    }
}

/// Das zweite Ende einer Verbindung: ein Anschluss oder ein Abgriff auf einer Schiene.
struct Target {
    at: P,
    name: String,
    /// Anschluss, an dem der Leiter endet; `None` an einer Schiene
    pin: Option<ElementId>,
    /// Netz am Ziel (an einer Schiene das der Schiene)
    net: Option<usize>,
    /// an einer Schiene: braucht der Abgriff einen Verbindungspunkt (nicht am Ende, nicht schon einer da)?
    junction: bool,
}

/// Verbindet zwei Enden auf Blatt `page` mit einer Leitung im Stil `style`: zwei Anschlüsse (`-K1:13`, `-X1:5`) oder
/// einen Anschluss und eine Schiene (`L+`; die Leitung trifft sie senkrecht, mit Verbindungspunkt). Liegen beide schon
/// im selben Netz: Fehler. Findet sich kein freier Weg oder berührte der Weg ein anderes Netz, bleibt das Blatt
/// unverändert.
pub fn connect(s: &mut Session, page: i64, from: &str, to: &str, style: &kxewf::style::Style, grid: f64) -> Result<Drawn, String> {
    let m = s.model(page).ok_or("Blatt nicht gefunden")?;
    let rails = s.doc(page).map(crate::wiring::kits::rails_of).unwrap_or_default();
    let (ea, ec) = (named(s, page, &m, &rails, from)?, named(s, page, &m, &rails, to)?);
    // (Anschluss, Ziele, Ziel steht vorne?)
    let (pins, targets, flipped): (Vec<PinAt>, Vec<Target>, bool) = match (ea, ec) {
        (Named::Pins(a), Named::Pins(c)) => (a, c.into_iter().map(|p| Target { at: p.at, name: p.name, pin: Some(p.id), net: m.net_of(p.id), junction: false }).collect(), false),
        (Named::Pins(a), Named::Rail(r)) => {
            let t = taps(&m, &a, &r, grid)?;
            (a, t, false)
        }
        (Named::Rail(r), Named::Pins(c)) => {
            let t = taps(&m, &c, &r, grid)?;
            (c, t, true)
        }
        (Named::Rail(_), Named::Rail(_)) => return Err("Zwei Schienen verbindet connect nicht; nenne mindestens einen Anschluss.".into()),
    };
    // die nächsten Paare zuerst (Klemmen oben/unten, Abgriffe neben dem Anschluss)
    let mut pairs: Vec<(&PinAt, &Target)> = pins.iter().flat_map(|a| targets.iter().map(move |t| (a, t))).collect();
    pairs.sort_by(|p, q| dist(p.0.at, p.1.at).total_cmp(&dist(q.0.at, q.1.at)));
    let (a0, c0) = *pairs.first().ok_or("Kein Anschluss")?;
    let names = |a: &PinAt, c: &Target| if flipped { (c.name.clone(), a.name.clone()) } else { (a.name.clone(), c.name.clone()) };
    if c0.pin == Some(a0.id) {
        return Err(format!("{} und {} sind derselbe Anschluss", a0.name, c0.name));
    }
    let na = m.net_of(a0.id);
    if na.is_some() && na == c0.net {
        let (f, t) = names(a0, c0);
        return Err(format!("{f} und {t} sind schon verbunden"));
    }
    // was der neue Leiter danach verbinden darf: die Anschlüsse beider Netze
    let pins_of = |n: Option<usize>, own: Option<ElementId>| n.and_then(|n| m.nets.get(n)).map(|n| n.pins.clone()).unwrap_or_else(|| own.into_iter().collect());
    let frames: Vec<[f64; 4]> = m.devices.iter().filter_map(|d| d.frame).collect();
    let wires: Vec<(P, P)> = m.wires.iter().map(|w| (w.a, w.b)).collect();
    let h = &m.header;
    let bounds = if h.has_frame() { Some([h.frame[0], h.frame[1], h.frame[0] + h.frame[2], h.frame[1] + h.frame[3]]) } else { h.page_area() };
    // erst alle Paare durchrechnen, dann der Weg mit den wenigsten Knicken zuerst, bei Gleichstand der kürzere (ein
    // Abgriff ein Raster neben dem Anschluss kann den Bogen um das eigene Gerät sparen)
    let mut routed: Vec<(&PinAt, &Target, Vec<ElementId>, Vec<P>)> = Vec::new();
    for (a, c) in pairs {
        let mut allowed = pins_of(m.net_of(a.id), Some(a.id));
        allowed.extend(pins_of(c.net, c.pin));
        allowed.sort();
        allowed.dedup();
        let mut points: Vec<P> = m.devices.iter().flat_map(|d| d.pins.iter()).filter(|p| p.id != a.id && Some(p.id) != c.pin).map(|p| p.at).collect();
        points.extend(m.junctions.iter().map(|j| j.at));
        points.extend(m.wires.iter().flat_map(|w| [w.a, w.b]));
        points.retain(|p| dist(*p, a.at) > 0.01 && dist(*p, c.at) > 0.01);
        let keep = Keep { wires: &wires, points: &points, bounds };
        if let Some(path) = route_clear(a.at, c.at, &frames, &keep, grid) {
            routed.push((a, c, allowed, path));
        }
    }
    let length = |p: &[P]| p.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
    routed.sort_by(|p, q| p.3.len().cmp(&q.3.len()).then(length(&p.3).total_cmp(&length(&q.3))));
    for (a, c, allowed, path) in routed {
        let tx = s.begin();
        let mut ids = Vec::new();
        for w in path.windows(2) {
            if let Some(id) = s.add_line(page, w[0], w[1], style) {
                ids.push(id);
            }
        }
        if c.junction {
            if let Some(id) = s.add_point(page, c.at) {
                ids.push(id);
            }
        }
        // am Modell prüfen: der Leiter beginnt am Anschluss, endet am Ziel, und sein Netz hat nur die erlaubten Anschlüsse
        let after = s.model(page).ok_or("Blatt nicht gefunden")?;
        let ok = ids.first().and_then(|w| after.conductor_of(*w)).is_some_and(|k| {
            let ends = [k.a, k.b];
            let at_target = match c.pin {
                Some(p) => k.touches(End::Pin(p)),
                None => ends.iter().any(|e| matches!(e, End::Junction(_) | End::Joint)),
            };
            k.touches(End::Pin(a.id)) && at_target && after.nets.get(k.net).is_some_and(|n| n.pins.iter().all(|p| allowed.binary_search(p).is_ok()))
        });
        if !ok {
            tx.rollback(s);
            continue;
        }
        let (from, to) = names(a, c);
        return Ok(Drawn { from, to, path, wires: ids });
    }
    let (f, t) = names(a0, c0);
    Err(format!("Kein freier Weg von {f} nach {t} (Geräte, Leitungen oder Anschlüsse im Weg). Setze die Geräte anders oder zeichne den Weg mit draw_wire."))
}

/// Abgriffe auf der Schiene `r` für die Anschlüsse `pins`: senkrecht über bzw. unter dem Anschluss, dann je bis zu vier
/// Raster daneben (falls dort schon eine Leitung abgeht).
fn taps(m: &Sheet, pins: &[PinAt], r: &crate::wiring::kits::Rail, grid: f64) -> Result<Vec<Target>, String> {
    let on_rail = |x: f64| x >= r.x0 - 0.01 && x <= r.x1 + 0.01;
    let rail_wire = |x: f64| m.wires.iter().find(|w| (w.a[1] - r.y).abs() < 0.01 && (w.b[1] - r.y).abs() < 0.01 && x >= w.a[0].min(w.b[0]) - 0.01 && x <= w.a[0].max(w.b[0]) + 0.01);
    let mut out = Vec::new();
    for p in pins {
        for k in [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0] {
            let x = p.at[0] + k * grid;
            if !on_rail(x) {
                continue;
            }
            let Some(w) = rail_wire(x) else { continue };
            let at = [x, r.y];
            // am Ende der Schiene oder auf einem Punkt braucht es keinen neuen
            let end = m.wires.iter().any(|w| same(w.a, at) || same(w.b, at));
            let dot = m.junctions.iter().any(|j| same(j.at, at));
            out.push(Target { at, name: r.name.trim().to_string(), pin: None, net: m.net_of(w.id), junction: !end && !dot });
        }
    }
    if out.is_empty() {
        return Err(format!("Schiene {} reicht von x {} bis {}; der Anschluss liegt nicht darunter oder darüber.", r.name.trim(), r.x0, r.x1));
    }
    Ok(out)
}

fn same(a: P, b: P) -> bool {
    dist(a, b) < 0.01
}

fn dist(a: P, b: P) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
