//! The kinds of project objects, listed once: ids, owned objects, borrowed objects and the tables that hold them.

use crate::id::{Id, Table};
use crate::{AttributeDef, Cabinet, Company, Document, Issue, Location, Offer, Order, Party, Person, Plant, Schematic, Space, Trade};

/// What every project object says about itself.
pub trait Linked {
    /// The objects it refers to, each once per reference.
    fn refs(&self) -> Vec<ObjectId>;
    /// How a person recognises it (`=H12 Heizgruppe Nord`, `Muster AG`).
    fn name(&self) -> String;
    /// The key that names exactly one object of its kind (a plant code, an offer number with version); `None` when
    /// the kind has none or the key is empty.
    fn unique_key(&self) -> Option<String> {
        None
    }
}

macro_rules! kinds {
    ($($kind:ident in $table:ident, $code:literal, $label:literal;)*) => {
        /// The kinds of objects of a project.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum ObjectKind { $($kind,)* }

        impl ObjectKind {
            pub const ALL: &'static [ObjectKind] = &[$(ObjectKind::$kind,)*];

            /// German, for the UI.
            pub fn label(self) -> &'static str {
                match self { $(ObjectKind::$kind => $label,)* }
            }

            /// Stable key for files, field paths and the SDK.
            pub fn code(self) -> &'static str {
                match self { $(ObjectKind::$kind => $code,)* }
            }
        }

        /// The id of an object of any kind.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum ObjectId { $($kind(Id<$kind>),)* }

        impl ObjectId {
            pub fn kind(self) -> ObjectKind {
                match self { $(ObjectId::$kind(_) => ObjectKind::$kind,)* }
            }

            /// The number of the id, without its kind.
            pub fn number(self) -> u32 {
                match self { $(ObjectId::$kind(i) => i.as_u32(),)* }
            }
        }

        $(impl From<Id<$kind>> for ObjectId {
            fn from(id: Id<$kind>) -> ObjectId {
                ObjectId::$kind(id)
            }
        })*

        /// An object of any kind.
        #[derive(Clone, Debug, PartialEq)]
        pub enum Object { $($kind($kind),)* }

        impl Object {
            pub fn kind(&self) -> ObjectKind {
                match self { $(Object::$kind(_) => ObjectKind::$kind,)* }
            }

            pub fn as_ref(&self) -> ObjectRef<'_> {
                match self { $(Object::$kind(o) => ObjectRef::$kind(o),)* }
            }
        }

        /// An object of any kind, borrowed from its table.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum ObjectRef<'a> { $($kind(&'a $kind),)* }

        impl ObjectRef<'_> {
            pub fn kind(self) -> ObjectKind {
                match self { $(ObjectRef::$kind(_) => ObjectKind::$kind,)* }
            }

            pub fn refs(self) -> Vec<ObjectId> {
                match self { $(ObjectRef::$kind(o) => o.refs(),)* }
            }

            pub fn name(self) -> String {
                match self { $(ObjectRef::$kind(o) => o.name(),)* }
            }

            pub fn unique_key(self) -> Option<String> {
                match self { $(ObjectRef::$kind(o) => o.unique_key(),)* }
            }
        }

        /// The objects of a project, one table per kind. Changed only by the project's operations.
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct Tables { $(pub $table: Table<$kind>,)* }

        impl Tables {
            pub fn get(&self, id: ObjectId) -> Option<ObjectRef<'_>> {
                match id { $(ObjectId::$kind(i) => self.$table.get(i).map(ObjectRef::$kind),)* }
            }

            pub fn contains(&self, id: ObjectId) -> bool {
                self.get(id).is_some()
            }

            /// Every object, by kind and then by id.
            pub fn all(&self) -> Vec<(ObjectId, ObjectRef<'_>)> {
                let mut out = Vec::new();
                $(out.extend(self.$table.iter().map(|(i, o)| (ObjectId::$kind(i), ObjectRef::$kind(o))));)*
                out
            }

            pub(crate) fn insert(&mut self, o: Object) -> ObjectId {
                match o { $(Object::$kind(x) => ObjectId::$kind(self.$table.insert(x)),)* }
            }

            /// Replaces the object `id` with `o` of the same kind and returns the old one; `None` when there is none
            /// or the kinds differ.
            pub(crate) fn replace(&mut self, id: ObjectId, o: Object) -> Option<Object> {
                match (id, o) {
                    $((ObjectId::$kind(i), Object::$kind(x)) => self.$table.replace(i, x).map(Object::$kind),)*
                    _ => None,
                }
            }

            pub(crate) fn remove(&mut self, id: ObjectId) -> Option<Object> {
                match id { $(ObjectId::$kind(i) => self.$table.remove(i).map(Object::$kind),)* }
            }

            /// Puts a removed object back under its old id (rolling back a step).
            pub(crate) fn restore(&mut self, id: ObjectId, o: Object) {
                match (id, o) {
                    $((ObjectId::$kind(i), Object::$kind(x)) => self.$table.restore(i, x),)*
                    _ => {}
                }
            }

            /// Takes back the newest object of a kind (rolling back an add).
            pub(crate) fn unadd(&mut self, id: ObjectId) {
                match id { $(ObjectId::$kind(i) => self.$table.unadd(i),)* }
            }
        }
    };
}

kinds! {
    Space in spaces, "space", "Gebäudeteil";
    Location in locations, "location", "Ort";
    Cabinet in cabinets, "cabinet", "Schrank";
    Company in companies, "company", "Firma";
    Person in people, "person", "Person";
    Trade in trades, "trade", "Gewerk";
    Party in parties, "party", "Beteiligter";
    Plant in plants, "plant", "Anlage";
    Schematic in schematics, "schematic", "Schema";
    Offer in offers, "offer", "Offerte";
    Order in orders, "order", "Auftrag";
    Document in documents, "document", "Dokument";
    Issue in issues, "issue", "Planversand";
    AttributeDef in attributes, "attribute", "Merkmal";
}
