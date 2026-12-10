//! The commands `sim.toggle` and `sim.reset`.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;

/// `sim.toggle` (switch the sheet on or off; argument `ein`/`aus`, otherwise toggle) and `sim.reset` (initial state).
/// The commands do not change the sheet.
pub fn command(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if id == "sim.reset" {
        w.doc.sim_reset();
        return out(w, true, "Simulation zurückgesetzt.", vec![]);
    }
    let want = match arg.map(|a| a.trim().to_lowercase()).as_deref() {
        Some("ein" | "an" | "1" | "ja" | "on") => true,
        Some("aus" | "0" | "nein" | "off") => false,
        _ => !w.doc.sim_on(),
    };
    match w.sim_set(want) {
        Ok(()) => out(
            w,
            true,
            if want {
                "Schema eingeschaltet: Klick auf Taster/Schalter betätigt, auf Sicherung/Schutzschalter schaltet aus, Alt+Klick erzwingt einen Kontakt, Klick auf eine Leitung zeigt ihr Potential."
            } else {
                "Schema ausgeschaltet."
            },
            vec![],
        ),
        Err(e) => out(w, false, e, vec![]),
    }
}
