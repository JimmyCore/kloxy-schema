//! The command `cat.edit`: reads its parameters and calls the functions of the other files.

use super::access::dir_or_default;
use super::export::export_csv;
use super::list::list;
use super::product::{delete_product, input_of, save_product, set_status, status_of, ProductInput};
use super::{import_apply, import_preview, ImportRequest};
use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out_plain as out;
use crate::workspace::Workspace;
use kxcatalog::import;
use kxcatalog::repository::Articles;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `daten=power_kw:0,25|voltage_v:400` → pairs
fn parse_data(s: &str) -> BTreeMap<String, String> {
    s.split('|').filter_map(|p| p.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, _)| !k.is_empty()).collect()
}

fn number(s: &str) -> Result<Option<f64>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    import::parse_number(s).map(Some).ok_or_else(|| format!("„{s}“ ist keine Zahl."))
}

/// A product from the parameters of a command: for `aendern` based on the existing one, otherwise empty.
fn input_from_args(args: &[(String, String)], base: ProductInput) -> Result<ProductInput, String> {
    let mut i = base;
    let text = |keys: &[&str], into: &mut String| {
        if let Some(v) = get(args, keys) {
            *into = v.to_string();
        }
    };
    text(&["hersteller", "maker"], &mut i.maker);
    text(&["typ", "type"], &mut i.typ);
    text(&["aggregat", "aggregattyp", "aks"], &mut i.aggregate_type);
    text(&["artikelnr", "artikel", "artikelnummer"], &mut i.article_no);
    text(&["lieferant", "supplier"], &mut i.supplier);
    text(&["etim"], &mut i.etim);
    text(&["datenblatt", "datasheet"], &mut i.datasheet);
    text(&["signal"], &mut i.signal);
    text(&["speisung", "supply"], &mut i.supply);
    text(&["bereich", "range"], &mut i.range);
    text(&["symbol"], &mut i.symbol);
    text(&["klemmen", "anschluesse", "terminals"], &mut i.terminals);
    if let Some(v) = get(args, &["preis", "price"]) {
        i.price = number(v)?;
    }
    if let Some(v) = get(args, &["va"]) {
        i.va = number(v)?;
    }
    if let Some(v) = get(args, &["daten", "data"]) {
        i.data.extend(parse_data(v));
    }
    if let Some(v) = get(args, &["status"]) {
        i.status = Some(status_of(v).ok_or_else(|| format!("Status „{v}“ unbekannt (entwurf, freigegeben, abgekuendigt)."))?);
    }
    Ok(i)
}

fn request_from_args(args: &[(String, String)]) -> Result<ImportRequest, String> {
    let file = get(args, &["datei", "file"]).unwrap_or("").to_string();
    if file.is_empty() {
        return Err("Keine Datei angegeben (datei=<Pfad>).".into());
    }
    let mut r = ImportRequest { file, apply_map: true, ..Default::default() };
    if let Some(v) = get(args, &["blatt", "sheet"]) {
        r.sheet = v.parse::<usize>().map(|n| n.saturating_sub(1)).map_err(|_| format!("Blatt „{v}“: Zahl erwartet (1 = erstes Blatt)."))?;
    }
    if let Some(v) = get(args, &["kopfzeile", "header"]) {
        r.header = Some(v.parse::<usize>().map(|n| n.saturating_sub(1)).map_err(|_| format!("Kopfzeile „{v}“: Zeilennummer erwartet."))?);
    }
    if let Some(v) = get(args, &["aggregat", "code"]) {
        r.default_code = v.to_string();
    }
    if let Some(v) = get(args, &["typ", "typid", "aggregattyp"]) {
        r.type_id = v.to_string();
    }
    r.release = get(args, &["freigeben", "release"]).map(yes).unwrap_or(false);
    if let Some(v) = get(args, &["zuordnung", "etimzuordnung"]) {
        r.apply_map = yes(v);
    }
    Ok(r)
}

