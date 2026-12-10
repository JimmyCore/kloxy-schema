//! Arguments shared by the PLC commands.

use crate::base::args::{get, yes};
use kxplc::PlcProject;

pub(crate) fn station_id(proj: &PlcProject, args: &[(String, String)]) -> Result<u32, String> {
    let s = get(args, &["station", "steuerung", "as"]).map(str::trim).filter(|s| !s.is_empty());
    match s {
        None if proj.stations.len() == 1 => Ok(proj.stations[0].id),
        None => Err("Station angeben (station=-A1).".into()),
        Some(s) => {
            if let Ok(id) = s.parse::<u32>() {
                if proj.station(id).is_some() {
                    return Ok(id);
                }
            }
            proj.station_by_tag(s).map(|st| st.id).ok_or_else(|| format!("Station {s} gibt es nicht."))
        }
    }
}

pub(crate) fn slot_arg(args: &[(String, String)], keys: &[&str]) -> Result<Option<u16>, String> {
    match get(args, keys).map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => s.parse::<u16>().map(Some).map_err(|_| format!("Steckplatz „{s}“ ist keine Zahl.")),
    }
}

pub(super) fn forced(args: &[(String, String)]) -> bool {
    get(args, &["trotzdem", "erzwingen"]).is_some_and(yes)
}

pub(super) fn list(v: Option<&str>) -> Vec<String> {
    v.unwrap_or("").split([',', ' ']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}
