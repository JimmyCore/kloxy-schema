//! Signal evidence is data only. Resolve it before starting a proposal.
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Clone, serde::Serialize, Deserialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Explicit,
    Company,
    Inferred,
}

#[derive(Clone, serde::Serialize, Deserialize, JsonSchema, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub basis: Basis,
    pub source: String,
    pub signal: String,
}

#[derive(Clone, serde::Serialize, Deserialize, JsonSchema, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub code: String,
    pub aggregate: String,
    pub part: String,
    pub evidence: Vec<Evidence>,
}

impl Choice {
    pub fn resolve(&self, reply: Option<&str>) -> Result<String, String> {
        let key = format!("{} {} {}", self.code, self.aggregate, self.part);
        if self.evidence.iter().any(|e| e.source.trim().is_empty() || e.signal.trim().is_empty() || e.signal.contains(['\n', '\r'])) {
            return Err(format!("{key} · Signal und Quelle vollständig angeben."));
        }
        let best = self.evidence.iter().map(|e| &e.basis).min();
        let values: std::collections::BTreeSet<_> = self.evidence.iter().filter(|e| Some(&e.basis) == best).map(|e| e.signal.trim()).collect();
        if values.len() == 1 && best != Some(&Basis::Inferred) {
            return Ok(values.first().unwrap().to_string());
        }
        let prefix = format!("{key} = ");
        if let Some(value) =
            reply.and_then(|s| s.trim().strip_prefix(&prefix)).map(str::trim).filter(|value| !value.is_empty() && !value.contains(['\r', '\n']) && (values.is_empty() || values.contains(*value)))
        {
            return Ok(value.into());
        }
        let citations = self.evidence.iter().map(|e| format!("{} ({})", e.signal, e.source)).collect::<Vec<_>>().join(", ");
        Err(format!("{key} · {citations} · Welches Signal gilt? Bitte mit «{prefix}Signal» antworten."))
    }
}

#[test]
fn conflicting_evidence_needs_a_scoped_user_reply() {
    let c: Choice = serde_json::from_value(serde_json::json!({"code":"H1","aggregate":"aggregate:5","part":"FB","evidence":[
    {"basis":"explicit","source":"Liste A","signal":"DI"},{"basis":"explicit","source":"Plan B","signal":"AI"}]}))
    .unwrap();
    let err = c.resolve(Some("H1 aggregate:4 FB = DI")).unwrap_err();
    assert!(err.contains("Liste A") && err.contains("Plan B"));
    assert_eq!(c.resolve(Some("H1 aggregate:5 FB = DI")).unwrap(), "DI");
}
