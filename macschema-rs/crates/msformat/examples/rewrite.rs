//! Reads a document and writes it back; prints the first difference.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let doc = msformat::doc::Doc::parse(&d).unwrap();
    let out = doc.to_bytes();
    match d.iter().zip(out.iter()).position(|(x, y)| x != y) {
        None if d.len() == out.len() => println!("identical"),
        p => {
            let i = p.unwrap_or(d.len().min(out.len()));
            let s = i.saturating_sub(200);
            println!("len {} vs {} at {}", d.len(), out.len(), i);
            println!("ORIG {:?}", String::from_utf8_lossy(&d[s..(i + 100).min(d.len())]));
            println!("NEW  {:?}", String::from_utf8_lossy(&out[s..(i + 100).min(out.len())]));
        }
    }
}
