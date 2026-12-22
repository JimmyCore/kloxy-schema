//! Generate script declarations from the reviewed operation registry.
use serde_json::Value;

/// A reviewed method.
pub struct ToolDoc<'a> {
    pub name: &'a str,
    pub doc: &'a str,
    /// Reviewed return type.
    pub result: &'a str,
    pub schema: &'a Value,
}

/// Preserve registration order.
pub fn dts(tools: &[ToolDoc]) -> String {
    let mut out = String::from(
        "// Generated from the reviewed script registry. Changes belong in the source contracts.\n\ntype KloxyJson = null | boolean | number | string | KloxyJson[] | { [key: string]: KloxyJson };\n\ntype KloxyRecord = { [key: string]: KloxyJson };\n\ntype KloxyPin = { at: string; device?: string; tag: string; pin: string; page: number; role: string };\n\ntype KloxyAnswer<T> = { revision: KloxyRecord; items: T[]; open?: KloxyRecord[]; ambiguous?: KloxyRecord[] };\n\ndeclare const kx: {\n",
    );
    for t in tools {
        out.push_str(&doc_comment(t.doc, 1));
        let args = ts_type(t.schema, t.schema, 1, 0);
        let optional = t.schema.get("required").and_then(Value::as_array).is_none_or(|r| r.is_empty());
        out.push_str(&format!("  {}(args{}: {args}): {};\n", t.name, if optional { "?" } else { "" }, t.result));
    }
    out.push_str("};\n");
    out
}

/// Generate a type for a closed schema. Refuse unresolved or open result shapes.
pub fn closed_type(schema: &Value) -> Result<String, String> {
    let text = ts_type(schema, schema, 0, 0);
    if text.replace("\"unknown\"", "").contains("unknown") {
        return Err("Unvollständiges Schema".into());
    }
    Ok(text)
}

fn doc_comment(doc: &str, depth: usize) -> String {
    let doc = doc.trim();
    if doc.is_empty() {
        return String::new();
    }
    let pad = "  ".repeat(depth);
    let lines: Vec<String> = doc.lines().map(|l| format!("{pad} * {}", l.trim().replace("*/", "* /"))).collect();
    format!("{pad}/**\n{}\n{pad} */\n", lines.join("\n"))
}

/// Expand nested schema references with a depth bound.
fn ts_type(s: &Value, root: &Value, depth: usize, refs: usize) -> String {
    if let Some(r) = s.get("$ref").and_then(Value::as_str) {
        let name = r.rsplit('/').next().unwrap_or("");
        let target = root.get("$defs").or_else(|| root.get("definitions")).and_then(|d| d.get(name));
        return match target {
            Some(t) if refs < 8 => ts_type(t, root, depth, refs + 1),
            _ => "unknown".into(),
        };
    }
    if let Some(c) = s.get("const") {
        return c.to_string();
    }
    if let Some(e) = s.get("enum").and_then(Value::as_array) {
        return e.iter().map(Value::to_string).collect::<Vec<_>>().join(" | ");
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(v) = s.get(key).and_then(Value::as_array) {
            let mut parts: Vec<String> = Vec::new();
            for p in v.iter().map(|p| ts_type(p, root, depth, refs)) {
                if !parts.contains(&p) {
                    parts.push(p);
                }
            }
            return parts.join(" | ");
        }
    }
    if let Some(v) = s.get("allOf").and_then(Value::as_array) {
        return v.iter().map(|p| ts_type(p, root, depth, refs)).collect::<Vec<_>>().join(" & ");
    }
    match s.get("type") {
        Some(Value::Array(types)) => types.iter().map(|t| one_type(t.as_str().unwrap_or(""), s, root, depth, refs)).collect::<Vec<_>>().join(" | "),
        Some(Value::String(t)) => one_type(t, s, root, depth, refs),
        _ if s.get("properties").is_some() => one_type("object", s, root, depth, refs),
        _ => "unknown".into(),
    }
}

