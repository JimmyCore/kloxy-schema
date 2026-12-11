use kxmodel::edit::{Edit, EditError, Figure, Fill, Schematic, Stroke};
use kxmodel::{Class, DeviceId, Devices, ElementId, Field, PlacementId, Role, TagId, Tagged, P};

/// Devices or cables a view can be linked to, the likeliest first: a cable symbol goes to a cable, every other symbol
/// to a device; a further terminal or part goes to one with a main symbol of its class; a contact or other view to
/// any with a tag. Those of the same class, then those on the view's sheet, nearest column first.
pub fn link_candidates(devs: &Devices, view: PlacementId) -> Vec<TagId> {
    let Some(v) = devs.placement(view) else { return vec![] };
    if v.role == Role::Main {
        return vec![];
    }
    let column = |loc: &str| loc.split('.').nth(1).and_then(|c| c.trim().parse::<i64>().ok()).unwrap_or(0);
    let own = devs.tagged_of(view).map(|t| t.id());
    let mut out: Vec<(bool, bool, i64, String, TagId)> = Vec::new();
    for d in devs.tagged().filter(|d| !d.tag().trim().is_empty() && Some(d.id()) != own && matches!(d, Tagged::Cable(_)) == (v.class == Class::Cable)) {
        let views: Vec<_> = d.placements().iter().filter_map(|p| devs.placement(*p)).collect();
        let main = views.iter().find(|p| p.role == Role::Main);
        if v.role == Role::Part && main.is_none_or(|m| m.class != v.class) {
            continue;
        }
        let coil = matches!(d, Tagged::Device(x) if x.class == Class::Coil);
        let same_class = views.iter().any(|p| p.class == v.class) || (v.class == Class::Switch && coil);
        let here = views.iter().filter(|p| p.page == v.page).map(|p| (column(&p.location) - column(&v.location)).abs()).min();
        out.push((!same_class, here.is_none(), here.unwrap_or(i64::MAX), d.tag().to_string(), d.id()));
    }
    out.sort();
    out.into_iter().map(|x| x.4).collect()
}

/// Makes the symbol `view` on `page` (any of its parts) a view of the device or cable `to`.
pub fn link<S: Schematic + ?Sized>(s: &mut S, page: i64, view: ElementId, to: TagId) -> Result<(), EditError> {
    crate::ops::apply(s, page, |sheet| Edit::Link { sheet, view, to }).map(|_| ())
}

/// The model of sheet `page`, read first.
fn sheet_of<S: Schematic + ?Sized>(s: &mut S, page: i64) -> Result<std::sync::Arc<kxmodel::Sheet>, EditError> {
    let sheet = s.open_sheet(page).ok_or_else(|| EditError::Refused(format!("Blatt {page} ist nicht geladen.")))?;
    s.sheet(sheet).ok_or(EditError::NoSheet(sheet))
}

/// Makes the placed symbol `view` a view of `device`, its connection named `pin` if given.
pub fn make_view<S: Schematic + ?Sized>(s: &mut S, page: i64, view: ElementId, device: DeviceId, pin: Option<&str>) -> Result<(), EditError> {
    if let Some(name) = pin {
        let m = sheet_of(s, page)?;
        let t = m.device_of(view).and_then(|d| d.text(&Field::Pin)).map(|t| t.id).ok_or(EditError::WrongElement(view, "ein Symbol ohne Anschlussnamen"))?;
        crate::ops::apply(s, page, |sheet| Edit::SetPinName { sheet, pin: t, name: name.to_string() })?;
    }
    link(s, page, view, TagId::Device(device))
}

/// Space between the views and the dashed frame around them, in pt.
const FRAME_MARGIN: f64 = 8.0;

/// Draws a dashed frame around the symbols `views` on `page` and names `device` once above its upper left corner, with a
/// device name linked to it (so a rename follows). Gives the new elements: the frame, then the name.
pub fn frame<S: Schematic + ?Sized>(s: &mut S, page: i64, views: &[ElementId], device: DeviceId) -> Result<Vec<ElementId>, EditError> {
    let m = sheet_of(s, page)?;
    let mut area: Option<[f64; 4]> = None;
    for v in views {
        let e = m.extent(*v).ok_or(EditError::WrongElement(*v, "ein Element auf dem Blatt"))?;
        area = Some(area.map_or(e, |a| [a[0].min(e[0]), a[1].min(e[1]), a[2].max(e[2]), a[3].max(e[3])]));
    }
    let a = area.ok_or_else(|| EditError::Refused("Keine Symbole zum Umrahmen.".into()))?;
    let (x0, y0, x1, y1) = (a[0] - FRAME_MARGIN, a[1] - FRAME_MARGIN, a[2] + FRAME_MARGIN, a[3] + FRAME_MARGIN);
    let stroke = Stroke { width: 0.5, dash: vec![6.0, 3.0], ..Default::default() };
    let mut new = crate::ops::apply(s, page, |sheet| Edit::AddShape { sheet, figure: Figure::Rect { a: [x0, y0], b: [x1, y1] }, stroke, fill: Fill::None })?.new;
    let placed = crate::ops::place(s, page, &crate::library::electrical::device_name(), [x0, y1], None)?;
    let name = placed.first().and_then(|i| sheet_of(s, page).ok()?.device_of(*i).map(|d| d.symbol)).ok_or_else(|| EditError::Refused("Der Gerätename liess sich nicht setzen.".into()))?;
    link(s, page, name, TagId::Device(device))?;
    new.extend(placed);
    Ok(new)
}

/// Shows connection `pin` of `device` at `at` as a device terminal. Gives the new symbol.
pub fn add_terminal<S: Schematic + ?Sized>(s: &mut S, page: i64, at: P, device: DeviceId, pin: Option<&str>) -> Result<ElementId, EditError> {
    let new = crate::ops::place(s, page, &crate::library::electrical::device_terminal(), at, None)?;
    let view = new.first().and_then(|i| sheet_of(s, page).ok()?.device_of(*i).map(|d| d.symbol)).ok_or_else(|| EditError::Refused("Die Geräteklemme liess sich nicht setzen.".into()))?;
    make_view(s, page, view, device, pin)?;
    Ok(view)
}
