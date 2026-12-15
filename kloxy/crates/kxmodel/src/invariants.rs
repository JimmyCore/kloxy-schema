//! What must hold for every sheet, whatever store made it: the drawing order, the index and the lists agree, every
//! element is in its list and points back, devices hold their members, every wire piece is in exactly one net and one
//! conductor. Tests run it after every operation; a store may run it in debug builds.

use crate::{ElementId, Placement, Sheet, What};
use std::collections::{HashMap, HashSet};

/// The first violation, as text.
pub fn check(m: &Sheet) -> Result<(), String> {
    let ids: HashSet<ElementId> = m.order.iter().copied().collect();
    if ids.len() != m.order.len() {
        return Err("an id appears twice in the drawing order".into());
    }
    if m.index.len() != m.order.len() || m.order.iter().enumerate().any(|(i, id)| m.index.get(id) != Some(&i)) {
        return Err("the index does not match the drawing order".into());
    }
    if m.what.len() != m.order.len() {
        return Err(format!("{} what-entries for {} elements", m.what.len(), m.order.len()));
    }
    if let Some(top) = m.order.iter().max() {
        if m.next_id <= *top {
            return Err(format!("next_id {} is not above the highest id {}", m.next_id, top));
        }
    }

    // every entry points to its place in the list, and the list entry has the id back
    for (id, what) in m.order.iter().zip(&m.what) {
        let back = |found: Option<ElementId>, list: &str| match found {
            Some(f) if f == *id => Ok(()),
            _ => Err(format!("{id} is {what:?} but that place of {list} holds {found:?}")),
        };
        match what {
            What::Wire(i) => back(m.wires.get(*i).map(|x| x.id), "wires")?,
            What::Line(i) | What::Shape(i) => back(m.shapes.get(*i).map(|x| x.id), "shapes")?,
            What::Graphic(i) => back(m.graphics.get(*i).map(|x| x.id), "graphics")?,
            What::Junction(i) => back(m.junctions.get(*i).map(|x| x.id), "junctions")?,
            What::Text(i) => back(m.texts.get(*i).map(|x| x.id), "texts")?,
            What::Loose(i) => back(m.loose_texts.get(*i).map(|x| x.id), "loose_texts")?,
            What::Device { dev, .. } => match m.devices.get(*dev) {
                Some(d) if d.contains(*id) => {}
                other => return Err(format!("{id} is part of device place {dev} but it holds {:?}", other.map(|d| d.id))),
            },
            What::Form => {
                if !m.is_form(*id) {
                    return Err(format!("{id} is form but not listed in form"));
                }
            }
            What::Table | What::Other => {}
        }
    }
    // every element of a list is in the order and points back
    let listed = |what: &str, ids: Vec<(ElementId, What)>| -> Result<(), String> {
        for (id, w) in ids {
            if !m.has(id) || *m.what(id) != w {
                return Err(format!("{what} {id} is not in the drawing order as {w:?} (it is {:?})", m.what(id)));
            }
        }
        Ok(())
    };
    listed("wire", m.wires.iter().enumerate().map(|(i, x)| (x.id, What::Wire(i))).collect())?;
    listed("graphic", m.graphics.iter().enumerate().map(|(i, x)| (x.id, What::Graphic(i))).collect())?;
    listed("junction", m.junctions.iter().enumerate().map(|(i, x)| (x.id, What::Junction(i))).collect())?;
    listed("text", m.texts.iter().enumerate().map(|(i, x)| (x.id, What::Text(i))).collect())?;
    listed("loose text", m.loose_texts.iter().enumerate().map(|(i, x)| (x.id, What::Loose(i))).collect())?;
    for (i, s) in m.shapes.iter().enumerate() {
        if !matches!(m.what(s.id), What::Line(j) | What::Shape(j) if *j == i) {
            return Err(format!("shape {} is not in the drawing order as shape {i} (it is {:?})", s.id, m.what(s.id)));
        }
    }

    // devices: members exist, the symbol is one of them, and each member points back
    let device = |d: &Placement, locked: bool| -> Result<(), String> {
        if !d.members.contains(&d.symbol) || !d.members.contains(&d.id) {
            return Err(format!("device {} lacks its symbol {} or itself among its members", d.id, d.symbol));
        }
        for member in &d.members {
            if !m.has(*member) {
                return Err(format!("member {member} of device {} is not on the sheet", d.id));
            }
            if !locked && m.device_of(*member).map(|x| x.id) != Some(d.id) {
                return Err(format!("member {member} of device {} points to {:?}", d.id, m.device_of(*member).map(|x| x.id)));
            }
        }
        if let Some(t) = d.texts.iter().find(|t| !d.members.contains(&t.id)) {
            return Err(format!("text {} of device {} is no member", t.id, d.id));
        }
        if let Some(p) = d.pins.iter().find(|p| !d.members.contains(&p.id)) {
            return Err(format!("pin {} of device {} is no member", p.id, d.id));
        }
        Ok(())
    };
    for d in &m.devices {
        device(d, false)?;
    }
    for d in &m.locked_devices {
        device(d, true)?;
    }
    let mut member_of: HashMap<ElementId, ElementId> = HashMap::new();
    for d in &m.devices {
        for member in &d.members {
            if let Some(other) = member_of.insert(*member, d.id) {
                return Err(format!("{member} is member of devices {other} and {}", d.id));
            }
        }
    }

    // nets: every wire piece in exactly one, every reference valid
    let wire_ids: HashSet<ElementId> = m.wires.iter().map(|x| x.id).collect();
    let junction_ids: HashSet<ElementId> = m.junctions.iter().map(|x| x.id).collect();
    let mut in_nets: HashMap<ElementId, usize> = HashMap::new();
    for (n, net) in m.nets.iter().enumerate() {
        for w in &net.wires {
            if !wire_ids.contains(w) {
                return Err(format!("net {n} holds {w}, which is no wire of the sheet"));
            }
            *in_nets.entry(*w).or_default() += 1;
            if m.net_of(*w) != Some(n) {
                return Err(format!("wire {w} is in net {n} but net_index says {:?}", m.net_of(*w)));
            }
        }
        for j in &net.junctions {
            if !junction_ids.contains(j) {
                return Err(format!("net {n} holds {j}, which is no junction of the sheet"));
            }
        }
        for p in &net.pins {
            if m.pin_at(*p).is_none() {
                return Err(format!("net {n} holds {p}, which is no pin of the sheet"));
            }
        }
        for c in &net.conductors {
            if m.conductors.get(*c).map(|c| c.net) != Some(n) {
                return Err(format!("net {n} lists conductor {c} that belongs to net {:?}", m.conductors.get(*c).map(|c| c.net)));
            }
        }
    }
    for w in &m.wires {
        match in_nets.get(&w.id) {
            Some(1) => {}
            other => return Err(format!("wire {} is in {other:?} nets, not exactly one", w.id)),
        }
    }
    for (id, n) in &m.net_index {
        if *n >= m.nets.len() {
            return Err(format!("net_index of {id} points to net {n} of {}", m.nets.len()));
        }
        if !m.has(*id) {
            return Err(format!("net_index holds {id}, which is not on the sheet"));
        }
    }
    let mut in_conductors: HashMap<ElementId, usize> = HashMap::new();
    for (i, c) in m.conductors.iter().enumerate() {
        let Some(net) = m.nets.get(c.net) else { return Err(format!("conductor {i} points to net {} of {}", c.net, m.nets.len())) };
        if !net.conductors.contains(&i) {
            return Err(format!("conductor {i} is not listed by its net {}", c.net));
        }
        for w in &c.wires {
            if !wire_ids.contains(w) {
                return Err(format!("conductor {i} holds {w}, which is no wire of the sheet"));
            }
            if !net.wires.contains(w) {
                return Err(format!("conductor {i} holds {w}, which its net {} does not", c.net));
            }
            *in_conductors.entry(*w).or_default() += 1;
        }
    }
    if let Some(w) = m.wires.iter().find(|w| in_conductors.get(&w.id) != Some(&1)) {
        return Err(format!("wire {} is in {:?} conductors, not exactly one", w.id, in_conductors.get(&w.id)));
    }
    Ok(())
}
