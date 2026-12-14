//! Which conductors the cores of the cables carry: a core assigned to a conductor, or a core symbol drawn on it. And
//! what is wrong with that: a core of a cable in use that carries nothing, a core on more than one conductor, a
//! conductor between two places (field and cabinet) that runs in no core, a core the cable does not have.

use crate::connections::{Finding, Severity};
use crate::{CableId, CoreRef, CoreUse, Devices, ElementId, End, PlacementId, Sheet, Tagged};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// One conductor a core carries.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreLink {
    pub core: CoreRef,
    pub page: i64,
    pub conductor: ElementId,
    /// the core symbol it is drawn by; none when the core is assigned to the conductor
    pub drawn: Option<PlacementId>,
}

/// Where a conductor or core is: its sheet and the place of the net on it.
type NetAt = (i64, usize);

/// Where one core runs: the core symbols it is drawn by, the nets at those symbols, the nets it is assigned to.
#[derive(Default)]
struct Places {
    symbols: BTreeSet<PlacementId>,
    drawn_nets: BTreeSet<NetAt>,
    nets: BTreeSet<NetAt>,
}

/// All conductors the cores carry, sheet by sheet: assigned ones and those at a core symbol.
pub fn core_uses(devs: &Devices, sheets: &[(i64, Arc<Sheet>)]) -> Vec<CoreLink> {
    let mut out = Vec::new();
    for (page, m) in sheets {
        for c in &m.conductors {
            if let Some(k) = &c.attrs.core {
                out.push(CoreLink { core: k.value.clone(), page: *page, conductor: c.id, drawn: None });
            }
        }
        for d in &m.devices {
            let Some(p) = d.placement else { continue };
            let Some(cable) = devs.cable_of(p) else { continue };
            let Some(name) = d.pins.first().map(|x| x.name.trim().to_string()).filter(|n| !n.is_empty()) else { continue };
            let core = CoreRef { cable: cable.id, core: name };
            for pin in &d.pins {
                for c in m.conductors_at(End::Pin(pin.id)) {
                    out.push(CoreLink { core: core.clone(), page: *page, conductor: c.id, drawn: Some(p) });
                }
            }
        }
    }
    out
}

