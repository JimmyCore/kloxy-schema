//! The layout: height per band, converted to the grid and form of a sheet.

use super::band::Band;
use super::learn::{mode, sample};
use kxewf::doc::{Doc, PageHeader};
use serde::{Deserialize, Serialize};

/// The layout: height per band above the lower edge of the drawing frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aufbau {
    /// topmost rail (L1); the others each [`crate::wiring::kits::RAIL_STEP`] lower
    pub rails: f64,
    pub protect: f64,
    pub plc: f64,
    pub switch: f64,
    pub terminals: f64,
    pub cable: f64,
    pub field: f64,
    /// height of the drawing frame the heights hold for (other form: in proportion)
    pub frame_height: f64,
    /// how many sheets it was read from (0 = default)
    pub sheets: usize,
    /// bands that were read ([`Band::key`]); the rest are defaults
    pub learned: Vec<String>,
}

impl Default for Aufbau {
    fn default() -> Self {
        Aufbau::default_for(1108.0)
    }
}

pub(super) fn r10(v: f64) -> f64 {
    (v / 10.0).round() * 10.0
}

impl Aufbau {
    /// Default for a sheet without a model: cabinet on top, terminal line a good third above the lower edge, field below
    /// (the same values as `kits::rail_geometry` and `feldabgang::default_line`).
    pub fn default_for(frame_height: f64) -> Aufbau {
        let fh = if frame_height > 200.0 { frame_height } else { 1108.0 };
        let rails = fh - 94.0;
        let protect = rails - 4.0 * crate::wiring::kits::RAIL_STEP - 60.0;
        let terminals = r10((fh * 0.37).max(200.0));
        Aufbau {
            rails,
            protect,
            plc: protect - 100.0,
            switch: r10(terminals + (protect - terminals) / 3.0),
            terminals,
            cable: terminals - crate::wiring::feeder::CABLE_DY,
            field: terminals - crate::wiring::feeder::DEVICE_DY,
            frame_height: fh,
            sheets: 0,
            learned: Vec::new(),
        }
    }

    pub fn get(&self, b: Band) -> f64 {
        match b {
            Band::Rails => self.rails,
            Band::Protect => self.protect,
            Band::Plc => self.plc,
            Band::Switch => self.switch,
            Band::Terminals => self.terminals,
            Band::Cable => self.cable,
            Band::Field => self.field,
        }
    }

    pub(super) fn set(&mut self, b: Band, v: f64) {
        match b {
            Band::Rails => self.rails = v,
            Band::Protect => self.protect = v,
            Band::Plc => self.plc = v,
            Band::Switch => self.switch = v,
            Band::Terminals => self.terminals = v,
            Band::Cable => self.cable = v,
            Band::Field => self.field = v,
        }
    }

    pub fn is_learned(&self, b: Band) -> bool {
        self.learned.iter().any(|k| k == b.key())
    }

    /// Absolute height of the band on a sheet with header `h`, on the grid of the sheet (10 pt from the origin).
    pub fn y(&self, h: &PageHeader, b: Band) -> f64 {
        let fh = h.frame[3];
        let scale = if fh > 200.0 && self.frame_height > 200.0 && (fh - self.frame_height).abs() > 1.0 { fh / self.frame_height } else { 1.0 };
        let y = h.frame[1] + self.get(b) * scale;
        h.zero[1] + ((y - h.zero[1]) / 10.0).round() * 10.0
    }

    /// Distances for the field feeder: cable and device below the terminal line.
    pub fn bands(&self) -> crate::wiring::feeder::Bands {
        let (c, d) = (self.terminals - self.cable, self.terminals - self.field);
        if c > 0.0 && d > c {
            crate::wiring::feeder::Bands { cable: c, device: d }
        } else {
            Default::default()
        }
    }

    /// Distances for a field feeder on sheet `h` with the terminal line at `k`: to the cable and device height of the
    /// sheet (from the gridded heights, so that calculating twice gives the same).
    pub fn bands_at(&self, h: &PageHeader, k: f64) -> crate::wiring::feeder::Bands {
        let (c, d) = (k - self.y(h, Band::Cable), k - self.y(h, Band::Field));
        if c > 0.0 && d > c {
            crate::wiring::feeder::Bands { cable: c, device: d }
        } else {
            self.bands()
        }
    }

