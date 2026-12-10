//! Commands on the device behind the selection, as the register knows it.

use super::inspect::selected_device;
use super::{done, failed, CommandOut};
use crate::base::args::{bare, get, parse_args};
use crate::workspace::Workspace;
use kxmodel::{DeviceId, ElementId, PlacementId};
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

/// The selected symbols that can be views of a device, with their placement.
fn selected_views(w: &Workspace) -> Vec<(ElementId, PlacementId)> {
    let page = w.view.sel_page();
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return vec![] };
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
