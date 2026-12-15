//! The PLC in the form of a schematic where a card, its channel rows and the boxes of the field schematic are devices of
//! their own: what a sheet says about a station, read into plain data.

/// A box in the field schematic.
#[derive(Clone, Debug, PartialEq)]
pub struct NatBox {
    pub sym: crate::PlacementId,
    pub page: i64,
    /// "210.2"
    pub lage: String,
    /// library name ("SPS unten")
    pub name: String,
    /// fields whose text on the sheet differs from the `Sym` record (old state): "Adresse", "Datenpunkt" ...
    pub stale: Vec<&'static str>,
}

/// A channel of a card (one row on the card sheet).
#[derive(Clone, Debug, PartialEq)]
pub struct NatChannel {
    pub row: crate::PlacementId,
    /// channel (from `lMod_NNN`)
    pub index: u16,
    pub address: String,
    pub dp: String,
    pub plant: String,
    pub text: String,
    pub terminals: Vec<String>,
    pub lage: String,
    /// row for potential-free contacts ("SPS DP (Pot.frei) NO")
    pub potential_free: bool,
    pub boxed: Option<NatBox>,
    /// fields of the channel row with old text on the card sheet
    pub stale: Vec<&'static str>,
}

/// A card with its channel rows (sorted by channel).
#[derive(Clone, Debug, PartialEq)]
pub struct NatCard {
    pub sym: crate::PlacementId,
    pub tag: String,
    pub typ: String,
    pub name: String,
    pub page: i64,
    pub lage: String,
    pub channels: Vec<NatChannel>,
}

/// A main symbol with a type (CPU, carrier, plug-in card ...), for assigning it to stations.
#[derive(Clone, Debug, PartialEq)]
pub struct NatDevice {
    pub sym: crate::PlacementId,
    pub kind: String,
    pub tag: String,
    pub typ: String,
    pub page: i64,
    pub lage: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativePlc {
    pub cards: Vec<NatCard>,
    pub devices: Vec<NatDevice>,
    /// boxes without a channel row
    pub loose: Vec<NatBox>,
}

impl NativePlc {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.loose.is_empty()
    }
}

/// "AS2.Slot11.DI00" -> (station 2, slot 11, "DI", channel 0). Case does not matter.
pub fn parse_address(s: &str) -> Option<(u32, u16, String, u16)> {
    let up = s.trim().to_ascii_uppercase();
    let mut it = up.split('.');
    let st: u32 = it.next()?.strip_prefix("AS")?.parse().ok()?;
    let slot: u16 = it.next()?.strip_prefix("SLOT")?.parse().ok()?;
    let ch = it.next()?;
    let split = ch.find(|c: char| c.is_ascii_digit())?;
    let (kind, num) = ch.split_at(split);
    (!kind.is_empty()).then_some(())?;
    Some((st, slot, kind.to_string(), num.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(parse_address("AS2.Slot11.DI00"), Some((2, 11, "DI".into(), 0)));
        assert_eq!(parse_address(" as1.slot05.ai07 "), Some((1, 5, "AI".into(), 7)));
        assert_eq!(parse_address("L01.VE21.SM01"), None);
        assert_eq!(parse_address("AS2.Slot11"), None);
    }
}
