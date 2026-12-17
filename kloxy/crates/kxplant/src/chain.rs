//! Unit chain: from a unit in the principle diagram, draw its branch in the circuit diagram in one step, as in the
//! reference project one column per sensor (terminals, cable, field device, the principle symbol as part symbol of
//! the device), with the supply cores up to the rails and, with native PLC cards, a PLC box linked with a free
//! channel row. The caller prepares the tool, places the field branch and holds the undo step.

use crate::plc::draw;
use kxmodel::edit::{Edit, NewField};
use kxmodel::plcnative::{parse_address, NatChannel, NativePlc};
use kxmodel::symbol::SymbolDefinition;
use kxsdk::api::library::plc as ps;
use kxsdk::api::principle::view;
use kxsdk::api::sync::SyncStore;
use kxsdk::api::wiring::feeder::STUB;
use std::rc::Rc;

/// Where the chain comes from: the principle symbol and what the device should carry.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainSrc {
    pub page: i64,
    pub sym: kxmodel::PlacementId,
    pub aks: String,
    /// `tx1` plant, `tx2` function, `tx3` AKS
    pub texts: [String; 3],
    /// name of the field device in the library
    pub device: String,
    /// place the PLC box too (`sps=nein` switches it off)
    pub plc: bool,
    /// wanted channel (address), else the first free fitting one
    pub channel: Option<String>,
}

/// Distance of the PLC box above the top supply rail (reference: rail 674, box 814) or above the terminal line.
pub const BOX_ABOVE: f64 = 140.0;

/// PLC channel kind for the device letter: sensor AI, actuator AO, motor DO.
pub fn channel_kind(letter: char) -> &'static str {
    match letter {
        'Y' => "AO",
        'M' => "DO",
        _ => "AI",
    }
}

/// Supply pin of a field device (UB+, 24V, GND, 0V, PE, N, L …), no signal.
pub fn is_supply(pin: &str) -> bool {
    supply_of(pin).is_some()
}

/// Potential of a supply rail or supply pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    /// +24 V (UB+, 24V, G, L+, "+")
    Plus,
    /// reference (GND, 0V, G0, M, "-")
    Minus,
    L,
    N,
    PE,
}

/// Potential of a name. Rails carry it at the reference at their end ("55F5/4/+", "55F5/-", "L1"), devices at the pin
/// ("UB+", "GND", Belimo "G"/"G0"). With composed names the last part counts.
pub fn supply_of(name: &str) -> Option<Supply> {
    let one = |t: &str| -> Option<Supply> {
        let u = t.trim().to_ascii_uppercase().replace(' ', "");
        Some(match u.as_str() {
            "+" | "L+" | "UB+" | "UB" | "U+" | "V+" | "G" | "24V" | "+24V" | "24V+" | "24VDC" | "24VAC" | "AC24V" | "DC24V" => Supply::Plus,
            "-" | "L-" | "UB-" | "M" | "0V" | "GND" | "G0" | "-24V" => Supply::Minus,
            "L" | "L1" | "L2" | "L3" => Supply::L,
            "N" => Supply::N,
            "PE" => Supply::PE,
            _ if u.starts_with("GND") => Supply::Minus,
            _ if u.starts_with("UB+") || u.starts_with("24V") => Supply::Plus,
            _ => return None,
        })
    };
    one(name).or_else(|| name.rsplit(['/', ':']).next().and_then(one))
}

/// Does the device have its own supply (UB+, 24V, G, L)? Then its GND belongs to the rail (3-wire sensor of the
/// reference: UB+ and GND to the rails, AOU1 to the box); else `M`/GND is the reference of the signal (passive sensor
/// `B`/`M`) and goes with it to the box.
fn has_feed(names: &[String]) -> bool {
    names.iter().any(|n| matches!(supply_of(n), Some(Supply::Plus | Supply::L)))
}

/// Power pin of a motor (U1, V2, W1 …): goes through the contactor, never to a PLC box.
fn is_power(name: &str) -> bool {
    let u = name.trim().to_ascii_uppercase();
    let mut c = u.chars();
    matches!(c.next(), Some('U' | 'V' | 'W')) && c.next().is_some_and(|d| d.is_ascii_digit())
}

