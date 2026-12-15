//! Pictures of the pages: draw lists from the cache, hit grids, page jobs for the worker and symbol pictures.

use super::Document;
use crate::draw::pagejob::{ItemsGen, PageJob, PageOut};
use kxewf::draw::Item;
use std::rc::Rc;
use std::sync::Arc;

impl Document {
    /// Draw list and its hit grid (`geometry::item_grid`), built once per draw list: hits and nearness
    /// search in buckets instead of all primitives of the page.
    pub(crate) fn page_hits(&mut self, num: i64) -> (Arc<Vec<Item>>, Rc<kxmodel::Grid>) {
        let items = self.page_items(num);
        if let Some((built, grid)) = self.hit_grids.get(&num) {
            if Arc::ptr_eq(built, &items) {
                return (items, grid.clone());
            }
        }
        let grid = Rc::new(crate::base::geometry::item_grid(&items));
        self.hit_grids.insert(num, (items.clone(), grid.clone()));
        (items, grid)
    }

    /// The picture of a page for the UI: draw list with hints, encoded, and the computing time (µs).
    pub fn page_bytes(&mut self, num: i64) -> (Vec<u8>, u64) {
        let out = self.page_job(num).run();
        self.take_page(&out);
        (out.bytes, out.us)
    }

    /// The draw list of a page, from the cache while the page has not changed.
    pub fn page_items(&mut self, num: i64) -> Arc<Vec<Item>> {
        let job = self.page_job(num);
        let it = job.items();
        self.take_items(job.num, job.gen, it.clone());
        it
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
        let items = self.items.get(&num).filter(|(g, _)| *g == gen).map(|(_, it)| it.clone());
        // a kloxy sheet is drawn here: the project has no read copy yet
        let kloxy = match (&items, &self.kloxy) {
            (None, Some(k)) => k.sheet_numbered(num).and_then(|id| k.draw(id)).map(|mut list| {
                list.extend(self.cabinet_items(k, num));
                Arc::new(list)
            }),
            _ => None,
        };
        let kloxy_hints = match (&self.kloxy, self.model(num)) {
            (Some(k), Some(m)) => k.sheet_numbered(num).map(|id| k.hints(id, &kxplant::plc::view::hint_labels(&m, &self.devices(), num))).unwrap_or_default(),
            _ => Vec::new(),
        };
        PageJob { view: self.session.as_ref().map(|s| s.read_view()), kloxy, kloxy_hints, num, header: self.header(num).unwrap_or_default(), gen, items }
    }

    /// The cabinet views that stand on sheet `num` of a kloxy project, drawn from their records.
    fn cabinet_items(&self, k: &kxkxp::store::Project, num: i64) -> Vec<Item> {
        let cabs = k.cabinets_now();
        let devs = kxmodel::edit::Book::devices(k);
        let lookup = self.book.lookup();
        let work = self.model(num).and_then(|m| m.works().next().map(|t| t.id));
        let mut out = Vec::new();
        for view in cabs.views.iter().filter(|v| devs.placement(v.housing).is_some_and(|p| p.page == num)) {
            if let Some((prims, _)) = kxsdk::cabinet::draw_view(view, &cabs, &devs, &|id| lookup(id)) {
                out.extend(prims.into_iter().map(|prim| Item { prim, obj: work }));
            }
        }
        out
    }

    fn take_items(&mut self, num: i64, gen: ItemsGen, it: Arc<Vec<Item>>) {
        if self.items_gen(num) == gen {
            self.items.insert(num, (gen, it));
        }
    }

    /// Like `symbol_bytes`, rotated (quarters, 0 to 3) and optionally mirrored: the ghost of the symbol tool.
    pub fn symbol_bytes_rot(&mut self, id: &str, rot: u8, mirror: bool) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items_ops(id, &kxewf::session::ops_of(rot, mirror))?;
        let h = kxewf::doc::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }

    /// Revision a draw list is valid for (see `PageJob::gen`).
    fn items_gen(&self, num: i64) -> ItemsGen {
        (self.page_gen.get(&num).copied().unwrap_or(0), self.session.as_ref().and_then(|s| s.doc(num)).map_or(self.uid.0, |d| d.gen()))
    }

    /// Page `num` changed: rebuild the draw list, the counter rises.
    pub fn touch(&mut self, num: i64) {
        self.gen += 1;
        self.page_gen.insert(num, self.gen);
    }

    /// Every loaded page changed: all draw lists are rebuilt.
    pub fn touch_all(&mut self) {
        self.gen += 1;
        for n in self.loaded_pages() {
            self.page_gen.insert(n, self.gen);
        }
    }

    /// Draw list of a symbol (preview and ghost) in binary format; paper = frame of the symbol.
    pub fn symbol_bytes(&mut self, id: &str) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items(id)?;
        let h = kxewf::doc::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }
}
