//! The sections of the inspector for the selection, as sent to the UI.

use kxmodel::links::LinkTarget;
use kxmodel::ElementId;
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct FieldRow {
    pub obj: ElementId,
    pub label: &'static str,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct PinRow {
    pub obj: ElementId,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct LinkRow {
    pub label: String,
    pub page: i64,
    pub sym: kxmodel::PlacementId,
    pub at: Option<[f64; 2]>,
}

impl LinkRow {
    /// The row for a target, `at` its insertion point on its sheet when that is read.
    pub fn of(t: &LinkTarget, at: Option<[f64; 2]>) -> Self {
        LinkRow { label: t.label.clone(), page: t.page, sym: t.placement, at }
    }
}

/// A device: fields, pins, contact mirror, references.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DevDetail {
    /// the device (id of its first object)
    pub first: ElementId,
    pub tag: String,
    /// article type (`typ` of the symbol)
    pub typ: String,
    pub name: String,
    /// symbol name and kind
    pub sub: String,
    pub lage: String,
    pub fields: Vec<FieldRow>,
    pub pins: Vec<PinRow>,
    /// contact mirror: (place, position of the contact or "frei")
    pub slots: Vec<(String, String)>,
    pub links: Vec<LinkRow>,
    /// coil of a contactor contact: `Ok` = position, `Err` = no coil assigned
    pub coil: Option<Result<String, ()>>,
    /// project (.ewf): the article type can be changed
    pub project: bool,
    /// connections of the device and where they are drawn; devices a part symbol can be linked to
    pub views: Option<super::views::ViewsDetail>,
}

#[derive(Serialize, Clone, Debug)]
pub struct TextDetail {
    pub obj: ElementId,
    pub text: String,
    pub size: f64,
    /// 0 left, 1 centre, 2 right
    pub just: i32,
}

#[derive(Serialize, Clone, Debug)]
pub struct LineDetail {
    pub obj: ElementId,
    pub line: [f64; 4],
    /// ends at free places (otherwise at a device pin)
    pub free: [bool; 2],
    pub length: f64,
    pub angle: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct WireDetail {
    pub runs: usize,
    pub segments: usize,
    pub length: f64,
    /// the cable core the conductors run in (`-W1:3`, empty: none); `None` when they differ or the project shows cores
    /// only by their symbol (EWF)
    pub core: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct StrokeDetail {
    pub lsize: Option<f64>,
    pub lkind: Option<String>,
    pub lcolor: Option<String>,
    /// fill only if all selected objects are closed
    pub fill: bool,
    pub fkind: Option<i32>,
    pub fcolor: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Palette {
    pub dashes: Vec<(&'static str, &'static str)>,
    /// (code, name, colour as `#rrggbb`)
    pub colors: Vec<(&'static str, &'static str, &'static str)>,
}

/// The sections of the inspector for the selection.
#[derive(Serialize, Clone, Debug, Default)]
pub struct InspectDetail {
    /// `device`, `wire`, `text`, `shape`, `point`, `many`, `other`
    pub kind: &'static str,
    /// Sheet and object numbers of the selection: the UI sends them with every change command (selection signature)
    pub page: i64,
    pub sel: Vec<ElementId>,
    pub title: String,
    pub sub: String,
    pub units: usize,
    pub n_dev: usize,
    pub n_line: usize,
    pub n_text: usize,
    pub n_shape: usize,
    pub n_point: usize,
    pub n_other: usize,
    pub bbox: Option<[f64; 4]>,
    pub device: Option<DevDetail>,
    pub text: Option<TextDetail>,
    /// Frame of a single rectangle, oval, arc or text: object and (x, y, w, h)
    pub rect: Option<(ElementId, [f64; 4])>,
    pub line: Option<LineDetail>,
    pub point: Option<[f64; 2]>,
    pub wire: Option<WireDetail>,
    pub stroke: Option<StrokeDetail>,
    pub palette: Palette,
}

pub(super) const DASHES: &[(&str, &str)] = &[("0", "Durchgezogen"), ("13_3", "Gestrichelt"), ("16_3_1_3", "Strichpunkt"), ("5_3", "Kurz gestrichelt")];
/// Wire colours as in the switch cabinet (IEC 60445 and practice).
pub(super) const COLORS: &[(&str, &str, &str)] = &[
    ("0", "Schwarz", "#000000"),
    ("&00C00000", "Rot", "#c00000"),
    ("&000050C8", "Blau", "#0050c8"),
    ("&007A4A1E", "Braun", "#7a4a1e"),
    ("&00808080", "Grau", "#808080"),
    ("&00008040", "Grün", "#008040"),
    ("&00E07000", "Orange", "#e07000"),
];

/// The colour code of the palette for `c` (`0` black, else `&00RRGGBB`).
pub(super) fn color_code(c: kxmodel::edit::Rgb) -> String {
    if c == kxmodel::edit::Rgb(0, 0, 0) {
        "0".to_string()
    } else {
        format!("&00{:02X}{:02X}{:02X}", c.0, c.1, c.2)
    }
}

/// The colour of a palette code.
pub(super) fn code_color(code: &str) -> Option<kxmodel::edit::Rgb> {
    let code = code.trim();
    if code == "0" {
        return Some(kxmodel::edit::Rgb(0, 0, 0));
    }
    let hex = code.strip_prefix("&00").filter(|h| h.len() == 6)?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(kxmodel::edit::Rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// The dash code of the palette for dash and gap lengths (`0` solid, else `13_3`).
pub(super) fn dash_code(dash: &[f64]) -> String {
    if dash.is_empty() {
        return "0".to_string();
    }
    dash.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("_")
}

/// The fill code: 0 none, 8 white (paper), 1 its colour.
pub(super) fn fill_code(f: &kxmodel::edit::Fill) -> i32 {
    match f {
        kxmodel::edit::Fill::None => 0,
        kxmodel::edit::Fill::Paper => 8,
        _ => 1,
    }
}
