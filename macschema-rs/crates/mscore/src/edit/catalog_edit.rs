//! Katalog pflegen (`cat.edit`): Liste der Typen und Produkte mit Suche, Produkt anlegen, ändern, Status ändern und
//! löschen, Import aus Excel/CSV (Spaltenzuordnung mit Vorschau) und aus BMEcat/ETIM, Export als CSV. Die Fachlogik
//! steht in `mscatalog` (`store`, `import`, `etim`, `check`, `search`); hier steht die Verdrahtung ohne Oberfläche
//! und die Strukturen für die Dialoge (alle `Serialize`/`Deserialize`).
//!
//! Der Katalogordner ist `<Firma>/Katalog` (`principle::catalog_dir`); jede Funktion nimmt einen anderen Ordner
//! entgegen (`dir`, im Befehl `katalog=<Ordner>`), die Tests schreiben nur in Temp-Ordner.
//!
//! Regeln des Katalogs bleiben: jeder Speichervorgang nennt den Stand, von dem er ausging (ein zwischenzeitlich
//! geänderter Eintrag wird abgelehnt), jede Änderung steht im Änderungsprotokoll. Es gibt kein Löschen im Sinne des
//! Katalogs (Projekte verweisen auf die Kennung): „Löschen“ meint hier Abkündigen; endgültig weg geht nur ein
//! Entwurf, ausdrücklich (`endgueltig=ja`), und auch das steht im Protokoll.
//!
//! Befehl `cat.edit`, Parameter `schlüssel=wert` getrennt durch `;` (Schlüssel siehe `command`). Ändert das Schema nicht.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out_plain as out;
use crate::plant::principle::catalog_dir;
use crate::workspace::Workspace;
use mscatalog::import;
use mscatalog::model::{valid_id, Connection, Meta, Product, Status};
use mscatalog::store::now_iso;
use mscatalog::{Author, Catalog, Entry, HitKind, SearchOptions, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Wer speichert (Name im Änderungsprotokoll).
pub fn author() -> Author {
    Author(std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "kloxy.ai".into()))
}

pub(crate) fn dir_or_default(dir: Option<&Path>) -> PathBuf {
    dir.filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(catalog_dir)
}

fn status_of(s: &str) -> Option<Status> {
    match s.trim().to_lowercase().as_str() {
        "entwurf" | "draft" => Some(Status::Draft),
        "freigegeben" | "freigabe" | "frei" | "released" => Some(Status::Released),
        "abgekuendigt" | "abgekündigt" | "abgekuendigen" | "deprecated" => Some(Status::Deprecated),
        _ => None,
    }
}

// ------------------------------------------------------------------ Liste

/// Ein Aggregattyp in der Liste (nur lesen; Typen werden hier freigegeben oder abgekündigt, nicht umgebaut).
#[derive(Serialize, Clone, Debug)]
pub struct TypeRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub status: Status,
    pub version: u32,
    /// Anzahl Produkte dieses Typs
    pub products: usize,
    /// Parameter des Typs (Schlüssel, Bezeichnung): die Felder „technische Daten“ eines Produkts
    pub params: Vec<mscatalog::ParamDef>,
}

/// Ein Produkt mit allen Feldern, die der Dialog zeigt und bearbeitet.
#[derive(Serialize, Clone, Debug)]
pub struct ProductRow {
    pub id: String,
    pub maker: String,
    pub typ: String,
    pub aggregate_type: String,
    /// `PU Pumpe`
    pub type_label: String,
    pub article_no: String,
    pub supplier: String,
    pub price: Option<f64>,
    pub etim: String,
    pub datasheet: String,
    pub status: Status,
    pub version: u32,
    pub data: BTreeMap<String, String>,
    pub signal: String,
    pub supply: String,
    pub va: Option<f64>,
    pub range: String,
    /// Schaltplan-Symbol des Artikels (`ETR016`)
    pub symbol: String,
    /// `1:+24 V, 2:GND`
    pub terminals: String,
    /// Anzahl ETIM-Merkmale aus Herstellerdaten
    pub features: usize,
    pub changed_at: String,
    pub changed_by: String,
}

