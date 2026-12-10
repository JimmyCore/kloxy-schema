//! Commands `plc.config` and `plc.setting`: jumper positions of channels and settings of modules.

use super::args::{forced, list, slot_arg, station_id};
use super::edit::edit;
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use kxplc::check::Severity;
use kxplc::check_use;
use kxplc::layout::layout;

/// `plc.config`: `station=-A1;steckplatz=0;kanal=E3;stellung=T` (empty: remove the setting); `kanal=E3,E4,E5` sets several
/// channels in one step. Rejected if assigned data points no longer work with the new setting.
pub fn config(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id checks"));
        let slot = slot_arg(&args, &["steckplatz", "slot"])?.unwrap_or(0);
        let wanted = list(get(&args, &["kanal", "kanaele", "kanäle", "channel"]));
        if wanted.is_empty() {
            return Err("Kanal angeben.".into());
        }
        let key = get(&args, &["stellung", "bruecke", "brücke", "option"]).map(str::trim).unwrap_or("");
        let m = kxplc::assign::module_type(cat, proj.station(id).expect("station_id checks"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
        let mut names = Vec::new();
        let mut label = "Stellung";
        for n in &wanted {
            let ch = m.channel(n).ok_or_else(|| format!("{} hat keinen Kanal {n}.", m.typ))?;
            if !key.is_empty() && ch.option(key).is_none() {
                let keys: Vec<&str> = ch.options.iter().map(|o| o.key.as_str()).collect();
                return Err(format!("{} {}: Stellung {key} gibt es nicht ({}).", m.typ, ch.name, keys.join(", ")));
            }
            label = ch.config.label();
            names.push(ch.name.clone());
        }
        let st = proj.station_mut(id).expect("station_id checks");
        for n in &names {
            let map = if l.rio { Some(&mut st.head_config) } else { st.module_at_mut(slot).map(|p| &mut p.config) };
            if let Some(map) = map {
                if key.is_empty() {
                    map.remove(n);
                } else {
                    map.insert(n.clone(), key.to_string());
                }
            }
        }
        let st = proj.station(id).expect("station_id checks");
        let bad: Vec<String> = st
            .uses
            .iter()
            .filter(|u| u.slot == slot && names.iter().any(|n| n.eq_ignore_ascii_case(&u.channel)))
            .filter(|u| check_use(cat, st, slot, &u.channel, u.class, u.signal).iter().any(|f| f.code == "PLC015" && f.severity == Severity::Error))
            .map(|u| format!("{} ({})", u.channel, u.dp))
            .collect();
        if !bad.is_empty() && !forced(&args) {
            return Err(format!("Stellung passt nicht zu den angeschlossenen Geräten: {}.", bad.join(", ")));
        }
        let what = names.join(", ");
        Ok(if key.is_empty() { format!("{} {what}: Stellung entfernt.", st.module_tag(slot)) } else { format!("{} {what}: {label} auf {key}.", st.module_tag(slot)) })
    })
}

/// `plc.setting`: a setting of the module (termination, add-on module on port x.1, protocol, jumpers on the
/// E-Line bus …): `station=-A1;steckplatz=2;name=abschluss_x.0;wert=geschlossen` (empty: remove). E-Line: without a slot.
pub fn setting(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id checks"));
        let slot = slot_arg(&args, &["steckplatz", "slot"])?.unwrap_or(0);
        let name = get(&args, &["name", "einstellung"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Einstellung angeben (name=…).")?;
        let value = get(&args, &["wert", "value"]).map(str::trim).unwrap_or("");
        let m = kxplc::assign::module_type(cat, proj.station(id).expect("station_id checks"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
        let def = m.setting(name).ok_or_else(|| {
            let names: Vec<&str> = m.settings.iter().map(|x| x.key.as_str()).collect();
            format!("{} hat keine Einstellung {name} ({}).", m.typ, if names.is_empty() { "keine".to_string() } else { names.join(", ") })
        })?;
        if !value.is_empty() {
            if !def.values.is_empty() && !def.values.iter().any(|v| v == value) {
                return Err(format!("{}: {value} gibt es nicht ({}).", def.label, def.values.join(", ")));
            }
            if let Some((a, b)) = def.range {
                if !value.parse::<u32>().is_ok_and(|n| n >= a && n <= b) {
                    return Err(format!("{}: {value} liegt nicht in {a}–{b}.", def.label));
                }
            }
        }
        let (key, label) = (def.key.clone(), def.label.clone());
        let st = proj.station_mut(id).expect("station_id checks");
        let map = if l.rio { Some(&mut st.head_settings) } else { st.module_at_mut(slot).map(|p| &mut p.settings) };
        let map = map.ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
        if value.is_empty() {
            map.remove(&key);
        } else {
            map.insert(key, value.to_string());
        }
        let tag = st.module_tag(slot);
        Ok(if value.is_empty() { format!("{tag}: {label} entfernt.") } else { format!("{tag}: {label} = {value}.") })
    })
}
