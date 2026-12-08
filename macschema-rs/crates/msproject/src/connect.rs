//! Verbinden nach Namen (Etappe E3.2): `-K1:13` → `-X1:5`. Wer verbindet, nennt Anschlüsse, nicht Koordinaten; den Weg
//! legt die Engine ([`crate::linemode::route_clear`]): um Geräte herum, andere Leitungen nur kreuzend, fremde Anschlüsse
//! und Punkte meidend, im Zeichenrahmen. Danach prüft sie am Modell, dass der neue Leiter genau die beiden Anschlüsse
//! verbindet und kein anderes Netz berührt; sonst bleibt das Blatt, wie es war.

use crate::geom::P;
use crate::linemode::{route_clear, Keep};
use kxmodel::{ElementId, End, Sheet};
use msformat::session::Session;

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
/// haben; dann sind es zwei. Ein Fehler sagt, welche Geräte oder Anschlüsse es gibt.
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
    let hits: Vec<PinAt> =
        mine.iter().flat_map(|(d, t)| d.pins.iter().filter(|p| p.name.trim().eq_ignore_ascii_case(pin)).map(move |p| PinAt { id: p.id, at: p.at, name: format!("{t}:{}", p.name.trim()) })).collect();
    if hits.is_empty() {
        let mut names: Vec<String> = mine.iter().flat_map(|(d, _)| d.pins.iter().map(|p| p.name.trim().to_string())).collect();
        names.dedup();
        return Err(format!("{} hat keinen Anschluss '{pin}'. Anschlüsse: {}", mine[0].1, names.join(", ")));
    }
    Ok(hits)
}

/// Was eine Verbindung gezeichnet hat.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub from: String,
    pub to: String,
    /// Knickpunkte von `from` nach `to`
    pub path: Vec<P>,
    pub wires: Vec<ElementId>,
}

/// Verbindet zwei Anschlüsse auf Blatt `page` mit einer Leitung im Stil `style`. Liegen schon im selben Netz: Fehler.
/// Findet sich kein freier Weg oder berührte der Weg ein anderes Netz, bleibt das Blatt unverändert.
pub fn connect(s: &mut Session, page: i64, from: &str, to: &str, style: &msformat::style::Style, grid: f64) -> Result<Drawn, String> {
    let m = s.model(page).ok_or("Blatt nicht gefunden")?;
    let a = find_pins(s, page, &m, from)?;
    let c = find_pins(s, page, &m, to)?;
    // das nächste Paar (Klemmen oben/unten)
    let (a, c) = a.iter().flat_map(|x| c.iter().map(move |y| (x, y))).min_by(|p, q| dist(p.0.at, p.1.at).total_cmp(&dist(q.0.at, q.1.at))).ok_or("Kein Anschluss")?;
    if a.id == c.id {
        return Err(format!("{} und {} sind derselbe Anschluss", a.name, c.name));
    }
    let (na, nc) = (m.net_of(a.id), m.net_of(c.id));
    if na.is_some() && na == nc {
        return Err(format!("{} und {} sind schon verbunden", a.name, c.name));
    }
    // was der neue Leiter danach verbinden darf: die Anschlüsse beider Netze
    let pins_of = |n: Option<usize>, own: ElementId| n.and_then(|n| m.nets.get(n)).map(|n| n.pins.clone()).unwrap_or_else(|| vec![own]);
    let mut allowed = pins_of(na, a.id);
    allowed.extend(pins_of(nc, c.id));
    allowed.sort();
    allowed.dedup();

    let frames: Vec<[f64; 4]> = m.devices.iter().filter_map(|d| d.frame).collect();
    let wires: Vec<(P, P)> = m.wires.iter().map(|w| (w.a, w.b)).collect();
    let mut points: Vec<P> = m.devices.iter().flat_map(|d| d.pins.iter()).filter(|p| p.id != a.id && p.id != c.id).map(|p| p.at).collect();
    points.extend(m.junctions.iter().map(|j| j.at));
    points.extend(m.wires.iter().flat_map(|w| [w.a, w.b]).filter(|p| dist(*p, a.at) > 0.01 && dist(*p, c.at) > 0.01));
    let h = &m.header;
    let bounds = if h.has_frame() { Some([h.frame[0], h.frame[1], h.frame[0] + h.frame[2], h.frame[1] + h.frame[3]]) } else { h.page_area() };
    let keep = Keep { wires: &wires, points: &points, bounds };
    let path = route_clear(a.at, c.at, &frames, &keep, grid)
        .ok_or_else(|| format!("Kein freier Weg von {} nach {} (Geräte, Leitungen oder Anschlüsse im Weg). Setze die Geräte anders oder zeichne den Weg mit draw_wire.", a.name, c.name))?;

    let tx = s.begin();
    let mut ids = Vec::new();
    for w in path.windows(2) {
        if let Some(id) = s.add_line(page, w[0], w[1], style) {
            ids.push(id);
        }
    }
    // am Modell prüfen: ein Leiter von Anschluss zu Anschluss, das Netz hat nur die erlaubten Anschlüsse
    let after = s.model(page).ok_or("Blatt nicht gefunden")?;
    let ok = ids.first().and_then(|w| after.conductor_of(*w)).is_some_and(|k| {
        let ends = [k.a, k.b];
        ends.contains(&End::Pin(a.id)) && ends.contains(&End::Pin(c.id)) && after.nets.get(k.net).is_some_and(|n| n.pins.iter().all(|p| allowed.binary_search(p).is_ok()))
    });
    if !ok {
        tx.rollback(s);
        return Err(format!("Der Weg von {} nach {} hätte eine andere Leitung oder einen anderen Anschluss berührt; nichts gezeichnet. Zeichne ihn mit draw_wire.", a.name, c.name));
    }
    Ok(Drawn { from: a.name.clone(), to: c.name.clone(), path, wires: ids })
}

fn dist(a: P, b: P) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
