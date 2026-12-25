//! Filter a hydraulic shortlist using cited interface evidence for each variant.
use super::*;
use kxproject::{
    planning::{selection::PumpSearch, Item, Value as Fact},
    ObjectId,
};

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Link {
    Wired,
    Bus,
}
#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Direction {
    Input,
    Output,
}
#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Signal {
    direction: Direction,
    range: String,
    pin: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Interface {
    link: Link,
    source: Source,
    signals: BTreeMap<String, Signal>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Comparison {
    search: PumpSearch,
    required: Interface,
    interfaces: BTreeMap<String, Interface>,
}

impl Interface {
    fn valid(&self) -> bool {
        let mut pins = BTreeSet::new();
        cited(&self.source)
            && !self.signals.is_empty()
            && self.signals.iter().all(|(role, s)| !role.trim().is_empty() && !s.range.trim().is_empty() && !s.pin.trim().is_empty() && pins.insert(s.pin.trim()))
    }
}

pub(super) fn compare(p: &Project, id: &str, item: &Item, input: Option<Comparison>) -> Result<Value, String> {
    if input.as_ref().is_some_and(|q| q.search.item != id || q.search.variants.len() > 128 || q.interfaces.len() > 128 || !q.required.valid()) {
        return Err("Pumpenzuordnung, Varianten und Schnittstelle prüfen.".into());
    }
    if let Some(ObjectId::Aggregate(a)) = item.binding {
        let existing = p.objects().aggregates.get(a).ok_or("Zuordnung fehlt.")?;
        if existing.article.trim().is_empty() {
            return Ok(json!({"state":"traceInstalled","action":"Artikel am eingebauten Gerät belegen.","binding":null}));
        }
        let conflict = input.as_ref().is_some_and(|q| !q.search.variants.is_empty() && !q.search.variants.iter().any(|v| v.row.article == existing.article));
        return Ok(json!({"state":if conflict {"installedConflict"} else {"installed"},"article":existing.article,
            "interface":existing.interface,"action":if conflict {Some("Bestandsartikel widerspricht der Auswahl. Zuordnung prüfen.")} else {None},"binding":null}));
    }
    if [Property::Power, Property::Communication].iter().any(|k| item.fields.get(k).is_some_and(|f| f.status == Status::Conflict)) {
        return Ok(json!({"state":"conflict","action":null,"binding":null}));
    }
    if item.fields.get(&Property::Power).is_some_and(|f| f.approved()) {
        return Ok(json!({"state":"rated","action":"Bestätigte Leistung für den Tabellenvergleich verwenden.","binding":null}));
    }
    let Some(q) = input else {
        return Ok(json!({"state":"missingDuty","action":"Welcher Volumenstrom und welche Förderhöhe sind belegt oder berechenbar?","binding":null}));
    };
    let search = &q.search;
    let mut ids = BTreeSet::new();
    if search.variants.iter().any(|v| !ids.insert(&v.row.article)) {
        return Err("Pumpenzuordnung, Varianten und Schnittstelle prüfen.".into());
    }
    if let Some(d) = item.fields.get(&Property::Communication) {
        let mode = if q.required.link == Link::Bus { "bus" } else { "wired" };
        if d.status == Status::Conflict || (d.approved() && d.selected.value != Some(Fact::Text(mode.into()))) {
            return Err("Schnittstelle widerspricht der Planung.".into());
        }
    }
    let missing: Vec<_> = ["flow", "head"].into_iter().filter(|k| !search.inputs.contains_key(*k)).collect();
    if !missing.is_empty() {
        let action = match missing.as_slice() {
            ["head"] => "Welche Förderhöhe in m ist belegt?",
            ["flow"] => "Welcher Volumenstrom ist belegt?",
            _ => "Welcher Volumenstrom und welche Förderhöhe sind belegt oder berechenbar?",
        };
        return Ok(json!({"state":"missingDuty","missing":missing,"inputs":search.inputs,"action":action,"binding":null}));
    }
    let mut result = p.planning().pump_candidates(search)?;
    let mut shortlist = vec![];
    let mut excluded = vec![];
    for row in result["candidates"].as_array().ok_or("Vergleich fehlt.")? {
        let article = row["row"]["article"].as_str().ok_or("Artikel fehlt.")?;
        let interface = q.interfaces.get(article);
        let reason = match interface {
            Some(i) if i.valid() && json!(i.source) == row["row"]["source"] => {
                if i.link != q.required.link {
                    Some("link")
                } else if !q.required.signals.iter().all(|(k, s)| i.signals.get(k) == Some(s)) {
                    Some("signals")
                } else {
                    None
                }
            }
            _ => Some("evidence"),
        };
        if let Some(reason) = reason {
            excluded.push(json!({"article":article,"reason":reason,"interface":interface}));
        } else {
            shortlist.push(json!({"variant":row,"interface":interface}));
        }
    }
    let (state, action) = match shortlist.len() {
        0 => ("uncovered", "Keine passende Variante belegt. Weitere geprüfte Daten beschaffen."),
        1 => ("candidate", "Kennlinie, Motorleistung und Anschluss der Variante prüfen."),
        _ => ("alternatives", "Passende Varianten anhand weiterer belegter Kriterien vergleichen."),
    };
    result["hydraulicCandidates"] = result["candidates"].take();
    result["candidates"] = json!(shortlist);
    result["interfaceExclusions"] = json!(excluded);
    result["required"] = json!(q.required);
    result["issue"] = Value::Null;
    result["state"] = json!(state);
    result["action"] = json!(action);
    Ok(result)
}
