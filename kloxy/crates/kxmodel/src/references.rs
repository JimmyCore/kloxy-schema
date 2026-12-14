//! Texts that show where something else is: the place of the main symbol next to a view of it (a contact shows its
//! coil, a break its counterpart) and the contact mirror of a coil. They read the sheet model and the device register,
//! so every store derives the same texts; applying them is up to the store.

use crate::chantext::{apply_text_fixes, TextFix};
use crate::edit::Schematic;
use crate::{Devices, Field, Placement, Sheet};

/// The texts of the cross reference places of sheet `page` that differ from what they should show: `/location` of the
/// main symbol a view points to. A view whose main symbol has no location keeps its text. Locked groups count too (the
/// channel rows of a PLC card stand in the sheet that way).
pub fn cross_reference_fixes(page: i64, sheet: &Sheet, devices: &Devices) -> Vec<TextFix> {
    let mut out = Vec::new();
    for d in sheet.devices.iter().chain(&sheet.locked_devices) {
        let Some(at) = d.master.and_then(|m| devices.placement(m)).map(|m| m.location.trim()).filter(|l| !l.is_empty()) else { continue };
        let want = format!("/{at}");
        out.extend(d.texts.iter().filter(|t| t.field == Field::Location && t.text != want).map(|t| TextFix { page, obj: t.id, text: want.clone() }));
    }
    out
}

/// The texts of the contact mirrors of sheet `page` that differ from the register ([`crate::placing::mirror_texts`]): one
/// per slot of a coil, in the order of the slots. Locked groups keep theirs.
pub fn contact_mirror_fixes(page: i64, sheet: &Sheet, devices: &Devices) -> Vec<TextFix> {
    let mut out = Vec::new();
    for d in &sheet.devices {
        let Some(id) = d.placement else { continue };
        let slots = mirror_slots(d);
        let wanted = crate::placing::mirror_texts(devices, id);
        out.extend(slots.iter().zip(wanted).filter(|(t, want)| &t.text != want).map(|(t, want)| TextFix { page, obj: t.id, text: want }));
    }
    out
}

/// The texts of the cross reference places and the contact mirrors of every sheet that differ from what they should
/// show, as [`Edit::SetText`](crate::edit::Edit::SetText), the same on either store. Gives how many texts were set; a
/// text the store refuses stays.
pub fn follow_references<S: Schematic + ?Sized>(s: &mut S) -> usize {
    let devices = s.devices();
    let mut fixes = Vec::new();
    for info in s.sheets() {
        let Some(m) = s.open_sheet(info.number).and_then(|id| s.sheet(id)) else { continue };
        fixes.extend(cross_reference_fixes(info.number, &m, &devices));
        fixes.extend(contact_mirror_fixes(info.number, &m, &devices));
    }
    apply_text_fixes(s, &fixes).applied
}

/// The mirror texts of a group, in the order they are drawn.
fn mirror_slots(d: &Placement) -> Vec<&crate::DevText> {
    d.texts.iter().filter(|t| t.field == Field::Source).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Class, DevText, Device, DeviceId, ElementId, Family, PlacementId, PlacementInfo, Role};

    fn text(id: u32, field: Field, text: &str) -> DevText {
        DevText { id: ElementId::from_u32(id), field, text: text.into(), size: 2.5, bold: false, font: String::new(), placement: None, align: None, at: None }
    }

    fn group(id: u32, placement: i64, master: Option<i64>, texts: Vec<DevText>) -> Placement {
        Placement {
            id: ElementId::from_u32(id),
            members: vec![ElementId::from_u32(id)],
            symbol: ElementId::from_u32(id),
            symbol_name: String::new(),
            article: String::new(),
            class: Class::Switch,
            role: Role::Main,
            family: Family::new("Kon_K"),
            at: [0.0, 0.0],
            bbox: None,
            frame: None,
            placement: Some(PlacementId::from_i64(placement)),
            master: master.map(PlacementId::from_i64),
            pins: vec![],
            texts,
        }
    }

    fn info(id: i64, location: &str, slots: &[(&str, Option<i64>)]) -> PlacementInfo {
        PlacementInfo {
            id: PlacementId::from_i64(id),
            device: Some(DeviceId::from_i64(1)),
            cable: None,
            page: 1,
            location: location.into(),
            class: Class::Coil,
            role: Role::Main,
            letter: "K".into(),
            symbol: String::new(),
            name: String::new(),
            article: String::new(),
            pins: vec![],
            master: None,
            partner: None,
            slots: slots.iter().map(|(k, t)| (k.to_string(), t.map(PlacementId::from_i64))).collect(),
            texts: vec![],
            card: None,
            terminal: None,
            channel: None,
        }
    }

    fn register() -> Devices {
        let k = Device { id: DeviceId::from_i64(1), tag: "K1".into(), class: Class::Coil, plant: String::new(), place: String::new(), placements: vec![] };
        Devices::new(vec![k], vec![], vec![info(10, "12.3", &[("NO_1", Some(20)), ("NC_2", None)]), info(20, "14.1", &[])])
    }

    #[test]
    fn a_view_shows_the_place_of_its_main_symbol() {
        let sheet = Sheet {
            devices: vec![
                group(1, 20, Some(10), vec![text(2, Field::Location, "/9.9"), text(3, Field::Tag, "-K1")]),
                group(4, 21, Some(10), vec![text(5, Field::Location, "/12.3")]),
                group(6, 22, Some(99), vec![text(7, Field::Location, "/1")]),
            ],
            ..Default::default()
        };
        let fixes = cross_reference_fixes(8, &sheet, &register());
        assert_eq!(fixes, vec![TextFix { page: 8, obj: ElementId::from_u32(2), text: "/12.3".into() }], "only the wrong place; a main symbol the register lacks keeps the text");
    }

    #[test]
    fn locked_groups_show_their_place_too() {
        let sheet = Sheet { locked_devices: vec![group(1, 20, Some(10), vec![text(2, Field::Location, "")])], ..Default::default() };
        assert_eq!(cross_reference_fixes(1, &sheet, &register()).len(), 1);
    }

    #[test]
    fn the_mirror_of_a_coil_follows_its_slots() {
        let sheet = Sheet { devices: vec![group(1, 10, None, vec![text(2, Field::Source, "/old"), text(3, Field::Source, ""), text(4, Field::Tag, "-K1")])], ..Default::default() };
        let fixes = contact_mirror_fixes(2, &sheet, &register());
        assert_eq!(fixes, vec![TextFix { page: 2, obj: ElementId::from_u32(2), text: "/14.1".into() }], "the free slot stays empty");
        let right = Sheet { devices: vec![group(1, 10, None, vec![text(2, Field::Source, "/14.1"), text(3, Field::Source, "")])], ..Default::default() };
        assert!(contact_mirror_fixes(2, &right, &register()).is_empty());
    }
}
