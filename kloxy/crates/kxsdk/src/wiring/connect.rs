//! Connecting by name: `-K1:13` → `-X1:5`, or to a rail (`L+`). Whoever connects names pins, not coordinates; the path
//! is laid by the engine ([`crate::wiring::linemode::route_clear`]): around devices, other wires only crossing, avoiding foreign pins
//! and junctions, inside the drawing frame. Then it checks on the model that the new conductor connects exactly the two pins
//! and touches no other net; otherwise the page stays as it was.

use crate::geom::P;
use crate::wiring::linemode::{route_clear, Keep};
use kxmodel::edit::{Book, Edit, History, Schematic, Stroke};
use kxmodel::{ElementId, End, Sheet};

/// A pin on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct PinAt {
    pub id: ElementId,
    pub at: P,
    /// what it is called: `-K1:13`
    pub name: String,
}

/// Tag for comparing: without the sign `-`, without spaces, upper case.
fn norm(tag: &str) -> String {
    tag.trim().trim_start_matches('-').replace([' ', '\n'], "").to_uppercase()
}

/// Tag of a representation on the page: its own, otherwise the device's (contacts show none).
fn tag_of(s: &dyn Book, page: i64, d: &kxmodel::Placement) -> String {
    let own = d.tag();
    if !own.is_empty() {
        return own;
    }
    d.placement.map(|p| s.tag_of(p, page)).filter(|t| !t.starts_with("Sym ")).unwrap_or_default()
}

/// The model of sheet `page`.
fn model_of<S: Schematic + ?Sized>(s: &mut S, page: i64) -> Result<std::sync::Arc<Sheet>, String> {
    let id = s.open_sheet(page).ok_or("Blatt nicht gefunden")?;
    s.sheet(id).ok_or_else(|| "Blatt nicht gefunden".to_string())
}

/// The pins `name` (`-K1:13`, `K1:13`) means on the page. A terminal can have the same name at the top and
/// the bottom; then there are two. If a conductor with a free end hangs on the pin (the wires above the terminals of a
/// field feeder), the point lies there: the connection is made at the open end. An error says which devices or
/// pins exist.
pub fn find_pins(s: &dyn Book, page: i64, m: &Sheet, name: &str) -> Result<Vec<PinAt>, String> {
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

/// The free end of a conductor that hangs on the pin `pin` (at one end or in the middle).
fn open_end(m: &Sheet, pin: ElementId) -> Option<P> {
    m.conductors_at(End::Pin(pin)).find_map(|c| match (c.a, c.b) {
        (End::Free, _) => c.path.first().copied(),
        (_, End::Free) => c.path.last().copied(),
        _ => None,
    })
}

/// What a connection drew.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub from: String,
    pub to: String,
    /// bend points from `from` to `to`
    pub path: Vec<P>,
    /// the new wire pieces and, at a rail, the new junction
    pub wires: Vec<ElementId>,
}

/// An end as it was named: pins (`-K1:13`) or a rail of the page (`L+`).
enum Named {
    Pins(Vec<PinAt>),
    Rail(crate::wiring::kits::Rail),
}

