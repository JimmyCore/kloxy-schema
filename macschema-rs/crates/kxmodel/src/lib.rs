//! kloxy-Engine, unterste Schicht: das getippte Modell eines Schemas (Etappe E1, `docs/kloxy-engine-plan.md`).
//!
//! Hier steht, **was** auf einem Blatt ist: Geräte mit ihrer Klasse (Klemme, Motor, Schutz …), Anschlüssen und Texten,
//! Leitungen, Verbindungspunkte, freie Texte. Zahlen statt Text, Aufzählungen statt Zeichenketten. Dieses Crate kennt
//! kein Dateiformat: Wie ein Blatt aus EWF entsteht, weiss `msformat::model`; ein eigenes Format (Etappe E5) baut
//! dasselbe Modell.
//!
//! Regel für die Schichten darüber: Fachlogik fragt das Modell, nicht die Rohzeilen einer Datei (`get("kind")`,
//! `nums("pt")`, `kind() == "Symb"`). Ein Test in `msformat` zählt die verbleibenden Rohzugriffe.

mod conductor;
mod devices;
mod grid;
mod header;
mod id;
mod index;
mod kind;
pub mod op;
mod sheet;

pub use conductor::{Conductor, End, Net};
pub use devices::{Device, Devices, PlacementInfo};
pub use grid::Grid;
pub use header::{fits, PageHeader};
pub use id::{DeviceId, ElementId, PlacementId};
pub use index::{DevAt, ProjectIndex};
pub use kind::{Align, Class, Field, FieldKind, Role};
pub use sheet::{DevPart, DevText, FormItem, FormKind, FreeText, Junction, ListOf, Pin, Placement, Shape, ShapeKind, Sheet, Table, TableKind, What, Wire};

/// Punkt in Seiteneinheiten (x nach rechts, y nach oben, Ursprung unten links).
pub type P = [f64; 2];
/// Rechteck als x0, y0, x1, y1.
pub type Rect = [f64; 4];

/// Gleich bis auf Rundung (0,01 pt).
pub fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}
