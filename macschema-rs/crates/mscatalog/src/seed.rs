//! Starting content: the 18 AKS codes the editor knew before the catalog existed
//! (`msedit::shell::structui::AGGREGATES`), each with its target data points.
//!
//! All entries start as drafts. The catalog administrator checks and releases them.
//! Function letters follow `msformat::session::datapoints` (A alarm, B state, R feedback,
//! S command, X measurement, Y setpoint).

use crate::model::*;

fn dp(function: Function, channel: Channel, text: &str, required: bool) -> DatapointTemplate {
    DatapointTemplate { function, channel, text: text.into(), required, when: None }
}

fn when(mut d: DatapointTemplate, param: &str, equals: &[&str]) -> DatapointTemplate {
    d.when = Some(Condition { param: param.into(), equals: equals.iter().map(|s| s.to_string()).collect() });
    d
}

fn param(key: &str, label: &str, unit: &str, default: Option<&str>, choices: &[&str]) -> ParamDef {
    ParamDef { key: key.into(), label: label.into(), unit: unit.into(), default: default.map(|s| s.to_string()), choices: choices.iter().map(|s| s.to_string()).collect() }
}

/// Rated data of a motor load (free input).
fn motor_params() -> Vec<ParamDef> {
    vec![param("power_kw", "Leistung", "kW", None, &[]), param("current_a", "Nennstrom", "A", None, &[]), param("voltage_v", "Spannung", "V", Some("400"), &["230", "400"])]
}

fn make(code: &str, name: &str, trades: &[&str], category: &str, symbol: Option<&str>, params: Vec<ParamDef>, datapoints: Vec<DatapointTemplate>) -> AggregateType {
    AggregateType {
        meta: Meta::new(&format!("aggr.{}", code.to_lowercase())),
        code: code.into(),
        name: name.into(),
        trades: trades.iter().map(|s| s.to_string()).collect(),
        category: category.into(),
        symbol: symbol.map(|s| s.to_string()),
        electrical: None,
        params,
        datapoints,
        note: String::new(),
    }
}