fn named(s: &dyn Book, page: i64, m: &Sheet, rails: &[crate::wiring::kits::Rail], name: &str) -> Result<Named, String> {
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

/// The second end of a connection: a pin or a tap on a rail.
struct Target {
    at: P,
    name: String,
    /// pin where the conductor ends; `None` at a rail
    pin: Option<ElementId>,
    /// net at the target (at a rail that of the rail)
    net: Option<usize>,
    /// at a rail: does the tap need a junction (not at the end, not one there already)?
    junction: bool,
}

/// Connects two ends on page `page` with a wire of stroke `style`: two pins (`-K1:13`, `-X1:5`) or
/// a pin and a rail (`L+`; the wire meets it perpendicular, with a junction). If both are already
/// in the same net: error. If no free path is found or the path touched another net, the page stays
/// unchanged.
pub fn connect<S: Schematic + History>(s: &mut S, page: i64, from: &str, to: &str, style: &Stroke, grid: f64) -> Result<Drawn, String> {
    let m = model_of(s, page)?;
    let rails = crate::wiring::kits::rails_of(&m);
    let (ea, ec) = (named(s, page, &m, &rails, from)?, named(s, page, &m, &rails, to)?);
    route(s, page, &m, (ea, ec), style, grid)
}

/// Route by sheet-local pin identity even when different groups repeat a tag.
pub fn connect_pins<S: Schematic + History>(s: &mut S, page: i64, ends: [ElementId; 2], style: &Stroke, grid: f64) -> Result<Drawn, String> {
    let m = model_of(s, page)?;
    let endpoint = |id: ElementId| {
        let pin = m.devices.iter().flat_map(|d| &d.pins).find(|p| p.id == id).ok_or("Anschluss fehlt oder ist gesperrt.")?;
        Ok::<_, String>(Named::Pins(vec![PinAt { id, at: open_end(&m, id).unwrap_or(pin.at), name: pin.name.clone() }]))
    };
    route(s, page, &m, (endpoint(ends[0])?, endpoint(ends[1])?), style, grid)
}

fn route<S: Schematic + History>(s: &mut S, page: i64, m: &Sheet, (ea, ec): (Named, Named), style: &Stroke, grid: f64) -> Result<Drawn, String> {
    // (pin, targets, target listed first?)
    let (pins, targets, flipped): (Vec<PinAt>, Vec<Target>, bool) = match (ea, ec) {
        (Named::Pins(a), Named::Pins(c)) => (a, c.into_iter().map(|p| Target { at: p.at, name: p.name, pin: Some(p.id), net: m.net_of(p.id), junction: false }).collect(), false),
        (Named::Pins(a), Named::Rail(r)) => {
            let t = taps(m, &a, &r, grid)?;
            (a, t, false)
        }
        (Named::Rail(r), Named::Pins(c)) => {
            let t = taps(m, &c, &r, grid)?;
            (c, t, true)
        }
        (Named::Rail(_), Named::Rail(_)) => return Err("Zwei Schienen verbindet connect nicht; nenne mindestens einen Anschluss.".into()),
    };
    // the nearest pairs first (terminals above/below, taps beside the pin)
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
    // what the new conductor may connect afterwards: the pins of both nets
    let pins_of = |n: Option<usize>, own: Option<ElementId>| n.and_then(|n| m.nets.get(n)).map(|n| n.pins.clone()).unwrap_or_else(|| own.into_iter().collect());
    let frames: Vec<[f64; 4]> = m.devices.iter().chain(&m.locked_devices).filter_map(|d| d.frame.or(d.bbox)).collect();
    let wires: Vec<(P, P)> = m.wires.iter().map(|w| (w.a, w.b)).collect();
    let h = &m.header;
    let bounds = if h.has_frame() { Some([h.frame[0], h.frame[1], h.frame[0] + h.frame[2], h.frame[1] + h.frame[3]]) } else { h.page_area() };
    // route all pairs first, then try the path with the fewest bends first, the shorter one on a tie (a tap one grid
    // step beside the pin can save the detour round the own device)
    let mut routed: Vec<(&PinAt, &Target, Vec<ElementId>, Vec<P>)> = Vec::new();
    for (a, c) in pairs {
        let mut allowed = pins_of(m.net_of(a.id), Some(a.id));
        allowed.extend(pins_of(c.net, c.pin));
        allowed.sort();
        allowed.dedup();
        let mut points: Vec<P> = m.devices.iter().chain(&m.locked_devices).flat_map(|d| d.pins.iter()).filter(|p| p.id != a.id && Some(p.id) != c.pin).map(|p| p.at).collect();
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
        let mark = s.mark();
        let pieces: Vec<(P, P)> = path.windows(2).map(|w| (w[0], w[1])).collect();
        let mut ids = crate::ops::add_wires(s, page, &pieces, Some(style), false);
        if c.junction {
            if let Ok(dot) = crate::ops::apply(s, page, |sheet| Edit::AddJunction { sheet, at: c.at }) {
                ids.extend(dot.new);
            }
        }
        // check on the model: the conductor starts at the pin, ends at the target, and its net has only the allowed pins
        let after = model_of(s, page)?;
        let ok = ids.first().and_then(|w| after.conductor_of(*w)).is_some_and(|k| {
            let ends = [k.a, k.b];
            let at_target = match c.pin {
                Some(p) => k.touches(End::Pin(p)),
                None => ends.iter().any(|e| matches!(e, End::Junction(_) | End::Joint)),
            };
            k.touches(End::Pin(a.id)) && at_target && after.nets.get(k.net).is_some_and(|n| n.pins.iter().all(|p| allowed.binary_search(p).is_ok()))
        });
        if !ok {
            s.rewind(mark);
            continue;
        }
        let (from, to) = names(a, c);
        return Ok(Drawn { from, to, path, wires: ids });
    }
    let (f, t) = names(a0, c0);
    Err(format!("Kein freier Weg von {f} nach {t} (Geräte, Leitungen oder Anschlüsse im Weg). Setze die Geräte anders oder zeichne den Weg mit draw_wire."))
}

/// Taps on the rail `r` for the pins `pins`: straight above or below the pin, then up to four
/// grid steps beside it each (if a wire already leaves there).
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
            // at the end of the rail or on a junction no new one is needed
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
