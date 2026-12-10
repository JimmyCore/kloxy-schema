//! Commands on the device behind the selection, as the register knows it.

use super::inspect::selected_device;
use super::{done, failed, CommandOut};
use crate::base::args::{bare, get, parse_args};
use crate::workspace::Workspace;
use kxcatalog::DeviceType;
use kxmodel::{DeviceId, Devices, ElementId, PlacementId};
use kxsdk::devices::link_candidates;

/// The device of the selected symbol; further terminals of a strip and contacts give the device of their main symbol.
pub(crate) fn selected_register_device(w: &Workspace) -> Option<(DeviceId, String)> {
    let (page, _, _, tag_text, _) = selected_device(w)?;
    let s = w.doc.session.as_ref()?;
    let sym = s.model(page)?.device_of(tag_text)?.placement?;
    let devs = s.devices();
    let d = devs.device_of(sym)?;
    Some((d.id, d.tag.clone()))
}

/// `dev.foreign`: the selected device is supplied by others (`an`) or not (`aus`); without an argument it toggles.
pub(super) fn set_foreign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((dev, tag)) = selected_register_device(w) else { return failed(w, "Kein Gerät mit Kennzeichen gewählt.") };
    let Some(now) = w.doc.kp.as_ref().map(|k| k.is_foreign(dev)) else { return failed(w, "Das gibt es nur in Projekten.") };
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
    w.doc.checkpoint();
    w.doc.mark_side();
    if let Some(kp) = w.doc.kp.as_mut() {
        kp.set_foreign(dev, on);
    }
    let _ = crate::plant::io::save_kp(w);
    done(w, if on { format!("{label} ist Fremdlieferung: geprüft wird nur, was gezeichnet ist; nicht in der Stückliste.") } else { format!("{label} ist wieder eigene Lieferung.") }, vec![])
}

/// The device type of a device (company catalog first, then the PLC module data) and the options chosen for it.
pub(crate) fn type_and_options(w: &Workspace, devs: &Devices, dev: DeviceId) -> (Option<DeviceType>, Vec<String>) {
    let ty = match kxsdk::devices::article_of(devs, dev) {
        Some(_) => kxsdk::devices::type_of(devs, dev, &kxcatalog::store::device_types(&crate::base::settings::catalog_dir()), |a| crate::plant::plc::plc_catalog().get(a).cloned()),
        None => None,
    };
    let chosen = w.doc.kp.as_ref().map(|k| k.options_of(dev).to_vec()).unwrap_or_default();
    (ty, chosen)
}

/// What the wiring rules know of each device beyond the sheets: its type with the chosen options (company catalog
/// first, then the PLC module data) and the power of its article.
pub(crate) fn facts_of(kp: Option<&kxsdk::project::sidecar::KProject>, devs: &Devices) -> kxsdk::rules::wiring::FactsOf {
    let root = crate::base::settings::catalog_dir();
    let cat = kxcatalog::Catalog::open(&root);
    let plc = crate::plant::plc::plc_catalog();
    devs.devices()
        .iter()
        .filter_map(|d| {
            let article = kxsdk::devices::article_of(devs, d.id)?;
            let ty = kxsdk::devices::type_of(devs, d.id, &cat.device_types, |a| plc.get(a).cloned());
            let va = cat.products.iter().find(|p| p.typ.trim().eq_ignore_ascii_case(article)).and_then(|p| p.connection.as_ref()).and_then(|c| c.va);
            let chosen = kp.map(|k| k.options_of(d.id).to_vec()).unwrap_or_default();
            (ty.is_some() || va.is_some()).then_some((d.id, kxsdk::rules::wiring::DeviceFacts { ty, chosen, va }))
        })
        .collect()
}

