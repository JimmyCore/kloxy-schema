//! Rules for placing a symbol: the tag a new device gets, the main symbol a part symbol belongs to, the number of a new
//! terminal. They read the sheet model and the device register, so every store places the same way.

use crate::{DeviceId, Devices, Family, Field, PlacementId, PlacementInfo, Role, Sheet, P};

/// What a symbol is, as far as placing it needs to know.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolKind {
    /// makes a device; a plain graphic makes none
    pub device: bool,
    pub role: Role,
    pub family: Family,
    /// letter of its kind: a contact takes the last tag of it on the sheet
    pub letter: Option<char>,
    /// letters the tag of a new main device starts with
    pub letters: Option<String>,
    /// its pins take the next number of their strip (a terminal)
    pub numbered: bool,
}

/// Letters and number of a tag: `-K12` gives (`K`, 12). A sheet number in front (`101M2` by path, `123K1` by sheet)
/// does not count.
pub fn split_tag(t: &str) -> (String, Option<i64>) {
    let t = t.trim_start_matches(['-', '=', '+']);
    let lead = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let t = if lead > 0 && t[lead..].starts_with(|c: char| c.is_alphabetic()) { &t[lead..] } else { t };
    let pos = t.find(|c: char| c.is_ascii_digit()).unwrap_or(t.len());
    let (a, b) = t.split_at(pos);
    let digits: String = b.chars().take_while(|c| c.is_ascii_digit()).collect();
    (a.to_string(), digits.parse().ok())
}

/// The number a new device with `letters` gets: one above the highest among `tags` whose letters end with them.
pub fn next_tag_number<'a>(tags: impl IntoIterator<Item = &'a str>, letters: &str) -> i64 {
    tags.into_iter().map(split_tag).filter(|(pre, _)| pre.ends_with(letters)).filter_map(|(_, n)| n).max().unwrap_or(0) + 1
}

/// The tag a new contact of `letter` takes: the last tag on the sheet, in drawing order, whose letters end with it.
pub fn last_tag(sheet: &Sheet, letter: char) -> Option<&str> {
    let groups = sheet.devices.iter().chain(&sheet.locked_devices).flat_map(|d| &d.texts);
    groups.chain(&sheet.loose_texts).filter(|t| t.field == Field::Tag && split_tag(&t.text).0.ends_with(letter)).max_by_key(|t| sheet.pos_of(t.id)).map(|t| t.text.as_str())
}

/// The main symbol a part symbol of `family` placed at `at` belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainSymbol {
    pub placement: PlacementId,
    /// the device of the placement next to it, which the part symbol shows too
    pub device: Option<DeviceId>,
}

