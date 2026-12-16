//! The command `sym.edit`.

use super::*;

/// `name:x:y,name:x:y` → pins
pub(super) fn parse_pins(s: &str) -> Result<Vec<PinInput>, String> {
    s.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            let v: Vec<&str> = p.split(':').collect();
            let num = |i: usize| {
                v.get(i)
                    .map(|t| t.trim().replace(',', "."))
                    .filter(|t| !t.is_empty())
                    .map(|t| crate::base::num::parse_f64(&t).ok_or_else(|| format!("Anschluss „{p}“: „{t}“ ist keine endliche Zahl.")))
                    .unwrap_or(Ok(0.0))
            };
            Ok(PinInput { name: v[0].trim().to_string(), x: num(1)?, y: num(2)?, src: None })
        })
        .collect()
}

/// `sym.edit` (symbol editor). `arg`: `aktion=` …
/// * `liste` (default): `suche=<words>`, `bibliothek=<Ordner.ewl>`
/// * `speichern`: the selection (device or shapes) as a new symbol; `name`, `gruppe` (code, default `E`), `gruppenname`,
///   `art` (key of the kinds table: `geraet`, `klemme.erste`, `grafik` …) with `buchstabe` (code letter of a device), `anschluesse=name:x:y,name:x:y`, `quelle=<id>` (instead of the selection), `anker=oben|mitte`,
///   `felder=ja` (add text fields), `bibliothek`
/// * `aendern`: `id`, plus what changes: `name`, `gruppe`, `art`, `anschluesse`
/// * `loeschen`: `id`, `trotzdem=ja` (even if the schematic uses it)
/// * `kopieren`: `id`, copy into the company library (electrical or principle, `bibliothek` overrides)
/// * `ersetzen`: `id` (new symbol), `alt` (symbol of the devices, default = `id`): switch all devices in the project
/// * `speichern` also takes `vorlage=<kind>` (`geraet`, `hauptelement`, `schliesser` …) and `artikelgruppe`
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let act = get(&args, &["aktion", "action"]).unwrap_or("liste").to_lowercase();
    let lib = get(&args, &["bibliothek", "library"]).unwrap_or("").to_string();
    let text = |keys: &[&str]| get(&args, keys).map(str::to_string);
    let r: Result<String, String> = (|| {
        guard_library(w, &lib)?;
        match act.as_str() {
            "liste" | "suche" => {
                let o = overview(w, Some(&lib).filter(|l| !l.is_empty()).map(String::as_str), get(&args, &["suche", "q"]).unwrap_or(""), true);
                let names: Vec<String> = o.symbols.iter().take(6).map(|s| format!("{} {}", s.id, s.name)).collect();
                Ok(format!(
                    "Bibliothek {}: {} Symbole{}{}. {}",
                    o.library,
                    o.total,
                    if names.is_empty() { String::new() } else { format!(": {}", names.join("; ")) },
                    if o.total > 6 { " …" } else { "" },
                    o.selection.text
                ))
            }
            "speichern" | "neu" => {
                let pins = text(&["anschluesse", "pins"]).map(|p| parse_pins(&p)).transpose()?;
                let input = SaveInput {
                    name: text(&["name"]).unwrap_or_default(),
                    group: text(&["gruppe", "group"]).unwrap_or_default(),
                    group_name: text(&["gruppenname"]).unwrap_or_default(),
                    kind: text(&["art", "kind"]).map(|k| SymbolKind::named(&k, &text(&["buchstabe", "letter"]).unwrap_or_default())).transpose()?,
                    pins,
                    source: text(&["quelle", "source"]).unwrap_or_default(),
                    anchor: text(&["anker", "anchor"]).unwrap_or_default(),
                    fields: get(&args, &["felder", "fields"]).map(yes).unwrap_or(false),
                    library: lib.clone(),
                    draw: None,
                    template: text(&["vorlage", "template"]).unwrap_or_default(),
                    typ: text(&["artikelgruppe", "typ"]),
                    field_boxes: None,
                };
                save_selection(w, &input).map(|s| s.message)
            }
            "aendern" => {
                let pins = text(&["anschluesse", "pins"]).map(|p| parse_pins(&p)).transpose()?;
                let input = EditInput {
                    id: text(&["id", "kennung"]).unwrap_or_default(),
                    name: text(&["name"]),
                    group: text(&["gruppe", "group"]),
                    group_name: text(&["gruppenname"]).unwrap_or_default(),
                    kind: text(&["art", "kind"]).map(|k| SymbolKind::named(&k, &text(&["buchstabe", "letter"]).unwrap_or_default())).transpose()?,
                    pins,
                    library: lib.clone(),
                    draw: None,
                    typ: text(&["artikelgruppe", "typ"]),
                    field_boxes: None,
                };
                edit_symbol(w, &input).map(|s| s.message)
            }
            "ersetzen" => {
                let new = get(&args, &["id", "kennung", "neu"]).unwrap_or("");
                replace_in_project(w, get(&args, &["alt", "old"]).unwrap_or(new), new)
            }
            "kopieren" => copy_symbol(w, get(&args, &["id", "kennung"]).unwrap_or(""), Some(&lib).filter(|l| !l.is_empty()).map(String::as_str)).map(|s| s.message),
            "loeschen" | "löschen" => delete_symbol(w, get(&args, &["id", "kennung"]).unwrap_or(""), &lib, get(&args, &["trotzdem", "force"]).map(yes).unwrap_or(false)),
            o => Err(format!("Unbekannte Aktion „{o}“ (liste, speichern, aendern, kopieren, ersetzen, loeschen).")),
        }
    })();
    match r {
        Ok(m) => out(w, true, m),
        Err(e) => out(w, false, e),
    }
}