/// `dev.option`: chooses an option of the selected device's type (`stoermeldung`), takes it away (`stoermeldung aus`)
/// or toggles it (key alone). Choosing one option of a choice takes the others away.
pub(super) fn set_option(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((dev, tag)) = selected_register_device(w) else { return failed(w, "Kein Gerät mit Kennzeichen gewählt.") };
    if w.doc.kp.is_none() {
        return failed(w, "Das gibt es nur in Projekten.");
    }
    let mut words = arg.unwrap_or("").split_whitespace();
    let key = words.next().unwrap_or("").to_string();
    let mode = words.next().unwrap_or("");
    let label = shown(&tag);
    let devs = w.doc.session.as_ref().map(|s| s.devices()).unwrap_or_default();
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
    w.doc.checkpoint();
    w.doc.mark_side();
    if let Some(kp) = w.doc.kp.as_mut() {
        kp.set_option(dev, &key, on, &others);
    }
    let _ = crate::plant::io::save_kp(w);
    done(w, if on { format!("{label}: Option {what} gewählt.") } else { format!("{label}: Option {what} abgewählt.") }, vec![])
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
    w.doc.session.as_ref()?.devices().by_tag(t).map(|d| d.id)
}

fn shown(tag: &str) -> String {
    format!("-{}", tag.trim().trim_start_matches('-'))
}

/// `dev.link`: links the selected symbols to the device with the tag in `geraet=` (or bare); without one each to its
/// likeliest device (`kxsdk::devices::link_candidates`). One undo step.
pub(super) fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let views = selected_views(w);
    if views.is_empty() {
        return failed(w, "Erst die Symbole wählen, die zu einem Gerät gehören sollen.");
    }
    let target = match get(&args, &["geraet", "gerät"]).or_else(|| bare(&args)).filter(|t| !t.trim().is_empty()) {
        Some(t) => match device_by_tag(w, t) {
            Some(d) => Some(d),
            None => return failed(w, format!("Ein Gerät {} gibt es nicht.", shown(t))),
        },
        None => None,
    };
    let page = w.view.sel_page();
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("schematic open: exec_arg checks is_open before every command");
    let devs = s.devices();
    let (mut linked, mut tags, mut error) = (0, Vec::new(), None);
    for (el, p) in views {
        let Some(dev) = target.or_else(|| link_candidates(&devs, p).first().copied()) else { continue };
        match kxsdk::devices::link(s, page, el, dev) {
            Ok(()) => {
                linked += 1;
                let t = devs.device(dev).map(|d| shown(&d.tag)).unwrap_or_default();
                if !tags.contains(&t) {
                    tags.push(t);
                }
            }
            Err(e) => error = Some(e.to_string()),
        }
    }
    if linked == 0 {
        w.doc.drop_checkpoint();
        return failed(w, error.unwrap_or_else(|| "Kein passendes Gerät gefunden.".into()));
    }
    w.doc.touch(page);
    let more = error.map(|e| format!(" Nicht verknüpft: {e}")).unwrap_or_default();
    done(w, format!("{linked} Symbol(e) mit {} verknüpft.{more}", tags.join(", ")), vec![page])
}

/// `dev.frame`: a dashed frame around the selected symbols of one device with its tag once at the corner. One undo
/// step; the new frame and name are selected.
pub(super) fn frame(w: &mut Workspace) -> CommandOut {
    let views = selected_views(w);
    let Some(s) = w.doc.session.as_ref() else { return failed(w, "Kein Schema geöffnet.") };
    let devs = s.devices();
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
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("schematic open: checked above");
    match kxsdk::devices::frame(s, page, &ids, dev) {
        Ok(new) => {
            w.doc.touch(page);
            w.select_ids(page, new);
            done(w, format!("{tag} umrahmt."), vec![page])
        }
        Err(e) => {
            w.doc.rollback();
            failed(w, e.to_string())
        }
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
    if let Err(e) = w.start_place(kxsdk::library::electrical::DEVICE_TERMINAL) {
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
    let s = w.doc.session.as_mut()?;
    let m = s.model(page)?;
    let d = m.device_of(*new.first()?)?;
    if let Err(e) = kxsdk::devices::make_view(s, page, d.symbol, dev, pin.as_deref()) {
        return Some(e.to_string());
    }
    let tag = s.devices().device(dev).map(|d| shown(&d.tag)).unwrap_or_default();
    Some(match pin {
        Some(p) => format!("Anschluss {p} von {tag}"),
        None => format!("Ansicht von {tag}"),
    })
}
