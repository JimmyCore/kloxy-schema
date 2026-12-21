//! Pictures of the pages: draw lists from the cache, hit grids, page jobs for the worker and symbol pictures.

use super::Document;
use crate::draw::pagejob::{ItemsGen, PageJob, PageOut};
use kxmodel::draw::Item;
use std::rc::Rc;
use std::sync::Arc;

// A full document export must not pin every page and spatial index in the editor.
const DRAWING_LIMIT: usize = 16;
#[derive(Clone, Copy, Debug, serde::Serialize, PartialEq, Eq)]
pub struct ResourceCounts {
    pub models: u64,
    pub registers: u64,
    pub placements: u64,
    pub tagging: u64,
    pub model_entries: usize,
    pub drawings: u64,
    pub drawing_entries: usize,
    pub drawing_limit: usize,
}

struct Drawing {
    gen: ItemsGen,
    items: Arc<Vec<Item>>,
    grid: std::cell::OnceCell<Rc<kxmodel::Grid>>,
    used: std::cell::Cell<u64>,
}

#[derive(Default)]
pub(super) struct Drawings {
    builds: std::cell::Cell<u64>,
    entries: std::collections::HashMap<i64, Drawing>,
    clock: std::cell::Cell<u64>,
}

impl Drawings {
    fn tick(&self) -> u64 {
        let n = self.clock.get().wrapping_add(1);
        self.clock.set(n);
        n
    }

    fn get(&self, num: i64, gen: ItemsGen) -> Option<Arc<Vec<Item>>> {
        let entry = self.entries.get(&num).filter(|e| e.gen == gen)?;
        entry.used.set(self.tick());
        Some(entry.items.clone())
    }

    fn put(&mut self, num: i64, gen: ItemsGen, items: Arc<Vec<Item>>) {
        if self.entries.len() >= DRAWING_LIMIT && !self.entries.contains_key(&num) {
            if let Some((&old, _)) = self.entries.iter().min_by_key(|(_, e)| e.used.get()) {
                self.entries.remove(&old);
            }
        }
        let used = self.tick().into();
        self.entries.insert(num, Drawing { gen, items, grid: Default::default(), used });
    }
}

impl Document {
    /// Draw list and its hit grid (`geometry::item_grid`), built once per draw list: hits and nearness
    /// search in buckets instead of all primitives of the page.
    pub(crate) fn page_hits(&mut self, num: i64) -> (Arc<Vec<Item>>, Rc<kxmodel::Grid>) {
        let items = self.page_items(num);
        let entry = &self.drawings.entries[&num];
        let grid = entry.grid.get_or_init(|| Rc::new(crate::base::geometry::item_grid(&items)));
        (items, grid.clone())
    }

    /// The picture of a page for the UI: draw list with hints, encoded, and the computing time (µs).
    pub fn page_bytes(&mut self, num: i64) -> (Vec<u8>, u64) {
        let out = self.page_job(num).run();
        self.take_page(&out);
        (out.bytes, out.us)
    }

    /// The draw list of a page, from the cache while the page has not changed.
    pub fn page_items(&mut self, num: i64) -> Arc<Vec<Item>> {
        let gen = self.items_gen(num);
        if let Some(items) = self.drawings.get(num, gen) {
            return items;
        }
        let items = self.draw_items(num).unwrap_or_default();
        self.drawings.put(num, gen, items.clone());
        items
    }

    /// Result of a [`PageJob`]: the newly computed draw list goes into the cache if the page still has the
    /// revision of the job.
    pub fn take_page(&mut self, out: &PageOut) {
        if let Some(it) = &out.built {
            self.take_items(out.num, out.gen, it.clone());
        }
    }

    /// Job for the picture of a page: on a read copy, so it can be computed outside the core
    /// thread. The draw list from the cache goes along if it fits the revision.
    pub fn page_job(&self, num: i64) -> PageJob {
        let gen = self.items_gen(num);
        let items = self.drawings.get(num, gen);
        let kloxy = if items.is_none() { self.draw_items(num) } else { None };
        let kloxy_hints = self
            .kloxy
            .as_ref()
            .and_then(|k| {
                let id = k.sheet_numbered(num)?;
                let labels = kxplant::plc::view::sheet_hints(k.placement_roles(id), || self.model(num));
                (!labels.is_empty()).then(|| k.hints(id, &labels))
            })
            .unwrap_or_default();
        PageJob { kloxy, kloxy_hints, num, header: self.header(num).unwrap_or_default(), gen, items }
    }

    // Hit testing and exports use the same geometry, without screen-only PLC hints.
    fn draw_items(&self, num: i64) -> Option<Arc<Vec<Item>>> {
        self.drawings.builds.set(self.drawings.builds.get() + 1);
        let k = self.kloxy.as_ref()?;
        let mut list = k.draw(k.sheet_numbered(num)?)?;
        list.extend(self.cabinet_items(k, num));
        Some(Arc::new(list))
    }

