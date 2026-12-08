//! Imports a product list (CSV / tab file from Excel) into the catalog.
//!
//! `cargo run -p kxcatalog --example importcsv -- <catalog folder> <file> [--code PU] [--apply]`
//!
//! Without `--apply` it only shows what would happen. `--code` serves rows without an "Aggregat" column.
use kxcatalog::import::*;
use kxcatalog::{Author, Catalog};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(dir), Some(file)) = (args.first(), args.get(1)) else {
        eprintln!("usage: importcsv <catalog folder> <file> [--code PU] [--apply]");
        std::process::exit(2);
    };
    let code = args.iter().position(|a| a == "--code").and_then(|i| args.get(i + 1)).cloned();
    let apply_it = args.iter().any(|a| a == "--apply");
    let bytes = std::fs::read(file).unwrap_or_else(|e| {
        eprintln!("{file}: {e}");
        std::process::exit(1);
    });
    let table = parse_table(&decode_text(&bytes));
    let mapping = auto_mapping(&table.headers);
    println!("{} Zeilen, Spalten erkannt:", table.rows.len());
    for (i, h) in table.headers.iter().enumerate() {
        match mapping.fields.get(&i) {
            Some(f) => println!("  {:>2}  {:<24} → {:?}", i + 1, h, f),
            None => println!("  {:>2}  {:<24}   (technische Daten, falls Parameter des Typs)", i + 1, h),
        }
    }
    let mut cat = Catalog::open(std::path::Path::new(dir));
    let p = plan(&cat, &table, &ImportOptions { mapping, default_code: code, ..Default::default() });
    let (n, c, u, s) = p.counts();
    println!("\nneu {n} · geändert {c} · unverändert {u} · übersprungen {s}");
    for o in p.outcomes.iter().filter(|o| !matches!(o, RowOutcome::Unchanged { .. })).take(40) {
        match o {
            RowOutcome::New { row, product } => println!("  Zeile {row}: NEU       {} ({} {})", product.meta.id, product.maker, product.typ),
            RowOutcome::Changed { row, product, fields } => println!("  Zeile {row}: GEÄNDERT  {} [{}]", product.meta.id, fields.join(", ")),
            RowOutcome::Skipped { row, reason } => println!("  Zeile {row}: ÜBERSPRUNGEN  {reason}"),
            RowOutcome::Unchanged { .. } => {}
        }
    }
    if !apply_it {
        println!("\nNichts geschrieben. Mit --apply speichern.");
        return;
    }
    let who = Author(std::env::var("USERNAME").unwrap_or_else(|_| "importcsv".into()));
    let name = std::path::Path::new(file).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let done = apply(&mut cat, &p, &who, &name);
    println!("\ngespeichert: {} neu, {} aktualisiert", done.added, done.updated);
    for (id, why) in &done.failed {
        println!("  FEHLER {id}: {why}");
    }
}
