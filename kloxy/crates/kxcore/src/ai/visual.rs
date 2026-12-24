//! Render only host-selected objects. Electrical evidence stays with the graph checks.
use crate::Workspace;
use kxmodel::{
    draw::{Item, Prim},
    ElementId,
};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct View<'a> {
    pub page: i64,
    pub revision: &'a str,
    pub objects: &'a BTreeSet<ElementId>,
    /// Lower left corner and size in drawing points.
    pub rect: [f64; 4],
}

pub struct Image {
    task: u64,
    pub revision: String,
    pub page: i64,
    pub objects: Vec<ElementId>,
    pub rect: [f64; 4],
    pub warnings: Vec<String>,
    pub clipped: bool,
    /// Both formats retain one drawing point per output unit.
    pub scale: f64,
    pub pdf: Vec<u8>,
    pub svg: String,
    pub elapsed_us: u128,
}

impl Image {
    pub fn evidence(&self) -> serde_json::Value {
        serde_json::json!({"warnings":self.warnings,"revision":self.revision,"page":self.page,"objects":self.objects,"rect":self.rect,"clipped":self.clipped,
            "scale":self.scale,"printBytes":self.pdf.len(),"printDigest":kxdocs::versions::digest(&self.pdf),
            "bytes":self.svg.len(),"elapsed_us":self.elapsed_us,"digest":kxdocs::versions::digest(self.svg.as_bytes())})
    }

    /// A visual comparison says nothing about electrical continuity.
    pub fn compare(&self, after: &Self) -> Result<serde_json::Value, String> {
        if self.task != after.task || self.page != after.page || self.objects != after.objects || self.rect != after.rect || self.scale != after.scale || self.revision == after.revision {
            return Err("Bildausschnitte gehören nicht zur selben Änderung.".into());
        }
        let before = self.evidence();
        let next = after.evidence();
        let binding = serde_json::json!([before, next, self.objects, self.revision, after.revision]);
        Ok(serde_json::json!({"before":before,"after":next,"requested":self.objects,"initial":self.revision,"repaired":after.revision,
            "binding":kxdocs::versions::digest(binding.to_string().as_bytes()),"clipped":self.clipped||after.clipped,
            "changed":self.svg!=after.svg||self.pdf!=after.pdf,"connectivity":"unchecked"}))
    }
}

impl Workspace {
    /// Use the full sheet bounds but reveal only the authorised objects of this page.
    pub fn reviewed_overview(&mut self, task: u64, page: i64, revision: &str, allowed: &BTreeSet<(i64, ElementId)>, stop: &AtomicBool) -> Result<Image, String> {
        let objects: BTreeSet<_> = allowed.iter().filter_map(|(n, id)| (*n == page).then_some(*id)).take(129).collect();
        if objects.is_empty() || objects.len() > 128 || stop.load(Ordering::Acquire) || revision != self.repair_revision(task) {
            return Err("Übersicht nicht verfügbar.".into());
        }
        let rect = self.doc.header(page).ok_or("Blatt fehlt.")?.paper;
        self.reviewed_image(task, &View { page, revision, objects: &objects, rect }, allowed, stop)
    }

    /// Use the same task revision as a reviewed repair. The host owns the disclosure set.
    pub fn reviewed_image(&mut self, task: u64, view: &View<'_>, allowed: &BTreeSet<(i64, ElementId)>, stop: &AtomicBool) -> Result<Image, String> {
        let start = std::time::Instant::now();
        let revision = self.repair_revision(task);
        if revision != view.revision || !self.ai.sessions.iter().any(|s| s.id == task) {
            return Err("Veralteter Bildauftrag.".into());
        }
        if stop.load(Ordering::Relaxed) || view.objects.is_empty() || view.objects.len() > 128 || !view.objects.iter().all(|id| allowed.contains(&(view.page, *id))) {
            return Err("Bildausschnitt nicht freigegeben.".into());
        }
        let items = self.doc.page_items(view.page);
        let (svg, pdf, clipped) = render(view, &items, stop)?;
        let sheet = self.doc.model(view.page).ok_or("Blatt nicht verfügbar.")?;
        let warnings = crate::check::readability::scoped_warnings(&self.doc.devices(), &sheet, &items, 1., 4., Some(view.objects));
        if stop.load(Ordering::Acquire) || self.repair_revision(task) != revision {
            return Err("Bildauftrag abgebrochen oder veraltet.".into());
        }
        Ok(Image { warnings, task, revision, page: view.page, objects: view.objects.iter().copied().collect(), rect: view.rect, clipped, scale: 1., pdf, svg, elapsed_us: start.elapsed().as_micros() })
    }
}

