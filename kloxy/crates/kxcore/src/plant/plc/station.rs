//! Command `plc.station`: create, change and delete stations.

use super::args::{forced, list, station_id};
use super::edit::edit;
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use kxplant::plc::plug::station_errors;

/// `plc.station`: `aktion=neu|aendern|loeschen`. New: `kopf=PCD2.M4560` puts the CPU on the pointer.
/// Change: `station=-A1` and the fields to change (empty `traeger=` removes all holders).
pub fn station(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("neu").to_lowercase();
    // a new station is its CPU in the schematic
    if matches!(action.as_str(), "neu" | "anlegen") {
        let typ = get(&args, &["kopf", "cpu", "typ", "modul"]).map(str::trim).unwrap_or("").to_string();
        return crate::plant::plcnatdraw::card_or_cpu(w, Some(&format!("typ={typ}")));
    }
    edit(w, |cat, proj| match action.as_str() {
        "aendern" | "ändern" => {
            let id = station_id(proj, &args)?;
            let st = proj.station_mut(id).expect("station_id checks");
            if let Some(t) = get(&args, &["kennzeichen", "tag", "bmk"]).map(str::trim).filter(|s| !s.is_empty()) {
                st.tag = t.to_string();
            }
            if let Some(n) = get(&args, &["name", "bezeichnung"]) {
                st.name = n.to_string();
            }
            if let Some(h) = get(&args, &["kopf", "cpu"]).map(str::trim).filter(|s| !s.is_empty()) {
                st.head = cat.get(h).map(|m| m.typ.clone()).ok_or_else(|| format!("{h} ist im Katalog nicht bekannt."))?;
            }
            if let Some(t) = get(&args, &["traeger", "träger", "holders"]) {
                st.holders = list(Some(t));
            }
            if let Some(b) = get(&args, &["bus", "adresse", "busadresse"]) {
                st.bus_addr = if b.trim().is_empty() { None } else { Some(b.trim().parse::<u16>().map_err(|_| format!("Busadresse „{b}“ ist keine Zahl."))?) };
            }
            let tag = st.tag.clone();
            let errs = station_errors(cat, proj, id, &["PLC001", "PLC002", "PLC004", "PLC005", "PLC006", "PLC022", "PLC023"]);
            if !errs.is_empty() && !forced(&args) {
                return Err(format!("Nicht geändert: {}", errs.join(" ")));
            }
            Ok(format!("Station {tag} geändert."))
        }
        "loeschen" | "löschen" | "entfernen" => {
            let id = station_id(proj, &args)?;
            let i = proj.stations.iter().position(|s| s.id == id).expect("station_id checks");
            let st = proj.stations.remove(i);
            Ok(format!("Station {} gelöscht ({} Module, {} Zuordnungen).", st.tag, st.modules.len(), st.uses.len()))
        }
        other => Err(format!("Aktion „{other}“ unbekannt (neu, aendern, loeschen).")),
    })
}
