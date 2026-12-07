//! Treffer je Blatt (Etappe E2.5c): wie lange Zeichenliste, Modell und Trefferraster nach einer Änderung neu brauchen,
//! und ob der Treffer über das Raster dasselbe findet wie die Suche über alle Grundelemente, und wie schnell.
//! `cargo run --release -p mscore --example trefferprobe -- <Schema.ewf>`
use mscore::geometry::{hit, hit_near, item_grid};
use std::time::{Duration, Instant};

/// Kleiner Zufall ohne Abhängigkeit (xorshift), fest gesät: jeder Lauf prüft dieselben Punkte.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = mscore::Workspace::open(std::path::Path::new(&a[1]));
    let pages: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    let (mut t_items, mut t_model, mut t_grid, mut t_lin, mut t_near) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let (mut worst, mut prims, mut probes, mut found, mut differ) = ((Duration::ZERO, 0i64, 0usize), 0usize, 0usize, 0usize, 0usize);
    let mut r = Rng(0x2545F4914F6CDD1D);
    for page in &pages {
        if w.session.as_mut().unwrap().ensure_loaded(*page).is_err() {
            continue;
        }
        let t = Instant::now();
        let items = w.page_items(*page);
        let d_items = t.elapsed();
        let doc = w.session.as_ref().unwrap().doc(*page).unwrap();
        let t = Instant::now();
        std::hint::black_box(msformat::model::sheet(doc));
        let d_model = t.elapsed();
        let t = Instant::now();
        let grid = item_grid(&items);
        let d_grid = t.elapsed();
        t_items += d_items;
        t_model += d_model;
        t_grid += d_grid;
        prims += items.len();
        if d_items + d_model + d_grid > worst.0 {
            worst = (d_items + d_model + d_grid, *page, items.len());
        }
        // Zeiger: zur Hälfte frei auf dem Blatt, zur Hälfte dicht an Grundelementen mit Objekt
        let paper = doc.header().paper;
        let near: Vec<[f64; 2]> = items.iter().filter(|it| it.obj.is_some()).map(|it| msproject::geom::prim_bbox(&it.prim)).filter(|b| b.iter().all(|v| v.is_finite())).map(|b| [b[0], b[1]]).collect();
        for k in 0..600 {
            let p = if k % 2 == 0 || near.is_empty() {
                [paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]]
            } else {
                let b = near[(r.next() * near.len() as f64) as usize % near.len()];
                [b[0] + (r.next() - 0.5) * 8.0, b[1] + (r.next() - 0.5) * 8.0]
            };
            let tol = 3.0;
            let t = Instant::now();
            let lin = hit(&items, p, tol, |_| true);
            t_lin += t.elapsed();
            let t = Instant::now();
            let fast = hit_near(&items, &grid, p, tol, |_| true);
            t_near += t.elapsed();
            probes += 1;
            found += usize::from(lin.is_some());
            differ += usize::from(lin != fast);
        }
    }
    let n = pages.len().max(1) as u32;
    println!("{} Blätter, {} Grundelemente", pages.len(), prims);
    println!("je Blatt neu bauen: Zeichenliste {:?}, Modell {:?}, Trefferraster {:?} (Mittel)", t_items / n, t_model / n, t_grid / n);
    println!("am längsten: Blatt {} ({} Grundelemente) {:?} für alle drei", worst.1, worst.2, worst.0);
    println!(
        "Treffer: {probes} Zeiger, {found} mit Treffer, {differ} verschieden; alle Grundelemente {:.1} µs, Raster {:.1} µs je Zeiger",
        t_lin.as_secs_f64() * 1e6 / probes.max(1) as f64,
        t_near.as_secs_f64() * 1e6 / probes.max(1) as f64
    );
}
