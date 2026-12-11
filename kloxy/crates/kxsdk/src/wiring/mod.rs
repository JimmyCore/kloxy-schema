//! Wiring the electrical schematic: line modes and path search, connecting by name, automatic wires, supply rails
//! and ready circuits, field feeders.

pub mod arrange;
pub mod autoconnect;
pub mod autolayout;
pub mod connect;
pub mod drawing;
pub mod feeder;
pub mod follow;
pub mod group;
pub mod kits;
pub mod linemode;
pub mod rails;
pub mod template;
