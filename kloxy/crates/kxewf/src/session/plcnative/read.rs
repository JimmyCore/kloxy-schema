//! Reading the PLC representation: cards, channel rows, boxes and devices.

use crate::project::{rec_index, Project};
use crate::raw::Record;
use crate::session::Session;
use std::collections::HashMap;

/// A box in the field schematic.
#[derive(Clone, Debug, PartialEq)]
pub struct NatBox {
    pub sym: kxmodel::PlacementId,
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
    pub row: kxmodel::PlacementId,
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
    pub sym: kxmodel::PlacementId,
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
    pub sym: kxmodel::PlacementId,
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

/// `Sym` keys of the four channel texts in the order address, data point, plant, description.
pub const TEXT_KEYS: [&str; 4] = ["txt", "tx1", "tx2", "tx3"];

/// Field on the sheet -> `Sym` key of the channel text.
pub fn text_key(field_kind: &str) -> Option<&'static str> {
    match field_kind {
        "sBez" => Some("txt"),
        "sTx1" => Some("tx1"),
        "sTx2" => Some("tx2"),
        "sTx3" => Some("tx3"),
        _ => None,
    }
}

/// Names of the channel texts in the order of [`TEXT_KEYS`].
pub const TEXT_NAMES: [&str; 4] = ["Adresse", "Datenpunkt", "Anlage", "Beschreibung"];

/// Order of the keys in the `Sym` record of channel row and box (as EWF writes them).
pub const SYM_ORDER: &[&str] = &["sign", "kind", "lage", "pt", "pge", "sym", "ken", "typ", "txt", "tx1", "tx2", "tx3", "name", "ans", "mod"];

/// Replaces the terminals (`ans`) of a `Sym` record, at their place after `name`.
pub fn set_ans(r: &mut Record, ans: &[String]) {
    let at = r.lines.iter().position(|l| l.key() == b"ans").or_else(|| r.lines.iter().position(|l| l.key() == b"name").map(|i| i + 1)).unwrap_or(r.lines.len());
    r.remove("ans");
    let at = at.min(r.lines.len());
    for (k, a) in ans.iter().enumerate() {
        r.lines.insert(at + k, crate::raw::Line::new(format!("ans {a}")));
    }
}

pub(super) fn field(r: &Record, key: &str) -> String {
    r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default()
}

/// Tag of a symbol with its sign ("-841D3").
pub(super) fn tag_of(p: &Project, r: &Record) -> String {
    let txt = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).map(|k| field(k, "txt")).unwrap_or_default();
    if txt.is_empty() || txt.starts_with(['-', '=', '+']) {
        txt
    } else {
        format!("-{txt}")
    }
}

