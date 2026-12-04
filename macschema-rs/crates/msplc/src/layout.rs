//! Slots, base addresses and supply units of a station.
//!
//! Saia PCD1/PCD2/PCD3 (classic system): slots are numbered through the CPU and its module holders,
//! 16 I/O addresses per slot (base address = slot × 16), so slot 15 has base address 240, where the
//! hardware watchdog sits at address 255 (manual 27-600, A.4). E-Line RIO stations have no slots: the
//! module is addressed by its bus address, its channels by number.

use crate::catalog::Catalog;
use crate::model::{ModuleKind, ModuleType};
use crate::project::Station;

/// Addresses per slot in the classic Saia system.
pub const SLOT_ADDRESSES: u32 = 16;
/// Hardware watchdog address of Saia CPUs.
pub const WATCHDOG_ADDRESS: u32 = 255;
/// Base address on which no analogue, counter or motion module may sit.
pub const WATCHDOG_BASE: u32 = 240;

#[derive(Clone, Debug, PartialEq)]
pub struct SlotInfo {
    pub slot: u16,
    /// index into [`Layout::units`]
    pub unit: usize,
    /// base address (`None` for RIO stations)
    pub base: Option<u32>,
}

/// A unit with its own slots: the CPU or one module holder.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub typ: String,
    pub first_slot: u16,
    pub slots: u16,
    pub budget_5v: Option<u32>,
    pub budget_vplus: Option<u32>,
    pub amplifier: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layout {
    pub units: Vec<Unit>,
    pub slots: Vec<SlotInfo>,
    /// station is a RIO module (no slots)
    pub rio: bool,
    /// addresses are calculated by the general rule, not confirmed for this CPU family
    pub provisional: bool,
    /// problems found while building the layout (unknown head or holder)
    pub problems: Vec<String>,
}

impl Layout {
    pub fn slot(&self, slot: u16) -> Option<&SlotInfo> {
        self.slots.iter().find(|s| s.slot == slot)
    }

    pub fn slot_count(&self) -> u16 {
        self.slots.len() as u16
    }
}

/// Builds the slot layout of a station.
pub fn layout(cat: &Catalog, st: &Station) -> Layout {
    let mut l = Layout { provisional: st.family == "saia.pcd1", ..Default::default() };
    let Some(head) = cat.get(&st.head) else {
        l.problems.push(format!("Kopfgerät {} ist im Katalog nicht bekannt.", st.head));
        return l;
    };
    if head.kind == ModuleKind::Rio {
        l.rio = true;
        l.units.push(unit(head, 0));
        l.slots.push(SlotInfo { slot: 0, unit: 0, base: None });
        return l;
    }
    let mut next: u16 = 0;
    let mut add = |l: &mut Layout, m: &ModuleType| {
        let u = l.units.len();
        l.units.push(unit(m, next));
        for k in 0..m.slots {
            let slot = next + k;
            l.slots.push(SlotInfo { slot, unit: u, base: Some(slot as u32 * SLOT_ADDRESSES) });
        }
        next += m.slots;
    };
    add(&mut l, head);
    for h in &st.holders {
        match cat.get(h) {
            Some(m) if m.kind == ModuleKind::Holder => add(&mut l, m),
            Some(_) => l.problems.push(format!("{h} ist kein Modulträger.")),
            None => l.problems.push(format!("Modulträger {h} ist im Katalog nicht bekannt.")),
        }
    }
    l
}

fn unit(m: &ModuleType, first_slot: u16) -> Unit {
    Unit { typ: m.typ.clone(), first_slot, slots: m.slots, budget_5v: m.budget_5v, budget_vplus: m.budget_vplus, amplifier: m.amplifier }
}

/// Absolute I/O address of a channel (classic Saia system), `None` for RIO stations.
pub fn address(l: &Layout, slot: u16, index: u16) -> Option<u32> {
    l.slot(slot).and_then(|s| s.base).map(|b| b + index as u32)
}
