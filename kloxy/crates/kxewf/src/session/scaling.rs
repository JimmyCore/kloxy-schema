//! How large a placed symbol is drawn against the library, and drawing a device at another size. The sheet keeps no size
//! of its own: a scaled symbol is a scaled copy of its drawing (`Ext`), like a turned one, so EWF reads it as before. The
//! size is found by comparing that drawing with the library symbol it came from.

use super::Session;
use kxmodel::scale::{factor, percent_of, steps, GRID};
use kxmodel::{ElementId, Placement, Sheet};

type P = [f64; 2];

/// What the library says about a symbol that tells its plain size: its drawing frame and where its pins stand.
pub(super) struct Plain {
    ends: Vec<P>,
    size: P,
}

impl Plain {
    fn of(file: &crate::library::SymbolFile) -> Self {
        let [_, _, w, h] = file.frame();
        Self { ends: file.pins().iter().map(|p| p.1).collect(), size: [w.abs(), h.abs()] }
    }

    // Pins can move independently of the drawing. The frame follows the drawing
    // even when it is rotated, mirrored or a single pin has moved.
    fn frame_scale(&self, [x0, y0, x1, y1]: [f64; 4]) -> Option<u32> {
        let size = [x1 - x0, y1 - y0];
        let percent = percent_of(&[self.size], &[size])?;
        let [w, h] = self.size.map(|v| v * factor(percent));
        let matches = |[x, y]: P| (x - w).abs() < 0.01 && (y - h).abs() < 0.01;
        (matches(size) || matches([size[1], size[0]])).then_some(percent)
    }
}

impl Session {
    /// The plain size facts of the library symbol `id`, kept after the first look.
    fn plain_of(&self, id: &str) -> Option<std::sync::Arc<Plain>> {
        if let Some(found) = self.plain_sizes.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
            return found.clone();
        }
        let found = self.symbol_lookup.as_ref().and_then(|f| f(id)).map(|s| std::sync::Arc::new(Plain::of(&s)));
        self.plain_sizes.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), found.clone());
        found
    }

    /// Tells the session the library symbol `id` (a session that has no libraries, such as the one a conversion builds, learns
    /// the plain size of the symbols it places this way).
    pub fn learn_symbol(&self, id: &str, file: &crate::library::SymbolFile) {
        let plain = std::sync::Arc::new(Plain::of(file));
        self.plain_sizes.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), Some(plain));
    }

    /// The size a placed symbol is drawn at in percent of its library symbol; 100 when it has none or is no step.
    fn percent_placed(&self, d: &Placement) -> u32 {
        let Some(plain) = self.plain_of(&d.symbol_name) else { return 100 };
        if let Some(percent) = d.frame.and_then(|frame| plain.frame_scale(frame)) {
            return percent;
        }
        let placed: Vec<P> = d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect();
        percent_of(&plain.ends, &placed).unwrap_or(100)
    }

    /// Fills in the size of the devices of a model.
    pub(super) fn stamp_scales(&self, m: &mut Sheet) {
        if self.symbol_lookup.is_none() {
            return;
        }
        let sizes: Vec<(usize, u32)> = m.devices.iter().chain(&m.locked_devices).enumerate().map(|(i, d)| (i, self.percent_placed(d))).filter(|(_, p)| *p != 100).collect();
        let n = m.devices.len();
        for (i, p) in sizes {
            let d = if i < n { &mut m.devices[i] } else { &mut m.locked_devices[i - n] };
            d.scale = p;
        }
    }

    /// Draws the device containing object `id` of page `num` at `percent` of the size of its library symbol. A step the
    /// symbol does not offer on the grid is refused, nothing changes then.
    pub fn scale_device(&mut self, num: i64, id: ElementId, percent: u32) -> Result<(), String> {
        let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
        let m = self.model(num).ok_or("Blatt nicht geladen")?;
        let d = m.device_of(id).ok_or("Das ist kein Gerät.")?;
        let plain = self.plain_of(&d.symbol_name).ok_or_else(|| format!("Das Symbol «{}» ist nicht in den Bibliotheken.", d.symbol_name))?;
        if !steps(&plain.ends, GRID).contains(&percent) {
            return Err(format!("Dieses Symbol gibt es nicht in {percent} %, seine Anschlüsse kämen neben das Raster."));
        }
        let (gs, ge) = doc.slots_of(&[id]).first().and_then(|i| doc.group_of(*i)).ok_or("Das ist kein Gerät.")?;
        if doc.objects[gs..=ge].iter().any(|o| o.raw_kind() == "sQue") {
            return Err("Geräte mit Kontaktspiegel werden nicht in einer anderen Grösse gezeichnet.".into());
        }
        let now = d.scale;
        if now == percent {
            return Ok(());
        }
        self.scale_symbols(num, &[id], factor(percent) / factor(now));
        Ok(())
    }
}
