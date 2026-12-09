//! The check when saving a symbol: pins, required fields, frame and text sizes.

use super::*;

/// A finding of the check when saving. It prevents nothing; `error` shows red, else as a hint.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub error: bool,
    pub text: String,
}

/// Grid of the pins (as the canvas)
pub(super) const PIN_GRID: f64 = 2.5;

/// Checks a symbol: pins on the grid and with unique names, number of pins and required fields of the kind,
/// drawing inside the frame, text sizes by the company standard (`sizes`: field kind → size).
pub fn check_spec(spec: &SymbolSpec, sizes: &[(String, f64)]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut err = |e: bool, t: String| out.push(Finding { error: e, text: t });
    let def = kinds::of(&spec.kind);
    match def {
        Some((d, _)) => {
            let n = spec.pins.len();
            if n < d.pins.0 || d.pins.1.is_some_and(|m| n > m) {
                let want = match d.pins.1 {
                    Some(m) if m == d.pins.0 => format!("{m}"),
                    Some(m) => format!("{} bis {m}", d.pins.0),
                    None => format!("mindestens {}", d.pins.0),
                };
                err(true, format!("{} braucht {want} Anschlüsse, das Symbol hat {n}.", d.label));
            }
            for f in d.fields {
                if !spec.fields.iter().any(|x| x.kind == *f) {
                    err(true, format!("Feld „{}“ fehlt ({} braucht es).", kinds::field_label(f), d.label));
                }
            }
        }
        None if !spec.kind.trim().is_empty() => err(false, format!("Art „{}“ kennt der Editor nicht: nichts geprüft ausser Anschlüssen und Feldern.", spec.kind.trim())),
        None => {}
    }
    let on_grid = |v: f64| ((v / PIN_GRID).round() * PIN_GRID - v).abs() < 0.01;
    for p in &spec.pins {
        if !on_grid(p.pt[0]) || !on_grid(p.pt[1]) {
            err(true, format!("Anschluss „{}“ liegt nicht im Raster {} pt ({} | {}).", p.name, kxewf::num::fmt_num(PIN_GRID), kxewf::num::fmt_num(p.pt[0]), kxewf::num::fmt_num(p.pt[1])));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in &spec.pins {
        let n = p.name.trim();
        if !n.is_empty() && !seen.insert(n.to_string()) {
            err(true, format!("Anschluss „{n}“ gibt es mehrmals."));
        }
    }
    let empty = spec.pins.iter().filter(|p| p.name.trim().is_empty()).count();
    let verweis = def.is_some_and(|(d, _)| d.key.starts_with("verweis"));
    if empty > 0 && !verweis {
        err(false, format!("{empty} Anschlüsse ohne Namen."));
    }
    let mut kinds = std::collections::BTreeSet::new();
    for f in &spec.fields {
        if !kinds.insert(f.kind.as_str()) {
            err(false, format!("Feld „{}“ gibt es mehrmals.", kinds::field_label(&f.kind)));
        }
        if let Some((_, want)) = sizes.iter().find(|(k, _)| *k == f.kind) {
            if (f.size - want).abs() > 0.01 {
                err(false, format!("Feld „{}“: Grösse {} pt, der Firmenstandard will {} pt.", kinds::field_label(&f.kind), kxewf::num::fmt_num(f.size), kxewf::num::fmt_num(*want)));
            }
        }
    }
    let shapes = spec.shapes.clone().unwrap_or_else(|| kxewf::symdraw::parse_shapes(&spec.raw_stream));
    if shapes.is_empty() && spec.stream.is_empty() {
        err(false, "Das Symbol hat keine Zeichnung.".into());
    }
    let fr = spec.frame;
    let inside = |b: [f64; 4]| b[0] >= fr[0] - 0.5 && b[1] >= fr[1] - 0.5 && b[2] <= fr[0] + fr[2] + 0.5 && b[3] <= fr[1] + fr[3] + 0.5;
    if shapes.iter().map(|s| s.bbox()).any(|b| b != [0.0; 4] && !inside(b)) {
        err(true, "Ein Teil der Zeichnung liegt ausserhalb des Rahmens.".into());
    }
    out
}

/// Text sizes of the company standard per field kind.
pub(super) fn standard_sizes() -> Vec<(String, f64)> {
    kxsdk::standard::drawing::Standard::load(&company_dir()).map(|s| s.texts.iter().filter_map(|t| t.size.map(|z| (t.kind.clone(), z))).collect()).unwrap_or_default()
}

/// Fields from the canvas: kind, place, size, alignment, sample text; `src` keeps the style of the old field.
pub(super) fn apply_fields(spec: &mut SymbolSpec, boxes: &[DrawField]) -> Result<(), String> {
    let old = std::mem::take(&mut spec.fields);
    spec.fields = boxes
        .iter()
        .map(|b| {
            if !kinds::FIELD_KINDS.contains(&b.kind.as_str()) {
                return Err(format!("Unbekanntes Feld „{}“.", b.kind));
            }
            if b.rect.iter().any(|v| !v.is_finite()) || !b.size.is_finite() || b.rect[2] <= 0.0 || b.rect[3] <= 0.0 {
                return Err(format!("Feld „{}“: Lage oder Grösse ungültig.", kinds::field_label(&b.kind)));
            }
            let mut f = b.src.and_then(|i| old.get(i)).cloned().unwrap_or_default();
            f.kind = b.kind.clone();
            f.rect = b.rect;
            f.size = if b.size > 0.0 { b.size } else { 12.0 };
            f.just = b.just.clamp(0, 2);
            f.sample = b.sample.clone();
            Ok(f)
        })
        .collect::<Result<_, _>>()?;
    Ok(())
}
