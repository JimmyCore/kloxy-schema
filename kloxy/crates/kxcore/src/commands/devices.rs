//! Commands on the device behind the selection, as the register knows it.

use super::inspect::selected_device;
use super::{done, failed, CommandOut};
use crate::base::args::{bare, get, parse_args};
use crate::workspace::Workspace;
use kxcatalog::repository::{Articles, DeviceTypes};
use kxcatalog::DeviceType;
use kxmodel::edit::EditError;
use kxmodel::{DeviceId, Devices, ElementId, PlacementId};
use kxsdk::api::devices::link_candidates;

/// The device of the selected symbol; further terminals of a strip and contacts give the device of their main symbol.
pub(crate) fn selected_register_device(w: &Workspace) -> Option<(DeviceId, String)> {
    let (page, _, _, tag_text, _) = selected_device(w)?;
    let sym = w.doc.model(page)?.device_of(tag_text)?.placement?;
    let devs = w.doc.book()?.devices();
    let d = devs.device_of(sym)?;
    Some((d.id, d.tag.clone()))
}

/// `dev.foreign`: the selected device is supplied by others (`an`) or not (`aus`); without an argument it toggles.
pub(super) fn set_foreign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((dev, tag)) = selected_register_device(w) else { return failed(w, "Kein Gerät mit Kennzeichen gewählt.") };
    let mut attrs = w.doc.device_attrs(dev);
    let now = attrs.foreign;
    let on = match arg.map(str::trim).unwrap_or("") {
        "" => !now,
        "an" | "ja" | "1" => true,
        "aus" | "nein" | "0" => false,
        other => return failed(w, format!("„{other}“ verstehe ich nicht: an oder aus.")),
    };
    let label = if tag.is_empty() { "Das Gerät".to_string() } else { format!("-{}", tag.trim_start_matches('-')) };
    if on == now {
        return done(w, format!("{label} ist {} Fremdlieferung.", if on { "schon" } else { "keine" }), vec![]);
    }
    attrs.foreign = on;
    if let Err(e) = store_attrs(w, dev, &attrs) {
        return failed(w, e);
    }
    done(w, if on { format!("{label} ist Fremdlieferung: geprüft wird nur, was gezeichnet ist; nicht in der Stückliste.") } else { format!("{label} ist wieder eigene Lieferung.") }, vec![])
}

/// Stores the attributes of a device as one undo step.
fn store_attrs(w: &mut Workspace, dev: DeviceId, attrs: &kxmodel::DeviceAttrs) -> Result<(), String> {
    let page = w.view.sel_page();
    w.doc.set_device_attrs(page, dev, attrs).map_err(|e| e.to_string())?;
    Ok(())
}

/// The device type of a device (company catalog first, then the PLC module data) and the options chosen for it.
pub(crate) fn type_and_options(w: &Workspace, devs: &Devices, dev: DeviceId) -> (Option<DeviceType>, Vec<String>) {
    let ty = match kxsdk::api::devices::article_of(devs, dev) {
        Some(_) => kxsdk::api::devices::type_of(devs, dev, kxcatalog::store::device_types(&crate::base::settings::catalog_dir()).device_types(), |a| crate::plant::plc::plc_catalog().get(a).cloned()),
        None => None,
    };
    (ty, w.doc.device_attrs(dev).options)
}

/// What the wiring rules know of each device beyond the sheets: its type with the chosen options (company catalog
/// first, then the PLC module data) and the power of its article.
pub(crate) fn facts_of(kp: Option<&kxsdk::api::project::sidecar::KProject>, devs: &Devices) -> kxsdk::api::rules::wiring::FactsOf {
    let root = crate::base::settings::catalog_dir();
    let cat = kxcatalog::store::company(&root);
    let plc = crate::plant::plc::plc_catalog();
    devs.devices()
        .iter()
        .filter_map(|d| {
            let article = kxsdk::api::devices::article_of(devs, d.id)?;
            let ty = kxsdk::api::devices::type_of(devs, d.id, cat.device_types(), |a| plc.get(a).cloned());
            let va = cat.products().iter().find(|p| p.typ.trim().eq_ignore_ascii_case(article)).and_then(|p| p.connection.as_ref()).and_then(|c| c.va);
            let chosen = kp.map(|k| k.options_of(d.id).to_vec()).unwrap_or_default();
            // add-ons bring their connections as chosen options
            let addons: Vec<kxcatalog::DeviceType> = kp.map(|k| k.addons_of(d.id).into_iter().filter_map(|id| cat.device_type(id).cloned()).collect()).unwrap_or_default();
            let (ty, chosen) = match ty {
                Some(t) if !addons.is_empty() => {
                    let (t, chosen) = kxsdk::api::devices::mounting::with_addons(&t, &chosen, &addons);
                    (Some(t), chosen)
                }
                ty => (ty, chosen),
            };
            (ty.is_some() || va.is_some()).then_some((d.id, kxsdk::api::rules::wiring::DeviceFacts { ty, chosen, va }))
        })
        .collect()
}

