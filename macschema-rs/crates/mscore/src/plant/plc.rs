//! SPS-Hardware als Befehle (docs/sps-plan.md): Stationen anlegen, Module stecken, Kanäle zuweisen, Brücken setzen,
//! automatisch belegen. Daten und Prüfungen kommen aus `msplc`; hier wird nur gelesen, verglichen und im Sidecar
//! (`KProject::plc`) gespeichert.
//!
//! Grundsatz: falsche Zuweisungen werden **abgelehnt**, nicht erst später gemeldet (Datenpunkt AO auf AI-Kanal, Pt1000 an
//! 0–10 V, doppelte Belegung, Analogmodul auf Basisadresse 240 …). `trotzdem=ja` lässt eine abgelehnte Änderung zu; sie
//! erscheint dann als Befund. Jeder Befehl ist ein Rückgängig-Schritt (der Sidecar-Teil hängt am Schritt).
//!
//! Parameter kommen als `schlüssel=wert;…` (siehe je Funktion). `station=` nimmt die Nummer oder das Kennzeichen.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{ensure_kp, invalidate, save_kp};
use crate::workspace::Workspace;
use kxmodel::Field;
use msformat::model::{Slot, Sym};
use msplc::catalog::{family, Filter, FAMILIES};
use msplc::check::{check, CheckContext, Finding, Severity};
use msplc::layout::layout;
use msplc::{auto_assign, check_use, AutoOptions, Catalog, ChannelUse, Demand, IoClass, ModuleKind, ModuleType, Placed, PlcProject, Signal, Station};
use serde::Serialize;
use std::collections::BTreeMap;

// ------------------------------------------------------------------ Katalog

/// Ordner der firmeneigenen Moduldaten: `<Firma>/SPS`.
pub fn company_plc_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir().join("SPS")
}

/// Mitgelieferte Herstellerdaten plus die eigenen der Firma (gleiche Bestellnummer ersetzt).
pub fn plc_catalog() -> Catalog {
    Catalog::with_company(&company_plc_dir()).0
}

/// Kurzangaben eines Modells für Listen und die Suche.
#[derive(Serialize, Clone, Debug)]
pub struct ModuleSummary {
    pub typ: String,
    pub title: String,
    pub family: String,
    pub kind: ModuleKind,
    /// `8 AI`, `4 DI + 10 REL`
    pub summary: String,
    /// `aktiv`, `auslaufend 2026-12-30`, `abgekündigt 2021-12-31`
    pub lifecycle: String,
    pub checked: bool,
    pub incomplete: String,
    pub source: String,
    pub url: String,
    pub slots: u16,
}

fn summary(m: &ModuleType) -> ModuleSummary {
    ModuleSummary {
        typ: m.typ.clone(),
        title: m.title.clone(),
        family: m.family.clone(),
        kind: m.kind,
        summary: m.summary(),
        lifecycle: lifecycle(m),
        checked: m.review.is_checked(),
        incomplete: m.incomplete.clone(),
        source: m.source.cite(),
        url: m.source.url.clone(),
        slots: m.slots,
    }
}

fn lifecycle(m: &ModuleType) -> String {
    match &m.lifecycle {
        msplc::Lifecycle::Active => "aktiv".into(),
        msplc::Lifecycle::PhaseOut { until } => format!("auslaufend {until}"),
        msplc::Lifecycle::Discontinued { since } => format!("abgekündigt {since}"),
    }
}

/// Suche im Modulkatalog. `family` beschränkt auf das, was in eine Station dieser Familie passt.
pub fn catalog_search(query: &str, family_id: Option<&str>, kind: Option<&str>, class: Option<&str>, signal: Option<&str>, with_old: bool) -> Vec<ModuleSummary> {
    let cat = plc_catalog();
    let f = Filter {
        family: family_id.map(str::to_string).filter(|s| !s.is_empty()),
        kind: kind.and_then(|k| match k {
            "cpu" => Some(ModuleKind::Cpu),
            "traeger" => Some(ModuleKind::Holder),
            "ea" => Some(ModuleKind::Io),
            "rio" => Some(ModuleKind::Rio),
            "komm" => Some(ModuleKind::Comm),
            "speicher" => Some(ModuleKind::Memory),
            _ => None,
        }),
        class: class.and_then(IoClass::parse),
        signal: signal.and_then(|s| Signal::from_code(s).or_else(|| Signal::parse_loose(s))),
        with_old,
    };
    cat.search(query, &f).into_iter().map(summary).collect()
}

/// Ein Modell mit allen Daten (Klemmen, Kanäle, Stellungen, Regeln, Quelle).
pub fn module_detail(typ: &str) -> Option<ModuleType> {
    plc_catalog().get(typ).cloned()
}

// ------------------------------------------------------------------ Soll aus dem Anlagenmodell

