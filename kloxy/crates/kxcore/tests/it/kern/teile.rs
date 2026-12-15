//! The workspace parts view, tool and AI keep their fields to themselves: outside the area that owns a part, the core
//! and the app use its methods. Only the document's fields are open to every area, because they are borrowed together
//! (`w.doc.kloxy` while reading `w.doc.project`).

use std::path::{Path, PathBuf};

/// Part of the workspace and the folder of `kxcore/src` that owns its fields.
const OWNERS: [(&str, &str); 3] = [("view", "workspace"), ("tool", "draw"), ("ai", "ai")];

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Fields of `part` read or written directly in `code` (`x.part.field` not followed by a call), as `part.field`.
fn field_uses(code: &str, part: &str) -> Vec<String> {
    let mut found = Vec::new();
    let needle = format!(".{part}.");
    for line in code.lines() {
        let line = line.split("//").next().unwrap_or("");
        let mut from = 0;
        while let Some(i) = line[from..].find(&needle) {
            let at = from + i;
            from = at + needle.len();
            // a receiver before the dot (`w.tool.`), not a path or a longer name (`self.tools.`)
            if !line[..at].chars().next_back().is_some_and(ident_char) {
                continue;
            }
            let field: String = line[from..].chars().take_while(|c| ident_char(*c)).collect();
            if field.is_empty() {
                continue;
            }
            let rest = line[from + field.len()..].trim_start();
            if rest.starts_with('(') || rest.starts_with("::") {
                continue;
            }
            found.push(format!("{part}.{field}"));
        }
    }
    found
}

/// Area of a file: the folder below `kxcore/src`, or `app` for the Tauri shell.
fn area(core: &Path, file: &Path) -> String {
    match file.strip_prefix(core) {
        Ok(rel) => rel.components().next().map(|c| c.as_os_str().to_string_lossy().trim_end_matches(".rs").to_string()).unwrap_or_default(),
        Err(_) => "app".into(),
    }
}

#[test]
fn view_tool_and_ai_fields_are_used_only_in_their_own_area() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let core = manifest.join("src");
    let mut files = Vec::new();
    rs_files(&core, &mut files);
    rs_files(&manifest.join("../../desktop/src-tauri/src"), &mut files);
    assert!(files.len() > 100, "sources not found: {}", files.len());
    let (mut own, mut foreign) = (0, Vec::new());
    for f in &files {
        let code = std::fs::read_to_string(f).unwrap();
        let a = area(&core, f);
        for (part, owner) in OWNERS {
            for u in field_uses(&code, part) {
                if a == owner {
                    own += 1;
                } else {
                    foreign.push(format!("{}: {u}", f.display()));
                }
            }
        }
    }
    assert!(own > 100, "the search finds the owners' own uses ({own})");
    assert!(foreign.is_empty(), "fields of view, tool or AI outside their area (use a method of the part):\n{}", foreign.join("\n"));
}

#[test]
fn field_uses_skip_calls_and_longer_names() {
    let code = "w.tool.media().table(x);\nw.tool.pipe = None; // w.tool.chain\nself.tools.x;\nlet a = w.ai.rev;\ncrate::ai::run();";
    assert_eq!(field_uses(code, "tool"), vec!["tool.pipe".to_string()]);
    assert_eq!(field_uses(code, "ai"), vec!["ai.rev".to_string()]);
}
