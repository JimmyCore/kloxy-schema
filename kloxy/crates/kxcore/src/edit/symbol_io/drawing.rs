//! Drawing import: DXF and SVG as shapes for the drawing area of the symbol editor.

use crate::edit::symbol_draw::DrawShape;
use kxprint::drawimport::{self, Prim};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Clone, Debug)]
pub struct DrawingImport {
    pub shapes: Vec<DrawShape>,
    pub skipped: usize,
    /// Factor by which the drawing was reduced (1: original size)
    pub scale: f64,
    pub message: String,
}

/// Longest side of an imported drawing in pt: a large plan is reduced to symbol size.
pub const DRAWING_MAX: f64 = 80.0;

fn shape_of(p: &Prim) -> DrawShape {
    let mut d = DrawShape { width: 1.0, ..Default::default() };
    match p {
        Prim::Line(a, b) => {
            d.kind = "line".into();
            d.nums = vec![a[0], a[1], b[0], b[1]];
        }
        Prim::Poly(pts, closed) => {
            d.kind = "poly".into();
            d.pts = pts.clone();
            d.closed = *closed;
            let b = pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
            d.nums = vec![b[0], b[1], b[2] - b[0], b[3] - b[1]];
        }
        Prim::Oval(c, rx, ry) => {
            d.kind = "oval".into();
            d.nums = vec![c[0] - rx, c[1] - ry, 2.0 * rx, 2.0 * ry];
        }
        Prim::Arc(c, r, start, sweep) => {
            d.kind = "arc".into();
            d.nums = vec![c[0] - r, c[1] - r, 2.0 * r, 2.0 * r, *start, *sweep];
        }
        Prim::Text(at, t, size) => {
            d.kind = "text".into();
            d.text = t.clone();
            d.size = (*size * 10.0).round() / 10.0;
            d.nums = vec![at[0], at[1], t.chars().count() as f64 * size * 0.55, *size];
        }
    }
    d
}

/// A DXF or SVG drawing as shapes for the drawing area: centred on the origin, a large plan reduced to
/// [`DRAWING_MAX`]. The shapes are new (`src` empty) and are added to the drawing.
pub fn import_drawing(path: &Path) -> Result<DrawingImport, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} nicht lesbar: {e}", path.display()))?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut d = match ext.as_str() {
        "dxf" => drawimport::read_dxf(&bytes)?,
        "svg" => drawimport::read_svg(&bytes)?,
        _ => return Err("Zeichnung als DXF oder SVG wählen.".into()),
    };
    if d.prims.is_empty() {
        return Err(if d.skipped > 0 {
            format!("Die Zeichnung enthält nur Schraffuren, Bemassungen oder Bilder ({} Objekte): im Zeichenprogramm auflösen.", d.skipped)
        } else {
            "Die Zeichnung ist leer.".into()
        });
    }
    let scale = d.fit(DRAWING_MAX);
    let shapes: Vec<DrawShape> = d.prims.iter().map(shape_of).collect();
    let mut message = format!("{} Formen eingelesen", shapes.len());
    if scale < 1.0 {
        message.push_str(&format!(", auf {:.0} % verkleinert", scale * 100.0));
    }
    if d.skipped > 0 {
        message.push_str(&format!(", {} Objekte nicht übernommen (Schraffuren, Bemassungen, Bilder)", d.skipped));
    }
    message.push('.');
    Ok(DrawingImport { shapes, skipped: d.skipped, scale, message })
}
