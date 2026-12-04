//! Plan des Leiters (Plan A3): Der Agent schreibt zu Beginn mit `make_plan` einen kurzen Plan, der im Chat
//! steht, und hakt Schritte mit `plan_step` ab. Der Plan ändert nichts am Dokument; er macht die Arbeit des
//! Agenten für den Nutzer sichtbar und zeigt am Ende, was offen blieb.

use serde_json::Value;

pub(crate) const MIN_STEPS: usize = 2;
pub(crate) const MAX_STEPS: usize = 10;

/// Schritte aus `{"steps": ["…", …]}` oder `{"steps": [{"text": "…", "page": 12}, …]}`: 2 bis 10, nicht leer,
/// höchstens 200 Zeichen; das Blatt ist freiwillig.
pub(crate) fn parse_steps_paged(input: &Value) -> Result<Vec<(String, Option<i64>)>, String> {
    let arr = input.get("steps").and_then(|s| s.as_array()).ok_or("Parameter 'steps' fehlt (Liste von Schritten)")?;
    if arr.len() < MIN_STEPS || arr.len() > MAX_STEPS {
        return Err(format!("{MIN_STEPS} bis {MAX_STEPS} Schritte angeben (es waren {}). Ein Plan für einen einzigen Schritt ist unnötig.", arr.len()));
    }
    let mut out = Vec::new();
    for (i, s) in arr.iter().enumerate() {
        let (text, page) = match s {
            Value::String(t) => (t.as_str(), None),
            Value::Object(o) => (o.get("text").and_then(|v| v.as_str()).unwrap_or(""), o.get("page").and_then(|v| v.as_i64())),
            _ => ("", None),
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

/// Schritte ohne Blatt (für ältere Aufrufe und Tests).
#[allow(dead_code)]
pub(crate) fn parse_steps(input: &Value) -> Result<Vec<String>, String> {
    let arr = input.get("steps").and_then(|s| s.as_array()).ok_or("Parameter 'steps' fehlt (Liste von Schritten)")?;
    if arr.len() < MIN_STEPS || arr.len() > MAX_STEPS {
        return Err(format!("{MIN_STEPS} bis {MAX_STEPS} Schritte angeben (es waren {}). Ein Plan für einen einzigen Schritt ist unnötig.", arr.len()));
    }
    let mut out = Vec::new();
    for (i, s) in arr.iter().enumerate() {
        let t = s.as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| format!("Schritt {} ist leer", i + 1))?;
        out.push(t.chars().take(200).collect());
    }
    Ok(out)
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
        assert_eq!(parse_steps(&json!({"steps": ["A", " B "]})).unwrap(), vec!["A", "B"]);
        assert!(parse_steps(&json!({})).unwrap_err().contains("'steps'"));
        assert!(parse_steps(&json!({"steps": ["nur einer"]})).unwrap_err().contains("2 bis 10"));
        assert!(parse_steps(&json!({"steps": (0..11).map(|i| i.to_string()).collect::<Vec<_>>()})).is_err());
        assert_eq!(parse_steps(&json!({"steps": ["A", "  "]})).unwrap_err(), "Schritt 2 ist leer");
        let long = "x".repeat(300);
        assert_eq!(parse_steps(&json!({"steps": [long, "B"]})).unwrap()[0].chars().count(), 200);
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
