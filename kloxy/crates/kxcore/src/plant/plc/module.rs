//! Command `plc.module`: plug, remove, move and swap modules.

use super::args::{forced, slot_arg, station_id};
use super::edit::edit;
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use kxplant::plc::plug::{plug, station_errors, PLUG_CHECKS};
use kxplc::check::Severity;
use kxplc::check_use;
use kxplc::layout::layout;

/// `plc.module`: `aktion=stecken|entfernen|umstecken|tauschen;station=-A1;steckplatz=2;typ=PCD3.W340;nach=5;kennzeichen=-A1.2`.
/// Plugging without a slot takes the first free one.
pub fn module(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("stecken").to_lowercase();
    // schematic with card pages: plugging a card means drawing its card page
    if action == "stecken" && crate::plant::plcnatdraw::is_native(w) {
        return crate::plant::plcnatdraw::card_sheet(w, arg);
    }
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id checks"));
        if l.rio {
            return Err("E-Line-Module haben keine Steckplätze: die Kanäle gehören dem Modul selbst.".into());
        }
        let slot = slot_arg(&args, &["steckplatz", "slot", "platz"])?;
        let checks = PLUG_CHECKS;
        match action.as_str() {
            "stecken" | "neu" => {
                let typ = get(&args, &["typ", "modul"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Modul angeben (typ=PCD3.W340).")?;
                plug(cat, proj, id, typ, slot, get(&args, &["kennzeichen", "tag"]).unwrap_or(""), forced(&args)).map(|(_, msg)| msg)
            }
            "entfernen" | "loeschen" | "löschen" => {
                let slot = slot.ok_or("Steckplatz angeben.")?;
                let st = proj.station_mut(id).expect("station_id checks");
                let i = st.modules.iter().position(|p| p.slot == slot).ok_or_else(|| format!("Steckplatz {slot} ist leer."))?;
                let p = st.modules.remove(i);
                let n = st.uses.len();
                st.uses.retain(|u| u.slot != slot);
                let gone = n - st.uses.len();
                Ok(if gone > 0 { format!("{} aus Steckplatz {slot} entfernt, {gone} Zuordnung(en) gelöst.", p.typ) } else { format!("{} aus Steckplatz {slot} entfernt.", p.typ) })
            }
            "umstecken" | "verschieben" => {
                let from = slot.ok_or("Steckplatz angeben.")?;
                let to = slot_arg(&args, &["nach", "ziel"])?.ok_or("Ziel angeben (nach=5).")?;
                let st = proj.station_mut(id).expect("station_id checks");
                if st.module_at(to).is_some() {
                    return Err(format!("Steckplatz {to} ist belegt."));
                }
                let p = st.module_at_mut(from).ok_or_else(|| format!("Steckplatz {from} ist leer."))?;
                p.slot = to;
                let typ = p.typ.clone();
                for u in st.uses.iter_mut().filter(|u| u.slot == from) {
                    u.slot = to;
                }
                st.modules.sort_by_key(|p| p.slot);
                let errs = station_errors(cat, proj, id, &checks);
                if !errs.is_empty() && !forced(&args) {
                    return Err(format!("Nicht umgesteckt: {}", errs.join(" ")));
                }
                Ok(format!("{typ} von Steckplatz {from} nach {to} umgesteckt, Adressen folgen."))
            }
            "tauschen" => {
                let slot = slot.ok_or("Steckplatz angeben.")?;
                let typ = get(&args, &["typ", "modul"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Neues Modul angeben (typ=…).")?;
                let m = cat.get(typ).ok_or_else(|| format!("{typ} ist im Katalog nicht bekannt."))?.clone();
                let st = proj.station_mut(id).expect("station_id checks");
                let p = st.module_at_mut(slot).ok_or_else(|| format!("Steckplatz {slot} ist leer."))?;
                let old = std::mem::replace(&mut p.typ, m.typ.clone());
                p.config.retain(|ch, k| m.channel(ch).is_some_and(|c| c.option(k).is_some()));
                // assignments that no longer work on the new module
                let snapshot = st.clone();
                let lost: Vec<(String, String)> = snapshot
                    .uses
                    .iter()
                    .filter(|u| u.slot == slot)
                    .filter(|u| check_use(cat, &snapshot, slot, &u.channel, u.class, u.signal).iter().any(|f| f.severity == Severity::Error))
                    .map(|u| (u.channel.clone(), u.dp.clone()))
                    .collect();
                let lost_text: Vec<String> = lost.iter().map(|(c, d)| format!("{c} {d}")).collect();
                if !lost.is_empty() && !forced(&args) {
                    return Err(format!("{old} → {}: passt nicht für {}. Mit trotzdem=ja werden diese Zuordnungen gelöst.", m.typ, lost_text.join(", ")));
                }
                st.uses.retain(|u| !(u.slot == slot && lost.iter().any(|(c, d)| c == &u.channel && d == &u.dp)));
                let errs = station_errors(cat, proj, id, &checks);
                if !errs.is_empty() && !forced(&args) {
                    return Err(format!("Nicht getauscht: {}", errs.join(" ")));
                }
                Ok(if lost.is_empty() { format!("{old} gegen {} getauscht, alle Zuordnungen bleiben.", m.typ) } else { format!("{old} gegen {} getauscht, gelöst: {}.", m.typ, lost_text.join(", ")) })
            }
            other => Err(format!("Aktion „{other}“ unbekannt (stecken, entfernen, umstecken, tauschen).")),
        }
    })
}
