//! Editing existing wires: drag an end or corner (the path is re-routed with
//! the chosen line mode), move a whole segment sideways, insert a bend,
//! tidy up.
//!
//! Wires stay plain `Obj Line` segments. Ends on a device connection are
//! never detached: moving a segment away from a connection adds a short
//! jog segment instead, so EWF's nets keep working.

mod apply;
mod chain;
mod geometry;
mod moving;
mod plan;

pub use plan::WireEdit;