/// Cores to the supply rails: index and potential.
pub fn rail_cores(names: &[String]) -> Vec<(usize, Supply)> {
    let feed = has_feed(names);
    names.iter().enumerate().filter_map(|(i, n)| supply_of(n).filter(|s| *s != Supply::Minus || feed).map(|s| (i, s))).collect()
}

/// x positions of the cores that go to the box, in the order of the box terminals: the last signal core to terminal 0;
/// two signal cores (2-wire sensor, `B`/`M`) at a box with two terminals: the signal to 0, the reference to 1. Empty if
/// the device has no signal core (motor).
pub fn signal_cores(names: &[String], xs: &[f64], box_pins: usize) -> Vec<f64> {
    let feed = has_feed(names);
    let name = |i: usize| names.get(i).map(String::as_str).unwrap_or("");
    let sig: Vec<usize> = (0..xs.len())
        .filter(|i| {
            !is_power(name(*i))
                && match supply_of(name(*i)) {
                    None => true,
                    Some(Supply::Minus) => !feed,
                    _ => false,
                }
        })
        .collect();
    let main = sig.iter().rev().find(|i| supply_of(name(**i)) != Some(Supply::Minus)).or(sig.last()).copied();
    match main {
        // two signal cores at a box with two terminals: the signal to terminal 0, the reference (or the second core) to 1
        Some(m) if box_pins >= 2 && sig.len() == 2 => {
            let other = if sig[0] == m { sig[1] } else { sig[0] };
            // two equal cores (1, 2): left to right, so neither crosses the other
            if supply_of(name(other)) == Some(Supply::Minus) {
                vec![xs[m], xs[other]]
            } else {
                vec![xs[sig[0]], xs[sig[1]]]
            }
        }
        Some(m) => vec![xs[m]],
        None => vec![],
    }
}

/// Free channel row for the box: first one with the data point of the AKS (`L01.TF11.…`), then the first free one
/// without assignment of the fitting kind, with cards and stations first that already have boxes on this page or for
/// this plant (`page`, `plant`). `want`: address of a certain channel.
pub fn pick_channel(nat: &NativePlc, kind: &str, aks: &str, page: i64, plant: &str, want: Option<&str>) -> Result<Option<NatChannel>, String> {
    let station = |a: &str| parse_address(a).map(|x| x.0);
    let near = |c: &NatChannel| c.boxed.as_ref().is_some_and(|b| b.page == page) || (!plant.trim().is_empty() && c.plant.trim().eq_ignore_ascii_case(plant.trim()));
    let cards: Vec<kxmodel::PlacementId> = nat.cards.iter().filter(|c| c.channels.iter().any(near)).map(|c| c.sym).collect();
    let stations: Vec<u32> = nat.cards.iter().flat_map(|c| c.channels.iter()).filter(|c| near(c)).filter_map(|c| station(&c.address)).collect();
    let rank = |card: kxmodel::PlacementId, addr: &str| {
        if cards.contains(&card) {
            0
        } else if station(addr).is_some_and(|s| stations.contains(&s)) {
            1
        } else {
            2
        }
    };
    let mut ordered: Vec<(usize, &NatChannel)> = nat.cards.iter().flat_map(|c| c.channels.iter().map(move |x| (c.sym, x))).map(|(card, x)| (rank(card, &x.address), x)).collect();
    ordered.sort_by_key(|x| x.0);
    let chans = || ordered.iter().map(|x| x.1);
    if let Some(w) = want.map(str::trim).filter(|w| !w.is_empty()) {
        let c = chans().find(|c| c.address.eq_ignore_ascii_case(w)).ok_or_else(|| format!("Kanal {w} gibt es nicht."))?;
        if let Some(b) = &c.boxed {
            return Err(format!("Kanal {w} ist schon gezeichnet (/{}).", b.lage));
        }
        return Ok(Some(c.clone()));
    }
    let free = || chans().filter(|c| c.boxed.is_none());
    let of_kind = |c: &&NatChannel| parse_address(&c.address).is_some_and(|a| a.2 == kind);
    let pre = format!("{}.", aks.trim().to_uppercase());
    if !aks.trim().is_empty() {
        if let Some(c) = free().filter(of_kind).find(|c| c.dp.to_uppercase().starts_with(&pre)).or_else(|| free().find(|c| c.dp.to_uppercase().starts_with(&pre))) {
            return Ok(Some(c.clone()));
        }
    }
    Ok(free().filter(of_kind).find(|c| c.dp.is_empty() && c.text.is_empty()).cloned())
}

