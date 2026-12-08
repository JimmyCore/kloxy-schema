//! Anlage, Prinzipschema und Steuerung: Prinzip, Rohrleitung, Abgleich, Anlagenbefehle, Projektstruktur,
//! E/A-Listen, Blätter, Gerätebaum, Inspektor und Kontextmenü.

pub mod chain;
pub mod context;
pub mod devtree;
pub mod follow;
pub mod inspector;
pub mod io;
pub mod pages;
pub(crate) mod pipecmd;
pub mod plantcmd;
pub mod plc;
pub mod plcdraw;
pub mod plcnatdraw;
pub mod plcnative;
pub mod principle;
pub mod project;
pub(crate) mod recon;
pub mod structure;
pub mod templates;