fn one_type(t: &str, s: &Value, root: &Value, depth: usize, refs: usize) -> String {
    match t {
        "string" => "string".into(),
        "integer" | "number" => "number".into(),
        "boolean" => "boolean".into(),
        "null" => "null".into(),
        "array" => {
            if let Some(items) = s["items"].as_array() {
                let types = items.iter().map(|item| ts_type(item, root, depth, refs)).collect::<Vec<_>>();
                return format!("[{}]", types.join(", "));
            }
            let item = s.get("items").map(|i| ts_type(i, root, depth, refs)).unwrap_or_else(|| "unknown".into());
            if let Some(n) = s["minItems"].as_u64().filter(|n| *n <= 32 && Some(*n) == s["maxItems"].as_u64()) {
                return format!("[{}]", vec![item; n as usize].join(", "));
            }
            if item.contains(' ') && !item.starts_with('{') {
                format!("({item})[]")
            } else {
                format!("{item}[]")
            }
        }
        "object" => {
            let Some(props) = s.get("properties").and_then(Value::as_object).filter(|p| !p.is_empty()) else {
                return match s.get("additionalProperties") {
                    Some(Value::Bool(false)) => "Record<string, never>".into(),
                    Some(v) if v.is_object() => format!("Record<string, {}>", ts_type(v, root, depth, refs)),
                    _ => "Record<string, unknown>".into(),
                };
            };
            let required: Vec<&str> = s.get("required").and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let pad = "  ".repeat(depth + 1);
            let mut out = String::from("{\n");
            for (k, v) in props {
                if let Some(d) = v.get("description").and_then(Value::as_str) {
                    out.push_str(&doc_comment(d, depth + 1));
                }
                let opt = if required.contains(&k.as_str()) { "" } else { "?" };
                out.push_str(&format!("{pad}{k}{opt}: {};\n", ts_type(v, root, depth + 1, refs)));
            }
            out.push_str(&format!("{}}}", "  ".repeat(depth)));
            out
        }
        _ => "unknown".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn closed_types_preserve_tuple_lengths_and_reject_open_nested_fields() {
        let pair = json!({"type":"array","minItems":2,"maxItems":2,"items":{"type":"string"}});
        assert_eq!(closed_type(&pair).unwrap(), "[string, string]");
        assert!(closed_type(&json!({"type":"object","properties":{"inner":{"type":"object"}}})).is_err());
        assert!(closed_type(&json!({"type":"object","properties":{"inner":{"$ref":"#/definitions/Missing"}}})).is_err());
        assert!(closed_type(&json!({"enum":["unknown"]})).is_ok());
    }

    #[test]
    fn schemas_become_typescript() {
        let connect = json!({
            "type": "object",
            "required": ["links"],
            "properties": {
                "links": { "type": "array", "description": "Verbindungen", "items": { "$ref": "#/$defs/Link" } },
                "style": { "type": ["string", "null"], "enum": null },
                "mode": { "enum": ["a", "b"] }
            },
            "$defs": { "Link": { "type": "object", "required": ["from", "to"], "properties": { "from": { "type": "string" }, "to": { "type": "string" } } } }
        });
        let none = json!({ "type": "object", "properties": {} });
        let d = dts(&[ToolDoc { name: "connect", doc: "Verbindet nach Namen.", result: "KloxyJson", schema: &connect }, ToolDoc { name: "list_pages", doc: "", result: "KloxyJson", schema: &none }]);
        assert!(d.contains("  connect(args: {\n"), "{d}");
        assert!(d.contains("    links: {\n      from: string;\n      to: string;\n    }[];"), "{d}");
        assert!(d.contains("/**\n     * Verbindungen\n     */"), "{d}");
        assert!(d.contains("    mode?: \"a\" | \"b\";"), "{d}");
        assert!(d.contains("  list_pages(args?: Record<string, unknown>): KloxyJson;"), "{d}");
        assert!(d.contains("   * Verbindet nach Namen."), "{d}");
    }
}
