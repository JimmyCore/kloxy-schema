//! The PLC record kept in the project follows the symbols it belongs to.

use kxmodel::{PlacementId, PlcRecord};
use std::collections::HashMap;

/// After saving renumbered the symbols: stations and cards point to their symbol again. Returns whether something
/// changed.
pub fn renumber(rec: &mut PlcRecord, map: &HashMap<PlacementId, PlacementId>) -> bool {
    kxplc::record::renumber_record(rec, map)
}
