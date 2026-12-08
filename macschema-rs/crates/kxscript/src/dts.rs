//! Typdatei der Skripte (`kloxy.d.ts`): aus Name, Beschreibung und JSON-Schema der Werkzeuge erzeugt, nicht
//! abgeschrieben. Sie beschreibt `kx.<werkzeug>(args)` für Menschen, die Skripte schreiben, und für Editoren.

use serde_json::Value;

/// Ein Werkzeug, wie es im Skript erscheint.
pub struct ToolDoc<'a> {
    pub name: &'a str,
    pub doc: &'a str,
    /// JSON-Schema der Argumente
    pub schema: &'a Value,
}

/// Die Typdatei für alle `tools`, in ihrer Reihenfolge.
pub fn dts(tools: &[ToolDoc]) -> String {
    let mut out = String::from(
        "// Werkzeuge der Skripte von kloxy.ai: erzeugt aus den Registern der Werkzeuge, nicht von Hand ändern.\n\
         // Jedes Werkzeug ist eine Funktion von `kx`; das Ergebnis ist das JSON, das das Werkzeug liefert. Ein Fehler des\n\
         // Werkzeugs wirft eine Ausnahme mit seiner Meldung. Das Ergebnis des Skripts gibt `return`.\n\n\
         declare const kx: {\n",
    );
    for t in tools {
        out.push_str(&doc_comment(t.doc, 1));
        let args = ts_type(t.schema, t.schema, 1, 0);
        let optional = t.schema.get("required").and_then(Value::as_array).is_none_or(|r| r.is_empty());
        out.push_str(&format!("  {}(args{}: {args}): any;\n", t.name, if optional { "?" } else { "" }));
    }
    out.push_str("};\n");
    out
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

/// Ein Teil `s` des Schemas `root` als TypeScript-Typ; `depth` für die Einrückung, `refs` gegen Ringverweise.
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
            let item = s.get("items").map(|i| ts_type(i, root, depth, refs)).unwrap_or_else(|| "unknown".into());
            if item.contains(' ') && !item.starts_with('{') {
                format!("({item})[]")
            } else {
                format!("{item}[]")
            }
        }
        "object" => {
            let Some(props) = s.get("properties").and_then(Value::as_object).filter(|p| !p.is_empty()) else {
                return match s.get("additionalProperties") {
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
        let d = dts(&[ToolDoc { name: "connect", doc: "Verbindet nach Namen.", schema: &connect }, ToolDoc { name: "list_pages", doc: "", schema: &none }]);
        assert!(d.contains("  connect(args: {\n"), "{d}");
        assert!(d.contains("    links: {\n      from: string;\n      to: string;\n    }[];"), "{d}");
        assert!(d.contains("/**\n     * Verbindungen\n     */"), "{d}");
        assert!(d.contains("    mode?: \"a\" | \"b\";"), "{d}");
        assert!(d.contains("  list_pages(args?: Record<string, unknown>): any;"), "{d}");
        assert!(d.contains("   * Verbindet nach Namen."), "{d}");
    }
}