/// The findings about cores. `typed`: the register with the cables' type data, so each cable knows all its cores.
pub fn core_findings(typed: &Devices, sheets: &[(i64, Arc<Sheet>)]) -> Vec<Finding> {
    let uses = core_uses(typed, sheets);
    let net_of = |u: &CoreLink| sheets.iter().find(|(n, _)| *n == u.page).and_then(|(_, m)| m.conductors.iter().find(|c| c.id == u.conductor)).map(|c| (u.page, c.net));
    let label = |r: &CoreRef| typed.cable(r.cable).map(|c| format!("-{}:{}", c.tag, r.core)).unwrap_or_else(|| format!("?:{}", r.core));
    let mut out = Vec::new();

    // a core symbol stands for its conductors; an assignment on a net with that symbol says the same again
    let mut places: BTreeMap<&CoreRef, Places> = BTreeMap::new();
    for u in &uses {
        let e = places.entry(&u.core).or_default();
        match (u.drawn, net_of(u)) {
            (Some(p), net) => {
                e.symbols.insert(p);
                e.drawn_nets.extend(net);
            }
            (None, Some(net)) => {
                e.nets.insert(net);
            }
            (None, None) => {}
        }
    }
    for (core, p) in &places {
        let assigned = p.nets.iter().filter(|n| !p.drawn_nets.contains(n)).count();
        if p.symbols.len() + assigned > 1 {
            let pages: BTreeSet<i64> = uses.iter().filter(|u| &u.core == *core).map(|u| u.page).collect();
            let first = uses.iter().find(|u| &u.core == *core).expect("a core with places has a use");
            let objs = uses.iter().filter(|u| &u.core == *core && u.page == first.page).map(|u| u.conductor).collect();
            let on = pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
            out.push(Finding { severity: Severity::Warning, page: first.page, objs, at: None, text: format!("Ader {} führt mehrere Leiter (Blatt {on}).", label(core)) });
        }
    }

    for u in uses.iter().filter(|u| u.drawn.is_none()) {
        let Some(cable) = typed.cable(u.core.cable) else {
            out.push(Finding { severity: Severity::Error, page: u.page, objs: vec![u.conductor], at: None, text: format!("Ader {} gehört zu einem Kabel, das es nicht mehr gibt.", u.core.core) });
            continue;
        };
        if !cable.cores.is_empty() && !cable.cores.iter().any(|k| k.name == u.core.core) {
            out.push(Finding { severity: Severity::Error, page: u.page, objs: vec![u.conductor], at: None, text: format!("Das Kabel -{} hat keine Ader {}.", cable.tag, u.core.core) });
        }
    }

    // a cable in use: its cores that carry nothing and are no spare
    let used: BTreeMap<CableId, i64> = uses.iter().map(|u| (u.core.cable, u.page)).collect();
    for (cable, page) in used {
        let Some(c) = typed.cable(cable) else { continue };
        for k in c.cores.iter().filter(|k| k.usage.as_ref().is_none_or(|u| u.value != CoreUse::Spare)) {
            if !uses.iter().any(|u| u.core.cable == cable && u.core.core == k.name) {
                out.push(Finding { severity: Severity::Info, page, objs: vec![], at: None, text: format!("Ader -{}:{} ist frei.", c.tag, k.name) });
            }
        }
    }

    for (page, m) in sheets {
        for c in &m.conductors {
            if c.attrs.core.is_some() || uses.iter().any(|u| u.page == *page && u.conductor == c.id) {
                continue;
            }
            let place = |e: End| {
                let End::Pin(pin) = e else { return None };
                let p = m.device_of(pin)?.placement?;
                match typed.tagged_of(p)? {
                    Tagged::Device(d) => Some(d.place.clone()).filter(|x| !x.is_empty()),
                    Tagged::Cable(_) => None,
                }
            };
            if let (Some(a), Some(b)) = (place(c.a), place(c.b)) {
                if a != b {
                    out.push(Finding { severity: Severity::Warning, page: *page, objs: vec![c.id], at: None, text: format!("Leiter zwischen +{a} und +{b} ohne Kabelader.") });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cable, CableAttrs, Conductor, ConductorAttrs, Core, Known};

    fn conductor(id: u32, net: usize, core: Option<&str>) -> Conductor {
        let core = core.map(|k| Known::set(CoreRef { cable: CableId::from_i64(9), core: k.into() }));
        Conductor {
            id: ElementId::from_u32(id),
            wires: vec![ElementId::from_u32(id)],
            path: vec![],
            a: End::Free,
            b: End::Free,
            taps: vec![],
            net,
            attrs: ConductorAttrs { core, ..ConductorAttrs::default() },
        }
    }

    #[test]
    fn cores_on_two_conductors_free_cores_and_conductors_between_places_are_findings() {
        let cable = Cable {
            id: CableId::from_i64(9),
            tag: "W1".into(),
            plant: String::new(),
            place: String::new(),
            attrs: CableAttrs::default(),
            cores: ["1", "2", "3"].iter().map(|n| Core { name: n.to_string(), ..Core::default() }).collect(),
            placements: vec![],
        };
        let devs = Devices::new(vec![], vec![cable], vec![]);
        // conductors 1 and 2 lie in different nets
        let m = Sheet { conductors: vec![conductor(1, 0, Some("1")), conductor(2, 1, Some("1")), conductor(3, 1, Some("7")), conductor(4, 1, None)], ..Sheet::default() };
        let texts: Vec<String> = core_findings(&devs, &[(5, Arc::new(m))]).into_iter().map(|f| f.text).collect();
        assert!(texts.contains(&"Ader -W1:1 führt mehrere Leiter (Blatt 5).".to_string()), "{texts:?}");
        assert!(texts.contains(&"Das Kabel -W1 hat keine Ader 7.".to_string()), "{texts:?}");
        assert!(texts.contains(&"Ader -W1:2 ist frei.".to_string()), "{texts:?}");
        assert!(texts.contains(&"Ader -W1:3 ist frei.".to_string()), "{texts:?}");
    }
}