impl Session {
    /// PLC cards, channel rows, boxes and PLC devices of the project in EWF's own representation.
    pub fn native_plc(&self) -> NativePlc {
        let Some(p) = self.project() else { return NativePlc::default() };
        let page_of = |r: &Record| r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|i| p.page_by_index(i)).map(|x| x.num).unwrap_or(0);
        let num = |r: &Record, k: &str| r.get_str(k).and_then(|v| v.trim().parse::<i64>().ok());
        let kind_of = |r: &Record| field(r, "kind");
        let mut cards: Vec<NatCard> = Vec::new();
        let mut card_at: HashMap<i64, usize> = HashMap::new();
        let mut devices = Vec::new();
        let mut boxes: HashMap<i64, NatBox> = HashMap::new();
        let mut rows: Vec<(i64, NatChannel)> = Vec::new();
        // type in the `Sym` record, else on the symbol on the sheet (set from the library)
        let typ_of = |r: &Record, id: i64| {
            Some(field(r, "typ")).filter(|t| !t.is_empty()).or_else(|| {
                let d = self.doc(page_of(r))?;
                d.objects
                    .iter()
                    .find(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(id))
                    .and_then(|o| o.rec.get_str("typ"))
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty() && !t.starts_with('<'))
            })
        };
        for r in p.symbols() {
            let kind = kind_of(r);
            let id = rec_index(r);
            if kind == "MMod_D" {
                card_at.insert(id, cards.len());
                cards.push(NatCard {
                    sym: crate::devices::placement_id(id),
                    tag: tag_of(p, r),
                    typ: typ_of(r, id).unwrap_or_default(),
                    name: field(r, "name"),
                    page: page_of(r),
                    lage: field(r, "lage"),
                    channels: Vec::new(),
                });
            } else if let Some(n) = kind.strip_prefix("lMod_") {
                let name = field(r, "name");
                let ch = NatChannel {
                    row: crate::devices::placement_id(id),
                    index: n.trim().parse().unwrap_or(0),
                    address: field(r, "txt"),
                    dp: field(r, "tx1"),
                    plant: field(r, "tx2"),
                    text: field(r, "tx3"),
                    terminals: r.get_all("ans").map(|l| l.value_str().trim().to_string()).collect(),
                    lage: field(r, "lage"),
                    potential_free: name.to_ascii_lowercase().contains("pot"),
                    boxed: num(r, "sym").map(|b| NatBox { sym: crate::devices::placement_id(b), page: 0, lage: String::new(), name: String::new(), stale: Vec::new() }),
                    stale: Vec::new(),
                };
                rows.push((num(r, "mod").unwrap_or(0), ch));
            } else if kind.starts_with("LAbb_") {
                boxes.insert(id, NatBox { sym: crate::devices::placement_id(id), page: page_of(r), lage: field(r, "lage"), name: field(r, "name"), stale: Vec::new() });
            } else if kind.starts_with('M') {
                let typ = typ_of(r, id);
                if let Some(typ) = typ {
                    devices.push(NatDevice { sym: crate::devices::placement_id(id), kind, tag: tag_of(p, r), typ, page: page_of(r), lage: field(r, "lage") });
                }
            }
        }
        // The texts are in the `Sym` record; channel row and box share them (equal in all 700 fields of the real schematic).
        // The sheet shows them, but not always the latest state (111 old field texts there): that is reported.
        let (stale, only_page) = self.stale_plc_fields(rows.iter().map(|(_, c)| c.row.as_i64()).chain(boxes.keys().copied()));
        for (_, ch) in &mut rows {
            ch.stale = stale.get(&ch.row.as_i64()).cloned().unwrap_or_default();
            // without an entry in the `Sym` record the sheet counts
            for (k, slot) in [&mut ch.address, &mut ch.dp, &mut ch.plant, &mut ch.text].into_iter().enumerate() {
                if let Some(v) = only_page.get(&(ch.row.as_i64(), TEXT_KEYS[k])) {
                    *slot = v.clone();
                }
            }
        }
        for b in boxes.values_mut() {
            b.stale = stale.get(&b.sym.as_i64()).cloned().unwrap_or_default();
        }
        let mut used = std::collections::HashSet::new();
        for (card, mut ch) in rows {
            ch.boxed = ch.boxed.and_then(|b| boxes.get(&b.sym.as_i64()).cloned());
            if let Some(b) = &ch.boxed {
                used.insert(b.sym);
            }
            if let Some(&i) = card_at.get(&card) {
                cards[i].channels.push(ch);
            }
        }
        for c in &mut cards {
            c.channels.sort_by_key(|x| x.index);
        }
        cards.sort_by(|a, b| (a.page, &a.lage).cmp(&(b.page, &b.lage)));
        devices.sort_by(|a, b| (a.page, &a.lage).cmp(&(b.page, &b.lage)));
        let mut loose: Vec<NatBox> = boxes.into_values().filter(|b| !used.contains(&b.sym)).collect();
        loose.sort_by(|a, b| (a.page, &a.lage).cmp(&(b.page, &b.lage)));
        NativePlc { cards, devices, loose }
    }
}

impl Session {
    /// Per symbol the channel texts that differ on the sheet from the `Sym` record; plus the sheet texts of the fields
    /// the `Sym` record does not hold at all (the sheet counts there).
    #[allow(clippy::type_complexity)]
    fn stale_plc_fields(&self, syms: impl Iterator<Item = i64>) -> (HashMap<i64, Vec<&'static str>>, HashMap<(i64, &'static str), String>) {
        let wanted: std::collections::HashSet<i64> = syms.collect();
        let (mut stale, mut only_page): (HashMap<i64, Vec<&'static str>>, HashMap<(i64, &'static str), String>) = Default::default();
        let Some(p) = self.project() else { return (stale, only_page) };
        for pg in p.pages.iter().map(|x| x.num) {
            let Some(doc) = self.doc(pg) else { continue };
            for o in &doc.objects {
                let Some(key) = text_key(&o.raw_kind()) else { continue };
                let Some(s) = o.raw_int("sym").filter(|s| wanted.contains(s)) else { continue };
                let shown = o.text().unwrap_or_default().trim().to_string();
                match p.sym(s).and_then(|r| r.get_str(key)) {
                    None => {
                        only_page.insert((s, key), shown);
                    }
                    Some(want) if want.trim() != shown => stale.entry(s).or_default().push(TEXT_NAMES[TEXT_KEYS.iter().position(|k| *k == key).unwrap_or(0)]),
                    Some(_) => {}
                }
            }
        }
        (stale, only_page)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_address;

    #[test]
    fn addresses() {
        assert_eq!(parse_address("AS2.Slot11.DI00"), Some((2, 11, "DI".into(), 0)));
        assert_eq!(parse_address(" as1.slot05.ai07 "), Some((1, 5, "AI".into(), 7)));
        assert_eq!(parse_address("L01.VE21.SM01"), None);
        assert_eq!(parse_address("AS2.Slot11"), None);
    }
}
