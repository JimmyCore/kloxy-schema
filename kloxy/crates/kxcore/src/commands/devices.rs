//! Commands on the device behind the selection, as the register knows it.

use super::inspect::selected_device;
use super::{done, failed, CommandOut};
use crate::workspace::Workspace;
use kxmodel::DeviceId;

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
