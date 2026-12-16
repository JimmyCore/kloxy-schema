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
/// drawing inside the frame, text sizes by the company standard (`sizes`: field → size).
pub fn check_definition(def: &SymbolDefinition, sizes: &[(Field, f64)]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut err = |e: bool, t: String| out.push(Finding { error: e, text: t });
    let kind = kinds::of(def.role, &def.family);
    match kind {
        Some((d, _)) => {
            let n = def.pins.len();
            if n < d.pins.0 || d.pins.1.is_some_and(|m| n > m) {
                let want = match d.pins.1 {
                    Some(m) if m == d.pins.0 => format!("{m}"),
                    Some(m) => format!("{} bis {m}", d.pins.0),
                    None => format!("mindestens {}", d.pins.0),
                };
                err(true, format!("{} braucht {want} Anschlüsse, das Symbol hat {n}.", d.label));
            }
            for f in d.fields {
                if !def.fields.iter().any(|x| x.field == *f) {
                    err(true, format!("Feld „{}“ fehlt ({} braucht es).", kinds::field_label(f), d.label));
                }
            }
        }
        None => err(false, format!("Art „{}“ kennt der Editor nicht: nichts geprüft ausser Anschlüssen und Feldern.", def.family.as_str().trim())),
    }
    let on_grid = |v: f64| ((v / PIN_GRID).round() * PIN_GRID - v).abs() < 0.01;
    for p in &def.pins {
        if !on_grid(p.at[0]) || !on_grid(p.at[1]) {
            err(true, format!("Anschluss „{}“ liegt nicht im Raster {} pt ({} | {}).", p.name, kxmodel::num::fmt_num(PIN_GRID), kxmodel::num::fmt_num(p.at[0]), kxmodel::num::fmt_num(p.at[1])));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in &def.pins {
        let n = p.name.trim();
        if !n.is_empty() && !seen.insert(n.to_string()) {
            err(true, format!("Anschluss „{n}“ gibt es mehrmals."));
        }
    }
    let empty = def.pins.iter().filter(|p| p.name.trim().is_empty()).count();
    let reference = kind.is_some_and(|(d, _)| d.key.starts_with("verweis"));
    if empty > 0 && !reference {
        err(false, format!("{empty} Anschlüsse ohne Namen."));
    }
    let mut fields: Vec<&Field> = Vec::new();
    for f in &def.fields {
        if fields.contains(&&f.field) {
            err(false, format!("Feld „{}“ gibt es mehrmals.", kinds::field_label(&f.field)));
        }
        fields.push(&f.field);
        let size = f.lettering.look.size.unwrap_or(12.0);
        if let Some((_, want)) = sizes.iter().find(|(k, _)| *k == f.field) {
            if (size - want).abs() > 0.01 {
                err(false, format!("Feld „{}“: Grösse {} pt, der Firmenstandard will {} pt.", kinds::field_label(&f.field), kxmodel::num::fmt_num(size), kxmodel::num::fmt_num(*want)));
            }
        }
    }
    if def.drawing.is_empty() {
        err(false, "Das Symbol hat keine Zeichnung.".into());
    }
    let fr = def.frame;
    let inside = |b: [f64; 4]| b[0] >= fr[0] - 0.5 && b[1] >= fr[1] - 0.5 && b[2] <= fr[0] + fr[2] + 0.5 && b[3] <= fr[1] + fr[3] + 0.5;
    if def.drawing.iter().map(|g| g.bounds()).any(|b| b != [0.0; 4] && !inside(b)) {
        err(true, "Ein Teil der Zeichnung liegt ausserhalb des Rahmens.".into());
    }
    out
}

/// Text sizes of the company standard per field.
pub(super) fn standard_sizes() -> Vec<(Field, f64)> {
    crate::base::settings::STANDARD_TEXTS.value().iter().filter_map(|t| Some((kxmodel::kindcode::field_from_kind(&t.kind)?, t.size?))).collect()
}

/// Fields from the canvas: field, place, size, justification, sample text; `src` keeps the look of the old field.
pub(super) fn apply_fields(def: &mut SymbolDefinition, boxes: &[DrawField]) -> Result<(), String> {
    let old = std::mem::take(&mut def.fields);
    let fields: Vec<TextField> = boxes
        .iter()
        .map(|b| {
            if !kinds::FIELDS.contains(&b.field) {
                return Err(format!("Unbekanntes Feld „{}“.", kinds::field_label(&b.field)));
            }
            if b.rect.iter().any(|v| !v.is_finite()) || !b.size.is_finite() || b.rect[2] <= 0.0 || b.rect[3] <= 0.0 {
                return Err(format!("Feld „{}“: Lage oder Grösse ungültig.", kinds::field_label(&b.field)));
            }
            let size = if b.size > 0.0 { b.size } else { 12.0 };
            let just = b.just.clamp(0, 2) as u8;
            let mut f = b.src.and_then(|i| old.get(i)).cloned().unwrap_or_else(|| TextField {
                field: b.field.clone(),
                lettering: Lettering { area: b.rect, look: field_look(size, just) },
                sample: String::new(),
            });
            f.field = b.field.clone();
            f.lettering.area = b.rect;
            f.lettering.look.size = Some(size);
            f.lettering.look.just = Some(just);
            f.sample = b.sample.clone();
            Ok(f)
        })
        .collect::<Result<_, _>>()?;
    let from: Vec<Option<usize>> = boxes.iter().map(|b| b.src.filter(|i| *i < old.len())).collect();
    def.fields = fields;
    follow_order(
        def,
        |m| match m {
            kxmodel::symbol::Member::Field(i) => Some(*i),
            _ => None,
        },
        kxmodel::symbol::Member::Field,
        &from,
    );
    Ok(())
}
