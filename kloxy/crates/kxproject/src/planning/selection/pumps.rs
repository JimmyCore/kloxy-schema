//! Hydraulic screening for a new pump. No article selection or electrical design.
use super::*;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PumpSearch {
    pub item: String,
    pub reviewed_by: String,
    pub medium: Evidence,
    pub inputs: BTreeMap<String, Evidence>,
    pub variants: Vec<PumpVariant>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PumpVariant {
    pub medium: String,
    pub row: Row,
}

impl Planning {
    pub fn pump_candidates(&self, q: &PumpSearch) -> Result<serde_json::Value, String> {
        let item = self.items.get(&q.item).filter(|i| i.kind == Kind::Pump).ok_or("Pumpe fehlt")?;
        if item.binding.is_some() {
            return Err("Bestehende Pumpe zuerst auf Artikel und Belege prüfen.".into());
        }
        if item.fields.get(&Property::Power).is_some_and(|p| matches!(p.status, Status::Conflict | Status::Confirmed)) || q.inputs.contains_key("power") {
            return Err("Leistung klären oder bestätigten Tabellenvergleich verwenden.".into());
        }
        q.medium.source.validate()?;
        let Some(Value::Text(medium)) = &q.medium.value else { return Err("Medium fehlt.".into()) };
        if medium.trim().is_empty() || !q.medium.unit.is_empty() || q.reviewed_by.trim().is_empty() {
            return Err("Medium oder Eingabeprüfung fehlt.".into());
        }
        let parent = item.parent.as_ref().and_then(|id| self.items.get(id));
        for field in std::iter::once(item).chain(parent).filter_map(|i| i.fields.get(&Property::Medium)) {
            if field.status == Status::Conflict || (field.status == Status::Confirmed && field.selected.value != q.medium.value) {
                return Err("Medium widerspricht der Planung.".into());
            }
        }
        let mut values = BTreeMap::new();
        for (name, input) in &q.inputs {
            input.source.validate()?;
            let Some(Value::Number(n)) = input.value else { return Err(format!("{name}: Zahl fehlt")) };
            let unit = input.unit.as_str();
            let valid = match name.as_str() {
                "flow" => matches!(unit, "m³/h" | "m3/h" | "l/s" | "l/min"),
                "head" => unit == "m",
                "medium" => false,
                _ => !name.trim().is_empty() && !unit.trim().is_empty(),
            };
            if !valid || !n.is_finite() || (matches!(name.as_str(), "flow" | "head") && n <= 0.) {
                return Err(format!("{name}: Wert oder Einheit prüfen"));
            }
            values.insert(name.as_str(), (n, unit));
        }
        for name in ["flow", "head"] {
            if !values.contains_key(name) {
                return Err(format!("{name}: Betriebspunkt fehlt"));
            }
        }
        let mut candidates = Vec::new();
        let mut exclusions = Vec::new();
        for variant in &q.variants {
            let row = &variant.row;
            row.validate()?;
            if row.purpose != Purpose::Pump || variant.medium.trim().is_empty() {
                return Err("Pumpenvariante unvollständig.".into());
            }
            let mut gaps = Vec::new();
            if !medium.eq_ignore_ascii_case(&variant.medium) {
                gaps.push("medium");
            }
            for (&name, &(value, unit)) in &values {
                if !row.limits.get(name).is_some_and(|range| {
                    let cubic = |u: &str| matches!(u, "m³/h" | "m3/h");
                    let equivalent = name == "flow" && cubic(unit) && cubic(&range.unit);
                    range.contains(value, if equivalent { &range.unit } else { unit })
                }) {
                    gaps.push(name);
                }
            }
            for name in row.limits.keys() {
                if name != "power" && !values.contains_key(name.as_str()) {
                    gaps.push(name.as_str());
                }
            }
            if gaps.is_empty() {
                candidates.push(variant)
            } else {
                exclusions.push(serde_json::json!({"article":row.article,"source":row.source,"fields":gaps}));
            }
        }
        let issue = match candidates.len() {
            0 => Some("Keine geprüfte Abdeckung für Betriebspunkt und Randbedingungen."),
            1 => None,
            _ => Some("Mehrere Varianten. Welche Ausführung ist vorgesehen?"),
        };
        Ok(serde_json::json!({"item":q.item,"inputs":q.inputs,"medium":q.medium,"reviewed_by":q.reviewed_by,
            "method":"Bereichsvergleich ohne Kennliniennachweis","candidates":candidates,"excluded":exclusions,
            "issue":issue,"unchecked":["pump_curve","motor_rating","electrical_interface"],
            "preliminary":true,"binding":null,"safety_approved":false}))
    }
}