/// The starting aggregate types (all drafts).
pub fn default_types() -> Vec<AggregateType> {
    use Channel::*;
    use Function::*;
    let drive = || param("drive", "Antrieb", "", Some("direkt"), &["direkt", "fu"]);
    let control = |default: &str| param("control", "Ansteuerung", "", Some(default), &["auf-zu", "3-punkt", "stetig"]);
    let mut v = Vec::new();

    let mut p = vec![drive()];
    p.extend(motor_params());
    v.push(make(
        "PU",
        "Pumpe",
        &["H", "K", "S", "L"],
        "Antriebe",
        None,
        p,
        vec![
            dp(S, Do, "Ein/Aus", true),
            dp(B, Di, "Betrieb", true),
            dp(A, Di, "Störung", true),
            dp(B, Di, "Schalter Auto", false),
            when(dp(Y, Ao, "Drehzahl", true), "drive", &["fu"]),
            when(dp(X, Ai, "Istdrehzahl", false), "drive", &["fu"]),
        ],
    ));

    let mut p = vec![drive()];
    p.extend(motor_params());
    v.push(make(
        "VE",
        "Ventilator",
        &["L", "K"],
        "Antriebe",
        None,
        p,
        vec![
            dp(S, Do, "Ein/Aus", true),
            dp(B, Di, "Betrieb", true),
            dp(A, Di, "Störung", true),
            dp(B, Di, "Schalter Auto", false),
            when(dp(Y, Ao, "Drehzahl", true), "drive", &["fu"]),
            when(dp(X, Ai, "Istdrehzahl", false), "drive", &["fu"]),
        ],
    ));

    v.push(make(
        "KL",
        "Motorklappe",
        &["L"],
        "Antriebe",
        Some("KTZ001"),
        vec![control("auf-zu")],
        vec![
            when(dp(S, Do, "Auf/Zu", true), "control", &["auf-zu"]),
            when(dp(S, Do, "Auf", true), "control", &["3-punkt"]),
            when(dp(S, Do, "Zu", true), "control", &["3-punkt"]),
            when(dp(Y, Ao, "Stellung Soll", true), "control", &["stetig"]),
            dp(B, Di, "Endlage Auf", false),
            dp(B, Di, "Endlage Zu", false),
            when(dp(X, Ai, "Stellung Ist", false), "control", &["stetig"]),
        ],
    ));

    v.push(make(
        "RV",
        "Regelventil",
        &["H", "L", "K", "S"],
        "Antriebe",
        Some("KTY001"),
        vec![control("stetig")],
        vec![
            when(dp(Y, Ao, "Stellung Soll", true), "control", &["stetig"]),
            when(dp(S, Do, "Auf", true), "control", &["3-punkt"]),
            when(dp(S, Do, "Zu", true), "control", &["3-punkt"]),
            when(dp(S, Do, "Auf/Zu", true), "control", &["auf-zu"]),
            when(dp(X, Ai, "Stellung Ist", false), "control", &["stetig"]),
        ],
    ));

    let mut p = vec![param("bus", "Anbindung", "", Some("analog"), &["analog", "bus"])];
    p.extend(motor_params());
    v.push(make(
        "FU",
        "Frequenzumrichter",
        &["H", "L", "K"],
        "Antriebe",
        None,
        p,
        vec![
            dp(S, Do, "Freigabe", true),
            dp(B, Di, "Betrieb", true),
            dp(A, Di, "Störung", true),
            when(dp(Y, Ao, "Sollwert", true), "bus", &["analog"]),
            when(dp(X, Ai, "Istwert", false), "bus", &["analog"]),
            when(dp(X, Bus, "Betriebsdaten", false), "bus", &["bus"]),
        ],
    ));

    v.push(make(
        "BK",
        "Brandschutzklappe",
        &["L"],
        "Antriebe",
        None,
        vec![],
        vec![dp(S, Do, "Ansteuerung Auf/Zu", true), dp(B, Di, "Stellung Auf", true), dp(B, Di, "Stellung Zu", false), dp(A, Di, "Störung", false)],
    ));

    v.push(make("TF", "Temperaturfühler", &["H", "L", "K", "S"], "Fühler", Some("KTB001"), vec![], vec![dp(X, Ai, "Temperatur", true)]));
    v.push(make("TW", "Temperaturwächter", &["H", "L", "K", "S"], "Wächter", None, vec![], vec![dp(A, Di, "Temperatur Grenzwert", true)]));
    v.push(make("DD", "Druckdifferenzfühler", &["L", "H", "K"], "Fühler", None, vec![], vec![dp(X, Ai, "Differenzdruck", true)]));
    v.push(make("DW", "Druckdifferenzwächter", &["L", "H", "K"], "Wächter", None, vec![], vec![dp(A, Di, "Differenzdruck Grenzwert", true)]));
    v.push(make("FS", "Frostschutz", &["L"], "Wächter", None, vec![], vec![dp(A, Di, "Frostgefahr", true)]));
    v.push(make("FI", "Filterüberwachung", &["L"], "Wächter", None, vec![], vec![dp(A, Di, "Filter verschmutzt", true)]));
    v.push(make("VR", "Volumenstromregler", &["L"], "Antriebe", None, vec![], vec![dp(Y, Ao, "Volumenstrom Soll", true), dp(X, Ai, "Volumenstrom Ist", true)]));
    v.push(make(
        "RW",
        "Rotations-WRG",
        &["L"],
        "Antriebe",
        None,
        vec![],
        vec![dp(S, Do, "Ein/Aus", true), dp(Y, Ao, "Drehzahl", true), dp(A, Di, "Störung", true), dp(B, Di, "Betrieb", false)],
    ));
    v.push(make(
        "WZ",
        "Wärmezähler",
        &["H", "K"],
        "Zähler",
        None,
        vec![param("interface", "Schnittstelle", "", Some("m-bus"), &["m-bus", "impuls"])],
        vec![when(dp(X, Bus, "Energie / Leistung", true), "interface", &["m-bus"]), when(dp(X, Di, "Energieimpuls", true), "interface", &["impuls"])],
    ));
    v.push(make("HS", "Handschalter", &["H", "L", "K", "S"], "Schalter", None, vec![], vec![dp(B, Di, "Schalterstellung", true)]));
    v.push(make("RS", "Revisionsschalter", &["H", "L", "K", "S"], "Schalter", None, vec![], vec![dp(B, Di, "Revision aktiv", false)]));
    v.push(make("LA", "Signallampe", &["H", "L", "K", "S"], "Meldeeinrichtung", None, vec![], vec![dp(S, Do, "Ansteuerung", true)]));
    v
}

/// The trade presets of the editor (`structui::TRADES`): letter, name.
pub const TRADES: &[(&str, &str)] = &[("H", "Heizung"), ("L", "Lüftung / Klima"), ("K", "Kälte"), ("S", "Sanitär"), ("E", "Elektro"), ("G", "Gebäudeautomation / SGK")];
