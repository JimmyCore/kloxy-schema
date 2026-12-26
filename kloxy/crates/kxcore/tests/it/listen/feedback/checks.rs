//! Independent inventory of the Swiss example obligations, shared by both layouts.
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn valid(row: &Value) -> bool {
    let value = &row["observed"];
    let expected = &row["expected"];
    let (rule, source, matched) = match row["field"].as_str().unwrap_or("") {
        "print.warnings" => {
            if expected != &json!([]) || !value.as_array().is_some_and(|a| a.iter().all(|w| w.as_str().is_some_and(|s| !s.is_empty()))) {
                return false;
            }
            ("CH-SHEET", "company", value == expected)
        }
        "article.variant" => ("CH-ID", "manufacturer", value == expected),
        "point.key" => ("CH-ID", "company", value == expected),
        "signal.range" | "point.io" => ("CH-SIGNAL", "company", value == expected),
        "normative.clause" => ("CH-SCOPE", "reviewedClause", value == expected && row["review"].as_array().is_some_and(|v| !v.is_empty())),
        "requirements.cooling" => ("CH-SCOPE", "company", value == expected),
        "handover.points" => ("CH-ISSUE", "company", value == expected),
        "principle.branch" => (
            "CH-PATH",
            "company",
            value["tag"] == expected["tag"]
                && value["pin"].is_number()
                && value["peer"].is_number()
                && (if row["object"] == "L02.T01" { value["back"].is_number() && value["peer"] != value["back"] } else { value["pin"] == value["back"] && value["anchorPin"] == value["peer"] })
                && value["page"] == value["anchorPage"],
        ),
        "field.terminals" => ("CH-PATH", "company", value["issues"] == json!([]) && value["path"].as_array().is_some_and(|a| json!(a.iter().map(|v| &v["endpoint"]).collect::<Vec<_>>()) == *expected)),
        "function.evidence" => ("CH-CONTROL", "company", value.is_object() || value.is_array()),
        "description.point" | "description.clauses" | "protocol.outdated" | "physical.paths" => ("CH-CONTROL", "company", value == expected),
        _ => return false,
    };
    let status = if value.is_null() {
        "unverified"
    } else if matched {
        "verified"
    } else {
        "failed"
    };
    if matches!(row["field"].as_str(), Some("function.evidence" | "normative.clause" | "article.variant" | "signal.range")) {
        let request = &row["requiredEvidence"];
        if status == "verified" {
            if !request.is_null() {
                return false;
            }
        } else if request["kind"].as_str().is_none_or(str::is_empty) {
            return false;
        }
    }
    row["rule"] == rule && row["source"] == source && !expected.is_null() && row["status"] == status && row["severity"] == if status == "verified" { "info" } else { "blocker" }
}

pub(super) fn complete(report: &Value, family: &str, layout: &str, signals: &str, revision: &str) -> bool {
    let (control, branches, variants, ranges, open) = match family {
        "h01" => ("H01-control", "H01.T01 H01.T02", "H01.PU001 H01.T01 H01.T02 H01.V01", "H01.V01", "setpoint pumpRating"),
        "l01" => ("L01-control", "L01.T01 L01.T02", "L01.D01 L01.D02 L01.D03 L01.F01 L01.F02 L01.T01 L01.T02", "L01.D01 L01.D02 L01.D03", "stageOrder bypassFeedback"),
        "k01" => ("K01-control", "K01.T01 K01.T02", "K01.T01 K01.T02 K01.V01", "K01.V01", "demandSource valveAuthority"),
        "r01" => ("R01-control", "", "R01", "", "zoneAllocation roomIdentities"),
        "combined" => ("H02-control L02-control", "H02.T01 L02.T01", "H02.PU001 H02.T01 H02.V01 L02.F01 L02.T01", "H02.V01", "busAddress"),
        _ => return false,
    };
    let preset = format!("{family}-{layout}");
    let pages = match (family, layout) {
        ("combined", "ch") => "1 101 102 201 202",
        ("combined", _) => "1 501 502 551 552",
        ("h01", "ch") => "1 101 102 103",
        ("h01", _) => "1 501 502 503",
        (_, "ch") => "1 101 102",
        _ => "1 501 502",
    };
    let mut required = BTreeSet::new();
    let mut add = |field: &str, ids: &str| {
        for id in ids.split_whitespace() {
            required.insert((field.to_owned(), id.to_owned()));
        }
    };
    add("description.point", control);
    add("protocol.outdated", control);
    add("description.clauses", signals);
    add("point.io", signals);
    add("point.key", if family == "l01" { "L01.KL003.Y01 L01.VE001.S01 L01.VE001.R01 L01.VE002.S01 L01.VE002.R01 L01.TF001.X01 L01.TF002.X01" } else { signals });
    add("principle.branch", branches);
    add("article.variant", variants);
    add("signal.range", ranges);
    add("function.evidence", open);
    add("function.evidence", "operatingModes");
    add("print.warnings", pages);
    for field in ["normative.clause", "physical.paths", "handover.points"] {
        add(field, &preset);
    }
    if family == "h01" {
        add("field.terminals", "H01.PU001.S01 H01.MV001.Y01 H01.MV001.X01 H01.TF001.X01 H01.TF002.X01");
    }
    if family == "r01" {
        add("requirements.cooling", "R01");
    }
    let Some(rows) = report["checks"].as_array() else { return false };
    let mut failed = false;
    let mut blocked = false;
    for row in rows {
        let id = (row["field"].as_str().unwrap_or_default().to_owned(), row["object"].as_str().unwrap_or_default().to_owned());
        if !required.remove(&id) || row["revision"] != revision || row["appliesTo"] != preset || !valid(row) {
            return false;
        }
        failed |= row["status"] == "failed";
        blocked |= row["status"] != "verified";
    }
    required.is_empty()
        && report["preset"] == preset
        && report["status"] == (if blocked { "blocked" } else { "completed" })
        && report["verdict"]
            == if failed {
                "failed"
            } else if blocked {
                "incomplete"
            } else {
                "verified"
            }
}