/// Datenpunkte des Anlagenmodells, die einen Kanal brauchen (DI/DO/AI/AO; Bus-Datenpunkte nicht). Das Signal kommt
/// aus dem Produkt des Aggregats, aber nur für Datenpunkte, zu deren Klasse es passt (ein 0–10-V-Ventil gibt seinem
/// Stellbefehl das Signal, nicht der Störmeldung).
pub fn demands(w: &Workspace) -> Vec<Demand> {
    let Some(kp) = w.kp.as_ref() else { return Vec::new() };
    if kp.plant.aggregates.is_empty() {
        return Vec::new();
    }
    let (_, cat) = crate::plant::principle::open_catalog(None);
    let mut out = Vec::new();
    for a in &kp.plant.aggregates {
        let product_signal = a.product_id.as_deref().and_then(|id| cat.product(id)).and_then(|p| p.connection.as_ref()).and_then(|c| Signal::parse_loose(&c.signal));
        for p in a.expected_points(&cat) {
            let class = match p.template.channel {
                mscatalog::Channel::Di => IoClass::Di,
                mscatalog::Channel::Do => IoClass::Do,
                mscatalog::Channel::Ai => IoClass::Ai,
                mscatalog::Channel::Ao => IoClass::Ao,
                mscatalog::Channel::Bus => continue,
            };
            let signal = product_signal.filter(|s| !s.is_binary() && s.classes().contains(&class));
            out.push(Demand { dp: format!("{}.{}.{}", a.anl, a.tag(), p.code), device: format!("{}.{}", a.anl, a.tag()), class, signal, text: p.template.text.clone() });
        }
    }
    out
}

// ------------------------------------------------------------------ Übersicht für die Oberfläche

