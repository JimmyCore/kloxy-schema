//! "Switch the sheet on" and "check area": colour wires by potential, operate push buttons, switches and protective
//! devices, force contacts, let timers elapse, show the potential of a wire across all sheets. The calculation is done
//! in `kxewf::session::sim`.
//!
//! The state lives in the core (`CheckRt::sim`), is not part of the sheet and not of the undo history: switching
//! changes nothing in the sheet. Potentials and result are cached by the state of the sheet (`gen`) and the
//! switching state.

mod color;
mod command;
mod operate;
mod state;
mod types;
mod view;

pub use color::potential_color;
pub use command::command;
pub use state::SimRt;
pub use types::{SimClick, SimDevice, SimFocus, SimGroup, SimMark, SimPage, SimShort, SimShortPage, SimTimer, SimView};
