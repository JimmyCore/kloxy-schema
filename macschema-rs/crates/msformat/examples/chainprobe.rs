//! Probe: Symbole eines Blatts mit Lage, Art, Kennzeichen, Hauptsymbol und Texten (Kette Gerät, Klemmen, Kabel, SPS).
//! `cargo run -p msformat --example chainprobe -- <project.ewf (a copy!)> <page> [x_min x_max]`

use msformat::session::Session;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let page: i64 = a[2].parse().unwrap();
    let xmin: f64 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(f64::MIN);
    let xmax: f64 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(f64::MAX);
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    s.ensure_loaded(page).unwrap();
    let doc = s.doc(page).unwrap().clone();
    let p = s.project().unwrap();
    let mut rows = Vec::new();
    for o in doc.objects.iter().filter(|o| o.raw_kind() == "Symb") {
        let Some(sym) = o.raw_int("sym").filter(|x| *x > 0) else { continue };
        let Some(r) = p.sym(sym) else { continue };
        let pt = o.raw_nums("pt").unwrap_or_default();
        if pt.is_empty() || pt[0] < xmin || pt[0] > xmax {
            continue;
        }
        let g = |k: &str| r.get_str(k).map(|v| v.trim().to_string()).unwrap_or_default();
        let tag = r.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).and_then(|k| k.get_str("txt")).unwrap_or_default();
        let master = msformat::session::xref::master_of(r);
        let ans: Vec<String> = r.lines.iter().filter(|l| l.key() == b"ans").map(|l| l.value_str().trim().to_string()).collect();
        let fields: Vec<String> = doc
            .objects
            .iter()
            .filter(|x| x.raw_int("sym") == Some(sym) && x.raw_kind() != "Symb" && x.raw_kind() != "sAns")
            .filter_map(|x| x.text().map(|t| format!("{}={}", x.raw_kind(), t.trim())))
            .collect();
        rows.push((
            -(pt[1] as i64),
            pt[0] as i64,
            format!(
                "({:>4},{:>4}) {:<10} sym {:<5} {:<8} m={:<6} name='{}' txt='{}' tx1='{}' tx2='{}' tx3='{}' typ='{}' ans={:?} {:?}",
                pt[0],
                pt[1],
                g("kind"),
                sym,
                tag.trim(),
                master.map(|m| m.to_string()).unwrap_or_default(),
                g("name"),
                g("txt"),
                g("tx1"),
                g("tx2"),
                g("tx3"),
                g("typ"),
                ans,
                fields
            ),
        ));
    }
    rows.sort();
    for r in rows {
        println!("{}", r.2);
    }
    // Leitungen (Anzahl) und Kopf
    let lines = doc.objects.iter().filter(|o| o.raw_kind() == "Line").count();
    println!("Leitungen: {lines}");
}