    /// The cabinet views that stand on sheet `num` of a kloxy project, drawn from their records.
    fn cabinet_items(&self, k: &kxkxp::store::Project, num: i64) -> Vec<Item> {
        let Some(cabs) = k.cabinets().filter(|c| !c.views.is_empty()) else { return Vec::new() };
        let Some(id) = k.sheet_numbered(num) else { return Vec::new() };
        if !k.placement_roles(id).any(|(placement, _, _)| cabs.views.iter().any(|v| v.housing == placement)) {
            return Vec::new();
        }
        let devs = kxmodel::edit::Book::devices(k);
        let lookup = self.book.lookup();
        let work = self.model(num).and_then(|m| m.works().next().map(|t| t.id));
        let mut out = Vec::new();
        for view in cabs.views.iter().filter(|v| devs.placement(v.housing).is_some_and(|p| p.page == num)) {
            if let Some((prims, _)) = kxadapter::ewf::draw_view(view, cabs, &devs, &|id| lookup(id)) {
                out.extend(prims.into_iter().map(|prim| Item { prim, obj: work }));
            }
        }
        out
    }

    fn take_items(&mut self, num: i64, gen: ItemsGen, it: Arc<Vec<Item>>) {
        if self.items_gen(num) == gen {
            self.drawings.put(num, gen, it);
        }
    }

    /// Like `symbol_bytes`, rotated (quarters, 0 to 3) and optionally mirrored: the ghost of the symbol tool.
    pub fn symbol_bytes_rot(&mut self, id: &str, rot: u8, mirror: bool) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items_ops(id, &kxmodel::transform::ops_of(rot, mirror))?;
        let h = kxmodel::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }

    /// Work on the active editor, independent of elapsed time.
    pub fn resource_counts(&self) -> ResourceCounts {
        let models = self.kloxy.as_ref().map(|k| k.read_counts());
        ResourceCounts {
            models: models.map_or(0, |m| m.models),
            registers: models.map_or(0, |m| m.registers),
            placements: models.map_or(0, |m| m.placement_batches),
            tagging: self.tag_passes,
            model_entries: models.map_or(0, |m| m.resident_models),
            drawings: self.drawings.builds.get(),
            drawing_entries: self.drawings.entries.len(),
            drawing_limit: DRAWING_LIMIT,
        }
    }

    /// Revision a draw list is valid for (see `PageJob::gen`).
    fn items_gen(&self, num: i64) -> ItemsGen {
        (self.page_gen.get(&num).copied().unwrap_or(0), self.uid.0)
    }

    /// Page `num` changed: rebuild the draw list, the counter rises.
    pub fn touch(&mut self, num: i64) {
        self.gen += 1;
        self.drawings.entries.remove(&num);
        self.page_gen.insert(num, self.gen);
    }

    /// Every loaded page changed: all draw lists are rebuilt.
    pub fn touch_all(&mut self) {
        self.gen += 1;
        self.drawings.entries.clear();
        for n in self.loaded_pages() {
            self.page_gen.insert(n, self.gen);
        }
    }

    /// Draw list of a symbol (preview and ghost) in binary format; paper = frame of the symbol.
    pub fn symbol_bytes(&mut self, id: &str) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items(id)?;
        let h = kxmodel::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Count actual cache misses across the same sequence. Inject one premature eviction
    // without advancing the revision to prove that the guard catches redundant work.
    fn check_drawing_reuse(doc: &mut Document, evict_at: Option<usize>) -> Result<(), usize> {
        let mut builds = 0;
        for read in 0..100 {
            if evict_at == Some(read) {
                doc.drawings.entries.remove(&1);
            }
            let out = doc.page_job(1).run();
            builds += usize::from(out.built.is_some());
            doc.take_page(&out);
        }
        if builds == 1 {
            Ok(())
        } else {
            Err(builds)
        }
    }

    #[test]
    fn repeated_picture_requests_reject_an_extra_rebuild() {
        let _settings = crate::settings::SettingsHere::enter();
        let temp = kxtest::Temp::new("drawing-reuse");
        let path = temp.path().join("Drawing.kxs");
        kxkxp::store::Project::create_native(&path, "Drawing", "Test", None).unwrap();
        let mut w = crate::Workspace::open_kxs(&path, &[]);
        assert_eq!(w.doc.page_nums(), [1]);
        check_drawing_reuse(&mut w.doc, None).unwrap();
        w.doc.touch(1);
        assert_eq!(check_drawing_reuse(&mut w.doc, Some(50)), Err(2));
    }

    #[test]
    fn drawing_and_hit_grid_share_a_bounded_lifetime() {
        let mut doc = Document::default();
        let (first, grid) = doc.page_hits(1);
        let second = Arc::downgrade(&doc.page_items(2));
        for num in 3..=DRAWING_LIMIT as i64 {
            doc.page_items(num);
        }
        assert!(Arc::ptr_eq(&first, &doc.page_items(1)));
        doc.page_items(99);
        assert!(second.upgrade().is_none());
        assert!(Rc::ptr_eq(&grid, &doc.page_hits(1).1));
        let previous = doc.items_gen(1);
        doc.touch(1);
        doc.take_items(1, previous, first.clone());
        let (fresh, next) = doc.page_hits(1);
        assert!(!Arc::ptr_eq(&first, &fresh));
        assert!(!Rc::ptr_eq(&grid, &next));
        doc.touch_all();
        assert!(doc.drawings.entries.is_empty());
    }
}
