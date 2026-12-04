//! Klemmen, Kabel und Projekt-Nummerierung als Befehle (Logik aus `msedit`: sheet/special.rs, panels/wirelistui.rs,
//! panels/checkui.rs; die Fachlogik liegt in `msformat::session`). Jede Änderung ist ein Rückgängig-Schritt; bewirkt
//! ein Befehl nichts, wird der Schritt wieder weggenommen. Parameter kommen als Text in `arg`:
//! `schlüssel=wert` getrennt durch `;` (Schlüssel siehe je Funktion), Vorgaben wie im alten Dialog.

use crate::out::{all_pages, out};
use crate::base::args::{get, norm_tag, parse_args, yes};
use crate::commands::CommandOut;
use crate::workspace::Workspace;
use msformat::session::nets::Severity;
use msformat::session::wirelist::{CableCore, Numbering};
use std::collections::HashMap;

/// Gemeinsamer Ablauf: Rückgängig-Punkt, Änderung, bei Fehler zurückrollen, bei 0 Änderungen Punkt wegnehmen.
fn run_change(w: &mut Workspace, nothing: &str, f: impl FnOnce(&mut Workspace) -> std::io::Result<(usize, String)>) -> CommandOut {
    if w.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    w.checkpoint();
    match f(w) {
        Ok((0, _)) => {
            w.drop_checkpoint();
            out(w, true, nothing, vec![])
        }
        Ok((_, msg)) => {
            w.touch_all();
            let ch = all_pages(w);
            out(w, true, msg, ch)
        }
        Err(e) => {
            w.rollback();
            out(w, false, format!("Fehlgeschlagen: {e}"), vec![])
        }
    }
}

// ------------------------------------------------------------------ Nummerieren

fn number_family(w: &mut Workspace, arg: Option<&str>, family: &'static str, what: &str, strip_word: &str) -> CommandOut {
    let args = parse_args(arg);
    // `leiste=-X1`, `kabel=-W1` oder ein einzelner Teil ohne Schlüssel (Zahl = Start, sonst die Leiste); alle = leer, `*`
    let mut strip_txt = get(&args, &["leiste", "kabel", "strip", "auswahl"]).map(str::to_string);
    let mut start_txt = get(&args, &["start", "startnummer", "von"]).map(str::to_string);
    for (k, v) in &args {
        if k.is_empty() {
            if v.parse::<i64>().is_ok() && start_txt.is_none() {
                start_txt = Some(v.clone());
            } else if strip_txt.is_none() {
                strip_txt = Some(v.clone());
            }
        }
    }
    let start = match start_txt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => 1,
        Some(s) => match s.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Startnummer „{s}“ ist keine Zahl."), vec![]),
        },
    };
    let only_num = get(&args, &["nur", "nurnummern", "only"]).map(yes).unwrap_or(true);
    let reserve = get(&args, &["reserve", "reservesymbol"]).unwrap_or("").to_string();
    let list = w.session.as_ref().map(|s| s.strips(family)).unwrap_or_default();
    let ken = match strip_txt.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "*" && !s.eq_ignore_ascii_case("alle")) {
        None => None,
        Some(t) => match list.iter().find(|(_, x)| norm_tag(x) == norm_tag(t)) {
            Some((k, _)) => Some(*k),
            None => {
                let names: Vec<&str> = list.iter().map(|(_, x)| x.trim()).collect();
                return out(w, false, format!("{strip_word} „{t}“ gibt es nicht. Vorhanden: {}.", if names.is_empty() { "keine".to_string() } else { names.join(", ") }), vec![]);
            }
        },
    };
    let scope = match ken {
        Some(k) => list.iter().find(|(i, _)| *i == k).map(|(_, x)| x.trim().to_string()).unwrap_or_default(),
        None => "alle".to_string(),
    };
    run_change(w, &format!("{what}: nichts zu ändern ({scope}, ab {start})."), |w| {
        let n = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").number_terminals(family, ken, start, only_num, &reserve)?;
        Ok((n, format!("{n} Anschlüsse neu nummeriert ({scope}, ab {start}).")))
    })
}

/// `term.number` (Leiste nummerieren): Klemmen einer Leiste oder aller Leisten von oben nach unten, links nach rechts
/// durchnummerieren. `arg`: `leiste=-X1;start=1;nur=ja;reserve=R` (alles optional; ohne Leiste alle Leisten;
/// `nur=ja` lässt N, PE … stehen; Namen gleich `reserve` werden mitgezählt und bleiben). Kurzform: `-X1;5`.
pub fn term_number(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    number_family(w, arg, "Kle_X", "Klemmen nummerieren", "Klemmenleiste")
}

/// `cable.number` (Kabel nummerieren): wie `term_number`, aber die Adern der Kabel. `arg`: `kabel=-W1;start=1;nur=ja;reserve=`.
pub fn cable_number(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    number_family(w, arg, "Kab_W", "Kabel nummerieren", "Kabel")
}

