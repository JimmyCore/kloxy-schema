//! Anlage, Prinzipschema und Steuerung: Prinzip, Rohrleitung, Abgleich, Anlagenbefehle, Projektstruktur,
//! E/A-Listen, Blätter, Gerätebaum, Inspektor und Kontextmenü.

pub mod principle;
pub(crate) mod pipecmd;
pub(crate) mod recon;
pub mod plantcmd;
pub mod project;
pub mod io;
pub mod plc;
pub mod plcdraw;
pub mod plcnative;
pub mod plcnatdraw;
pub mod templates;
pub mod structure;
pub mod pages;
pub mod devtree;
pub mod inspector;
pub mod context;
pub mod chain;
pub mod follow;