fn render(view: &View<'_>, items: &[Item], stop: &AtomicBool) -> Result<(String, Vec<u8>, bool), String> {
    let [x, y, width, height] = view.rect;
    if !view.rect.iter().all(|v| v.is_finite()) || x + width <= x || y + height <= y || width <= 0. || height <= 0. || width > 4096. || height > 4096. {
        return Err("Ungültiger Bildbereich.".into());
    }
    let mut seen = BTreeSet::new();
    let mut visible = Vec::new();
    let mut clipped = false;
    let mut budget = 32000usize;
    for item in items {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        let Some(id) = item.obj.filter(|id| view.objects.contains(id)) else { continue };
        let cost = match &item.prim {
            Prim::Text { text, .. } => 1 + text.len(),
            Prim::Path { pts, .. } => 1 + pts.len(),
            _ => return Err("Bildinhalt nicht verfügbar.".into()),
        };
        budget = budget.checked_sub(cost).ok_or("Zu viele Bilddaten.")?;
        let [l, b, r, t] = kxsdk::api::geom::prim_bbox(&item.prim);
        let extent = crate::check::readability::printed_extent(&item.prim).unwrap_or([l, b, r, t]);
        if !extent.iter().chain([l, b, r, t].iter()).all(|p| p.is_finite()) {
            return Err("Ungültige Geometrie.".into());
        }
        let [left, bottom, right, top] = extent;
        clipped |= left < x || bottom < y || right > x + width || top > y + height;
        clipped |= l < x || b < y || r > x + width || t > y + height;
        if r < x || t < y || l > x + width || b > y + height {
            continue;
        }
        let mut local = item.clone();
        let shift = |p: &mut [f64; 2]| {
            p[0] -= x;
            p[1] -= y;
        };
        match &mut local.prim {
            Prim::Text { origin, .. } => shift(origin),
            Prim::Path { pts, .. } => pts.iter_mut().for_each(shift),
            _ => unreachable!(),
        }
        seen.insert(id);
        visible.push(local);
    }
    if seen.is_empty() || seen != *view.objects {
        return Err("Objekt ausserhalb des Ausschnitts oder nicht verfügbar.".into());
    }
    let svg = kxprint::svg::items_svg(width, height, visible.iter().cloned());
    if svg.len() > 1_048_576 || stop.load(Ordering::Relaxed) {
        return Err("Bildlimit erreicht oder abgebrochen.".into());
    }
    let pdf = kxprint::pdf::to_pdf(&[kxprint::pdf::PdfPage { width, height, items: visible }]);
    if pdf.len() > 1_048_576 || stop.load(Ordering::Acquire) {
        return Err("Drucklimit erreicht oder abgebrochen.".into());
    }
    Ok((svg, pdf, clipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remove_neighbours_before_encoding_and_report_clipping() {
        let id = ElementId::from_u32;
        let label = |n, text: &str| Item {
            obj: Some(id(n)),
            prim: Prim::Text {
                origin: [4., 4.],
                w: 20.,
                h: 10.,
                text: text.into(),
                size: 10.,
                just: 0,
                bold: false,
                italic: false,
                line: 1.,
                rotate: 0.,
                color: kxmodel::draw::Color(0, 0, 0),
                font: "Arial".into(),
                kern: 0.,
            },
        };
        let items = [label(1, "Public"), label(2, "Private")];
        let objects = BTreeSet::from([id(1)]);
        let mut view = View { page: 1, revision: "r", objects: &objects, rect: [0., 0., 20., 20.] };
        let stop = AtomicBool::new(false);
        let (svg, pdf, clipped) = render(&view, &items, &stop).unwrap();
        assert!(clipped && svg.contains("Public") && !svg.contains("Private"));
        assert!(pdf.starts_with(b"%PDF-"));
        let (single_svg, single_pdf, _) = render(&view, &items[..1], &stop).unwrap();
        assert_eq!(svg, single_svg);
        assert_eq!(pdf, single_pdf);
        view.rect[2] = 60.;
        assert!(!render(&view, &items, &stop).unwrap().2);
        let mut rotated = label(1, "Long printed text");
        if let Prim::Text { rotate, w, origin, .. } = &mut rotated.prim {
            *rotate = 90.;
            *w = 5.;
            *origin = [15., 2.];
        }
        assert!(render(&view, &[rotated], &stop).unwrap().2);
        stop.store(true, Ordering::Relaxed);
        assert!(render(&view, &items, &stop).is_err());
    }
}