/// `proj.number` (Nummerieren): alle Schaltgeräte pro Kennbuchstabe neu nummerieren (-K1, -K2 …), Reihenfolge
/// Blatt → Strompfad → von oben nach unten. Klemmen, Kabel und Abbruchstellen bleiben. Kein Argument; wie im alten
/// Programm gewarnt: bei bestehenden Anlagen stimmt die Beschriftung in der Anlage danach nicht mehr (ein Rückgängig-Schritt).
pub fn proj_number(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    run_change(w, "Alle Kennzeichen sind schon fortlaufend nummeriert.", |w| {
        let n = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").renumber_tags()?;
        Ok((n, format!("{n} Kennzeichen neu nummeriert.")))
    })
}

// ------------------------------------------------------------------ Klemmenplan, Abbruchstellen

/// `term.plan` (Klemmenplan aufbauen): Ziele innen/aussen und Kabeladern aller Klemmen aus der Verdrahtung neu
/// bestimmen, danach die Listenblätter nachziehen. Kein Argument.
pub fn term_plan(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    run_change(w, "Klemmenplan ist schon aktuell.", |w| {
        let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let n = s.rebuild_terminal_plan()?;
        let l = s.refresh_lists()?;
        Ok((n + l, format!("Klemmenplan neu aufgebaut: {n} Klemmen geändert{}.", if l > 0 { format!(", {l} Listen nachgezogen") } else { String::new() })))
    })
}

/// `term.breaks` (Abbruchstellen): Verweise der Abbruchstellen (Gegenstücke gleichen Potentials) neu zuweisen. Kein Argument.
pub fn term_breaks(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    run_change(w, "Die Verweise der Abbruchstellen stimmen schon.", |w| {
        let n = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").reassign_breaks()?;
        Ok((n, format!("{n} Abbruchstellen-Verweise geändert.")))
    })
}

// ------------------------------------------------------------------ Kabel, Leiternummern

fn core_overrides(w: &Workspace) -> HashMap<String, String> {
    w.kp.as_ref().map(|k| k.core_colors.iter().map(|(a, b)| (a.clone(), b.clone())).collect()).unwrap_or_default()
}

/// Alle Kabeladern des Projekts mit Farbe, Von/Nach und Potential (von Hand gesetzte Farben aus dem Sidecar gelten).
pub fn cable_cores(w: &mut Workspace) -> Vec<CableCore> {
    let ov = core_overrides(w);
    w.session.as_mut().and_then(|s| s.cable_cores(&ov).ok()).unwrap_or_default()
}

