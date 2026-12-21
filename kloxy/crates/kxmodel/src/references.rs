//! Texts that show where something else is: the place of the main symbol next to a view of it (a contact shows its
//! coil, a break its counterpart) and the contact mirror of a coil. They read the sheet model and the device register,
//! so every store derives the same texts; applying them is up to the store.

use crate::chantext::{apply_text_fixes, TextFix};
use crate::edit::Schematic;
use crate::norm::{Finding, RuleId};
use crate::{Class, Devices, Field, Placement, Role, Sheet};

/// What a view points to: its main symbol, or for a PLC channel row and its box the one they are linked with.
fn shows(d: &Placement, devices: &Devices) -> Option<crate::PlacementId> {
    d.master.or_else(|| {
        let info = devices.placement(d.placement?)?;
        let channel = info.class == Class::PlcChannel || (info.class == Class::PlcModule && info.role == Role::LinkedPart);
        info.master.filter(|_| channel)
    })
}

/// The texts of the cross reference places of sheet `page` that differ from what they should show: `/location` of the
/// main symbol a view points to, of its box for a PLC channel row and of its row for a box. A view whose main symbol
/// has no location keeps its text. Locked groups count too (the channel rows of a PLC card stand in the sheet that way).
pub fn cross_reference_fixes(page: i64, sheet: &Sheet, devices: &Devices) -> Vec<TextFix> {
    let mut out = Vec::new();
    for d in sheet.devices.iter().chain(&sheet.locked_devices) {
        let Some(at) = shows(d, devices).and_then(|m| devices.placement(m)).map(|m| m.location.trim()).filter(|l| !l.is_empty()) else { continue };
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

/// The findings of sheet `page` about its cross references and contact mirrors: each text that [`cross_reference_fixes`]
/// or [`contact_mirror_fixes`] would set, and each contact a coil has that its mirror has no text for. A text is
/// named by the device it stands at.
pub fn reference_findings(page: i64, sheet: &Sheet, devices: &Devices) -> Vec<Finding> {
    let tag_at = |obj: crate::ElementId| {
        let owner = sheet.group_of(obj).and_then(|g| g.placement).and_then(|p| devices.device_of(p));
        owner.map(|d| format!("-{}", d.tag.trim().trim_start_matches('-'))).unwrap_or_else(|| "Unterbrechungsstelle".into())
    };
    let shown = |obj: crate::ElementId| sheet.group_of(obj).and_then(|g| g.texts.iter().find(|t| t.id == obj)).map(|t| t.text.trim().to_string()).unwrap_or_default();
    let quoted = |t: &str| if t.is_empty() { "leer".to_string() } else { format!("«{t}»") };
    let mut out = Vec::new();
    for fix in cross_reference_fixes(page, sheet, devices) {
        let text = format!("Querverweis von {} auf Blatt {page} zeigt {}, der Ort der Spule ist {}.", tag_at(fix.obj), quoted(&shown(fix.obj)), quoted(&fix.text));
        out.push(Finding::new(RuleId::RefPlaceWrong, page, vec![fix.obj], None, text));
    }
    for fix in contact_mirror_fixes(page, sheet, devices) {
        let text = format!("Kontaktspiegel von {} auf Blatt {page} zeigt {}, der Kontakt liegt bei {}.", tag_at(fix.obj), quoted(&shown(fix.obj)), quoted(&fix.text));
        out.push(Finding::new(RuleId::RefMirrorWrong, page, vec![fix.obj], None, text));
    }
    for d in &sheet.devices {
        let Some(id) = d.placement else { continue };
        let (slots, wanted) = (mirror_slots(d).len(), crate::placing::mirror_texts(devices, id));
        if wanted.len() > slots && wanted[slots..].iter().any(|w| !w.is_empty()) {
            let tag = d.placement.and_then(|p| devices.device_of(p)).map(|x| format!("-{}", x.tag.trim().trim_start_matches('-'))).unwrap_or_default();
            out.push(Finding::new(
                RuleId::RefMirrorWrong,
                page,
                vec![d.symbol],
                None,
                format!("Kontaktspiegel von {tag} auf Blatt {page} hat zu wenig Zeilen (Zeilen: {slots}, Kontakte: {}).", wanted.iter().filter(|w| !w.is_empty()).count()),
            ));
        }
    }
    out
}

/// The texts of the cross reference places and the contact mirrors of every sheet that differ from what they should
/// show, as [`Edit::SetText`](crate::edit::Edit::SetText), the same on either store. Gives how many texts were set; a
/// text the store refuses stays.
pub fn follow_references<S: Schematic + ?Sized>(s: &mut S) -> usize {
    let fixes = reference_fixes(s);
    apply_text_fixes(s, &fixes).applied
}

/// Read first so a settled book never needs an undo transaction.
pub fn reference_fixes<S: Schematic + ?Sized>(s: &mut S) -> Vec<TextFix> {
    let devices = s.devices();
    let mut fixes = Vec::new();
    for info in s.sheets() {
        let Some(m) = s.open_sheet(info.number).and_then(|id| s.sheet(id)) else { continue };
        fixes.extend(cross_reference_fixes(info.number, &m, &devices));
        fixes.extend(contact_mirror_fixes(info.number, &m, &devices));
    }
    fixes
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
            scale: 100,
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
    fn a_channel_row_shows_the_place_of_its_box_and_the_box_that_of_its_row() {
        let (mut row, mut bx) = (info(30, "5.4", &[]), info(31, "7.2", &[]));
        (row.class, row.role, row.master) = (Class::PlcModule, Role::LinkedPart, Some(bx.id));
        (bx.class, bx.master) = (Class::PlcChannel, Some(row.id));
        let devices = Devices::new(vec![], vec![], vec![row, bx]);
        let sheet =
            Sheet { locked_devices: vec![group(1, 30, None, vec![text(2, Field::Location, "/7.1")])], devices: vec![group(3, 31, None, vec![text(4, Field::Location, "/5.4")])], ..Default::default() };
        assert_eq!(cross_reference_fixes(1, &sheet, &devices), vec![TextFix { page: 1, obj: ElementId::from_u32(2), text: "/7.2".into() }], "only the row shows an old place");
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

    /// A group whose members are its symbol and its texts, as the sheet model builds it.
    fn whole(mut g: Placement) -> Placement {
        g.members.extend(g.texts.iter().map(|t| t.id));
        g
    }

    #[test]
    fn findings_name_the_text_that_is_wrong_and_the_device_it_stands_at() {
        let sheet = Sheet {
            devices: vec![
                whole(group(1, 20, Some(10), vec![text(2, Field::Location, "/9.9"), text(3, Field::Tag, "-K1")])),
                whole(group(4, 10, None, vec![text(5, Field::Source, "/old"), text(6, Field::Source, ""), text(7, Field::Tag, "-K1")])),
            ],
            ..Default::default()
        };
        let found = reference_findings(8, &sheet, &register());
        assert_eq!(
            found.iter().map(|f| (f.rule, f.page, f.objs.clone(), f.text.as_str())).collect::<Vec<_>>(),
            vec![
                (RuleId::RefPlaceWrong, 8, vec![ElementId::from_u32(2)], "Querverweis von -K1 auf Blatt 8 zeigt «/9.9», der Ort der Spule ist «/12.3»."),
                (RuleId::RefMirrorWrong, 8, vec![ElementId::from_u32(5)], "Kontaktspiegel von -K1 auf Blatt 8 zeigt «/old», der Kontakt liegt bei «/14.1»."),
            ]
        );
    }

    #[test]
    fn a_coil_with_fewer_mirror_lines_than_contacts_is_a_finding_of_the_coil() {
        let sheet = Sheet { devices: vec![whole(group(4, 10, None, vec![text(7, Field::Tag, "-K1")]))], ..Default::default() };
        let found = reference_findings(8, &sheet, &register());
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].rule, found[0].objs.clone(), found[0].text.as_str()),
            (RuleId::RefMirrorWrong, vec![ElementId::from_u32(4)], "Kontaktspiegel von -K1 auf Blatt 8 hat zu wenig Zeilen (Zeilen: 0, Kontakte: 1).")
        );
    }
}
