//! The editable form of a symbol: fields, connections, drawing.

use crate::raw::{Line, Record};
use crate::style::Style;

/// A text field of a symbol.
#[derive(Clone, Debug)]
pub struct FieldSpec {
    /// `sKen`, `sOrt`, `sTyp`, `sBez`, `sTx1` …, `sLge`
    pub kind: String,
    pub rect: [f64; 4],
    pub size: f64,
    /// 0 left, 1 centre, 2 right
    pub just: i32,
    /// sample text shown until the field is filled (empty: none)
    pub sample: String,
    /// text style the field had in the file (font, face, line, colour); sizes and alignment above win
    pub style: Option<Style>,
}

impl Default for FieldSpec {
    fn default() -> Self {
        FieldSpec { kind: "sTx1".into(), rect: [0.0, 0.0, 60.0, 12.0], size: 12.0, just: 0, sample: String::new(), style: None }
    }
}

/// A connection.
#[derive(Clone, Debug)]
pub struct PinSpec {
    pub name: String,
    pub pt: [f64; 2],
    /// rectangle of the connection label
    pub rect: [f64; 4],
    /// label size and alignment (0 left, 1 centre, 2 right)
    pub size: f64,
    pub just: i32,
    /// text style the label had in the file
    pub style: Option<Style>,
}

impl Default for PinSpec {
    fn default() -> Self {
        PinSpec { name: String::new(), pt: [0.0, 0.0], rect: [0.0, 0.0, 15.0, 12.0], size: 12.0, just: 0, style: None }
    }
}

/// A text of the drawing (not a field), e.g. `ϑ` or `M`.
#[derive(Clone, Debug)]
pub struct DrawText {
    pub rect: [f64; 4],
    pub size: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct SymbolSpec {
    /// `FHB001`
    pub id: String,
    pub name: String,
    /// `MGer_B`, `lMod_000` …
    pub kind: String,
    pub frame: [f64; 4],
    /// drawing: `Line x1 y1 x2 y2`, `Rect x y w h`, `Oval x y w h`, `lsize 1` … (one per entry)
    pub stream: Vec<String>,
    pub texts: Vec<DrawText>,
    /// article group placeholder (`<B-AKTIV>`), empty: none
    pub typ: String,
    pub fields: Vec<FieldSpec>,
    pub pins: Vec<PinSpec>,
    /// drawing lines taken over verbatim from an existing symbol (written after `stream`)
    pub raw_stream: Vec<Line>,
    /// the drawing as editable shapes; when set it is written instead of `raw_stream`
    pub shapes: Option<Vec<crate::symdraw::Shape>>,
    /// other objects taken over verbatim (contact slots …)
    pub extra: Vec<Record>,
    /// pipe/duct connection points (`Obj sPnt`, principle symbols); names are kept apart
    /// (`kxsdk::api::principle::ports`), the format has no text for them
    pub ports: Vec<[f64; 2]>,
}

impl SymbolSpec {
    /// Connections as (name, point relative to the insertion point), like `SymbolFile::pins`.
    pub fn pins(&self) -> Vec<(String, [f64; 2])> {
        self.pins.iter().map(|p| (p.name.clone(), p.pt)).collect()
    }

    /// Frame around the drawing's frame and the connections.
    pub fn fit_frame(&mut self, drawing: [f64; 4]) {
        let mut bb = [drawing[0], drawing[1], drawing[0] + drawing[2], drawing[1] + drawing[3]];
        for p in self.pins.iter().map(|p| p.pt).chain(self.ports.iter().copied()) {
            bb = [bb[0].min(p[0] - 2.0), bb[1].min(p[1] - 2.0), bb[2].max(p[0] + 2.0), bb[3].max(p[1] + 2.0)];
        }
        self.frame = [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]];
    }
}