/// `cat.edit` (maintain catalog). `arg`: `katalog=<folder>` (else the company catalog) and
/// `aktion=` …
/// * `liste` (default): `suche=<words>`, `typ=<type id>`, `abgekuendigt=ja`
/// * `anlegen` / `aendern`: `hersteller`, `typ`, `aggregat` (id or AKS code), `artikelnr`, `lieferant`, `preis`,
///   `etim`, `datenblatt`, `daten=key:value|key:value`, `signal`, `speisung`, `va`, `bereich`, `symbol`,
///   `klemmen=1:+24 V,2:GND`, `status`; `aendern` needs `id=<product id>`
/// * `status`: `id`, `status=entwurf|freigegeben|abgekuendigt`, `nachfolger`, `art=typ` for aggregate types
/// * `loeschen`: `id` (deprecates); `endgueltig=ja` removes a draft completely
/// * `import`: `datei` (Excel, CSV or BMEcat), `blatt`, `kopfzeile`, `aggregat=<AKS code>` (tables), `typ=<type id>`
///   (BMEcat), `freigeben=ja`, `zuordnung=ja|nein`; without `anwenden=ja` only the preview as a message
/// * `export`: `datei=<CSV>`, `suche`, `typ`
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let dir = get(&args, &["katalog", "dir", "ordner"]).map(str::trim).filter(|k| !k.is_empty()).map(PathBuf::from);
    let act = get(&args, &["aktion", "action"]).unwrap_or("liste").to_lowercase();
    // calls by the AI: catalog folder and files (import, export) only in the allowed folders
    if crate::docs::projdata::ai_origin() {
        for (k, p) in &args {
            if ["katalog", "dir", "ordner", "datei", "file"].contains(&k.as_str()) && !p.trim().is_empty() {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(p.trim())) {
                    return out(w, false, e);
                }
            }
        }
    }
    let id = get(&args, &["id", "kennung"]).unwrap_or("").trim().to_string();
    let r: Result<String, String> = (|| match act.as_str() {
        "liste" | "suche" => {
            let q = get(&args, &["suche", "q", "filter"]).unwrap_or("");
            let l = list(dir.as_deref(), q, get(&args, &["typ", "typid"]), get(&args, &["abgekuendigt"]).map(yes).unwrap_or(false));
            let names: Vec<String> = l.products.iter().take(6).map(|p| format!("{} {}", p.maker, p.typ)).collect();
            let more = if l.products.len() > 6 { format!(" … und {} weitere", l.products.len() - 6) } else { String::new() };
            Ok(format!(
                "Katalog {}: {} Aggregattypen, {} von {} Produkten{}{}.",
                l.dir,
                l.types.len(),
                l.products.len(),
                l.total_products,
                if names.is_empty() { String::new() } else { format!(": {}", names.join("; ")) },
                more
            ))
        }
        "anlegen" => {
            let input = input_from_args(&args, ProductInput::default())?;
            let s = save_product(dir.as_deref(), &ProductInput { id: String::new(), version: None, ..input })?;
            Ok(format!("Produkt {} angelegt (Stand {}){}.", s.id, s.version, warn_text(&s.warnings)))
        }
        "aendern" => {
            if id.is_empty() {
                return Err("Welches Produkt? (id=<Kennung>)".into());
            }
            let cat = kxcatalog::store::company(&dir_or_default(dir.as_deref()));
            let base = cat.product(&id).map(input_of).ok_or_else(|| format!("Produkt „{id}“ gibt es nicht."))?;
            let s = save_product(dir.as_deref(), &input_from_args(&args, base)?)?;
            Ok(format!("Produkt {} geändert (Stand {}){}.", s.id, s.version, warn_text(&s.warnings)))
        }
        "status" => {
            let s = get(&args, &["status"]).and_then(status_of).ok_or("Status fehlt oder unbekannt (entwurf, freigegeben, abgekuendigt).")?;
            let kind = if get(&args, &["art", "kind"]).map(|a| a.eq_ignore_ascii_case("typ")).unwrap_or(false) { "typ" } else { "produkt" };
            let v = set_status(dir.as_deref(), kind, &id, s, get(&args, &["nachfolger", "successor"]))?;
            Ok(format!("{id}: {} (Stand {v}).", s.label()))
        }
        "loeschen" | "löschen" => delete_product(dir.as_deref(), &id, get(&args, &["endgueltig", "endgültig"]).map(yes).unwrap_or(false), get(&args, &["nachfolger", "successor"])),
        "import" => {
            let req = request_from_args(&args)?;
            if get(&args, &["anwenden", "apply"]).map(yes).unwrap_or(false) {
                import_apply(dir.as_deref(), &req).map(|d| d.message)
            } else {
                let p = import_preview(dir.as_deref(), &req)?;
                Ok(format!("{}: {} neu, {} geändert, {} unverändert, {} übersprungen. Mit anwenden=ja speichern.", p.file, p.counts.new, p.counts.changed, p.counts.unchanged, p.counts.skipped))
            }
        }
        "export" => {
            let file = get(&args, &["datei", "file"]).ok_or("Keine Datei angegeben (datei=<Pfad.csv>).")?;
            let n = export_csv(dir.as_deref(), Path::new(file), get(&args, &["suche", "q"]).unwrap_or(""), get(&args, &["typ", "typid"]), get(&args, &["abgekuendigt"]).map(yes).unwrap_or(false))?;
            Ok(format!("{n} Produkte nach {file} geschrieben."))
        }
        o => Err(format!("Unbekannte Aktion „{o}“ (liste, anlegen, aendern, status, loeschen, import, export).")),
    })();
    match r {
        Ok(m) => out(w, true, m),
        Err(e) => out(w, false, e),
    }
}

fn warn_text(w: &[String]) -> String {
    if w.is_empty() {
        String::new()
    } else {
        format!(". Hinweis: {}", w.join("; "))
    }
}
