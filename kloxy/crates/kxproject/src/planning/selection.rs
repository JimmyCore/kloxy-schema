//! A reviewed table is an input, never a safety release.
use super::*;
use kxcatalog::equipment::Range;
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Pump,
    Valve,
    Feeder,
    Protection,
    Switching,
    Cable,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub purpose: Purpose,
    pub source: Source,
    pub reviewed_by: String,
    pub limits: BTreeMap<String, Range>,
    pub article: String,
    pub alternatives: Vec<String>,
    pub unchecked: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lookup {
    pub item: String,
    pub purpose: Purpose,
    pub inputs: BTreeMap<String, Evidence>,
    pub reviewed_by: String,
    pub rows: Vec<Row>,
}
mod pumps;
pub use pumps::{PumpSearch, PumpVariant};

impl Row {
    fn validate(&self) -> Result<(), String> {
        self.source.validate()?;
        if self.reviewed_by.trim().is_empty() || self.article.trim().is_empty() || self.limits.values().any(|r| !r.contains(r.min, &r.unit)) {
            return Err("Tabelle ungeprüft oder ungültig".into());
        }
        Ok(())
    }
}
impl Planning {
    pub fn lookup_equipment(&self, q: &Lookup) -> Result<serde_json::Value, String> {
        let item = self.items.get(&q.item).ok_or("Planungseintrag fehlt")?;
        let mut inputs = q.inputs.clone();
        if q.reviewed_by.trim().is_empty() {
            return Err("Eingaben ungeprüft".into());
        }
        let mut required = vec![];
        match q.purpose {
            Purpose::Valve if item.kind == Kind::Valve => required.extend(["flow", "pressure_drop"]),
            Purpose::Valve => return Err("Ventil fehlt".into()),
            _ => {
                if q.purpose == Purpose::Pump && item.kind != Kind::Pump {
                    return Err("Pumpe fehlt".into());
                }
                let d = item.fields.get(&Property::Power).filter(|d| d.status == Status::Confirmed).ok_or("Leistung nicht bestätigt")?;
                if inputs.insert("power".into(), d.selected.clone()).is_some() {
                    return Err("Leistung aus Planung übernehmen".into());
                }
                required.push("power");
                if q.purpose == Purpose::Pump {
                    required.extend(["flow", "head"])
                } else {
                    required.push("voltage")
                }
                if q.purpose == Purpose::Cable {
                    required.extend(["length", "current"])
                }
            }
        }
        let mut values = BTreeMap::new();
        for (key, e) in &inputs {
            e.source.validate()?;
            let Some(Value::Number(n)) = e.value else { return Err(format!("{key}: Zahl fehlt")) };
            if !n.is_finite() || n <= 0.0 || e.unit.trim().is_empty() {
                return Err(format!("{key}: Wert oder Einheit prüfen"));
            }
            values.insert(key.clone(), if key == "power" { (e.power_kw().ok_or("Leistungseinheit fehlt")?, "kW") } else { (n, &e.unit[..]) });
        }
        for key in required {
            if !values.contains_key(key) {
                return Err(format!("{key}: Eingabe fehlt"));
            }
        }
        let mut applicable = vec![];
        for row in q.rows.iter().filter(|r| r.purpose == q.purpose) {
            row.validate()?;
            if row.limits.len() == values.len() && values.iter().all(|(k, (n, u))| row.limits.get(k).is_some_and(|r| r.contains(*n, u))) {
                applicable.push(row)
            }
        }
        let issue = match applicable.len() {
            0 => Some("Keine Abdeckung"),
            1 => None,
            _ => Some("Widersprüchliche Tabellen"),
        };
        Ok(
            serde_json::json!({"inputs":inputs,"reviewed_by":q.reviewed_by,"method":"Tabellenvergleich einschliesslich beider Grenzen","matches":applicable,"evaluated":q.rows,"issue":issue,"safety_approved":false,"unchecked":"Anlagenspezifische Fachprüfung erforderlich"}),
        )
    }
}