/// `dev.option`: chooses an option of the selected device's type (`stoermeldung`), takes it away (`stoermeldung aus`)
/// or toggles it (key alone). Choosing one option of a choice takes the others away.
pub(super) fn set_option(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((dev, tag)) = selected_register_device(w) else { return failed(w, "Kein Gerät mit Kennzeichen gewählt.") };
    if !w.doc.has_project() {
        return failed(w, "Das gibt es nur in einem Schema, nicht im Einzelblatt.");
    }
    let mut words = arg.unwrap_or("").split_whitespace();
    let key = words.next().unwrap_or("").to_string();
    let mode = words.next().unwrap_or("");
    let label = shown(&tag);
    let devs = w.doc.book().map(|b| b.devices()).unwrap_or_default();
    let (ty, chosen) = type_and_options(w, &devs, dev);
    let Some(ty) = ty else { return failed(w, format!("{label} hat keinen Gerätetyp: zuerst den Artikel setzen.")) };
    let Some(o) = ty.option(&key) else {
        let all: Vec<&str> = ty.options.iter().map(|o| o.key.as_str()).collect();
        let offer = if all.is_empty() { "keine".to_string() } else { all.join(", ") };
        return failed(w, format!("{} kennt die Option „{key}“ nicht. Optionen: {offer}.", ty.typ));
    };
    let now = chosen.iter().any(|k| k.eq_ignore_ascii_case(&o.key));
    let on = match mode {
        "" => !now,
        "an" | "ja" | "1" => true,
        "aus" | "nein" | "0" => false,
        other => return failed(w, format!("„{other}“ verstehe ich nicht: an oder aus.")),
    };
    if on == now {
        return done(w, format!("{label}: {} ist {}gewählt.", o.label, if on { "schon " } else { "nicht " }), vec![]);
    }
    let others: Vec<String> = ty.options.iter().filter(|x| !o.choice.is_empty() && x.choice == o.choice && x.key != o.key).map(|x| x.key.clone()).collect();
    let (key, what) = (o.key.clone(), format!("{} ({})", o.label, o.connections.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")));
    let mut attrs = w.doc.device_attrs(dev);
    attrs.set_option(&key, on, &others);
    if let Err(e) = store_attrs(w, dev, &attrs) {
        return failed(w, e);
    }
    done(w, if on { format!("{label}: Option {what} gewählt.") } else { format!("{label}: Option {what} abgewählt.") }, vec![])
}

/// The add-ons mounted on a device, as types of the company catalog; add-ons whose type is gone are left out.
pub(crate) fn addons_of(w: &Workspace, dev: DeviceId, types: &[DeviceType]) -> Vec<DeviceType> {
    w.doc.device_attrs(dev).addons.into_iter().filter_map(|id| types.iter().find(|t| t.meta.id == id).cloned()).collect()
}

/// The type of a device with its options and add-ons: the add-ons' connections count as connections of the device.
pub(crate) fn effective_type(w: &Workspace, devs: &Devices, dev: DeviceId) -> (Option<DeviceType>, Vec<String>) {
    let (ty, chosen) = type_and_options(w, devs, dev);
    let Some(ty) = ty else { return (None, chosen) };
    let addons = addons_of(w, dev, kxcatalog::store::device_types(&crate::base::settings::catalog_dir()).device_types());
    let (ty, chosen) = kxsdk::api::devices::mounting::with_addons(&ty, &chosen, &addons);
    (Some(ty), chosen)
}

/// `dev.addon`: mounts an add-on of the company catalog on the selected device (`HN11`), or takes the last one of
/// that type away (`HN11 weg`). Refused when it does not fit the device or its place is full.
pub(super) fn set_addon(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((dev, tag)) = selected_register_device(w) else { return failed(w, "Kein Gerät mit Kennzeichen gewählt.") };
    if !w.doc.has_project() {
        return failed(w, "Das gibt es nur in einem Schema, nicht im Einzelblatt.");
    }
    let text = arg.unwrap_or("").trim();
    let (typ, remove) = match text.rsplit_once(char::is_whitespace) {
        Some((t, "weg" | "aus" | "entfernen")) => (t.trim(), true),
        _ => (text, false),
    };
    let label = shown(&tag);
    if typ.is_empty() {
        return failed(w, "Welches Anbauteil? Typ angeben, z. B. HN11.");
    }
    let types = kxcatalog::store::device_types(&crate::base::settings::catalog_dir());
    let Some(addon) = types.device_type(typ).or_else(|| types.device_type_for("", typ)).cloned() else {
        return failed(w, format!("Einen Gerätetyp „{typ}“ gibt es im Firmenkatalog nicht."));
    };
    let mounted = addons_of(w, dev, types.device_types());
    let mut attrs = w.doc.device_attrs(dev);
    if remove {
        let Some(i) = attrs.addons.iter().rposition(|a| *a == addon.meta.id) else {
            return failed(w, format!("{label} hat kein Anbauteil {}.", addon.typ));
        };
        attrs.addons.remove(i);
        if let Err(e) = store_attrs(w, dev, &attrs) {
            return failed(w, e);
        }
        return done(w, format!("{label}: Anbau {} entfernt.", addon.typ), vec![]);
    }
    let devs = w.doc.book().map(|b| b.devices()).unwrap_or_default();
    let Some(carrier) = type_and_options(w, &devs, dev).0 else { return failed(w, format!("{label} hat keinen Gerätetyp: zuerst den Artikel setzen.")) };
    if let Err(why) = kxsdk::api::devices::mounting::can_mount(&carrier, &addon, &mounted.iter().collect::<Vec<_>>()) {
        return failed(w, format!("{label}: {why}"));
    }
    attrs.addons.push(addon.meta.id.clone());
    if let Err(e) = store_attrs(w, dev, &attrs) {
        return failed(w, e);
    }
    let conns: Vec<&str> = addon.connections.iter().map(|c| c.name.as_str()).collect();
    done(w, format!("{label}: Anbau {} gesetzt ({}).", addon.typ, conns.join(", ")), vec![])
}

/// `dev.seat`: plugs the selected device into a slot of a carrier (`-A1 3` or `geraet=-A1;platz=3`), or takes it out
/// (`weg`). What does not fit is a finding of the device check, and said right away.
pub(super) fn set_seat(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((card, tag)) = selected_register_device(w) else { return failed(w, "Kein Gerät mit Kennzeichen gewählt.") };
    if !w.doc.has_project() {
        return failed(w, "Das gibt es nur in einem Schema, nicht im Einzelblatt.");
    }
    let label = shown(&tag);
    let text = arg.unwrap_or("").trim();
    let at = if matches!(text, "weg" | "aus" | "entfernen") {
        None
    } else {
        let args = parse_args(Some(text));
        let mut words = text.split_whitespace().filter(|x| !x.contains('='));
        let carrier = get(&args, &["geraet", "gerät", "traeger", "träger"]).map(str::to_string).or_else(|| words.next().map(str::to_string)).unwrap_or_default();
        let slot = get(&args, &["platz", "steckplatz"]).map(str::to_string).or_else(|| words.next().map(str::to_string)).unwrap_or_default();
        if carrier.trim().is_empty() || slot.trim().is_empty() {
            return failed(w, "Träger und Steckplatz angeben, z. B. -A1 3.");
        }
        let Some(c) = device_by_tag(w, &carrier) else { return failed(w, format!("Ein Gerät {} gibt es nicht.", shown(&carrier))) };
        if c == card {
            return failed(w, format!("{label} kann nicht in sich selbst stecken."));
        }
        Some((c, slot))
    };
    let mut attrs = w.doc.device_attrs(card);
    if !attrs.set_seat(at.as_ref().map(|(c, s)| (*c, s.as_str()))) {
        return done(w, format!("{label} steckt schon so."), vec![]);
    }
    if let Err(e) = store_attrs(w, card, &attrs) {
        return failed(w, e);
    }
    let Some((carrier, slot)) = at else { return done(w, format!("{label} steckt in keinem Steckplatz mehr."), vec![]) };
    let devs = w.doc.book().map(|b| b.devices()).unwrap_or_default();
    let carrier_tag = devs.device(carrier).map(|d| shown(&d.tag)).unwrap_or_default();
    let problems: Vec<String> = seat_findings(&w.doc.seats(), &devs).into_iter().filter(|f| f.devices.contains(&card)).map(|f| f.text).collect();
    let mut msg = format!("{label} steckt in Steckplatz {slot} von {carrier_tag}.");
    if !problems.is_empty() {
        msg = format!("{msg} Achtung: {}", problems.join(" "));
    }
    done(w, msg, vec![])
}

/// The slot findings of the project: cards in slots that do not take them, doubly used slots, buses carrying more
/// than their carrier supplies.
pub(crate) fn seat_findings(seats: &[kxsdk::api::project::sidecar::Seat], devs: &Devices) -> Vec<kxsdk::api::devices::mounting::SeatFinding> {
    if seats.is_empty() {
        return vec![];
    }
    let catalog = kxcatalog::store::device_types(&crate::base::settings::catalog_dir());
    let plc = crate::plant::plc::plc_catalog();
    let mut types = std::collections::HashMap::new();
    for d in seats.iter().flat_map(|s| [s.card, s.carrier]) {
        if let Some(t) = kxsdk::api::devices::type_of(devs, d, catalog.device_types(), |a| plc.get(a).cloned()) {
            types.insert(d, t);
        }
    }
    kxsdk::api::devices::mounting::check_seats(seats, &types, |d| devs.device(d).map(|x| shown(&x.tag)).unwrap_or_default())
}

/// The selected symbols that can be views of a device, with their placement.
fn selected_views(w: &Workspace) -> Vec<(ElementId, PlacementId)> {
    let page = w.view.sel_page();
    let Some(m) = w.doc.model(page) else { return vec![] };
    let mut out: Vec<(ElementId, PlacementId)> = Vec::new();
    for d in w.sel_ids().into_iter().filter_map(|i| m.device_of(i)) {
        if let Some(p) = d.placement.filter(|p| !out.iter().any(|x| x.1 == *p)) {
            out.push((d.symbol, p));
        }
    }
    out
}

/// The device of a typed tag (`-X1`, `X1`).
fn device_by_tag(w: &Workspace, tag: &str) -> Option<DeviceId> {
    let t = tag.trim().rsplit('-').next().unwrap_or_default();
    w.doc.book()?.devices().by_tag(t).map(|d| d.id)
}

/// The device or cable with this tag.
fn tagged_by_tag(w: &Workspace, tag: &str) -> Option<kxmodel::TagId> {
    let t = tag.trim().rsplit('-').next().unwrap_or_default();
    w.doc.book()?.devices().tagged_by_tag(t).map(|d| d.id())
}

fn shown(tag: &str) -> String {
    format!("-{}", tag.trim().trim_start_matches('-'))
}

/// `dev.link`: links the selected symbols to the device or cable with the tag in `geraet=` (or bare); without one each
/// to its likeliest (`kxsdk::api::devices::link_candidates`). One undo step.
pub(super) fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let views = selected_views(w);
    if views.is_empty() {
        return failed(w, "Erst die Symbole wählen, die zu einem Gerät gehören sollen.");
    }
    let target = match get(&args, &["geraet", "gerät"]).or_else(|| bare(&args)).filter(|t| !t.trim().is_empty()) {
        Some(t) => match tagged_by_tag(w, t) {
            Some(d) => Some(d),
            None => return failed(w, format!("Ein Gerät oder Kabel {} gibt es nicht.", shown(t))),
        },
        None => None,
    };
    let page = w.view.sel_page();
    let Some(devs) = w.doc.book().map(|b| b.devices()) else { return failed(w, "Kein Schema geöffnet.") };
    let edited = w.doc.edit(page, |s| {
        let (mut tags, mut error) = (Vec::new(), None);
        for (el, p) in views {
            let Some(dev) = target.or_else(|| link_candidates(&devs, p).first().copied()) else { continue };
            match kxsdk::api::devices::link(s, page, el, dev) {
                Ok(()) => tags.push(devs.tagged_by_id(dev).map(|d| shown(d.tag())).unwrap_or_default()),
                Err(e) => error = Some(e.to_string()),
            }
        }
        if tags.is_empty() {
            return Err(EditError::Refused(error.unwrap_or_else(|| "Kein passendes Gerät oder Kabel gefunden.".into())));
        }
        Ok((tags, error))
    });
    let (tags, error) = match edited {
        Ok(e) => e.value,
        Err(e) => return failed(w, e.to_string()),
    };
    let linked = tags.len();
    let mut names: Vec<String> = Vec::new();
    for t in tags {
        if !names.contains(&t) {
            names.push(t);
        }
    }
    let more = error.map(|e| format!(" Nicht verknüpft: {e}")).unwrap_or_default();
    done(w, format!("{linked} Symbol(e) mit {} verknüpft.{more}", names.join(", ")), vec![page])
}

/// `dev.frame`: a dashed frame around the selected symbols of one device with its tag once at the corner. One undo
/// step; the new frame and name are selected.
pub(super) fn frame(w: &mut Workspace) -> CommandOut {
    let views = selected_views(w);
    let Some(devs) = w.doc.book().map(|b| b.devices()) else { return failed(w, "Kein Schema geöffnet.") };
    let mut device = None;
    for (_, p) in &views {
        match (devs.device_of(*p).map(|d| d.id), device) {
            (None, _) => return failed(w, "Ein gewähltes Symbol gehört zu keinem Gerät: erst verknüpfen."),
            (Some(d), Some(e)) if d != e => return failed(w, "Die gewählten Symbole gehören zu verschiedenen Geräten."),
            (d, _) => device = d,
        }
    }
    let Some(dev) = device else { return failed(w, "Erst die Symbole eines Geräts wählen.") };
    let tag = devs.device(dev).map(|d| shown(&d.tag)).unwrap_or_default();
    let page = w.view.sel_page();
    let ids: Vec<ElementId> = views.iter().map(|v| v.0).collect();
    match w.doc.edit(page, |s| kxsdk::api::devices::frame(s, page, &ids, dev)) {
        Ok(edited) => {
            w.select_ids(page, edited.value);
            done(w, format!("{tag} umrahmt."), vec![page])
        }
        Err(e) => failed(w, e.to_string()),
    }
}

/// `dev.view`: places views of the selected device (or `geraet=`), one device terminal per click, named in order by
/// `anschluss=` (several separated by spaces or commas); the tool ends after the last.
pub(super) fn add_view(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let dev = match get(&args, &["geraet", "gerät"]).filter(|t| !t.trim().is_empty()) {
        Some(t) => device_by_tag(w, t).map(|d| (d, shown(t))),
        None => selected_register_device(w).map(|(d, t)| (d, shown(&t))),
    };
    let Some((dev, tag)) = dev else { return failed(w, "Erst ein Gerät wählen (oder geraet=-K1 angeben).") };
    let pins: Vec<String> =
        get(&args, &["anschluss", "anschlüsse", "anschluesse"]).or_else(|| bare(&args)).unwrap_or_default().split([' ', ',', ';']).map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect();
    if let Err(e) = w.start_place(kxsdk::api::library::electrical::DEVICE_TERMINAL) {
        return failed(w, e);
    }
    let first = pins.first().cloned();
    w.tool.set_place_view(dev, pins);
    let what = first.map(|p| format!("Anschluss {p}")).unwrap_or_else(|| "einen Anschluss".into());
    done(w, format!("{tag}: {what} setzen, Klick ins Blatt (Esc beendet)."), vec![])
}

/// After placing: a symbol wanted as a view of a device gets the pin name and the link. Gives a note for the message.
pub(crate) fn view_placed(w: &mut Workspace, page: i64, new: &[ElementId]) -> Option<String> {
    let (dev, pin, last) = w.tool.take_place_view()?;
    if last {
        w.tool.finish_place();
    }
    let symbol = w.doc.model(page)?.device_of(*new.first()?)?.symbol;
    // part of the step that placed the symbol
    if let Err(e) = w.doc.edit_joined(page, true, |s| kxsdk::api::devices::make_view(s, page, symbol, dev, pin.as_deref())) {
        return Some(e.to_string());
    }
    let tag = w.doc.book()?.devices().device(dev).map(|d| shown(&d.tag)).unwrap_or_default();
    Some(match pin {
        Some(p) => format!("Anschluss {p} von {tag}"),
        None => format!("Ansicht von {tag}"),
    })
}
