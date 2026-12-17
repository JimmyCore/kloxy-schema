//! Listet die Geräte einer Seite (Art, Kennzeichen, Einfügepunkt, Symbol-Id) von oben nach unten.
//! `cargo run -p kxadapter --example pageprobe -- <Schema.ewf> <Blatt>`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let n: i64 = a[2].parse().unwrap();
    s.ensure_loaded(n).unwrap();
    let devices = s.devices();
    let doc = s.doc(n).unwrap();
    let (m, x) = kxewf::model::read(doc);
    let h = &m.header;
    println!("Blatt {n}: Papier {:?} Rahmen {:?} Nullpunkt {:?}", h.paper, h.frame, h.zero);
    let mut rows: Vec<_> = m
        .devices
        .iter()
        .map(|d| {
            let e = x.device(d.id).cloned().unwrap_or_default();
            (d.at[1], d.at[0], e.code.raw, d.tag(), kxsdk::api::symbols::style::shown_in(&devices)(d).unwrap_or_default(), e.bound)
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    for (y, x, kind, tag, id, b) in rows {
        println!("y={y:>6.1} x={x:>6.1} {kind:<9} {tag:<8} {id:<8} bound {b:?}");
    }
}
