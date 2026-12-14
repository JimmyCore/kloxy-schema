//! Conductor colours by potential: the colour a conductor or cable core that someone has coloured must have for the
//! potential it carries.
//!
//! Only colours that are set (by hand or stored in the file) are compared; an estimated colour is what the potential
//! gives anyway. What is expected is a typed table with the colours of IEC 60445 as default, so a profile of a norm or
//! a client can replace it.

use crate::norm::{Finding, RuleId};
use crate::wirelist::color_name;
use crate::{CoreColor, ElementId, Known, Origin, PotentialKind, Sheet};
use std::sync::Arc;

/// The colour each potential kind has to carry.
#[derive(Clone, Debug, PartialEq)]
pub struct ConductorColours {
    expected: Vec<(PotentialKind, CoreColor)>,
}

impl Default for ConductorColours {
    /// The colours of the phase and neutral conductors and the protective conductor of IEC 60445 (EN 60204-1).
    fn default() -> Self {
        ConductorColours {
            expected: vec![
                (PotentialKind::L1, CoreColor::Brown),
                (PotentialKind::L2, CoreColor::Black),
                (PotentialKind::L3, CoreColor::Grey),
                (PotentialKind::N, CoreColor::Blue),
                (PotentialKind::PE, CoreColor::GreenYellow),
                (PotentialKind::PEN, CoreColor::GreenYellow),
            ],
        }
    }
}

impl ConductorColours {
    /// A table of its own; a kind listed twice takes the first colour.
    pub fn new(expected: Vec<(PotentialKind, CoreColor)>) -> ConductorColours {
        ConductorColours { expected }
    }

    /// The colour a potential of this kind has to carry; `None` when the table says nothing about the kind.
    pub fn expected(&self, kind: PotentialKind) -> Option<CoreColor> {
        self.expected.iter().find(|(k, _)| *k == kind).map(|(_, c)| *c)
    }

    /// The colour a potential of this name has to carry.
    pub fn expected_for_name(&self, name: &str) -> Option<CoreColor> {
        self.expected(PotentialKind::from_name(name)?)
    }
}

/// A colour someone has set: set by hand or stored, not worked out from the potential.
fn chosen(c: &Known<CoreColor>) -> bool {
    c.origin != Origin::Estimated
}

/// The conductors of `sheets` that carry a chosen colour other than the one their potential needs. The potential is the
/// one the net has on its sheet.
pub fn conductor_colour_findings(table: &ConductorColours, sheets: &[(i64, Arc<Sheet>)]) -> Vec<Finding> {
    let mut out = Vec::new();
    for (page, m) in sheets {
        for c in &m.conductors {
            let Some(have) = c.attrs.color.as_ref().filter(|k| chosen(k)) else { continue };
            let Some(pot) = m.nets.get(c.net).and_then(|n| n.potential.as_ref()) else { continue };
            let Some(want) = table.expected(pot.kind.value).filter(|w| *w != have.value) else { continue };
            let text = format!("Leiter auf {} ist {}, nach Norm {} ({}).", pot.name.value.trim(), color_name(have.value), color_name(want), want.code());
            out.push(Finding::new(RuleId::ConnColourPotential, *page, vec![c.id], None, text));
        }
    }
    out
}

/// One cable core with a colour and the potential it runs on, as the list of cores reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreColour {
    /// `-W1:3`
    pub label: String,
    pub page: i64,
    /// the symbol of the core on its sheet
    pub objs: Vec<ElementId>,
    pub potential: String,
    pub colour: Option<Known<CoreColor>>,
}

/// The cores with a chosen colour other than the one their potential needs.
pub fn core_colour_findings(table: &ConductorColours, cores: &[CoreColour]) -> Vec<Finding> {
    cores
        .iter()
        .filter_map(|c| {
            let have = c.colour.as_ref().filter(|k| chosen(k))?;
            let want = table.expected_for_name(&c.potential).filter(|w| *w != have.value)?;
            let text = format!("Ader {} auf {} ist {}, nach Norm {} ({}).", c.label, c.potential.trim(), color_name(have.value), color_name(want), want.code());
            Some(Finding::new(RuleId::ConnColourPotential, c.page, c.objs.clone(), None, text))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Conductor, ConductorAttrs, End, Net, Potential};

    fn conductor(id: u32, net: usize, colour: Option<Known<CoreColor>>) -> Conductor {
        Conductor {
            id: ElementId::from_u32(id),
            wires: vec![ElementId::from_u32(id)],
            path: vec![],
            a: End::Free,
            b: End::Free,
            taps: vec![],
            net,
            attrs: ConductorAttrs { color: colour, ..ConductorAttrs::default() },
        }
    }

    fn sheet() -> Sheet {
        let net = |name: &str| Net { potential: Potential::from_stored_name(name), ..Net::default() };
        Sheet {
            nets: vec![net("L1"), net("N"), net("24V"), Net::default()],
            conductors: vec![
                conductor(1, 0, Some(Known::set(CoreColor::Blue))),
                conductor(2, 0, Some(Known::set(CoreColor::Brown))),
                conductor(3, 1, Some(Known::stored(CoreColor::Black))),
                conductor(4, 1, Some(Known::estimated(CoreColor::Red))),
                conductor(5, 2, Some(Known::set(CoreColor::Green))),
                conductor(6, 3, Some(Known::set(CoreColor::Green))),
                conductor(7, 1, None),
            ],
            ..Sheet::default()
        }
    }

    #[test]
    fn a_chosen_colour_against_the_potential_of_its_net_is_a_finding() {
        let found = conductor_colour_findings(&ConductorColours::default(), &[(7, Arc::new(sheet()))]);
        assert_eq!(
            found.iter().map(|f| f.objs.clone()).collect::<Vec<_>>(),
            vec![vec![ElementId::from_u32(1)], vec![ElementId::from_u32(3)]],
            "blue on L1 and black on N; the rest fits, is estimated or has no table entry"
        );
        assert_eq!(found[0].text, "Leiter auf L1 ist blau, nach Norm braun (BN).");
        assert!(found.iter().all(|f| f.rule == RuleId::ConnColourPotential && f.page == 7));
    }

    #[test]
    fn a_table_of_its_own_replaces_the_default() {
        let table = ConductorColours::new(vec![(PotentialKind::L1, CoreColor::Blue), (PotentialKind::N, CoreColor::Black)]);
        let found = conductor_colour_findings(&table, &[(7, Arc::new(sheet()))]);
        assert_eq!(found.iter().map(|f| f.objs[0]).collect::<Vec<_>>(), vec![ElementId::from_u32(2)], "now brown on L1 is wrong; black on N is right");
        assert_eq!(table.expected(PotentialKind::L2), None);
    }

    #[test]
    fn a_core_with_a_hand_set_colour_is_checked_against_its_potential() {
        let core =
            |label: &str, potential: &str, colour: Option<Known<CoreColor>>| CoreColour { label: label.into(), page: 3, objs: vec![ElementId::from_u32(9)], potential: potential.into(), colour };
        let cores = [
            core("-W1:1", "L1", Some(Known::set(CoreColor::Black))),
            core("-W1:2", "L1", Some(Known::estimated(CoreColor::Black))),
            core("-W1:3", "PE", Some(Known::set(CoreColor::GreenYellow))),
            core("-W1:4", "24V", Some(Known::set(CoreColor::Black))),
            core("-W1:5", "L2", None),
        ];
        let found = core_colour_findings(&ConductorColours::default(), &cores);
        assert_eq!(found.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), vec!["Ader -W1:1 auf L1 ist schwarz, nach Norm braun (BN)."]);
    }
}