/// Device letter for a principle symbol: from the library sign (`KTB002`, `S3Y016`: third place), else from the name
/// (sensor, damper, pump …).
pub fn device_letter(sign: &str, name: &str) -> Option<char> {
    let c = sign.trim().chars().nth(2).filter(|c| c.is_ascii_uppercase());
    if let Some(c) = c.filter(|c| matches!(c, 'B' | 'M' | 'Y')) {
        return Some(c);
    }
    let n = name.to_lowercase();
    let any = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if any(&["fühler", "fuehler", "sensor", "temp", "druck", "feuchte", "thermostat", "wächter", "messung"]) {
        Some('B')
    } else if any(&["klappe", "ventil", "antrieb", "stell"]) {
        Some('Y')
    } else if any(&["pumpe", "ventilator", "motor", "lüfter", "verdichter"]) {
        Some('M')
    } else {
        c
    }
}

/// Supply cores (UB+, GND, L, N, PE) from above the terminals up to the rail of their potential, with a junction.
/// Rails are horizontal wires above the terminals that cross the core; their potential is at the reference at their
/// end (reference: `55F5/4/+` top, `55F5/-` bottom). Of several fitting ones the nearest. Returns its part of the message.
pub fn supply<S: SyncStore + ?Sized>(s: &mut S, page: i64, k: f64, cores: &[(f64, String)]) -> String {
    let Some(m) = view::model(s, page) else { return String::new() };
    let devs = s.devices();
    // rails: (y, x from, x to, potential)
    let mut rails: Vec<(f64, f64, f64, Option<Supply>)> = Vec::new();
    for w in &m.wires {
        let v = [w.a[0], w.a[1], w.b[0], w.b[1]];
        if !((v[1] - v[3]).abs() < 0.01 && v[1] > k + STUB + 0.5) {
            continue;
        }
        // the potential a rail carries: the name of a supply break point or channel on its net
        let pot = m.net_of(w.id).and_then(|n| m.nets.get(n)).and_then(|net| {
            net.pins.iter().find_map(|pin| {
                let d = m.device_of(*pin)?;
                let p = devs.placement(d.placement?)?;
                if p.role != kxmodel::Role::LinkedPart || !matches!(p.class, kxmodel::Class::Break | kxmodel::Class::PlcChannel) {
                    return None;
                }
                supply_of(&d.pins.iter().find(|q| q.id == *pin)?.name)
            })
        });
        rails.push((v[1], v[0].min(v[2]), v[0].max(v[2]), pot));
    }
    let mut pieces = Vec::new();
    let mut missing = Vec::new();
    let names: Vec<String> = cores.iter().map(|c| c.1.clone()).collect();
    for (i, want) in rail_cores(&names) {
        let (x, name) = (&cores[i].0, &cores[i].1);
        let crossing = rails.iter().filter(|r| r.1 <= *x && r.2 >= *x);
        match crossing.clone().filter(|r| r.3 == Some(want)).map(|r| r.0).min_by(f64::total_cmp) {
            Some(y) => pieces.push(([*x, k + STUB], [*x, y])),
            None if crossing.count() > 0 => missing.push(name.clone()),
            None => {}
        }
    }
    if !pieces.is_empty() {
        kxsdk::api::ops::add_wires(s, page, &pieces, None, true);
    }
    let mut msg = String::new();
    if !pieces.is_empty() {
        msg.push_str(&format!("; {} Speiseader{} an die Schienen", pieces.len(), if pieces.len() == 1 { "" } else { "n" }));
    }
    if !missing.is_empty() {
        msg.push_str(&format!("; keine Schiene für {} gefunden (Potential am Verweis fehlt)", missing.join(", ")));
    }
    msg
}

/// The field branch the chain drew: its sheet, the height of its terminal line, the cores (x and pin name) and its field
/// device.
#[derive(Clone, Copy)]
pub struct Branch<'a> {
    pub page: i64,
    pub k: f64,
    pub cores: &'a [(f64, String)],
    pub dev: kxmodel::PlacementId,
}

