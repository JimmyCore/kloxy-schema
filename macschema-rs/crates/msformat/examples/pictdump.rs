//! pictdump <project.ewf> <page> <outdir>: Bild-Objekte (Pict, Logo) eines Blatts und ihre eingebetteten Daten
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = msformat::project::Project::open(std::path::Path::new(&a[1])).unwrap();
    let n: i64 = a[2].parse().unwrap();
    let out = std::path::Path::new(&a[3]);
    let d = p.load_page(n).unwrap();
    for (i, o) in d.objects.iter().enumerate() {
        let k = o.raw_kind();
        if !(k.starts_with("Pict") || k.starts_with("Logo")) {
            continue;
        }
        println!("#{i} {k} rect={:?} ext={:?} sign={:?}", o.raw_nums("rect"), o.raw_int("ext"), o.raw_get("sign"));
        for l in o.rec.lines.iter() {
            println!("   {:?}", String::from_utf8_lossy(&l.text).chars().take(100).collect::<String>());
        }
        if let Some(e) = o.raw_int("ext").and_then(|x| d.ext(x)) {
            for (j, l) in e.lines.iter().enumerate() {
                let t = String::from_utf8_lossy(&l.text).chars().take(80).collect::<String>();
                match &l.payload {
                    Some(pl) => {
                        let f = out.join(format!("p{n}_o{i}_l{j}.bin"));
                        std::fs::write(&f, pl).unwrap();
                        println!("   ext {t:?} payload {} bytes -> {}", pl.len(), f.display());
                    }
                    None if j < 12 => println!("   ext {t:?}"),
                    None => {}
                }
            }
        }
    }
    // Logos im Projekt (EXTENSION)
    if let Some(s) = p.main.section("EXTENSION") {
        for (j, r) in s.records().enumerate() {
            println!("EXTENSION {j}: symbol={:?} lines={}", r.get_str("symbol"), r.lines.len());
            for (k, l) in r.lines.iter().enumerate().take(6) {
                println!("   {:?} payload={:?}", String::from_utf8_lossy(&l.text).chars().take(80).collect::<String>(), l.payload.as_ref().map(|p| p.len()));
                if let Some(pl) = &l.payload {
                    std::fs::write(out.join(format!("ext{j}_l{k}.bin")), pl).unwrap();
                }
            }
        }
    }
}