/// The main symbol of a part symbol of `family` placed at `at`: the nearest placement of the same family to the left at
/// the same height, or the main symbol of that one when it is a part itself.
pub fn main_symbol(sheet: &Sheet, devices: &Devices, family: &Family, at: P) -> Option<MainSymbol> {
    let next = sheet
        .devices
        .iter()
        .filter(|d| &d.family == family && (d.at[1] - at[1]).abs() <= 1.0 && d.at[0] < at[0])
        .filter_map(|d| Some((at[0] - d.at[0], d.role, d.placement?)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let (_, role, id) = next;
    let info = devices.placement(id);
    let placement = if role == Role::Main { id } else { info.and_then(|i| i.master).unwrap_or(id) };
    Some(MainSymbol { placement, device: info.and_then(|i| i.device) })
}

/// The number a new terminal of `device` gets: one above the highest numbered pin of its placements.
pub fn next_terminal_number(devices: &Devices, device: DeviceId) -> i64 {
    devices.placements_of(device).flat_map(|p| &p.pins).filter_map(|n| n.trim().parse::<i64>().ok()).max().unwrap_or(0) + 1
}

/// How a terminal placed between two terminals of its strip is numbered; existing numbers never change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "lowercase"))]
pub enum TerminalInsert {
    /// the next free number of the strip
    #[default]
    Next,
    /// an intermediate number after the terminal to its left (`4.1`)
    Between,
}

/// The number of a new terminal of `device` placed at `at`. With [`TerminalInsert::Between`] a terminal that has
/// terminals of its strip on both sides in the same row takes an intermediate number after its left neighbour;
/// otherwise it takes the next free number.
pub fn new_terminal_number(sheet: &Sheet, devices: &Devices, device: DeviceId, at: P, rule: TerminalInsert) -> String {
    let next = || next_terminal_number(devices, device).to_string();
    if rule == TerminalInsert::Next {
        return next();
    }
    let row = sheet.devices.iter().filter(|d| (d.at[1] - at[1]).abs() <= 1.0).filter_map(|d| devices.placement(d.placement?).filter(|i| i.device == Some(device)).map(|i| (d.at[0], i)));
    let (mut left, mut right) = (None::<(f64, &PlacementInfo)>, false);
    for (x, info) in row {
        if x < at[0] && left.is_none_or(|l| x > l.0) {
            left = Some((x, info));
        }
        right |= x > at[0];
    }
    let Some((_, left)) = left.filter(|_| right) else { return next() };
    let Some(num) = left.pins.iter().map(|p| p.trim()).find(|p| p.starts_with(|c: char| c.is_ascii_digit())) else { return next() };
    let (base, sub) = num.split_once('.').map_or((num, 0), |(b, s)| (b, s.parse::<u32>().unwrap_or(0)));
    let used: std::collections::HashSet<&str> = devices.placements_of(device).flat_map(|p| &p.pins).map(|p| p.trim()).collect();
    (sub + 1..).map(|k| format!("{base}.{k}")).find(|n| !used.contains(n.as_str())).unwrap_or_else(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Class, DevText, Device, ElementId, Placement};

    fn tag(id: u32, text: &str) -> DevText {
        DevText { id: ElementId::from_u32(id), field: Field::Tag, text: text.into(), size: 2.5, bold: false, font: String::new(), placement: None, align: None, at: None }
    }

    fn placed(id: u32, placement: i64, family: &str, role: Role, at: P, texts: Vec<DevText>) -> Placement {
        Placement {
            id: ElementId::from_u32(id),
            members: vec![ElementId::from_u32(id)],
            symbol: ElementId::from_u32(id),
            symbol_name: String::new(),
            article: String::new(),
            class: Class::Terminal,
            role,
            family: Family::new(family),
            at,
            bbox: None,
            frame: None,
            placement: Some(PlacementId::from_i64(placement)),
            master: None,
            pins: vec![],
            texts,
        }
    }

    fn info(id: i64, device: Option<i64>, master: Option<i64>, pins: &[&str]) -> PlacementInfo {
        PlacementInfo {
            id: PlacementId::from_i64(id),
            device: device.map(DeviceId::from_i64),
            page: 1,
            location: String::new(),
            class: Class::Terminal,
            role: Role::Main,
            letter: "X".into(),
            symbol: String::new(),
            name: String::new(),
            article: String::new(),
            pins: pins.iter().map(|p| p.to_string()).collect(),
            master: master.map(PlacementId::from_i64),
            partner: None,
            slots: vec![],
            texts: vec![],
            card: None,
            terminal: None,
            cable: None,
            channel: None,
        }
    }

    fn sheet(devices: Vec<Placement>, loose: Vec<DevText>) -> Sheet {
        let mut s = Sheet { devices, loose_texts: loose, ..Default::default() };
        let mut order: Vec<ElementId> = s.devices.iter().flat_map(|d| d.texts.iter().map(|t| t.id)).chain(s.loose_texts.iter().map(|t| t.id)).collect();
        order.sort();
        s.set_order(order);
        s
    }

    #[test]
    fn tags_split_into_letters_and_number() {
        assert_eq!(split_tag("K12"), ("K".into(), Some(12)));
        assert_eq!(split_tag("101M2"), ("M".into(), Some(2)));
        assert_eq!(split_tag("-101X2.1"), ("X".into(), Some(2)));
        assert_eq!(split_tag("=A1"), ("A".into(), Some(1)));
        assert_eq!(split_tag("PE"), ("PE".into(), None));
    }

    #[test]
    fn a_new_device_takes_the_next_number_of_its_letters() {
        let tags = ["-K1", "K7", "101K3", "-Q9", "AK20", "K"];
        assert_eq!(next_tag_number(tags, "K"), 21, "letters that end with K count");
        assert_eq!(next_tag_number(tags, "Q"), 10);
        assert_eq!(next_tag_number(tags, "M"), 1);
    }

    #[test]
    fn a_contact_takes_the_last_tag_of_its_letter_on_the_sheet() {
        let s = sheet(vec![placed(10, 1, "Kon_K", Role::Main, [0.0, 0.0], vec![tag(30, "-K2")]), placed(11, 2, "Kon_K", Role::Main, [0.0, 0.0], vec![tag(12, "-K1")])], vec![tag(40, "-Q1")]);
        assert_eq!(last_tag(&s, 'K'), Some("-K2"), "last in drawing order, not in the list");
        assert_eq!(last_tag(&s, 'Q'), Some("-Q1"));
        assert_eq!(last_tag(&s, 'M'), None);
    }

    #[test]
    fn a_part_symbol_belongs_to_the_nearest_main_symbol_of_its_family_to_the_left() {
        let s = sheet(
            vec![
                placed(1, 1, "Kle_X", Role::Main, [100.0, 50.0], vec![]),
                placed(2, 2, "Kle_X", Role::Part, [110.0, 50.5], vec![]),
                placed(3, 3, "Ger_X", Role::Main, [115.0, 50.0], vec![]),
                placed(4, 4, "Kle_X", Role::Main, [100.0, 80.0], vec![]),
            ],
            vec![],
        );
        let reg = Devices::new(
            vec![Device { id: DeviceId::from_i64(7), tag: "X1".into(), class: Class::Terminal, plant: String::new(), place: String::new(), placements: vec![] }],
            vec![info(1, Some(7), None, &["1"]), info(2, Some(7), Some(1), &["2"]), info(3, None, None, &[]), info(4, None, None, &[])],
        );
        let x = Family::new("Kle_X");
        let main = MainSymbol { placement: PlacementId::from_i64(1), device: Some(DeviceId::from_i64(7)) };
        assert_eq!(main_symbol(&s, &reg, &x, [120.0, 50.0]), Some(main), "the part next to it leads to its main symbol");
        assert_eq!(main_symbol(&s, &reg, &x, [105.0, 50.0]), Some(main));
        assert_eq!(main_symbol(&s, &reg, &x, [100.0, 50.0]), None, "only to the left");
        assert_eq!(main_symbol(&s, &reg, &x, [120.0, 60.0]), None, "only at the same height");
        assert_eq!(main_symbol(&s, &reg, &Family::new("Kab_W"), [120.0, 50.0]), None);
    }

    #[test]
    fn a_new_terminal_takes_the_next_number_of_its_strip() {
        let k = |n| Device { id: DeviceId::from_i64(n), tag: format!("X{n}"), class: Class::Terminal, plant: String::new(), place: String::new(), placements: vec![] };
        let reg = Devices::new(vec![k(7), k(8)], vec![info(1, Some(7), None, &["1", "1"]), info(2, Some(7), Some(1), &["4", "PE"]), info(3, Some(8), None, &["12"])]);
        assert_eq!(next_terminal_number(&reg, DeviceId::from_i64(7)), 5);
        assert_eq!(next_terminal_number(&reg, DeviceId::from_i64(9)), 1);
    }

    #[test]
    fn a_terminal_between_two_others_takes_an_intermediate_number_when_the_company_wants_it() {
        let s = sheet(
            vec![
                placed(1, 1, "Kle_X", Role::Main, [100.0, 50.0], vec![]),
                placed(2, 2, "Kle_X", Role::Part, [110.0, 50.0], vec![]),
                placed(3, 3, "Kle_X", Role::Part, [120.0, 50.0], vec![]),
                placed(4, 4, "Kle_X", Role::Part, [115.0, 90.0], vec![]),
            ],
            vec![],
        );
        let strip = Device { id: DeviceId::from_i64(7), tag: "X1".into(), class: Class::Terminal, plant: String::new(), place: String::new(), placements: vec![] };
        let reg = |more: &[&str]| {
            Devices::new(vec![strip.clone()], vec![info(1, Some(7), None, &["1", "1"]), info(2, Some(7), Some(1), &["2", "2"]), info(3, Some(7), Some(1), &["3"]), info(4, Some(7), Some(1), more)])
        };
        let x1 = DeviceId::from_i64(7);
        let between = TerminalInsert::Between;
        assert_eq!(new_terminal_number(&s, &reg(&[]), x1, [115.0, 50.0], TerminalInsert::Next), "4", "the default keeps counting");
        assert_eq!(new_terminal_number(&s, &reg(&[]), x1, [115.0, 50.0], between), "2.1");
        assert_eq!(new_terminal_number(&s, &reg(&["2.1"]), x1, [115.0, 50.0], between), "2.2", "a used intermediate number is skipped");
        assert_eq!(new_terminal_number(&s, &reg(&[]), x1, [130.0, 50.0], between), "4", "at the end of the row it is not between");
        assert_eq!(new_terminal_number(&s, &reg(&[]), x1, [90.0, 50.0], between), "4", "nothing to the left");
        assert_eq!(new_terminal_number(&s, &reg(&[]), x1, [115.0, 70.0], between), "4", "another row");
    }
}