/// Places the PLC box above the branch, links it with a free channel row and draws the signal core up. Without PLC
/// cards (`nat`) nothing; without a free channel or room a message instead of the box (the chain stays).
/// `box_symbol` gives the box symbol for its id. Returns its part of the message.
pub fn plc_box(s: &mut dyn SyncStore, nat: &NativePlc, branch: &Branch, src: &ChainSrc, mut box_symbol: impl FnMut(&str) -> Option<Rc<SymbolDefinition>>) -> Result<String, String> {
    let Branch { page, k, cores, dev } = *branch;
    use kxmodel::Field;
    if nat.cards.is_empty() {
        return Ok(String::new());
    }
    let devs = s.devices();
    let letter = devs.placement(dev).filter(|p| field_device(p)).and_then(|p| p.letter.chars().next()).unwrap_or('B');
    let ckind = channel_kind(letter);
    let Some(ch) = pick_channel(nat, ckind, &src.aks, page, &src.texts[0], src.channel.as_deref())? else {
        return Ok(format!("; keine freie SPS-Kanalzeile {ckind}, Box nicht gesetzt"));
    };
    let pins = devs.placement(ch.row).map(|p| p.pins.len()).unwrap_or(1).max(1);
    let id = ps::box_for(pins);
    let file = box_symbol(id).ok_or("SPS-Box fehlt in den Bibliotheken.")?;
    let bpins = file.pin_list();
    let p0 = bpins.iter().find(|q| q.0.trim() == "0").or(bpins.first()).map(|q| q.1).unwrap_or([0.0, 0.0]);
    let names: Vec<String> = cores.iter().map(|c| c.1.clone()).collect();
    let xs: Vec<f64> = cores.iter().map(|c| c.0).collect();
    let up = signal_cores(&names, &xs, bpins.len());
    let Some(&sx) = up.first() else { return Ok("; das Gerät hat keine Signalader für die SPS (Motor über Schütz), Box nicht gesetzt".into()) };
    // height: above the top supply rail the signal core crosses, else above the terminal line
    let d = view::model(s, page).ok_or("Blatt nicht geladen.")?;
    let paper = d.header.paper;
    let rail = d
        .lines()
        .into_iter()
        .map(|(_, a, b)| [a[0], a[1], b[0], b[1]])
        .filter(|v| (v[1] - v[3]).abs() < 0.01 && v[1] > k + STUB + 0.5 && v[0].min(v[2]) <= sx && v[0].max(v[2]) >= sx)
        .map(|v| v[1])
        .fold(f64::NEG_INFINITY, f64::max);
    let by = if rail.is_finite() { rail } else { k } + BOX_ABOVE;
    let at = [sx - p0[0], by - p0[1]];
    let fr = file.frame;
    let rect = [at[0] + fr[0], at[1] + fr[1], fr[2], fr[3]];
    if rect[1] + rect[3] > paper[1] + paper[3] - 10.0 {
        return Ok("; kein Platz für die SPS-Box über dem Abgang (Blatt zu niedrig)".into());
    }
    let hit = |r: &[f64; 4]| r[0] < rect[0] + rect[2] && rect[0] < r[0] + r[2] && r[1] < rect[1] + rect[3] && rect[1] < r[1] + r[3];
    if d.devices.iter().filter_map(|g| g.frame).any(|f| hit(&[f[0], f[1], f[2] - f[0], f[3] - f[1]])) {
        return Ok("; über dem Abgang ist kein Platz für die SPS-Box".into());
    }
    // channel row: plant and description from the device if it has none (the box takes them on linking)
    if ch.plant.is_empty() && !src.texts[0].is_empty() {
        draw::set_channel_text(s, ch.row, Field::Text(2), &src.texts[0])?;
    }
    if ch.text.is_empty() && !src.texts[1].is_empty() {
        draw::set_channel_text(s, ch.row, Field::Text(3), &src.texts[1])?;
    }
    let placed = kxsdk::api::ops::place(s, page, &file, at, None).map_err(|e| e.to_string())?;
    let bx = view::model(s, page).and_then(|m| m.placement_of(placed.iter().copied())).ok_or("SPS-Box ohne Symbolnummer.")?;
    draw::relink(s, bx, Some(ch.row), None)?;
    // signal core(s) from above the terminals to the box terminals
    // (terminal 1 not exactly above its core: up to 20 pt below the box, across, up to the terminal)
    let mut pieces = Vec::new();
    for (n, x) in up.iter().enumerate() {
        let pin = bpins.iter().find(|q| q.0.trim() == n.to_string()).or(bpins.get(n)).map(|q| [at[0] + q.1[0], at[1] + q.1[1]]).unwrap_or([*x, by]);
        if (pin[0] - x).abs() < 0.01 {
            pieces.push(([*x, k + STUB], [*x, pin[1]]));
        } else {
            let knee = pin[1] - 20.0;
            pieces.push(([*x, k + STUB], [*x, knee]));
            pieces.push(([*x, knee], [pin[0], knee]));
            pieces.push(([pin[0], knee], pin));
        }
    }
    kxsdk::api::ops::add_wires(s, page, &pieces, None, false);
    let card = nat.cards.iter().find(|c| c.channels.iter().any(|x| x.row == ch.row)).map(|c| c.tag.clone()).unwrap_or_default();
    Ok(format!("; SPS-Box {card} {} verknüpft", ch.address))
}

