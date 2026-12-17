//! Stable ids.
//!
//! Domain logic compares, stores and sorts ids but never computes with them. What the number means only the adapter
//! of a format knows. A format that stores ids (kloxy) keeps them across saving and opening; EWF stores none for
//! sheets and drawing objects, so there they are given when the project opens and hold while it is open.
//! An `ElementId` stays with its element even when elements before it are deleted or inserted; the place in the drawing
//! order is `Sheet::pos_of`. A `SheetId` stays with its sheet when the sheet gets another number. In EWF a
//! `PlacementId` is the symbol record (`Sym`), a `DeviceId` the tag record (`Ken`).

/// Id of an element on a sheet (device, text, wire, junction …), unique on its sheet and never given again there
/// (`Sheet::next_id`). The order is the order in which the elements were created, not the drawing order (that is
/// `Sheet::pos_of`). With the feature `serde` it goes over the wire as a number (UI, AI handles).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ElementId(u32);

impl ElementId {
    /// Only for the adapter of a format.
    pub const fn from_u32(n: u32) -> ElementId {
        ElementId(n)
    }

    /// Only for the adapter of a format.
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

/// Id the AI and the UI see as the handle of an element (a number).
pub fn handle(id: ElementId) -> u64 {
    id.0 as u64
}

/// Element of a handle of the AI or the UI (counterpart of `handle`); 0 and numbers beyond an id are none.
pub fn from_handle(h: u64) -> Option<ElementId> {
    u32::try_from(h).ok().filter(|h| *h != 0).map(ElementId)
}

/// As a number, the way the UI and the AI see it (`handle`).
impl std::fmt::Display for ElementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Id of a sheet in the project, unique and never given again. The sheet number is what the sheet is called and can
/// change (moving a sheet); the id stays. A copy of a sheet is a new sheet with a new id. 0: a sheet outside a project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SheetId(u32);

impl SheetId {
    /// Only for the adapter of a format.
    pub const fn from_u32(n: u32) -> SheetId {
        SheetId(n)
    }

    /// Only for the adapter of a format.
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

/// As a number.
impl std::fmt::Display for SheetId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Counterpart of `Display`; surrounding blanks do not count.
impl std::str::FromStr for SheetId {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse().map(SheetId)
    }
}

/// Id of a placement in the project (coil, contact, terminal, principle symbol), the same on all sheets: the symbol and
/// the texts of the placement carry it. Which device it shows is `Devices::device_of`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PlacementId(i64);

impl PlacementId {
    /// Only for the adapter of a format.
    pub const fn from_i64(n: i64) -> PlacementId {
        PlacementId(n)
    }

    /// Only for the adapter of a format.
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

/// Id of a device in the project: a tag with all its placements on all sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DeviceId(i64);

impl DeviceId {
    /// Only for the adapter of a format.
    pub const fn from_i64(n: i64) -> DeviceId {
        DeviceId(n)
    }

    /// Only for the adapter of a format.
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

/// As a number, the way it stands in keys of the sidecar file (`#SYM12`).
impl std::fmt::Display for PlacementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// As a number, the way it stands in keys of the sidecar file (`#KEN3`).
impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Counterpart of `Display`: the number as it stands in command arguments (`sym=12`); surrounding blanks do not count.
impl std::str::FromStr for PlacementId {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse().map(PlacementId)
    }
}

/// Counterpart of `Display` (`ken=3`); surrounding blanks do not count.
impl std::str::FromStr for DeviceId {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse().map(DeviceId)
    }
}

/// Id of a cable in the project: a tag with its cores and the symbols that show it. Cables and devices take their
/// numbers from the same counter, so a number names either a device or a cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
pub struct CableId(i64);

impl CableId {
    /// Only for the adapter of a format.
    pub const fn from_i64(n: i64) -> CableId {
        CableId(n)
    }

    /// Only for the adapter of a format.
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

impl std::fmt::Display for CableId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for CableId {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse().map(CableId)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_read_back_what_they_print() {
        let p = PlacementId::from_i64(12);
        assert_eq!(p.to_string().parse::<PlacementId>(), Ok(p));
        assert_eq!(" 3 ".parse::<DeviceId>(), Ok(DeviceId::from_i64(3)));
        assert_eq!(CableId::from_i64(5).to_string().parse::<CableId>(), Ok(CableId::from_i64(5)));
        assert_eq!(SheetId::from_u32(7).to_string().parse::<SheetId>(), Ok(SheetId::from_u32(7)));
        assert!("x".parse::<PlacementId>().is_err());
    }
}
