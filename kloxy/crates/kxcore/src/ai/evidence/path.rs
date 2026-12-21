//! Observe individual named pins in the live sheet graphs. Labels are never conductors.
use crate::workspace::Workspace;
use kxmodel::{ElementId, PlacementId, Potentials};
use kxsdk::api::tools::Endpoint;
use serde_json::{json, Value};

struct Contact {
    page: i64,
    symbol: PlacementId,
    pin: ElementId,
    net: usize,
    potential: usize,
    wires: Vec<u32>,
}

fn connected(p: &Potentials, a: &Contact, b: &Contact) -> bool {
    if a.potential != b.potential || a.wires.is_empty() || b.wires.is_empty() {
        return false;
    }
    if a.page == b.page && a.net == b.net {
        return a.symbol != b.symbol;
    }
    if a.page == b.page {
        return a.symbol == b.symbol && p.fact(a.symbol).is_some_and(|x| p.sym_pins.get(&a.symbol).is_some_and(|pins| x.conducts_through(pins.len())));
    }
    let Some((left, right)) = p.continuation((a.page, a.net), (b.page, b.net)) else { return false };
    [(a.symbol, left), (b.symbol, right)].iter().all(|&(sym, reference)| p.fact(sym).is_some_and(|f| !f.is_break() || sym == reference))
}

pub(crate) fn inspect(w: &mut Workspace, pins: &[Endpoint], forbidden: bool) -> Result<(Value, Vec<String>), String> {
    if !(2..=128).contains(&pins.len()) || (forbidden && pins.len() != 2) || pins.iter().collect::<std::collections::BTreeSet<_>>().len() != pins.len() {
        return Err("Ungültiger Anschlusspfad".into());
    }
    let pots = w.doc.potentials()?;
    let mut contacts = vec![];
    let mut observed = vec![];
    for end in pins {
        let sheet = w.doc.model(end.page).ok_or("Blatt fehlt")?;
        let devices: Vec<_> = sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| d.tag() == end.tag && !end.tag.trim().is_empty()).collect();
        let [device] = devices.as_slice() else { return Err(format!("Blatt {} · {} fehlt oder ist mehrdeutig", end.page, end.tag)) };
        let sym = device.placement.ok_or("Platzierung fehlt")?;
        let terminals: Vec<_> = device.pins.iter().filter(|v| v.name == end.pin && !end.pin.trim().is_empty()).collect();
        let [terminal] = terminals.as_slice() else { return Err(format!("{} · Anschluss {} fehlt oder ist mehrdeutig", end.tag, end.pin)) };
        let graph = pots.graphs.get(&end.page).ok_or("Verbindungsgraph fehlt")?;
        let net = *graph.net_of_obj.get(&terminal.id).ok_or("Anschluss ohne Netz")?;
        let potential = *pots.of_net.get(&(end.page, net)).ok_or("Potential fehlt")?;
        let section = graph.nets.get(net).ok_or("Leitungsabschnitt fehlt")?;
        if !section.pins.iter().any(|pin| pin.sym == sym && pin.obj == terminal.id) {
            return Err("Anschluss nicht belegbar".into());
        }
        let mut wires: Vec<_> = section.wires.iter().map(|id| id.as_u32()).collect();
        wires.sort_unstable();
        let c = Contact { page: end.page, symbol: sym, pin: terminal.id, net, potential, wires };
        observed.push(json!({"endpoint":end,"object":c.pin.as_u32(),"wires":c.wires}));
        contacts.push(c)
    }
    let mut issues = vec![];
    if forbidden {
        if contacts[0].potential == contacts[1].potential {
            issues.push("Verbotener Pfad oder Überbrückung".into())
        }
    } else {
        for (i, pair) in contacts.windows(2).enumerate() {
            if !connected(&pots, &pair[0], &pair[1]) {
                issues.push(format!("Blatt {} · {} nach {} auf Blatt {} nicht belegt", pins[i].page, pins[i].tag, pins[i + 1].tag, pins[i + 1].page))
            }
        }
    }
    Ok((json!(observed), issues))
}