/// `cable.cable` (Kabel): Kabelübersicht als Meldung (ändert nichts). Je Kabel Typ, Querschnitt, Aderzahl.
/// Die Aderliste selbst (Kabel, Typ, Querschnitt, Ader, Farbe, Von, Nach, Potential, Blatt) liefert `cable_cores`;
/// die Oberfläche zeigt sie als Tabelle. `arg`: optional ein Filtertext (Kabelname, Typ, Von/Nach).
pub fn cable_cable(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Die Kabelliste braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    let q = arg.unwrap_or("").trim().to_lowercase();
    let cores: Vec<CableCore> = cable_cores(w).into_iter().filter(|c| q.is_empty() || format!("{} {} {} {} {}", c.cable, c.typ, c.from, c.to, c.color).to_lowercase().contains(&q)).collect();
    if cores.is_empty() {
        return out(w, true, if q.is_empty() { "Keine Kabel im Projekt." } else { "Keine Kabeladern zum Filter." }, vec![]);
    }
    let mut cables: Vec<(String, String, String, usize, bool)> = Vec::new(); // Kabel, Typ, Querschnitt, Adern, alle Adern verbunden
    for c in &cores {
        let done = !c.from.is_empty() && !c.to.is_empty();
        match cables.iter_mut().find(|k| k.0 == c.cable) {
            Some(k) => {
                k.3 += 1;
                k.4 &= done;
            }
            None => cables.push((c.cable.clone(), c.typ.clone(), c.section.clone(), 1, done)),
        }
    }
    let open = cables.iter().filter(|k| !k.4).count();
    let list: Vec<String> = cables
        .iter()
        .take(8)
        .map(|(n, t, s, k, _)| {
            let extra: Vec<&str> = [t.as_str(), s.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
            format!("{n} ({k} Adern{}{})", if extra.is_empty() { "" } else { ", " }, extra.join(" "))
        })
        .collect();
    let more = if cables.len() > 8 { format!(" … und {} weitere", cables.len() - 8) } else { String::new() };
    let tail = if open > 0 { format!(" {open} Kabel mit Adern ohne beide Enden." ) } else { String::new() };
    out(w, true, format!("{} Kabel, {} Adern: {}{more}{tail}", cables.len(), cores.len(), list.join("; ")), vec![])
}

fn sidecar_save(w: &mut Workspace) {
    let (Some(kp), Some(path)) = (w.kp.as_ref(), w.path.as_ref()) else { return };
    let _ = kp.save(&msproject::kproject::sidecar_path(path));
}

/// `cable.wirenums` (Leiternummern): Nummern als blaue Texte (Schrift 7) neben die Leitungen schreiben, eine je Leitung
/// und Blatt; alte Nummern werden ersetzt. `arg`: `setzen` (Vorgabe) oder `entfernen`, dazu `vorsatz=W;start=1;
/// namen=ja` (`namen=ja`: Potentiale wie L1, N, PE behalten ihren Namen). Fehlende Angaben kommen aus den Projekteinstellungen
/// (Sidecar), sonst Vorsatz leer, Start 1. Die gewählten Einstellungen werden im Sidecar gemerkt.
pub fn cable_wirenums(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let remove = args.iter().any(|(k, v)| k.is_empty() && matches!(v.to_lowercase().as_str(), "entfernen" | "löschen" | "loeschen" | "remove")) || get(&args, &["aktion"]).map(|v| v.to_lowercase().starts_with("entf")).unwrap_or(false);
    let base = match w.kp.as_ref().map(|k| &k.numbering) {
        Some(n) if n.start > 0 => Numbering { prefix: n.prefix.clone(), start: n.start, keep_names: !n.no_names },
        _ => Numbering::default(),
    };
    let prefix = get(&args, &["vorsatz", "prefix"]).map(str::to_string).unwrap_or(base.prefix);
    let start = match get(&args, &["start", "erste"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => base.start,
        Some(s) => match s.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Erste Nummer „{s}“ ist keine Zahl."), vec![]),
        },
    };
    let keep_names = get(&args, &["namen", "benannte", "keep"]).map(yes).unwrap_or(base.keep_names);
    let num = Numbering { prefix, start, keep_names };
    if !remove {
        if let Some(kp) = w.kp.as_mut() {
            kp.numbering = msproject::kproject::NumberingCfg { prefix: num.prefix.clone(), start: num.start, no_names: !num.keep_names };
        }
        sidecar_save(w);
    }
    run_change(w, if remove { "Es gibt keine Leiternummern zu entfernen." } else { "Keine Leitung bekam eine Nummer." }, |w| {
        let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let n = if remove { s.remove_wire_numbers()? } else { s.place_wire_numbers(&num)? };
        Ok((n, if remove { format!("{n} Leiternummern entfernt.") } else { format!("{n} Leiternummern gesetzt (Vorsatz „{}“, ab {}).", num.prefix, num.start) }))
    })
}

// ------------------------------------------------------------------ Aktualisieren, Prüfen

/// `sheet.refresh` (Aktualisieren): Felder (Schriftkopf …), Querverweise, Kontaktspiegel, Unterbrechungsstellen-Nummern
/// und Listenblätter neu berechnen. Kein Argument.
pub fn sheet_refresh(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    run_change(w, "Alles ist schon aktuell.", |w| {
        let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let a = s.update_fields()?;
        let r = s.refresh_cross_refs()?;
        let m = s.refresh_contact_mirror()?;
        let q = s.renumber_que()?;
        let l = s.refresh_lists()?;
        let n = a + r + m + q + l;
        Ok((n, format!("{a} Felder, {} Verweise und {l} Listen aktualisiert.", r + m + q)))
    })
}

/// `check.connections` (Verbindungen prüfen): prüft alle Blätter (offene Leitungsenden, Abzweige ohne Verbindungspunkt,
/// überbrückte Kontakte, übereinanderliegende Leitungen, Abbruchstellen ohne Gegenstück, nicht angeschlossene Anschlüsse).
/// Ändert nichts; das Ergebnis steht als Meldung (Zahlen und die ersten Befunde). Die vollständige Liste mit Ort
/// liefert `Workspace::problems`.
pub fn check_connections(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    let Some(s) = w.session.as_mut() else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
    let found = match s.check_connections() {
        Ok(f) => f,
        Err(e) => return out(w, false, format!("Prüfung fehlgeschlagen: {e}"), vec![]),
    };
    let count = |sev: Severity| found.iter().filter(|f| f.severity == sev).count();
    let (e, wa, i) = (count(Severity::Error), count(Severity::Warning), count(Severity::Info));
    if found.is_empty() {
        return out(w, true, "Verbindungen geprüft: keine Befunde.", vec![]);
    }
    let first: Vec<String> = found.iter().filter(|f| f.severity != Severity::Info).take(3).map(|f| format!("Blatt {}: {}", f.page, f.text)).collect();
    let tail = if first.is_empty() { String::new() } else { format!(": {}", first.join("; ")) };
    out(w, true, format!("Verbindungen geprüft: {e} Fehler, {wa} Warnungen, {i} Hinweise{tail}"), vec![])
}
