//! Device types from manufacturer data: the connection picture of an article (terminals, supply, signal; often
//! filled from its ETIM features) becomes a draft type. Every value is estimated until a person confirms it.

use crate::device_type::{Conn, ConnRole, Current, DeviceType, Limits, Origin};
use crate::model::{Meta, Product, Status};

/// The role of a terminal by its label and what it carries (`L`, `+24 V`, `⊥`, `Y`).
pub fn guess_role(name: &str, function: &str) -> ConnRole {
    let norm = |s: &str| s.trim().to_lowercase().replace(' ', "");
    let (n, f) = (norm(name), norm(function));
    let any = |words: &[&str]| words.iter().any(|w| n == *w || f == *w);
    let starts = |words: &[&str]| words.iter().any(|w| f.starts_with(w));
    if any(&["pe", "⏚", "erde"]) {
        ConnRole::Pe
    } else if any(&["n"]) {
        ConnRole::N
    } else if any(&["l", "l1", "l2", "l3", "~", "230v", "230vac"]) {
        ConnRole::L
    } else if any(&["⊥", "-", "−", "0v", "gnd", "g0", "m", "minus"]) {
        ConnRole::Zero
    } else if any(&["+", "g", "v+", "+24v", "24v", "plus"]) || starts(&["+24", "24v"]) {
        ConnRole::Plus
    } else if any(&["y", "stellsignal", "eingang"]) || starts(&["stell"]) {
        ConnRole::SignalIn
    } else if any(&["u", "x", "signal", "rückmeldung", "ausgang", "messwert"]) || starts(&["rück", "mess"]) {
        ConnRole::SignalOut
    } else if any(&["a", "b", "d+", "d-", "mbus", "m-bus", "bus"]) {
        ConnRole::Bus
    } else if any(&["schirm", "shield", "sh"]) {
        ConnRole::Shield
    } else {
        ConnRole::Other
    }
}

/// Voltage and kind of current of a supply text (`24 V AC/DC`, `230 V AC`, `24VDC`).
pub fn parse_supply(s: &str) -> (Option<f64>, Option<Current>) {
    let t = s.to_uppercase().replace(',', ".");
    let digits: String = t.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let volts = digits.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0);
    let current = match (t.contains("AC"), t.contains("DC")) {
        (true, true) => Some(Current::AcDc),
        (true, false) => Some(Current::Ac),
        (false, true) => Some(Current::Dc),
        _ if t.contains('~') => Some(Current::Ac),
        _ => None,
    };
    (volts, current)
}

/// Use the device prefix before limiting the length of the file name.
pub fn device_type_id(maker: &str, typ: &str) -> String {
    crate::import::entry_id("geraet", maker, typ)
}

/// A draft device type for the article `p`: its terminals with roles guessed from label and function, supply and
/// signal as limits. Without terminals: supply terminals by the kind of current, and the signal on two terminals.
/// All connections estimated.
pub fn from_product(p: &Product) -> DeviceType {
    let id = device_type_id(&p.maker, &p.typ);
    let c = p.connection.clone().unwrap_or_default();
    let (volts, current) = parse_supply(&c.supply);
    let supply = Limits { volts, current, ..Default::default() };
    let signal = Limits { signals: Some(c.signal.trim()).filter(|s| !s.is_empty()).map(|s| vec![s.to_string()]).unwrap_or_default(), ..Default::default() };
    let limits = |role: ConnRole| match role {
        ConnRole::L | ConnRole::N | ConnRole::Plus | ConnRole::Zero if !c.supply.trim().is_empty() => supply.clone(),
        ConnRole::SignalIn | ConnRole::SignalOut => signal.clone(),
        _ => Limits::default(),
    };
    let conn = |name: &str, label: &str, role: ConnRole| Conn { name: name.into(), label: label.into(), role, limits: limits(role), origin: Origin::Estimated, ..Default::default() };
    let mut connections: Vec<Conn> = c.terminals.iter().map(|t| conn(&t.name, &t.function, guess_role(&t.name, &t.function))).collect();
    if connections.is_empty() {
        if volts.is_some() || current.is_some() {
            let mains = current == Some(Current::Ac) && volts.is_some_and(|v| v > 50.0);
            let names: &[(&str, ConnRole)] = if mains { &[("L", ConnRole::L), ("N", ConnRole::N), ("PE", ConnRole::Pe)] } else { &[("+", ConnRole::Plus), ("-", ConnRole::Zero)] };
            connections.extend(names.iter().map(|(n, r)| conn(n, "", *r)));
        }
        if !signal.signals.is_empty() {
            connections.extend(["S1", "S2"].iter().map(|n| conn(n, "", ConnRole::SignalOut)));
        }
    }
    DeviceType { meta: Meta { status: Status::Draft, ..Meta::new(&id) }, maker: p.maker.clone(), typ: p.typ.clone(), name: p.name.clone(), connections, ..Default::default() }
}

/// Confirms the estimated connections of the type (all, or the one named `name`, also in options): they count as
/// entered from then on. Returns how many were confirmed.
pub fn confirm(t: &mut DeviceType, name: Option<&str>) -> usize {
    let mut n = 0;
    let conns = t.connections.iter_mut().chain(t.options.iter_mut().flat_map(|o| o.connections.iter_mut()));
    for c in conns.filter(|c| c.origin == Origin::Estimated && name.is_none_or(|x| x.trim() == c.name)) {
        c.origin = Origin::Stored;
        n += 1;
    }
    n
}

/// How many connections of the type (with those of its options) are still estimated.
pub fn estimated(t: &DeviceType) -> usize {
    t.connections.iter().chain(t.options.iter().flat_map(|o| o.connections.iter())).filter(|c| c.origin == Origin::Estimated).count()
}
