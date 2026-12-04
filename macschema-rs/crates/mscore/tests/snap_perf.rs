//! Messung der Kosten einer Zeigerbewegung im Kern (`core_us`) auf einem Blatt mit etwa 3000 Objekten.
//! Läuft nur mit `cargo test --release -p mscore --test snap_perf -- --ignored --nocapture`.

use mscore::{exec, InputEv, Workspace};
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dir = std::env::temp_dir().join(format!("mscore-perf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Zufallszahlen ohne Zusatzpaket (xorshift).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn pct(v: &mut [u64], p: f64) -> u64 {
    v.sort_unstable();
    v[((v.len() - 1) as f64 * p) as usize]
}

#[test]
#[ignore]
fn core_cost_per_move_with_3000_objects() {
    let mut w = Workspace::open(&work_copy("move"));
    let page = 12;
    let n0 = w.session.as_ref().unwrap().doc(page).unwrap().objects.len();
    let st = msformat::session::default_line_style();
    let mut r = Rng(0x9E3779B97F4A7C15);
    let paper = w.session.as_ref().unwrap().doc(page).unwrap().header().paper;
    {
        let s = w.session.as_mut().unwrap();
        while s.doc(page).unwrap().objects.len() < 3000 {
            let a = [paper[0] + 40.0 + r.next() * (paper[2] - 80.0), paper[1] + 40.0 + r.next() * (paper[3] - 80.0)];
            let b = if r.next() < 0.5 { [a[0] + 10.0 * (1.0 + (r.next() * 8.0).floor()), a[1]] } else { [a[0], a[1] + 10.0 * (1.0 + (r.next() * 8.0).floor())] };
            s.add_wire(page, a, b, &st);
        }
    }
    w.touch(page);
    let n = w.session.as_ref().unwrap().doc(page).unwrap().objects.len();
    println!("Objekte: {n0} -> {n}");
    // Symbol-Werkzeug: ein dreipoliges Gerät (Motorschutzschalter) und ein einpoliges (Schliesser), auf einem Blatt mit 3000 Leitungen
    let place_ids: Vec<(String, String)> = ["motorschutzschalter", "schliesser"].iter().map(|q| (format!("tool.place {q}"), w.book.search(q, false, 3).first().expect("Symbol").id.clone())).collect();
    let mut tools: Vec<String> = ["tool.line", "tool.point", "tool.select"].iter().map(|s| s.to_string()).collect();
    tools.extend(place_ids.iter().map(|p| p.0.clone()));
    for tool in tools.iter().map(|s| s.as_str()) {
        if let Some((_, id)) = place_ids.iter().find(|p| p.0 == tool) {
            assert!(mscore::exec_arg(&mut w, "tool.place", Some(id)).ok);
        } else {
            assert!(exec(&mut w, tool).ok);
        }
        let mut us = Vec::new();
        let mut wall = Vec::new();
        for k in 0..400 {
            let x = paper[0] + 40.0 + r.next() * (paper[2] - 80.0);
            let y = paper[1] + 40.0 + r.next() * (paper[3] - 80.0);
            if tool == "tool.line" && k == 0 {
                w.input(ev("down", page, x, y));
            }
            let t = std::time::Instant::now();
            let out = w.input(ev("move", page, x, y));
            wall.push(t.elapsed().as_micros() as u64);
            us.push(out.core_us);
        }
        println!(
            "{tool}: core_us p50 {} p95 {} max {} | Wanduhr p50 {} p95 {}",
            pct(&mut us.clone(), 0.5),
            pct(&mut us.clone(), 0.95),
            us.iter().max().unwrap(),
            pct(&mut wall.clone(), 0.5),
            pct(&mut wall, 0.95)
        );
        // Auswahl: Hover auf Leitungen (Mitten der Leitungsstücke): Treffer, Marken der Enden, Auskunft
        if tool == "tool.select" {
            let mids: Vec<(f64, f64)> = w
                .session
                .as_ref()
                .unwrap()
                .doc(page)
                .unwrap()
                .objects
                .iter()
                .filter(|o| o.raw_kind() == "Line")
                .filter_map(|o| o.raw_nums("line"))
                .map(|v| ((v[0] + v[2]) / 2.0, (v[1] + v[3]) / 2.0))
                .collect();
            let mut h = Vec::new();
            let mut hits = 0;
            for k in 0..400 {
                let (x, y) = mids[(r.next() * mids.len() as f64) as usize % mids.len()];
                // nach jedem 20. Stück ändert sich der Stand: die Leitungsgeometrie wird neu gebaut (erste Bewegung danach)
                if k % 20 == 0 {
                    w.touch(page);
                }
                let out = w.input(ev("move", page, x, y));
                hits += (!out.hover.is_empty()) as usize;
                h.push(out.core_us);
            }
            println!("{tool} Hover auf Leitungen ({hits} Treffer): core_us p50 {} p95 {} max {}", pct(&mut h.clone(), 0.5), pct(&mut h.clone(), 0.95), h.iter().max().unwrap());
        }
        // Symbol-Werkzeug: „dwell“ (der Zeiger ruht) rechnet zusätzlich die Verbindungsvorschläge, einmal je Ruhe
        if tool.starts_with("tool.place") {
            let mut d = Vec::new();
            for _ in 0..40 {
                let x = paper[0] + 40.0 + r.next() * (paper[2] - 80.0);
                let y = paper[1] + 40.0 + r.next() * (paper[3] - 80.0);
                let out = w.input(ev("dwell", page, x, y));
                d.push(out.core_us);
            }
            println!("{tool} dwell (Verbindungsvorschläge): core_us p50 {} p95 {} max {}", pct(&mut d.clone(), 0.5), pct(&mut d.clone(), 0.95), d.iter().max().unwrap());
        }
    }
}
