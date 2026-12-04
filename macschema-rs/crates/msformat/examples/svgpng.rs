//! svg -> png (debug helper)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let svg = std::fs::read_to_string(&a[1]).unwrap();
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&svg, &opt).unwrap();
    let s = tree.size().to_int_size();
    let mut pm = resvg::tiny_skia::Pixmap::new(s.width(), s.height()).unwrap();
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
    pm.save_png(&a[2]).unwrap();
}
