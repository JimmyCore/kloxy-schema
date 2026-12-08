//! Application logic of the editor without a screen (layer L2).
//!
//! Depends on `msformat` only. Everything here can be tested without a window:
//! the editor (`msedit`) asks for a *plan* (offsets, paths, pairs of ends,
//! documents to write) and carries it out with undo steps and status texts.
//!
//! - [`agent_tools`] AI agent tools on an open document (proposal, symbol index)
//! - [`geom`]       small geometry helpers, bounding boxes, device frames
//! - [`linemode`]   line modes and the path search (ortho, auto A*, 45°, free, curves)
//! - [`arrange`]    align / distribute plans for several objects
//! - [`array`]      "Reihe": step and number of copies in a row
//! - [`autoconnect`] straight wires proposed to free points in line
//! - [`connect`]    verbinden nach Namen (`-K1:13` → `-X1:5`): Weg um Geräte, andere Leitungen nur kreuzend
//! - [`autolayout`] "Verbinden", "Geräte ordnen": what is connected or moved where
//! - [`track`]      "Fang-Spur": alignment with connection points (guides)
//! - [`kits`]       supply rails and ready-made circuits ("Pakete"): geometry
//! - [`kproject`]   kloxy.ai project sidecar (attributes, plants, numbering)
//! - [`plant`]      plant model: aggregates of a project, link to the catalog, found again by column title
//! - [`reconcile`]  reconciliation: model ↔ catalog ↔ schema ↔ wired data points (findings only, changes nothing)
//! - [`rename`]     rename / renumber an aggregate: plan first, then all column titles and the model in one go
//! - [`firma`]      company profile (texts, logo, standard form)
//! - [`principle`]  principle symbols (pump, valves, damper, vessel) with named connection points
//! - [`devnav`]     device navigator: per AKS where the device is shown (electrical, principle, channel, article)
//! - [`princlabel`] text group (AKS, designation, BMK, article) at a principle symbol, kept current
//! - [`ports`]      names of the connection points of principle symbols (`Symbole/ports.json`)
//! - [`fieldsymbols`] company library with HVAC field devices (sensors, actuators, I/O box) with text fields
//! - [`labels`]     label templates: which text stands in which free field of a symbol, following the device
//! - [`standard`]   Firmenstandard (Textstile, Leitungen, Raster, Klemmen, Kennzeichnung) und Prüfung
//! - [`feldabgang`] Feldabgang: Klemmen, Kabel und Feldgerät in festen Bändern, Prüfung der Kabelbänder
//! - [`kastenlib`]  Firmenbibliothek im Kasten-Stil, aus den Grundsymbolen mit gleichen Anschlüssen
//! - [`symstyle`]   Symbolstil: alte Symbole gegen Firmensymbole tauschen, nur bei gleichen Anschlüssen
//! - [`folders`]    Ordner des Zeichners über den Blättern (Sidecar `ordner.json`)
//! - [`roles`]      Rollen der Symbole (Klemme, Leiter, Verweis, Motor …): welches Symbol der Firmenstandard dafür nimmt
//! - [`symgroups`]  Fachgruppen der Symbole (Motoren und Antriebe, Schutz …) und Begleitdatei `einordnung.json`
//! - [`symfind`]    Symbolsuche für Explorer, Einfg, Wähler und KI: Synonyme, Rangfolge
//! - [`symfamily`]  Symbolfamilien (Schütz -10/-11, LS 1L/3L): ein Eintrag, Variante am Zeiger wechseln
//! - [`symlibs`]  Bibliotheken verwalten: Reihenfolge, ein/aus, Name; fremde Symbole mit eigener Fassung
//! - [`sdk`]      Register der Werkzeuge: Name, Beschreibung, Recht, getypte Argumente mit Schema

pub mod agent_tools;
pub mod arrange;
pub mod array;
pub mod articleconn;
pub mod aufbau;
pub mod autoconnect;
pub mod autolayout;
pub mod connect;
pub mod devnav;
pub mod dpmarks;
pub mod elektrosymbols;
pub mod feldabgang;
pub mod fieldsymbols;
pub mod firma;
pub mod folders;
pub mod forms;
pub mod geom;
pub mod kastenlib;
pub mod kits;
pub mod kproject;
pub mod labels;
pub mod linemode;
pub mod locks;
pub mod media;
pub mod pgraph;
pub mod pipearrow;
pub mod plant;
pub mod plcsymbols;
pub mod ports;
pub mod principle;
pub mod principle_more;
pub mod princlabel;
pub mod reconcile;
pub mod rename;
pub mod roles;
pub mod rules;
pub mod sdk;
pub mod sheetkind;
pub mod standard;
pub mod symfamily;
pub mod symfind;
pub mod symgroups;
pub mod symkinds;
pub mod symlibs;
pub mod symstyle;
pub mod track;
pub mod typical;
pub mod xrefs;

#[cfg(test)]
mod testutil;
