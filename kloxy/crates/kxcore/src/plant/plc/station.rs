//! Command `plc.station`: create, change and delete stations.

use super::args::{forced, list, station_id};
use super::edit::edit;
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use kxplant::plc::plug::station_errors;
use kxplc::layout::layout;
use kxplc::{ModuleKind, Station};

/// `plc.station`: `aktion=neu|aendern|loeschen`. New: `familie=saia.pcd3;kopf=PCD3.M5540;kennzeichen=-A1;name=…;traeger=PCD3.C100,PCD3.C200;bus=11`.
/// Change: `station=-A1` and the fields to change (empty `traeger=` removes all holders).
pub fn station(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("neu").to_lowercase();
    // schematic with card pages: a new station is its CPU in the schematic
    if matches!(action.as_str(), "neu" | "anlegen") && crate::plant::plcnatdraw::is_native(w) {
        let typ = get(&args, &["kopf", "cpu", "typ", "modul"]).map(str::trim).unwrap_or("").to_string();
        return crate::plant::plcnatdraw::card_or_cpu(w, Some(&format!("typ={typ}")));
    }
    edit(w, |cat, proj| match action.as_str() {
        "neu" | "anlegen" => {
            let head_typ = get(&args, &["kopf", "cpu", "typ", "modul"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Kopfgerät angeben (kopf=PCD3.M5540 oder ein E-Line-Modul).")?;
            let head = cat.get(head_typ).ok_or_else(|| format!("{head_typ} ist im Katalog nicht bekannt."))?;
            if !matches!(head.kind, ModuleKind::Cpu | ModuleKind::Rio) {
                return Err(format!("{} ist keine CPU und kein E-Line-Modul.", head.typ));
            }
            let fam = get(&args, &["familie", "family"]).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&head.family).to_string();
            if fam != head.family {
                return Err(format!("{} gehört zur Familie {}, nicht {fam}.", head.typ, head.family));
            }
            let tag = get(&args, &["kennzeichen", "tag", "bmk"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| proj.next_tag());
            if proj.station_by_tag(&tag).is_some() {
                return Err(format!("Kennzeichen {tag} hat schon eine Station."));
            }
            let holders = list(get(&args, &["traeger", "träger", "holders"]));
            let bus_addr = match get(&args, &["bus", "adresse", "busadresse"]).map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => Some(s.parse::<u16>().map_err(|_| format!("Busadresse „{s}“ ist keine Zahl."))?),
                None => None,
            };
            let id = proj.next_id();
            proj.stations.push(Station {
                id,
                tag: tag.clone(),
                name: get(&args, &["name", "bezeichnung"]).unwrap_or("").to_string(),
                family: fam,
                head: head.typ.clone(),
                holders,
                bus_addr,
                ..Default::default()
            });
            let errs = station_errors(cat, proj, id, &["PLC001", "PLC004", "PLC005", "PLC022", "PLC023"]);
            if !errs.is_empty() && !forced(&args) {
                return Err(format!("Station nicht angelegt: {}", errs.join(" ")));
            }
            let st = proj.station(id).expect("just created");
            let l = layout(cat, st);
            Ok(if l.rio { format!("Station {tag} ({}) angelegt.", head.typ) } else { format!("Station {tag} ({}) angelegt, {} Steckplätze.", head.typ, l.slot_count()) })
        }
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
