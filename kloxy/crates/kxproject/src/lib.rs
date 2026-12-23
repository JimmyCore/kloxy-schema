//! The model of a whole project beside its schematics: building structure, locations, cabinets, companies and people,
//! the parties of the project, trades, plants, schematics, offers, orders, documents and their issue, and the
//! attributes a company defines.
//!
//! Each fact has one owner object; everything else refers to it by a typed id and reads it from there. An object that
//! is still referenced cannot be deleted, and renaming changes it everywhere because nothing holds a copy. The project
//! changes only through [`Edit`] operations, and after every operation the invariants hold ([`invariants::check`]);
//! an operation that would break one changes nothing.
//!
//! The project is one file `<Name>.kxp` beside its schematics ([`file`]): it lists them, they do not name it. No UI;
//! the field catalog ([`fields`]) names every field of the project and of the schematic model for lists, forms,
//! filters and the SDK.

/// An enum with a stable code for files and the SDK and a German label for the UI.
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident = $code:literal, $label:literal;)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($(#[$vm])* $v,)* }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v,)*];
            /// Code and label of every value, in order.
            pub const CHOICES: &'static [(&'static str, &'static str)] = &[$(($code, $label),)*];

            /// Stable key for files and the SDK.
            pub fn code(self) -> &'static str {
                match self { $($name::$v => $code,)* }
            }

            /// German, for the UI.
            pub fn label(self) -> &'static str {
                match self { $($name::$v => $label,)* }
            }

            pub fn from_code(code: &str) -> Option<$name> {
                Self::ALL.iter().copied().find(|x| x.code() == code)
            }
        }

        crate::id::by_code!($name, concat!($($code, " "),*));
    };
}

pub mod addressbook;
mod attributes;
mod automation;
pub mod bus;
mod commerce;
pub mod commissioning;
pub mod derive;
mod documents;
mod edit;
mod engineering;
pub mod erp;
pub mod feedback;
pub mod fields;
pub mod file;
pub mod functions;
mod head;
mod id;
pub mod ifc;
pub mod invariants;
mod kinds;
mod parties;
pub mod planning;
mod plant_copy;
mod plants;
pub mod points;
mod project;
mod structure;
pub mod table;
pub mod typical;
mod values;

pub use attributes::{parse_value, value_text, AttributeDef, AttributeOf, CompanyAttributes, Followed};
pub use automation::{Aggregate, BusDevice, BusKind, BusSegment, CableEnd, Connection, Consumer, FieldCable, Network, Port, PortMedium, StartKind, Station};
pub use commerce::{line_amount, Count, Counted, Offer, OfferPosition, OfferStatus, Order, OrderKind, OrderStatus, Price, Quantity, Totals};
pub use documents::{Document, DocumentKind, Issue, IssuePurpose, IssuedDoc, Release};
pub use edit::{Applied, Delta, Edit, EditError, Holder, Merged, User};
pub use engineering::{in_pieces, ArticlePurpose, BacnetObject, DataPoint, IoKind, PointFunction, ProjectArticle, TakenObjects, PIECES};
pub use file::{find_project, unique_project, FileError, Found};
pub use head::{Head, Phase, ProjectStatus};
pub use id::{Id, Table};
pub use kinds::{Linked, Object, ObjectId, ObjectKind, ObjectRef, Tables};
pub use parties::{Company, Party, PartyRole, Person, Trade};
pub use plants::{ArticleMapping, AssemblyDevice, AssemblyGroup, AssemblyOrigin, Assignment, DeviceScopes, Plant, PlantScope, PlantStatus, PrincipleView, Progress, Schematic, SchematicFormat, Scope};
pub use project::Project;
pub use structure::{Cabinet, Current, Location, LocationKind, LocationLevel, NetworkForm, Space, SpaceKind, Voltage};
pub use values::{Address, Date, Money, Rate, Value, ValueType};