fn product_row(cat: &Catalog, p: &Product) -> ProductRow {
    let c = p.connection.clone().unwrap_or_default();
    let type_label = cat.aggregate_type(&p.aggregate_type).map(|t| format!("{} {}", t.code, t.name)).unwrap_or_else(|| p.aggregate_type.clone());
    ProductRow {
        id: p.meta.id.clone(),
        maker: p.maker.clone(),
        typ: p.typ.clone(),
        aggregate_type: p.aggregate_type.clone(),
        type_label,
        article_no: p.article_no.clone(),
        supplier: p.supplier.clone(),
        price: p.price,
        etim: p.etim.clone(),
        datasheet: p.datasheet.clone(),
        status: p.meta.status,
        version: p.meta.version,
        data: p.data.clone(),
        signal: c.signal.clone(),
        supply: c.supply.clone(),
        va: c.va,
        range: c.range.clone(),
        symbol: c.symbol.clone(),
        terminals: c.terminals_text(),
        features: p.features.len(),
        changed_at: p.meta.changed_at.clone(),
        changed_by: p.meta.changed_by.clone(),
    }
}

/// Der Katalog für das Fenster „Katalog pflegen“.
#[derive(Serialize, Clone, Debug)]
pub struct CatalogList {
    pub dir: String,
    /// der Ordner ist da
    pub exists: bool,
    pub types: Vec<TypeRow>,
    pub products: Vec<ProductRow>,
    /// alle Produkte des Katalogs (ohne Suche und Filter)
    pub total_products: usize,
    /// Dateien, die sich nicht lesen liessen
    pub problems: Vec<String>,
}

/// Typen und Produkte, die auf `query` passen (Wörter in beliebiger Reihenfolge, Umlaute und Gross/Klein egal; leer =
/// alles). `type_id`: nur Produkte dieses Typs. Abgekündigte nur mit `include_deprecated`.
pub fn list(dir: Option<&Path>, query: &str, type_id: Option<&str>, include_deprecated: bool) -> CatalogList {
    let root = dir_or_default(dir);
    let cat = Catalog::open(&root);
    let hits = cat.search(query, &SearchOptions { include_deprecated, ..Default::default() });
    let mut types: Vec<TypeRow> = hits
        .iter()
        .filter(|h| h.kind == HitKind::Type)
        .filter_map(|h| cat.aggregate_type(&h.id))
        .map(|t| TypeRow {
            id: t.meta.id.clone(),
            code: t.code.clone(),
            name: t.name.clone(),
            status: t.meta.status,
            version: t.meta.version,
            products: cat.products.iter().filter(|p| p.aggregate_type == t.meta.id).count(),
            params: t.params.clone(),
        })
        .collect();
    types.sort_by(|a, b| (a.code.as_str(), a.id.as_str()).cmp(&(b.code.as_str(), b.id.as_str())));
    let mut products: Vec<ProductRow> = hits
        .iter()
        .filter(|h| h.kind == HitKind::Product)
        .filter_map(|h| cat.product(&h.id))
        .filter(|p| type_id.map(|t| t.is_empty() || p.aggregate_type == t).unwrap_or(true))
        .map(|p| product_row(&cat, p))
        .collect();
    if query.trim().is_empty() {
        products.sort_by(|a, b| (mscatalog::search::fold(&a.maker), mscatalog::search::fold(&a.typ)).cmp(&(mscatalog::search::fold(&b.maker), mscatalog::search::fold(&b.typ))));
    }
    CatalogList { dir: root.display().to_string(), exists: root.is_dir(), types, products, total_products: cat.products.len(), problems: cat.problems.clone() }
}

// ------------------------------------------------------------------ Produkt anlegen und ändern

/// Eingabe des Produkt-Dialogs. `id` leer = neues Produkt (die Kennung entsteht aus Hersteller und Typ); sonst ändert
/// das Speichern dieses Produkt, ausgehend vom Stand `version`.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ProductInput {
    pub id: String,
    pub version: Option<u32>,
    pub maker: String,
    pub typ: String,
    /// Kennung des Aggregattyps (oder dessen AKS-Code)
    pub aggregate_type: String,
    pub article_no: String,
    pub supplier: String,
    pub price: Option<f64>,
    pub etim: String,
    pub datasheet: String,
    pub data: BTreeMap<String, String>,
    pub signal: String,
    pub supply: String,
    pub va: Option<f64>,
    pub range: String,
    pub symbol: String,
    /// `1:+24 V, 2:GND`
    pub terminals: String,
    /// `None`: bei neuen Produkten Entwurf, sonst unverändert
    pub status: Option<Status>,
}

