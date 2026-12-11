//! Cross references: where a reference on a sheet leads to (coil to contacts, contact to coil, break to its
//! counterpart, a place text such as `/12.3`), read from the model and the device register alone.

use crate::{Class, Devices, ElementId, Field, PlacementId, PlacementInfo, Role, Sheet};

/// A place a reference leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkTarget {
    /// what it is, for messages: `Kontakt -K1 (13) /12.3`
    pub label: String,
    pub page: i64,
    pub placement: PlacementId,
}

/// What the label of a target needs from the project: the plant and place of a sheet, and how a tag is written.
pub struct LabelRules<'a> {
    /// plant and place of the sheet with that number (without signs)
    pub head: &'a dyn Fn(i64) -> (String, String),
    /// a tag as the schematic writes it (`K1` becomes `-K1`)
    pub tag_text: &'a dyn Fn(&str) -> String,
}

/// The first text a device text or free text of the element shows.
pub fn text_of(sheet: &Sheet, id: ElementId) -> Option<&str> {
    if let Some(t) = sheet.dev_texts().find(|t| t.id == id) {
        return Some(&t.text);
    }
    sheet.texts.iter().find(|t| t.id == id).map(|t| t.text.as_str())
}

/// The placement of the symbol group an element belongs to (a loose device text belongs to the placement it names).
pub fn placement_at(sheet: &Sheet, id: ElementId) -> Option<PlacementId> {
    sheet.group_of(id).and_then(|g| g.placement).or_else(|| sheet.dev_texts().find(|t| t.id == id).and_then(|t| t.placement))
}

/// The field of a device text, in a group or loose.
fn field_at(sheet: &Sheet, id: ElementId) -> Option<&Field> {
    sheet.dev_texts().find(|t| t.id == id).map(|t| &t.field)
}

/// Is the element a reference the user would click: a slot of the contact mirror, a place text, a break?
pub fn is_link(sheet: &Sheet, id: ElementId) -> bool {
    match field_at(sheet, id) {
        Some(f) => matches!(f, Field::Source | Field::Location),
        None => sheet.group_of(id).is_some_and(|g| g.symbol == id && g.class == Class::Break),
    }
}

/// The place text (`/12.3`) of an element: its own text, or that of the device it belongs to.
pub fn place_text(sheet: &Sheet, id: ElementId) -> Option<String> {
    let is_place = |t: &str| t.trim().starts_with('/');
    if matches!(field_at(sheet, id), Some(Field::Source | Field::Location)) {
        return text_of(sheet, id).filter(|t| is_place(t)).map(String::from);
    }
    sheet.group_of(id)?.texts.iter().filter(|t| t.field == Field::Location).map(|t| t.text.as_str()).find(|t| is_place(t)).map(String::from)
}

/// Page and column a place text like `/12.3` names (`/12` is column 1); `pages` are the numbers of the pages there are.
pub fn place_of_text(text: &str, pages: &[i64]) -> Option<(i64, i64)> {
    let t = text.trim().strip_prefix('/')?;
    let (p, c) = t.split_once('.').unwrap_or((t, "1"));
    let page: i64 = p.trim().parse().ok()?;
    let col: i64 = c.trim().chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(1);
    pages.contains(&page).then_some((page, col))
}

/// Plain name of what a placement is, for labels.
fn role_word(p: &PlacementInfo) -> &'static str {
    match (p.class, p.role) {
        (Class::Break, _) => "Verweis",
        (Class::Coil, _) => "Spule",
        (Class::Switch | Class::Protection, Role::Part | Role::LinkedPart) => "Kontakt",
        (Class::Terminal, _) => "Klemme",
        (Class::Cable, _) => "Kabel",
        _ => "Symbol",
    }
}

/// `Kontakt -K1 (13) /12.3` for placement `p` as seen from a sheet; empty when there is no such placement.
pub fn label(devs: &Devices, p: PlacementId, rules: &LabelRules) -> String {
    let Some(info) = devs.placement(p) else { return String::new() };
    let mut role = role_word(info).to_string();
    if matches!(role.as_str(), "Verweis" | "Symbol") && !info.name.trim().is_empty() {
        role = info.name.trim().to_string();
    }
    let tag = devs.tagged_of(p).map(|d| shown_tag(d, info.page, rules)).unwrap_or_default();
    let mut s = role;
    if !tag.is_empty() {
        s.push(' ');
        s.push_str(&tag);
    }
    if let Some(pin) = info.pins.first().filter(|a| !a.trim().is_empty()) {
        s.push_str(&format!(" ({})", pin.trim()));
    }
    if !info.location.trim().is_empty() {
        s.push_str(&format!(" /{}", info.location.trim()));
    }
    s
}

/// The tag of a device or cable as a sheet shows it: plant and place only where they differ from the sheet's.
pub fn shown_tag(d: crate::Tagged, page: i64, rules: &LabelRules) -> String {
    let (plant, place) = (rules.head)(page);
    let (tag, d_plant, d_place) = (d.tag(), d.plant(), d.place());
    let mut parts = Vec::new();
    if !d_plant.is_empty() && d_plant != plant {
        parts.push(format!("={d_plant}"));
    }
    if !d_place.is_empty() && (d_place != place || tag.is_empty()) {
        parts.push(format!("+{d_place}"));
    }
    if !tag.is_empty() {
        parts.push((rules.tag_text)(tag));
    }
    parts.join("")
}

/// Where the element `id` of `sheet` leads to. A click on a slot of the contact mirror gives only the contact in that
/// slot; any other element of a device gives its main symbol (a contact its coil), the contacts in its slots and the
/// parts that name it as their main symbol.
pub fn targets(devs: &Devices, sheet: &Sheet, id: ElementId, rules: &LabelRules) -> Vec<LinkTarget> {
    let Some(sym) = placement_at(sheet, id) else { return vec![] };
    let Some(info) = devs.placement(sym) else { return vec![] };
    let target = |p: PlacementId| devs.placement(p).filter(|i| i.page != 0).map(|i| LinkTarget { label: label(devs, p, rules), page: i.page, placement: p });
    if field_at(sheet, id) == Some(&Field::Source) && !info.slots.is_empty() {
        // the n-th text of the mirror stands for the n-th slot
        let n = sheet.group_of(id).map(|g| g.texts.iter().filter(|t| t.field == Field::Source).take_while(|t| t.id != id).count()).unwrap_or(0);
        return info.slots.get(n).and_then(|s| s.1).and_then(target).into_iter().collect();
    }
    let mut out: Vec<LinkTarget> = Vec::new();
    let found = info.master.into_iter().chain(info.slots.iter().filter_map(|s| s.1)).chain(devs.parts_of(sym).map(|p| p.id));
    for t in found.filter(|p| *p != sym).filter_map(target) {
        if !out.iter().any(|o| o.placement == t.placement) {
            out.push(t);
        }
    }
    out
}
