//! Revision clouds: a scalloped outline around a changed area, as drawn
//! on technical drawings. The outline is an ordinary closed polyline, so
//! EWF shows it as a plain `Poly`.

use crate::session::Session;
use crate::style::{Attr, Style};

/// Colour of clouds drawn into a sheet (`&00RRGGBB`), recognisable so that
/// they can be found and removed again.
pub const CLOUD_COLOR: &str = "&00D03030";

pub use kxmodel::draw::shapes::cloud_pts;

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
