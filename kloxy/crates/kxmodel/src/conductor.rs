//! Conductors and nets of a sheet: a conductor is a run of wire pieces between two ends; what hangs at an end is
//! knowledge in the model, not a distance between points. For EWF the adapter reads the ends from the geometry (the same
//! rules as the nets), an own format stores them.

use crate::{ConductorAttrs, ElementId, Potential, P};

/// What an end of a conductor hangs on (or a point in the middle of it, `Conductor::taps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    /// pin of a device (id of the pin text; for a terminal also its second side)
    Pin(ElementId),
    /// junction
    Junction(ElementId),
    /// pass-through point of a symbol: the wire is interrupted at the symbol (or its label) and continues at the
    /// counterpart `to` (none: the symbol has no counterpart on the axis)
    Through { port: ElementId, to: Option<ElementId> },
    /// butt joint: several conductors end here without a junction (connected, like the ends of two wires)
    Joint,
    /// lies in the middle of another conductor without a junction: not connected
    OnWire(ElementId),
    /// free: nothing hangs here
    Free,
}

/// A conductor: wire pieces meeting at smooth bends (exactly two ends, nothing else there).
#[derive(Clone, Debug, PartialEq)]
pub struct Conductor {
    /// id of the first piece (in EWF the conductor has none of its own)
    pub id: ElementId,
    /// the pieces, from end `a` to end `b`
    pub wires: Vec<ElementId>,
    /// course from `a` to `b` (bend points)
    pub path: Vec<P>,
    pub a: End,
    pub b: End,
    /// what connects in the middle of the conductor (pin or junction on a piece)
    pub taps: Vec<End>,
    /// place of the net in `Sheet::nets`
    pub net: usize,
    /// cross-section and colour; empty where the format stores none
    pub attrs: ConductorAttrs,
}

impl Conductor {
    /// Both ends.
    pub fn ends(&self) -> [End; 2] {
        [self.a, self.b]
    }

    /// Start and end point.
    pub fn end_points(&self) -> Option<(P, P)> {
        Some((*self.path.first()?, *self.path.last()?))
    }

    /// Does the conductor hang on `x` (at an end or in the middle)?
    pub fn touches(&self, x: End) -> bool {
        self.a == x || self.b == x || self.taps.contains(&x)
    }
}

/// A net of a sheet: what is conductively connected.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    /// places in `Sheet::conductors`
    pub conductors: Vec<usize>,
    pub wires: Vec<ElementId>,
    pub junctions: Vec<ElementId>,
    /// pins of devices (id of the pin text)
    pub pins: Vec<ElementId>,
    /// the potential the net carries, if known on this sheet
    pub potential: Option<Potential>,
}
