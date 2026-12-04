//! Renders a page to SVG and PNG: render <page.ewd> <out-prefix> [main.ewm for logos]
use msformat::doc::Doc;
use msformat::raw::RawFile;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = Doc::load(std::path::Path::new(&a[1])).unwrap();
    let logos: Vec<msformat::raw::Record> = a
        .get(3)
        .map(|p| {
            let m = RawFile::parse(&std::fs::read(p).unwrap()).unwrap();
            m.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default()
        })
        .unwrap_or_default();
    let project = a.get(3).and_then(|m| std::path::Path::new(m).parent().map(|d| d.to_path_buf())).and_then(|d| msformat::project::Project::open(&d).ok());
    let arts = a.get(4).map(|d| msformat::library::load_articles(std::path::Path::new(d))).unwrap_or_default();
    // optional 5th argument: library folder (cabinet pictures)
    let libs: Vec<msformat::library::Library> = a
        .get(5)
        .map(|d| {
            std::fs::read_dir(d)
                .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "ewl").unwrap_or(false)).map(|p| msformat::library::Library::open(&p)).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let lookup = move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|p| msformat::library::SymbolFile::load(&p).ok());
    let svg = match &project {
        Some(p) => msformat::svg::to_svg_with(&doc, &logos, &msformat::lists::ProjectLists::new(p, &arts).with_symbols(&lookup)),
        None => msformat::svg::to_svg(&doc, &logos),
    };
    std::fs::write(format!("{}.svg", a[2]), &svg).unwrap();
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&svg, &opt).unwrap();
    let size = tree.size().to_int_size();
    let scale = 1.0;
    let mut pm = resvg::tiny_skia::Pixmap::new((size.width() as f32 * scale) as u32, (size.height() as f32 * scale) as u32).unwrap();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    pm.save_png(format!("{}.png", a[2])).unwrap();
}
