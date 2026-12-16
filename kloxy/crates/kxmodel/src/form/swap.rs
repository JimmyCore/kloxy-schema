//! What drawing a sheet on another form does to it, before it is done: what would lie outside the new drawing area,
//! which devices come to lie in another path, and how many marks on other sheets show their place and follow.

use super::layout::{in_drawing_area, Form};
use crate::{Devices, ElementId, PageHeader, Sheet};

/// A device whose path changes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PathChange {
    pub symbol: ElementId,
    pub tag: String,
    /// sheet and path as printed (`102.3`)
    pub from: String,
    pub to: String,
}

/// What the new form does to one sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SwapEffect {
    pub page: i64,
    /// elements that would lie outside the drawing area of the new form
    pub outside: Vec<ElementId>,
    pub moved: Vec<PathChange>,
    /// marks on other sheets (cross references, contact mirrors, break points) that show the place of a moved device
    pub references: usize,
}

/// The header the sheet gets on the form with header `form`: paper, frame and paths of the form, the zero point of the
/// sheet.
pub fn header_on(sheet: &PageHeader, form: &PageHeader) -> PageHeader {
    PageHeader { number: sheet.number.clone(), zero: sheet.zero, grid: sheet.grid, ..form.clone() }
}

/// What drawing sheet `page` (model `sheet`) on the form whose own sheet is `form_sheet` and whose layout is `form` does.
pub fn effect(page: i64, sheet: &Sheet, devices: &Devices, form_sheet: &Sheet, form: &Form) -> SwapEffect {
    let new = header_on(&sheet.header, &form_sheet.header);
    let at = |h: &PageHeader, x: f64| format!("{page}.{}", h.path_at(x));
    let point = |p: crate::P| [p[0], p[1], p[0], p[1]];
    let mut outside: Vec<ElementId> = Vec::new();
    for d in &sheet.devices {
        let r = d.bbox.unwrap_or_else(|| point(d.at));
        if !in_drawing_area(form, r) {
            outside.push(d.symbol);
        }
    }
    for w in &sheet.wires {
        if !in_drawing_area(form, point(w.a)) || !in_drawing_area(form, point(w.b)) {
            outside.push(w.id);
        }
    }
    for t in &sheet.texts {
        if !in_drawing_area(form, point(t.at)) {
            outside.push(t.id);
        }
    }
    for s in &sheet.shapes {
        if s.bbox.is_some_and(|r| !in_drawing_area(form, r)) {
            outside.push(s.id);
        }
    }
    let mut moved = Vec::new();
    let mut placements = Vec::new();
    for d in &sheet.devices {
        let (from, to) = (at(&sheet.header, d.at[0]), at(&new, d.at[0]));
        if from != to {
            moved.push(PathChange { symbol: d.symbol, tag: d.tag(), from, to });
            placements.extend(d.placement);
        }
    }
    let references = devices
        .placements()
        .iter()
        .filter(|p| p.page != page)
        .filter(|p| p.master.is_some_and(|m| placements.contains(&m)) || placements.iter().any(|m| devices.placement(*m).and_then(|m| m.master) == Some(p.id)))
        .count();
    SwapEffect { page, outside, moved, references }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::layout::Form;
    use crate::{Placement, Sheet};

    fn header(paths: [f64; 4]) -> PageHeader {
        PageHeader { number: "5".into(), format: "A3".into(), paper: [0.0, 0.0, 1680.0, 1188.0], frame: [40.0, 40.0, 1600.0, 1108.0], paths, zero: [40.0, 94.0], grid: 10.0 }
    }

    fn device(id: u32, x: f64) -> Placement {
        Placement {
            id: ElementId::from_u32(id),
            members: vec![ElementId::from_u32(id)],
            symbol: ElementId::from_u32(id),
            symbol_name: String::new(),
            scale: 100,
            article: String::new(),
            class: crate::Class::Other,
            role: crate::Role::Main,
            family: Default::default(),
            at: [x, 500.0],
            bbox: Some([x - 5.0, 495.0, x + 5.0, 505.0]),
            frame: None,
            placement: None,
            master: None,
            pins: vec![],
            texts: vec![],
        }
    }

    #[test]
    fn a_device_whose_path_number_changes_is_listed_and_one_off_the_new_drawing_area_too() {
        let sheet = Sheet { header: header([-160.0, 94.0, 200.0, 200.0]), devices: vec![device(1, 150.0), device(2, 1500.0)], ..Sheet::default() };
        let form_sheet = Sheet { header: header([40.0, 94.0, 160.0, 160.0]), ..Sheet::default() };
        let mut form = Form::of("Zehn", &form_sheet);
        form.drawing_area = [60.0, 200.0, 1400.0, 1100.0];
        let e = effect(5, &sheet, &Devices::default(), &form_sheet, &form);
        assert_eq!(e.moved.iter().map(|m| (m.from.as_str(), m.to.as_str())).collect::<Vec<_>>(), vec![("5.1", "5.0"), ("5.8", "5.9")]);
        assert_eq!(e.outside, vec![ElementId::from_u32(2)], "the device at 1500 lies right of the new drawing area");
        assert_eq!(e.references, 0);
    }
}