    /// The layout for a specific sheet: if the sheet itself already has at least two symbols of a band at one height,
    /// that height applies (new things line up); otherwise the layout of the project.
    pub fn for_page(&self, doc: &Doc) -> Aufbau {
        let h = doc.header();
        let mut out = self.clone();
        if h.frame[3] <= 200.0 {
            return out;
        }
        // convert the heights of this layout to the form of the sheet
        if (h.frame[3] - out.frame_height).abs() > 1.0 {
            for b in Band::ALL {
                out.set(b, self.y(&h, b) - h.frame[1]);
            }
            out.frame_height = h.frame[3];
        }
        // Own heights of the sheet: if a height is uniform in the project (read), the sheet's height only counts as a
        // variation (up to 60 pt off), so that a misdrawn sheet does not become the model for new things. If it is not
        // (default, non-uniform project), the sheet's own row applies: new things line up next to what exists.
        let own = sample(doc, &h);
        let mut from_sheet: Vec<Band> = Vec::new();
        for b in Band::ALL {
            if let Some((v, n)) = mode(own.iter().filter(|s| s.0 == b).map(|s| s.1)) {
                let take = if self.is_learned(b) { (n >= 2 || b == Band::Rails) && (v - out.get(b)).abs() <= 60.0 } else { true };
                if take {
                    out.set(b, v);
                    from_sheet.push(b);
                }
            }
        }
        // cables and field devices hang on the terminal line: if it comes from the sheet, they follow it at the distances of
        // the layout
        if from_sheet.contains(&Band::Terminals) {
            for b in [Band::Cable, Band::Field] {
                if !from_sheet.contains(&b) {
                    out.set(b, out.terminals - (self.terminals - self.get(b)));
                }
            }
        }
        out
    }

    /// Height a symbol of kind `kind` belongs at on this sheet when the model names `y`. Terminals stay on an existing
    /// row near `y` (a deliberate second row). `None`: the kind has no fixed height.
    pub fn place_y(&self, doc: &Doc, kind: &str, y: f64) -> Option<(f64, Band)> {
        let b = Band::of_kind(kind)?;
        if b == Band::Rails {
            return None;
        }
        let h = doc.header();
        if h.frame[3] <= 200.0 {
            return None;
        }
        let mut want = self.for_page(doc).y(&h, b);
        if b == Band::Terminals {
            let near = crate::wiring::feeder::terminal_rows(doc).into_iter().map(|r| r.0).filter(|r| (r - y).abs() <= 30.0).min_by(|a, c| (a - y).abs().total_cmp(&(c - y).abs()));
            if let Some(r) = near {
                want = r;
            }
        }
        Some((want, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_keeps_cabinet_above_field() {
        let a = Aufbau::default_for(1108.0);
        assert!(a.rails > a.protect && a.protect > a.plc && a.plc > a.switch && a.switch > a.terminals && a.terminals > a.cable && a.cable > a.field && a.field > 0.0, "{a:?}");
        assert_eq!(a.bands(), crate::wiring::feeder::Bands::default());
        assert_eq!(a.sheets, 0);
    }

    #[test]
    fn heights_follow_the_form_and_its_grid() {
        let mut a = Aufbau::default_for(1108.0);
        a.terminals = 390.0;
        a.field = 230.0;
        let h = PageHeader { frame: [40.0, 40.0, 1600.0, 1108.0], zero: [40.0, 114.0], grid: 10.0, ..Default::default() };
        assert_eq!(a.y(&h, Band::Terminals), 434.0);
        assert_eq!(a.y(&h, Band::Field), 274.0);
        // half-height form: in proportion, on the grid from the origin
        let h2 = PageHeader { frame: [0.0, 0.0, 800.0, 554.0], zero: [0.0, 4.0], grid: 10.0, ..Default::default() };
        assert_eq!(a.y(&h2, Band::Terminals), 194.0);
        let text = a.brief(&h);
        assert!(text.contains("Klemmen: y 434") && text.contains("Stellantrieb, Heizung): y 274") && text.contains("Vorgabe"), "{text}");
    }
}