/// Ergebnis des Speicherns.
#[derive(Serialize, Clone, Debug)]
pub struct SaveOut {
    pub id: String,
    pub version: u32,
    pub created: bool,
    /// Hinweise der Prüfung (Warnungen blockieren nicht)
    pub warnings: Vec<String>,
}

/// Eingabefelder eines vorhandenen Produkts (Ausgangspunkt für Änderungen per Befehl).
pub fn input_of(p: &Product) -> ProductInput {
    let c = p.connection.clone().unwrap_or_default();
    ProductInput {
        id: p.meta.id.clone(),
        version: Some(p.meta.version),
        maker: p.maker.clone(),
        typ: p.typ.clone(),
        aggregate_type: p.aggregate_type.clone(),
        article_no: p.article_no.clone(),
        supplier: p.supplier.clone(),
        price: p.price,
        etim: p.etim.clone(),
        datasheet: p.datasheet.clone(),
        data: p.data.clone(),
        signal: c.signal,
        supply: c.supply,
        va: c.va,
        range: c.range,
        symbol: c.symbol,
        terminals: Connection { terminals: c.terminals, ..Default::default() }.terminals_text(),
        status: Some(p.meta.status),
    }
}

/// Speichert ein neues oder geändertes Produkt. Fehler der Prüfung und Konflikte (jemand war schneller) kommen als Text
/// zurück, gespeichert wird dann nichts.
pub fn save_product(dir: Option<&Path>, input: &ProductInput) -> Result<SaveOut, String> {
    let root = dir_or_default(dir);
    let mut cat = Catalog::open(&root);
    let (maker, typ) = (input.maker.trim().to_string(), input.typ.trim().to_string());
    if typ.is_empty() {
        return Err("Typ angeben.".into());
    }
    // Aggregattyp: Kennung, sonst AKS-Code; leer = Elektroartikel (Schütz, Klemme)
    let wanted = input.aggregate_type.trim();
    let type_id = match cat.aggregate_type(wanted) {
        Some(t) => t.meta.id.clone(),
        None if wanted.is_empty() => String::new(),
        None => cat.type_for_code(&wanted.to_uppercase()).map(|t| t.meta.id.clone()).ok_or_else(|| format!("Aggregattyp „{wanted}“ gibt es im Katalog nicht."))?,
    };
    let existing = if input.id.trim().is_empty() { None } else { cat.product(input.id.trim()).cloned() };
    if !input.id.trim().is_empty() && existing.is_none() && input.version.is_some() {
        return Err(format!("Produkt „{}“ gibt es nicht mehr. Bitte neu laden.", input.id.trim()));
    }
    let created = existing.is_none();
    let id = if created {
        if input.id.trim().is_empty() {
            import::product_id(&maker, &typ)
        } else {
            input.id.trim().to_string()
        }
    } else {
        input.id.trim().to_string()
    };
    if !valid_id(&id) || id == "prod.-" {
        return Err(format!("Aus „{maker} {typ}“ lässt sich keine Kennung bilden."));
    }
    let mut p = existing.clone().unwrap_or_else(|| Product {
        meta: Meta::new(&id),
        maker: String::new(),
        typ: String::new(),
        aggregate_type: String::new(),
        article_no: String::new(),
        supplier: String::new(),
        price: None,
        etim: String::new(),
        datasheet: String::new(),
        data: BTreeMap::new(),
        connection: None,
        features: Vec::new(),
        ..Default::default()
    });
    p.maker = maker;
    p.typ = typ;
    p.aggregate_type = type_id;
    p.article_no = input.article_no.trim().to_string();
    p.supplier = input.supplier.trim().to_string();
    if p.price != input.price {
        p.price_date = if input.price.is_some() { mscatalog::store::now_iso().chars().take(10).collect() } else { String::new() };
    }
    p.price = input.price;
    p.etim = input.etim.trim().to_string();
    p.datasheet = input.datasheet.trim().to_string();
    p.data = input.data.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    let c = Connection {
        signal: input.signal.trim().to_string(),
        supply: input.supply.trim().to_string(),
        va: input.va,
        range: input.range.trim().to_string(),
        symbol: input.symbol.trim().to_string(),
        terminals: Connection::parse_terminals(&input.terminals),
    };
    p.connection = (!c.is_empty()).then_some(c);
    if let Some(s) = input.status {
        p.meta.status = s;
    }
    let issues = cat.check_product(&p);
    let errors: Vec<String> = issues.iter().filter(|i| i.severity == Severity::Error).map(|i| i.text.clone()).collect();
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let warnings: Vec<String> = issues.into_iter().filter(|i| i.severity == Severity::Warning).map(|i| i.text).collect();
    let expected = if created { None } else { Some(input.version.unwrap_or(existing.as_ref().map(|e| e.meta.version).unwrap_or(1))) };
    let note = if created { "angelegt (Katalog pflegen)" } else { "geändert (Katalog pflegen)" };
    let version = cat.save_product(p, expected, &author(), note).map_err(|e| e.to_string())?;
    Ok(SaveOut { id, version, created, warnings })
}

