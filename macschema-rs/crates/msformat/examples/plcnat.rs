//! plcnat <project.ewf>: SPS in EWF eigener Darstellung (Karten, Kanäle, Boxen, Geräte)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let n = s.native_plc();
    for c in &n.cards {
        let boxed = c.channels.iter().filter(|x| x.boxed.is_some()).count();
        println!("{} {} {} /{} {} Kanäle, {} mit Box", c.tag, c.typ, c.name, c.lage, c.channels.len(), boxed);
        for ch in c.channels.iter().take(2) {
            println!("   {:2} {} {} | {} | {} | Kl {:?} | Box {:?}", ch.index, ch.address, ch.dp, ch.plant, ch.text, ch.terminals, ch.boxed.as_ref().map(|b| (&b.lage, &b.name)));
        }
    }
    for d in &n.devices {
        if d.typ.starts_with("PCD") {
            println!("Gerät {} {} {} /{}", d.kind, d.tag, d.typ, d.lage);
        }
    }
    println!("{} Karten, {} Boxen ohne Zeile", n.cards.len(), n.loose.len());
}
