//! Drawing lists of a symbol for the preview and the shadow image.

use super::book::SymbolBook;
use kxewf::draw::symbol_prims;
use kxmodel::draw::Item;

impl SymbolBook {
    /// Like `items`, with the symbol rotated and mirrored (`kxmodel::transform::ops_of`): the shadow image of the symbol tool.
    /// The frame is the bounding frame of the rotated corners.
    pub fn items_ops(&mut self, id: &str, ops: &[kxmodel::transform::Transform]) -> Option<(Vec<Item>, [f64; 4])> {
        let info = self.find(id)?;
        let sym = self.symbol(&info.path)?;
        let items = kxewf::draw::symbol_prims_ops(&sym, [0.0, 0.0], ops).into_iter().map(|prim| Item { prim, obj: None }).collect();
        let f = sym.frame();
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for c in [[f[0], f[1]], [f[0] + f[2], f[1]], [f[0], f[1] + f[3]], [f[0] + f[2], f[1] + f[3]]] {
            let q = ops.iter().fold(c, |p, op| kxmodel::transform::transform_point(*op, [0.0, 0.0], p));
            bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[0]), bb[3].max(q[1])];
        }
        Some((items, [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]]))
    }

    /// Drawing list of the symbol around the insertion point (0, 0), for preview and shadow image.
    pub fn items(&mut self, id: &str) -> Option<(Vec<Item>, [f64; 4])> {
        let info = self.find(id)?;
        let sym = self.symbol(&info.path)?;
        let items = symbol_prims(&sym, [0.0, 0.0]).into_iter().map(|prim| Item { prim, obj: None }).collect();
        Some((items, sym.frame()))
    }
}
