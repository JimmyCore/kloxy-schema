//! Device types as an AI tool: `draft_device_type` writes what the AI read from a data sheet (connections, options) as
//! a draft type into the company catalog. Every value is estimated until a person confirms it in the device type
//! editor; the same saving as the editor (`devtype_edit::save_type`).

use crate::devtype_edit::{new_type, save_type};
use crate::workspace::Workspace;
use kxcatalog::{Conn, ConnRole, Current, DevOption, Limits, Origin};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// A connection as the data sheet shows it.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DraftConn {
    /// Klemme wie auf dem Gerät/Datenblatt ('L', '1', '14', 'Y')
    pub name: String,
    /// Beschriftung oder Funktion daneben ('Störmeldung', '+24 V'), sonst leer
    #[serde(default)]
    pub label: String,
    /// Rolle: l, n, pe, plus, zero, signal_in, signal_out, reference, coil_a1, coil_a2, contact_common, contact_make, contact_break, bus, shield, other. Leer: aus Name und Beschriftung geschätzt.
    #[serde(default)]
    pub role: String,
    /// höchste Spannung in V, wenn das Datenblatt sie nennt
    #[serde(default)]
    pub volts: Option<f64>,
    /// 'ac', 'dc' oder 'ac_dc'
    #[serde(default)]
    pub current: String,
    /// höchster Strom in A
    #[serde(default)]
    pub amps: Option<f64>,
    /// Signale, die der Anschluss liest oder gibt ('0–10 V', 'Pt1000')
    #[serde(default)]
    pub signals: Vec<String>,
}

/// An option of the device (fault contact, second signal) with the terminals it brings.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DraftOption {
    /// kurzer Schlüssel ('stoermeldung')
    pub key: String,
    /// Bezeichnung ('Störmeldung')
    pub label: String,
    pub connections: Vec<DraftConn>,
    /// gleicher Text bei Optionen, die sich ausschliessen ('Eingang'), sonst leer
    #[serde(default)]
    pub choice: String,
}

/// Input of `draft_device_type`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct DraftDeviceType {
    /// Hersteller
    #[serde(default)]
    pub maker: String,
    /// Typ wie auf dem Datenblatt
    pub typ: String,
    /// Bezeichnung ('Umwälzpumpe')
    #[serde(default)]
    pub name: String,
    /// alle Anschlüsse in der Reihenfolge des Datenblatts
    #[schemars(length(min = 1))]
    pub connections: Vec<DraftConn>,
    #[serde(default)]
    pub options: Vec<DraftOption>,
}

/// The role of a connection: a role key (`signal_in`), a role label (`Schliesser`), else guessed from name and label.
fn role_of(c: &DraftConn) -> ConnRole {
    let r = c.role.trim();
    if !r.is_empty() {
        for x in ConnRole::ALL {
            let key = serde_json::to_value(x).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
            if key.eq_ignore_ascii_case(r) || (!x.label().is_empty() && x.label().eq_ignore_ascii_case(r)) {
                return x;
            }
        }
    }
    kxcatalog::type_from::guess_role(&c.name, if r.is_empty() { &c.label } else { r })
}

fn conn(c: &DraftConn) -> Conn {
    let current = match c.current.trim().to_ascii_lowercase().replace(['/', ' ', '-'], "_").as_str() {
        "ac" => Some(Current::Ac),
        "dc" => Some(Current::Dc),
        "ac_dc" | "acdc" => Some(Current::AcDc),
        _ => None,
    };
    Conn {
        name: c.name.trim().into(),
        label: c.label.trim().into(),
        role: role_of(c),
        limits: Limits { volts: c.volts.filter(|v| *v > 0.0), current, amps: c.amps.filter(|a| *a > 0.0), signals: c.signals.clone(), ..Default::default() },
        origin: Origin::Estimated,
        ..Default::default()
    }
}

impl Workspace {
    /// `draft_device_type`: a draft type in the company catalog, all values estimated.
    pub(crate) fn ai_draft_device_type(&mut self, a: DraftDeviceType) -> Result<(Value, String), String> {
        let mut t = new_type(&a.maker, &a.typ, &a.name)?;
        t.connections = a.connections.iter().map(conn).collect();
        t.options = a
            .options
            .iter()
            .map(|o| DevOption { key: o.key.trim().into(), label: o.label.trim().into(), connections: o.connections.iter().map(conn).collect(), choice: o.choice.trim().into(), ..Default::default() })
            .collect();
        let id = t.meta.id.clone();
        let n = kxcatalog::type_from::estimated(&t);
        save_type(None, t, true).map_err(|e| format!("{e} Bestehende Gerätetypen ändert der Nutzer im Symbol-Editor, Reiter „Gerätetyp“."))?;
        let roles: Vec<String> = a.connections.iter().map(|c| format!("{} {}", c.name.trim(), role_of(c).label()).trim().to_string()).collect();
        Ok((
            json!({ "ok": true, "id": id, "connections": roles, "options": a.options.len(), "estimated": n, "note": "Entwurf: alle Werte geschätzt, bis der Nutzer sie im Symbol-Editor (Reiter „Gerätetyp“) bestätigt." }),
            format!("Gerätetyp {} als Entwurf angelegt ({n} Anschlüsse geschätzt)", a.typ.trim()),
        ))
    }
}
