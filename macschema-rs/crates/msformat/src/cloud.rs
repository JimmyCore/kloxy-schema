//! Revision clouds: a scalloped outline around a changed area, as drawn
//! on technical drawings. The outline is an ordinary closed polyline, so
//! EWF shows it as a plain `Poly`.

use crate::draw::P;
use crate::session::Session;
use crate::style::{Attr, Style};

/// Colour of clouds drawn into a sheet (`&00RRGGBB`), recognisable so that
/// they can be found and removed again.
pub const CLOUD_COLOR: &str = "&00D03030";

/// Closed outline around `rect = [x0, y0, x1, y1]`. `bump` is the width of one
/// scallop; each side gets a whole number of them. The first point equals the last.
pub fn cloud_pts(rect: [f64; 4], bump: f64) -> Vec<P> {
    let (x0, y0, x1, y1) = (rect[0].min(rect[2]), rect[1].min(rect[3]), rect[0].max(rect[2]), rect[1].max(rect[3]));
    let bump = bump.max(4.0);
    // corners counter-clockwise; the outside is on the right of the walking direction
    let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let mut out: Vec<P> = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-6 {
            continue;
        }
        let n = ((len / bump).round() as usize).max(1);
        let s = len / n as f64;
        let (ux, uy) = (dx / len, dy / len);
        // outward normal for a counter-clockwise walk
        let (nx, ny) = (uy, -ux);
        for k in 0..n {
            let start = [a[0] + ux * s * k as f64, a[1] + uy * s * k as f64];
            // half circle from `start` to `start + s`, bulging outward
            let steps = 8;
            for j in 0..steps {
                let t = j as f64 / steps as f64;
                let th = std::f64::consts::PI * t;
                let along = s * 0.5 * (1.0 - th.cos());
                let out_by = s * 0.5 * th.sin();
                out.push([start[0] + ux * along + nx * out_by, start[1] + uy * along + ny * out_by]);
            }
        }
    }
    if let Some(f) = out.first().copied() {
        out.push(f);
    }
    out
}

impl Session {
    /// Draws a revision cloud around `rect` into a sheet. Returns the object index.
    pub fn add_revision_cloud(&mut self, num: i64, rect: [f64; 4]) -> Option<kxmodel::ElementId> {
        let w = (rect[2] - rect[0]).abs().max((rect[3] - rect[1]).abs());
        let bump = (w / 14.0).clamp(7.0, 14.0);
        let pts = cloud_pts(rect, bump);
        let mut st: Style = crate::session::default_line_style();
        st.set(Attr::Lcolor, CLOUD_COLOR);
        st.set(Attr::Lsize, "1.2");
        self.add_shape(num, "Poly", &pts, &st)
    }

    /// Removes the clouds of a sheet (polylines in the cloud colour). Returns how many.
    pub fn remove_revision_clouds(&mut self, num: i64) -> usize {
        if self.ensure_loaded(num).is_err() {
            return 0;
        }
        let Some(doc) = self.doc(num) else { return 0 };
        let idx: Vec<usize> =
            doc.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "Poly" && o.style.get(Attr::Lcolor).map(|c| c.eq_ignore_ascii_case(CLOUD_COLOR)).unwrap_or(false)).map(|(i, _)| i).collect();
        let n = idx.len();
        if n > 0 {
            self.delete_objects_slots(num, &idx);
        }
        n
    }
}
