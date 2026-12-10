use kxewf::session::Session;
use kxmodel::edit::{Edit, EditError};
use kxmodel::{Class, DeviceId, Devices, ElementId, Field, PlacementId, Role, P};

/// Devices a view can be linked to, the likeliest first: a further terminal or part goes to a device with a main
/// symbol of its class; a contact or other view to any device with a tag. Devices of the same class, then those on
/// the view's sheet, nearest column first.
pub fn link_candidates(devs: &Devices, view: PlacementId) -> Vec<DeviceId> {
    let Some(v) = devs.placement(view) else { return vec![] };
    if v.role == Role::Main {
        return vec![];
    }
    let column = |loc: &str| loc.split('.').nth(1).and_then(|c| c.trim().parse::<i64>().ok()).unwrap_or(0);
    let mut out: Vec<(bool, bool, i64, String, DeviceId)> = Vec::new();
    for d in devs.devices().iter().filter(|d| !d.tag.trim().is_empty() && Some(d.id) != v.device) {
        let views: Vec<_> = d.placements.iter().filter_map(|p| devs.placement(*p)).collect();
        let main = views.iter().find(|p| p.role == Role::Main);
        if v.role == Role::Part && main.is_none_or(|m| m.class != v.class) {
            continue;
        }
        let same_class = views.iter().any(|p| p.class == v.class) || (v.class == Class::Switch && d.class == Class::Coil);
        let here = views.iter().filter(|p| p.page == v.page).map(|p| (column(&p.location) - column(&v.location)).abs()).min();
        out.push((!same_class, here.is_none(), here.unwrap_or(i64::MAX), d.tag.clone(), d.id));
    }
    out.sort();
    out.into_iter().map(|x| x.4).collect()
}

/// Makes the symbol `view` on `page` (any of its parts) a view of `device`.
pub fn link(s: &mut Session, page: i64, view: ElementId, device: DeviceId) -> Result<(), EditError> {
    crate::ops::apply(s, page, |sheet| Edit::Link { sheet, view, device }).map(|_| ())
}

/// Makes the placed symbol `view` a view of `device`, its connection named `pin` if given.
pub fn make_view(s: &mut Session, page: i64, view: ElementId, device: DeviceId, pin: Option<&str>) -> Result<(), EditError> {
    if let Some(name) = pin {
        let m = s.model(page).ok_or_else(|| EditError::Refused(format!("Blatt {page} ist nicht geladen.")))?;
        let t = m.device_of(view).and_then(|d| d.text(&Field::Pin)).map(|t| t.id).ok_or(EditError::WrongElement(view, "ein Symbol ohne Anschlussnamen"))?;
        crate::ops::apply(s, page, |sheet| Edit::SetPinName { sheet, pin: t, name: name.to_string() })?;
    }
    link(s, page, view, device)
}

/// Shows connection `pin` of `device` at `at` as a device terminal. Gives the new symbol.
pub fn add_terminal(s: &mut Session, page: i64, at: P, device: DeviceId, pin: Option<&str>) -> Result<ElementId, EditError> {
    let new = crate::ops::place(s, page, &crate::library::electrical::device_terminal(), at, None)?;
    let view = new.first().and_then(|i| s.model(page)?.device_of(*i).map(|d| d.symbol)).ok_or_else(|| EditError::Refused("Die Geräteklemme liess sich nicht setzen.".into()))?;
    make_view(s, page, view, device, pin)?;
    Ok(view)
}
