//! Consistency of a module record: terminals, channels, configuration and rules must fit together.
//! Runs over every bundled record in the tests and over company records when they are loaded.

use crate::data::split_label;
use crate::model::{ConfigKind, ModuleKind, ModuleType, Rule};
use std::collections::HashSet;

/// Labels that belong to no channel: supply, reference, bus, not connected.
const GENERIC: &[&str] = &["nc", "+", "-", "L", "N", "COM", "GND", "GND-S", "PE", "24V", "+24V", "/DA+", "DB-", "TA+", "TB-", "Uext", "Uin", "D", "/D", "WD"];

/// Problems of one record; empty means consistent.
pub fn selftest(m: &ModuleType) -> Vec<String> {
    let mut p = Vec::new();
    let io = matches!(m.kind, ModuleKind::Io | ModuleKind::Rio);
    let comm = matches!(m.kind, ModuleKind::Comm | ModuleKind::Memory);
    if comm && m.source.page.is_empty() && m.source.url.is_empty() {
        p.push("Quelle ohne Seite und ohne Link".to_string());
    }
    for port in &m.ports {
        for t in &port.terminals {
            if m.terminal(t).is_none() {
                p.push(format!("Port {}: Klemme {t} fehlt", port.name));
            }
        }
        if !port.select.is_empty() && m.setting(&port.select).is_none() {
            p.push(format!("Port {}: Einstellung {} fehlt", port.name, port.select));
        }
        for v in &port.variants {
            if !port.select.is_empty() && !m.setting(&port.select).is_some_and(|s| s.values.contains(&v.value)) {
                p.push(format!("Port {}: Variante {} ist kein Wert der Einstellung", port.name, v.value));
            }
            for (t, _) in &v.labels {
                if m.terminal(t).is_none() {
                    p.push(format!("Port {} Variante {}: Klemme {t} fehlt", port.name, v.value));
                }
            }
        }
    }
    for st in &m.settings {
        if let Some(d) = &st.default {
            if !st.values.is_empty() && !st.values.contains(d) {
                p.push(format!("Einstellung {}: Vorgabe {d} ist kein erlaubter Wert", st.key));
            }
        }
        if st.values.is_empty() && st.range.is_none() && st.kind != ConfigKind::Software {
            p.push(format!("Einstellung {}: weder Werte noch Bereich", st.key));
        }
    }
    if io && m.channels.is_empty() {
        p.push("E/A-Modul ohne Kanäle".to_string());
    }
    if io && m.source.page.is_empty() {
        p.push("Seitenangabe der Quelle fehlt".to_string());
    }
    if m.source.doc.is_empty() {
        p.push("Quelle fehlt".to_string());
    }
    if matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder) && m.slots == 0 {
        p.push("CPU oder Modulträger ohne Steckplätze".to_string());
    }
    let complete = m.incomplete.is_empty();
    if io && complete && m.terminals.is_empty() {
        p.push("keine Klemmen, aber nicht als unvollständig markiert".to_string());
    }
    let mut names = HashSet::new();
    for c in &m.channels {
        if !names.insert(c.name.to_ascii_uppercase()) {
            p.push(format!("Kanal {} doppelt", c.name));
        }
        if complete && c.terminals.is_empty() {
            p.push(format!("Kanal {}: keine Klemme", c.name));
        }
        for s in &c.signals {
            if !s.classes().iter().any(|cl| c.kind.serves(*cl)) {
                p.push(format!("Kanal {}: Signal {} passt nicht zur Kanalart {}", c.name, s.code(), c.kind.code()));
            }
        }
        match c.config {
            ConfigKind::Fixed => {
                if !c.options.is_empty() {
                    p.push(format!("Kanal {}: Einstellungen bei fester Konfiguration", c.name));
                }
            }
            ConfigKind::Jumper | ConfigKind::Dip => {
                if c.options.is_empty() {
                    p.push(format!("Kanal {}: {} ohne Stellungen", c.name, c.config.label()));
                }
            }
            ConfigKind::Software | ConfigKind::Switch | ConfigKind::Rotary => {}
        }
        for o in &c.options {
            if o.signals.is_empty() {
                p.push(format!("Kanal {}: Stellung {} ohne Signal", c.name, o.key));
            }
        }
    }
    for r in &m.rules {
        let keys: Vec<&str> = match r {
            Rule::MustBeWired { option } => vec![option.as_str()],
            Rule::UnusedSetTo { options } => options.iter().map(String::as_str).collect(),
        };
        for k in keys {
            if !m.channels.iter().any(|c| c.option(k).is_some()) {
                p.push(format!("Regel nennt Stellung {k}, die kein Kanal hat"));
            }
        }
    }
    // every terminal label is a channel, a reference of a channel or a generic label
    let refs: HashSet<&str> = m.channels.iter().flat_map(|c| c.reference.iter().map(String::as_str)).collect();
    for t in &m.terminals {
        let (base, _) = split_label(&t.label);
        let is_channel = m.channel(base).is_some();
        let is_ref = refs.contains(t.id.as_str());
        let in_port = m.ports.iter().any(|p| p.terminals.contains(&t.id));
        if !is_channel && !is_ref && !in_port && !comm && !GENERIC.contains(&base) {
            p.push(format!("Klemme {}: Beschriftung {} gehört zu keinem Kanal", t.id, t.label));
        }
    }
    p
}
