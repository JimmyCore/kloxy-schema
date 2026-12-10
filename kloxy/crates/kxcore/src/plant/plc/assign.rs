//! Commands `plc.assign` and `plc.auto`: assign data points to channels, by hand or automatically.

use super::args::{forced, slot_arg, station_id};
use super::catalog::{demands, derived, plc_catalog};
use super::edit::edit;
use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::Field;
use kxplant::plc::native::Derived;
use kxplc::check::Severity;
use kxplc::layout::layout;
use kxplc::{auto_assign, check_use, AutoOptions, ChannelUse, IoClass, Signal};
use std::collections::BTreeMap;

/// I/O assignment of a schematic with card pages: data point and function text are in the channel row (`sTx1`, `sTx3`);
/// the box follows (`Session::set_object_text`). One undo step.
fn assign_native(w: &mut Workspace, d: &Derived, args: &[(String, String)]) -> CommandOut {
    let plan = (|| -> Result<(kxmodel::PlacementId, Field, String, String), String> {
        let id = station_id(&d.proj, args)?;
        let slot = slot_arg(args, &["steckplatz", "slot", "platz"])?.unwrap_or(0);
        let channel = get(args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_ascii_uppercase();
        let feld = get(args, &["feld", "field"]).map(|s| s.trim().to_lowercase()).ok_or("Feld angeben (feld=dp, text).")?;
        let wert = get(args, &["wert", "value"]).unwrap_or("").trim().to_string();
        let field = match feld.as_str() {
            "dp" | "datenpunkt" => Field::Text(1),
            "text" | "funktionstext" => Field::Text(3),
            _ => return Err("Gerät und Signal stehen in diesem Schema nicht an der Kanalzeile.".into()),
        };
        let row = *d.rows.get(&(id, slot, channel.clone())).ok_or_else(|| format!("{channel} hat keine Kanalzeile im Schema."))?;
        let tag = d.proj.station(id).map(|s| s.module_tag(slot)).unwrap_or_default();
        Ok((row, field, wert, format!("{tag} {channel}")))
    })();
    let (row, field, wert, what) = match plan {
        Ok(p) => p,
        Err(e) => return out(w, false, e, vec![]),
    };
    let found = w.doc.session.as_mut().and_then(|s| {
        let (pg, _) = s.locate(row)?;
        let m = s.model(pg)?;
        // the channel row is usually in a locked group
        let t = m.dev_texts().chain(m.locked_devices.iter().flat_map(|d| &d.texts)).filter(|t| t.placement == Some(row) && t.field == field).min_by_key(|t| (m.pos_of(t.id), t.id))?;
        Some((pg, t.id))
    });
    let Some((pg, i)) = found else { return out(w, false, "Die Kanalzeile hat dieses Feld nicht.", vec![]) };
    w.doc.checkpoint();
    if let Some(s) = w.doc.session.as_mut() {
        if let Err(e) = kxsdk::ops::set_text(s, pg, i, &wert) {
            w.doc.drop_checkpoint();
            return out(w, false, e.to_string(), vec![]);
        }
    }
    w.doc.touch_all();
    out(w, true, format!("{what}: {}", if wert.is_empty() { "geleert".to_string() } else { wert }), vec![])
}

/// `plc.assign`: `aktion=zuweisen|loesen;station=-A1;steckplatz=0;kanal=E3;dp=L01.TF21.X01;geraet=-B1;klasse=AI;signal=Pt1000;text=…`.
/// Without values, class and signal come from the plant model (data point). A missing jumper is set
/// (`bruecke=nein` prevents that). `ersetzen=ja` overwrites a used channel, `verschieben=ja` moves the
/// data point from another channel.
pub fn assign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("zuweisen").to_lowercase();
    if matches!(action.as_str(), "aendern" | "ändern") {
        if let Some(d) = derived(w, &plc_catalog()) {
            return assign_native(w, &d, &args);
        }
    }
    let dem = demands(w);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id checks"));
        let slot = slot_arg(&args, &["steckplatz", "slot", "platz"])?.unwrap_or(0);
        let channel = get(&args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_string();
        match action.as_str() {
            "loesen" | "lösen" | "frei" => {
                let dp = get(&args, &["dp", "datenpunkt"]).map(str::trim).unwrap_or("");
                let st = proj.station_mut(id).expect("station_id checks");
                let n = st.uses.len();
                st.uses.retain(|u| !((!channel.is_empty() && u.slot == slot && u.channel.eq_ignore_ascii_case(&channel)) || (!dp.is_empty() && u.dp == dp)));
                match n - st.uses.len() {
                    0 => Err("Nichts zu lösen.".into()),
                    k => Ok(format!("{k} Zuordnung(en) gelöst.")),
                }
            }
            "zuweisen" | "neu" => {
                if channel.is_empty() {
                    return Err("Kanal angeben (kanal=E3).".into());
                }
                let dp = get(&args, &["dp", "datenpunkt"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Datenpunkt angeben (dp=L01.TF21.X01).")?.to_string();
                let soll = dem.iter().find(|d| d.dp == dp);
                let class = match get(&args, &["klasse", "class"]).map(str::trim).filter(|s| !s.is_empty()) {
                    Some(c) => Some(IoClass::parse(c).ok_or_else(|| format!("Klasse „{c}“ unbekannt (DI, DO, AI, AO)."))?),
                    None => soll.map(|d| d.class),
                };
                let signal = match get(&args, &["signal"]).map(str::trim).filter(|s| !s.is_empty()) {
                    Some(s) => Some(Signal::from_code(s).or_else(|| Signal::parse_loose(s)).ok_or_else(|| format!("Signal „{s}“ unbekannt."))?),
                    None => soll.and_then(|d| d.signal),
                };
                let device = get(&args, &["geraet", "gerät", "device"]).map(str::to_string).or_else(|| soll.map(|d| d.device.clone())).unwrap_or_default();
                let text = get(&args, &["text"]).map(str::to_string).or_else(|| soll.map(|d| d.text.clone())).unwrap_or_default();
                let m = kxplc::assign::module_type(cat, proj.station(id).expect("station_id checks"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
                let ch = m.channel(&channel).ok_or_else(|| format!("{} hat keinen Kanal {channel}.", m.typ))?.name.clone();
                // used? elsewhere?
                let elsewhere: Vec<(u32, u16, String)> =
                    proj.find_dp(&dp).into_iter().map(|(a, b, c)| (a, b, c.to_string())).filter(|(a, b, c)| !(*a == id && *b == slot && c.eq_ignore_ascii_case(&ch))).collect();
                if !elsewhere.is_empty() && !get(&args, &["verschieben"]).is_some_and(yes) {
                    let (a, b, c) = &elsewhere[0];
                    let st = proj.station(*a).expect("find_dp returns existing stations");
                    return Err(format!("{dp} liegt schon auf {} {c}. Mit verschieben=ja wird er hierher geholt.", st.module_tag(*b)));
                }
                let st = proj.station(id).expect("station_id checks");
                let busy: Vec<String> = st.uses_of(slot, &ch).iter().filter(|u| u.dp != dp).map(|u| u.dp.clone()).collect();
                if !busy.is_empty() && !get(&args, &["ersetzen"]).is_some_and(yes) {
                    return Err(format!("{} {ch} ist mit {} belegt. Mit ersetzen=ja wird ersetzt.", st.module_tag(slot), busy.join(", ")));
                }
                // set a missing jumper, then check
                let mut note = String::new();
                let auto_jumper = get(&args, &["bruecke", "brücke"]).is_none_or(yes);
                let mut findings = check_use(cat, st, slot, &ch, class, signal);
                if auto_jumper {
                    if let Some(fix) = findings.iter().find(|f| f.code == "PLC015" && f.severity == Severity::Error).and_then(|f| f.fix.clone()) {
                        let key = fix.arg.rsplit("stellung=").next().unwrap_or("").to_string();
                        let stm = proj.station_mut(id).expect("station_id checks");
                        if l.rio {
                            stm.head_config.insert(ch.clone(), key.clone());
                        } else if let Some(p) = stm.module_at_mut(slot) {
                            p.config.insert(ch.clone(), key.clone());
                        }
                        note = format!(" {} {ch} auf {key} gesetzt.", m.channel(&ch).map(|c| c.config.label()).unwrap_or("Stellung"));
                        findings = check_use(cat, proj.station(id).expect("station_id checks"), slot, &ch, class, signal);
                    }
                }
                let errors: Vec<String> = findings.iter().filter(|f| f.severity == Severity::Error).map(|f| f.message.clone()).collect();
                if !errors.is_empty() && !forced(&args) {
                    return Err(format!("Nicht zugewiesen: {}", errors.join(" ")));
                }
                for (a, b, c) in &elsewhere {
                    if let Some(s) = proj.station_mut(*a) {
                        s.uses.retain(|u| !(u.slot == *b && u.channel.eq_ignore_ascii_case(c) && u.dp == dp));
                    }
                }
                let stm = proj.station_mut(id).expect("station_id checks");
                stm.uses.retain(|u| !(u.slot == slot && u.channel.eq_ignore_ascii_case(&ch)));
                stm.uses.push(ChannelUse { slot, channel: ch.clone(), dp: dp.clone(), device, class, signal, text });
                stm.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
                let addr = kxplc::layout::address(&l, slot, m.channel(&ch).map(|c| c.index).unwrap_or(0)).map(|a| format!(" (Adresse {a})")).unwrap_or_default();
                Ok(format!("{dp} auf {} {ch}{addr}.{note}", stm.module_tag(slot)))
            }
            // one field of a row of the I/O assignment: `feld=dp|geraet|text|signal;wert=…`. An empty data point frees the
            // row; a field on a free channel creates the row (data point "card-channel" for now, changeable).
            "aendern" | "ändern" => {
                let feld = get(&args, &["feld", "field"]).map(|s| s.trim().to_lowercase()).ok_or("Feld angeben (feld=dp, geraet, text, signal).")?;
                let wert = get(&args, &["wert", "value"]).unwrap_or("").trim().to_string();
                let st = proj.station(id).expect("station_id checks");
                let m = kxplc::assign::module_type(cat, st, &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
                let ch = m.channel(&channel).ok_or_else(|| format!("{} hat keinen Kanal {channel}.", m.typ))?.name.clone();
                let tag = st.module_tag(slot);
                let cur = st.uses_of(slot, &ch).first().map(|u| (*u).clone());
                if feld == "dp" && wert.is_empty() {
                    let stm = proj.station_mut(id).expect("station_id checks");
                    stm.uses.retain(|u| !(u.slot == slot && u.channel.eq_ignore_ascii_case(&ch)));
                    return Ok(format!("{tag} {ch} ist frei."));
                }
                let mut u = cur.clone().unwrap_or_else(|| {
                    let soll = dem.iter().find(|d| d.dp == wert && feld == "dp");
                    ChannelUse {
                        slot,
                        channel: ch.clone(),
                        dp: format!("{}-{ch}", tag.trim_start_matches('-')),
                        device: soll.map(|d| d.device.clone()).unwrap_or_default(),
                        class: soll.map(|d| d.class),
                        signal: soll.and_then(|d| d.signal),
                        text: soll.map(|d| d.text.clone()).unwrap_or_default(),
                    }
                });
                match feld.as_str() {
                    "dp" | "datenpunkt" => {
                        // if the data point is elsewhere it comes here (the user typed it here), with device and text
                        let moved = proj
                            .stations
                            .iter()
                            .flat_map(|s| s.uses.iter().map(move |x| (s.id, x)))
                            .find(|(sid, x)| x.dp == wert && !(*sid == id && x.slot == slot && x.channel.eq_ignore_ascii_case(&ch)))
                            .map(|(_, x)| x.clone());
                        if let (None, Some(x)) = (&cur, &moved) {
                            u.device = x.device.clone();
                            u.class = x.class;
                            u.signal = x.signal;
                            u.text = x.text.clone();
                        }
                        for s in proj.stations.iter_mut() {
                            s.uses.retain(|x| !(x.dp == wert && !(s.id == id && x.slot == slot && x.channel.eq_ignore_ascii_case(&ch))));
                        }
                        if cur.is_none() && moved.is_none() {
                            if let Some(d) = dem.iter().find(|d| d.dp == wert) {
                                u.device = d.device.clone();
                                u.class = Some(d.class);
                                u.signal = d.signal;
                                u.text = d.text.clone();
                            }
                        }
                        u.dp = wert.clone();
                    }
                    "geraet" | "gerät" | "device" => u.device = wert.clone(),
                    "text" | "funktion" => u.text = wert.clone(),
                    "signal" => {
                        u.signal = if wert.is_empty() { None } else { Some(Signal::from_code(&wert).or_else(|| Signal::parse_loose(&wert)).ok_or_else(|| format!("Signal „{wert}“ unbekannt."))?) };
                        let errors: Vec<String> = check_use(cat, proj.station(id).expect("station_id checks"), slot, &ch, u.class, u.signal)
                            .into_iter()
                            .filter(|f| f.severity == Severity::Error)
                            .map(|f| f.message)
                            .collect();
                        if !errors.is_empty() && !forced(&args) {
                            return Err(format!("Nicht geändert: {}", errors.join(" ")));
                        }
                    }
                    other => return Err(format!("Feld „{other}“ unbekannt (dp, geraet, text, signal).")),
                }
                let stm = proj.station_mut(id).expect("station_id checks");
                stm.uses.retain(|x| !(x.slot == slot && x.channel.eq_ignore_ascii_case(&ch)));
                stm.uses.push(u);
                stm.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
                Ok(format!(
                    "{tag} {ch}: {} geändert.",
                    match feld.as_str() {
                        "dp" | "datenpunkt" => "Datenpunkt",
                        "text" | "funktion" => "Funktionstext",
                        "signal" => "Signal",
                        _ => "Gerät",
                    }
                ))
            }
            other => Err(format!("Aktion „{other}“ unbekannt (zuweisen, loesen, aendern).")),
        }
    })
}

/// `plc.auto`: distribute open data points of the plant model onto free, fitting channels of the station
/// (`station=-A1;reserve=10`). Sets needed jumpers. Reports what found no channel.
pub fn auto(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let dem = demands(w);
    edit(w, |cat, proj| {
        if dem.is_empty() {
            return Err("Keine Datenpunkte im Anlagenmodell. Zuerst Aggregate anlegen (Prinzipschema oder Katalog).".into());
        }
        let id = station_id(proj, &args)?;
        let reserve: u8 = get(&args, &["reserve"]).and_then(|r| r.trim().trim_end_matches('%').parse().ok()).unwrap_or(0);
        let (props, missing) = auto_assign(cat, proj, id, &dem, &AutoOptions { reserve_pct: reserve, set_config: true });
        let l = layout(cat, proj.station(id).expect("station_id checks"));
        let st = proj.station_mut(id).expect("station_id checks");
        for p in &props {
            let d = dem.iter().find(|d| d.dp == p.dp).expect("proposal comes from the data points");
            if let Some(k) = &p.config {
                if l.rio {
                    st.head_config.insert(p.channel.clone(), k.clone());
                } else if let Some(m) = st.module_at_mut(p.slot) {
                    m.config.insert(p.channel.clone(), k.clone());
                }
            }
            st.uses.push(ChannelUse { slot: p.slot, channel: p.channel.clone(), dp: d.dp.clone(), device: d.device.clone(), class: Some(d.class), signal: d.signal, text: d.text.clone() });
        }
        st.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
        let mut msg = format!("{} Datenpunkt(e) auf {} verteilt.", props.len(), st.tag);
        if !missing.is_empty() {
            let mut by: BTreeMap<&str, usize> = BTreeMap::new();
            for (_, why) in &missing {
                *by.entry(why.as_str()).or_default() += 1;
            }
            let parts: Vec<String> = by.iter().map(|(why, n)| format!("{n} × {why}")).collect();
            msg.push_str(&format!(" Ohne Kanal: {}. Modul stecken oder Station wählen.", parts.join(", ")));
        }
        if props.is_empty() && missing.is_empty() {
            msg = "Alle Datenpunkte haben schon einen Kanal.".into();
        }
        Ok(msg)
    })
}