/// Setzt den Status eines Produkts (`kind` = `produkt`) oder Aggregattyps (`typ`). Abgekündigt: `successor` nennt den Ersatz.
pub fn set_status(dir: Option<&Path>, kind: &str, id: &str, status: Status, successor: Option<&str>) -> Result<u32, String> {
    let root = dir_or_default(dir);
    let mut cat = Catalog::open(&root);
    let successor = successor.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(s) = &successor {
        let known = if kind == "typ" { cat.aggregate_type(s).is_some() } else { cat.product(s).is_some() };
        if !known {
            return Err(format!("Nachfolger „{s}“ gibt es nicht."));
        }
    }
    match kind {
        "typ" => cat.set_type_status(id, status, successor, &author()).map_err(|e| e.to_string()),
        _ => {
            let Some(mut p) = cat.product(id).cloned() else { return Err(format!("Produkt „{id}“ gibt es nicht.")) };
            let v = p.meta.version;
            p.meta.status = status;
            p.meta.successor = if status == Status::Deprecated { successor } else { None };
            cat.save_product(p, Some(v), &author(), &format!("Status: {}", status.label())).map_err(|e| e.to_string())
        }
    }
}

/// Wie [`set_status`], der Status als Wort (`entwurf`, `freigegeben`, `abgekuendigt`; auch `draft`, `released`, `deprecated`).
pub fn set_status_text(dir: Option<&Path>, kind: &str, id: &str, status: &str, successor: Option<&str>) -> Result<u32, String> {
    let s = status_of(status).ok_or_else(|| format!("Status „{status}“ unbekannt (entwurf, freigegeben, abgekuendigt)."))?;
    set_status(dir, kind, id, s, successor)
}

