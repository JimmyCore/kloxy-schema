//! Prints the starting content as a Markdown table (for the technical review):
//! `cargo run -p mscatalog --example seedtable`
use mscatalog::seed::default_types;

fn main() {
    println!("| Code | Aggregat | Parameter | Datenpunkte (Pflicht fett, Bedingung in Klammern) |");
    println!("|---|---|---|---|");
    for t in default_types() {
        let params: Vec<String> = t.params.iter().filter(|p| !p.choices.is_empty() && p.key != "voltage_v").map(|p| format!("{}: {}", p.label, p.choices.join(" / "))).collect();
        let mut pts = Vec::new();
        // numbered over all variants: show each point with its letter, number only within the unconditional ones
        for d in &t.datapoints {
            let txt = format!("{} {} ({})", d.function.letter(), d.text, d.channel.code());
            let txt = if d.required { format!("**{txt}**") } else { txt };
            pts.push(match &d.when {
                Some(c) => format!("{txt} [{}={}]", c.param, c.equals.join("/")),
                None => txt,
            });
        }
        println!("| {} | {} | {} | {} |", t.code, t.name, if params.is_empty() { "–".into() } else { params.join("; ") }, pts.join("<br>"));
    }
}
