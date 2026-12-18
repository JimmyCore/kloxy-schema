//! Foreign project formats behind one interface. An adapter reads a file into a kloxy project and says what it had to
//! estimate, and writes a project into its format and says what the format cannot keep. [`Registry`] finds the adapter
//! of a file; [`ewf`] is the first one (MacSchema projects).
//!
//! Only the core and the app know this crate; the rest of the code works on the kloxy model.

mod adapter;
mod registry;

pub mod ewf;
pub mod native;

pub use adapter::{Adapter, Basis, Capability, Converted, Format, Report};
pub use registry::Registry;