/// „Löschen“ eines Produkts: abkündigen (Standard, Projekte verweisen auf die Kennung). `hard`: die Datei entfernen;
/// nur für Entwürfe. Beides steht im Änderungsprotokoll. Gibt eine Meldung zurück.
pub fn delete_product(dir: Option<&Path>, id: &str, hard: bool, successor: Option<&str>) -> Result<String, String> {
    let root = dir_or_default(dir);
    let cat = Catalog::open(&root);
    let Some(p) = cat.product(id) else { return Err(format!("Produkt „{id}“ gibt es nicht.")) };
    if !hard {
        set_status(Some(&root), "produkt", id, Status::Deprecated, successor)?;
        return Ok(format!("Produkt {id} ist abgekündigt (bleibt für alte Projekte erhalten)."));
    }
    if p.meta.status != Status::Draft {
        return Err(format!("Nur ein Entwurf lässt sich endgültig löschen. „{id}“ ist {}: besser abkündigen.", p.meta.status.label()));
    }
    let file = root.join(Product::DIR).join(format!("{id}.json"));
    std::fs::remove_file(&file).map_err(|e| format!("Datei nicht löschbar: {e}"))?;
    // Protokollzeile wie die des Katalogs (`v<alt>->v0`: endgültig entfernt)
    let line = format!(
        "{}\t{}\t{}\t{}\tv{}->v0\t{:?}\t{}\n",
        now_iso(),
        author().0.replace(['\t', '\r', '\n'], " "),
        Product::KIND,
        id,
        p.meta.version,
        Status::Draft,
        "endgültig gelöscht (Katalog pflegen)"
    );
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(root.join("aenderungen.log")) {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
    Ok(format!("Produkt {id} ist endgültig gelöscht."))
}

pub use crate::edit::catalog_import::*;

// ------------------------------------------------------------------ Export

/// Schreibt die Produkte (nach Suche und Typ gefiltert) als CSV für Excel (Semikolon, UTF-8 mit BOM). Die Spaltentitel
/// sind die, die der Import erkennt: die Datei lässt sich nach der Bearbeitung wieder einlesen (ändert nur, was sich
/// änderte). Gibt die Anzahl der Zeilen zurück.
pub fn export_csv(dir: Option<&Path>, file: &Path, query: &str, type_id: Option<&str>, include_deprecated: bool) -> Result<usize, String> {
    let root = dir_or_default(dir);
    let cat = Catalog::open(&root);
    let l = list(Some(&root), query, type_id, include_deprecated);
    // technische Daten: eine Spalte je Parameter (Titel = Bezeichnung des ersten Typs, der ihn hat)
    let mut params: Vec<(String, String)> = Vec::new();
    for t in &cat.types {
        for p in &t.params {
            if !params.iter().any(|(k, _)| *k == p.key) {
                params.push((p.key.clone(), p.label.clone()));
            }
        }
    }
    let mut text = String::from("\u{feff}");
    let mut head: Vec<String> = ["Hersteller", "Typ", "Aggregat", "Artikel-Nr.", "Lieferant", "Preis", "ETIM-Klasse", "Datenblatt", "Status", "Stand"].iter().map(|s| s.to_string()).collect();
    head.extend(params.iter().map(|(_, l)| l.clone()));
    text.push_str(&head.iter().map(|c| msformat::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
    text.push('\n');
    for p in &l.products {
        let code = cat.aggregate_type(&p.aggregate_type).map(|t| t.code.clone()).unwrap_or_default();
        let mut cells = vec![
            p.maker.clone(),
            p.typ.clone(),
            code,
            p.article_no.clone(),
            p.supplier.clone(),
            p.price.map(|v| format!("{v:.2}")).unwrap_or_default(),
            p.etim.clone(),
            p.datasheet.clone(),
            p.status.label().to_string(),
            p.version.to_string(),
        ];
        cells.extend(params.iter().map(|(k, _)| p.data.get(k).cloned().unwrap_or_default()));
        text.push_str(&cells.iter().map(|c| msformat::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
        text.push('\n');
    }
    if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", parent.display()))?;
    }
    std::fs::write(file, text).map_err(|e| format!("Datei {} nicht schreibbar: {e}", file.display()))?;
    Ok(l.products.len())
}

// ------------------------------------------------------------------ Befehl

/// `daten=power_kw:0,25|voltage_v:400` → Paare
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

/// Ein Produkt aus den Parametern eines Befehls: bei `aendern` auf dem vorhandenen, sonst leer.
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

/// `cat.edit` (Katalog pflegen). `arg`: `katalog=<Ordner>` (sonst der Firmenkatalog) und
/// `aktion=` …
/// * `liste` (Standard): `suche=<Wörter>`, `typ=<Typkennung>`, `abgekuendigt=ja`
/// * `anlegen` / `aendern`: `hersteller`, `typ`, `aggregat` (Kennung oder AKS-Code), `artikelnr`, `lieferant`, `preis`,
///   `etim`, `datenblatt`, `daten=schlüssel:wert|schlüssel:wert`, `signal`, `speisung`, `va`, `bereich`, `symbol`,
///   `klemmen=1:+24 V,2:GND`, `status`; `aendern` braucht `id=<Produktkennung>`
/// * `status`: `id`, `status=entwurf|freigegeben|abgekuendigt`, `nachfolger`, `art=typ` für Aggregattypen
/// * `loeschen`: `id` (kündigt ab); `endgueltig=ja` entfernt einen Entwurf ganz
/// * `import`: `datei` (Excel, CSV oder BMEcat), `blatt`, `kopfzeile`, `aggregat=<AKS-Code>` (Tabellen), `typ=<Typkennung>`
///   (BMEcat), `freigeben=ja`, `zuordnung=ja|nein`; ohne `anwenden=ja` nur die Vorschau als Meldung
/// * `export`: `datei=<CSV>`, `suche`, `typ`
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let dir = get(&args, &["katalog", "dir", "ordner"]).map(str::trim).filter(|k| !k.is_empty()).map(PathBuf::from);
    let act = get(&args, &["aktion", "action"]).unwrap_or("liste").to_lowercase();
    // Aufrufe der KI: Katalogordner und Dateien (Import, Export) nur in den erlaubten Ordnern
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
            let cat = Catalog::open(&dir_or_default(dir.as_deref()));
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
