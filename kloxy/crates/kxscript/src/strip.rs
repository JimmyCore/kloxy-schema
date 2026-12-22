//! TypeScript ohne Typen: Das Skript wird gelesen (oxc), die Typen fallen weg, und eine Quellkarte sagt für jede Stelle
//! des erzeugten JavaScript, auf welcher Zeile des Skripts sie stand.

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};

pub(crate) struct Stripped {
    pub code: String,
    /// (Zeile, Spalte im JavaScript, Zeile im Skript), alle ab 0
    map: Vec<(u32, u32, u32)>,
}

impl Stripped {
    /// Zeile im Skript (ab 1) zu Zeile und Spalte im JavaScript (ab 1, wie QuickJS sie nennt).
    pub fn line_of(&self, line: u32, col: u32) -> Option<u32> {
        let (l, c) = (line.checked_sub(1)?, col.saturating_sub(1));
        let on_line = self.map.iter().filter(|t| t.0 == l);
        let hit = on_line.clone().filter(|t| t.1 <= c).max_by_key(|t| t.1).or_else(|| on_line.min_by_key(|t| t.1));
        // keine Marke auf dieser Zeile: die letzte davor
        hit.or_else(|| self.map.iter().filter(|t| t.0 < l).max_by_key(|t| (t.0, t.1))).map(|t| t.2 + 1)
    }
}

/// Zeile (ab 1) eines Byte-Versatzes.
fn line_at(src: &str, offset: usize) -> u32 {
    src[..offset.min(src.len())].matches('\n').count() as u32 + 1
}

/// Entfernt die Typen. Fehler: Meldung und Zeile im Skript.
pub(crate) fn strip(ts: &str) -> Result<Stripped, (String, Option<u32>)> {
    let alloc = Allocator::default();
    let parsed = Parser::new(&alloc, ts, SourceType::ts()).parse();
    if let Some(e) = parsed.errors.first() {
        let line = e.labels.as_ref().and_then(|l| l.first()).map(|l| line_at(ts, l.offset()));
        return Err((format!("Syntaxfehler: {}", e.message), line));
    }
    // Script bodies have no declared modules. Reject imports even in dead branches,
    // before the first host operation and before type erasure.
    let modules = &parsed.module_record;
    if modules.has_module_syntax || !modules.requested_modules.is_empty() || !modules.dynamic_imports.is_empty() || !modules.import_metas.is_empty() {
        return Err(("Module sind in einem eigenständigen Skript nicht freigegeben.".into(), None));
    }
    let mut program = parsed.program;
    let scoping = SemanticBuilder::new().build(&program).semantic.into_scoping();
    let opts = TransformOptions::default();
    let done = Transformer::new(&alloc, std::path::Path::new("skript.ts"), &opts).build_with_scoping(scoping, &mut program);
    if let Some(e) = done.errors.first() {
        let line = e.labels.as_ref().and_then(|l| l.first()).map(|l| line_at(ts, l.offset()));
        return Err((format!("Syntaxfehler: {}", e.message), line));
    }
    let out = Codegen::new().with_options(CodegenOptions { source_map_path: Some("skript.js".into()), ..CodegenOptions::default() }).build(&program);
    let map = out.map.map(|m| m.get_tokens().map(|t| (t.get_dst_line(), t.get_dst_col(), t.get_src_line())).collect()).unwrap_or_default();
    Ok(Stripped { code: out.code, map })
}