#[derive(Serialize, Clone, Debug)]
pub struct TermView {
    pub id: String,
    pub label: String,
    pub role: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct UseView {
    pub dp: String,
    pub device: String,
    pub class: Option<IoClass>,
    pub signal: Option<String>,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ChannelView {
    pub name: String,
    pub kind: String,
    pub address: Option<u32>,
    pub terminals: Vec<TermView>,
    pub reference: Vec<String>,
    /// Signalarten als (Code, Text)
    pub signals: Vec<(String, String)>,
    /// `fest`, `bruecke`, `dip`, `software`
    pub config: String,
    pub options: Vec<OptionView>,
    pub setting: Option<String>,
    pub manual: bool,
    pub uses: Vec<UseView>,
    /// schwerster Befund am Kanal: `fehler`, `warnung`, `hinweis`
    pub state: Option<Severity>,
    /// wo die Kanal-Box gezeichnet ist („12.3“), leer: nicht gezeichnet
    pub drawn: String,
}

/// Eine Stellung eines Kanals (Brücke, DIP) mit den Signalen und wie sie am Modul gemacht wird.
#[derive(Serialize, Clone, Debug)]
pub struct OptionView {
    pub key: String,
    pub signals: Vec<String>,
    pub detail: String,
}

/// Eine Einstellung des ganzen Moduls (Abschlusswiderstand, Zusatzmodul auf Port x.1, Protokoll …).
#[derive(Serialize, Clone, Debug)]
pub struct SettingView {
    pub key: String,
    pub label: String,
    /// `schalter`, `bruecke`, `dip`, `drehschalter`, `software`
    pub kind: String,
    pub values: Vec<String>,
    pub range: Option<(u32, u32)>,
    pub value: Option<String>,
    pub default: Option<String>,
    pub required: bool,
    pub note: String,
}

/// Ein Kommunikationsport mit seinen Klemmen, beschriftet nach den Einstellungen.
#[derive(Serialize, Clone, Debug)]
pub struct PortView {
    pub name: String,
    pub protocol: String,
    /// logische Portnummer der CPU (Saia: Steckplatz n → 1n0 / 1n1)
    pub logical: Option<String>,
    pub terminals: Vec<TermView>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ModuleView {
    pub info: ModuleSummary,
    pub tag: String,
    pub channels: Vec<ChannelView>,
    pub bus_5v: Option<u32>,
    pub bus_vplus: Option<u32>,
    pub notes: Vec<String>,
    pub connector: String,
    pub settings: Vec<SettingView>,
    pub ports: Vec<PortView>,
    /// wo die Kartenübersicht gezeichnet ist, leer: nicht gezeichnet
    pub drawn: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SlotView {
    pub slot: u16,
    pub base: Option<u32>,
    pub unit: String,
    pub module: Option<ModuleView>,
    pub state: Option<Severity>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StationView {
    pub id: u32,
    pub tag: String,
    pub name: String,
    pub family: String,
    pub family_name: String,
    pub head: ModuleSummary,
    pub holders: Vec<String>,
    pub bus_addr: Option<u16>,
    pub rio: bool,
    pub provisional: bool,
    pub slots: Vec<SlotView>,
    /// je Klasse (DI, DO, AI, AO): belegt, vorhanden
    pub usage: Vec<(IoClass, usize, usize)>,
    pub state: Option<Severity>,
    /// wo das Stationssymbol gezeichnet ist, leer: nicht gezeichnet
    pub drawn: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct DemandView {
    pub dp: String,
    pub device: String,
    pub class: IoClass,
    pub signal: Option<String>,
    pub text: String,
    /// wo der Datenpunkt liegt: Kennzeichen Modul und Kanal
    pub placed: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct PlcOverview {
    pub stations: Vec<StationView>,
    pub findings: Vec<Finding>,
    pub demands: Vec<DemandView>,
    pub families: Vec<(String, String)>,
    pub errors: usize,
    pub warnings: usize,
    /// das gewählte SPS-Symbol im Blatt (Verknüpfen)
    pub selected: Option<PlcSelection>,
    /// gezeichnete Stationen und Karten ohne SPS-Daten (lassen sich übernehmen)
    pub orphans: usize,
    /// Prinzipblätter mit SPS-Symbolen (dort sind sie keine Geräte)
    pub on_principle: Vec<i64>,
    /// Kanal-Boxen im Schema ohne Kanal
    pub loose: Vec<super::plcdraw::LooseBox>,
    /// SPS aus Kartenblättern in EWF Darstellung gelesen: Datenpunkt und Funktionstext stehen in der Zeichnung,
    /// Gerät, Signal und Brücke nicht
    pub native: bool,
}

fn worst<'a>(fs: impl Iterator<Item = &'a Finding>) -> Option<Severity> {
    fs.map(|f| f.severity).min()
}

/// Alles für den Reiter „Steuerung“: Stationen mit Steckplätzen, Modulen und Kanälen, Befunde, offene Datenpunkte.
pub fn overview(w: &Workspace) -> PlcOverview {
    let cat = plc_catalog();
    // Schema mit Karten in EWF eigener Darstellung: die SPS-Daten kommen aus der Zeichnung
    let native = super::plcnative::derive(w, &cat);
    let proj = native.as_ref().map(|d| d.proj.clone()).unwrap_or_else(|| w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default());
    let dem = demands(w);
    let mut findings = check(&cat, &proj, &CheckContext { demands: &dem, wired: &[], reserve_pct: None });
    if let Some(d) = &native {
        for m in &d.mismatches {
            // Kanalzeilen einer Karte liegen in derselben Spalte: dort sagen Karte und Kanal mehr als die Lage
            let wo = if m.side == "Box" { format!("Box /{}", m.lage) } else { format!("Kanalzeile {} {}", proj.station(m.station).map(|s| s.module_tag(m.slot)).unwrap_or_default(), m.channel) };
            let mut f = Finding::new("PLC030", Severity::Warning, format!("{wo} zeigt einen alten Text: {}.", m.fields.join(", "))).at(m.station, Some(m.slot), Some(&m.channel));
            f.fix = Some(msplc::check::Fix { label: "Nachführen".into(), command: "plc.refresh".into(), arg: String::new() });
            findings.push(f);
        }
    }
    let idx = super::plcdraw::drawn_index(w);
    let mut stations = Vec::new();
    for st in &proj.stations {
        let mut l = layout(&cat, st);
        // aus der Zeichnung: Karten, deren Steckplatz CPU und Träger (noch) nicht zeigen, stehen trotzdem da
        if native.is_some() {
            for pm in &st.modules {
                if !l.slots.iter().any(|s| s.slot == pm.slot) {
                    l.slots.push(msplc::layout::SlotInfo { slot: pm.slot, unit: usize::MAX, base: None });
                }
            }
            l.slots.sort_by_key(|s| s.slot);
        }
        let head = cat.get(&st.head).map(summary).unwrap_or_else(|| ModuleSummary {
            typ: st.head.clone(),
            title: "unbekannt".into(),
            family: st.family.clone(),
            kind: ModuleKind::Cpu,
            summary: String::new(),
            lifecycle: String::new(),
            checked: false,
            incomplete: String::new(),
            source: String::new(),
            url: String::new(),
            slots: 0,
        });
        let of_station = |f: &&Finding| f.station == Some(st.id);
        let mut slots = Vec::new();
        for s in &l.slots {
            let m = msplc::assign::module_type(&cat, st, &l, s.slot);
            let module = m.map(|m| {
                let channels = m
                    .channels
                    .iter()
                    .map(|c| {
                        let uses = st
                            .uses_of(s.slot, &c.name)
                            .into_iter()
                            .map(|u| UseView { dp: u.dp.clone(), device: u.device.clone(), class: u.class, signal: u.signal.map(|x| x.code().to_string()), text: u.text.clone() })
                            .collect();
                        ChannelView {
                            name: c.name.clone(),
                            kind: c.kind.code().into(),
                            address: msplc::layout::address(&l, s.slot, c.index),
                            terminals: c
                                .terminals
                                .iter()
                                .map(|t| TermView { id: t.terminal.clone(), label: m.terminal(&t.terminal).map(|x| x.label.clone()).unwrap_or_default(), role: t.role.code().into() })
                                .collect(),
                            reference: c.reference.clone(),
                            signals: c.signals.iter().map(|x| (x.code().to_string(), x.label().to_string())).collect(),
                            config: serde_json::to_value(c.config).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                            options: c.options.iter().map(|o| OptionView { key: o.key.clone(), signals: o.signals.iter().map(|x| x.code().to_string()).collect(), detail: o.detail.clone() }).collect(),
                            setting: st.config_of(s.slot, &c.name, l.rio).map(str::to_string),
                            manual: c.manual,
                            uses,
                            state: worst(findings.iter().filter(of_station).filter(|f| f.slot == Some(s.slot) && f.channel.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(&c.name)))),
                            drawn: match &native {
                                Some(d) => d.channel(st.id, s.slot, &c.name),
                                None => idx.channel(&st.module_tag(s.slot), &c.name),
                            },
                        }
                    })
                    .collect();
                let empty = BTreeMap::new();
                let values = st.settings_of(s.slot, l.rio).unwrap_or(&empty);
                let settings = m
                    .settings
                    .iter()
                    .map(|x| SettingView {
                        key: x.key.clone(),
                        label: x.label.clone(),
                        kind: serde_json::to_value(x.kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                        values: x.values.clone(),
                        range: x.range,
                        value: values.get(&x.key).cloned(),
                        default: x.default.clone(),
                        required: x.required,
                        note: x.note.clone(),
                    })
                    .collect();
                let ports = m
                    .ports
                    .iter()
                    .enumerate()
                    .map(|(i, port)| {
                        let protocol = port.variants.iter().find(|v| values.get(&port.select) == Some(&v.value)).map(|v| v.protocol.clone()).unwrap_or_else(|| port.protocol.clone());
                        // Saia PCD3.F2xx: Steckplatz n hat die logischen Ports 1n0 (x.0) und 1n1 (x.1)
                        let logical = (m.kind == ModuleKind::Comm && st.family == "saia.pcd3" && port.name.starts_with("x.")).then(|| format!("Port 1{}{}", s.slot, i));
                        let terminals = port.terminals.iter().map(|t| TermView { id: t.clone(), label: m.terminal_label(t, values).unwrap_or_default(), role: String::new() }).collect();
                        PortView { name: port.name.clone(), protocol, logical, terminals }
                    })
                    .collect();
                ModuleView {
                    info: summary(m),
                    tag: st.module_tag(s.slot),
                    channels,
                    bus_5v: m.bus_5v,
                    bus_vplus: m.bus_vplus,
                    notes: m.notes.clone(),
                    connector: m.connector.clone(),
                    settings,
                    ports,
                    drawn: match &native {
                        Some(d) => d.cards.get(&(st.id, s.slot)).cloned().unwrap_or_default(),
                        None => idx.bound(if l.rio { st.sym } else { st.module_at(s.slot).and_then(|p| p.sym) }, &st.module_tag(s.slot), true),
                    },
                }
            });
            let unit = l.units.get(s.unit).map(|u| u.typ.clone()).unwrap_or_default();
            slots.push(SlotView { slot: s.slot, base: s.base, unit, module, state: worst(findings.iter().filter(of_station).filter(|f| f.slot == Some(s.slot))) });
        }
        let usage = IoClass::ALL
            .iter()
            .map(|c| {
                let cap: usize = l.slots.iter().filter_map(|s| msplc::assign::module_type(&cat, st, &l, s.slot)).map(|m| m.capacity(*c)).sum();
                (*c, st.uses.iter().filter(|u| u.class == Some(*c)).count(), cap)
            })
            .collect();
        stations.push(StationView {
            id: st.id,
            tag: st.tag.clone(),
            name: st.name.clone(),
            family: st.family.clone(),
            family_name: family(&st.family).map(|f| f.name.to_string()).unwrap_or_else(|| st.family.clone()),
            head,
            holders: st.holders.clone(),
            bus_addr: st.bus_addr,
            rio: l.rio,
            provisional: l.provisional,
            slots,
            usage,
            state: worst(findings.iter().filter(of_station)),
            drawn: match &native {
                Some(d) => d.cpus.get(&st.id).cloned().unwrap_or_default(),
                None if l.rio => String::new(),
                None => idx.bound(st.sym, &st.tag, false),
            },
        });
    }
    let demands = dem
        .iter()
        .map(|d| {
            let placed = proj.find_dp(&d.dp).first().and_then(|(sid, slot, ch)| proj.station(*sid).map(|st| format!("{} {ch}", st.module_tag(*slot))));
            DemandView { dp: d.dp.clone(), device: d.device.clone(), class: d.class, signal: d.signal.map(|s| s.code().to_string()), text: d.text.clone(), placed }
        })
        .collect();
    let errors = findings.iter().filter(|f| f.severity == Severity::Error).count();
    let warnings = findings.iter().filter(|f| f.severity == Severity::Warning).count();
    PlcOverview {
        stations,
        findings,
        demands,
        families: FAMILIES.iter().map(|f| (f.id.to_string(), f.name.to_string())).collect(),
        errors,
        warnings,
        selected: selection(w),
        orphans: super::plcdraw::orphans(w),
        on_principle: super::plcdraw::on_principle(w),
        loose: super::plcdraw::loose(w),
        native: native.is_some(),
    }
}

// ------------------------------------------------------------------ Änderungen

/// E/A-Belegung eines Schemas mit Kartenblättern: Datenpunkt und Funktionstext stehen in der Kanalzeile (`sTx1`, `sTx3`);
/// die Box zieht mit (`Session::set_object_text`). Ein Rückgängig-Schritt.
fn assign_native(w: &mut Workspace, d: &super::plcnative::Derived, args: &[(String, String)]) -> CommandOut {
    let plan = (|| -> Result<(i64, Field, String, String), String> {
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
    let found = w.session.as_mut().and_then(|s| {
        let (pg, _) = s.sym_objects(row)?;
        let m = s.model(pg)?;
        // die Kanalzeile steht meist in einer gesperrten Gruppe
        let t = m.dev_texts().chain(m.locked_devices.iter().flat_map(|d| &d.texts)).filter(|t| t.device == Some(row.dev()) && t.field == field).min_by_key(|t| (m.pos_of(t.id), t.id))?;
        Some((pg, t.id.slot_in(&m)))
    });
    let Some((pg, i)) = found else { return out(w, false, "Die Kanalzeile hat dieses Feld nicht.", vec![]) };
    w.checkpoint();
    if let Some(s) = w.session.as_mut() {
        s.set_object_text(pg, i, &wert);
    }
    w.touch_all();
    out(w, true, format!("{what}: {}", if wert.is_empty() { "geleert".to_string() } else { wert }), vec![])
}

/// Ein Schritt an der SPS-Hardware: Rückgängig-Punkt mit Sidecar, `f` auf einer Kopie, bei Erfolg übernehmen und
/// speichern. Fehler lassen alles, wie es war.
fn edit(w: &mut Workspace, f: impl FnOnce(&Catalog, &mut PlcProject) -> Result<String, String>) -> CommandOut {
    if !w.is_open() || !ensure_kp(w) {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let cat = plc_catalog();
    // Schema mit Kartenblättern in EWF Darstellung: die Zeichnung gilt, das Datenmodell ist nur abgeleitet
    // (Bearbeiten über die Tabelle folgt mit Etappe 2 des Umbaus, docs/sps-plan.md)
    if let Some(d) = super::plcnative::derive(w, &cat) {
        let mut proj = d.proj.clone();
        return match f(&cat, &mut proj) {
            Err(e) => out(w, false, e, vec![]),
            Ok(msg) if proj == d.proj => out(w, true, msg, vec![]),
            Ok(msg) => {
                w.checkpoint();
                w.mark_side();
                match super::plcnatdraw::apply(w, &cat, &d, &proj) {
                    Ok(_) => {
                        w.touch_all();
                        w.follow_reset();
                        invalidate(w);
                        out(w, true, msg, vec![])
                    }
                    Err(e) => {
                        w.rollback();
                        out(w, false, e, vec![])
                    }
                }
            }
        };
    }
    let before = w.kp.as_ref().expect("ensure_kp: Projektdatei vorhanden").plc.clone();
    let mut proj = before.clone();
    match f(&cat, &mut proj) {
        Err(e) => out(w, false, e, vec![]),
        Ok(msg) => {
            if proj == before {
                return out(w, true, msg, vec![]);
            }
            w.checkpoint();
            w.mark_side();
            w.kp.as_mut().expect("ensure_kp: Projektdatei vorhanden").plc = proj;
            let mut msg = msg;
            if let Err(e) = save_kp(w) {
                msg = format!("{msg} {e}");
            }
            // gezeichnete SPS-Symbole folgen den Daten (Texte, Adressen, Verweise)
            let n = super::plcdraw::sync(w);
            if n > 0 {
                msg = format!("{msg} Schema nachgeführt.");
            }
            invalidate(w);
            out(w, true, msg, vec![])
        }
    }
}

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

fn forced(args: &[(String, String)]) -> bool {
    get(args, &["trotzdem", "erzwingen"]).is_some_and(yes)
}

/// Fehler einer Station (nur diese Codes), als Text für die Ablehnung.
fn station_errors(cat: &Catalog, proj: &PlcProject, id: u32, codes: &[&str]) -> Vec<String> {
    check(cat, proj, &CheckContext::default()).into_iter().filter(|f| f.station == Some(id) && f.severity == Severity::Error && codes.contains(&f.code)).map(|f| f.message).collect()
}

/// `plc.station`: `aktion=neu|aendern|loeschen`. Neu: `familie=saia.pcd3;kopf=PCD3.M5540;kennzeichen=-A1;name=…;traeger=PCD3.C100,PCD3.C200;bus=11`.
/// Ändern: `station=-A1` und die zu ändernden Felder (`traeger=` leer entfernt alle Träger).
pub fn station(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("neu").to_lowercase();
    // Schema mit Kartenblättern: eine neue Station ist ihre CPU im Schema
    if matches!(action.as_str(), "neu" | "anlegen") && super::plcnatdraw::is_native(w) {
        let typ = get(&args, &["kopf", "cpu", "typ", "modul"]).map(str::trim).unwrap_or("").to_string();
        return super::plcnatdraw::card_or_cpu(w, Some(&format!("typ={typ}")));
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
            let st = proj.station(id).expect("eben angelegt");
            let l = layout(cat, st);
            Ok(if l.rio { format!("Station {tag} ({}) angelegt.", head.typ) } else { format!("Station {tag} ({}) angelegt, {} Steckplätze.", head.typ, l.slot_count()) })
        }
        "aendern" | "ändern" => {
            let id = station_id(proj, &args)?;
            let st = proj.station_mut(id).expect("station_id prüft");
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
            let i = proj.stations.iter().position(|s| s.id == id).expect("station_id prüft");
            let st = proj.stations.remove(i);
            Ok(format!("Station {} gelöscht ({} Module, {} Zuordnungen).", st.tag, st.modules.len(), st.uses.len()))
        }
        other => Err(format!("Aktion „{other}“ unbekannt (neu, aendern, loeschen).")),
    })
}

const PLUG_CHECKS: [&str; 6] = ["PLC001", "PLC002", "PLC003", "PLC004", "PLC006", "PLC025"];

/// Steckt ein Modul in eine Station: in `slot` oder den ersten passenden freien Steckplatz. Prüft wie `plc.module`.
/// Gibt Steckplatz und Meldung zurück.
pub(crate) fn plug(cat: &Catalog, proj: &mut PlcProject, id: u32, typ: &str, slot: Option<u16>, tag: &str, force: bool) -> Result<(u16, String), String> {
    let m = cat.get(typ).ok_or_else(|| format!("{typ} ist im Katalog nicht bekannt."))?;
    let l = layout(cat, proj.station(id).ok_or("Station gibt es nicht.")?);
    if l.rio {
        return Err("E-Line-Module haben keine Steckplätze: die Kanäle gehören dem Modul selbst.".into());
    }
    let st = proj.station_mut(id).expect("eben geprüft");
    let slot = match slot {
        Some(s) => s,
        None => l
            .slots
            .iter()
            .map(|s| s.slot)
            .find(|s| {
                st.module_at(*s).is_none() && m.allowed_slots.is_none_or(|(a, b)| (a..=b).contains(s)) && !(m.is_analogue() && l.slot(*s).and_then(|x| x.base) == Some(msplc::layout::WATCHDOG_BASE))
            })
            .ok_or_else(|| format!("{}: kein passender freier Steckplatz in {}. Modulträger ergänzen oder einen Steckplatz freimachen.", m.typ, st.tag))?,
    };
    if let Some(p) = st.module_at(slot) {
        return Err(format!("Steckplatz {slot} ist mit {} belegt.", p.typ));
    }
    st.modules.push(Placed { slot, typ: m.typ.clone(), tag: tag.to_string(), ..Default::default() });
    st.modules.sort_by_key(|p| p.slot);
    let stag = st.tag.clone();
    let errs = station_errors(cat, proj, id, &PLUG_CHECKS);
    if !errs.is_empty() && !force {
        return Err(format!("Nicht gesteckt: {}", errs.join(" ")));
    }
    let base = l.slot(slot).and_then(|s| s.base).map(|b| format!(", Basisadresse {b}")).unwrap_or_default();
    Ok((slot, format!("{} in {stag} Steckplatz {slot} gesteckt{base}.", m.typ)))
}

fn list(v: Option<&str>) -> Vec<String> {
    v.unwrap_or("").split([',', ' ']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// `plc.module`: `aktion=stecken|entfernen|umstecken|tauschen;station=-A1;steckplatz=2;typ=PCD3.W340;nach=5;kennzeichen=-A1.2`.
/// Stecken ohne Steckplatz nimmt den ersten freien.
pub fn module(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("stecken").to_lowercase();
    // Schema mit Kartenblättern: eine Karte stecken heisst ihr Kartenblatt zeichnen
    if action == "stecken" && super::plcnatdraw::is_native(w) {
        return super::plcnatdraw::card_sheet(w, arg);
    }
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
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
                let st = proj.station_mut(id).expect("station_id prüft");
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
                let st = proj.station_mut(id).expect("station_id prüft");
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
                let st = proj.station_mut(id).expect("station_id prüft");
                let p = st.module_at_mut(slot).ok_or_else(|| format!("Steckplatz {slot} ist leer."))?;
                let old = std::mem::replace(&mut p.typ, m.typ.clone());
                p.config.retain(|ch, k| m.channel(ch).is_some_and(|c| c.option(k).is_some()));
                // Zuordnungen, die auf dem neuen Modul nicht mehr gehen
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

/// `plc.assign`: `aktion=zuweisen|loesen;station=-A1;steckplatz=0;kanal=E3;dp=L01.TF21.X01;geraet=-B1;klasse=AI;signal=Pt1000;text=…`.
/// Klasse und Signal kommen ohne Angabe aus dem Anlagenmodell (Datenpunkt). Eine fehlende Brücke wird gesetzt
/// (`bruecke=nein` verhindert das). `ersetzen=ja` überschreibt einen belegten Kanal, `verschieben=ja` holt den
/// Datenpunkt von einem anderen Kanal.
pub fn assign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("zuweisen").to_lowercase();
    if matches!(action.as_str(), "aendern" | "ändern") {
        if let Some(d) = super::plcnative::derive(w, &plc_catalog()) {
            return assign_native(w, &d, &args);
        }
    }
    let dem = demands(w);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let slot = slot_arg(&args, &["steckplatz", "slot", "platz"])?.unwrap_or(0);
        let channel = get(&args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_string();
        match action.as_str() {
            "loesen" | "lösen" | "frei" => {
                let dp = get(&args, &["dp", "datenpunkt"]).map(str::trim).unwrap_or("");
                let st = proj.station_mut(id).expect("station_id prüft");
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
                let m = msplc::assign::module_type(cat, proj.station(id).expect("station_id prüft"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
                let ch = m.channel(&channel).ok_or_else(|| format!("{} hat keinen Kanal {channel}.", m.typ))?.name.clone();
                // belegt? anderswo?
                let elsewhere: Vec<(u32, u16, String)> =
                    proj.find_dp(&dp).into_iter().map(|(a, b, c)| (a, b, c.to_string())).filter(|(a, b, c)| !(*a == id && *b == slot && c.eq_ignore_ascii_case(&ch))).collect();
                if !elsewhere.is_empty() && !get(&args, &["verschieben"]).is_some_and(yes) {
                    let (a, b, c) = &elsewhere[0];
                    let st = proj.station(*a).expect("find_dp liefert bestehende Stationen");
                    return Err(format!("{dp} liegt schon auf {} {c}. Mit verschieben=ja wird er hierher geholt.", st.module_tag(*b)));
                }
                let st = proj.station(id).expect("station_id prüft");
                let busy: Vec<String> = st.uses_of(slot, &ch).iter().filter(|u| u.dp != dp).map(|u| u.dp.clone()).collect();
                if !busy.is_empty() && !get(&args, &["ersetzen"]).is_some_and(yes) {
                    return Err(format!("{} {ch} ist mit {} belegt. Mit ersetzen=ja wird ersetzt.", st.module_tag(slot), busy.join(", ")));
                }
                // fehlende Brücke selbst setzen, dann prüfen
                let mut note = String::new();
                let auto_jumper = get(&args, &["bruecke", "brücke"]).is_none_or(yes);
                let mut findings = check_use(cat, st, slot, &ch, class, signal);
                if auto_jumper {
                    if let Some(fix) = findings.iter().find(|f| f.code == "PLC015" && f.severity == Severity::Error).and_then(|f| f.fix.clone()) {
                        let key = fix.arg.rsplit("stellung=").next().unwrap_or("").to_string();
                        let stm = proj.station_mut(id).expect("station_id prüft");
                        if l.rio {
                            stm.head_config.insert(ch.clone(), key.clone());
                        } else if let Some(p) = stm.module_at_mut(slot) {
                            p.config.insert(ch.clone(), key.clone());
                        }
                        note = format!(" {} {ch} auf {key} gesetzt.", m.channel(&ch).map(|c| c.config.label()).unwrap_or("Stellung"));
                        findings = check_use(cat, proj.station(id).expect("station_id prüft"), slot, &ch, class, signal);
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
                let stm = proj.station_mut(id).expect("station_id prüft");
                stm.uses.retain(|u| !(u.slot == slot && u.channel.eq_ignore_ascii_case(&ch)));
                stm.uses.push(ChannelUse { slot, channel: ch.clone(), dp: dp.clone(), device, class, signal, text });
                stm.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
                let addr = msplc::layout::address(&l, slot, m.channel(&ch).map(|c| c.index).unwrap_or(0)).map(|a| format!(" (Adresse {a})")).unwrap_or_default();
                Ok(format!("{dp} auf {} {ch}{addr}.{note}", stm.module_tag(slot)))
            }
            // ein Feld einer Zeile der E/A-Belegung: `feld=dp|geraet|text|signal;wert=…`. Ein leerer Datenpunkt löst die
            // Zeile; ein Feld auf einem freien Kanal legt die Zeile an (Datenpunkt vorläufig „Karte-Kanal“, änderbar).
            "aendern" | "ändern" => {
                let feld = get(&args, &["feld", "field"]).map(|s| s.trim().to_lowercase()).ok_or("Feld angeben (feld=dp, geraet, text, signal).")?;
                let wert = get(&args, &["wert", "value"]).unwrap_or("").trim().to_string();
                let st = proj.station(id).expect("station_id prüft");
                let m = msplc::assign::module_type(cat, st, &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
                let ch = m.channel(&channel).ok_or_else(|| format!("{} hat keinen Kanal {channel}.", m.typ))?.name.clone();
                let tag = st.module_tag(slot);
                let cur = st.uses_of(slot, &ch).first().map(|u| (*u).clone());
                if feld == "dp" && wert.is_empty() {
                    let stm = proj.station_mut(id).expect("station_id prüft");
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
                        // liegt der Datenpunkt anderswo, kommt er hierher (der Nutzer hat ihn hier eingetippt), mit Gerät und Text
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
                        let errors: Vec<String> = check_use(cat, proj.station(id).expect("station_id prüft"), slot, &ch, u.class, u.signal)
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
                let stm = proj.station_mut(id).expect("station_id prüft");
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

/// `plc.config`: `station=-A1;steckplatz=0;kanal=E3;stellung=T` (leer: Stellung entfernen); `kanal=E3,E4,E5` setzt mehrere
/// Kanäle in einem Schritt. Abgelehnt, wenn zugeordnete Datenpunkte mit der neuen Stellung nicht mehr gehen.
pub fn config(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let slot = slot_arg(&args, &["steckplatz", "slot"])?.unwrap_or(0);
        let wanted = list(get(&args, &["kanal", "kanaele", "kanäle", "channel"]));
        if wanted.is_empty() {
            return Err("Kanal angeben.".into());
        }
        let key = get(&args, &["stellung", "bruecke", "brücke", "option"]).map(str::trim).unwrap_or("");
        let m = msplc::assign::module_type(cat, proj.station(id).expect("station_id prüft"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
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
        let st = proj.station_mut(id).expect("station_id prüft");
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
        let st = proj.station(id).expect("station_id prüft");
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

/// `plc.auto`: offene Datenpunkte des Anlagenmodells auf freie, passende Kanäle der Station verteilen
/// (`station=-A1;reserve=10`). Setzt nötige Brücken. Meldet, was keinen Kanal fand.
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
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let st = proj.station_mut(id).expect("station_id prüft");
        for p in &props {
            let d = dem.iter().find(|d| d.dp == p.dp).expect("Vorschlag stammt aus den Datenpunkten");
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

/// `plc.setting`: eine Einstellung des Moduls (Abschlusswiderstand, Zusatzmodul auf Port x.1, Protokoll, Brücken am
/// E-Line-Bus …): `station=-A1;steckplatz=2;name=abschluss_x.0;wert=geschlossen` (leer: entfernen). E-Line: ohne Steckplatz.
pub fn setting(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let slot = slot_arg(&args, &["steckplatz", "slot"])?.unwrap_or(0);
        let name = get(&args, &["name", "einstellung"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Einstellung angeben (name=…).")?;
        let value = get(&args, &["wert", "value"]).map(str::trim).unwrap_or("");
        let m = msplc::assign::module_type(cat, proj.station(id).expect("station_id prüft"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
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
        let st = proj.station_mut(id).expect("station_id prüft");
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

// ------------------------------------------------------------------ Zeichnen

pub(crate) use super::plcdraw::apply_bind;
pub use super::plcdraw::{card, ensure_symbols_now, link, load_principle, on_open, place, plug_selected, refresh, selection, sheet, sync, unlink_selected, ChannelChoice, PlcBind, PlcSelection};
