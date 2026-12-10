//! Helpers of the device tests: input events and a free spot on a sheet.

use kxcore::{InputEv, Workspace};

pub fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Lower left corner of a 200 × 200 square of the sheet that nothing touches.
pub fn free_spot(w: &mut Workspace, page: i64) -> kxmodel::P {
    let s = w.doc.session.as_mut().unwrap();
    s.ensure_loaded(page).unwrap();
    let m = s.model(page).unwrap();
    let area = m.header.page_area().expect("page area");
    let boxes: Vec<kxmodel::Rect> =
        m.devices.iter().map(|d| d.id).chain(m.wires.iter().map(|x| x.id)).chain(m.shapes.iter().map(|x| x.id)).chain(m.texts.iter().map(|t| t.id)).filter_map(|id| m.extent(id)).collect();
    let hits = |x: f64, y: f64| boxes.iter().any(|b| b[0] <= x + 200.0 && b[2] >= x && b[1] <= y + 200.0 && b[3] >= y);
    let (x0, y0) = (((area[0] + 60.0) / 20.0).ceil() * 20.0, ((area[1] + 60.0) / 20.0).ceil() * 20.0);
    (0..40)
        .flat_map(|j| (0..60).map(move |i| [x0 + 20.0 * i as f64, y0 + 20.0 * j as f64]))
        .find(|p| p[0] + 260.0 < area[2] && p[1] + 260.0 < area[3] && !hits(p[0], p[1]))
        .expect("a free spot on the sheet")
}