/// New text fields of the device for plant, function and AKS it does not have (only with text): one below the other
/// under the lowest existing text, aligned with the tag, font like the existing text field.
pub fn device_text_fields<S: SyncStore + ?Sized>(s: &S, page: i64, dev: kxmodel::PlacementId, src: &ChainSrc) -> Vec<NewField> {
    use kxmodel::Field;
    let Some(d) = view::model(s, page) else { return vec![] };
    let boxes = view::text_rects(s, page);
    let mut own: Vec<&kxmodel::DevText> = d.texts_of(dev).filter(|t| t.field != Field::Pin && t.field != Field::Label).collect();
    own.sort_by_key(|t| (d.pos_of(t.id), t.id));
    let missing: Vec<Field> = (1..=3u8).filter(|n| !src.texts[*n as usize - 1].is_empty() && !own.iter().any(|t| t.field == Field::Text(*n))).map(Field::Text).collect();
    if missing.is_empty() {
        return vec![];
    }
    let rects: Vec<(&Field, [f64; 4])> = own.iter().filter_map(|t| boxes.get(&t.id).map(|r| (&t.field, *r))).collect();
    let size = own.iter().find(|t| matches!(t.field, Field::Text(_))).map(|t| t.size).filter(|v| *v > 0.0).unwrap_or(9.0);
    let x = rects.iter().find(|r| *r.0 == Field::Tag).or(rects.first()).map(|r| r.1[0]);
    let low = rects.iter().map(|r| r.1[1]).fold(f64::INFINITY, f64::min);
    let (x, low) = match (x, low.is_finite()) {
        (Some(x), true) => (x, low),
        _ => {
            let Some((origin, rect)) = princlabel_geometry(s, page, dev) else { return vec![] };
            (rect[0] + rect[2] + 4.0, origin[1])
        }
    };
    let step = size.max(9.0) + 3.0;
    missing.into_iter().enumerate().map(|(i, field)| NewField { field, at: [x, low - step * (i as f64 + 1.0)], size }).collect()
}

/// Field device in the circuit diagram (`MGer_*`): main symbol of a sensor, actuator, motor or other device.
pub fn field_device(p: &kxmodel::PlacementInfo) -> bool {
    p.role == kxmodel::Role::Main && matches!(p.class, kxmodel::Class::Field(_) | kxmodel::Class::Equipment)
}

/// Insertion point and frame of a placed symbol.
pub fn princlabel_geometry<S: SyncStore + ?Sized>(s: &S, page: i64, sym: kxmodel::PlacementId) -> Option<([f64; 2], [f64; 4])> {
    view::symbol_frame(s, page, sym)
}

/// Writes plant, function and AKS onto the field device; missing fields go below its texts.
pub fn label_device<S: SyncStore + ?Sized>(s: &mut S, page: i64, dev: kxmodel::PlacementId, src: &ChainSrc) -> Result<(), String> {
    let view = view::model(s, page).and_then(|m| m.placement(dev).map(|p| p.symbol)).ok_or("Das Gerät steht nicht auf diesem Blatt.")?;
    for (i, t) in src.texts.iter().enumerate() {
        kxsdk::api::ops::apply(s, page, |sheet| Edit::SetNumberedText { sheet, device: view, number: i as u8 + 1, text: t.clone() }).map_err(|e| e.to_string())?;
    }
    let fields = device_text_fields(s, page, dev, src);
    if !fields.is_empty() {
        kxsdk::api::ops::apply(s, page, |sheet| Edit::AddFields { sheet, view, fields }).map_err(|e| e.to_string())?;
    }
    Ok(())
}
