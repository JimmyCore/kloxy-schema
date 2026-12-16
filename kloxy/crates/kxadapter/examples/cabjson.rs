//! Gibt die Schrank-Ansichten eines Projekts als JSON aus: Gehäuse, Schienen, Geräte (Lage im Bild) und
//! die Masse ihrer Artikeltypen (TYPES wid/hig/dep in mm). Grundlage für eine 3D-Vorschau.
//! `cargo run -p kxadapter --example cabjson -- <Schema.ewf> <Symbols.ewl> > schrank.json`
use kxewf::library::SymbolFile;
use kxmodel::library::Library;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let lib = Library::open(std::path::Path::new(&a[2]));
    s.symbol_lookup = Some(std::sync::Arc::new(move |id: &str| lib.find(id).and_then(|p| SymbolFile::load(&p).ok())));
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for n in &pages {
        let _ = s.ensure_loaded(*n);
    }
    let p = s.project().unwrap();
    // Artikeltyp je Sym: Name und Masse
    type TypeRow = (String, Option<f64>, Option<f64>, Option<f64>);
    let types: Vec<TypeRow> = p
        .main
        .section("TYPES")
        .map(|sec| {
            sec.records()
                .map(|r| {
                    (
                        r.get_str("typ").unwrap_or_default().trim().to_string(),
                        r.get_str("wid").and_then(|v| v.trim().parse().ok()),
                        r.get_str("hig").and_then(|v| v.trim().parse().ok()),
                        r.get_str("dep").and_then(|v| v.trim().parse().ok()),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let devices = s.devices();
    let mut out = Vec::new();
    for n in &pages {
        for g in s.cabinet_geometry(*n) {
            let devs: Vec<serde_json::Value> = g
                .devices
                .iter()
                .map(|d| {
                    let info = devices.placement(d.sym);
                    let typ = info.map(|i| i.article.clone()).unwrap_or_default();
                    let name = info.map(|i| i.name.clone()).unwrap_or_default();
                    let t = types.iter().find(|t| t.0 == typ);
                    serde_json::json!({
                        "sym": d.sym, "master": d.master, "tag": d.tag, "rail": d.rail, "rect": d.rect,
                        "typ": typ, "name": name,
                        "w": t.and_then(|t| t.1), "h": t.and_then(|t| t.2), "d": t.and_then(|t| t.3),
                    })
                })
                .collect();
            // Hauptgeräte mit Massen im Artikeltyp, die in keinem Schrankbild stehen
            let placed: std::collections::HashSet<kxmodel::PlacementId> = g.devices.iter().flat_map(|d| [d.sym, d.master]).collect();
            let missing: Vec<serde_json::Value> = p
                .symbols()
                .filter(|r| r.get_str("kind").map(|k| k.trim().starts_with('M') && !k.contains("Kle") && !k.contains("Kab")).unwrap_or(false))
                .filter(|r| !placed.contains(&kxewf::devices::placement_id(kxewf::project::rec_index(r))))
                .filter_map(|r| {
                    let typ = r.get_str("typ").unwrap_or_default().trim().to_string();
                    let t = types.iter().find(|t| t.0 == typ && t.1.is_some())?;
                    let ken = r.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).and_then(|k| k.get_str("txt")).unwrap_or_default();
                    Some(serde_json::json!({ "tag": ken.trim(), "name": r.get_str("name").unwrap_or_default().trim(), "typ": typ, "w": t.1, "h": t.2, "d": t.3, "kind": r.get_str("kind").unwrap_or_default().trim() }))
                })
                .collect();
            out.push(serde_json::json!({ "page": n, "ort": g.ort, "bounds": g.bounds, "rails": g.rails, "devices": devs, "missing": missing }));
        }
    }
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
