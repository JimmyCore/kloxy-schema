//! Plan des Leiters: Der Agent schreibt zu Beginn mit `make_plan` einen kurzen Plan, der im Chat
//! steht, und hakt Schritte mit `plan_step` ab. Der Plan ändert nichts am Dokument; er macht die Arbeit des
//! Agenten für den Nutzer sichtbar und zeigt am Ende, was offen blieb.

use schemars::JsonSchema;
use serde::Deserialize;

pub(crate) const MIN_STEPS: usize = 2;
pub(crate) const MAX_STEPS: usize = 10;

/// Eingabe von `make_plan`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct MakePlan {
    #[schemars(with = "Vec<StepSchema>", length(min = 2, max = 10))]
    pub steps: Vec<StepIn>,
}

/// Ein Schritt: als Text oder mit Blatt (Modelle schreiben beides).
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum StepIn {
    Text(String),
    Paged {
        text: String,
        #[serde(default)]
        page: Option<i64>,
    },
}

// So sieht das Modell einen Schritt. (nur Schema; Kommentar mit // geht nicht ins Schema)
#[derive(JsonSchema)]
#[allow(dead_code)] // nur Schema
struct StepSchema {
    /// z. B. 'Vorlaufpumpe 1~ als Abgang bei x=400 setzen'
    text: String,
    /// Blatt des Schritts
    page: Option<i64>,
}

/// Eingabe von `plan_step`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct PlanStep {
    /// Nummer des Schritts ab 1
    pub step: usize,
    /// ohne Angabe: erledigt
    #[serde(default)]
    pub status: Option<StepStatus>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StepStatus {
    Erledigt,
    Offen,
}

/// Die Schritte des Plans: 2 bis 10, nicht leer, höchstens 200 Zeichen; das Blatt ist freiwillig.
pub(crate) fn steps_of(a: &MakePlan) -> Result<Vec<(String, Option<i64>)>, String> {
    let n = a.steps.len();
    if !(MIN_STEPS..=MAX_STEPS).contains(&n) {
        return Err(format!("{MIN_STEPS} bis {MAX_STEPS} Schritte angeben (es waren {n}). Ein Plan für einen einzigen Schritt ist unnötig."));
    }
    let mut out = Vec::new();
    for (i, s) in a.steps.iter().enumerate() {
        let (text, page) = match s {
            StepIn::Text(t) => (t.as_str(), None),
            StepIn::Paged { text, page } => (text.as_str(), *page),
        };
        let t = Some(text.trim()).filter(|t| !t.is_empty()).ok_or_else(|| format!("Schritt {} ist leer", i + 1))?;
        out.push((t.chars().take(200).collect(), page));
    }
    Ok(out)
}

/// Wie viele verschiedene Blätter der Plan nennt.
pub(crate) fn pages_named(pages: &[Option<i64>]) -> usize {
    let mut v: Vec<i64> = pages.iter().flatten().copied().collect();
    v.sort_unstable();
    v.dedup();
    v.len()
}

/// Der Plan als Chat-Text: ☐ offen, ✓ erledigt.
pub(crate) fn text(plan: &[(String, bool)]) -> String {
    let lines: Vec<String> = plan.iter().enumerate().map(|(i, (t, done))| format!("{} {}. {t}", if *done { "✓" } else { "☐" }, i + 1)).collect();
    format!("Plan:\n{}", lines.join("\n"))
}

/// Schritt `step` (ab 1) abhaken oder wieder öffnen. Liefert die Chatzeile.
pub(crate) fn mark(plan: &mut [(String, bool)], step: usize, done: bool) -> Result<String, String> {
    if plan.is_empty() {
        return Err("Es gibt noch keinen Plan. Erst make_plan aufrufen.".into());
    }
    let n = plan.len();
    let item = step.checked_sub(1).and_then(|i| plan.get_mut(i)).ok_or_else(|| format!("Schritt {step} gibt es nicht (der Plan hat {n} Schritte)"))?;
    item.1 = done;
    let t = item.0.clone();
    Ok(format!("Plan: Schritt {step} {} – {t}", if done { "erledigt" } else { "wieder offen" }))
}

/// (erledigt, gesamt)
pub(crate) fn progress(plan: &[(String, bool)]) -> (usize, usize) {
    (plan.iter().filter(|p| p.1).count(), plan.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps_are_checked() {
        let parse = |v: serde_json::Value| kxsdk::tools::registry::read_args::<MakePlan>(&v).and_then(|a| steps_of(&a));
        assert_eq!(parse(json!({"steps": ["A", {"text": " B ", "page": 12}]})).unwrap(), vec![("A".to_string(), None), ("B".to_string(), Some(12))]);
        assert_eq!(parse(json!({})).unwrap_err(), "Parameter 'steps' fehlt");
        assert!(parse(json!({"steps": ["nur einer"]})).unwrap_err().contains("2 bis 10"));
        assert!(parse(json!({"steps": (0..11).map(|i| i.to_string()).collect::<Vec<_>>()})).is_err());
        assert_eq!(parse(json!({"steps": ["A", "  "]})).unwrap_err(), "Schritt 2 ist leer");
        let long = "x".repeat(300);
        assert_eq!(parse(json!({"steps": [long, "B"]})).unwrap()[0].0.chars().count(), 200);
        let s = kxsdk::tools::registry::schema_of::<MakePlan>();
        assert_eq!(s["properties"]["steps"]["items"]["required"], json!(["text"]), "{s}");
        assert_eq!(s["properties"]["steps"]["maxItems"], 10, "{s}");
    }

    #[test]
    fn the_plan_is_shown_and_ticked_off() {
        let mut plan: Vec<(String, bool)> = vec![("Pumpe setzen".into(), false), ("Fühler setzen".into(), false), ("Prüfen".into(), false)];
        assert_eq!(text(&plan), "Plan:\n☐ 1. Pumpe setzen\n☐ 2. Fühler setzen\n☐ 3. Prüfen");
        assert_eq!(mark(&mut plan, 2, true).unwrap(), "Plan: Schritt 2 erledigt – Fühler setzen");
        assert_eq!(progress(&plan), (1, 3));
        assert!(text(&plan).contains("✓ 2. Fühler setzen"));
        assert_eq!(mark(&mut plan, 2, false).unwrap(), "Plan: Schritt 2 wieder offen – Fühler setzen");
        assert_eq!(mark(&mut plan, 0, true).unwrap_err(), "Schritt 0 gibt es nicht (der Plan hat 3 Schritte)");
        assert_eq!(mark(&mut plan, 4, true).unwrap_err(), "Schritt 4 gibt es nicht (der Plan hat 3 Schritte)");
        assert!(mark(&mut [], 1, true).unwrap_err().contains("Erst make_plan"));
    }
}
